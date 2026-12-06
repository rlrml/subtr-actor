use serde::Serialize;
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
    /// sample: it falls on the same frame or within the same time step.
    /// Consumers that store samples should overwrite the last one.
    FinalReplacesPrevious,
}

/// A borrowed view of the stats graph at one sampled frame, passed to the
/// callback of [`StatsCollector::get_sampled_data`].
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

/// What [`StatsCollector::get_sampled_data`] returns once the replay finishes:
/// everything from the pass except the per-sample stats, which went to the
/// callback.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct SampledStatsData {
    pub replay_meta: ReplayMeta,
    /// Each module's snapshot config, as in [`CapturedStatsData::config`].
    pub config: Map<String, Value>,
    /// Each module's final stats, as in [`CapturedStatsData::modules`].
    pub modules: Map<String, Value>,
    /// The replay's events, the same as
    /// [`StatsTimelineEventCollector`](crate::StatsTimelineEventCollector)'s.
    pub events: ReplayStatsTimelineEvents,
    /// Activity, positioning and boost-track summaries, the same as
    /// [`StatsTimelineEventCollector`](crate::StatsTimelineEventCollector)'s.
    pub summary: ReplayStatsSummary,
}

impl SampledStatsData {
    /// The data [`get_captured_data`](StatsCollector::get_captured_data) would
    /// have returned, given the frames built from the samples (for example
    /// with [`StatsSample::snapshot_frame`]). The summary is dropped.
    pub fn into_captured_data<F>(self, frames: Vec<F>) -> CapturedStatsData<F> {
        CapturedStatsData {
            replay_meta: self.replay_meta,
            config: self.config,
            modules: self.modules,
            events: self.events,
            frames,
        }
    }
}
