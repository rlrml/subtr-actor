#![allow(clippy::result_large_err)]
#![allow(clippy::missing_safety_doc)]

#[cfg(windows)]
#[global_allocator]
static ALLOCATOR: mimalloc::MiMalloc = mimalloc::MiMalloc;

use std::collections::{BTreeSet, HashMap, HashSet};
use std::ffi::{CStr, CString};
use std::io::{Read, Write};
use std::os::raw::c_char;
use std::ptr;
#[cfg(test)]
use std::slice;

use base64::Engine as _;
use base64::engine::general_purpose::{URL_SAFE, URL_SAFE_NO_PAD};
use boxcars::{ParserBuilder, Quaternion, RemoteId, RigidBody, Vector3f};
use flate2::{
    Compression,
    read::{DeflateDecoder, ZlibDecoder},
    write::DeflateEncoder,
};
#[cfg(test)]
use subtr_actor::BoostPickupPadZone;
#[cfg(test)]
use subtr_actor::CorePlayerScoreboardEvent;
#[cfg(test)]
use subtr_actor::EventLifecycle;
#[cfg(test)]
use subtr_actor::default_stats_module_names;
use subtr_actor::{
    AirDribbleCalculator, AirDribbleSnapshot, Event, EventPayload, EventTiming, EventTransaction,
    FrameInput, GoalBuildupKind, GoalTagKind, ReplayMeta, ReplayStatsFrame,
    ReplayStatsTimelineEvents, RushEvent, StatsTimelineCollector, StatsTimelineEventCollector,
    SubtrActorError, SubtrActorErrorVariant, SubtrActorResult, TimelineEventKind,
    TimelineTransactionLog, WhiffEventKind, builtin_analysis_node_json,
    builtin_stats_graph_snapshot_json, builtin_stats_module_config_json,
    builtin_stats_module_frame_json, builtin_stats_module_json, builtin_stats_module_names,
    default_stats_timeline_config,
    stats::analysis_graph::{
        AnalysisGraph, StatsTimelineEventsState, StatsTimelineFrameNode, StatsTimelineFrameState,
        builtin_analysis_node_names, graph_with_all_analysis_nodes,
    },
};
#[cfg(test)]
use subtr_actor::{
    BackboardBounceEvent, BoostPadEvent, BoostPadEventKind, BoostPickupEvent, BumpEvent,
    DemoEventSample, DemolishInfo, DemolitionEvent, DodgeRefreshedEvent, DodgeResetEvent,
    FiftyFiftyEvent, FrameEventsState, FrameInfo, GameplayPhase, GameplayState, GoalContextEvent,
    GoalEvent, GoalTag, GoalTagMetadata, LivePlayState, PlayerFrameState, PlayerStatEvent,
    PlayerStatEventKind, ProcessorView, TimelineEvent, TouchEvent, WhiffEvent,
    boost_amount_to_percent, car_hitbox_for_body_id,
};
#[cfg(test)]
use subtr_actor::{ReplayFrameInputBuilder, ReplayStatsTimeline};
#[cfg(test)]
use subtr_actor_live::LiveProcessorView;
use subtr_actor_live::{
    LiveBoostPadEvent, LiveBoostPadEventKind, LiveDemolishEvent, LiveDodgeRefreshedEvent,
    LiveEventTiming, LiveExplicitEvents, LiveFrame, LiveGoalEvent, LiveMatchMeta, LiveMatchStats,
    LivePlayerFrame, LivePlayerStatEvent, LivePlayerStatEventKind, LiveTouchEvent,
};

mod abi;
mod abi_convert;
mod client_sampling;
mod drain_index;
mod ffi;
mod ffi_graph_output;
mod ffi_raw;
mod graph_output;
mod live_events;
mod live_processor;
mod replay_stats;
mod timeline_drain;

pub use abi::*;
pub(crate) use abi_convert::*;
pub(crate) use drain_index::*;
pub use ffi::*;
pub use ffi_graph_output::*;
pub(crate) use ffi_raw::*;
pub(crate) use graph_output::*;
pub(crate) use live_events::*;
pub(crate) use live_processor::*;
pub use replay_stats::*;
pub(crate) use timeline_drain::*;

pub struct SaEngine {
    graph: AnalysisGraph,
    client_sample: client_sampling::ClientSample,
    live_events: SaLiveEventGenerator,
    live_event_history: SaLiveEventHistory,
    live_replay_meta_initialized: bool,
    live_graph_finished: bool,
    last_frame_time: Option<f32>,
    live_replay_meta: Option<ReplayMeta>,
    live_replay_meta_signature: Vec<(RemoteId, bool, Option<String>)>,
    emitted_mechanic_ids: HashSet<String>,
    emitted_team_event_ids: HashSet<String>,
    emitted_goal_context_ids: HashSet<String>,
    drain_index: DrainIndex,
    graph_info_json: Vec<u8>,
    timeline_frames: TimelineFrames,
    pending_events: Vec<SaMechanicEvent>,
    pending_annotations: Vec<SaReplayAnnotation>,
    projection: ProjectionSchedule,
    pending_team_events: Vec<SaTeamEvent>,
    pending_goal_context_events: Vec<SaGoalContextEvent>,
    /// Set when graph evaluation panicked mid-update; the engine refuses
    /// further frames until reset rather than evaluating half-updated state.
    poisoned: bool,
    /// What the most recent failed call went wrong with.
    last_error: Option<String>,
}

pub struct SaReplayAnnotations {
    events: Vec<SaMechanicEvent>,
    annotations: Vec<SaReplayAnnotation>,
    flick_details: Vec<(u64, SaFlickDetail)>,
    replay_bytes: Vec<u8>,
    // The per-frame stats timeline costs several times more than the event
    // scaffold and only the workbench windows read it, so it is built on
    // first use instead of delaying every replay's annotations.
    frames: std::sync::OnceLock<Vec<ReplayStatsFrame>>,
    players: Vec<SaReplayPlayerInfo>,
    _player_names: Vec<CString>,
    cursor: usize,
    last_poll_time: f32,
    initialized: bool,
}

impl SaReplayAnnotations {
    fn frames(&self) -> &[ReplayStatsFrame] {
        self.frames
            .get_or_init(|| replay_stats_frames(&self.replay_bytes).unwrap_or_default())
    }
}

fn replay_annotation_frame_at_time(
    annotations: &SaReplayAnnotations,
    replay_time: f32,
) -> Option<&ReplayStatsFrame> {
    let frames = annotations.frames();
    frames
        .iter()
        .take_while(|frame| frame.time <= replay_time + f32::EPSILON)
        .last()
        .or_else(|| frames.first())
}

const LIVE_GRAPH_OUTPUT_NAMES: &[&str] = &[
    "events",
    "frame",
    "timeline",
    "stats",
    "analysis_nodes",
    "event_history",
    "graph_info",
];
const LIVE_EVENT_HISTORY_FIELD_NAMES: &[&str] = &[
    "active_demos",
    "demo_events",
    "boost_pad_events",
    "touch_events",
    "dodge_refreshed_events",
    "player_stat_events",
    "goal_events",
];
const REQUIRED_EVENT_HISTORY_FIELD_NAMES: &[&str] = &[
    "demo_events",
    "boost_pad_events",
    "touch_events",
    "dodge_refreshed_events",
    "player_stat_events",
    "goal_events",
];
const LIVE_GRAPH_EVENT_FIELD_NAMES: &[&str] = &["events"];
const REQUIRED_GRAPH_EVENT_FIELD_NAMES: &[&str] = &["events"];

impl Default for SaEngine {
    fn default() -> Self {
        let mut graph = live_analysis_graph();
        let graph_info_json = serialize_graph_info(&mut graph);
        Self {
            graph,
            client_sample: Default::default(),
            live_events: SaLiveEventGenerator::default(),
            live_event_history: SaLiveEventHistory::default(),
            live_replay_meta_initialized: false,
            live_graph_finished: false,
            last_frame_time: None,
            live_replay_meta: None,
            live_replay_meta_signature: Vec::new(),
            emitted_mechanic_ids: HashSet::new(),
            emitted_team_event_ids: HashSet::new(),
            emitted_goal_context_ids: HashSet::new(),
            drain_index: DrainIndex::default(),
            graph_info_json,
            timeline_frames: TimelineFrames::default(),
            pending_events: Vec::new(),
            pending_annotations: Vec::new(),
            projection: ProjectionSchedule::default(),
            pending_team_events: Vec::new(),
            pending_goal_context_events: Vec::new(),
            poisoned: false,
            last_error: None,
        }
    }
}

fn live_analysis_graph() -> AnalysisGraph {
    subtr_actor::stats::analysis_graph::graph_with_builtin_analysis_nodes(
        builtin_analysis_node_names()
            .iter()
            .copied()
            .filter(|name| *name != "stats_timeline_frame"),
    )
    .expect("builtin node names must resolve")
    .with_node(StatsTimelineFrameNode::deferred())
}

fn serialize_graph_info(graph: &mut AnalysisGraph) -> Vec<u8> {
    let dag = graph.render_ascii_dag().unwrap_or_default();
    let node_names = graph.node_names().collect::<Vec<_>>();
    let callable_analysis_node_names = callable_analysis_node_names_for_graph(graph);
    serde_json::to_vec(&serde_json::json!({
        "builtin_analysis_node_names": builtin_analysis_node_names(),
        "callable_analysis_node_names": callable_analysis_node_names,
        "builtin_stats_module_names": builtin_stats_module_names(),
        "graph_output_names": LIVE_GRAPH_OUTPUT_NAMES,
        "graph_event_field_names": LIVE_GRAPH_EVENT_FIELD_NAMES,
        "required_graph_event_field_names": REQUIRED_GRAPH_EVENT_FIELD_NAMES,
        "event_history_field_names": LIVE_EVENT_HISTORY_FIELD_NAMES,
        "required_event_history_field_names": REQUIRED_EVENT_HISTORY_FIELD_NAMES,
        "node_names": node_names,
        "dag": dag,
    }))
    .unwrap_or_default()
}

#[cfg(test)]
#[path = "lib_tests.rs"]
mod tests;

impl SaEngine {
    fn fail(&mut self, code: i32, context: &str, error: impl std::fmt::Display) -> i32 {
        self.last_error = Some(format!("{context}: {error}"));
        code
    }
}

/// Runs a graph-mutating engine operation, poisoning the engine if it panics.
/// A poisoned engine returns `SA_PROCESS_FRAME_ENGINE_UNUSABLE` until reset.
fn engine_guard(
    engine: &mut SaEngine,
    context: &str,
    body: impl FnOnce(&mut SaEngine) -> i32,
) -> i32 {
    if engine.poisoned {
        return SA_PROCESS_FRAME_ENGINE_UNUSABLE;
    }
    match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| body(&mut *engine))) {
        Ok(code) => code,
        Err(payload) => {
            engine.poisoned = true;
            let message = payload
                .downcast_ref::<&str>()
                .map(|message| message.to_string())
                .or_else(|| payload.downcast_ref::<String>().cloned())
                .unwrap_or_else(|| "unknown panic".to_owned());
            engine.fail(
                SA_PROCESS_FRAME_ENGINE_UNUSABLE,
                context,
                format!("analysis panicked ({message}); the engine needs a reset"),
            )
        }
    }
}

/// Runs an FFI entry point, converting a panic into `fallback` so it cannot
/// unwind into (and abort) the host process.
fn ffi_guard<T>(fallback: T, body: impl FnOnce() -> T) -> T {
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(body)).unwrap_or(fallback)
}
