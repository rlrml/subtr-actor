//! Client-side mirror of the server's broadcast state.
//!
//! [`LiveStateStore::apply`] folds each [`ServerMessage`] into owned state:
//! the current roster ([`LiveMatchMeta`] plus its derived
//! [`ReplayMeta`]), the cumulative [`LiveEventHistory`], and the latest
//! frame. [`LiveStateStore::view`] then exposes that state as the shared
//! [`LiveProcessorView`] so the same analysis pipeline that runs on the
//! server side (or on replays) can run over the streamed data.
//!
//! History maintenance mirrors the server exactly: an
//! `EventHistorySnapshot` replaces the history wholesale, and each `Frame`'s
//! derived events are appended through the same
//! [`LiveEventHistory::append_frame_events`] the producer path uses, so a
//! mid-stream joiner converges on the same accumulated state as a client
//! connected from the first frame.

use subtr_actor::{FrameEventsState, LivePlayState, PlayerId, ReplayMeta};
use subtr_actor_live::{
    LiveEventHistory, LiveFrame, LiveMatchMeta, LiveProcessorView, ServerMessage,
};

/// What applying one [`ServerMessage`] did to the store, at the granularity
/// the graph driver needs to react.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Applied {
    /// `ServerInfo` opening a fresh connection (or reconnecting while idle / on
    /// a legacy v1.0 stream without session identity).
    Info,
    /// `ServerInfo` reconnecting to the same `server_session_id` and active
    /// `match_id`; active match state is preserved.
    SameMatchReconnect,
    /// `ServerInfo` on the same `server_session_id` whose `match_id` differs
    /// from the previously active match (a `MatchEnd` was missed while
    /// disconnected). Active match state was cleared while preserving
    /// `previous_meta` for finalized-event name lookup.
    MissedMatchEnd {
        ended_match_id: Option<u64>,
    },
    /// `MatchStart` for a new `match_id` arrived while a previous match was
    /// still active without an intervening `MatchEnd` or `ServerInfo`.
    MatchChanged {
        ended_match_id: Option<u64>,
    },
    MatchStart,
    /// `MatchStart` during a same-match reconnect whose roster matched the
    /// already-stored roster.
    MatchSync,
    RosterChange,
    /// `EventHistorySnapshot`; history replaced wholesale and `latest` set to
    /// the snapshot's `latest_frame` (cleared when absent).
    Snapshot,
    Frame,
    /// `MatchEnd`; active match state cleared (preserving `previous_meta` for
    /// finalized-event name lookup), mirroring the server reset.
    MatchEnd {
        ended_match_id: Option<u64>,
    },
    Heartbeat,
    /// The server restarted (new `server_session_id`, even if `seq >= last_seq`,
    /// or `seq` went backwards). The store reset active state (preserving
    /// `previous_meta`) and applied the message normally.
    ServerRestart,
}

/// The most recent frame and everything derived from it, as shipped in a
/// `Frame` message (or a snapshot's `latest_frame`).
#[derive(Debug, Clone)]
pub struct LatestFrame {
    pub frame: LiveFrame,
    pub derived_events: FrameEventsState,
    pub live_play: LivePlayState,
}

/// Owned live-match state reconstructed from the message stream.
#[derive(Default)]
pub struct LiveStateStore {
    server_session_id: Option<u64>,
    match_id: Option<u64>,
    last_seq: Option<u64>,
    meta: Option<LiveMatchMeta>,
    /// Roster of the most recently ended or interrupted match, retained while
    /// no new match is active so callers can still resolve player names for
    /// finalized events emitted at `MatchEnd` / reconnect / restart.
    previous_meta: Option<LiveMatchMeta>,
    replay_meta: Option<ReplayMeta>,
    history: LiveEventHistory,
    latest: Option<LatestFrame>,
}

fn nonzero_id(id: u64) -> Option<u64> {
    (id != 0).then_some(id)
}

fn find_player_name<'a>(meta: Option<&'a LiveMatchMeta>, player_id: &PlayerId) -> Option<&'a str> {
    meta?
        .players
        .iter()
        .find(|player| &player.player_id == player_id)
        .and_then(|player| player.name.as_deref())
}

impl LiveStateStore {
    pub fn new() -> Self {
        Self::default()
    }

    /// Folds one server message into the store.
    ///
    /// Session identity (`server_session_id`) and match identity (`match_id`)
    /// distinguish same-match reconnects, missed `MatchEnd` transitions, and
    /// server restarts (even when a restarted server's `seq` is larger than
    /// the client's last observed value). A `seq` decrease also triggers a
    /// server-restart reset for legacy v1.0 streams.
    pub fn apply(&mut self, message: ServerMessage) -> Applied {
        let seq = message.seq();
        let incoming_session = message.server_session_id();
        let session_changed = self
            .server_session_id
            .is_some_and(|prev| incoming_session.is_some_and(|next| next != prev));
        let seq_decreased = self.last_seq.is_some_and(|last| seq < last);
        let restarted = session_changed || seq_decreased;

        if restarted {
            let previous_meta = self.meta.take().or_else(|| self.previous_meta.take());
            self.reset();
            self.previous_meta = previous_meta;
            self.last_seq = Some(seq);
            self.server_session_id = incoming_session;
            self.apply_after_restart(message);
            return Applied::ServerRestart;
        }
        self.last_seq = Some(seq);

        match message {
            ServerMessage::ServerInfo {
                server_session_id,
                match_id,
                ..
            } => {
                let next_session = nonzero_id(server_session_id);
                let next_match = nonzero_id(match_id);
                if self.server_session_id.is_some()
                    && self.server_session_id == next_session
                    && self.match_id.is_some()
                {
                    if self.match_id == next_match {
                        return Applied::SameMatchReconnect;
                    }
                    let ended_match_id = self.match_id;
                    self.clear_active_match_preserving_previous_meta();
                    return Applied::MissedMatchEnd { ended_match_id };
                }
                if let Some(session) = next_session {
                    self.server_session_id = Some(session);
                }
                // Fresh connection, reconnect while idle, or legacy v1.0
                // reconnect without session identity: drop any prior match
                // state while preserving `previous_meta` for finalization.
                self.clear_active_match_preserving_previous_meta();
                Applied::Info
            }
            ServerMessage::MatchStart { match_id, meta, .. } => {
                let next_match = nonzero_id(match_id);
                if self.match_id.is_some() && next_match.is_some() {
                    if self.match_id == next_match {
                        if self.meta.as_ref() == Some(&meta) {
                            return Applied::MatchSync;
                        }
                        self.set_meta(meta);
                        return Applied::RosterChange;
                    }
                    let ended_match_id = self.match_id;
                    self.clear_active_match_preserving_previous_meta();
                    self.match_id = next_match;
                    self.set_meta(meta);
                    return Applied::MatchChanged { ended_match_id };
                }
                self.previous_meta = None;
                self.match_id = next_match;
                self.set_meta(meta);
                Applied::MatchStart
            }
            ServerMessage::RosterChange { match_id, meta, .. } => {
                if self.match_id.is_none() {
                    self.match_id = nonzero_id(match_id);
                }
                self.set_meta(meta);
                Applied::RosterChange
            }
            ServerMessage::EventHistorySnapshot {
                match_id,
                history,
                latest_frame,
                ..
            } => {
                if let Some(id) = nonzero_id(match_id) {
                    self.match_id = Some(id);
                }
                // The snapshot history already includes the snapshot's
                // latest frame's events (the server appends before
                // publishing), so the frame is adopted without re-appending.
                // When `latest_frame` is absent, clear any stale frame.
                self.history = history.into();
                self.latest = latest_frame.map(|payload| latest_frame_from_payload(*payload));
                Applied::Snapshot
            }
            ServerMessage::Frame {
                match_id, payload, ..
            } => {
                if self.match_id.is_none() {
                    self.match_id = nonzero_id(match_id);
                }
                let latest = latest_frame_from_payload(*payload);
                self.history.append_frame_events(&latest.derived_events);
                self.latest = Some(latest);
                Applied::Frame
            }
            ServerMessage::MatchEnd { match_id, .. } => {
                // Mirror the server's own MatchEnd reset (roster, history,
                // and latest frame all belong to the ended match), while
                // preserving `previous_meta` for finalized-event name lookup.
                let ended_match_id = nonzero_id(match_id).or(self.match_id);
                self.clear_active_match_preserving_previous_meta();
                Applied::MatchEnd { ended_match_id }
            }
            ServerMessage::Heartbeat { .. } => Applied::Heartbeat,
        }
    }

    fn apply_after_restart(&mut self, message: ServerMessage) {
        match message {
            ServerMessage::ServerInfo { .. }
            | ServerMessage::MatchEnd { .. }
            | ServerMessage::Heartbeat { .. } => {}
            ServerMessage::MatchStart { match_id, meta, .. }
            | ServerMessage::RosterChange { match_id, meta, .. } => {
                self.match_id = nonzero_id(match_id);
                self.set_meta(meta);
            }
            ServerMessage::EventHistorySnapshot {
                match_id,
                history,
                latest_frame,
                ..
            } => {
                self.match_id = nonzero_id(match_id);
                self.history = history.into();
                self.latest = latest_frame.map(|payload| latest_frame_from_payload(*payload));
            }
            ServerMessage::Frame {
                match_id, payload, ..
            } => {
                self.match_id = nonzero_id(match_id);
                let latest = latest_frame_from_payload(*payload);
                self.history.append_frame_events(&latest.derived_events);
                self.latest = Some(latest);
            }
        }
    }

    fn clear_active_match_preserving_previous_meta(&mut self) {
        if let Some(meta) = self.meta.take() {
            self.previous_meta = Some(meta);
        }
        self.match_id = None;
        self.replay_meta = None;
        self.history = LiveEventHistory::default();
        self.latest = None;
    }

    fn set_meta(&mut self, meta: LiveMatchMeta) {
        self.replay_meta = Some(meta.replay_meta());
        self.meta = Some(meta);
    }

    fn reset(&mut self) {
        *self = Self::default();
    }

    /// Server instance session id from the most recent `ServerInfo`.
    pub fn server_session_id(&self) -> Option<u64> {
        self.server_session_id
    }

    /// Active match id, when a match is currently tracked.
    pub fn match_id(&self) -> Option<u64> {
        self.match_id
    }

    /// Roster of the current match, when one has been observed.
    pub fn meta(&self) -> Option<&LiveMatchMeta> {
        self.meta.as_ref()
    }

    /// Roster of the most recently ended or interrupted match, retained until
    /// a new match starts so finalized events can still resolve player names.
    pub fn previous_meta(&self) -> Option<&LiveMatchMeta> {
        self.previous_meta.as_ref()
    }

    /// [`ReplayMeta`] derived from the current roster.
    pub fn replay_meta(&self) -> Option<&ReplayMeta> {
        self.replay_meta.as_ref()
    }

    /// Cumulative event history for the current match.
    pub fn history(&self) -> &LiveEventHistory {
        &self.history
    }

    /// Whether the accumulated event history contains any events.
    pub fn has_history_events(&self) -> bool {
        !self.history.demo_events.is_empty()
            || !self.history.boost_pad_events.is_empty()
            || !self.history.touch_events.is_empty()
            || !self.history.dodge_refreshed_events.is_empty()
            || !self.history.player_stat_events.is_empty()
            || !self.history.goal_events.is_empty()
    }

    /// The most recently applied frame.
    pub fn latest(&self) -> Option<&LatestFrame> {
        self.latest.as_ref()
    }

    /// Resolves a player id to its roster name, for display.
    ///
    /// When no active match is present (e.g. immediately after `MatchEnd`,
    /// `MissedMatchEnd`, or `ServerRestart`), falls back to the ending match's
    /// roster so finalized events still resolve player names.
    pub fn player_name(&self, player_id: &PlayerId) -> Option<&str> {
        if self.meta.is_some() {
            find_player_name(self.meta.as_ref(), player_id)
        } else {
            find_player_name(self.previous_meta.as_ref(), player_id)
        }
    }

    /// Builds the shared [`LiveProcessorView`] over the stored state, or
    /// `None` before the first frame.
    ///
    /// The view owns its [`LiveFrame`] (and per-frame events), so both are
    /// cloned per call; frames are small (a couple of KB), which is cheap
    /// even at full frame rate.
    pub fn view(&self) -> Option<LiveProcessorView<'_>> {
        let latest = self.latest.as_ref()?;
        Some(LiveProcessorView::new(
            self.replay_meta.as_ref(),
            latest.frame.clone(),
            latest.derived_events.clone(),
            &self.history,
        ))
    }
}

fn latest_frame_from_payload(payload: subtr_actor_live::FramePayload) -> LatestFrame {
    LatestFrame {
        frame: payload.frame,
        derived_events: payload.derived_events.into(),
        live_play: payload.live_play,
    }
}

#[cfg(test)]
#[path = "store_tests.rs"]
mod tests;
