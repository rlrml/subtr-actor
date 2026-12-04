use super::*;
use std::collections::BTreeSet;

use crate::stats::analysis_graph::{
    builtin_analysis_node_names, graph_with_builtin_analysis_nodes, nodes::DoubleTapNode,
};
use crate::stats::calculators::{
    ApproachConfidenceLevel, DOUBLE_TAP_EVENT_DEFINITION, EventCategory, FinalizationHorizon,
    FrameInput, StatsEvent, TIMELINE_EVENT_DEFINITION, UNKNOWN_DETECTION_CONFIDENCE,
    produced_event,
};

#[derive(Debug, Default, PartialEq, Eq)]
struct BaseState(usize);

#[derive(Debug, Default, PartialEq, Eq)]
struct DoubledState(usize);

#[derive(Debug, Default, PartialEq, Eq)]
struct TripledState(usize);

#[derive(Debug, Default, PartialEq, Eq)]
struct QuadrupledState(usize);

#[derive(Default)]
struct BaseNode {
    factor: usize,
    state: BaseState,
}

impl AnalysisNode for BaseNode {
    type State = BaseState;

    fn name(&self) -> &'static str {
        "base"
    }

    fn dependencies(&self) -> Vec<AnalysisDependency> {
        vec![AnalysisDependency::required::<usize>()]
    }

    fn evaluate(&mut self, ctx: &AnalysisStateContext<'_>) -> SubtrActorResult<()> {
        let factor = if self.factor == 0 { 1 } else { self.factor };
        self.state.0 = ctx.get::<usize>()? * factor;
        Ok(())
    }

    fn state(&self) -> &Self::State {
        &self.state
    }
}

#[derive(Default)]
struct DoubledNode {
    state: DoubledState,
}

impl AnalysisNode for DoubledNode {
    type State = DoubledState;

    fn name(&self) -> &'static str {
        "doubled"
    }

    fn dependencies(&self) -> Vec<AnalysisDependency> {
        vec![AnalysisDependency::with_default::<BaseState>(|| {
            Box::new(BaseNode::default())
        })]
    }

    fn evaluate(&mut self, ctx: &AnalysisStateContext<'_>) -> SubtrActorResult<()> {
        self.state.0 = ctx.get::<BaseState>()?.0 * 2;
        Ok(())
    }

    fn state(&self) -> &Self::State {
        &self.state
    }
}

#[derive(Default)]
struct TripledNode {
    state: TripledState,
}

impl AnalysisNode for TripledNode {
    type State = TripledState;

    fn name(&self) -> &'static str {
        "tripled"
    }

    fn dependencies(&self) -> Vec<AnalysisDependency> {
        vec![AnalysisDependency::with_default::<DoubledState>(|| {
            Box::new(DoubledNode::default())
        })]
    }

    fn evaluate(&mut self, ctx: &AnalysisStateContext<'_>) -> SubtrActorResult<()> {
        self.state.0 = ctx.get::<DoubledState>()?.0 * 3;
        Ok(())
    }

    fn state(&self) -> &Self::State {
        &self.state
    }
}

#[derive(Default)]
struct QuadrupledNode {
    state: QuadrupledState,
}

impl AnalysisNode for QuadrupledNode {
    type State = QuadrupledState;

    fn name(&self) -> &'static str {
        "quadrupled"
    }

    fn dependencies(&self) -> Vec<AnalysisDependency> {
        vec![AnalysisDependency::with_default::<BaseState>(|| {
            Box::new(BaseNode::default())
        })]
    }

    fn evaluate(&mut self, ctx: &AnalysisStateContext<'_>) -> SubtrActorResult<()> {
        self.state.0 = ctx.get::<BaseState>()?.0 * 4;
        Ok(())
    }

    fn state(&self) -> &Self::State {
        &self.state
    }
}

#[derive(Default)]
struct AlternateBaseNode {
    state: BaseState,
}

impl AnalysisNode for AlternateBaseNode {
    type State = BaseState;

    fn name(&self) -> &'static str {
        "alternate_base"
    }

    fn dependencies(&self) -> Vec<AnalysisDependency> {
        vec![AnalysisDependency::required::<usize>()]
    }

    fn evaluate(&mut self, ctx: &AnalysisStateContext<'_>) -> SubtrActorResult<()> {
        self.state.0 = ctx.get::<usize>()? * 10;
        Ok(())
    }

    fn state(&self) -> &Self::State {
        &self.state
    }
}

#[derive(Default)]
struct CycleAState;

#[derive(Default)]
struct CycleBState;

#[derive(Default)]
struct CycleANode {
    state: CycleAState,
}

impl AnalysisNode for CycleANode {
    type State = CycleAState;

    fn name(&self) -> &'static str {
        "cycle_a"
    }

    fn dependencies(&self) -> Vec<AnalysisDependency> {
        vec![AnalysisDependency::with_default::<CycleBState>(|| {
            Box::new(CycleBNode::default())
        })]
    }

    fn evaluate(&mut self, _ctx: &AnalysisStateContext<'_>) -> SubtrActorResult<()> {
        Ok(())
    }

    fn state(&self) -> &Self::State {
        &self.state
    }
}

#[derive(Default)]
struct CycleBNode {
    state: CycleBState,
}

impl AnalysisNode for CycleBNode {
    type State = CycleBState;

    fn name(&self) -> &'static str {
        "cycle_b"
    }

    fn dependencies(&self) -> Vec<AnalysisDependency> {
        vec![AnalysisDependency::with_default::<CycleAState>(|| {
            Box::new(CycleANode::default())
        })]
    }

    fn evaluate(&mut self, _ctx: &AnalysisStateContext<'_>) -> SubtrActorResult<()> {
        Ok(())
    }

    fn state(&self) -> &Self::State {
        &self.state
    }
}

#[test]
fn resolves_default_dependencies_and_evaluates_in_dependency_order() {
    let mut graph = AnalysisGraph::new()
        .with_root_state_type::<usize>()
        .with_node(TripledNode::default());

    graph.resolve().expect("graph should resolve");
    graph.set_root_state(4usize);
    graph.evaluate().expect("graph should evaluate");

    assert_eq!(graph.state::<BaseState>().unwrap(), &BaseState(4));
    assert_eq!(graph.state::<DoubledState>().unwrap(), &DoubledState(8));
    assert_eq!(graph.state::<TripledState>().unwrap(), &TripledState(24));
}

#[test]
fn explicit_provider_overrides_default_provider() {
    let mut graph = AnalysisGraph::new()
        .with_root_state_type::<usize>()
        .with_node(DoubledNode::default())
        .with_node(AlternateBaseNode::default());

    graph.resolve().expect("graph should resolve");
    graph.set_root_state(3usize);
    graph.evaluate().expect("graph should evaluate");

    assert_eq!(graph.state::<BaseState>().unwrap(), &BaseState(30));
    assert_eq!(graph.state::<DoubledState>().unwrap(), &DoubledState(60));
}

#[test]
fn rejects_duplicate_state_providers() {
    let resolution = AnalysisGraph::new()
        .with_root_state_type::<usize>()
        .with_node(BaseNode::default())
        .with_node(AlternateBaseNode::default())
        .resolve();

    let error = resolution.expect_err("duplicate providers should fail");
    assert!(matches!(
        error.variant,
        SubtrActorErrorVariant::CallbackError(_)
    ));
}

#[test]
fn rejects_root_provider_added_after_resolution() {
    let mut graph = AnalysisGraph::new()
        .with_root_state_type::<usize>()
        .with_node(DoubledNode::default());
    graph.set_root_state(3usize);
    graph.evaluate().unwrap();

    graph.set_root_state(BaseState(99));
    let error = graph
        .evaluate()
        .expect_err("late root conflicts with BaseNode");
    assert!(format!("{error:?}").contains("Duplicate providers for root state"));
}

#[test]
fn rejects_input_provider_added_after_resolution() {
    let mut graph = AnalysisGraph::new()
        .with_root_state_type::<usize>()
        .with_node(DoubledNode::default());
    graph.set_root_state(3usize);
    graph.evaluate().unwrap();

    graph.register_input_state::<BaseState>();
    let error = graph
        .evaluate_with_state(&BaseState(99))
        .expect_err("late input conflicts with BaseNode");
    assert!(format!("{error:?}").contains("Duplicate providers for input state"));
}

#[test]
fn updating_registered_root_preserves_resolved_graph() {
    let mut graph = AnalysisGraph::new()
        .with_root_state_type::<usize>()
        .with_node(DoubledNode::default());
    graph.set_root_state(3usize);
    graph.evaluate().unwrap();

    graph.set_root_state(5usize);
    assert!(graph.resolved);
    graph.evaluate().unwrap();
    assert_eq!(graph.state::<DoubledState>(), Some(&DoubledState(10)));
}

#[test]
fn rejects_dependency_cycles() {
    let resolution = AnalysisGraph::new()
        .with_node(CycleANode::default())
        .resolve();

    let error = resolution.expect_err("cycle should fail");
    assert!(matches!(
        error.variant,
        SubtrActorErrorVariant::CallbackError(_)
    ));
}

#[test]
fn renders_ascii_dag() {
    let rendered = AnalysisGraph::new()
        .with_root_state_type::<usize>()
        .with_node(TripledNode::default())
        .render_ascii_dag()
        .expect("graph should render");

    assert!(rendered.starts_with("AnalysisGraph\n"));
    assert!(rendered.contains("tripled"));
    assert!(rendered.contains("doubled"));
    assert!(rendered.contains("base"));
    assert!(rendered.contains("root:usize"));
}

#[test]
fn renders_shared_dependencies_as_references() {
    let rendered = AnalysisGraph::new()
        .with_root_state_type::<usize>()
        .with_node(TripledNode::default())
        .with_node(QuadrupledNode::default())
        .render_ascii_dag()
        .expect("graph should render");

    assert!(rendered.starts_with("AnalysisGraph\n"));
    assert!(rendered.contains("tripled"));
    assert!(rendered.contains("quadrupled"));
    assert_eq!(rendered.matches("base").count(), 1);
    assert!(rendered.contains("root:usize"));
}

#[test]
fn discovers_static_event_metadata_from_analysis_nodes() {
    let mut graph = AnalysisGraph::new()
        .with_input_state_type::<FrameInput>()
        .with_node(DoubleTapNode::new());
    let emitted_events = graph
        .emitted_events()
        .expect("graph should resolve emitted event metadata");

    let emitted = emitted_events
        .iter()
        .find(|emitted| emitted.event.id == "double_tap")
        .expect("double tap node should emit double tap metadata");
    assert_eq!(emitted.event.id, "double_tap");
    assert_eq!(emitted.event.category, EventCategory::Mechanic);
    assert_eq!(
        emitted.event.confidence.approach,
        ApproachConfidenceLevel::Unknown
    );
    assert_eq!(emitted.event.confidence, UNKNOWN_DETECTION_CONFIDENCE);
    assert_eq!(emitted.producer.node_name, "double_tap");
    assert_eq!(emitted.producer.node_type, "DoubleTapNode");
    assert_eq!(emitted.producer.calculator_type, "DoubleTapCalculator");
    assert_eq!(
        <crate::stats::calculators::DoubleTapEvent as StatsEvent>::DEFINITION,
        DOUBLE_TAP_EVENT_DEFINITION
    );
}

#[test]
fn builtin_event_metadata_contains_emitted_event_payloads() {
    let mut graph =
        graph_with_builtin_analysis_nodes(builtin_analysis_node_names().iter().copied())
            .expect("builtin graph should build");
    let emitted_events = graph
        .emitted_events()
        .expect("builtin graph should resolve emitted event metadata");

    let actual_ids = emitted_events
        .iter()
        .map(|event| event.event.id)
        .collect::<BTreeSet<_>>();
    let expected_ids = BTreeSet::from([
        "backboard_bounce",
        "ball_carry",
        "boost_pickups",
        "boost_respawn",
        "bump",
        "ceiling_shot",
        "center",
        "controlled_play",
        "core_player_scoreboard",
        "demolition",
        "dodge_reset",
        "double_tap",
        "fifty_fifty",
        "flick",
        "flip_reset",
        "dodge",
        "goal_context",
        "half_flip",
        "half_volley",
        "kickoff",
        "movement",
        "one_timer",
        "pass",
        "pinch",
        "player_activity",
        "ball_proximity",
        "ball_depth",
        "beaten_to_ball",
        "field_third",
        "field_half",
        "depth_role",
        "shadow_defense",
        "loose_possession",
        "player_possession",
        "possession",
        "powerslide",
        "ball_half",
        "ball_third",
        "rotation_role",
        "first_man_change",
        "rush",
        "speed_flip",
        "territorial_pressure",
        "threat_episode",
        "threat_touch",
        "timeline",
        "touch",
        "wall_aerial",
        "wall_aerial_shot",
        "wavedash",
        "whiff",
    ]);

    assert_eq!(actual_ids, expected_ids);
    assert!(emitted_events.iter().all(|event| {
        event.event.confidence == UNKNOWN_DETECTION_CONFIDENCE
            && event.producer.implementation_notes.is_empty()
    }));
}

/// Stream declaration shared by the toy projecting nodes below: both project
/// the `timeline` stream (the graph rejects projections on undeclared
/// streams). Unique cross-node ownership is a property of the builtin node
/// catalog, asserted over `all_analysis_nodes()` in the module tests — toy
/// nodes may share a stream to exercise the duplicate-id invariant.
const PROJECTING_TEST_EMITTED_EVENTS: &[crate::stats::calculators::EmittedEvent] =
    &[produced_event(
        &TIMELINE_EVENT_DEFINITION,
        "timeline",
        FinalizationHorizon::EndPlus(0.0),
        "projecting_test",
        "ProjectingNode",
        "test-only",
    )];

/// A toy projecting node: publishes a fixed event set through
/// `project_events`, exercising the graph's central store without any
/// calculator machinery.
struct ProjectingNode {
    name: &'static str,
    state: BaseState,
    events: Vec<Event>,
}

fn projected_event(id: &str, lifecycle: EventLifecycle, time: f32) -> Event {
    projected_event_on_stream("timeline", id, lifecycle, time)
}

fn projected_event_on_stream(
    stream: &str,
    id: &str,
    lifecycle: EventLifecycle,
    time: f32,
) -> Event {
    Event {
        meta: EventMeta {
            id: id.to_owned(),
            stream: stream.to_owned(),
            label: stats_timeline_event_label(stream),
            scope: EventScope::Match,
            lifecycle,
            timing: EventTiming::Moment { frame: 10, time },
            primary_player: None,
            secondary_player: None,
            player_position: None,
            ball_position: None,
            team_is_team_0: None,
            confidence: None,
            properties: Vec::new(),
        },
        payload: EventPayload::Timeline(TimelineEvent {
            time,
            frame: Some(10),
            kind: TimelineEventKind::Shot,
            player_id: None,
            player_position: None,
            is_team_0: None,
        }),
    }
}

impl AnalysisNode for ProjectingNode {
    type State = BaseState;

    fn name(&self) -> &'static str {
        self.name
    }

    fn emitted_events(&self) -> &'static [crate::stats::calculators::EmittedEvent] {
        PROJECTING_TEST_EMITTED_EVENTS
    }

    fn evaluate(&mut self, _ctx: &AnalysisStateContext<'_>) -> SubtrActorResult<()> {
        Ok(())
    }

    fn project_events(&self, _ctx: &AnalysisStateContext<'_>) -> SubtrActorResult<Vec<Event>> {
        Ok(self.events.clone())
    }

    fn state(&self) -> &Self::State {
        &self.state
    }
}

/// A second projecting node type: the store aggregates sets from all nodes
/// (`State` types must be distinct, so the second node needs its own type).
struct OtherProjectingNode {
    state: DoubledState,
    events: Vec<Event>,
}

impl AnalysisNode for OtherProjectingNode {
    type State = DoubledState;

    fn name(&self) -> &'static str {
        "other_projecting"
    }

    fn emitted_events(&self) -> &'static [crate::stats::calculators::EmittedEvent] {
        PROJECTING_TEST_EMITTED_EVENTS
    }

    fn evaluate(&mut self, _ctx: &AnalysisStateContext<'_>) -> SubtrActorResult<()> {
        Ok(())
    }

    fn project_events(&self, _ctx: &AnalysisStateContext<'_>) -> SubtrActorResult<Vec<Event>> {
        Ok(self.events.clone())
    }

    fn state(&self) -> &Self::State {
        &self.state
    }
}

#[test]
fn project_events_now_aggregates_sets_from_all_nodes() {
    let mut graph = AnalysisGraph::new()
        .with_node(ProjectingNode {
            name: "projecting_a",
            state: BaseState::default(),
            events: vec![projected_event("a", EventLifecycle::Confirmed, 1.0)],
        })
        .with_node(OtherProjectingNode {
            state: DoubledState::default(),
            events: vec![projected_event("b", EventLifecycle::Confirmed, 2.0)],
        });

    graph
        .project_events_now()
        .expect("distinct ids from two nodes aggregate cleanly");
    let ids: Vec<&str> = graph
        .event_transaction_log()
        .current_events()
        .iter()
        .map(|event| event.meta.id.as_str())
        .collect();
    assert_eq!(ids, ["a", "b"]);

    // `finish` finalizes the aggregate set from all nodes.
    graph.finish().expect("finish applies the final projection");
    assert!(
        graph
            .event_transaction_log()
            .current_events()
            .iter()
            .all(|event| event.meta.lifecycle == EventLifecycle::Finalized),
        "finish must finalize every aggregated event"
    );
}

#[test]
fn duplicate_ids_across_nodes_violate_stream_ownership() {
    let mut graph = AnalysisGraph::new()
        .with_node(ProjectingNode {
            name: "projecting_a",
            state: BaseState::default(),
            events: vec![projected_event("a", EventLifecycle::Confirmed, 1.0)],
        })
        .with_node(OtherProjectingNode {
            state: DoubledState::default(),
            events: vec![projected_event("a", EventLifecycle::Confirmed, 1.0)],
        });

    // Two nodes projecting the same id means two nodes claim the same
    // stream+anchor — the store's duplicate check makes that loud.
    let error = graph
        .project_events_now()
        .expect_err("duplicate ids across nodes must error");
    assert!(matches!(
        error.variant,
        SubtrActorErrorVariant::TimelineEventInvariantViolation(_)
    ));
}

#[test]
fn projecting_an_undeclared_stream_is_rejected() {
    // `ProjectingNode` declares only the `timeline` stream; an event on any
    // other stream must be rejected before it reaches the store.
    let mut graph = AnalysisGraph::new().with_node(ProjectingNode {
        name: "projecting_a",
        state: BaseState::default(),
        events: vec![projected_event_on_stream(
            "undeclared_stream",
            "undeclared_stream:10:0",
            EventLifecycle::Confirmed,
            1.0,
        )],
    });

    let error = graph
        .project_events_now()
        .expect_err("projecting an undeclared stream must error");
    assert!(matches!(
        error.variant,
        SubtrActorErrorVariant::TimelineEventInvariantViolation(_)
    ));
}

#[derive(Default)]
struct TraversalSource(BaseState);

impl AnalysisNode for TraversalSource {
    type State = BaseState;

    fn name(&self) -> &'static str {
        "traversal_source"
    }

    fn dependencies(&self) -> Vec<AnalysisDependency> {
        vec![AnalysisDependency::required::<usize>()]
    }

    fn evaluate(&mut self, ctx: &AnalysisStateContext<'_>) -> SubtrActorResult<()> {
        assert!(ctx.maybe_get::<BaseState>().is_none());
        assert!(ctx.maybe_get::<DoubledState>().is_none());
        self.0.0 = *ctx.get::<usize>()?;
        Ok(())
    }

    fn finish(&mut self, ctx: &AnalysisStateContext<'_>) -> SubtrActorResult<()> {
        assert!(ctx.maybe_get::<BaseState>().is_none());
        assert!(ctx.maybe_get::<DoubledState>().is_none());
        self.0.0 += *ctx.get::<usize>()?;
        Ok(())
    }

    fn project_events(&self, ctx: &AnalysisStateContext<'_>) -> SubtrActorResult<Vec<Event>> {
        assert!(ctx.maybe_get::<BaseState>().is_none());
        assert!(ctx.maybe_get::<DoubledState>().is_none());
        Ok(Vec::new())
    }

    fn state(&self) -> &Self::State {
        &self.0
    }
}

#[derive(Default)]
struct TraversalConsumer(DoubledState);

impl AnalysisNode for TraversalConsumer {
    type State = DoubledState;

    fn name(&self) -> &'static str {
        "traversal_consumer"
    }

    fn dependencies(&self) -> Vec<AnalysisDependency> {
        vec![AnalysisDependency::required::<BaseState>()]
    }

    fn evaluate(&mut self, ctx: &AnalysisStateContext<'_>) -> SubtrActorResult<()> {
        assert!(ctx.maybe_get::<DoubledState>().is_none());
        self.0.0 = ctx.get::<BaseState>()?.0 * 2;
        Ok(())
    }

    fn finish(&mut self, ctx: &AnalysisStateContext<'_>) -> SubtrActorResult<()> {
        AnalysisNode::evaluate(self, ctx)
    }

    fn project_events(&self, ctx: &AnalysisStateContext<'_>) -> SubtrActorResult<Vec<Event>> {
        assert!(ctx.maybe_get::<DoubledState>().is_none());
        assert_eq!(self.0.0, ctx.get::<BaseState>()?.0 * 2);
        Ok(Vec::new())
    }

    fn state(&self) -> &Self::State {
        &self.0
    }
}

#[test]
fn traversal_exposes_only_preceding_nodes_and_rebuilds_context_between_phases() {
    let mut graph = AnalysisGraph::new()
        .with_root_state_type::<usize>()
        .with_node(TraversalConsumer::default())
        .with_node(TraversalSource::default());
    graph.set_root_state(10usize);
    graph.evaluate_with_state(&20usize).unwrap();
    assert_eq!(graph.state::<DoubledState>(), Some(&DoubledState(40)));
    graph.project_events_now().unwrap();

    graph.evaluate_with_state(&30usize).unwrap();
    assert_eq!(graph.state::<DoubledState>(), Some(&DoubledState(60)));
    graph.finish().unwrap();
    assert_eq!(graph.state::<BaseState>(), Some(&BaseState(40)));
    assert_eq!(graph.state::<DoubledState>(), Some(&DoubledState(80)));
}

#[test]
fn preceding_node_state_overrides_undeclared_input_of_same_type() {
    // Preserve existing precedence while changing context construction.
    let mut graph = AnalysisGraph::new()
        .with_root_state_type::<usize>()
        .with_node(DoubledNode::default());
    graph.set_root_state(3usize);
    graph.evaluate_with_state(&BaseState(99)).unwrap();
    assert_eq!(graph.state::<DoubledState>(), Some(&DoubledState(6)));
}

#[test]
fn required_dependency_can_use_another_nodes_transitive_default() {
    let mut graph = AnalysisGraph::new()
        .with_root_state_type::<usize>()
        .with_node(TraversalConsumer::default())
        .with_node(QuadrupledNode::default());
    graph.set_root_state(3usize);
    graph.evaluate().unwrap();
    assert_eq!(graph.state::<DoubledState>(), Some(&DoubledState(6)));
    assert_eq!(graph.state::<QuadrupledState>(), Some(&QuadrupledState(12)));
}

#[derive(Default)]
struct WrongDefaultNode(QuadrupledState);

impl AnalysisNode for WrongDefaultNode {
    type State = QuadrupledState;

    fn name(&self) -> &'static str {
        "wrong_default"
    }

    fn dependencies(&self) -> Vec<AnalysisDependency> {
        vec![AnalysisDependency::with_default::<BaseState>(|| {
            Box::new(DoubledNode::default())
        })]
    }

    fn evaluate(&mut self, _ctx: &AnalysisStateContext<'_>) -> SubtrActorResult<()> {
        Ok(())
    }

    fn state(&self) -> &Self::State {
        &self.0
    }
}

#[test]
fn mismatched_default_factory_is_rejected_before_inserting_provider() {
    let mut graph = AnalysisGraph::new().with_node(WrongDefaultNode::default());
    let error = graph
        .resolve()
        .expect_err("factory provides the wrong state");
    let message = format!("{error:?}");
    assert!(message.contains("Default factory"));
    assert!(message.contains("BaseState"));
    assert!(message.contains("DoubledState"));
    assert_eq!(graph.node_names().collect::<Vec<_>>(), ["wrong_default"]);

    let mut graph = AnalysisGraph::new();
    graph
        .ensure_dependency(AnalysisDependency::with_default::<BaseState>(|| {
            Box::new(DoubledNode::default())
        }))
        .expect_err("explicit dependency insertion must validate too");
    assert_eq!(graph.node_names().count(), 0);
}

#[test]
fn unresolved_required_dependency_still_reports_missing_state() {
    let mut graph = AnalysisGraph::new().with_node(TraversalConsumer::default());
    let error = graph
        .resolve()
        .expect_err("no default or explicit provider exists");
    let message = format!("{error:?}");
    assert!(message.contains("traversal_consumer"));
    assert!(message.contains("BaseState"));
}

const SCOPED_TEST_STREAMS: &[&str] = &[
    "boost_pickups",
    "bump",
    "center",
    "dodge_reset",
    "fifty_fifty",
    "goal_context",
    "pass",
    "rush",
    "speed_flip",
    "timeline",
    "wavedash",
    "whiff",
];

/// Asserts that `scoped` holds exactly what `full` holds on the streams of
/// the nodes `SCOPED_TEST_STREAMS` selects, returning how many events matched.
fn assert_scoped_log_matches_full(scoped: &AnalysisGraph, full: &AnalysisGraph) -> usize {
    let scope: BTreeSet<&str> = scoped
        .nodes
        .iter()
        .map(|node| {
            node.emitted_events()
                .iter()
                .filter_map(|emitted| emitted.projected.map(|projected| projected.stream))
                .collect::<Vec<_>>()
        })
        .filter(|streams| {
            streams
                .iter()
                .any(|stream| SCOPED_TEST_STREAMS.contains(stream))
        })
        .flatten()
        .collect();
    let expected: Vec<&Event> = full
        .event_transaction_log()
        .current_events()
        .into_iter()
        .filter(|event| scope.contains(event.meta.stream.as_str()))
        .collect();
    assert_eq!(scoped.event_transaction_log().current_events(), expected);
    expected.len()
}

/// Interim projections restricted to a few streams, with nodes reporting only
/// their appended events where they can, must leave the log holding exactly
/// what a full projection holds for those nodes' streams.
#[test]
fn stream_scoped_projection_matches_full_projection_on_its_streams() {
    use crate::stats::analysis_graph::graph_with_all_analysis_nodes;
    use crate::stats::analysis_graph::replay_test_support::{drive_graphs, parse_test_replay};

    let replay = parse_test_replay("assets/rlcs-2025-worlds-grand-final-flcn-nrg-g5.replay");
    let mut graphs = [
        graph_with_all_analysis_nodes(),
        graph_with_all_analysis_nodes(),
    ];
    let mut frame = 0;
    let mut compared_events = 0;
    drive_graphs(&replay, &mut graphs, 2400, |graphs, _| {
        frame += 1;
        if frame % 8 != 0 {
            return;
        }
        let [scoped, full] = graphs else {
            unreachable!()
        };
        scoped
            .project_events_now_for_streams(SCOPED_TEST_STREAMS)
            .unwrap();
        full.project_events_now().unwrap();
        compared_events += assert_scoped_log_matches_full(scoped, full);
    });
    assert!(compared_events > 0);
    assert!(
        graphs[0]
            .projection_cursors
            .values()
            .any(|cursor| !cursor.projected_lens.is_empty()),
        "no node took the appended-events path"
    );
}

#[derive(Debug, Default)]
struct FlakyProjectionState;

const FLAKY_PROJECTION_EMITTED_EVENTS: &[crate::stats::calculators::EmittedEvent] =
    &[produced_event(
        &TIMELINE_EVENT_DEFINITION,
        "flaky_projection",
        FinalizationHorizon::EndPlus(0.0),
        "flaky_projection",
        "FlakyProjectionNode",
        "test-only",
    )];

/// Projects nothing, or while `fail` is set a duplicate id that makes the
/// log reject the whole projection after every other node has projected.
struct FlakyProjectionNode {
    fail: std::sync::Arc<std::sync::atomic::AtomicBool>,
    state: FlakyProjectionState,
}

impl AnalysisNode for FlakyProjectionNode {
    type State = FlakyProjectionState;

    fn name(&self) -> &'static str {
        "flaky_projection"
    }

    fn emitted_events(&self) -> &'static [crate::stats::calculators::EmittedEvent] {
        FLAKY_PROJECTION_EMITTED_EVENTS
    }

    fn evaluate(&mut self, _ctx: &AnalysisStateContext<'_>) -> SubtrActorResult<()> {
        Ok(())
    }

    fn project_events(&self, _ctx: &AnalysisStateContext<'_>) -> SubtrActorResult<Vec<Event>> {
        if !self.fail.load(std::sync::atomic::Ordering::Relaxed) {
            return Ok(Vec::new());
        }
        let event =
            projected_event_on_stream("flaky_projection", "flaky", EventLifecycle::Confirmed, 1.0);
        Ok(vec![event.clone(), event])
    }

    fn state(&self) -> &Self::State {
        &self.state
    }
}

#[test]
fn failed_stream_scoped_projection_loses_no_events() {
    use crate::stats::analysis_graph::graph_with_all_analysis_nodes;
    use crate::stats::analysis_graph::replay_test_support::{drive_graphs, parse_test_replay};
    use crate::stats::timeline::InvariantViolationPolicy;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicBool, Ordering};

    let streams: Vec<&str> = SCOPED_TEST_STREAMS
        .iter()
        .copied()
        .chain(["flaky_projection"])
        .collect();
    let fail = Arc::new(AtomicBool::new(false));
    let replay = parse_test_replay("assets/rlcs-2025-worlds-grand-final-flcn-nrg-g5.replay");
    let mut graphs = [
        graph_with_all_analysis_nodes()
            .with_event_invariant_policy(InvariantViolationPolicy::Error)
            .with_node(FlakyProjectionNode {
                fail: Arc::clone(&fail),
                state: FlakyProjectionState,
            }),
        graph_with_all_analysis_nodes(),
    ];
    let mut frame = 0;
    let mut failures = 0;
    let mut compared_events = 0;
    drive_graphs(&replay, &mut graphs, 2400, |graphs, _| {
        frame += 1;
        if frame % 8 != 0 {
            return;
        }
        let [scoped, full] = graphs else {
            unreachable!()
        };
        if frame % 24 == 0 {
            fail.store(true, Ordering::Relaxed);
            scoped
                .project_events_now_for_streams(&streams)
                .expect_err("duplicate ids reject the projection");
            fail.store(false, Ordering::Relaxed);
            failures += 1;
            return;
        }
        scoped.project_events_now_for_streams(&streams).unwrap();
        full.project_events_now().unwrap();
        compared_events += assert_scoped_log_matches_full(scoped, full);
    });
    assert!(failures > 0 && compared_events > 0);
}

#[test]
fn root_and_input_precedence_contract() {
    // When a type is declared as both root and input:
    // - Once root state is set, `evaluate()` succeeds without passing an input state.
    // - Passing an input state of the same type overrides the root value for that evaluation.
    // - `graph.state::<T>()` and `finish()` continue to see the root state.
    let mut graph = AnalysisGraph::new()
        .with_root_state_type::<usize>()
        .with_input_state_type::<usize>()
        .with_node(DoubledNode::default());

    graph.set_root_state(5usize);
    graph
        .evaluate()
        .expect("root state should satisfy a type declared as both root and input");
    assert_eq!(graph.state::<usize>(), Some(&5));
    assert_eq!(graph.state::<BaseState>(), Some(&BaseState(5)));
    assert_eq!(graph.state::<DoubledState>(), Some(&DoubledState(10)));

    graph
        .evaluate_with_state(&12usize)
        .expect("explicit input should override root for that evaluation");
    assert_eq!(graph.state::<BaseState>(), Some(&BaseState(12)));
    assert_eq!(graph.state::<DoubledState>(), Some(&DoubledState(24)));
    assert_eq!(graph.state::<usize>(), Some(&5));
}

#[test]
fn project_events_now_after_finish_preserves_finalized_lifecycle() {
    let mut graph = AnalysisGraph::new().with_node(ProjectingNode {
        name: "projecting_a",
        state: BaseState::default(),
        events: vec![projected_event("a", EventLifecycle::Confirmed, 1.0)],
    });

    graph
        .project_events_now()
        .expect("interim projection succeeds");
    assert_eq!(
        graph
            .event_transaction_log()
            .current_event("a")
            .unwrap()
            .meta
            .lifecycle,
        EventLifecycle::Confirmed
    );

    graph.finish().expect("finish finalizes events");
    let tx_count_after_finish = graph.event_transaction_log().transaction_count();
    assert_eq!(
        graph
            .event_transaction_log()
            .current_event("a")
            .unwrap()
            .meta
            .lifecycle,
        EventLifecycle::Finalized
    );

    // Calling project_events_now() after finish() must NOT downgrade Finalized back
    // to Confirmed or error on a finalized lifecycle violation.
    graph
        .project_events_now()
        .expect("post-finish project_events_now must be a clean no-op");
    assert_eq!(
        graph
            .event_transaction_log()
            .current_event("a")
            .unwrap()
            .meta
            .lifecycle,
        EventLifecycle::Finalized
    );
    assert_eq!(
        graph.event_transaction_log().transaction_count(),
        tx_count_after_finish
    );
}

#[test]
fn explicit_event_invariant_policy_overrides_default() {
    let mut graph = AnalysisGraph::new()
        .with_event_invariant_policy(InvariantViolationPolicy::AcceptLatest)
        .with_node(ProjectingNode {
            name: "projecting_a",
            state: BaseState::default(),
            events: vec![projected_event("dup", EventLifecycle::Confirmed, 1.0)],
        })
        .with_node(OtherProjectingNode {
            state: DoubledState::default(),
            events: vec![projected_event("dup", EventLifecycle::Confirmed, 1.0)],
        });

    assert_eq!(
        graph.event_invariant_policy(),
        InvariantViolationPolicy::AcceptLatest
    );
    graph
        .project_events_now()
        .expect("AcceptLatest policy should not error on invariant violations");

    graph.set_event_invariant_policy(InvariantViolationPolicy::Error);
    assert_eq!(
        graph.event_invariant_policy(),
        InvariantViolationPolicy::Error
    );
    let error = graph
        .project_events_now()
        .expect_err("Error policy should reject duplicate ids");
    assert!(matches!(
        error.variant,
        SubtrActorErrorVariant::TimelineEventInvariantViolation(_)
    ));
}

#[derive(Default)]
struct ArenaRecordingNode(Option<ArenaGeometry>);

impl AnalysisNode for ArenaRecordingNode {
    type State = Option<ArenaGeometry>;

    fn name(&self) -> &'static str {
        "arena_recording"
    }

    fn on_arena_geometry(&mut self, arena: &ArenaGeometry) {
        self.0 = Some(*arena);
    }

    fn evaluate(&mut self, _ctx: &AnalysisStateContext<'_>) -> SubtrActorResult<()> {
        Ok(())
    }

    fn state(&self) -> &Self::State {
        &self.0
    }
}

fn replay_meta_for_map(map_name: &str) -> ReplayMeta {
    ReplayMeta {
        team_zero: Vec::new(),
        team_one: Vec::new(),
        game_type: Default::default(),
        season: None,
        all_headers: vec![(
            "MapName".to_owned(),
            boxcars::HeaderProp::Name(map_name.to_owned()),
        )],
    }
}

#[test]
fn nodes_receive_the_arena_for_the_map_unless_one_is_set_explicitly() {
    let mut graph = AnalysisGraph::new().with_node(ArenaRecordingNode::default());
    graph.on_replay_meta(&replay_meta_for_map("ARC_P")).unwrap();
    assert_eq!(
        graph.state::<Option<ArenaGeometry>>().unwrap(),
        &Some(ArenaGeometry::ARCTAGON)
    );

    graph.set_arena_geometry(ArenaGeometry::BADLANDS);
    graph.on_replay_meta(&replay_meta_for_map("ARC_P")).unwrap();
    assert_eq!(
        graph.state::<Option<ArenaGeometry>>().unwrap(),
        &Some(ArenaGeometry::BADLANDS)
    );
}

#[derive(Default)]
struct BallRecordingNode(Option<BallShape>);

impl AnalysisNode for BallRecordingNode {
    type State = Option<BallShape>;

    fn name(&self) -> &'static str {
        "ball_recording"
    }

    fn on_ball_shape(&mut self, ball: &BallShape) {
        self.0 = Some(*ball);
    }

    fn evaluate(&mut self, _ctx: &AnalysisStateContext<'_>) -> SubtrActorResult<()> {
        Ok(())
    }

    fn state(&self) -> &Self::State {
        &self.0
    }
}

#[test]
fn nodes_receive_the_ball_in_play() {
    let mut graph = AnalysisGraph::new().with_node(BallRecordingNode::default());
    let mut meta = replay_meta_for_map("Stadium_P");
    graph.on_replay_meta(&meta).unwrap();
    assert_eq!(
        graph.state::<Option<BallShape>>().unwrap(),
        &Some(BallShape::STANDARD)
    );

    meta.game_type.ball_archetype = Some("Ball_Puck".to_owned());
    graph.on_replay_meta(&meta).unwrap();
    assert_eq!(
        graph.state::<Option<BallShape>>().unwrap(),
        &Some(BallShape::PUCK)
    );
}
