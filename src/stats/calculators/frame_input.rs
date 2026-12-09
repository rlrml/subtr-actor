use crate::*;

use super::{
    BallFrameState, BallSample, DemoEventSample, FrameEventsState, FrameInfo, GameplayState,
    LivePlayState, PlayerControlState, PlayerFrameState,
};

/// Builds the per-frame input fed into the analysis graph from replay state.
#[derive(Debug, Clone, Default)]
pub struct ReplayFrameInputBuilder {
    aggregate_events: FrameEventsSampler,
}

#[derive(Debug, Clone, Default)]
struct FrameEventsSampler {
    cursors: ProcessorEventCursors,
}

impl ReplayFrameInputBuilder {
    pub fn timeline(
        &mut self,
        processor: &dyn ProcessorView,
        frame_number: usize,
        current_time: f32,
        dt: f32,
    ) -> FrameInput {
        FrameInput::timeline(processor, frame_number, current_time, dt)
    }

    pub fn aggregate(
        &mut self,
        processor: &dyn ProcessorView,
        frame_number: usize,
        current_time: f32,
        dt: f32,
    ) -> FrameInput {
        let frame_events_state = self.aggregate_events.events_since_last_sample(processor);
        FrameInput::from_processor_and_events(
            processor,
            frame_number,
            current_time,
            dt,
            frame_events_state,
        )
    }
}

impl FrameEventsSampler {
    fn events_since_last_sample(&mut self, processor: &dyn ProcessorView) -> FrameEventsState {
        let events = FrameInput::build_events_since_last_sample(processor, &self.cursors);
        self.cursors = ProcessorEventCursors::from_processor(processor);
        events
    }
}

#[derive(Debug, Clone, Default)]
struct ProcessorEventCursors {
    demolish_count: usize,
    boost_pad_event_count: usize,
    touch_event_count: usize,
    dodge_refreshed_event_count: usize,
    player_stat_event_count: usize,
    goal_event_count: usize,
}

impl ProcessorEventCursors {
    fn from_processor(processor: &dyn ProcessorView) -> Self {
        Self {
            demolish_count: processor.demolishes().len(),
            boost_pad_event_count: processor.boost_pad_events().len(),
            touch_event_count: processor.touch_events().len(),
            dodge_refreshed_event_count: processor.dodge_refreshed_events().len(),
            player_stat_event_count: processor.player_stat_events().len(),
            goal_event_count: processor.goal_events().len(),
        }
    }
}

/// The bundled per-frame input consumed by analysis-graph source nodes.
#[derive(Debug, Clone)]
pub struct FrameInput {
    frame_info: FrameInfo,
    gameplay_state: GameplayState,
    ball_frame_state: BallFrameState,
    player_frame_state: PlayerFrameState,
    player_control_state: PlayerControlState,
    frame_events_state: FrameEventsState,
    live_play_state: Option<LivePlayState>,
    pub(crate) reported_ball_contacts: Vec<(PlayerId, f32)>,
    pub(crate) kickoff_touch_credit: Option<KickoffTouchCredit>,
    pub(crate) wheel_verified_dodge_refreshes: bool,
    pub(crate) dodge_active_lags_contact: bool,
    pub(crate) locally_simulated_dodge_player: Option<PlayerId>,
    pub(crate) unknown_dodge_refresh_surfaces: Vec<(PlayerId, usize)>,
    pub(crate) off_ball_dodge_refreshes: Vec<(PlayerId, usize)>,
}

impl FrameInput {
    /// Remote dodge components can arrive after contact. The locally simulated car
    /// supplies its physics-tick value, including when a client changes seats.
    pub fn use_replicated_dodge_timing(&mut self, local_player: Option<PlayerId>) {
        self.dodge_active_lags_contact = true;
        self.locally_simulated_dodge_player = local_player;
    }

    /// Use the sampler's refresh events and their per-event wheel-contact evidence.
    pub fn mark_wheel_verified_dodge_refreshes(&mut self) {
        self.frame_events_state.dodge_refreshed_counter_available = true;
        self.wheel_verified_dodge_refreshes = true;
    }

    /// Records the (player, frame) dodge refreshes the sampler saw granted by
    /// wheels resting on something other than the ball, such as another car.
    pub fn mark_off_ball_dodge_refreshes(
        &mut self,
        refreshes: impl IntoIterator<Item = (PlayerId, usize)>,
    ) {
        self.off_ball_dodge_refreshes.extend(refreshes);
    }

    /// Use replay geometry for counters that identify no wheel surface.
    pub fn mark_unknown_dodge_refresh_surfaces(
        &mut self,
        refreshes: impl IntoIterator<Item = (PlayerId, usize)>,
    ) {
        self.unknown_dodge_refresh_surfaces.extend(refreshes);
    }

    /// Builds a frame input from already-materialized frame component states.
    ///
    /// Replay callers should usually use [`ReplayFrameInputBuilder`]. Live
    /// callers can construct these same component states directly from their
    /// sampled game state.
    pub fn from_parts(
        frame_info: FrameInfo,
        gameplay_state: GameplayState,
        ball_frame_state: BallFrameState,
        player_frame_state: PlayerFrameState,
        frame_events_state: FrameEventsState,
    ) -> Self {
        Self {
            frame_info,
            gameplay_state,
            ball_frame_state,
            player_frame_state,
            player_control_state: PlayerControlState::default(),
            frame_events_state,
            reported_ball_contacts: Vec::new(),
            kickoff_touch_credit: None,
            wheel_verified_dodge_refreshes: false,
            off_ball_dodge_refreshes: Vec::new(),
            unknown_dodge_refresh_surfaces: Vec::new(),
            locally_simulated_dodge_player: None,
            dodge_active_lags_contact: true,
            live_play_state: None,
        }
    }

    /// Builds a frame input with an explicitly sampled live-play state.
    ///
    /// Replay processing should let the graph derive live play from replicated
    /// gameplay fields. Live callers can use this when the host integration has
    /// a stronger source of truth for whether analysis should run on a frame.
    pub fn from_parts_with_live_play_state(
        frame_info: FrameInfo,
        gameplay_state: GameplayState,
        ball_frame_state: BallFrameState,
        player_frame_state: PlayerFrameState,
        frame_events_state: FrameEventsState,
        live_play_state: LivePlayState,
    ) -> Self {
        Self {
            frame_info,
            gameplay_state,
            ball_frame_state,
            player_frame_state,
            player_control_state: PlayerControlState::default(),
            frame_events_state,
            reported_ball_contacts: Vec::new(),
            kickoff_touch_credit: None,
            wheel_verified_dodge_refreshes: false,
            off_ball_dodge_refreshes: Vec::new(),
            unknown_dodge_refresh_surfaces: Vec::new(),
            locally_simulated_dodge_player: None,
            dodge_active_lags_contact: true,
            live_play_state: Some(live_play_state),
        }
    }

    pub fn with_player_control_state(mut self, player_control_state: PlayerControlState) -> Self {
        self.player_control_state = player_control_state;
        self
    }

    pub fn timeline(
        processor: &dyn ProcessorView,
        frame_number: usize,
        current_time: f32,
        dt: f32,
    ) -> Self {
        let frame_events_state = Self::build_current_frame_events_state(processor);
        Self::from_processor_and_events(
            processor,
            frame_number,
            current_time,
            dt,
            frame_events_state,
        )
    }

    fn from_processor_and_events(
        processor: &dyn ProcessorView,
        frame_number: usize,
        current_time: f32,
        dt: f32,
        frame_events_state: FrameEventsState,
    ) -> Self {
        let (player_frame_state, player_control_state) =
            processor.build_player_frame_and_control_states(current_time);
        Self {
            frame_info: Self::build_frame_info(processor, frame_number, current_time, dt),
            gameplay_state: processor.build_gameplay_state(),
            ball_frame_state: Self::build_ball_frame_state(processor, current_time),
            player_frame_state,
            player_control_state,
            frame_events_state,
            reported_ball_contacts: processor
                .reported_ball_contacts(current_time - dt, current_time),
            kickoff_touch_credit: processor.kickoff_touch_credit(current_time - dt),
            wheel_verified_dodge_refreshes: false,
            off_ball_dodge_refreshes: Vec::new(),
            unknown_dodge_refresh_surfaces: Vec::new(),
            locally_simulated_dodge_player: None,
            dodge_active_lags_contact: processor.dodge_active_lags_contact(),
            live_play_state: None,
        }
    }

    pub fn timeline_with_live_play_state(
        processor: &dyn ProcessorView,
        frame_number: usize,
        current_time: f32,
        dt: f32,
        live_play_state: LivePlayState,
    ) -> Self {
        let mut input = Self::timeline(processor, frame_number, current_time, dt);
        input.live_play_state = Some(live_play_state);
        input
    }

    fn build_frame_info(
        processor: &dyn ProcessorView,
        frame_number: usize,
        current_time: f32,
        dt: f32,
    ) -> FrameInfo {
        FrameInfo {
            frame_number,
            time: current_time,
            dt,
            seconds_remaining: processor.get_seconds_remaining().ok(),
        }
    }

    fn build_ball_frame_state(processor: &dyn ProcessorView, current_time: f32) -> BallFrameState {
        processor
            .get_interpolated_ball_rigid_body(current_time, 0.0)
            .ok()
            .map(|rigid_body| BallSample { rigid_body })
            .into()
    }

    fn build_active_demo_events(processor: &dyn ProcessorView) -> Vec<DemoEventSample> {
        let active_demo_events = processor.current_frame_active_demo_events();
        if !active_demo_events.is_empty() {
            active_demo_events.to_vec()
        } else {
            match processor.get_active_demos() {
                Ok(demos) => demos
                    .into_iter()
                    .filter_map(|demo| {
                        let attacker = processor
                            .get_player_id_from_car_id(&demo.attacker_actor_id())
                            .ok()?;
                        let victim = processor
                            .get_player_id_from_car_id(&demo.victim_actor_id())
                            .ok()?;
                        Some(DemoEventSample { attacker, victim })
                    })
                    .collect(),
                _ => Vec::new(),
            }
        }
    }

    fn build_current_frame_events_state(processor: &dyn ProcessorView) -> FrameEventsState {
        FrameEventsState {
            active_demos: Self::build_active_demo_events(processor),
            demo_events: processor.current_frame_demolish_events().to_vec(),
            boost_pad_events: processor.current_frame_boost_pad_events().to_vec(),
            touch_events: processor.current_frame_touch_events().to_vec(),
            dodge_refreshed_counter_available: processor.dodge_refreshed_counter_available(),
            dodge_refreshed_events: processor.current_frame_dodge_refreshed_events().to_vec(),
            player_stat_events: processor.current_frame_player_stat_events().to_vec(),
            goal_events: processor.current_frame_goal_events().to_vec(),
        }
    }

    fn slice_since<T: Clone>(events: &[T], cursor: usize) -> Vec<T> {
        events.get(cursor..).unwrap_or(&[]).to_vec()
    }

    fn build_events_since_last_sample(
        processor: &dyn ProcessorView,
        event_cursors: &ProcessorEventCursors,
    ) -> FrameEventsState {
        FrameEventsState {
            active_demos: Self::build_active_demo_events(processor),
            demo_events: Self::slice_since(processor.demolishes(), event_cursors.demolish_count),
            boost_pad_events: Self::slice_since(
                processor.boost_pad_events(),
                event_cursors.boost_pad_event_count,
            ),
            touch_events: Self::slice_since(
                processor.touch_events(),
                event_cursors.touch_event_count,
            ),
            dodge_refreshed_counter_available: processor.dodge_refreshed_counter_available(),
            dodge_refreshed_events: Self::slice_since(
                processor.dodge_refreshed_events(),
                event_cursors.dodge_refreshed_event_count,
            ),
            player_stat_events: Self::slice_since(
                processor.player_stat_events(),
                event_cursors.player_stat_event_count,
            ),
            goal_events: Self::slice_since(processor.goal_events(), event_cursors.goal_event_count),
        }
    }

    pub fn frame_info(&self) -> FrameInfo {
        self.frame_info.clone()
    }

    pub fn gameplay_state(&self) -> GameplayState {
        self.gameplay_state.clone()
    }

    pub fn ball_frame_state(&self) -> BallFrameState {
        self.ball_frame_state.clone()
    }

    pub fn player_frame_state(&self) -> PlayerFrameState {
        self.player_frame_state.clone()
    }

    pub fn player_control_state(&self) -> PlayerControlState {
        self.player_control_state.clone()
    }

    pub fn frame_events_state(&self) -> FrameEventsState {
        self.frame_events_state.clone()
    }

    pub fn live_play_state(&self) -> Option<LivePlayState> {
        self.live_play_state.clone()
    }
}

#[cfg(test)]
#[path = "frame_input_tests.rs"]
mod tests;
