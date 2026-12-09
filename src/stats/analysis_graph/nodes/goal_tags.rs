use super::*;
use crate::stats::calculators::*;
use crate::*;

const GOAL_TOUCH_DIRTY_WINDOW_SECONDS: f32 = 0.1;

trait GoalTagDependencyChanges {
    fn changed_for_goals(&self, goals: &MatchStatsCalculator) -> bool;
}

impl GoalTagDependencyChanges for TouchCalculator {
    fn changed_for_goals(&self, goals: &MatchStatsCalculator) -> bool {
        let Some(changed_time) = self.earliest_changed_time() else {
            return false;
        };
        goals
            .goal_context_events()
            .iter()
            .any(|goal| changed_time <= goal.time + GOAL_TOUCH_DIRTY_WINDOW_SECONDS)
    }
}

macro_rules! impl_events_changed_for_goals {
    ($($ty:ty),* $(,)?) => {
        $(
            impl GoalTagDependencyChanges for $ty {
                fn changed_for_goals(&self, _goals: &MatchStatsCalculator) -> bool {
                    self.events_changed()
                }
            }
        )*
    };
}

impl_events_changed_for_goals!(
    KickoffCalculator,
    FlickCalculator,
    CeilingShotCalculator,
    DoubleTapCalculator,
    PinchCalculator,
    OneTimerCalculator,
    PassCalculator,
    AirDribbleCalculator,
    BumpCalculator,
    DemoCalculator,
    DodgeResetCalculator,
    HalfVolleyCalculator,
);

macro_rules! goal_tag_node {
    ($node:ident, $calculator:ident, $name:literal) => {
        pub struct $node {
            calculator: $calculator,
            initialized: bool,
        }

        impl $node {
            pub fn new() -> Self {
                Self {
                    calculator: $calculator::new(),
                    initialized: false,
                }
            }
        }

        impl Default for $node {
            fn default() -> Self {
                Self::new()
            }
        }

        impl AnalysisNode for $node {
            type State = $calculator;

            fn name(&self) -> &'static str {
                $name
            }

            fn dependencies(&self) -> NodeDependencies {
                vec![match_stats_dependency()]
            }

            fn evaluate(&mut self, ctx: &AnalysisStateContext<'_>) -> SubtrActorResult<()> {
                let goals = ctx.get::<MatchStatsCalculator>()?;
                if self.initialized
                    && (goals.goal_context_events().is_empty() || !goals.goal_contexts_changed())
                {
                    self.calculator.begin_update();
                    return Ok(());
                }
                self.calculator.update(goals)?;
                self.initialized = true;
                Ok(())
            }

            fn state(&self) -> &Self::State {
                &self.calculator
            }
        }
    };
}

macro_rules! mechanic_goal_tag_node {
    (
        $node:ident,
        $calculator:ident,
        $name:literal,
        $dependency:ident,
        $dependency_type:ty
        $(, $extra_dependency:ident, $extra_dependency_type:ty)?
    ) => {
        pub struct $node {
            calculator: $calculator,
            initialized: bool,
        }

        impl $node {
            pub fn new() -> Self {
                Self {
                    calculator: $calculator::new(),
                    initialized: false,
                }
            }
        }

        impl Default for $node {
            fn default() -> Self {
                Self::new()
            }
        }

        impl AnalysisNode for $node {
            type State = $calculator;

            fn name(&self) -> &'static str {
                $name
            }

            fn dependencies(&self) -> NodeDependencies {
                vec![
                    match_stats_dependency(),
                    $dependency(),
                    $($extra_dependency(),)?
                ]
            }

            fn evaluate(&mut self, ctx: &AnalysisStateContext<'_>) -> SubtrActorResult<()> {
                let goals = ctx.get::<MatchStatsCalculator>()?;
                if self.initialized && goals.goal_context_events().is_empty() {
                    self.calculator.begin_update();
                    return Ok(());
                }
                let mechanics = ctx.get::<$dependency_type>()?;
                if self.initialized
                    && !goals.goal_contexts_changed()
                    && !mechanics.changed_for_goals(goals)
                    $(&& !ctx.get::<$extra_dependency_type>()?.changed_for_goals(goals))?
                {
                    self.calculator.begin_update();
                    return Ok(());
                }
                self.calculator.update(goals, mechanics, $(ctx.get::<$extra_dependency_type>()?,)?)?;
                self.initialized = true;
                Ok(())
            }

            fn state(&self) -> &Self::State {
                &self.calculator
            }
        }
    };
}

goal_tag_node!(AerialGoalNode, AerialGoalCalculator, "aerial_goal");
mechanic_goal_tag_node!(
    LongDistanceGoalNode,
    LongDistanceGoalCalculator,
    "long_distance_goal",
    touch_dependency,
    TouchCalculator
);
mechanic_goal_tag_node!(
    OwnHalfGoalNode,
    OwnHalfGoalCalculator,
    "own_half_goal",
    touch_dependency,
    TouchCalculator
);
goal_tag_node!(EmptyNetGoalNode, EmptyNetGoalCalculator, "empty_net_goal");
goal_tag_node!(
    CounterAttackGoalNode,
    CounterAttackGoalCalculator,
    "counter_attack_goal"
);
goal_tag_node!(
    SustainedPressureGoalNode,
    SustainedPressureGoalCalculator,
    "sustained_pressure_goal"
);
mechanic_goal_tag_node!(
    KickoffGoalNode,
    KickoffGoalCalculator,
    "kickoff_goal",
    kickoff_dependency,
    KickoffCalculator
);
mechanic_goal_tag_node!(
    FlickGoalNode,
    FlickGoalCalculator,
    "flick_goal",
    flick_dependency,
    FlickCalculator,
    touch_dependency,
    TouchCalculator
);
mechanic_goal_tag_node!(
    CeilingShotGoalNode,
    CeilingShotGoalCalculator,
    "ceiling_shot_goal",
    ceiling_shot_dependency,
    CeilingShotCalculator,
    touch_dependency,
    TouchCalculator
);
mechanic_goal_tag_node!(
    DoubleTapGoalNode,
    DoubleTapGoalCalculator,
    "double_tap_goal",
    double_tap_dependency,
    DoubleTapCalculator,
    touch_dependency,
    TouchCalculator
);
mechanic_goal_tag_node!(
    PinchGoalNode,
    PinchGoalCalculator,
    "pinch_goal",
    pinch_dependency,
    PinchCalculator,
    touch_dependency,
    TouchCalculator
);
mechanic_goal_tag_node!(
    OneTimerGoalNode,
    OneTimerGoalCalculator,
    "one_timer_goal",
    one_timer_dependency,
    OneTimerCalculator
);
mechanic_goal_tag_node!(
    PassingGoalNode,
    PassingGoalCalculator,
    "passing_goal",
    pass_dependency,
    PassCalculator
);
mechanic_goal_tag_node!(
    AirDribbleGoalNode,
    AirDribbleGoalCalculator,
    "air_dribble_goal",
    air_dribble_dependency,
    AirDribbleCalculator
);
mechanic_goal_tag_node!(
    FlipIntoBallGoalNode,
    FlipIntoBallGoalCalculator,
    "flip_into_ball_goal",
    touch_dependency,
    TouchCalculator
);
mechanic_goal_tag_node!(
    BumpGoalNode,
    BumpGoalCalculator,
    "bump_goal",
    bump_dependency,
    BumpCalculator
);
mechanic_goal_tag_node!(
    DemoGoalNode,
    DemoGoalCalculator,
    "demo_goal",
    demo_dependency,
    DemoCalculator
);

pub struct HighAerialGoalNode {
    calculator: HighAerialGoalCalculator,
    initialized: bool,
    open_covered_goal_last_frame: bool,
}

impl HighAerialGoalNode {
    pub fn new() -> Self {
        Self {
            calculator: HighAerialGoalCalculator::new(),
            initialized: false,
            open_covered_goal_last_frame: false,
        }
    }
}

impl Default for HighAerialGoalNode {
    fn default() -> Self {
        Self::new()
    }
}

impl AnalysisNode for HighAerialGoalNode {
    type State = HighAerialGoalCalculator;

    fn name(&self) -> &'static str {
        "high_aerial_goal"
    }

    fn dependencies(&self) -> NodeDependencies {
        vec![
            match_stats_dependency(),
            touch_dependency(),
            possession_dependency(),
        ]
    }

    fn evaluate(&mut self, ctx: &AnalysisStateContext<'_>) -> SubtrActorResult<()> {
        let goals = ctx.get::<MatchStatsCalculator>()?;
        if self.initialized && goals.goal_context_events().is_empty() {
            self.open_covered_goal_last_frame = false;
            self.calculator.begin_update();
            return Ok(());
        }
        let touch = ctx.get::<TouchCalculator>()?;
        let possession = ctx.get::<PossessionCalculator>()?;
        let max_goal_frame = goals
            .goal_context_events()
            .iter()
            .map(|goal| goal.frame)
            .max();
        let open_covers_goal = max_goal_frame.is_some_and(|goal_frame| {
            possession
                .earliest_open_event_frame()
                .is_some_and(|open_frame| open_frame <= goal_frame)
        });
        let dirty = !self.initialized
            || goals.goal_contexts_changed()
            || touch.changed_for_goals(goals)
            || possession.events_changed()
            || open_covers_goal
            || self.open_covered_goal_last_frame;
        self.open_covered_goal_last_frame = open_covers_goal;
        if !dirty {
            self.calculator.begin_update();
            return Ok(());
        }
        self.calculator.update(goals, touch, possession)?;
        self.initialized = true;
        Ok(())
    }

    fn state(&self) -> &Self::State {
        &self.calculator
    }
}

mechanic_goal_tag_node!(
    FlipResetGoalNode,
    FlipResetGoalCalculator,
    "flip_reset_goal",
    dodge_reset_dependency,
    DodgeResetCalculator,
    touch_dependency,
    TouchCalculator
);

mechanic_goal_tag_node!(
    HalfVolleyGoalNode,
    HalfVolleyGoalCalculator,
    "half_volley_goal",
    half_volley_dependency,
    HalfVolleyCalculator
);

pub(crate) fn boxed_aerial_goal() -> Box<dyn AnalysisNodeDyn> {
    Box::new(AerialGoalNode::new())
}

pub(crate) fn boxed_high_aerial_goal() -> Box<dyn AnalysisNodeDyn> {
    Box::new(HighAerialGoalNode::new())
}

pub(crate) fn boxed_long_distance_goal() -> Box<dyn AnalysisNodeDyn> {
    Box::new(LongDistanceGoalNode::new())
}

pub(crate) fn boxed_own_half_goal() -> Box<dyn AnalysisNodeDyn> {
    Box::new(OwnHalfGoalNode::new())
}

pub(crate) fn boxed_empty_net_goal() -> Box<dyn AnalysisNodeDyn> {
    Box::new(EmptyNetGoalNode::new())
}

pub(crate) fn boxed_counter_attack_goal() -> Box<dyn AnalysisNodeDyn> {
    Box::new(CounterAttackGoalNode::new())
}

pub(crate) fn boxed_sustained_pressure_goal() -> Box<dyn AnalysisNodeDyn> {
    Box::new(SustainedPressureGoalNode::new())
}

pub(crate) fn boxed_kickoff_goal() -> Box<dyn AnalysisNodeDyn> {
    Box::new(KickoffGoalNode::new())
}

pub(crate) fn boxed_flick_goal() -> Box<dyn AnalysisNodeDyn> {
    Box::new(FlickGoalNode::new())
}

pub(crate) fn boxed_ceiling_shot_goal() -> Box<dyn AnalysisNodeDyn> {
    Box::new(CeilingShotGoalNode::new())
}

pub(crate) fn boxed_double_tap_goal() -> Box<dyn AnalysisNodeDyn> {
    Box::new(DoubleTapGoalNode::new())
}

pub(crate) fn boxed_one_timer_goal() -> Box<dyn AnalysisNodeDyn> {
    Box::new(OneTimerGoalNode::new())
}

pub(crate) fn boxed_passing_goal() -> Box<dyn AnalysisNodeDyn> {
    Box::new(PassingGoalNode::new())
}

pub(crate) fn boxed_air_dribble_goal() -> Box<dyn AnalysisNodeDyn> {
    Box::new(AirDribbleGoalNode::new())
}

pub(crate) fn boxed_flip_reset_goal() -> Box<dyn AnalysisNodeDyn> {
    Box::new(FlipResetGoalNode::new())
}

pub(crate) fn boxed_flip_into_ball_goal() -> Box<dyn AnalysisNodeDyn> {
    Box::new(FlipIntoBallGoalNode::new())
}

pub(crate) fn boxed_bump_goal() -> Box<dyn AnalysisNodeDyn> {
    Box::new(BumpGoalNode::new())
}

pub(crate) fn boxed_demo_goal() -> Box<dyn AnalysisNodeDyn> {
    Box::new(DemoGoalNode::new())
}

pub(crate) fn boxed_pinch_goal() -> Box<dyn AnalysisNodeDyn> {
    Box::new(PinchGoalNode::new())
}

pub(crate) fn boxed_half_volley_goal() -> Box<dyn AnalysisNodeDyn> {
    Box::new(HalfVolleyGoalNode::new())
}

#[cfg(test)]
#[path = "goal_tags_tests.rs"]
mod tests;
