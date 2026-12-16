use crate::stats::analysis_graph::replay_meta::ReplayMetaTracker;
use crate::util::hash::HashSet;
use std::marker::PhantomData;

use serde_json::{Map, Value};

use crate::collector::frame_resolution::{
    FinalStatsFrameAction, StatsFramePersistenceController, StatsFrameResolution,
};
use crate::stats::analysis_graph::{
    AnalysisGraph, AnalysisStateRef, ProjectedStatsModules, StatsProjectionMaterialization,
    StatsProjectionNode, graph_with_builtin_analysis_nodes,
};
use crate::stats::calculators::ReplayFrameInputBuilder;
use crate::stats::timeline::build_deferred_frame_legacy_timeline_graph;
use crate::stats::timeline::replay_stats_summary;
use crate::*;

use super::builtins::{
    builtin_module_json, builtin_snapshot_config_json, builtin_snapshot_frame_json,
    builtin_stats_module_names, default_stats_module_names,
};
use super::playback::{
    CapturedStatsData, CapturedStatsFrame, StatsSnapshotData, StatsSnapshotFrame,
};
use super::sample::{SampledStatsData, StatsSample, StatsSampleKind};
use super::types::{CollectedStats, CollectedStatsModule, serialize_to_json_value};

#[derive(Default)]
enum SampleMode {
    #[default]
    Aggregate,
    Timeline,
}

/// Map a stats-module name to the analysis node that provides its state.
///
/// Most modules share their providing node's name. The exceptions are modules
/// that are a second view onto another node's calculator: `core` is served by
/// the `match_stats` node, and `flip_reset` is served by `dodge_reset`. This is
/// the only place that translation lives — there is no global node-name alias
/// table.
fn stats_module_analysis_node_name(module_name: &str) -> &str {
    match module_name {
        "core" => "match_stats",
        "flip_reset" => "dodge_reset",
        other => other,
    }
}

pub(super) struct BuiltinModuleSelection {
    pub(super) module_names: Vec<&'static str>,
}

impl BuiltinModuleSelection {
    fn all() -> Self {
        Self {
            module_names: default_stats_module_names().to_vec(),
        }
    }

    fn from_names<I, S>(module_names: I) -> SubtrActorResult<Self>
    where
        I: IntoIterator<Item = S>,
        S: AsRef<str>,
    {
        let mut selected = Vec::new();
        let mut seen = HashSet::default();
        for module_name in module_names {
            let module_name = module_name.as_ref();
            let resolved_name = builtin_stats_module_names()
                .iter()
                .copied()
                .find(|candidate| *candidate == module_name)
                .ok_or_else(|| {
                    SubtrActorError::new(SubtrActorErrorVariant::UnknownStatsModuleName(
                        module_name.to_owned(),
                    ))
                })?;
            if seen.insert(resolved_name) {
                selected.push(resolved_name);
            }
        }
        Ok(Self {
            module_names: selected,
        })
    }

    fn graph(&self) -> SubtrActorResult<AnalysisGraph> {
        self.graph_with_projection_mode(false)
    }

    fn projected_modules(&self) -> ProjectedStatsModules {
        let mut modules = ProjectedStatsModules::EMPTY;
        for &module_name in &self.module_names {
            modules.insert(ProjectedStatsModules::from_module_name(module_name));
            if module_name == "ball_carry" {
                // `frame_modules_json` also emits `air_dribble` alongside
                // `ball_carry` from `projection.ball_carry`.
                modules.insert(ProjectedStatsModules::AIR_DRIBBLE);
            }
        }
        modules
    }

    /// `final_only` skips per-frame projection snapshots; only valid when
    /// module states are read after the replay finishes.
    fn graph_with_projection_mode(&self, final_only: bool) -> SubtrActorResult<AnalysisGraph> {
        if self.module_names == default_stats_module_names() {
            let mut projection = StatsProjectionNode::new();
            if final_only {
                projection = projection.with_final_only_materialization();
            }
            return Ok(build_deferred_frame_legacy_timeline_graph(projection));
        }
        let mut projection = StatsProjectionNode::with_projected_modules(self.projected_modules());
        if final_only {
            projection = projection.with_final_only_materialization();
        }
        let node_names: Vec<&str> = self
            .module_names
            .iter()
            .map(|module_name| stats_module_analysis_node_name(module_name))
            .collect();
        let mut graph = graph_with_builtin_analysis_nodes(node_names)?;
        graph.push_node(projection);
        Ok(graph)
    }

    fn collected_modules(
        &self,
        graph: &AnalysisGraph,
    ) -> SubtrActorResult<Vec<CollectedStatsModule>> {
        self.module_names
            .iter()
            .copied()
            .map(|module_name| {
                Ok(CollectedStatsModule {
                    name: module_name,
                    value: builtin_module_json(module_name, graph)?,
                })
            })
            .collect()
    }

    pub(super) fn modules_json(
        &self,
        graph: &AnalysisGraph,
    ) -> SubtrActorResult<Map<String, Value>> {
        let mut modules = Map::new();
        for module_name in self.module_names.iter().copied() {
            modules.insert(
                module_name.to_owned(),
                builtin_module_json(module_name, graph)?,
            );
        }
        Ok(modules)
    }

    pub(super) fn frame_modules_json(
        &self,
        graph: &AnalysisGraph,
        replay_meta: &ReplayMeta,
    ) -> SubtrActorResult<Map<String, Value>> {
        let mut modules = Map::new();
        for module_name in self.module_names.iter().copied() {
            if let Some(snapshot) = builtin_snapshot_frame_json(module_name, graph, replay_meta)? {
                modules.insert(module_name.to_owned(), snapshot);
            }
            if module_name == "ball_carry"
                && let Some(snapshot) =
                    builtin_snapshot_frame_json("air_dribble", graph, replay_meta)?
            {
                modules.insert("air_dribble".to_owned(), snapshot);
            }
        }
        Ok(modules)
    }

    pub(super) fn snapshot_config_json(
        &self,
        graph: &AnalysisGraph,
    ) -> SubtrActorResult<Map<String, Value>> {
        let mut config = Map::new();
        for module_name in self.module_names.iter().copied() {
            if let Some(module_config) = builtin_snapshot_config_json(module_name, graph)? {
                config.insert(module_name.to_owned(), module_config);
            }
        }
        Ok(config)
    }

    fn snapshot_frame(
        &self,
        graph: &AnalysisGraph,
        replay_meta: &ReplayMeta,
    ) -> SubtrActorResult<StatsSnapshotFrame> {
        let header = stats_frame_header(graph)?;
        let modules = self.frame_modules_json(graph, replay_meta)?;
        header.map_modules(|()| Ok(modules))
    }
}

/// The frame-level fields of a stats snapshot (everything but the modules),
/// read from the graph's current state.
pub(super) fn stats_frame_header(
    graph: &AnalysisGraph,
) -> SubtrActorResult<CapturedStatsFrame<()>> {
    let frame = graph.state::<FrameInfo>().ok_or_else(|| {
        SubtrActorError::new(SubtrActorErrorVariant::CallbackError(
            "missing FrameInfo state while snapshotting stats frame".to_owned(),
        ))
    })?;
    let gameplay = graph.state::<GameplayState>().ok_or_else(|| {
        SubtrActorError::new(SubtrActorErrorVariant::CallbackError(
            "missing GameplayState state while snapshotting stats frame".to_owned(),
        ))
    })?;
    let live_play_state = graph.state::<LivePlayState>().cloned().unwrap_or_default();
    Ok(CapturedStatsFrame {
        frame_number: frame.frame_number,
        time: frame.time,
        dt: frame.dt,
        seconds_remaining: frame.seconds_remaining,
        game_state: gameplay.game_state,
        ball_has_been_hit: gameplay.ball_has_been_hit,
        kickoff_countdown_time: gameplay.kickoff_countdown_time,
        gameplay_phase: live_play_state.gameplay_phase,
        is_live_play: live_play_state.is_live_play,
        modules: (),
    })
}

pub fn builtin_stats_graph_snapshot_json(
    graph: &AnalysisGraph,
    replay_meta: Option<&ReplayMeta>,
) -> SubtrActorResult<Value> {
    let modules = BuiltinModuleSelection::all();
    let frame = if let Some(replay_meta) = replay_meta {
        if graph.state::<FrameInfo>().is_some() && graph.state::<GameplayState>().is_some() {
            serialize_to_json_value(&modules.snapshot_frame(graph, replay_meta)?)?
        } else {
            Value::Null
        }
    } else {
        Value::Null
    };

    let mut payload = Map::new();
    payload.insert(
        "module_names".to_owned(),
        serialize_to_json_value(&modules.module_names)?,
    );
    payload.insert(
        "config".to_owned(),
        Value::Object(modules.snapshot_config_json(graph)?),
    );
    payload.insert(
        "modules".to_owned(),
        Value::Object(modules.modules_json(graph)?),
    );
    payload.insert("frame".to_owned(), frame);
    Ok(Value::Object(payload))
}

pub trait FrameTransform {
    type Output;

    fn transform(
        &mut self,
        replay_meta: &ReplayMeta,
        frame: StatsSnapshotFrame,
    ) -> SubtrActorResult<Self::Output>;
}

impl<F, T> FrameTransform for F
where
    F: FnMut(&ReplayMeta, StatsSnapshotFrame) -> SubtrActorResult<T>,
{
    type Output = T;

    fn transform(
        &mut self,
        replay_meta: &ReplayMeta,
        frame: StatsSnapshotFrame,
    ) -> SubtrActorResult<Self::Output> {
        self(replay_meta, frame)
    }
}

#[derive(Default, Clone, Copy)]
pub struct IdentityFrameTransform;

impl FrameTransform for IdentityFrameTransform {
    type Output = StatsSnapshotFrame;

    fn transform(
        &mut self,
        _replay_meta: &ReplayMeta,
        frame: StatsSnapshotFrame,
    ) -> SubtrActorResult<Self::Output> {
        Ok(frame)
    }
}

pub struct ModuleFrameTransform<F> {
    transform: F,
}

impl<F> ModuleFrameTransform<F> {
    fn new(transform: F) -> Self {
        Self { transform }
    }
}

impl<F, Modules> FrameTransform for ModuleFrameTransform<F>
where
    F: FnMut(Map<String, Value>) -> SubtrActorResult<Modules>,
{
    type Output = CapturedStatsFrame<Modules>;

    fn transform(
        &mut self,
        _replay_meta: &ReplayMeta,
        frame: StatsSnapshotFrame,
    ) -> SubtrActorResult<Self::Output> {
        frame.map_modules(&mut self.transform)
    }
}

struct ReplayStatsFrameTransform;

impl FrameTransform for ReplayStatsFrameTransform {
    type Output = ReplayStatsFrame;

    fn transform(
        &mut self,
        replay_meta: &ReplayMeta,
        frame: StatsSnapshotFrame,
    ) -> SubtrActorResult<Self::Output> {
        CapturedStatsData::<StatsSnapshotFrame> {
            replay_meta: replay_meta.clone(),
            config: Map::new(),
            modules: Map::new(),
            events: ReplayStatsTimelineEvents::default(),
            frames: Vec::new(),
        }
        .replay_stats_frame(&frame)
    }
}

pub struct StatsCollector<T = StatsSnapshotFrame, F = IdentityFrameTransform> {
    modules: BuiltinModuleSelection,
    graph: AnalysisGraph,
    events_finalized: bool,
    replay_meta: Option<ReplayMeta>,
    frame_transform: F,
    captured_frames: Option<Vec<T>>,
    sample_mode: SampleMode,
    frame_input_builder: ReplayFrameInputBuilder,
    replay_meta_tracker: ReplayMetaTracker,
    last_sample_time: Option<f32>,
    /// Summed `dt` of evaluated frames in live play, for the replay summary.
    live_play_seconds: f32,
    frame_persistence: StatsFramePersistenceController,
    _marker: PhantomData<T>,
}

impl Default for StatsCollector<StatsSnapshotFrame, IdentityFrameTransform> {
    fn default() -> Self {
        Self::new()
    }
}

impl StatsCollector<StatsSnapshotFrame, IdentityFrameTransform> {
    /// Creates a collector with the default non-model-backed stats modules.
    /// `expected_goals` remains available through
    /// [`with_builtin_module_names`](Self::with_builtin_module_names), but is
    /// deliberately opt-in.
    pub fn new() -> Self {
        Self::with_selection_and_frame_transform(
            BuiltinModuleSelection::all(),
            IdentityFrameTransform,
        )
        .expect("builtin stats modules should resolve without conflicts")
    }

    pub fn only_modules<I>(modules: I) -> Self
    where
        I: IntoIterator,
        I::Item: AsRef<str>,
    {
        Self::try_only_modules(modules).expect("builtin stats module names should be valid")
    }

    pub fn try_only_modules<I>(modules: I) -> SubtrActorResult<Self>
    where
        I: IntoIterator,
        I::Item: AsRef<str>,
    {
        Self::with_builtin_module_names(modules)
    }

    pub fn with_builtin_module_names<I, S>(module_names: I) -> SubtrActorResult<Self>
    where
        I: IntoIterator<Item = S>,
        S: AsRef<str>,
    {
        Self::with_selection_and_frame_transform(
            BuiltinModuleSelection::from_names(module_names)?,
            IdentityFrameTransform,
        )
    }

    pub fn get_snapshot_data(self, replay: &boxcars::Replay) -> SubtrActorResult<StatsSnapshotData>
    where
        IdentityFrameTransform: FrameTransform<Output = StatsSnapshotFrame>,
    {
        self.capture_frames().get_captured_data(replay)
    }

    /// Wraps this collector into a [`StatsSampleCollector`] that hands each
    /// sampled frame to `on_sample` as a borrowed [`StatsSample`] instead of
    /// building JSON snapshot frames.
    ///
    /// Use this when composing stats sampling with other collectors in a single
    /// [`ReplayProcessor::process_all`] pass; for a standalone pass over a
    /// replay, prefer [`get_sampled_data`](Self::get_sampled_data).
    pub fn into_sample_collector<C>(mut self, on_sample: C) -> StatsSampleCollector<C>
    where
        C: FnMut(&StatsSample<'_>) -> SubtrActorResult<()>,
    {
        self.sample_mode = SampleMode::Timeline;
        self.captured_frames = None;
        StatsSampleCollector {
            collector: self,
            on_sample,
        }
    }

    /// Runs the replay through the same graph and frame sampling as
    /// [`get_snapshot_data`](StatsCollector::get_snapshot_data), but instead of
    /// building a JSON snapshot for each sampled frame, calls `on_sample` with a
    /// borrowed [`StatsSample`] view of the graph's typed state.
    ///
    /// Use it to read the stats you need straight from the accumulators
    /// ([`StatsSample::projection`]) or any node's state
    /// ([`StatsSample::state`]) at each sample, without materializing every
    /// module's JSON. [`StatsSample::snapshot_frame`] still builds the exact
    /// frame `get_snapshot_data` would have captured, if you need it for some
    /// samples.
    ///
    /// Samples follow [`with_frame_resolution`](StatsCollector::with_frame_resolution).
    /// When the replay's final frame shares the previous sample's `frame_number`,
    /// `on_sample` is invoked again after `AnalysisGraph::finish` with
    /// [`StatsSampleKind::FinalReplacesPrevious`]; consumers that store samples
    /// should overwrite the last entry rather than appending a duplicate.
    ///
    /// Returns [`SampledStatsData`] carrying replay metadata, finalized events,
    /// the end-of-replay [`ReplayStatsSummary`], and the finished analysis
    /// graph (with JSON exports built only if requested). With the default
    /// module set ([`StatsCollector::new`]), `events` and `summary` match
    /// [`StatsTimelineEventCollector`]; with a selected subset of modules,
    /// `events` reflects only the nodes in that selection's graph, just as in
    /// [`CapturedStatsData`].
    pub fn get_sampled_data<C>(
        self,
        replay: &boxcars::Replay,
        on_sample: C,
    ) -> SubtrActorResult<SampledStatsData>
    where
        C: FnMut(&StatsSample<'_>) -> SubtrActorResult<()>,
    {
        let mut run = self.into_sample_collector(on_sample);
        let mut processor = ReplayProcessor::new(replay)?;
        processor.process(&mut run)?;
        if run.collector.replay_meta.is_none() {
            run.collector.replay_meta = Some(processor.get_replay_meta()?);
        }
        run.into_sampled_data()
    }

    /// Collect the legacy full per-frame stats timeline as JSON.
    ///
    /// This serializes cumulative team/player partial sums on every captured
    /// frame. Prefer `StatsTimelineEventCollector` for compact event-backed
    /// timeline transfer.
    pub fn get_legacy_stats_timeline_value(
        self,
        replay: &boxcars::Replay,
    ) -> SubtrActorResult<Value> {
        serialize_to_json_value(&self.get_legacy_replay_stats_timeline(replay)?)
    }

    /// Collect the legacy full per-frame stats timeline.
    ///
    /// This preserves the pre-event-transfer snapshot shape for compatibility
    /// and parity checks.
    pub fn get_legacy_replay_stats_timeline(
        self,
        replay: &boxcars::Replay,
    ) -> SubtrActorResult<ReplayStatsTimeline> {
        self.with_frame_transform(ReplayStatsFrameTransform)
            .capture_frames()
            .get_captured_data(replay)?
            .into_legacy_replay_stats_timeline()
    }

    #[deprecated(
        note = "use get_legacy_stats_timeline_value for full partial-sum snapshots, or StatsTimelineEventCollector for compact event-backed timelines"
    )]
    pub fn get_stats_timeline_value(self, replay: &boxcars::Replay) -> SubtrActorResult<Value> {
        self.get_legacy_stats_timeline_value(replay)
    }

    #[deprecated(
        note = "use get_legacy_stats_timeline_value for full partial-sum snapshots, or StatsTimelineEventCollector for compact event-backed timelines"
    )]
    pub fn get_replay_stats_timeline(
        self,
        replay: &boxcars::Replay,
    ) -> SubtrActorResult<ReplayStatsTimeline> {
        self.get_legacy_replay_stats_timeline(replay)
    }

    pub fn into_snapshot_data(self) -> SubtrActorResult<StatsSnapshotData> {
        self.into_captured_data()
    }

    pub fn into_legacy_stats_timeline_value(self) -> SubtrActorResult<Value> {
        self.into_snapshot_data()?.to_legacy_stats_timeline_value()
    }

    pub fn into_legacy_replay_stats_timeline(self) -> SubtrActorResult<ReplayStatsTimeline> {
        self.into_snapshot_data()?
            .into_legacy_replay_stats_timeline()
    }

    #[deprecated(
        note = "use into_legacy_stats_timeline_value for full partial-sum snapshots, or StatsTimelineEventCollector for compact event-backed timelines"
    )]
    pub fn into_stats_timeline_value(self) -> SubtrActorResult<Value> {
        self.into_legacy_stats_timeline_value()
    }

    #[deprecated(
        note = "use into_legacy_replay_stats_timeline for full partial-sum snapshots, or StatsTimelineEventCollector for compact event-backed timelines"
    )]
    pub fn into_replay_stats_timeline(self) -> SubtrActorResult<ReplayStatsTimeline> {
        self.into_legacy_replay_stats_timeline()
    }
}

impl<T, F> StatsCollector<T, F> {
    fn with_selection_and_frame_transform(
        modules: BuiltinModuleSelection,
        frame_transform: F,
    ) -> SubtrActorResult<Self> {
        Ok(Self {
            graph: modules.graph()?,
            events_finalized: false,
            modules,
            replay_meta: None,
            frame_transform,
            captured_frames: None,
            sample_mode: SampleMode::Aggregate,
            frame_input_builder: ReplayFrameInputBuilder::default(),
            replay_meta_tracker: ReplayMetaTracker::default(),
            last_sample_time: None,
            live_play_seconds: 0.0,
            frame_persistence: StatsFramePersistenceController::new(StatsFrameResolution::default()),
            _marker: PhantomData,
        })
    }

    pub fn capture_frames(mut self) -> Self {
        self.captured_frames = Some(Vec::new());
        self.sample_mode = SampleMode::Timeline;
        self
    }

    pub fn with_frame_transform<U, G>(self, frame_transform: G) -> StatsCollector<U, G> {
        let StatsCollector {
            modules,
            graph,
            events_finalized,
            replay_meta,
            captured_frames,
            sample_mode,
            frame_input_builder,
            replay_meta_tracker,
            last_sample_time,
            live_play_seconds,
            frame_persistence,
            ..
        } = self;
        StatsCollector {
            modules,
            graph,
            events_finalized,
            replay_meta,
            frame_transform,
            captured_frames: captured_frames.map(|_| Vec::new()),
            sample_mode,
            frame_input_builder,
            replay_meta_tracker,
            last_sample_time,
            live_play_seconds,
            frame_persistence,
            _marker: PhantomData,
        }
    }

    pub fn with_module_transform<Modules, G>(
        self,
        transform: G,
    ) -> StatsCollector<CapturedStatsFrame<Modules>, ModuleFrameTransform<G>>
    where
        G: FnMut(Map<String, Value>) -> SubtrActorResult<Modules>,
    {
        self.with_frame_transform(ModuleFrameTransform::new(transform))
    }

    pub fn with_frame_resolution(mut self, resolution: StatsFrameResolution) -> Self {
        self.frame_persistence = StatsFramePersistenceController::new(resolution);
        self
    }

    /// Judges the replay against `arena` instead of the geometry looked up
    /// from its map name; see [`resolve_arena_geometry`].
    pub fn with_arena_geometry(mut self, arena: ArenaGeometry) -> Self {
        self.graph.set_arena_geometry(arena);
        self
    }

    pub fn get_stats(mut self, replay: &boxcars::Replay) -> SubtrActorResult<CollectedStats>
    where
        F: FrameTransform<Output = T>,
    {
        self.sample_mode = SampleMode::Aggregate;
        if self.captured_frames.is_none() {
            let mut graph = self.modules.graph_with_projection_mode(true)?;
            if let Some(arena) = self.graph.arena_geometry_override() {
                graph.set_arena_geometry(arena);
            }
            self.graph = graph;
        }
        let mut processor = ReplayProcessor::new(replay)?;
        processor.process(&mut self)?;
        if self.replay_meta.is_none() {
            self.replay_meta = Some(processor.get_replay_meta()?);
        }
        self.into_stats()
    }

    pub fn get_captured_data(
        mut self,
        replay: &boxcars::Replay,
    ) -> SubtrActorResult<CapturedStatsData<T>>
    where
        F: FrameTransform<Output = T>,
    {
        let mut processor = ReplayProcessor::new(replay)?;
        processor.process(&mut self)?;
        if self.replay_meta.is_none() {
            self.replay_meta = Some(processor.get_replay_meta()?);
        }
        self.into_captured_data()
    }

    pub fn into_stats(self) -> SubtrActorResult<CollectedStats> {
        let replay_meta = self
            .replay_meta
            .ok_or_else(|| SubtrActorError::new(SubtrActorErrorVariant::CouldNotBuildReplayMeta))?;
        Ok(CollectedStats {
            replay_meta,
            modules: self.modules.collected_modules(&self.graph)?,
        })
    }

    /// Consumes the collected reports, frames, and projected graph events.
    ///
    /// Before `Collector::finish_replay`, events retain their interim lifecycles.
    /// Completed replay collection yields the full finalized event set. Frame
    /// sampling does not limit events, and module dependencies may contribute
    /// additional event streams.
    pub fn into_captured_data(mut self) -> SubtrActorResult<CapturedStatsData<T>> {
        let frames = self.captured_frames.take().unwrap_or_default();
        self.captured_data_with_frames(frames)
    }

    fn into_sampled_data(mut self) -> SubtrActorResult<SampledStatsData> {
        let replay_meta = self
            .replay_meta
            .take()
            .ok_or_else(|| SubtrActorError::new(SubtrActorErrorVariant::CouldNotBuildReplayMeta))?;
        if !self.events_finalized {
            self.graph.project_events_now()?;
        }
        let events = crate::stats::timeline::reduced_timeline_events(&self.graph);
        let summary =
            replay_stats_summary(&self.graph, &replay_meta, &events, self.live_play_seconds);
        Ok(SampledStatsData::new(
            replay_meta,
            events,
            summary,
            self.graph,
            self.modules,
        ))
    }

    fn captured_data_with_frames<U>(
        mut self,
        frames: Vec<U>,
    ) -> SubtrActorResult<CapturedStatsData<U>> {
        let replay_meta = self
            .replay_meta
            .take()
            .ok_or_else(|| SubtrActorError::new(SubtrActorErrorVariant::CouldNotBuildReplayMeta))?;
        if !self.events_finalized {
            self.graph.project_events_now()?;
        }
        Ok(CapturedStatsData {
            config: self.modules.snapshot_config_json(&self.graph)?,
            modules: self.modules.modules_json(&self.graph)?,
            events: crate::stats::timeline::reduced_timeline_events(&self.graph),
            replay_meta,
            frames,
        })
    }

    /// Evaluates the graph for one frame. Returns the emitted `dt` if this
    /// frame is a sample under the frame resolution and `sampling` is set.
    fn advance_frame(
        &mut self,
        processor: &dyn ProcessorView,
        frame_number: usize,
        current_time: f32,
        sampling: bool,
    ) -> SubtrActorResult<Option<f32>> {
        self.refresh_replay_meta(processor)?;

        let dt = self
            .last_sample_time
            .map(|last_time| (current_time - last_time).max(0.0))
            .unwrap_or(0.0);
        let frame_input = match self.sample_mode {
            SampleMode::Aggregate => {
                self.frame_input_builder
                    .aggregate(processor, frame_number, current_time, dt)
            }
            SampleMode::Timeline => {
                self.frame_input_builder
                    .timeline(processor, frame_number, current_time, dt)
            }
        };

        // Whether this frame is a sample depends only on its time, so decide
        // before evaluating and let the projection skip materializing the
        // stats on frames nobody reads.
        let emitted_dt = if sampling {
            assert!(
                self.replay_meta.is_some(),
                "replay metadata should be initialized before snapshotting"
            );
            let emitted_dt = self.frame_persistence.on_frame(frame_number, current_time);
            let materialization = StatsProjectionMaterialization {
                materialize: emitted_dt.is_some(),
            };
            self.graph.evaluate_with_states(&[
                AnalysisStateRef::of(&frame_input),
                AnalysisStateRef::of(&materialization),
            ])?;
            emitted_dt
        } else {
            self.graph.evaluate_with_state(&frame_input)?;
            None
        };
        if dt.is_finite()
            && dt > 0.0
            && self
                .graph
                .state::<LivePlayState>()
                .is_some_and(|state| state.is_live_play)
        {
            self.live_play_seconds += dt;
        }
        self.last_sample_time = Some(current_time);
        Ok(emitted_dt)
    }

    /// Finishes the graph and settles the replay metadata after the last frame.
    fn finish_graph(&mut self, processor: &dyn ProcessorView) -> SubtrActorResult<()> {
        let refreshed_meta = self
            .replay_meta_tracker
            .refresh(processor, &mut self.graph)?;
        self.graph.finish()?;
        self.events_finalized = true;
        let replay_meta = match (refreshed_meta, self.replay_meta.take()) {
            (Some(mut meta), Some(existing)) => {
                preserve_resolved_player_info(&mut meta, &existing);
                meta
            }
            (Some(meta), None) => meta,
            (None, Some(existing)) => existing,
            (None, None) => processor.get_replay_meta()?,
        };
        self.replay_meta = Some(replay_meta);
        Ok(())
    }

    /// How the post-finish state should be recorded as the last sample, if at all.
    fn final_frame_action(&self) -> Option<FinalStatsFrameAction> {
        let frame = self.graph.state::<FrameInfo>()?;
        self.frame_persistence
            .final_frame_action(frame.frame_number, frame.time)
    }

    fn emit_sample<C>(
        &self,
        dt: f32,
        kind: StatsSampleKind,
        on_sample: &mut C,
    ) -> SubtrActorResult<()>
    where
        C: FnMut(&StatsSample<'_>) -> SubtrActorResult<()>,
    {
        let replay_meta = self
            .replay_meta
            .as_ref()
            .expect("replay metadata should be initialized before snapshotting");
        let mut frame = stats_frame_header(&self.graph)?;
        frame.dt = dt;
        on_sample(&StatsSample::new(
            frame,
            kind,
            replay_meta,
            &self.graph,
            &self.modules,
        ))
    }

    fn capture_frame_snapshot(
        &mut self,
        replay_meta: &ReplayMeta,
        frame: StatsSnapshotFrame,
    ) -> SubtrActorResult<()>
    where
        F: FrameTransform<Output = T>,
    {
        if let Some(frames) = &mut self.captured_frames {
            frames.push(self.frame_transform.transform(replay_meta, frame)?);
        }
        Ok(())
    }

    fn replace_last_frame_snapshot(
        &mut self,
        replay_meta: &ReplayMeta,
        frame: StatsSnapshotFrame,
    ) -> SubtrActorResult<()>
    where
        F: FrameTransform<Output = T>,
    {
        if let Some(frames) = &mut self.captured_frames
            && let Some(last_frame) = frames.last_mut()
        {
            *last_frame = self.frame_transform.transform(replay_meta, frame)?;
        }
        Ok(())
    }

    fn refresh_replay_meta(&mut self, processor: &dyn ProcessorView) -> SubtrActorResult<()> {
        if let Some(replay_meta) = self
            .replay_meta_tracker
            .refresh(processor, &mut self.graph)?
        {
            self.replay_meta = Some(replay_meta);
        }
        Ok(())
    }
}

impl<T, F> Collector for StatsCollector<T, F>
where
    F: FrameTransform<Output = T>,
{
    fn process_frame(
        &mut self,
        processor: &dyn ProcessorView,
        _frame: &boxcars::Frame,
        frame_number: usize,
        current_time: f32,
    ) -> SubtrActorResult<TimeAdvance> {
        let sampling = self.captured_frames.is_some();
        if let Some(emitted_dt) =
            self.advance_frame(processor, frame_number, current_time, sampling)?
        {
            let replay_meta = self
                .replay_meta
                .clone()
                .expect("replay metadata should be initialized before snapshotting");
            let mut frame = self.modules.snapshot_frame(&self.graph, &replay_meta)?;
            frame.dt = emitted_dt;
            self.capture_frame_snapshot(&replay_meta, frame)?;
        }
        Ok(TimeAdvance::NextFrame)
    }

    fn finish_replay(&mut self, processor: &dyn ProcessorView) -> SubtrActorResult<()> {
        self.finish_graph(processor)?;
        if self.captured_frames.is_none() {
            return Ok(());
        }
        let Some(action) = self.final_frame_action() else {
            return Ok(());
        };
        let replay_meta = self
            .replay_meta
            .clone()
            .expect("replay metadata is set by finish_graph");
        let mut final_snapshot = self.modules.snapshot_frame(&self.graph, &replay_meta)?;
        match action {
            FinalStatsFrameAction::Append { dt } => {
                final_snapshot.dt = dt;
                self.capture_frame_snapshot(&replay_meta, final_snapshot)?;
            }
            FinalStatsFrameAction::ReplaceLast { dt } => {
                final_snapshot.dt = dt;
                self.replace_last_frame_snapshot(&replay_meta, final_snapshot)?;
            }
        }
        Ok(())
    }
}

/// A [`Collector`] that drives a [`StatsCollector`] over a replay and passes
/// each sampled frame to a callback as a borrowed [`StatsSample`], instead of
/// building JSON snapshot frames.
///
/// Built with [`StatsCollector::into_sample_collector`]. Can be run standalone
/// via [`Collector::process_replay`] or combined with other collectors in a
/// single pass via [`ReplayProcessor::process_all`], then finalized with
/// [`into_sampled_data`](Self::into_sampled_data).
pub struct StatsSampleCollector<C> {
    collector: StatsCollector<StatsSnapshotFrame, IdentityFrameTransform>,
    on_sample: C,
}

impl<C> StatsSampleCollector<C> {
    /// Consumes this collector and returns the finalized [`SampledStatsData`].
    pub fn into_sampled_data(self) -> SubtrActorResult<SampledStatsData> {
        self.collector.into_sampled_data()
    }
}

impl<C> Collector for StatsSampleCollector<C>
where
    C: FnMut(&StatsSample<'_>) -> SubtrActorResult<()>,
{
    fn process_frame(
        &mut self,
        processor: &dyn ProcessorView,
        _frame: &boxcars::Frame,
        frame_number: usize,
        current_time: f32,
    ) -> SubtrActorResult<TimeAdvance> {
        if let Some(emitted_dt) =
            self.collector
                .advance_frame(processor, frame_number, current_time, true)?
        {
            self.collector
                .emit_sample(emitted_dt, StatsSampleKind::Frame, &mut self.on_sample)?;
        }
        Ok(TimeAdvance::NextFrame)
    }

    fn finish_replay(&mut self, processor: &dyn ProcessorView) -> SubtrActorResult<()> {
        self.collector.finish_graph(processor)?;
        let (dt, kind) = match self.collector.final_frame_action() {
            Some(FinalStatsFrameAction::Append { dt }) => (dt, StatsSampleKind::FinalAppended),
            Some(FinalStatsFrameAction::ReplaceLast { dt }) => {
                (dt, StatsSampleKind::FinalReplacesPrevious)
            }
            None => return Ok(()),
        };
        self.collector.emit_sample(dt, kind, &mut self.on_sample)
    }
}

fn preserve_resolved_player_info(target: &mut ReplayMeta, previous: &ReplayMeta) {
    let previous_players = previous
        .team_zero
        .iter()
        .chain(previous.team_one.iter())
        .collect::<Vec<_>>();
    for player in target
        .team_zero
        .iter_mut()
        .chain(target.team_one.iter_mut())
    {
        let Some(prev) = previous_players
            .iter()
            .find(|candidate| candidate.remote_id == player.remote_id)
        else {
            continue;
        };
        let fallback_debug = format!("{:?}", player.remote_id);
        let fallback_display = match &player.remote_id {
            boxcars::RemoteId::PlayStation(id) if id.name.is_empty() => {
                Some(id.online_id.to_string())
            }
            boxcars::RemoteId::PsyNet(id) => Some(id.online_id.to_string()),
            boxcars::RemoteId::SplitScreen(id) => Some(id.to_string()),
            boxcars::RemoteId::Steam(id) => Some(id.to_string()),
            boxcars::RemoteId::Switch(id) => Some(id.online_id.to_string()),
            boxcars::RemoteId::Xbox(id) => Some(id.to_string()),
            boxcars::RemoteId::QQ(id) => Some(id.to_string()),
            boxcars::RemoteId::Epic(id) => Some(id.clone()),
            _ => None,
        };
        let is_fallback_name = |name: &str| {
            name.is_empty() || name == fallback_debug || fallback_display.as_deref() == Some(name)
        };
        if is_fallback_name(&player.name) && !is_fallback_name(&prev.name) {
            player.name = prev.name.clone();
        }
        if player.stats.is_none() && prev.stats.is_some() {
            player.stats = prev.stats.clone();
        }
    }
}

#[cfg(test)]
#[path = "collector_tests.rs"]
mod tests;
