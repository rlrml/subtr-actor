use super::*;
use crate::stats::calculators::*;
use crate::stats::timeline::projection::{EventAssembler, span};
use crate::*;

/// Detects whiffs from ball/player state and touches during live play.
pub struct WhiffNode {
    calculator: WhiffCalculator,
}

impl WhiffNode {
    pub fn new() -> Self {
        Self::with_calculator(WhiffCalculator::new())
    }

    /// Wraps a pre-configured calculator (e.g. with candidate recording
    /// enabled) so dataset tooling can run it inside an analysis graph.
    pub fn with_calculator(calculator: WhiffCalculator) -> Self {
        Self { calculator }
    }
}

impl Default for WhiffNode {
    fn default() -> Self {
        Self::new()
    }
}

impl AnalysisNode for WhiffNode {
    type State = WhiffCalculator;

    fn name(&self) -> &'static str {
        "whiff"
    }

    fn emitted_events(&self) -> &'static [crate::stats::calculators::EmittedEvent] {
        crate::stats::calculators::WHIFF_EMITTED_EVENTS
    }

    fn on_arena_geometry(&mut self, arena: &ArenaGeometry) {
        self.calculator.set_arena_geometry(*arena);
    }

    fn on_ball_shape(&mut self, ball: &BallShape) {
        self.calculator.set_ball_shape(*ball);
    }

    fn dependencies(&self) -> NodeDependencies {
        vec![
            frame_info_dependency(),
            ball_frame_state_dependency(),
            player_frame_state_dependency(),
            player_control_state_dependency(),
            touch_state_dependency(),
            live_play_dependency(),
        ]
    }

    fn evaluate(&mut self, ctx: &AnalysisStateContext<'_>) -> SubtrActorResult<()> {
        self.calculator.update(
            ctx.get::<FrameInfo>()?,
            ctx.get::<BallFrameState>()?,
            ctx.get::<PlayerFrameState>()?,
            ctx.get::<PlayerControlState>()?,
            ctx.get::<TouchState>()?,
            ctx.get::<LivePlayState>()?,
        )
    }

    fn finish(&mut self, _ctx: &AnalysisStateContext<'_>) -> SubtrActorResult<()> {
        self.calculator.finish();
        Ok(())
    }

    fn project_events(&self, _ctx: &AnalysisStateContext<'_>) -> SubtrActorResult<Vec<Event>> {
        Ok(projected_timeline_events(&self.calculator))
    }

    fn project_new_events(
        &self,
        _ctx: &AnalysisStateContext<'_>,
        cursor: &mut ProjectionCursor,
    ) -> SubtrActorResult<Option<Vec<Event>>> {
        let events = self.calculator.events();
        Ok(cursor.project_appended(&[events.len()], |assembler, from| {
            push_timeline_events(assembler, &events[from[0]..])
        }))
    }

    fn state(&self) -> &Self::State {
        &self.calculator
    }
}

/// Projects this node's committed events for the stats timeline (see
/// `AnalysisNode::project_events`). The inline comments state the stream's
/// interim lifecycle rule.
fn projected_timeline_events(calculator: &WhiffCalculator) -> Vec<Event> {
    let mut assembler = EventAssembler::new();
    push_timeline_events(&mut assembler, calculator.events());
    assembler.into_events()
}

fn push_timeline_events(assembler: &mut EventAssembler, events: &[WhiffEvent]) {
    // Whiffs and disrupted attempts commit once the classifier resolves the
    // closest approach, a bounded delay after it.
    for event in events {
        push_projected_whiff(assembler, event);
    }
}

fn push_projected_whiff(assembler: &mut EventAssembler, event: &WhiffEvent) {
    assembler.push(
        "whiff",
        event.start_frame,
        EventLifecycle::Finalized,
        span(
            event.start_frame,
            event.resolved_frame,
            event.start_time,
            event.resolved_time,
        ),
        EventPayload::Whiff(event.clone()),
        Some(event.player.clone()),
        None,
        Some(event.is_team_0),
        event.player_position,
        None,
        None,
    );
}

pub(crate) fn boxed_default() -> Box<dyn AnalysisNodeDyn> {
    Box::new(WhiffNode::new())
}

#[cfg(test)]
#[path = "whiff_tests.rs"]
mod tests;
