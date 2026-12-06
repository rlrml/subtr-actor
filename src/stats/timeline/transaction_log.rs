//! Keyed differential store for stats-timeline events.
//!
//! Each projection of the timeline (interim capture or `finish`) produces the
//! full current event set. [`TimelineTransactionLog`] diffs that set against
//! its previous state, appends one [`EventTransaction`] per change, and
//! enforces the lifecycle invariants that make incremental emission sound:
//!
//! - a [`Finalized`](EventLifecycle::Finalized) event's content never changes
//!   and it never disappears from a later projection;
//! - a [`Confirmed`](EventLifecycle::Confirmed) event never disappears from a
//!   later projection (it may only be revised or finalized).
//!
//! Violations are loud bugs, not accepted churn: in debug builds (and
//! therefore under `cargo test`) they surface as a [`SubtrActorError`] that
//! propagates out of the analysis graph the same way any node error does. In
//! release builds they are logged via `log::warn!` and the latest projection is
//! accepted, so a production live consumer degrades to eventually-consistent
//! output instead of aborting a match. Callers can also override this default
//! policy explicitly via [`TimelineTransactionLog::apply_projection_with_policy`]
//! or [`crate::AnalysisGraph::set_event_invariant_policy`].

use crate::util::hash::{HashMap, HashSet};
use std::fmt;

use serde::Serialize;
use serde::ser;

use crate::{Event, EventLifecycle, SubtrActorError, SubtrActorErrorVariant, SubtrActorResult};

/// One change to the reduced timeline-event view.
///
/// `seq` is the transaction's position in its log: assigned monotonically at
/// append time, strictly increasing, and never reused — a consumer can order,
/// deduplicate, or resume from transactions by `seq` alone.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "kind", content = "payload", rename_all = "snake_case")]
pub enum EventTransaction {
    /// A new event appeared, or an existing `meta.id`'s content was revised
    /// (including the `Confirmed` -> `Finalized` transition, which is visible
    /// in the carried event's `meta.lifecycle`).
    Upsert { seq: u64, event: Box<Event> },
    /// The event with this id was removed from the view. Nothing emits this
    /// today — it exists as a documented escape hatch (it is also the
    /// release-mode accept-latest fallback for an event that illegally
    /// vanished) — but consumers must handle it.
    Retract { seq: u64, id: String },
}

impl EventTransaction {
    /// The `meta.id` this transaction is about.
    pub fn event_id(&self) -> &str {
        match self {
            EventTransaction::Upsert { event, .. } => &event.meta.id,
            EventTransaction::Retract { id, .. } => id,
        }
    }

    /// The transaction's monotonic position in its log.
    pub fn seq(&self) -> u64 {
        match self {
            EventTransaction::Upsert { seq, .. } | EventTransaction::Retract { seq, .. } => *seq,
        }
    }
}

/// How [`TimelineTransactionLog::apply_projection_with_policy`] reacts to an
/// invariant violation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InvariantViolationPolicy {
    /// Return a [`SubtrActorError`] without recording any change from the
    /// offending projection (debug/test behavior).
    Error,
    /// Log the violation with `log::warn!` and accept the latest projection anyway
    /// (release behavior): a changed finalized event is upserted, a vanished
    /// event is retracted.
    AcceptLatest,
}

/// Differential store over successive full projections of the timeline event
/// set, keyed by `meta.id`.
///
/// The log is append-only; consumers keep their own cursor and read new
/// entries with [`transactions_since`](Self::transactions_since). The reduced
/// current view (the latest accepted projection) is what
/// `StatsTimelineEventsState::events` holds.
#[derive(Debug, Clone, Default)]
pub struct TimelineTransactionLog {
    /// Latest accepted version of each event, by `meta.id`.
    current: HashMap<String, CurrentEvent>,
    /// Number of current events per stream.
    stream_counts: HashMap<String, usize>,
    /// Bumped by every projection; marks which current events it contained.
    projection_generation: u64,
    /// Append-only change log.
    transactions: Vec<EventTransaction>,
}

#[derive(Debug, Clone)]
struct CurrentEvent {
    // Boxed so growing the map moves pointers rather than whole events.
    event: Box<Event>,
    seen_in_projection: u64,
}

impl TimelineTransactionLog {
    pub fn new() -> Self {
        Self::default()
    }

    /// Build-dependent default invariant policy: strict (`Error`) in debug
    /// builds, tolerant (`AcceptLatest`) in release builds.
    pub fn default_policy() -> InvariantViolationPolicy {
        if cfg!(debug_assertions) {
            InvariantViolationPolicy::Error
        } else {
            InvariantViolationPolicy::AcceptLatest
        }
    }

    /// Diffs `projection` (the full current event set) against the previous
    /// projection, appending transactions and enforcing the lifecycle
    /// invariants. Violations follow the build-dependent policy documented on
    /// the module: error in debug builds, log-and-accept in release builds.
    pub fn apply_projection(&mut self, projection: &[Event]) -> SubtrActorResult<()> {
        self.apply_projection_with_policy(projection, Self::default_policy())
    }

    /// [`apply_projection_with_policy`](Self::apply_projection_with_policy)
    /// for a projection that covers only the streams accepted by `in_scope`:
    /// current events on other streams are left untouched instead of being
    /// treated as vanished.
    pub fn apply_projection_for_streams_with_policy(
        &mut self,
        projection: &[Event],
        policy: InvariantViolationPolicy,
        in_scope: impl Fn(&str) -> bool,
    ) -> SubtrActorResult<()> {
        self.apply_scoped_projection(projection, policy, in_scope)
    }

    /// [`apply_projection`](Self::apply_projection) with an explicit violation
    /// policy (exposed so tests can exercise the release-mode accept-latest
    /// path from a debug build).
    pub fn apply_projection_with_policy(
        &mut self,
        projection: &[Event],
        policy: InvariantViolationPolicy,
    ) -> SubtrActorResult<()> {
        self.apply_scoped_projection(projection, policy, |_| true)
    }

    fn apply_scoped_projection(
        &mut self,
        projection: &[Event],
        policy: InvariantViolationPolicy,
        in_scope: impl Fn(&str) -> bool,
    ) -> SubtrActorResult<()> {
        match self.changed_events_without_violations(projection, &in_scope) {
            Some(changed) => {
                for index in changed {
                    self.upsert(&projection[index]);
                }
                Ok(())
            }
            None => self.apply_scoped_projection_checked(projection, policy, in_scope),
        }
    }

    /// The indices of the projection's new or changed events, or `None` when
    /// the projection breaks an invariant (and needs the full checked path).
    /// One lookup and one comparison per event: each current event is stamped
    /// with the projection that contained it, and per-stream counts tell
    /// whether any in-scope event was left out.
    fn changed_events_without_violations(
        &mut self,
        projection: &[Event],
        in_scope: &impl Fn(&str) -> bool,
    ) -> Option<Vec<usize>> {
        self.projection_generation += 1;
        let generation = self.projection_generation;
        let mut changed = Vec::new();
        let mut new_ids = HashSet::default();
        let mut seen_in_scope = 0;
        for (index, event) in projection.iter().enumerate() {
            match self.current.get_mut(&event.meta.id) {
                Some(current) => {
                    if current.seen_in_projection == generation {
                        return None;
                    }
                    current.seen_in_projection = generation;
                    if in_scope(&current.event.meta.stream) {
                        seen_in_scope += 1;
                    }
                    if !events_equal_nan_safe(&current.event, event) {
                        if current.event.meta.lifecycle == EventLifecycle::Finalized {
                            return None;
                        }
                        changed.push(index);
                    }
                }
                None => {
                    if !new_ids.insert(event.meta.id.as_str()) {
                        return None;
                    }
                    changed.push(index);
                }
            }
        }
        let current_in_scope: usize = self
            .stream_counts
            .iter()
            .filter(|(stream, _)| in_scope(stream))
            .map(|(_, count)| count)
            .sum();
        (current_in_scope == seen_in_scope).then_some(changed)
    }

    fn upsert(&mut self, event: &Event) {
        let previous = self.current.insert(
            event.meta.id.clone(),
            CurrentEvent {
                event: Box::new(event.clone()),
                seen_in_projection: self.projection_generation,
            },
        );
        match previous {
            Some(previous) if previous.event.meta.stream == event.meta.stream => {}
            previous => {
                if let Some(previous) = previous {
                    self.decrement_stream_count(&previous.event.meta.stream);
                }
                *self
                    .stream_counts
                    .entry(event.meta.stream.clone())
                    .or_default() += 1;
            }
        }
        let seq = self.transactions.len() as u64;
        self.transactions.push(EventTransaction::Upsert {
            seq,
            event: Box::new(event.clone()),
        });
    }

    fn decrement_stream_count(&mut self, stream: &str) {
        if let Some(count) = self.stream_counts.get_mut(stream) {
            *count -= 1;
            if *count == 0 {
                self.stream_counts.remove(stream);
            }
        }
    }

    fn apply_scoped_projection_checked(
        &mut self,
        projection: &[Event],
        policy: InvariantViolationPolicy,
        in_scope: impl Fn(&str) -> bool,
    ) -> SubtrActorResult<()> {
        // Validate the whole projection before recording anything, so the
        // error policy rejects an invalid projection atomically instead of
        // half-applying it.
        let mut projected_ids: HashSet<&str> =
            HashSet::with_capacity_and_hasher(projection.len(), Default::default());
        for event in projection {
            if !projected_ids.insert(event.meta.id.as_str()) {
                self.violation(
                    policy,
                    format!("projection contains duplicate event id {:?}", event.meta.id),
                )?;
            }
            if let Some(previous) = self.current_event(&event.meta.id)
                && previous.meta.lifecycle == EventLifecycle::Finalized
                && !events_equal_nan_safe(previous, event)
            {
                self.violation(
                    policy,
                    format!(
                        "finalized event {:?} changed content in a later projection",
                        event.meta.id
                    ),
                )?;
            }
        }
        let vanished: Vec<String> = self
            .current
            .iter()
            .filter(|(id, current)| {
                !projected_ids.contains(id.as_str()) && in_scope(&current.event.meta.stream)
            })
            .map(|(id, _)| id.clone())
            .collect();
        for id in &vanished {
            let lifecycle = self.current[id].event.meta.lifecycle;
            self.violation(
                policy,
                format!("{lifecycle:?} event {id:?} disappeared from a later projection"),
            )?;
        }

        // Record the accepted projection. Under the error policy this point is
        // only reached when there were no violations; under accept-latest the
        // projection wins wholesale (vanished events are retracted).
        let mut vanished = vanished;
        vanished.sort_unstable();
        for id in vanished {
            if let Some(removed) = self.current.remove(&id) {
                self.decrement_stream_count(&removed.event.meta.stream);
            }
            let seq = self.transactions.len() as u64;
            self.transactions
                .push(EventTransaction::Retract { seq, id });
        }
        for event in projection {
            let changed = self
                .current_event(&event.meta.id)
                .is_none_or(|previous| !events_equal_nan_safe(previous, event));
            if changed {
                self.upsert(event);
            }
        }
        Ok(())
    }

    /// Total number of transactions appended so far. A consumer that has read
    /// everything up to a previously observed count can pass that count to
    /// [`transactions_since`](Self::transactions_since) to get only the new
    /// entries. Because [`EventTransaction::seq`] is the append position, this
    /// is also one past the last appended `seq`.
    pub fn transaction_count(&self) -> usize {
        self.transactions.len()
    }

    /// The transactions appended after the first `seen` (a count previously
    /// returned by [`transaction_count`](Self::transaction_count); values past
    /// the end yield an empty slice).
    pub fn transactions_since(&self, seen: usize) -> &[EventTransaction] {
        &self.transactions[seen.min(self.transactions.len())..]
    }

    /// Every transaction appended since the log was created.
    pub fn transactions(&self) -> &[EventTransaction] {
        &self.transactions
    }

    /// The latest accepted version of `id`, if it is currently in the view.
    pub fn current_event(&self, id: &str) -> Option<&Event> {
        self.current.get(id).map(|current| &*current.event)
    }

    /// The reduced current view, sorted chronologically (start time, then
    /// stream, then id — the same order the finish-time
    /// `StatsTimelineEventsState::events` list uses).
    pub fn current_events(&self) -> Vec<&Event> {
        let mut events: Vec<&Event> = self
            .current
            .values()
            .map(|current| &*current.event)
            .collect();
        events.sort_by(|left, right| chronological_event_order(left, right));
        events
    }

    /// Number of events in the reduced current view.
    pub fn current_len(&self) -> usize {
        self.current.len()
    }

    /// Handles one invariant violation according to `policy`: `Error` returns
    /// (aborting the projection before it was recorded), `AcceptLatest` logs
    /// and lets the caller proceed.
    fn violation(&self, policy: InvariantViolationPolicy, message: String) -> SubtrActorResult<()> {
        match policy {
            InvariantViolationPolicy::Error => SubtrActorError::new_result(
                SubtrActorErrorVariant::TimelineEventInvariantViolation(message),
            ),
            InvariantViolationPolicy::AcceptLatest => {
                log::warn!(
                    "subtr-actor: timeline invariant violation (accepting latest): {message}"
                );
                Ok(())
            }
        }
    }
}

/// The order of [`TimelineTransactionLog::current_events`]: start time, then
/// stream, then id.
pub fn chronological_event_order(left: &Event, right: &Event) -> std::cmp::Ordering {
    left.meta
        .timing
        .start()
        .1
        .total_cmp(&right.meta.timing.start().1)
        .then_with(|| left.meta.stream.cmp(&right.meta.stream))
        .then_with(|| left.meta.id.cmp(&right.meta.id))
}

/// NaN-safe structural equality for [`Event`].
///
/// Uses the zero-allocation `PartialEq` fast path first, then falls back to a
/// canonical serde encoding that treats `NaN == NaN` and `-0.0 == 0.0` while
/// keeping `Some(NaN)` distinct from `None` and finite floats.
fn events_equal_nan_safe(left: &Event, right: &Event) -> bool {
    if left == right {
        return true;
    }
    match (canonical_event_bytes(left), canonical_event_bytes(right)) {
        (Ok(left_bytes), Ok(right_bytes)) => left_bytes == right_bytes,
        _ => false,
    }
}

fn canonical_event_bytes(event: &Event) -> Result<Vec<u8>, CanonicalSerializeError> {
    let mut serializer = CanonicalByteSerializer {
        bytes: Vec::with_capacity(256),
    };
    event.serialize(&mut serializer)?;
    Ok(serializer.bytes)
}

#[derive(Debug)]
struct CanonicalSerializeError(String);

impl fmt::Display for CanonicalSerializeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for CanonicalSerializeError {}

impl ser::Error for CanonicalSerializeError {
    fn custom<T: fmt::Display>(msg: T) -> Self {
        Self(msg.to_string())
    }
}

struct CanonicalByteSerializer {
    bytes: Vec<u8>,
}

impl CanonicalByteSerializer {
    fn push_tag(&mut self, tag: u8) {
        self.bytes.push(tag);
    }

    fn push_len(&mut self, len: usize) {
        self.bytes.extend_from_slice(&(len as u64).to_le_bytes());
    }

    fn push_str_bytes(&mut self, value: &str) {
        self.push_len(value.len());
        self.bytes.extend_from_slice(value.as_bytes());
    }
}

impl ser::Serializer for &mut CanonicalByteSerializer {
    type Ok = ();
    type Error = CanonicalSerializeError;
    type SerializeSeq = Self;
    type SerializeTuple = Self;
    type SerializeTupleStruct = Self;
    type SerializeTupleVariant = Self;
    type SerializeMap = Self;
    type SerializeStruct = Self;
    type SerializeStructVariant = Self;

    fn serialize_bool(self, v: bool) -> Result<(), Self::Error> {
        self.push_tag(1);
        self.bytes.push(u8::from(v));
        Ok(())
    }

    fn serialize_i8(self, v: i8) -> Result<(), Self::Error> {
        self.push_tag(2);
        self.bytes.extend_from_slice(&v.to_le_bytes());
        Ok(())
    }

    fn serialize_i16(self, v: i16) -> Result<(), Self::Error> {
        self.push_tag(3);
        self.bytes.extend_from_slice(&v.to_le_bytes());
        Ok(())
    }

    fn serialize_i32(self, v: i32) -> Result<(), Self::Error> {
        self.push_tag(4);
        self.bytes.extend_from_slice(&v.to_le_bytes());
        Ok(())
    }

    fn serialize_i64(self, v: i64) -> Result<(), Self::Error> {
        self.push_tag(5);
        self.bytes.extend_from_slice(&v.to_le_bytes());
        Ok(())
    }

    fn serialize_i128(self, v: i128) -> Result<(), Self::Error> {
        self.push_tag(6);
        self.bytes.extend_from_slice(&v.to_le_bytes());
        Ok(())
    }

    fn serialize_u8(self, v: u8) -> Result<(), Self::Error> {
        self.push_tag(7);
        self.bytes.push(v);
        Ok(())
    }

    fn serialize_u16(self, v: u16) -> Result<(), Self::Error> {
        self.push_tag(8);
        self.bytes.extend_from_slice(&v.to_le_bytes());
        Ok(())
    }

    fn serialize_u32(self, v: u32) -> Result<(), Self::Error> {
        self.push_tag(9);
        self.bytes.extend_from_slice(&v.to_le_bytes());
        Ok(())
    }

    fn serialize_u64(self, v: u64) -> Result<(), Self::Error> {
        self.push_tag(10);
        self.bytes.extend_from_slice(&v.to_le_bytes());
        Ok(())
    }

    fn serialize_u128(self, v: u128) -> Result<(), Self::Error> {
        self.push_tag(11);
        self.bytes.extend_from_slice(&v.to_le_bytes());
        Ok(())
    }

    fn serialize_f32(self, v: f32) -> Result<(), Self::Error> {
        self.push_tag(12);
        let bits = if v.is_nan() {
            f32::NAN.to_bits()
        } else if v == 0.0 {
            0.0f32.to_bits()
        } else {
            v.to_bits()
        };
        self.bytes.extend_from_slice(&bits.to_le_bytes());
        Ok(())
    }

    fn serialize_f64(self, v: f64) -> Result<(), Self::Error> {
        self.push_tag(13);
        let bits = if v.is_nan() {
            f64::NAN.to_bits()
        } else if v == 0.0 {
            0.0f64.to_bits()
        } else {
            v.to_bits()
        };
        self.bytes.extend_from_slice(&bits.to_le_bytes());
        Ok(())
    }

    fn serialize_char(self, v: char) -> Result<(), Self::Error> {
        self.push_tag(14);
        self.bytes.extend_from_slice(&(v as u32).to_le_bytes());
        Ok(())
    }

    fn serialize_str(self, v: &str) -> Result<(), Self::Error> {
        self.push_tag(15);
        self.push_str_bytes(v);
        Ok(())
    }

    fn serialize_bytes(self, v: &[u8]) -> Result<(), Self::Error> {
        self.push_tag(16);
        self.push_len(v.len());
        self.bytes.extend_from_slice(v);
        Ok(())
    }

    fn serialize_none(self) -> Result<(), Self::Error> {
        self.push_tag(17);
        Ok(())
    }

    fn serialize_some<T: ?Sized + Serialize>(self, value: &T) -> Result<(), Self::Error> {
        self.push_tag(18);
        value.serialize(self)
    }

    fn serialize_unit(self) -> Result<(), Self::Error> {
        self.push_tag(19);
        Ok(())
    }

    fn serialize_unit_struct(self, name: &'static str) -> Result<(), Self::Error> {
        self.push_tag(20);
        self.push_str_bytes(name);
        Ok(())
    }

    fn serialize_unit_variant(
        self,
        name: &'static str,
        variant_index: u32,
        variant: &'static str,
    ) -> Result<(), Self::Error> {
        self.push_tag(21);
        self.push_str_bytes(name);
        self.bytes.extend_from_slice(&variant_index.to_le_bytes());
        self.push_str_bytes(variant);
        Ok(())
    }

    fn serialize_newtype_struct<T: ?Sized + Serialize>(
        self,
        name: &'static str,
        value: &T,
    ) -> Result<(), Self::Error> {
        self.push_tag(22);
        self.push_str_bytes(name);
        value.serialize(self)
    }

    fn serialize_newtype_variant<T: ?Sized + Serialize>(
        self,
        name: &'static str,
        variant_index: u32,
        variant: &'static str,
        value: &T,
    ) -> Result<(), Self::Error> {
        self.push_tag(23);
        self.push_str_bytes(name);
        self.bytes.extend_from_slice(&variant_index.to_le_bytes());
        self.push_str_bytes(variant);
        value.serialize(self)
    }

    fn serialize_seq(self, _len: Option<usize>) -> Result<Self::SerializeSeq, Self::Error> {
        self.push_tag(24);
        Ok(self)
    }

    fn serialize_tuple(self, len: usize) -> Result<Self::SerializeTuple, Self::Error> {
        self.push_tag(25);
        self.push_len(len);
        Ok(self)
    }

    fn serialize_tuple_struct(
        self,
        name: &'static str,
        len: usize,
    ) -> Result<Self::SerializeTupleStruct, Self::Error> {
        self.push_tag(26);
        self.push_str_bytes(name);
        self.push_len(len);
        Ok(self)
    }

    fn serialize_tuple_variant(
        self,
        name: &'static str,
        variant_index: u32,
        variant: &'static str,
        len: usize,
    ) -> Result<Self::SerializeTupleVariant, Self::Error> {
        self.push_tag(27);
        self.push_str_bytes(name);
        self.bytes.extend_from_slice(&variant_index.to_le_bytes());
        self.push_str_bytes(variant);
        self.push_len(len);
        Ok(self)
    }

    fn serialize_map(self, _len: Option<usize>) -> Result<Self::SerializeMap, Self::Error> {
        self.push_tag(28);
        Ok(self)
    }

    fn serialize_struct(
        self,
        name: &'static str,
        len: usize,
    ) -> Result<Self::SerializeStruct, Self::Error> {
        self.push_tag(29);
        self.push_str_bytes(name);
        self.push_len(len);
        Ok(self)
    }

    fn serialize_struct_variant(
        self,
        name: &'static str,
        variant_index: u32,
        variant: &'static str,
        len: usize,
    ) -> Result<Self::SerializeStructVariant, Self::Error> {
        self.push_tag(30);
        self.push_str_bytes(name);
        self.bytes.extend_from_slice(&variant_index.to_le_bytes());
        self.push_str_bytes(variant);
        self.push_len(len);
        Ok(self)
    }
}

impl ser::SerializeSeq for &mut CanonicalByteSerializer {
    type Ok = ();
    type Error = CanonicalSerializeError;

    fn serialize_element<T: ?Sized + Serialize>(&mut self, value: &T) -> Result<(), Self::Error> {
        self.push_tag(31);
        value.serialize(&mut **self)
    }

    fn end(self) -> Result<(), Self::Error> {
        self.push_tag(32);
        Ok(())
    }
}

impl ser::SerializeTuple for &mut CanonicalByteSerializer {
    type Ok = ();
    type Error = CanonicalSerializeError;

    fn serialize_element<T: ?Sized + Serialize>(&mut self, value: &T) -> Result<(), Self::Error> {
        value.serialize(&mut **self)
    }

    fn end(self) -> Result<(), Self::Error> {
        self.push_tag(33);
        Ok(())
    }
}

impl ser::SerializeTupleStruct for &mut CanonicalByteSerializer {
    type Ok = ();
    type Error = CanonicalSerializeError;

    fn serialize_field<T: ?Sized + Serialize>(&mut self, value: &T) -> Result<(), Self::Error> {
        value.serialize(&mut **self)
    }

    fn end(self) -> Result<(), Self::Error> {
        self.push_tag(34);
        Ok(())
    }
}

impl ser::SerializeTupleVariant for &mut CanonicalByteSerializer {
    type Ok = ();
    type Error = CanonicalSerializeError;

    fn serialize_field<T: ?Sized + Serialize>(&mut self, value: &T) -> Result<(), Self::Error> {
        value.serialize(&mut **self)
    }

    fn end(self) -> Result<(), Self::Error> {
        self.push_tag(35);
        Ok(())
    }
}

impl ser::SerializeMap for &mut CanonicalByteSerializer {
    type Ok = ();
    type Error = CanonicalSerializeError;

    fn serialize_key<T: ?Sized + Serialize>(&mut self, key: &T) -> Result<(), Self::Error> {
        self.push_tag(36);
        key.serialize(&mut **self)
    }

    fn serialize_value<T: ?Sized + Serialize>(&mut self, value: &T) -> Result<(), Self::Error> {
        self.push_tag(37);
        value.serialize(&mut **self)
    }

    fn end(self) -> Result<(), Self::Error> {
        self.push_tag(38);
        Ok(())
    }
}

impl ser::SerializeStruct for &mut CanonicalByteSerializer {
    type Ok = ();
    type Error = CanonicalSerializeError;

    fn serialize_field<T: ?Sized + Serialize>(
        &mut self,
        key: &'static str,
        value: &T,
    ) -> Result<(), Self::Error> {
        self.push_str_bytes(key);
        value.serialize(&mut **self)
    }

    fn end(self) -> Result<(), Self::Error> {
        self.push_tag(39);
        Ok(())
    }
}

impl ser::SerializeStructVariant for &mut CanonicalByteSerializer {
    type Ok = ();
    type Error = CanonicalSerializeError;

    fn serialize_field<T: ?Sized + Serialize>(
        &mut self,
        key: &'static str,
        value: &T,
    ) -> Result<(), Self::Error> {
        self.push_str_bytes(key);
        value.serialize(&mut **self)
    }

    fn end(self) -> Result<(), Self::Error> {
        self.push_tag(40);
        Ok(())
    }
}

#[cfg(test)]
#[path = "transaction_log_tests.rs"]
mod tests;
