use super::*;
use crate::util::debug_key::cmp_player_ids;

/// A span of game time during which a single player held one categorical state of
/// one positioning facet (field third, ball-relative depth, rotation role, ...).
///
/// Every player-facet event stream shares this envelope; only the `state` payload
/// differs per facet. Spans tile the player's tracked time contiguously: a span
/// covers `(time, end_time]` and `duration` is the exact f32 sum of the per-frame
/// (or sub-frame) contributions, so summing `duration` per state reproduces the
/// exported per-state time totals. Frames whose motion crosses a state boundary
/// are split at the crossing point into sub-frame spans instead of being
/// annotated with fraction fields.
#[derive(Debug, Clone, PartialEq, Serialize, ts_rs::TS)]
#[ts(export)]
pub struct PlayerStateSpan<S> {
    pub time: f32,
    pub frame: usize,
    pub end_time: f32,
    pub end_frame: usize,
    pub duration: f32,
    #[ts(as = "crate::interop::ts_bindings::RemoteIdTs")]
    pub player: PlayerId,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub player_position: Option<[f32; 3]>,
    pub is_team_0: bool,
    pub state: S,
}

/// Builds coalesced [`PlayerStateSpan`] streams for one facet: consecutive
/// same-state contributions per player extend the open span, a state change
/// closes it, and an explicit `close` (the facet stopped applying to the
/// player) ends the span so a later resumption starts fresh.
///
/// Open spans are kept sorted by [`cmp_player_ids`] so `open_events`,
/// `close_all`, and `projected_events` require no per-frame sorting.
#[derive(Debug, Clone)]
pub struct PlayerSpanTracker<S> {
    open: Vec<PlayerStateSpan<S>>,
    closed: EventStream<PlayerStateSpan<S>>,
}

impl<S> Default for PlayerSpanTracker<S> {
    fn default() -> Self {
        Self {
            open: Vec::new(),
            closed: EventStream::default(),
        }
    }
}

impl<S: Clone + PartialEq> PlayerSpanTracker<S> {
    pub fn begin_update(&mut self) {
        self.closed.begin_update();
    }

    /// Record that `player` held `state` over `(start_time, end_time]` within
    /// `frame_number`, contributing `duration` seconds.
    #[allow(clippy::too_many_arguments)]
    pub fn record(
        &mut self,
        frame_number: usize,
        start_time: f32,
        end_time: f32,
        duration: f32,
        player: &PlayerId,
        player_position: Option<[f32; 3]>,
        is_team_0: bool,
        state: S,
    ) {
        if let Some(open) = self.open.iter_mut().find(|span| &span.player == player) {
            if open.state == state {
                open.end_time = end_time;
                open.end_frame = frame_number;
                open.duration += duration;
                open.player_position = player_position;
                return;
            }
            let span = PlayerStateSpan {
                time: start_time,
                frame: frame_number,
                end_time,
                end_frame: frame_number,
                duration,
                player: player.clone(),
                player_position,
                is_team_0,
                state,
            };
            let previous = std::mem::replace(open, span);
            self.closed.push(previous);
            return;
        }
        let span = PlayerStateSpan {
            time: start_time,
            frame: frame_number,
            end_time,
            end_frame: frame_number,
            duration,
            player: player.clone(),
            player_position,
            is_team_0,
            state,
        };
        let insert_idx = self
            .open
            .binary_search_by(|existing| cmp_player_ids(&existing.player, &span.player))
            .unwrap_or_else(|idx| idx);
        self.open.insert(insert_idx, span);
    }

    pub fn close(&mut self, player: &PlayerId) {
        if let Some(index) = self.open.iter().position(|span| &span.player == player) {
            let span = self.open.remove(index);
            self.closed.push(span);
        }
    }

    pub fn close_all(&mut self) {
        if !self.open.is_empty() {
            self.closed.extend(self.open.drain(..));
        }
    }

    /// Spans already closed by a state change or facet gap.
    pub fn events(&self) -> &[PlayerStateSpan<S>] {
        self.closed.all()
    }

    /// Spans closed during the current update (since the last `begin_update`).
    pub fn new_events(&self) -> &[PlayerStateSpan<S>] {
        self.closed.new_events()
    }

    /// All spans including still-open ones with their duration so far.
    pub fn projected_events(&self) -> Vec<PlayerStateSpan<S>> {
        let mut events = Vec::with_capacity(self.closed.all().len() + self.open.len());
        events.extend_from_slice(self.closed.all());
        events.extend(self.open.iter().cloned());
        events
    }

    /// The still-open spans, in the order `projected_events` appends them.
    pub fn open_events(&self) -> Vec<&PlayerStateSpan<S>> {
        self.open.iter().collect()
    }

    /// Zero-allocation slice view of the still-open spans in canonical player order.
    pub(crate) fn open_events_slice(&self) -> &[PlayerStateSpan<S>] {
        &self.open
    }

    /// Like [`projected_events`](Self::projected_events), but each span is
    /// paired with whether it is closed (an open span's end/duration/position
    /// still advance every frame), and the merged list is stable-ordered by
    /// player.
    ///
    /// This ordering is a pure function of the tracker's state and is
    /// invariant across projection cadences: within one player, closed spans
    /// keep their per-player commit order (a player's spans close in the order
    /// they opened) and the at-most-one open span comes last, so the stable
    /// per-player sort yields (player, per-player commit order) whether a span
    /// is observed while still open or only after it closed. The raw merged
    /// order (all closed spans in cross-player close order, then open spans)
    /// does *not* have that property, which is why identity-sensitive
    /// consumers use this accessor.
    pub fn projected_events_by_player(&self) -> Vec<(PlayerStateSpan<S>, bool)> {
        let mut events: Vec<(PlayerStateSpan<S>, bool)> =
            Vec::with_capacity(self.closed.all().len() + self.open.len());
        events.extend(self.closed.all().iter().map(|span| (span.clone(), true)));
        events.extend(self.open.iter().map(|span| (span.clone(), false)));
        events.sort_by(|(left, _), (right, _)| cmp_player_ids(&left.player, &right.player));
        events
    }
}

/// Inline stack storage for up to 3 scalar state segments (covering 2-region
/// and 3-region partitions without per-frame heap allocations).
#[derive(Debug, Clone, Copy)]
pub(crate) struct ScalarStateSegments<S: Copy> {
    items: [Option<(S, f32)>; 3],
    len: u8,
}

impl<S: Copy> Default for ScalarStateSegments<S> {
    fn default() -> Self {
        Self {
            items: [None; 3],
            len: 0,
        }
    }
}

impl<S: Copy> ScalarStateSegments<S> {
    pub(crate) fn is_empty(&self) -> bool {
        self.len == 0
    }

    fn push(&mut self, item: (S, f32)) {
        let idx = usize::from(self.len);
        self.items[idx] = Some(item);
        self.len += 1;
    }

    pub(crate) fn iter(&self) -> impl Iterator<Item = (S, f32)> + '_ {
        self.items[..usize::from(self.len)]
            .iter()
            .filter_map(|item| *item)
    }
}

/// Stack-allocated variant of [`scalar_state_segments`] for partitions with at
/// most 3 regions (`states.len() <= 3`).
pub(crate) fn scalar_state_segments_inline<S: Copy>(
    start: f32,
    end: f32,
    thresholds: &[f32],
    states: &[S],
) -> ScalarStateSegments<S> {
    debug_assert_eq!(states.len(), thresholds.len() + 1);
    debug_assert!(states.len() <= 3);
    let mut segments = ScalarStateSegments::default();
    if !start.is_finite() || !end.is_finite() {
        return segments;
    }
    let region = |value: f32| -> usize { thresholds.iter().take_while(|&&t| value >= t).count() };
    let start_region = region(start);
    let end_region = region(end);
    if (end - start).abs() <= f32::EPSILON || start_region == end_region {
        segments.push((states[start_region], 1.0));
        return segments;
    }
    let direction: isize = if end > start { 1 } else { -1 };
    let mut current_region = start_region;
    let mut previous_t = 0.0f32;
    while current_region != end_region {
        let crossing = if direction > 0 {
            thresholds[current_region]
        } else {
            thresholds[current_region - 1]
        };
        let t = ((crossing - start) / (end - start)).clamp(0.0, 1.0);
        segments.push((states[current_region], (t - previous_t).max(0.0)));
        previous_t = t;
        current_region = (current_region as isize + direction) as usize;
    }
    segments.push((states[end_region], (1.0 - previous_t).max(0.0)));
    segments
}

/// Ordered `(state, fraction)` segments of a frame whose scalar moves linearly
/// from `start` to `end`, classified against the half-open regions delimited by
/// `thresholds` (ascending): region `i` is `[thresholds[i-1], thresholds[i])`.
/// Fractions sum to 1 so `fraction * dt` per segment tiles the frame exactly.
#[cfg_attr(not(test), allow(dead_code))]
pub(crate) fn scalar_state_segments<S: Copy>(
    start: f32,
    end: f32,
    thresholds: &[f32],
    states: &[S],
) -> Vec<(S, f32)> {
    debug_assert_eq!(states.len(), thresholds.len() + 1);
    if !start.is_finite() || !end.is_finite() {
        return Vec::new();
    }
    let region = |value: f32| -> usize { thresholds.iter().take_while(|&&t| value >= t).count() };
    let start_region = region(start);
    let end_region = region(end);
    if (end - start).abs() <= f32::EPSILON || start_region == end_region {
        return vec![(states[start_region], 1.0)];
    }
    let direction: isize = if end > start { 1 } else { -1 };
    let mut segments = Vec::new();
    let mut current_region = start_region;
    let mut previous_t = 0.0f32;
    while current_region != end_region {
        let crossing = if direction > 0 {
            thresholds[current_region]
        } else {
            thresholds[current_region - 1]
        };
        let t = ((crossing - start) / (end - start)).clamp(0.0, 1.0);
        segments.push((states[current_region], (t - previous_t).max(0.0)));
        previous_t = t;
        current_region = (current_region as isize + direction) as usize;
    }
    segments.push((states[end_region], (1.0 - previous_t).max(0.0)));
    segments
}

#[cfg(test)]
#[path = "player_state_span_tests.rs"]
mod tests;
