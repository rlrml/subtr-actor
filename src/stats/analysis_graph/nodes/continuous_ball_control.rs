use super::*;
use crate::stats::calculators::*;
use crate::*;

/// Tracks continuous ball-control sequences per player, emitting completed sequences.
pub struct ContinuousBallControlNode {
    tracker: ContinuousBallControlTracker<BallCarryKind>,
    state: ContinuousBallControlState,
    arena: ArenaGeometry,
    ball: BallShape,
}

impl ContinuousBallControlNode {
    pub fn new() -> Self {
        Self {
            tracker: ContinuousBallControlTracker::default(),
            state: ContinuousBallControlState::default(),
            arena: ArenaGeometry::default(),
            ball: BallShape::default(),
        }
    }
}

impl Default for ContinuousBallControlNode {
    fn default() -> Self {
        Self::new()
    }
}

impl AnalysisNode for ContinuousBallControlNode {
    type State = ContinuousBallControlState;

    fn name(&self) -> &'static str {
        "continuous_ball_control"
    }

    fn on_arena_geometry(&mut self, arena: &ArenaGeometry) {
        self.arena = *arena;
    }

    fn on_ball_shape(&mut self, ball: &BallShape) {
        self.ball = *ball;
    }

    fn dependencies(&self) -> Vec<AnalysisDependency> {
        vec![
            frame_info_dependency(),
            ball_frame_state_dependency(),
            player_frame_state_dependency(),
            touch_state_dependency(),
            live_play_dependency(),
        ]
    }

    fn evaluate(&mut self, ctx: &AnalysisStateContext<'_>) -> SubtrActorResult<()> {
        let frame = ctx.get::<FrameInfo>()?;
        let touch_state = ctx.get::<TouchState>()?;
        let players = ctx.get::<PlayerFrameState>()?;
        let candidate = if frame.dt > 0.0 {
            BallCarryCalculator::control_candidate(
                &self.arena,
                &self.ball,
                ctx.get::<BallFrameState>()?,
                players,
                ctx.get::<LivePlayState>()?,
                touch_state,
            )
        } else {
            None
        };
        let player_statuses = BallCarryCalculator::control_player_statuses(&self.arena, players);
        let touches = BallCarryCalculator::control_touches(&self.arena, touch_state, players);
        self.state.completed_sequences.extend(self.tracker.update(
            frame,
            candidate,
            &player_statuses,
            &touches,
            BallCarryCalculator::min_duration_for_kind,
            BallCarryCalculator::kind_requires_airborne,
            BallCarryCalculator::max_gap_for_kind,
        ));
        Ok(())
    }

    fn finish(&mut self, _ctx: &AnalysisStateContext<'_>) -> SubtrActorResult<()> {
        if let Some(sequence) = self
            .tracker
            .finish(BallCarryCalculator::min_duration_for_kind)
        {
            self.state.completed_sequences.push(sequence);
        }
        Ok(())
    }

    fn state(&self) -> &Self::State {
        &self.state
    }
}

pub(crate) fn boxed_default() -> Box<dyn AnalysisNodeDyn> {
    Box::new(ContinuousBallControlNode::new())
}
