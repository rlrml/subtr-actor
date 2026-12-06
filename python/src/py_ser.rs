use std::fmt::{self, Display};

use pyo3::exceptions::{PyException, PyOverflowError};
use pyo3::ffi;
use pyo3::prelude::*;
use pyo3::types::{PyBool, PyDict, PyFloat, PyList, PyModule, PyNone, PyString};
use rustc_hash::FxHashMap;
use serde::ser::{
    self, Serialize, SerializeMap, SerializeSeq, SerializeStruct, SerializeStructVariant,
    SerializeTuple, SerializeTupleStruct, SerializeTupleVariant, Serializer,
};

const MAX_CACHED_STR_LEN: usize = 64;
const MAX_CACHED_STRINGS: usize = 8192;
const CHUNK_DROP_SIZE: usize = 256;

/// RAII guard that pauses CPython's cyclic garbage collector while constructing
/// large graphs of newly allocated Python containers, and restores the prior
/// GC enabled state on drop (including error or panic unwinds).
pub(crate) struct PyGcGuard<'py> {
    gc_module: Option<Bound<'py, PyModule>>,
}

impl<'py> PyGcGuard<'py> {
    pub(crate) fn disable(py: Python<'py>) -> PyResult<Self> {
        let gc = py.import("gc")?;
        let was_enabled: bool = gc.call_method0("isenabled")?.extract()?;
        if was_enabled {
            gc.call_method0("disable")?;
            Ok(Self {
                gc_module: Some(gc),
            })
        } else {
            Ok(Self { gc_module: None })
        }
    }
}

impl Drop for PyGcGuard<'_> {
    fn drop(&mut self) {
        if let Some(gc) = self.gc_module.take() {
            let _ = gc.call_method0("enable");
        }
    }
}

/// Per-conversion cache of immutable Python scalar objects (repeated strings
/// such as dict keys / label values, and exact `+0.0` floats).
pub(crate) struct PyObjectCache<'py> {
    py: Python<'py>,
    static_strings: FxHashMap<(*const u8, usize), Bound<'py, PyString>>,
    strings: FxHashMap<Box<str>, Bound<'py, PyString>>,
    zero_float: Option<Bound<'py, PyFloat>>,
}

impl<'py> PyObjectCache<'py> {
    pub(crate) fn new(py: Python<'py>) -> Self {
        Self {
            py,
            static_strings: FxHashMap::default(),
            strings: FxHashMap::default(),
            zero_float: None,
        }
    }

    #[inline]
    pub(crate) fn intern_static_str(&mut self, s: &'static str) -> Bound<'py, PyString> {
        let key = (s.as_ptr(), s.len());
        if let Some(cached) = self.static_strings.get(&key) {
            return cached.clone();
        }
        let py_str = self.intern_str(s);
        if self.static_strings.len() < MAX_CACHED_STRINGS {
            self.static_strings.insert(key, py_str.clone());
        }
        py_str
    }

    #[inline]
    pub(crate) fn intern_str(&mut self, s: &str) -> Bound<'py, PyString> {
        if s.len() <= MAX_CACHED_STR_LEN {
            if let Some(cached) = self.strings.get(s) {
                return cached.clone();
            }
            let py_str = PyString::new(self.py, s);
            if self.strings.len() < MAX_CACHED_STRINGS {
                self.strings.insert(s.into(), py_str.clone());
            }
            py_str
        } else {
            PyString::new(self.py, s)
        }
    }

    #[inline]
    fn float_object(&mut self, v: f64) -> Bound<'py, PyAny> {
        if !v.is_finite() {
            return PyNone::get(self.py).to_owned().into_any();
        }
        if v.to_bits() == 0.0_f64.to_bits() {
            if let Some(cached) = &self.zero_float {
                return cached.clone().into_any();
            }
            let py_float = PyFloat::new(self.py, 0.0);
            self.zero_float = Some(py_float.clone());
            return py_float.into_any();
        }
        PyFloat::new(self.py, v).into_any()
    }
}

#[derive(Debug)]
pub(crate) struct PySerError(PyErr);

impl From<PyErr> for PySerError {
    fn from(err: PyErr) -> Self {
        Self(err)
    }
}

impl From<std::convert::Infallible> for PySerError {
    fn from(never: std::convert::Infallible) -> Self {
        match never {}
    }
}

impl From<PySerError> for PyErr {
    fn from(err: PySerError) -> Self {
        err.0
    }
}

impl Display for PySerError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        Display::fmt(&self.0, f)
    }
}

impl std::error::Error for PySerError {}

impl ser::Error for PySerError {
    fn custom<T: Display>(msg: T) -> Self {
        Self(PyErr::new::<PyException, _>(msg.to_string()))
    }
}

fn new_presized_list<'py>(py: Python<'py>, len: usize) -> PyResult<Bound<'py, PyList>> {
    let size = ffi::Py_ssize_t::try_from(len)
        .map_err(|_| PyErr::new::<PyOverflowError, _>("sequence too large for Python list"))?;
    // SAFETY: `PyList_New` is part of the Python 3.2+ Stable ABI (`abi3-py39`).
    // It returns a new reference to a zero-initialized `PyList` of length `size`,
    // or NULL with an exception set.
    let ptr = unsafe { ffi::PyList_New(size) };
    let obj = unsafe { Bound::from_owned_ptr_or_err(py, ptr)? };
    // SAFETY: `PyList_New` always returns a `PyList`.
    Ok(unsafe { obj.cast_into_unchecked::<PyList>() })
}

#[inline]
fn list_set_item_steal<'py>(
    py: Python<'py>,
    list: &Bound<'py, PyList>,
    index: usize,
    value: Bound<'py, PyAny>,
) -> PyResult<()> {
    // SAFETY: `PyList_SetItem` is part of the Stable ABI. It steals the reference
    // produced by `into_ptr()` (even on error) and checks bounds.
    let rc =
        unsafe { ffi::PyList_SetItem(list.as_ptr(), index as ffi::Py_ssize_t, value.into_ptr()) };
    if rc != 0 {
        return Err(PyErr::fetch(py));
    }
    Ok(())
}

/// Serialize a value directly into Python objects using a shared object cache.
/// Semantics match `serde_json::to_value` followed by `convert_to_py`:
/// tuples/arrays become Python `list`, `&[u8]` becomes `list[int]`,
/// non-finite floats become `None`, and map keys are stringified.
pub(crate) fn serialize_with_cache<'py, T: Serialize + ?Sized>(
    py: Python<'py>,
    cache: &mut PyObjectCache<'py>,
    value: &T,
) -> PyResult<Bound<'py, PyAny>> {
    value
        .serialize(PySerializer { py, cache })
        .map_err(Into::into)
}

/// Serialize a small value directly into Python objects without toggling GC.
pub(crate) fn to_py_direct<'py, T: Serialize + ?Sized>(
    py: Python<'py>,
    value: &T,
) -> PyResult<Py<PyAny>> {
    let mut cache = PyObjectCache::new(py);
    Ok(serialize_with_cache(py, &mut cache, value)?.unbind())
}

/// Serialize a potentially large owned value into Python objects with GC paused,
/// then drop the Rust value outside the GIL.
pub(crate) fn to_py_bulk_drop<'py, T: Serialize + Send>(
    py: Python<'py>,
    value: T,
) -> PyResult<Py<PyAny>> {
    let result = {
        let _gc_guard = PyGcGuard::disable(py)?;
        let mut cache = PyObjectCache::new(py);
        serialize_with_cache(py, &mut cache, &value)?.unbind()
    };
    py.detach(|| drop(value));
    Ok(result)
}

/// Serialize an owned `Vec<T>` into a Python `list`, draining and dropping chunks
/// of Rust elements outside the GIL as conversion progresses to keep peak memory
/// bounded and avoid dropping large Rust trees while holding the GIL.
pub(crate) fn serialize_vec_chunked_drop<'py, T: Serialize + Send>(
    py: Python<'py>,
    cache: &mut PyObjectCache<'py>,
    mut items: Vec<T>,
) -> PyResult<Bound<'py, PyList>> {
    let total = items.len();
    let list = new_presized_list(py, total)?;
    while !items.is_empty() {
        let start = items.len().saturating_sub(CHUNK_DROP_SIZE);
        let chunk = items.split_off(start);
        for (offset, item) in chunk.iter().enumerate() {
            let py_item = serialize_with_cache(py, cache, item)?;
            list_set_item_steal(py, &list, start + offset, py_item)?;
        }
        py.detach(|| drop(chunk));
    }
    Ok(list)
}

pub(crate) struct PySerializer<'py, 'c> {
    py: Python<'py>,
    cache: &'c mut PyObjectCache<'py>,
}

impl<'py, 'c> Serializer for PySerializer<'py, 'c> {
    type Ok = Bound<'py, PyAny>;
    type Error = PySerError;

    type SerializeSeq = PySeqSerializer<'py, 'c>;
    type SerializeTuple = PySeqSerializer<'py, 'c>;
    type SerializeTupleStruct = PySeqSerializer<'py, 'c>;
    type SerializeTupleVariant = PyTupleVariantSerializer<'py, 'c>;
    type SerializeMap = PyMapSerializer<'py, 'c>;
    type SerializeStruct = PyStructSerializer<'py, 'c>;
    type SerializeStructVariant = PyStructVariantSerializer<'py, 'c>;

    #[inline]
    fn serialize_bool(self, v: bool) -> Result<Self::Ok, Self::Error> {
        Ok(PyBool::new(self.py, v).to_owned().into_any())
    }

    #[inline]
    fn serialize_i8(self, v: i8) -> Result<Self::Ok, Self::Error> {
        Ok(v.into_pyobject(self.py)?.into_any())
    }

    #[inline]
    fn serialize_i16(self, v: i16) -> Result<Self::Ok, Self::Error> {
        Ok(v.into_pyobject(self.py)?.into_any())
    }

    #[inline]
    fn serialize_i32(self, v: i32) -> Result<Self::Ok, Self::Error> {
        Ok(v.into_pyobject(self.py)?.into_any())
    }

    #[inline]
    fn serialize_i64(self, v: i64) -> Result<Self::Ok, Self::Error> {
        Ok(v.into_pyobject(self.py)?.into_any())
    }

    #[inline]
    fn serialize_i128(self, v: i128) -> Result<Self::Ok, Self::Error> {
        Ok(v.into_pyobject(self.py)?.into_any())
    }

    #[inline]
    fn serialize_u8(self, v: u8) -> Result<Self::Ok, Self::Error> {
        Ok(v.into_pyobject(self.py)?.into_any())
    }

    #[inline]
    fn serialize_u16(self, v: u16) -> Result<Self::Ok, Self::Error> {
        Ok(v.into_pyobject(self.py)?.into_any())
    }

    #[inline]
    fn serialize_u32(self, v: u32) -> Result<Self::Ok, Self::Error> {
        Ok(v.into_pyobject(self.py)?.into_any())
    }

    #[inline]
    fn serialize_u64(self, v: u64) -> Result<Self::Ok, Self::Error> {
        Ok(v.into_pyobject(self.py)?.into_any())
    }

    #[inline]
    fn serialize_u128(self, v: u128) -> Result<Self::Ok, Self::Error> {
        Ok(v.into_pyobject(self.py)?.into_any())
    }

    #[inline]
    fn serialize_f32(self, v: f32) -> Result<Self::Ok, Self::Error> {
        Ok(self.cache.float_object(f64::from(v)))
    }

    #[inline]
    fn serialize_f64(self, v: f64) -> Result<Self::Ok, Self::Error> {
        Ok(self.cache.float_object(v))
    }

    #[inline]
    fn serialize_char(self, v: char) -> Result<Self::Ok, Self::Error> {
        let mut buf = [0u8; 4];
        Ok(self.cache.intern_str(v.encode_utf8(&mut buf)).into_any())
    }

    #[inline]
    fn serialize_str(self, v: &str) -> Result<Self::Ok, Self::Error> {
        Ok(self.cache.intern_str(v).into_any())
    }

    fn serialize_bytes(self, v: &[u8]) -> Result<Self::Ok, Self::Error> {
        let list = new_presized_list(self.py, v.len())?;
        for (idx, &byte) in v.iter().enumerate() {
            let py_byte = byte.into_pyobject(self.py)?.into_any();
            list_set_item_steal(self.py, &list, idx, py_byte)?;
        }
        Ok(list.into_any())
    }

    #[inline]
    fn serialize_none(self) -> Result<Self::Ok, Self::Error> {
        Ok(PyNone::get(self.py).to_owned().into_any())
    }

    #[inline]
    fn serialize_some<T: ?Sized + Serialize>(self, value: &T) -> Result<Self::Ok, Self::Error> {
        value.serialize(self)
    }

    #[inline]
    fn serialize_unit(self) -> Result<Self::Ok, Self::Error> {
        Ok(PyNone::get(self.py).to_owned().into_any())
    }

    #[inline]
    fn serialize_unit_struct(self, _name: &'static str) -> Result<Self::Ok, Self::Error> {
        Ok(PyNone::get(self.py).to_owned().into_any())
    }

    #[inline]
    fn serialize_unit_variant(
        self,
        _name: &'static str,
        _variant_index: u32,
        variant: &'static str,
    ) -> Result<Self::Ok, Self::Error> {
        Ok(self.cache.intern_static_str(variant).into_any())
    }

    #[inline]
    fn serialize_newtype_struct<T: ?Sized + Serialize>(
        self,
        _name: &'static str,
        value: &T,
    ) -> Result<Self::Ok, Self::Error> {
        value.serialize(self)
    }

    fn serialize_newtype_variant<T: ?Sized + Serialize>(
        self,
        _name: &'static str,
        _variant_index: u32,
        variant: &'static str,
        value: &T,
    ) -> Result<Self::Ok, Self::Error> {
        let dict = PyDict::new(self.py);
        let key = self.cache.intern_static_str(variant);
        let val = value.serialize(self)?;
        dict.set_item(key, val)?;
        Ok(dict.into_any())
    }

    fn serialize_seq(self, len: Option<usize>) -> Result<Self::SerializeSeq, Self::Error> {
        PySeqSerializer::new(self.py, self.cache, len)
    }

    fn serialize_tuple(self, len: usize) -> Result<Self::SerializeTuple, Self::Error> {
        PySeqSerializer::new(self.py, self.cache, Some(len))
    }

    fn serialize_tuple_struct(
        self,
        _name: &'static str,
        len: usize,
    ) -> Result<Self::SerializeTupleStruct, Self::Error> {
        PySeqSerializer::new(self.py, self.cache, Some(len))
    }

    fn serialize_tuple_variant(
        self,
        _name: &'static str,
        _variant_index: u32,
        variant: &'static str,
        len: usize,
    ) -> Result<Self::SerializeTupleVariant, Self::Error> {
        let key = self.cache.intern_static_str(variant);
        let seq = PySeqSerializer::new(self.py, self.cache, Some(len))?;
        Ok(PyTupleVariantSerializer { key, seq })
    }

    fn serialize_map(self, _len: Option<usize>) -> Result<Self::SerializeMap, Self::Error> {
        Ok(PyMapSerializer {
            py: self.py,
            cache: self.cache,
            dict: PyDict::new(self.py),
            next_key: None,
        })
    }

    fn serialize_struct(
        self,
        _name: &'static str,
        _len: usize,
    ) -> Result<Self::SerializeStruct, Self::Error> {
        Ok(PyStructSerializer {
            py: self.py,
            cache: self.cache,
            dict: PyDict::new(self.py),
        })
    }

    fn serialize_struct_variant(
        self,
        _name: &'static str,
        _variant_index: u32,
        variant: &'static str,
        _len: usize,
    ) -> Result<Self::SerializeStructVariant, Self::Error> {
        let key = self.cache.intern_static_str(variant);
        Ok(PyStructVariantSerializer {
            py: self.py,
            cache: self.cache,
            key,
            dict: PyDict::new(self.py),
        })
    }
}

pub(crate) struct PySeqSerializer<'py, 'c> {
    py: Python<'py>,
    cache: &'c mut PyObjectCache<'py>,
    list: Bound<'py, PyList>,
    presized_cap: usize,
    len: usize,
}

impl<'py, 'c> PySeqSerializer<'py, 'c> {
    fn new(
        py: Python<'py>,
        cache: &'c mut PyObjectCache<'py>,
        len_hint: Option<usize>,
    ) -> Result<Self, PySerError> {
        match len_hint {
            Some(cap) => Ok(Self {
                py,
                cache,
                list: new_presized_list(py, cap)?,
                presized_cap: cap,
                len: 0,
            }),
            None => Ok(Self {
                py,
                cache,
                list: PyList::empty(py),
                presized_cap: 0,
                len: 0,
            }),
        }
    }

    #[inline]
    fn push<T: ?Sized + Serialize>(&mut self, value: &T) -> Result<(), PySerError> {
        let item = value.serialize(PySerializer {
            py: self.py,
            cache: self.cache,
        })?;
        if self.len < self.presized_cap {
            list_set_item_steal(self.py, &self.list, self.len, item)?;
        } else {
            self.list.append(item)?;
        }
        self.len += 1;
        Ok(())
    }

    fn finish(self) -> Result<Bound<'py, PyList>, PySerError> {
        if self.len < self.presized_cap {
            // SAFETY: Trim unused trailing NULL slots if the serde length hint
            // overestimated the actual number of elements.
            let rc = unsafe {
                ffi::PyList_SetSlice(
                    self.list.as_ptr(),
                    self.len as ffi::Py_ssize_t,
                    self.presized_cap as ffi::Py_ssize_t,
                    std::ptr::null_mut(),
                )
            };
            if rc != 0 {
                return Err(PySerError(PyErr::fetch(self.py)));
            }
        }
        Ok(self.list)
    }
}

impl<'py> SerializeSeq for PySeqSerializer<'py, '_> {
    type Ok = Bound<'py, PyAny>;
    type Error = PySerError;

    #[inline]
    fn serialize_element<T: ?Sized + Serialize>(&mut self, value: &T) -> Result<(), Self::Error> {
        self.push(value)
    }

    #[inline]
    fn end(self) -> Result<Self::Ok, Self::Error> {
        Ok(self.finish()?.into_any())
    }
}

impl<'py> SerializeTuple for PySeqSerializer<'py, '_> {
    type Ok = Bound<'py, PyAny>;
    type Error = PySerError;

    #[inline]
    fn serialize_element<T: ?Sized + Serialize>(&mut self, value: &T) -> Result<(), Self::Error> {
        self.push(value)
    }

    #[inline]
    fn end(self) -> Result<Self::Ok, Self::Error> {
        Ok(self.finish()?.into_any())
    }
}

impl<'py> SerializeTupleStruct for PySeqSerializer<'py, '_> {
    type Ok = Bound<'py, PyAny>;
    type Error = PySerError;

    #[inline]
    fn serialize_field<T: ?Sized + Serialize>(&mut self, value: &T) -> Result<(), Self::Error> {
        self.push(value)
    }

    #[inline]
    fn end(self) -> Result<Self::Ok, Self::Error> {
        Ok(self.finish()?.into_any())
    }
}

pub(crate) struct PyTupleVariantSerializer<'py, 'c> {
    key: Bound<'py, PyString>,
    seq: PySeqSerializer<'py, 'c>,
}

impl<'py> SerializeTupleVariant for PyTupleVariantSerializer<'py, '_> {
    type Ok = Bound<'py, PyAny>;
    type Error = PySerError;

    #[inline]
    fn serialize_field<T: ?Sized + Serialize>(&mut self, value: &T) -> Result<(), Self::Error> {
        self.seq.push(value)
    }

    fn end(self) -> Result<Self::Ok, Self::Error> {
        let py = self.seq.py;
        let list = self.seq.finish()?;
        let dict = PyDict::new(py);
        dict.set_item(self.key, list)?;
        Ok(dict.into_any())
    }
}

pub(crate) struct PyMapSerializer<'py, 'c> {
    py: Python<'py>,
    cache: &'c mut PyObjectCache<'py>,
    dict: Bound<'py, PyDict>,
    next_key: Option<Bound<'py, PyString>>,
}

impl<'py> SerializeMap for PyMapSerializer<'py, '_> {
    type Ok = Bound<'py, PyAny>;
    type Error = PySerError;

    fn serialize_key<T: ?Sized + Serialize>(&mut self, key: &T) -> Result<(), Self::Error> {
        self.next_key = Some(key.serialize(MapKeySerializer { cache: self.cache })?);
        Ok(())
    }

    fn serialize_value<T: ?Sized + Serialize>(&mut self, value: &T) -> Result<(), Self::Error> {
        let key = self.next_key.take().ok_or_else(|| {
            <PySerError as ser::Error>::custom("serialize_value called before serialize_key")
        })?;
        let val = value.serialize(PySerializer {
            py: self.py,
            cache: self.cache,
        })?;
        self.dict.set_item(key, val)?;
        Ok(())
    }

    #[inline]
    fn serialize_entry<K: ?Sized + Serialize, V: ?Sized + Serialize>(
        &mut self,
        key: &K,
        value: &V,
    ) -> Result<(), Self::Error> {
        let py_key = key.serialize(MapKeySerializer { cache: self.cache })?;
        let py_val = value.serialize(PySerializer {
            py: self.py,
            cache: self.cache,
        })?;
        self.dict.set_item(py_key, py_val)?;
        Ok(())
    }

    #[inline]
    fn end(self) -> Result<Self::Ok, Self::Error> {
        Ok(self.dict.into_any())
    }
}

pub(crate) struct PyStructSerializer<'py, 'c> {
    py: Python<'py>,
    cache: &'c mut PyObjectCache<'py>,
    dict: Bound<'py, PyDict>,
}

impl<'py> SerializeStruct for PyStructSerializer<'py, '_> {
    type Ok = Bound<'py, PyAny>;
    type Error = PySerError;

    #[inline]
    fn serialize_field<T: ?Sized + Serialize>(
        &mut self,
        key: &'static str,
        value: &T,
    ) -> Result<(), Self::Error> {
        let py_key = self.cache.intern_static_str(key);
        let py_val = value.serialize(PySerializer {
            py: self.py,
            cache: self.cache,
        })?;
        self.dict.set_item(py_key, py_val)?;
        Ok(())
    }

    #[inline]
    fn end(self) -> Result<Self::Ok, Self::Error> {
        Ok(self.dict.into_any())
    }
}

pub(crate) struct PyStructVariantSerializer<'py, 'c> {
    py: Python<'py>,
    cache: &'c mut PyObjectCache<'py>,
    key: Bound<'py, PyString>,
    dict: Bound<'py, PyDict>,
}

impl<'py> SerializeStructVariant for PyStructVariantSerializer<'py, '_> {
    type Ok = Bound<'py, PyAny>;
    type Error = PySerError;

    #[inline]
    fn serialize_field<T: ?Sized + Serialize>(
        &mut self,
        key: &'static str,
        value: &T,
    ) -> Result<(), Self::Error> {
        let py_key = self.cache.intern_static_str(key);
        let py_val = value.serialize(PySerializer {
            py: self.py,
            cache: self.cache,
        })?;
        self.dict.set_item(py_key, py_val)?;
        Ok(())
    }

    fn end(self) -> Result<Self::Ok, Self::Error> {
        let outer = PyDict::new(self.py);
        outer.set_item(self.key, self.dict)?;
        Ok(outer.into_any())
    }
}

struct MapKeySerializer<'py, 'c> {
    cache: &'c mut PyObjectCache<'py>,
}

fn non_string_key_err() -> PySerError {
    ser::Error::custom("key must be a string")
}

impl<'py, 'c> Serializer for MapKeySerializer<'py, 'c> {
    type Ok = Bound<'py, PyString>;
    type Error = PySerError;

    type SerializeSeq = ser::Impossible<Self::Ok, Self::Error>;
    type SerializeTuple = ser::Impossible<Self::Ok, Self::Error>;
    type SerializeTupleStruct = ser::Impossible<Self::Ok, Self::Error>;
    type SerializeTupleVariant = ser::Impossible<Self::Ok, Self::Error>;
    type SerializeMap = ser::Impossible<Self::Ok, Self::Error>;
    type SerializeStruct = ser::Impossible<Self::Ok, Self::Error>;
    type SerializeStructVariant = ser::Impossible<Self::Ok, Self::Error>;

    fn serialize_bool(self, _v: bool) -> Result<Self::Ok, Self::Error> {
        Err(non_string_key_err())
    }

    fn serialize_i8(self, v: i8) -> Result<Self::Ok, Self::Error> {
        Ok(self.cache.intern_str(&v.to_string()))
    }

    fn serialize_i16(self, v: i16) -> Result<Self::Ok, Self::Error> {
        Ok(self.cache.intern_str(&v.to_string()))
    }

    fn serialize_i32(self, v: i32) -> Result<Self::Ok, Self::Error> {
        Ok(self.cache.intern_str(&v.to_string()))
    }

    fn serialize_i64(self, v: i64) -> Result<Self::Ok, Self::Error> {
        Ok(self.cache.intern_str(&v.to_string()))
    }

    fn serialize_i128(self, v: i128) -> Result<Self::Ok, Self::Error> {
        Ok(self.cache.intern_str(&v.to_string()))
    }

    fn serialize_u8(self, v: u8) -> Result<Self::Ok, Self::Error> {
        Ok(self.cache.intern_str(&v.to_string()))
    }

    fn serialize_u16(self, v: u16) -> Result<Self::Ok, Self::Error> {
        Ok(self.cache.intern_str(&v.to_string()))
    }

    fn serialize_u32(self, v: u32) -> Result<Self::Ok, Self::Error> {
        Ok(self.cache.intern_str(&v.to_string()))
    }

    fn serialize_u64(self, v: u64) -> Result<Self::Ok, Self::Error> {
        Ok(self.cache.intern_str(&v.to_string()))
    }

    fn serialize_u128(self, v: u128) -> Result<Self::Ok, Self::Error> {
        Ok(self.cache.intern_str(&v.to_string()))
    }

    fn serialize_f32(self, _v: f32) -> Result<Self::Ok, Self::Error> {
        Err(non_string_key_err())
    }

    fn serialize_f64(self, _v: f64) -> Result<Self::Ok, Self::Error> {
        Err(non_string_key_err())
    }

    fn serialize_char(self, v: char) -> Result<Self::Ok, Self::Error> {
        let mut buf = [0u8; 4];
        Ok(self.cache.intern_str(v.encode_utf8(&mut buf)))
    }

    #[inline]
    fn serialize_str(self, v: &str) -> Result<Self::Ok, Self::Error> {
        Ok(self.cache.intern_str(v))
    }

    fn serialize_bytes(self, _v: &[u8]) -> Result<Self::Ok, Self::Error> {
        Err(non_string_key_err())
    }

    fn serialize_none(self) -> Result<Self::Ok, Self::Error> {
        Err(non_string_key_err())
    }

    fn serialize_some<T: ?Sized + Serialize>(self, _value: &T) -> Result<Self::Ok, Self::Error> {
        Err(non_string_key_err())
    }

    fn serialize_unit(self) -> Result<Self::Ok, Self::Error> {
        Err(non_string_key_err())
    }

    fn serialize_unit_struct(self, _name: &'static str) -> Result<Self::Ok, Self::Error> {
        Err(non_string_key_err())
    }

    fn serialize_unit_variant(
        self,
        _name: &'static str,
        _variant_index: u32,
        variant: &'static str,
    ) -> Result<Self::Ok, Self::Error> {
        Ok(self.cache.intern_static_str(variant))
    }

    fn serialize_newtype_struct<T: ?Sized + Serialize>(
        self,
        _name: &'static str,
        value: &T,
    ) -> Result<Self::Ok, Self::Error> {
        value.serialize(self)
    }

    fn serialize_newtype_variant<T: ?Sized + Serialize>(
        self,
        _name: &'static str,
        _variant_index: u32,
        _variant: &'static str,
        _value: &T,
    ) -> Result<Self::Ok, Self::Error> {
        Err(non_string_key_err())
    }

    fn serialize_seq(self, _len: Option<usize>) -> Result<Self::SerializeSeq, Self::Error> {
        Err(non_string_key_err())
    }

    fn serialize_tuple(self, _len: usize) -> Result<Self::SerializeTuple, Self::Error> {
        Err(non_string_key_err())
    }

    fn serialize_tuple_struct(
        self,
        _name: &'static str,
        _len: usize,
    ) -> Result<Self::SerializeTupleStruct, Self::Error> {
        Err(non_string_key_err())
    }

    fn serialize_tuple_variant(
        self,
        _name: &'static str,
        _variant_index: u32,
        _variant: &'static str,
        _len: usize,
    ) -> Result<Self::SerializeTupleVariant, Self::Error> {
        Err(non_string_key_err())
    }

    fn serialize_map(self, _len: Option<usize>) -> Result<Self::SerializeMap, Self::Error> {
        Err(non_string_key_err())
    }

    fn serialize_struct(
        self,
        _name: &'static str,
        _len: usize,
    ) -> Result<Self::SerializeStruct, Self::Error> {
        Err(non_string_key_err())
    }

    fn serialize_struct_variant(
        self,
        _name: &'static str,
        _variant_index: u32,
        _variant: &'static str,
        _len: usize,
    ) -> Result<Self::SerializeStructVariant, Self::Error> {
        Err(non_string_key_err())
    }
}
