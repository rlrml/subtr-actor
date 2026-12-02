use super::*;
use crate::stats::calculators::*;
use crate::*;

/// Tracks current ball-possession state from touches and live-play state as shared state.
pub struct PossessionStateNode {
    calculator: PossessionStateCalculator,
    state: PossessionState,
}

impl PossessionStateNode {
    pub fn new() -> Self {
        Self {
            calculator: PossessionStateCalculator::new(),
            state: PossessionState::default(),
        }
    }
}

impl Default for PossessionStateNode {
    fn default() -> Self {
        Self::new()
    }
}

impl AnalysisNode for PossessionStateNode {
    type State = PossessionState;

    fn name(&self) -> &'static str {
        "possession_state"
    }

    fn dependencies(&self) -> NodeDependencies {
        vec![
            frame_info_dependency(),
            touch_state_dependency(),
            live_play_dependency(),
        ]
    }

    fn evaluate(&mut self, ctx: &AnalysisStateContext<'_>) -> SubtrActorResult<()> {
        self.state = self.calculator.update(
            ctx.get::<FrameInfo>()?,
            ctx.get::<TouchState>()?,
            ctx.get::<LivePlayState>()?,
        );
        Ok(())
    }

    fn finish(&mut self, ctx: &AnalysisStateContext<'_>) -> SubtrActorResult<()> {
        if let Some(frame) = ctx.maybe_get::<FrameInfo>() {
            self.state = self.calculator.finish(frame);
        }
        Ok(())
    }

    fn state(&self) -> &Self::State {
        &self.state
    }
}

pub(crate) fn boxed_default() -> Box<dyn AnalysisNodeDyn> {
    Box::new(PossessionStateNode::new())
}
