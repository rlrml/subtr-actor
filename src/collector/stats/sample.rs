use std::fmt;

use serde_json::{Map, Value};

use crate::stats::analysis_graph::{AnalysisGraph, StatsProjectionState};
use crate::*;

use super::builtins::builtin_snapshot_frame_json;
use super::collector::BuiltinModuleSelection;
use super::playback::{CapturedStatsData, CapturedStatsFrame, StatsSnapshotFrame};

/// Where a [`StatsSample`] falls in the replay.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StatsSampleKind {
    /// A frame chosen by the collector's frame resolution.
    Frame,
    /// The state after the replay finished, recorded as a new last sample.
    FinalAppended,
    /// The state after the replay finished, recorded in place of the previous
    /// sample because the final frame has the same `frame_number` as the
    /// previously emitted sample (always true under
    /// [`StatsFrameResolution::EveryFrame`], and under
    /// [`StatsFrameResolution::TimeStep`] whenever the last frame lands on a
    /// sample boundary). Consumers that store or aggregate samples should
    /// overwrite the previous sample rather than appending a duplicate.
    FinalReplacesPrevious,
}

/// A borrowed view of the stats graph at one sampled frame, passed to the
/// callback of [`StatsCollector::get_sampled_data`] or
/// [`StatsCollector::into_sample_collector`].
///
/// [`frame`](Self::frame) holds the frame-level fields of the snapshot.
/// The stats themselves are read from typed state, with no JSON built:
/// [`projection`](Self::projection) holds every builtin module's running
/// accumulators, and [`state`](Self::state) reads any analysis node's state.
pub struct StatsSample<'a> {
    /// Frame-level fields, identical to the corresponding
    /// [`StatsSnapshotFrame`]'s (its `dt` is the time since the previous
    /// sample).
    pub frame: CapturedStatsFrame<()>,
    pub kind: StatsSampleKind,
    replay_meta: &'a ReplayMeta,
    graph: &'a AnalysisGraph,
    modules: &'a BuiltinModuleSelection,
}

impl<'a> StatsSample<'a> {
    pub(super) fn new(
        frame: CapturedStatsFrame<()>,
        kind: StatsSampleKind,
        replay_meta: &'a ReplayMeta,
        graph: &'a AnalysisGraph,
        modules: &'a BuiltinModuleSelection,
    ) -> Self {
        Self {
            frame,
            kind,
            replay_meta,
            graph,
            modules,
        }
    }

    pub fn replay_meta(&self) -> &'a ReplayMeta {
        self.replay_meta
    }

    /// The analysis graph, as of this sample.
    pub fn graph(&self) -> &'a AnalysisGraph {
        self.graph
    }

    /// Any analysis node's state, as of this sample.
    pub fn state<T: 'static>(&self) -> Option<&'a T> {
        self.graph.state::<T>()
    }

    /// The running stats of every builtin module, as of this sample. This is
    /// what the module JSON in a [`StatsSnapshotFrame`] is built from.
    pub fn projection(&self) -> SubtrActorResult<&'a StatsProjectionState> {
        self.graph.state::<StatsProjectionState>().ok_or_else(|| {
            SubtrActorError::new(SubtrActorErrorVariant::CallbackError(
                "missing StatsProjectionState in stats sample".to_owned(),
            ))
        })
    }

    /// The modules this collector was built with.
    pub fn module_names(&self) -> &'a [&'static str] {
        &self.modules.module_names
    }

    /// One module's snapshot JSON, as it appears in the
    /// [`StatsSnapshotFrame`] for this sample. `None` for modules with no
    /// per-frame snapshot.
    pub fn module_json(&self, module_name: &str) -> SubtrActorResult<Option<Value>> {
        builtin_snapshot_frame_json(module_name, self.graph, self.replay_meta)
    }

    /// The full snapshot frame
    /// [`get_snapshot_data`](StatsCollector::get_snapshot_data) would have
    /// captured for this sample.
    pub fn snapshot_frame(&self) -> SubtrActorResult<StatsSnapshotFrame> {
        let modules = self
            .modules
            .frame_modules_json(self.graph, self.replay_meta)?;
        self.frame.clone().map_modules(|()| Ok(modules))
    }
}

/// What [`StatsCollector::get_sampled_data`] and
/// [`StatsSampleCollector::into_sampled_data`] return once the replay finishes:
/// replay metadata, canonical events, end-of-replay summary, and the finished
/// analysis graph for typed final-state access.
///
/// JSON exports ([`config_json`](Self::config_json),
/// [`modules_json`](Self::modules_json),
/// [`into_captured_data`](Self::into_captured_data)) are built on demand so
/// typed consumers pay zero `serde_json::Value` serialization cost.
pub struct SampledStatsData {
    pub replay_meta: ReplayMeta,
    /// Canonical graph events finalized for this pass. With the default module
    /// set ([`StatsCollector::new`]), these match
    /// [`StatsTimelineEventCollector`](crate::StatsTimelineEventCollector);
    /// with a selected subset of modules, they reflect the nodes in that
    /// selection's graph, as in [`CapturedStatsData::events`].
    pub events: ReplayStatsTimelineEvents,
    /// Activity, positioning and boost-track summaries matching
    /// [`StatsTimelineEventCollector`](crate::StatsTimelineEventCollector).
    pub summary: ReplayStatsSummary,
    graph: AnalysisGraph,
    modules: BuiltinModuleSelection,
}

impl fmt::Debug for SampledStatsData {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SampledStatsData")
            .field("replay_meta", &self.replay_meta)
            .field("events", &self.events)
            .field("summary", &self.summary)
            .field("module_names", &self.modules.module_names)
            .finish_non_exhaustive()
    }
}

impl SampledStatsData {
    pub(super) fn new(
        replay_meta: ReplayMeta,
        events: ReplayStatsTimelineEvents,
        summary: ReplayStatsSummary,
        graph: AnalysisGraph,
        modules: BuiltinModuleSelection,
    ) -> Self {
        Self {
            replay_meta,
            events,
            summary,
            graph,
            modules,
        }
    }

    /// The finished analysis graph.
    pub fn graph(&self) -> &AnalysisGraph {
        &self.graph
    }

    /// Consumes this result and returns the finished analysis graph.
    pub fn into_graph(self) -> AnalysisGraph {
        self.graph
    }

    /// Any analysis node's final state.
    pub fn state<T: 'static>(&self) -> Option<&T> {
        self.graph.state::<T>()
    }

    /// The final projected stats of every builtin module.
    pub fn projection(&self) -> SubtrActorResult<&StatsProjectionState> {
        self.graph.state::<StatsProjectionState>().ok_or_else(|| {
            SubtrActorError::new(SubtrActorErrorVariant::CallbackError(
                "missing StatsProjectionState in sampled stats data".to_owned(),
            ))
        })
    }

    /// The modules this collector was built with.
    pub fn module_names(&self) -> &[&'static str] {
        &self.modules.module_names
    }

    /// Each selected module's snapshot config as JSON, as in
    /// [`CapturedStatsData::config`].
    pub fn config_json(&self) -> SubtrActorResult<Map<String, Value>> {
        self.modules.snapshot_config_json(&self.graph)
    }

    /// Each selected module's final stats as JSON, as in
    /// [`CapturedStatsData::modules`].
    pub fn modules_json(&self) -> SubtrActorResult<Map<String, Value>> {
        self.modules.modules_json(&self.graph)
    }

    /// Builds the [`CapturedStatsData`] that
    /// [`get_captured_data`](StatsCollector::get_captured_data) would have
    /// returned, given the frames built from the samples (for example with
    /// [`StatsSample::snapshot_frame`]). The summary is dropped.
    pub fn into_captured_data<F>(self, frames: Vec<F>) -> SubtrActorResult<CapturedStatsData<F>> {
        Ok(CapturedStatsData {
            config: self.modules.snapshot_config_json(&self.graph)?,
            modules: self.modules.modules_json(&self.graph)?,
            replay_meta: self.replay_meta,
            events: self.events,
            frames,
        })
    }
}
