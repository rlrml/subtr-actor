//! Drives the full analysis graph from consumed live-export messages.
//!
//! [`LiveGraphDriver`] owns the same node set the BakkesMod live path runs
//! ([`graph_with_all_analysis_nodes`]) plus a [`TimelineTransactionCursor`],
//! and mirrors that FFI's frame loop: sync roster meta into the graph when its
//! signature changes, build a timeline [`FrameInput`] over the store's
//! [`LiveProcessorView`](subtr_actor_live::LiveProcessorView), evaluate, and
//! drain the graph's newly-appended [`EventTransaction`]s.
//!
//! Projection cadence is owned by this driver: after evaluating a frame it
//! calls [`AnalysisGraph::project_events_now`] at most once per
//! [`DEFAULT_EVENT_PROJECTION_INTERVAL_SECONDS`] of game time (configurable
//! via [`LiveGraphDriver::with_event_projection_interval`]). Each projection
//! appends an `Upsert` the first time an event is observable — marked
//! `Confirmed` while later evidence may still revise it — and again on each
//! revision and on the `Finalized` transition; `MatchEnd` triggers
//! [`AnalysisGraph::finish`], whose final projection finalizes every event.
//! Consumers key on `meta.id` and read the lifecycle from the carried event.

use subtr_actor::stats::analysis_graph::{AnalysisGraph, graph_with_all_analysis_nodes};
use subtr_actor::{EventTransaction, FrameInput, PlayerId, SubtrActorError};
use subtr_actor_live::{LiveMatchMeta, ServerMessage, TimelineTransactionCursor};

use crate::store::{Applied, LiveStateStore};

/// Failure evaluating the analysis graph over a consumed message.
#[derive(Debug)]
pub enum DriverError {
    Graph(SubtrActorError),
}

impl std::fmt::Display for DriverError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            DriverError::Graph(error) => write!(formatter, "analysis graph: {error:?}"),
        }
    }
}

impl std::error::Error for DriverError {}

impl From<SubtrActorError> for DriverError {
    fn from(error: SubtrActorError) -> Self {
        Self::Graph(error)
    }
}

/// Input-delivery completeness for the current (or just-ended) live analysis
/// session.
///
/// Exact detector output requires uninterrupted full-rate frame delivery from
/// the start of the match. Any missed frame (due to `max_frame_hz` throttling,
/// server ingest overflow, reconnect gaps, or joining mid-match) degrades
/// coverage to [`AnalysisCoverage::Partial`] so downstream consumers never
/// mistake lossy output for complete replay-equivalent analysis.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AnalysisCoverage {
    /// Every frame from the start of the match was delivered and evaluated
    /// without throttling, frame-number gaps, large `dt` jumps, or mid-match
    /// resume.
    Complete,
    /// Input delivery was incomplete, throttled, or interrupted.
    Partial {
        /// Number of frame indices skipped between evaluated frames (plus any
        /// trailing frames observed in a reconnect snapshot).
        missed_frames: u64,
        /// `true` when the subscription negotiated a `max_frame_hz` cap.
        throttled: bool,
        /// `true` when the consumer subscribed after frames/events had already
        /// been produced in this match.
        joined_mid_match: bool,
        /// `true` when the session survived a reconnect, encountered a
        /// non-monotonic frame sequence, or ended without an explicit
        /// `MatchEnd`.
        interrupted: bool,
        /// Count of evaluated frames whose inter-frame time jump exceeded
        /// [`MAX_EFFECTIVE_DT_SECONDS`] and had to be capped.
        large_dt_jumps: u64,
    },
}

impl AnalysisCoverage {
    pub fn is_complete(self) -> bool {
        matches!(self, Self::Complete)
    }

    pub fn missed_frames(self) -> u64 {
        match self {
            Self::Complete => 0,
            Self::Partial { missed_frames, .. } => missed_frames,
        }
    }

    pub fn is_throttled(self) -> bool {
        match self {
            Self::Complete => false,
            Self::Partial { throttled, .. } => throttled,
        }
    }
}

/// Outputs emitted by [`LiveGraphDriver::on_message`] via the sink.
#[derive(Debug, Clone)]
pub enum DriverOutput {
    /// A match roster was first observed.
    MatchStarted {
        match_id: Option<u64>,
        meta: LiveMatchMeta,
    },
    /// Reconnected to the same match on the same server session; the existing
    /// analysis graph was preserved and `coverage` records the interruption.
    MatchResumed {
        match_id: Option<u64>,
        coverage: AnalysisCoverage,
    },
    /// The roster changed mid-match.
    RosterChanged {
        match_id: Option<u64>,
        meta: LiveMatchMeta,
    },
    /// Newly-appended stats-timeline transactions, in log order (never
    /// empty, `seq` strictly increasing), tagged with the session's input
    /// coverage at emission time. An `Upsert` inserts or replaces by
    /// `meta.id` (the carried event's `meta.lifecycle` says whether it may
    /// still be revised); a `Retract` removes the id.
    EventTransactions {
        transactions: Vec<EventTransaction>,
        coverage: AnalysisCoverage,
    },
    /// The match ended (explicit `MatchEnd` or missed `MatchEnd` detected on
    /// reconnect); the graph was finished, drained, and reset.
    MatchEnded {
        match_id: Option<u64>,
        coverage: AnalysisCoverage,
    },
    /// The server restarted (new `server_session_id` or `seq` regression);
    /// any active graph was finished and all session state was reset.
    ServerRestarted { server_session_id: Option<u64> },
    /// A new subscription began without same-match continuity (e.g. a legacy
    /// v1.0 server without session identity). The previous connection's graph
    /// was finished, its final transactions emitted, and state reset.
    Resubscribed,
}

type RosterSignature = Vec<(PlayerId, bool, Option<String>)>;

/// Default game-time interval between event projections. Each projection
/// re-scans all committed calculator events (see
/// `AnalysisGraph::project_events_now`), so ~1s keeps the amortized cost
/// negligible while events still stream out promptly.
pub const DEFAULT_EVENT_PROJECTION_INTERVAL_SECONDS: f32 = 1.0;

/// Upper bound on synthesized `dt` across skipped frames so a long disconnect
/// or stall does not inject a multi-second integration step into time-weighted
/// calculators.
pub const MAX_EFFECTIVE_DT_SECONDS: f32 = 1.0;

#[derive(Debug, Clone, Copy, Default)]
struct CoverageTracker {
    confirmed_missed_frames: u64,
    trailing_snapshot_missed_frames: u64,
    throttled: bool,
    joined_mid_match: bool,
    interrupted: bool,
    large_dt_jumps: u64,
}

impl CoverageTracker {
    fn for_connection(throttled: bool) -> Self {
        Self {
            throttled,
            ..Self::default()
        }
    }

    fn snapshot(&self) -> AnalysisCoverage {
        let missed_frames = self
            .confirmed_missed_frames
            .saturating_add(self.trailing_snapshot_missed_frames);
        if missed_frames == 0
            && !self.throttled
            && !self.joined_mid_match
            && !self.interrupted
            && self.large_dt_jumps == 0
        {
            AnalysisCoverage::Complete
        } else {
            AnalysisCoverage::Partial {
                missed_frames,
                throttled: self.throttled,
                joined_mid_match: self.joined_mid_match,
                interrupted: self.interrupted,
                large_dt_jumps: self.large_dt_jumps,
            }
        }
    }
}

/// Owns the analysis graph and incremental transaction cursor for one
/// consumer.
pub struct LiveGraphDriver {
    graph: AnalysisGraph,
    cursor: TimelineTransactionCursor,
    projection_interval: f32,
    /// Game time of the last event projection, for the cadence throttle.
    last_projection_time: Option<f32>,
    meta_initialized: bool,
    meta_signature: Option<RosterSignature>,
    /// Frame number and game time of the last evaluated frame.
    last_evaluated_frame: Option<(u64, f32)>,
    /// Whether the current WebSocket subscription negotiated `max_frame_hz`.
    /// Persists across matches on the same connection.
    connection_throttled: bool,
    coverage: CoverageTracker,
}

impl Default for LiveGraphDriver {
    fn default() -> Self {
        Self::new()
    }
}

impl LiveGraphDriver {
    pub fn new() -> Self {
        Self::with_event_projection_interval(DEFAULT_EVENT_PROJECTION_INTERVAL_SECONDS)
    }

    /// A driver that projects the graph's events at most once per
    /// `interval_seconds` of game time.
    pub fn with_event_projection_interval(interval_seconds: f32) -> Self {
        Self {
            graph: graph_with_all_analysis_nodes(),
            cursor: TimelineTransactionCursor::new(),
            projection_interval: interval_seconds,
            last_projection_time: None,
            meta_initialized: false,
            meta_signature: None,
            last_evaluated_frame: None,
            connection_throttled: false,
            coverage: CoverageTracker::default(),
        }
    }

    /// Current input-delivery coverage for the active analysis session.
    pub fn coverage(&self) -> AnalysisCoverage {
        self.coverage.snapshot()
    }

    /// Applies one server message to `store` and reacts to it: roster syncs,
    /// per-frame graph evaluation, session-lifecycle transitions, and
    /// match-end finish/reset.
    pub fn on_message(
        &mut self,
        store: &mut LiveStateStore,
        message: ServerMessage,
        sink: &mut dyn FnMut(DriverOutput),
    ) -> Result<(), DriverError> {
        let incoming_frame_rate_capped = match &message {
            ServerMessage::ServerInfo {
                frame_rate_capped, ..
            } => Some(*frame_rate_capped),
            _ => None,
        };

        match store.apply(message) {
            Applied::Info => {
                if self.meta_initialized {
                    self.coverage.interrupted = true;
                    let finished = self.finish_and_reset(sink);
                    if let Some(capped) = incoming_frame_rate_capped {
                        self.set_connection_throttled(capped);
                    }
                    sink(DriverOutput::Resubscribed);
                    finished?;
                } else if let Some(capped) = incoming_frame_rate_capped {
                    self.set_connection_throttled(capped);
                }
            }
            Applied::SameMatchReconnect => {
                self.coverage.interrupted = true;
                if let Some(capped) = incoming_frame_rate_capped {
                    self.connection_throttled = capped;
                    self.coverage.throttled |= capped;
                }
                sink(DriverOutput::MatchResumed {
                    match_id: store.match_id(),
                    coverage: self.coverage(),
                });
            }
            Applied::MissedMatchEnd { ended_match_id } => {
                self.coverage.interrupted = true;
                let final_coverage = self.coverage();
                let finished = if self.meta_initialized {
                    self.finish_and_reset(sink)
                } else {
                    self.reset();
                    Ok(())
                };
                if let Some(capped) = incoming_frame_rate_capped {
                    self.set_connection_throttled(capped);
                }
                sink(DriverOutput::MatchEnded {
                    match_id: ended_match_id,
                    coverage: final_coverage,
                });
                finished?;
            }
            Applied::MatchChanged { ended_match_id } => {
                self.coverage.interrupted = true;
                let final_coverage = self.coverage();
                let finished = if self.meta_initialized {
                    self.finish_and_reset(sink)
                } else {
                    self.reset();
                    Ok(())
                };
                sink(DriverOutput::MatchEnded {
                    match_id: ended_match_id,
                    coverage: final_coverage,
                });
                finished?;
                self.sync_meta_from_store(store)?;
                if let Some(meta) = store.meta() {
                    sink(DriverOutput::MatchStarted {
                        match_id: store.match_id(),
                        meta: meta.clone(),
                    });
                }
            }
            Applied::Heartbeat => {}
            Applied::MatchStart => {
                self.sync_meta_from_store(store)?;
                if let Some(meta) = store.meta() {
                    sink(DriverOutput::MatchStarted {
                        match_id: store.match_id(),
                        meta: meta.clone(),
                    });
                }
            }
            Applied::MatchSync => {
                self.sync_meta_from_store(store)?;
            }
            Applied::RosterChange => {
                self.sync_meta_from_store(store)?;
                if let Some(meta) = store.meta() {
                    sink(DriverOutput::RosterChanged {
                        match_id: store.match_id(),
                        meta: meta.clone(),
                    });
                }
            }
            Applied::Snapshot => {
                // A snapshot positions the store (history + latest frame);
                // graph evaluation waits for the next `Frame`, while coverage
                // immediately records mid-match joins or reconnect frame gaps.
                if let Some((last_number, _)) = self.last_evaluated_frame {
                    if let Some(latest) = store.latest()
                        && latest.frame.frame_number > last_number
                    {
                        self.coverage.trailing_snapshot_missed_frames =
                            latest.frame.frame_number - last_number;
                        self.coverage.interrupted = true;
                    }
                } else if store.latest().is_some() || store.has_history_events() {
                    self.coverage.joined_mid_match = true;
                }
                self.sync_meta_from_store(store)?;
            }
            Applied::Frame => {
                self.evaluate_latest_frame(store)?;
                self.project_if_due(store)?;
                self.emit_new_events(sink);
            }
            Applied::MatchEnd { ended_match_id } => {
                // Mirror the FFI finish gate: a graph that never saw a frame
                // (meta never synced) has nothing to finish.
                let final_coverage = self.coverage();
                let finished = if self.meta_initialized {
                    self.finish_and_reset(sink)
                } else {
                    self.reset();
                    Ok(())
                };
                sink(DriverOutput::MatchEnded {
                    match_id: ended_match_id,
                    coverage: final_coverage,
                });
                finished?;
            }
            Applied::ServerRestart => {
                let finished = if self.meta_initialized {
                    self.coverage.interrupted = true;
                    self.finish_and_reset(sink)
                } else {
                    self.reset();
                    Ok(())
                };
                if let Some(capped) = incoming_frame_rate_capped {
                    self.set_connection_throttled(capped);
                }
                sink(DriverOutput::ServerRestarted {
                    server_session_id: store.server_session_id(),
                });
                finished?;
                if store.meta().is_some() {
                    self.sync_meta_from_store(store)?;
                }
            }
        }
        Ok(())
    }

    fn set_connection_throttled(&mut self, throttled: bool) {
        self.connection_throttled = throttled;
        self.coverage.throttled = throttled;
    }

    fn evaluate_latest_frame(&mut self, store: &LiveStateStore) -> Result<(), DriverError> {
        let Some(latest) = store.latest() else {
            return Ok(());
        };
        // Mirror the BakkesMod FFI's `sync_live_replay_meta`: the roster is
        // derived from the frame's own players every frame, signature-guarded,
        // so meta reaches the graph even if a roster message was missed.
        let frame_meta = LiveMatchMeta::from_player_frames(&latest.frame.players);
        self.sync_meta(&frame_meta)?;

        let frame_number = latest.frame.frame_number;
        let time = latest.frame.time;
        if let Some((last_number, _)) = self.last_evaluated_frame {
            self.coverage.trailing_snapshot_missed_frames = 0;
            match last_number.checked_add(1) {
                Some(expected_next) if frame_number > expected_next => {
                    self.coverage.confirmed_missed_frames = self
                        .coverage
                        .confirmed_missed_frames
                        .saturating_add(frame_number - expected_next);
                }
                Some(expected_next) if frame_number == expected_next => {}
                _ => {
                    self.coverage.interrupted = true;
                }
            }
        } else if first_frame_looks_mid_match(&latest.frame) {
            self.coverage.joined_mid_match = true;
        }
        let effective = effective_dt(self.last_evaluated_frame, &latest.frame);
        if effective.large_dt_jump {
            self.coverage.large_dt_jumps = self.coverage.large_dt_jumps.saturating_add(1);
        }
        self.last_evaluated_frame = Some((frame_number, time));
        let live_play = latest.live_play.clone();
        let input = {
            let view = store
                .view()
                .expect("store has a latest frame, so it has a view");
            FrameInput::timeline_with_live_play_state(
                &view,
                frame_number as usize,
                time,
                effective.dt,
                live_play,
            )
        };
        self.graph.evaluate_with_state(&input)?;
        Ok(())
    }

    /// Runs an event projection if the driver-owned cadence says one is due:
    /// on the first evaluated frame, once `projection_interval` of game time
    /// has elapsed, or when game time goes backwards (a reset the store
    /// applied without a `MatchEnd`), which projects immediately and
    /// re-anchors the throttle rather than waiting out a stale interval.
    fn project_if_due(&mut self, store: &LiveStateStore) -> Result<(), DriverError> {
        let Some(latest) = store.latest() else {
            return Ok(());
        };
        let now = latest.frame.time;
        let due = self
            .last_projection_time
            .is_none_or(|last| now - last >= self.projection_interval || now < last);
        if due {
            self.graph.project_events_now()?;
            self.last_projection_time = Some(now);
        }
        Ok(())
    }

    fn sync_meta_from_store(&mut self, store: &LiveStateStore) -> Result<(), DriverError> {
        if let Some(meta) = store.meta() {
            self.sync_meta(meta)?;
        }
        Ok(())
    }

    /// Pushes roster meta into the graph when its signature changed,
    /// mirroring the BakkesMod FFI's `sync_live_replay_meta`.
    fn sync_meta(&mut self, meta: &LiveMatchMeta) -> Result<(), DriverError> {
        let signature = meta.signature();
        if self.meta_initialized && self.meta_signature.as_ref() == Some(&signature) {
            return Ok(());
        }
        self.graph.on_replay_meta(&meta.replay_meta())?;
        self.meta_initialized = true;
        self.meta_signature = Some(signature);
        Ok(())
    }

    /// Runs `finish` (the final, finalize-everything projection), emits what
    /// it produced, and resets. The reset happens even if `finish` fails, so
    /// the next match never inherits this one's graph.
    fn finish_and_reset(&mut self, sink: &mut dyn FnMut(DriverOutput)) -> Result<(), DriverError> {
        let finished = self.graph.finish();
        if finished.is_ok() {
            self.emit_new_events(sink);
        }
        self.reset();
        Ok(finished?)
    }

    fn emit_new_events(&mut self, sink: &mut dyn FnMut(DriverOutput)) {
        let drained = self.cursor.drain(self.graph.event_transaction_log());
        if !drained.is_empty() {
            sink(DriverOutput::EventTransactions {
                transactions: drained.to_vec(),
                coverage: self.coverage(),
            });
        }
    }

    /// Rebuilds the graph and rewinds the transaction cursor, for the next
    /// match (or after a server restart).
    fn reset(&mut self) {
        self.graph = graph_with_all_analysis_nodes();
        self.cursor.reset();
        self.last_projection_time = None;
        self.meta_initialized = false;
        self.meta_signature = None;
        self.last_evaluated_frame = None;
        self.coverage = CoverageTracker::for_connection(self.connection_throttled);
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct EffectiveDt {
    dt: f32,
    large_dt_jump: bool,
}

/// Detects when the first frame evaluated for a match session already reflects
/// an in-progress match (for example when a host skips sampling until a client
/// connects, or after a reconnect across a missed `MatchEnd`).
fn first_frame_looks_mid_match(frame: &subtr_actor_live::LiveFrame) -> bool {
    let has_score = frame.team_zero_score.is_some_and(|score| score > 0)
        || frame.team_one_score.is_some_and(|score| score > 0);
    let clock_elapsed = frame
        .seconds_remaining
        .is_some_and(|remaining| remaining < 300);
    let ball_already_hit = frame.ball_has_been_hit == Some(true);
    let has_player_match_stats = frame.players.iter().any(|player| {
        player.match_stats.is_some_and(|stats| {
            stats.goals > 0
                || stats.assists > 0
                || stats.saves > 0
                || stats.shots > 0
                || stats.score > 0
        })
    });
    let in_opening_kickoff = frame.kickoff_countdown_time.is_some_and(|t| t > 0)
        || frame.ball_has_been_hit == Some(false);
    has_score
        || clock_elapsed
        || ball_already_hit
        || has_player_match_stats
        || (!in_opening_kickoff && frame.frame_number > 0)
}

/// A server honoring `max_frame_hz` skips frames, but each delivered frame
/// still carries its own one-frame `dt`; integrate over the skipped gap while
/// guarding against `u64::MAX` overflow and capping excessively large jumps
/// (including consecutive-frame host stalls).
fn effective_dt(
    last_evaluated: Option<(u64, f32)>,
    frame: &subtr_actor_live::LiveFrame,
) -> EffectiveDt {
    let base_dt = if frame.dt.is_finite() && frame.dt >= 0.0 {
        frame.dt
    } else {
        0.0
    };
    match last_evaluated {
        Some((last_number, last_time))
            if last_number
                .checked_add(1)
                .is_some_and(|next| frame.frame_number > next)
                && frame.time.is_finite()
                && last_time.is_finite()
                && frame.time > last_time =>
        {
            let raw_dt = frame.time - last_time;
            if !raw_dt.is_finite() || raw_dt > MAX_EFFECTIVE_DT_SECONDS {
                EffectiveDt {
                    dt: MAX_EFFECTIVE_DT_SECONDS,
                    large_dt_jump: true,
                }
            } else {
                EffectiveDt {
                    dt: raw_dt,
                    large_dt_jump: false,
                }
            }
        }
        _ if base_dt > MAX_EFFECTIVE_DT_SECONDS => EffectiveDt {
            dt: MAX_EFFECTIVE_DT_SECONDS,
            large_dt_jump: true,
        },
        _ => EffectiveDt {
            dt: base_dt,
            large_dt_jump: false,
        },
    }
}

#[cfg(test)]
#[path = "driver_tests.rs"]
mod tests;
