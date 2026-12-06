//! Hash collections used throughout the crate.
//!
//! These use the Fx hasher rather than SipHash. Keys are player ids, actor ids
//! and other small replay values, and SipHash was a large share of per-frame
//! stats time.

pub use rustc_hash::FxBuildHasher;

pub type HashMap<K, V> = std::collections::HashMap<K, V, FxBuildHasher>;
pub type HashSet<T> = std::collections::HashSet<T, FxBuildHasher>;
