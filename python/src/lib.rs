#![allow(clippy::useless_conversion)]

mod py_ser;
mod snapshot_columns;

use numpy::IntoPyArray;
use py_ser::{
    PyGcGuard, PyObjectCache, serialize_vec_chunked_drop, serialize_with_cache, to_py_bulk_drop,
    to_py_direct,
};
use pyo3::prelude::*;
use pyo3::types::{PyDict, PyList};
use pyo3::*;
use snapshot_columns::{collect_columnar_snapshot_data, columnar_snapshot_data_to_py};
use std::path::{Path, PathBuf};
use subtr_actor::*;

#[allow(clippy::useless_conversion)]
#[pyfunction]
fn parse_replay<'p>(py: Python<'p>, data: &[u8]) -> PyResult<Py<PyAny>> {
    let replay = py.detach(|| replay_from_data(data))?;
    to_py_bulk_drop(py, replay)
}

fn replay_from_data(data: &[u8]) -> PyResult<boxcars::Replay> {
    boxcars::ParserBuilder::new(data)
        .must_parse_network_data()
        .on_error_check_crc()
        .parse()
        .map_err(to_py_error)
}

#[pymodule]
#[pyo3(name = "subtr_actor")]
fn subtr_actor_module(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_function(wrap_pyfunction!(parse_replay, m)?)?;
    m.add_function(wrap_pyfunction!(
        get_ndarray_with_info_from_replay_filepath,
        m
    )?)?;
    m.add_function(wrap_pyfunction!(get_replay_meta, m)?)?;
    m.add_function(wrap_pyfunction!(get_column_headers, m)?)?;
    m.add_function(wrap_pyfunction!(get_replay_frames_data, m)?)?;
    m.add_function(wrap_pyfunction!(get_stats_module_names, m)?)?;
    m.add_function(wrap_pyfunction!(get_stats_events, m)?)?;
    m.add_function(wrap_pyfunction!(get_summed_stats, m)?)?;
    m.add_function(wrap_pyfunction!(get_stats_snapshot_data, m)?)?;
    m.add_function(wrap_pyfunction!(get_stats_snapshot_columns, m)?)?;
    m.add_function(wrap_pyfunction!(get_stats_timeline, m)?)?;
    m.add_function(wrap_pyfunction!(get_legacy_stats_timeline, m)?)?;
    Ok(())
}

fn to_py_error<E: std::error::Error>(e: E) -> PyErr {
    PyErr::new::<exceptions::PyException, _>(format!("{e}"))
}

fn handle_frames_exception(e: subtr_actor::SubtrActorError) -> PyErr {
    let message = match e.backtrace.status() {
        std::backtrace::BacktraceStatus::Captured => format!("{}\n{}", e.variant, e.backtrace),
        _ => e.variant.to_string(),
    };
    PyErr::new::<exceptions::PyException, _>(message)
}

fn handle_subtr_actor_exception(e: subtr_actor::SubtrActorError) -> PyErr {
    match e.variant {
        SubtrActorErrorVariant::UnknownFeatureAdderName(feature_name) => {
            PyErr::new::<exceptions::PyValueError, _>(format!(
                "Unknown feature adder '{feature_name}'"
            ))
        }
        SubtrActorErrorVariant::UnknownStatsModuleName(module_name) => {
            PyErr::new::<exceptions::PyValueError, _>(format!(
                "Unknown builtin stats module '{module_name}'"
            ))
        }
        _ => handle_frames_exception(e),
    }
}

pub(crate) fn serialize_timeline_events_chunked<'py>(
    py: Python<'py>,
    cache: &mut PyObjectCache<'py>,
    events: ReplayStatsTimelineEvents,
) -> PyResult<Bound<'py, PyDict>> {
    let ReplayStatsTimelineEvents { events } = events;
    let dict = PyDict::new(py);
    let key = cache.intern_static_str("events");
    let py_events = serialize_vec_chunked_drop(py, cache, events)?;
    dict.set_item(key, py_events)?;
    Ok(dict)
}

fn snapshot_data_to_py<'py>(py: Python<'py>, data: StatsSnapshotData) -> PyResult<Py<PyAny>> {
    let _gc_guard = PyGcGuard::disable(py)?;
    let mut cache = PyObjectCache::new(py);
    let StatsSnapshotData {
        replay_meta,
        config,
        modules,
        events,
        frames,
    } = data;

    let dict = PyDict::new(py);
    let key_replay_meta = cache.intern_static_str("replay_meta");
    dict.set_item(
        key_replay_meta,
        serialize_with_cache(py, &mut cache, &replay_meta)?,
    )?;
    let key_config = cache.intern_static_str("config");
    dict.set_item(key_config, serialize_with_cache(py, &mut cache, &config)?)?;
    let key_modules = cache.intern_static_str("modules");
    dict.set_item(key_modules, serialize_with_cache(py, &mut cache, &modules)?)?;
    py.detach(|| drop((replay_meta, config, modules)));

    let key_events = cache.intern_static_str("events");
    let py_events = serialize_timeline_events_chunked(py, &mut cache, events)?;
    dict.set_item(key_events, py_events)?;

    let key_frames = cache.intern_static_str("frames");
    let py_frames = serialize_vec_chunked_drop(py, &mut cache, frames)?;
    dict.set_item(key_frames, py_frames)?;

    Ok(dict.into_any().unbind())
}

fn timeline_scaffold_to_py<'py>(
    py: Python<'py>,
    scaffold: ReplayStatsTimelineScaffold,
) -> PyResult<Py<PyAny>> {
    let _gc_guard = PyGcGuard::disable(py)?;
    let mut cache = PyObjectCache::new(py);
    let ReplayStatsTimelineScaffold {
        config,
        replay_meta,
        events,
        frames,
        activity_summary,
        positioning_summary,
        accumulation_tracks,
        expected_goals_tracks,
    } = scaffold;

    let dict = PyDict::new(py);
    let key_config = cache.intern_static_str("config");
    dict.set_item(key_config, serialize_with_cache(py, &mut cache, &config)?)?;
    let key_replay_meta = cache.intern_static_str("replay_meta");
    dict.set_item(
        key_replay_meta,
        serialize_with_cache(py, &mut cache, &replay_meta)?,
    )?;
    let key_activity = cache.intern_static_str("activity_summary");
    dict.set_item(
        key_activity,
        serialize_with_cache(py, &mut cache, &activity_summary)?,
    )?;
    let key_positioning = cache.intern_static_str("positioning_summary");
    dict.set_item(
        key_positioning,
        serialize_with_cache(py, &mut cache, &positioning_summary)?,
    )?;
    let key_tracks = cache.intern_static_str("accumulation_tracks");
    dict.set_item(
        key_tracks,
        serialize_with_cache(py, &mut cache, &accumulation_tracks)?,
    )?;
    let key_xg = cache.intern_static_str("expected_goals_tracks");
    dict.set_item(
        key_xg,
        serialize_with_cache(py, &mut cache, &expected_goals_tracks)?,
    )?;
    py.detach(|| {
        drop((
            config,
            replay_meta,
            activity_summary,
            positioning_summary,
            accumulation_tracks,
            expected_goals_tracks,
        ))
    });

    let key_events = cache.intern_static_str("events");
    let py_events = serialize_timeline_events_chunked(py, &mut cache, events)?;
    dict.set_item(key_events, py_events)?;

    let key_frames = cache.intern_static_str("frames");
    let py_frames = serialize_vec_chunked_drop(py, &mut cache, frames)?;
    dict.set_item(key_frames, py_frames)?;

    Ok(dict.into_any().unbind())
}

fn legacy_timeline_to_py<'py>(
    py: Python<'py>,
    timeline: ReplayStatsTimeline,
) -> PyResult<Py<PyAny>> {
    let _gc_guard = PyGcGuard::disable(py)?;
    let mut cache = PyObjectCache::new(py);
    let ReplayStatsTimeline {
        config,
        replay_meta,
        events,
        frames,
    } = timeline;

    let dict = PyDict::new(py);
    let key_config = cache.intern_static_str("config");
    dict.set_item(key_config, serialize_with_cache(py, &mut cache, &config)?)?;
    let key_replay_meta = cache.intern_static_str("replay_meta");
    dict.set_item(
        key_replay_meta,
        serialize_with_cache(py, &mut cache, &replay_meta)?,
    )?;
    py.detach(|| drop((config, replay_meta)));

    let key_events = cache.intern_static_str("events");
    let py_events = serialize_timeline_events_chunked(py, &mut cache, events)?;
    dict.set_item(key_events, py_events)?;

    let key_frames = cache.intern_static_str("frames");
    let py_frames = serialize_vec_chunked_drop(py, &mut cache, frames)?;
    dict.set_item(key_frames, py_frames)?;

    Ok(dict.into_any().unbind())
}

static DEFAULT_GLOBAL_FEATURE_ADDERS: [&str; 1] = ["BallRigidBody"];

static DEFAULT_PLAYER_FEATURE_ADDERS: [&str; 3] =
    ["PlayerRigidBody", "PlayerBoost", "PlayerAnyJump"];

enum NDArrayDType {
    Float16,
    Float32,
    Float64,
}

fn parse_fps(fps: Option<f32>) -> PyResult<f32> {
    let fps = fps.unwrap_or(10.0);
    if !fps.is_finite() || fps <= 0.0 {
        return Err(PyErr::new::<exceptions::PyValueError, _>(format!(
            "fps must be a finite value greater than 0, got {fps}"
        )));
    }
    Ok(fps)
}

fn parse_ndarray_dtype(dtype: Option<String>) -> PyResult<NDArrayDType> {
    match dtype {
        None => Ok(NDArrayDType::Float32),
        Some(dtype) => match dtype.trim().to_ascii_lowercase().as_str() {
            "f16" | "float16" | "half" => Ok(NDArrayDType::Float16),
            "f32" | "float32" => Ok(NDArrayDType::Float32),
            "f64" | "float64" | "double" => Ok(NDArrayDType::Float64),
            invalid => Err(PyErr::new::<exceptions::PyValueError, _>(format!(
                "Unsupported dtype '{invalid}'. Expected one of: f16, float16, half, f32, float32, f64, float64, double"
            ))),
        },
    }
}

fn replay_from_filepath(filepath: &Path) -> PyResult<boxcars::Replay> {
    let data = std::fs::read(filepath).map_err(|e| {
        PyErr::from(std::io::Error::new(
            e.kind(),
            format!("{}: {e}", filepath.display()),
        ))
    })?;
    replay_from_data(&data)
}

fn parse_stats_frame_resolution(
    frame_step_seconds: Option<f32>,
) -> PyResult<subtr_actor::StatsFrameResolution> {
    match frame_step_seconds {
        None => Ok(subtr_actor::StatsFrameResolution::EveryFrame),
        Some(seconds) if seconds.is_finite() && seconds > 0.0 => {
            Ok(subtr_actor::StatsFrameResolution::TimeStep { seconds })
        }
        Some(seconds) => Err(PyErr::new::<exceptions::PyValueError, _>(format!(
            "frame_step_seconds must be a finite value greater than 0, got {seconds}"
        ))),
    }
}

fn build_stats_collector(
    module_names: Option<Vec<String>>,
    frame_step_seconds: Option<f32>,
) -> PyResult<subtr_actor::StatsCollector> {
    let collector = match module_names {
        Some(module_names) => subtr_actor::StatsCollector::with_builtin_module_names(module_names),
        None => Ok(subtr_actor::StatsCollector::new()),
    }
    .map_err(handle_subtr_actor_exception)?;

    Ok(collector.with_frame_resolution(parse_stats_frame_resolution(frame_step_seconds)?))
}

fn build_stats_timeline_event_collector(
    frame_step_seconds: Option<f32>,
    include_expected_goals: bool,
) -> PyResult<subtr_actor::StatsTimelineEventCollector> {
    let collector = subtr_actor::StatsTimelineEventCollector::new();
    let collector = if include_expected_goals {
        collector.with_expected_goals()
    } else {
        collector
    };
    Ok(collector.with_frame_resolution(parse_stats_frame_resolution(frame_step_seconds)?))
}

fn get_ndarray_with_info_for_type<'p, F>(
    py: Python<'p>,
    filepath: &Path,
    global_feature_adders: Option<Vec<String>>,
    player_feature_adders: Option<Vec<String>>,
    fps: f32,
) -> PyResult<(Py<PyAny>, Py<PyAny>)>
where
    F: TryFrom<f32> + Send + Sync + 'static + numpy::Element,
    <F as TryFrom<f32>>::Error: std::fmt::Debug,
{
    let (replay_meta_with_headers, rust_nd_array) = py.detach(|| {
        let mut collector =
            build_ndarray_collector::<F>(global_feature_adders, player_feature_adders)
                .map_err(handle_subtr_actor_exception)?;
        let replay = replay_from_filepath(filepath)?;

        FrameRateDecorator::new_from_fps(fps, &mut collector)
            .process_replay(&replay)
            .map_err(handle_frames_exception)?;

        let (replay_meta_with_headers, rust_nd_array) = collector
            .get_meta_and_ndarray()
            .map_err(handle_frames_exception)?;
        PyResult::Ok((replay_meta_with_headers, rust_nd_array))
    })?;

    let python_replay_meta = to_py_direct(py, &replay_meta_with_headers)?;
    py.detach(|| drop(replay_meta_with_headers));
    let python_nd_array = rust_nd_array.into_pyarray(py).into_any().unbind();

    Ok((python_replay_meta, python_nd_array))
}

/// Convert a replay file to a `numpy` ndarray with additional metadata in Python.
///
/// This function takes a replay file path, reads the file and processes it. It
/// constructs an ndarray with global and player features and collects metadata
/// about the replay. The constructed ndarray and metadata are then converted
/// into Python objects and returned.
///
/// The replay file processing can optionally be run at a different
/// frames-per-second (fps) rate. By default, it processes replays at 10 fps.
///
/// # Arguments
///
/// * `py`: A Python interpreter instance.
/// * `filepath`: A path to the replay file.
/// * `global_feature_adders`: An optional vector of global feature adders. Each
/// adder is a string that represents a feature to be added to the global
/// features ndarray.
/// * `player_feature_adders`: An optional vector of player feature adders. Each
/// adder is a string that represents a feature to be added to the player
/// features ndarray.
/// * `fps`: An optional float representing the frames-per-second to use when
/// processing the replay. Default is 10.0 fps.
///
/// Refer to the [struct definitions provided in the ndarray
/// collector](https://docs.rs/subtr-actor/latest/subtr_actor/collector/ndarray/index.html)
/// documentation for valid string names to use within the global_feature_adders
/// and player_feature_adders arguments. These strings correspond to the
/// features that will be added to the global and player ndarrays respectively.
///
///
/// # Returns
///
/// * A Python tuple containing metadata about the replay and the ndarray of
/// features. If there was an error reading the file or processing the replay,
/// this will be an Err variant with the Python error.
#[allow(clippy::useless_conversion)]
#[pyfunction]
#[pyo3(signature = (filepath, global_feature_adders=None, player_feature_adders=None, fps=None, dtype=None))]
fn get_ndarray_with_info_from_replay_filepath<'p>(
    py: Python<'p>,
    filepath: PathBuf,
    global_feature_adders: Option<Vec<String>>,
    player_feature_adders: Option<Vec<String>>,
    fps: Option<f32>,
    dtype: Option<String>,
) -> PyResult<Py<PyAny>> {
    let fps = parse_fps(fps)?;
    let dtype = parse_ndarray_dtype(dtype)?;

    let (python_replay_meta, python_nd_array) = match dtype {
        NDArrayDType::Float16 => {
            let (python_replay_meta, python_nd_array) = get_ndarray_with_info_for_type::<f32>(
                py,
                &filepath,
                global_feature_adders,
                player_feature_adders,
                fps,
            )?;
            let np = py.import("numpy")?;
            let float16 = np.getattr("float16")?;
            let casted_nd_array = python_nd_array
                .bind(py)
                .call_method1("astype", (float16,))?
                .unbind();
            Ok((python_replay_meta, casted_nd_array))
        }
        NDArrayDType::Float32 => get_ndarray_with_info_for_type::<f32>(
            py,
            &filepath,
            global_feature_adders,
            player_feature_adders,
            fps,
        ),
        NDArrayDType::Float64 => get_ndarray_with_info_for_type::<f64>(
            py,
            &filepath,
            global_feature_adders,
            player_feature_adders,
            fps,
        ),
    }?;

    Ok((python_replay_meta, python_nd_array)
        .into_pyobject(py)?
        .into_any()
        .unbind())
}

#[allow(clippy::result_large_err)]
fn build_ndarray_collector<F>(
    global_feature_adders: Option<Vec<String>>,
    player_feature_adders: Option<Vec<String>>,
) -> subtr_actor::SubtrActorResult<subtr_actor::NDArrayCollector<F>>
where
    F: TryFrom<f32> + Send + Sync + 'static,
    <F as TryFrom<f32>>::Error: std::fmt::Debug,
{
    let global_feature_adders = global_feature_adders.unwrap_or_else(|| {
        DEFAULT_GLOBAL_FEATURE_ADDERS
            .iter()
            .map(|i| i.to_string())
            .collect()
    });
    let player_feature_adders = player_feature_adders.unwrap_or_else(|| {
        DEFAULT_PLAYER_FEATURE_ADDERS
            .iter()
            .map(|i| i.to_string())
            .collect()
    });
    let global_feature_adders: Vec<&str> = global_feature_adders.iter().map(|s| &s[..]).collect();
    let player_feature_adders: Vec<&str> = player_feature_adders.iter().map(|s| &s[..]).collect();
    subtr_actor::NDArrayCollector::<F>::from_strings_typed(
        &global_feature_adders,
        &player_feature_adders,
    )
}

#[allow(clippy::useless_conversion)]
#[pyfunction]
#[pyo3(signature = (filepath, global_feature_adders=None, player_feature_adders=None))]
fn get_replay_meta<'p>(
    py: Python<'p>,
    filepath: PathBuf,
    global_feature_adders: Option<Vec<String>>,
    player_feature_adders: Option<Vec<String>>,
) -> PyResult<Py<PyAny>> {
    let replay_meta = py.detach(|| {
        let mut collector =
            build_ndarray_collector::<f32>(global_feature_adders, player_feature_adders)
                .map_err(handle_subtr_actor_exception)?;
        let replay = replay_from_filepath(&filepath)?;
        collector
            .process_and_get_meta_and_headers(&replay)
            .map_err(handle_frames_exception)
    })?;

    let py_meta = to_py_direct(py, &replay_meta)?;
    py.detach(|| drop(replay_meta));
    Ok(py_meta)
}

#[allow(clippy::useless_conversion)]
#[pyfunction]
#[pyo3(signature = (global_feature_adders=None, player_feature_adders=None))]
fn get_column_headers<'p>(
    py: Python<'p>,
    global_feature_adders: Option<Vec<String>>,
    player_feature_adders: Option<Vec<String>>,
) -> PyResult<Py<PyAny>> {
    let header_info = build_ndarray_collector::<f32>(global_feature_adders, player_feature_adders)
        .map_err(handle_subtr_actor_exception)?
        .get_column_headers();
    to_py_direct(py, &header_info)
}

#[allow(clippy::useless_conversion)]
#[pyfunction]
fn get_replay_frames_data<'p>(py: Python<'p>, filepath: PathBuf) -> PyResult<Py<PyAny>> {
    let replay_data = py.detach(|| {
        let replay = replay_from_filepath(&filepath)?;
        let mut processor = ReplayProcessor::new(&replay).map_err(handle_frames_exception)?;
        let mut replay_data_collector = ReplayDataCollector::new();

        processor
            .process_all(&mut [&mut replay_data_collector])
            .map_err(handle_frames_exception)?;

        replay_data_collector
            .into_replay_data(processor)
            .map_err(handle_frames_exception)
    })?;

    to_py_bulk_drop(py, replay_data)
}

#[allow(clippy::useless_conversion)]
#[pyfunction]
fn get_stats_module_names<'p>(py: Python<'p>) -> PyResult<Py<PyAny>> {
    Ok(PyList::new(py, subtr_actor::builtin_stats_module_names())?
        .into_any()
        .unbind())
}

#[allow(clippy::useless_conversion)]
#[pyfunction]
#[pyo3(signature = (filepath, frame_step_seconds=None, include_expected_goals=false))]
fn get_stats_events<'p>(
    py: Python<'p>,
    filepath: PathBuf,
    frame_step_seconds: Option<f32>,
    include_expected_goals: bool,
) -> PyResult<Py<PyAny>> {
    let events = py.detach(|| {
        let collector =
            build_stats_timeline_event_collector(frame_step_seconds, include_expected_goals)?;
        let replay = replay_from_filepath(&filepath)?;
        let timeline = collector
            .get_replay_stats_timeline_scaffold(&replay)
            .map_err(handle_subtr_actor_exception)?;
        PyResult::Ok(timeline.events)
    })?;

    let _gc_guard = PyGcGuard::disable(py)?;
    let mut cache = PyObjectCache::new(py);
    Ok(serialize_timeline_events_chunked(py, &mut cache, events)?
        .into_any()
        .unbind())
}

#[allow(clippy::useless_conversion)]
#[pyfunction]
#[pyo3(signature = (filepath, module_names=None))]
fn get_summed_stats<'p>(
    py: Python<'p>,
    filepath: PathBuf,
    module_names: Option<Vec<String>>,
) -> PyResult<Py<PyAny>> {
    let stats = py.detach(|| {
        let collector = build_stats_collector(module_names, None)?;
        let replay = replay_from_filepath(&filepath)?;
        collector
            .get_stats(&replay)
            .map_err(handle_subtr_actor_exception)
    })?;

    to_py_bulk_drop(py, stats)
}

#[allow(clippy::useless_conversion)]
#[pyfunction]
#[pyo3(signature = (filepath, module_names=None, frame_step_seconds=None))]
fn get_stats_snapshot_data<'p>(
    py: Python<'p>,
    filepath: PathBuf,
    module_names: Option<Vec<String>>,
    frame_step_seconds: Option<f32>,
) -> PyResult<Py<PyAny>> {
    let snapshot_data = py.detach(|| {
        let collector = build_stats_collector(module_names, frame_step_seconds)?;
        let replay = replay_from_filepath(&filepath)?;
        collector
            .get_snapshot_data(&replay)
            .map_err(handle_subtr_actor_exception)
    })?;

    snapshot_data_to_py(py, snapshot_data)
}

#[allow(clippy::useless_conversion)]
#[pyfunction]
#[pyo3(signature = (filepath, module_names=None, frame_step_seconds=None))]
fn get_stats_snapshot_columns<'p>(
    py: Python<'p>,
    filepath: PathBuf,
    module_names: Option<Vec<String>>,
    frame_step_seconds: Option<f32>,
) -> PyResult<Py<PyAny>> {
    let columnar_data = py.detach(|| {
        let collector = build_stats_collector(module_names, frame_step_seconds)?;
        let replay = replay_from_filepath(&filepath)?;
        collect_columnar_snapshot_data(collector, &replay).map_err(handle_subtr_actor_exception)
    })?;

    columnar_snapshot_data_to_py(py, columnar_data)
}

#[allow(clippy::useless_conversion)]
#[pyfunction]
#[pyo3(signature = (filepath, module_names=None, frame_step_seconds=None, include_expected_goals=false))]
fn get_stats_timeline<'p>(
    py: Python<'p>,
    filepath: PathBuf,
    module_names: Option<Vec<String>>,
    frame_step_seconds: Option<f32>,
    include_expected_goals: bool,
) -> PyResult<Py<PyAny>> {
    if module_names.is_some() {
        return Err(PyErr::new::<exceptions::PyValueError, _>(
            "module_names filtering is not supported by compact event stats timelines; use get_legacy_stats_timeline for filtered snapshot timelines",
        ));
    }

    let timeline = py.detach(|| {
        let collector =
            build_stats_timeline_event_collector(frame_step_seconds, include_expected_goals)?;
        let replay = replay_from_filepath(&filepath)?;
        collector
            .get_replay_stats_timeline_scaffold(&replay)
            .map_err(handle_subtr_actor_exception)
    })?;

    timeline_scaffold_to_py(py, timeline)
}

#[allow(clippy::useless_conversion)]
#[pyfunction]
#[pyo3(signature = (filepath, module_names=None, frame_step_seconds=None))]
fn get_legacy_stats_timeline<'p>(
    py: Python<'p>,
    filepath: PathBuf,
    module_names: Option<Vec<String>>,
    frame_step_seconds: Option<f32>,
) -> PyResult<Py<PyAny>> {
    let timeline = py.detach(|| {
        let collector = build_stats_collector(module_names, frame_step_seconds)?;
        let replay = replay_from_filepath(&filepath)?;
        collector
            .get_legacy_replay_stats_timeline(&replay)
            .map_err(handle_subtr_actor_exception)
    })?;

    legacy_timeline_to_py(py, timeline)
}
