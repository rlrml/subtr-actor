use super::*;
use crate::stats::calculators::*;
use crate::stats::timeline::projection::{EventAssembler, moment};
use crate::*;

/// Detects pinches from touches, ball state, and arena geometry during live play.
pub struct PinchNode {
    calculator: PinchCalculator,
}

impl PinchNode {
    pub fn new() -> Self {
        Self {
            calculator: PinchCalculator::new(),
        }
    }
}

impl Default for PinchNode {
    fn default() -> Self {
        Self::new()
    }
}

impl AnalysisNode for PinchNode {
    type State = PinchCalculator;

    fn name(&self) -> &'static str {
        "pinch"
    }

    fn emitted_events(&self) -> &'static [crate::stats::calculators::EmittedEvent] {
        crate::stats::calculators::PINCH_EMITTED_EVENTS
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
            touch_state_dependency(),
            live_play_dependency(),
        ]
    }

    fn evaluate(&mut self, ctx: &AnalysisStateContext<'_>) -> SubtrActorResult<()> {
        self.calculator.update(
            ctx.get::<FrameInfo>()?,
            ctx.get::<BallFrameState>()?,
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
fn projected_timeline_events(calculator: &PinchCalculator) -> Vec<Event> {
    let mut assembler = EventAssembler::new();
    push_timeline_events(&mut assembler, calculator.events());
    assembler.into_events()
}

fn push_timeline_events(assembler: &mut EventAssembler, events: &[PinchEvent]) {
    for event in events {
        assembler.push(
            "pinch",
            event.frame,
            EventLifecycle::Finalized,
            moment(event.frame, event.time),
            EventPayload::Pinch(event.clone()),
            Some(event.player.clone()),
            None,
            Some(event.is_team_0),
            event.player_position,
            None,
            None,
        );
    }
}

pub(crate) fn boxed_default() -> Box<dyn AnalysisNodeDyn> {
    Box::new(PinchNode::new())
}
