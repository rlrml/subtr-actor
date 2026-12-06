use crate::util::hash::HashMap;
use crate::*;
use serde::Serialize;

/// A heuristic underside-touch candidate used to connect old flip-reset follow-up logic.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct FlipResetCandidateEvent {
    pub time: f32,
    pub frame: usize,
    pub player: PlayerId,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub player_position: Option<[f32; 3]>,
    pub is_team_0: bool,
    /// Heuristic confidence in the range `[0.0, 1.0]`.
    pub confidence: f32,
    /// Ball position relative to the car in the car's local frame.
    pub local_ball_position: boxcars::Vector3f,
    /// Ball-to-car hitbox contact gap in uu used for touch attribution.
    ///
    /// This field keeps its historical name for wire compatibility. A value of
    /// `0.0` means the ball intersects or touches the oriented car hitbox after
    /// subtracting the Rocket League ball collision radius.
    pub closest_approach_distance: f32,
}

/// A frame where a player's dodge/flip availability is refreshed.
#[derive(Debug, Clone, PartialEq, Serialize, ts_rs::TS)]
#[ts(export)]
pub struct DodgeRefreshedEvent {
    pub time: f32,
    pub frame: usize,
    #[ts(as = "crate::interop::ts_bindings::RemoteIdTs")]
    pub player: PlayerId,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub player_position: Option<[f32; 3]>,
    pub is_team_0: bool,
    pub counter_value: i32,
}

/// A dodge shortly after leaving a wall.
#[derive(Debug, Clone, PartialEq, Serialize, ts_rs::TS)]
#[ts(export)]
pub struct PostWallDodgeEvent {
    pub time: f32,
    pub frame: usize,
    #[ts(as = "crate::interop::ts_bindings::RemoteIdTs")]
    pub player: PlayerId,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub player_position: Option<[f32; 3]>,
    pub is_team_0: bool,
    pub wall_contact_time: f32,
    pub time_since_wall_contact: f32,
}

/// A dodge that follows and converts a flip reset.
#[derive(Debug, Clone, PartialEq, Serialize, ts_rs::TS)]
#[ts(export)]
pub struct FlipResetFollowupDodgeEvent {
    pub time: f32,
    pub frame: usize,
    #[ts(as = "crate::interop::ts_bindings::RemoteIdTs")]
    pub player: PlayerId,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub player_position: Option<[f32; 3]>,
    pub is_team_0: bool,
    pub candidate_touch_time: f32,
    pub time_since_candidate_touch: f32,
    pub candidate_touch_confidence: f32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct FlipResetHeuristic {
    pub confidence: f32,
    pub local_ball_position: glam::Vec3,
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct FlipResetTouchFeatures {
    player_position: glam::Vec3,
    ball_position: glam::Vec3,
    center_distance: f32,
    local_ball_position: glam::Vec3,
    scaled_contact_gap: f32,
    underside_alignment: f32,
}

fn scale_factor_for_positions(ball_position: glam::Vec3, player_position: glam::Vec3) -> f32 {
    if ball_position
        .truncate()
        .abs()
        .max(player_position.truncate().abs())
        .max_element()
        < 200.0
    {
        100.0
    } else {
        1.0
    }
}

fn build_touch_features(
    ball_body: &boxcars::RigidBody,
    player_body: &boxcars::RigidBody,
    contact_gap: f32,
) -> Option<FlipResetTouchFeatures> {
    let raw_ball_position = vec_to_glam(&ball_body.location);
    let raw_player_position = vec_to_glam(&player_body.location);
    let scale_factor = scale_factor_for_positions(raw_ball_position, raw_player_position);

    let ball_position = raw_ball_position * scale_factor;
    let player_position = raw_player_position * scale_factor;
    let relative_ball_position = ball_position - player_position;
    let center_distance = relative_ball_position.length();
    if !center_distance.is_finite() || center_distance <= 30.0 || center_distance >= 550.0 {
        return None;
    }

    let player_rotation = quat_to_glam(&player_body.rotation);
    let local_ball_position = player_rotation.inverse() * relative_ball_position;
    let car_up = (player_rotation * glam::Vec3::Z).normalize_or_zero();
    let underside_alignment = (-car_up).dot(relative_ball_position.normalize_or_zero());
    let scaled_contact_gap = contact_gap * scale_factor;

    Some(FlipResetTouchFeatures {
        player_position,
        ball_position,
        center_distance,
        local_ball_position,
        scaled_contact_gap,
        underside_alignment,
    })
}

fn flip_reset_confidence(features: &FlipResetTouchFeatures) -> f32 {
    let below_car_score = (-features.local_ball_position.z / 180.0).clamp(0.0, 1.0);
    let alignment_score = ((features.underside_alignment - 0.45) / 0.50).clamp(0.0, 1.0);
    let scoring = TouchCandidateScoring::DEFAULT;
    let touch_score = (1.0
        - ((features.scaled_contact_gap - scoring.strict_contact_gap_threshold)
            / (scoring.relaxed_contact_gap_threshold - scoring.strict_contact_gap_threshold)))
        .clamp(0.0, 1.0);
    let height_score = ((features.player_position.z - 70.0) / 500.0).clamp(0.0, 1.0);
    let footprint_score = (1.0
        - (features.local_ball_position.x.abs() / 260.0).clamp(0.0, 1.0) * 0.5
        - (features.local_ball_position.y.abs() / 260.0).clamp(0.0, 1.0) * 0.5)
        .clamp(0.0, 1.0);
    0.28 * below_car_score
        + 0.26 * alignment_score
        + 0.20 * touch_score
        + 0.14 * height_score
        + 0.12 * footprint_score
}

/// Returns a conservative flip-reset heuristic for a touch, if the geometry
/// looks like an underside wheel contact on an airborne car.
pub(crate) fn flip_reset_candidate(
    ball_body: &boxcars::RigidBody,
    player_body: &boxcars::RigidBody,
    contact_gap: f32,
) -> Option<FlipResetHeuristic> {
    const MIN_PLAYER_HEIGHT: f32 = 95.0;
    const MIN_BALL_HEIGHT: f32 = 80.0;
    const MIN_UNDERSIDE_ALIGNMENT: f32 = 0.60;
    const MAX_LOCAL_FORWARD_OFFSET: f32 = 240.0;
    const MAX_LOCAL_LATERAL_OFFSET: f32 = 240.0;
    const MIN_CONFIDENCE: f32 = 0.55;

    let features = build_touch_features(ball_body, player_body, contact_gap)?;
    if features.player_position.z < MIN_PLAYER_HEIGHT || features.ball_position.z < MIN_BALL_HEIGHT
    {
        return None;
    }
    if features.scaled_contact_gap > TouchCandidateScoring::DEFAULT.relaxed_contact_gap_threshold
        || features.underside_alignment < MIN_UNDERSIDE_ALIGNMENT
        || features.local_ball_position.x.abs() > MAX_LOCAL_FORWARD_OFFSET
        || features.local_ball_position.y.abs() > MAX_LOCAL_LATERAL_OFFSET
        || features.local_ball_position.z >= 10.0
    {
        return None;
    }

    let confidence = flip_reset_confidence(&features);
    if confidence < MIN_CONFIDENCE {
        return None;
    }

    Some(FlipResetHeuristic {
        confidence,
        local_ball_position: features.local_ball_position,
    })
}

/// Returns a looser underside-touch heuristic intended to be paired with a
/// later dodge event. This is less precise than [`flip_reset_candidate`] but
/// useful when the later dodge provides extra evidence.
pub(crate) fn flip_reset_followup_touch_candidate(
    ball_body: &boxcars::RigidBody,
    player_body: &boxcars::RigidBody,
    contact_gap: f32,
) -> Option<FlipResetHeuristic> {
    let features = build_touch_features(ball_body, player_body, contact_gap)?;
    let confidence = flip_reset_confidence(&features);

    if confidence < 0.45
        || features.scaled_contact_gap
            > TouchCandidateScoring::DEFAULT.relaxed_contact_gap_threshold
        || features.local_ball_position.z >= 20.0
        || features.underside_alignment < 0.25
    {
        return None;
    }

    Some(FlipResetHeuristic {
        confidence,
        local_ball_position: features.local_ball_position,
    })
}

fn flip_reset_proximity_candidate(
    ball_body: &boxcars::RigidBody,
    player_body: &boxcars::RigidBody,
    contact_gap: f32,
) -> Option<FlipResetHeuristic> {
    const MIN_PLAYER_HEIGHT: f32 = 95.0;
    const MIN_BALL_HEIGHT: f32 = 80.0;
    const MAX_CENTER_DISTANCE: f32 = 110.0;
    const MIN_UNDERSIDE_ALIGNMENT: f32 = 0.52;
    const MAX_LOCAL_FORWARD_OFFSET: f32 = 260.0;
    const MAX_LOCAL_LATERAL_OFFSET: f32 = 260.0;
    const MIN_CONFIDENCE: f32 = 0.52;

    let features = build_touch_features(ball_body, player_body, contact_gap)?;
    if features.player_position.z < MIN_PLAYER_HEIGHT || features.ball_position.z < MIN_BALL_HEIGHT
    {
        return None;
    }
    if features.center_distance > MAX_CENTER_DISTANCE
        || features.scaled_contact_gap
            > TouchCandidateScoring::DEFAULT.relaxed_contact_gap_threshold
        || features.underside_alignment < MIN_UNDERSIDE_ALIGNMENT
        || features.local_ball_position.x.abs() > MAX_LOCAL_FORWARD_OFFSET
        || features.local_ball_position.y.abs() > MAX_LOCAL_LATERAL_OFFSET
        || features.local_ball_position.z >= 15.0
    {
        return None;
    }

    let confidence = flip_reset_confidence(&features);
    if confidence < MIN_CONFIDENCE {
        return None;
    }

    Some(FlipResetHeuristic {
        confidence,
        local_ball_position: features.local_ball_position,
    })
}

/// Tracks flip resets and their follow-up dodges.
#[derive(Debug, Clone, Default)]
pub struct FlipResetTracker {
    flip_reset_events: Vec<FlipResetCandidateEvent>,
    current_frame_flip_reset_events: Vec<FlipResetCandidateEvent>,
    post_wall_dodge_events: Vec<PostWallDodgeEvent>,
    current_frame_post_wall_dodge_events: Vec<PostWallDodgeEvent>,
    flip_reset_followup_dodge_events: Vec<FlipResetFollowupDodgeEvent>,
    current_frame_flip_reset_followup_dodge_events: Vec<FlipResetFollowupDodgeEvent>,
    recent_wall_contact_time: HashMap<PlayerId, f32>,
    recent_flip_reset_candidates: HashMap<PlayerId, FlipResetCandidateEvent>,
    recent_flip_reset_proximity_event_time: HashMap<PlayerId, f32>,
    current_frame_dodge_rising_edges: Vec<PlayerId>,
    previous_dodge_active: HashMap<PlayerId, bool>,
    frame_input_builder: ReplayFrameInputBuilder,
    live_play_tracker: LivePlayTracker,
    touch_state_calculator: TouchStateCalculator,
    last_sample_time: Option<f32>,
    arena: Option<ArenaGeometry>,
    ball: Option<BallShape>,
}

/// Distances inside a wall at which a car counts as touching it.
const WALL_SEQUENCE_SIDE_WALL_MARGIN: f32 = 496.0;
const WALL_SEQUENCE_BACK_WALL_MARGIN: f32 = 120.0;
const WALL_SEQUENCE_MIN_WALL_Z: f32 = 120.0;

impl FlipResetTracker {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn on_frame(
        &mut self,
        processor: &dyn ProcessorView,
        frame: &boxcars::Frame,
        frame_index: usize,
    ) -> SubtrActorResult<()> {
        if self.ball.is_none() {
            let ball = processor
                .get_replay_meta()
                .map(|meta| BallShape::from_replay_meta(&meta))
                .unwrap_or_default();
            self.ball = Some(ball);
            self.touch_state_calculator.set_ball_shape(ball);
        }
        let current_time = frame.time;
        let dt = self
            .last_sample_time
            .map(|last_time| (current_time - last_time).max(0.0))
            .unwrap_or(0.0);
        let frame_input =
            self.frame_input_builder
                .aggregate(processor, frame_index, current_time, dt);
        let gameplay_state = frame_input.gameplay_state();
        let frame_events_state = frame_input.frame_events_state();
        let live_play_state = frame_input.live_play_state().unwrap_or_else(|| {
            self.live_play_tracker
                .state_parts(&gameplay_state, &frame_events_state)
        });
        let touch_state = self.touch_state_calculator.update(
            &frame_input.frame_info(),
            &frame_input.ball_frame_state(),
            &frame_input.player_frame_state(),
            &frame_events_state,
            &live_play_state,
        );
        self.last_sample_time = Some(current_time);

        self.update_flip_reset_events(processor, &touch_state, frame.time, frame_index)?;
        self.update_dodge_rising_edges(processor)?;
        self.update_flip_reset_followup_dodge_events(processor, frame, frame_index, &touch_state)?;
        self.update_post_wall_dodge_events(processor, frame, frame_index)?;
        Ok(())
    }

    pub fn flip_reset_events(&self) -> &[FlipResetCandidateEvent] {
        &self.flip_reset_events
    }

    pub fn current_frame_flip_reset_events(&self) -> &[FlipResetCandidateEvent] {
        &self.current_frame_flip_reset_events
    }

    pub fn post_wall_dodge_events(&self) -> &[PostWallDodgeEvent] {
        &self.post_wall_dodge_events
    }

    pub fn current_frame_post_wall_dodge_events(&self) -> &[PostWallDodgeEvent] {
        &self.current_frame_post_wall_dodge_events
    }

    pub fn flip_reset_followup_dodge_events(&self) -> &[FlipResetFollowupDodgeEvent] {
        &self.flip_reset_followup_dodge_events
    }

    pub fn current_frame_flip_reset_followup_dodge_events(&self) -> &[FlipResetFollowupDodgeEvent] {
        &self.current_frame_flip_reset_followup_dodge_events
    }

    pub fn into_events(
        self,
    ) -> (
        Vec<FlipResetCandidateEvent>,
        Vec<PostWallDodgeEvent>,
        Vec<FlipResetFollowupDodgeEvent>,
    ) {
        (
            self.flip_reset_events,
            self.post_wall_dodge_events,
            self.flip_reset_followup_dodge_events,
        )
    }

    fn build_flip_reset_event(
        &self,
        processor: &dyn ProcessorView,
        touch_event: &TouchEvent,
        frame_index: usize,
    ) -> Option<FlipResetCandidateEvent> {
        let player = touch_event.player.as_ref()?;
        let contact_gap = touch_event.closest_approach_distance?;
        let ball_rigid_body = processor.get_normalized_ball_rigid_body().ok()?;
        let player_rigid_body = processor.get_normalized_player_rigid_body(player).ok()?;
        let heuristic = flip_reset_candidate(&ball_rigid_body, &player_rigid_body, contact_gap)?;

        Some(FlipResetCandidateEvent {
            time: touch_event.time,
            frame: frame_index,
            player: player.clone(),
            player_position: touch_event
                .player_position
                .map(|position| vec_to_glam(&position).to_array())
                .or_else(|| Some(vec_to_glam(&player_rigid_body.location).to_array())),
            is_team_0: touch_event.team_is_team_0,
            confidence: heuristic.confidence,
            local_ball_position: glam_to_vec(&heuristic.local_ball_position),
            closest_approach_distance: contact_gap,
        })
    }

    fn build_flip_reset_followup_touch_candidate(
        &self,
        processor: &dyn ProcessorView,
        touch_event: &TouchEvent,
        frame_index: usize,
    ) -> Option<FlipResetCandidateEvent> {
        let player = touch_event.player.as_ref()?;
        let contact_gap = touch_event.closest_approach_distance?;
        let ball_rigid_body = processor.get_normalized_ball_rigid_body().ok()?;
        let player_rigid_body = processor.get_normalized_player_rigid_body(player).ok()?;
        let heuristic =
            flip_reset_followup_touch_candidate(&ball_rigid_body, &player_rigid_body, contact_gap)?;

        Some(FlipResetCandidateEvent {
            time: touch_event.time,
            frame: frame_index,
            player: player.clone(),
            player_position: touch_event
                .player_position
                .map(|position| vec_to_glam(&position).to_array())
                .or_else(|| Some(vec_to_glam(&player_rigid_body.location).to_array())),
            is_team_0: touch_event.team_is_team_0,
            confidence: heuristic.confidence,
            local_ball_position: glam_to_vec(&heuristic.local_ball_position),
            closest_approach_distance: contact_gap,
        })
    }

    fn build_flip_reset_proximity_event(
        &self,
        processor: &dyn ProcessorView,
        player: &PlayerId,
        time: f32,
        frame_index: usize,
    ) -> Option<FlipResetCandidateEvent> {
        let ball_rigid_body = processor.get_normalized_ball_rigid_body().ok()?;
        let player_rigid_body = processor.get_normalized_player_rigid_body(player).ok()?;
        let contact_gap = car_hitbox_ball_shape_contact_gap(
            &self.ball.unwrap_or_default(),
            vec_to_glam(&ball_rigid_body.location),
            &player_rigid_body,
            processor.get_player_car_hitbox(player),
        )?;
        let heuristic =
            flip_reset_proximity_candidate(&ball_rigid_body, &player_rigid_body, contact_gap)?;

        Some(FlipResetCandidateEvent {
            time,
            frame: frame_index,
            player: player.clone(),
            player_position: Some(vec_to_glam(&player_rigid_body.location).to_array()),
            is_team_0: processor.get_player_is_team_0(player).unwrap_or(false),
            confidence: heuristic.confidence,
            local_ball_position: glam_to_vec(&heuristic.local_ball_position),
            closest_approach_distance: contact_gap,
        })
    }

    fn update_flip_reset_events(
        &mut self,
        processor: &dyn ProcessorView,
        touch_state: &TouchState,
        current_time: f32,
        frame_index: usize,
    ) -> SubtrActorResult<()> {
        const PROXIMITY_EVENT_DEBOUNCE_SECONDS: f32 = 0.35;

        self.current_frame_flip_reset_events.clear();
        for touch_event in chronological_touch_events(&touch_state.touch_events) {
            let event = self.build_flip_reset_event(processor, touch_event, frame_index);
            let Some(event) = event else {
                continue;
            };
            self.current_frame_flip_reset_events.push(event.clone());
            self.flip_reset_events.push(event);
        }

        for player in processor.iter_player_ids_in_order() {
            let already_emitted_this_frame = self
                .current_frame_flip_reset_events
                .iter()
                .any(|event| &event.player == player);
            if already_emitted_this_frame {
                continue;
            }
            if self
                .recent_flip_reset_proximity_event_time
                .get(player)
                .map(|previous_time| {
                    current_time - previous_time < PROXIMITY_EVENT_DEBOUNCE_SECONDS
                })
                .unwrap_or(false)
            {
                continue;
            }
            let Some(event) =
                self.build_flip_reset_proximity_event(processor, player, current_time, frame_index)
            else {
                continue;
            };
            self.recent_flip_reset_proximity_event_time
                .insert(player.clone(), current_time);
            self.current_frame_flip_reset_events.push(event.clone());
            self.flip_reset_events.push(event);
        }
        Ok(())
    }

    fn update_dodge_rising_edges(&mut self, processor: &dyn ProcessorView) -> SubtrActorResult<()> {
        self.current_frame_dodge_rising_edges.clear();
        let player_ids: Vec<_> = processor.iter_player_ids_in_order().cloned().collect();

        for player_id in player_ids {
            let dodge_active = processor.get_dodge_active(&player_id).unwrap_or(0) % 2 == 1;
            let was_dodge_active = self
                .previous_dodge_active
                .insert(player_id.clone(), dodge_active)
                .unwrap_or(false);
            if dodge_active && !was_dodge_active {
                self.current_frame_dodge_rising_edges.push(player_id);
            }
        }

        Ok(())
    }

    fn wall_sequence_scale_factor(player_rigid_body: &boxcars::RigidBody) -> f32 {
        if player_rigid_body
            .location
            .x
            .abs()
            .max(player_rigid_body.location.y.abs())
            < 200.0
        {
            100.0
        } else {
            1.0
        }
    }

    fn player_is_grounded_for_wall_sequence(
        arena: &ArenaGeometry,
        player_rigid_body: &boxcars::RigidBody,
    ) -> bool {
        let scale_factor = Self::wall_sequence_scale_factor(player_rigid_body);
        let location = &player_rigid_body.location;
        let position = glam::Vec3::new(
            location.x * scale_factor,
            location.y * scale_factor,
            location.z * scale_factor,
        );
        arena.height_above_floor(position) <= 80.0
    }

    fn player_is_touching_wall(
        arena: &ArenaGeometry,
        player_rigid_body: &boxcars::RigidBody,
    ) -> bool {
        let scale_factor = Self::wall_sequence_scale_factor(player_rigid_body);
        let location = &player_rigid_body.location;
        let x = location.x.abs() * scale_factor;
        let y = location.y.abs() * scale_factor;
        let z = location.z * scale_factor;
        let position = glam::Vec3::new(x, y, z);
        arena.height_above_floor(position) >= WALL_SEQUENCE_MIN_WALL_Z
            && (x >= arena.side_wall_x - WALL_SEQUENCE_SIDE_WALL_MARGIN
                || y >= arena.back_wall_y - WALL_SEQUENCE_BACK_WALL_MARGIN
                || arena.is_in_corner_wall_band(position))
    }

    fn update_post_wall_dodge_events(
        &mut self,
        processor: &dyn ProcessorView,
        frame: &boxcars::Frame,
        frame_index: usize,
    ) -> SubtrActorResult<()> {
        const MIN_DELAY_AFTER_WALL_SECONDS: f32 = 0.20;
        const MAX_DELAY_AFTER_WALL_SECONDS: f32 = 1.10;

        self.current_frame_post_wall_dodge_events.clear();
        let arena = *self.arena.get_or_insert_with(|| {
            processor
                .get_replay_meta()
                .map(|meta| ArenaGeometry::from_replay_meta(&meta))
                .unwrap_or_default()
        });
        let current_time = frame.time;
        let player_ids: Vec<_> = processor.iter_player_ids_in_order().cloned().collect();

        for player_id in &player_ids {
            let Ok(player_rigid_body) = processor.get_normalized_player_rigid_body(player_id)
            else {
                self.previous_dodge_active.remove(player_id);
                continue;
            };

            let is_grounded =
                Self::player_is_grounded_for_wall_sequence(&arena, &player_rigid_body);
            if is_grounded {
                self.recent_wall_contact_time.remove(player_id);
            } else if Self::player_is_touching_wall(&arena, &player_rigid_body) {
                self.recent_wall_contact_time
                    .insert(player_id.clone(), current_time);
            }
        }

        for player_id in &self.current_frame_dodge_rising_edges {
            let Ok(player_rigid_body) = processor.get_normalized_player_rigid_body(player_id)
            else {
                continue;
            };
            let is_grounded =
                Self::player_is_grounded_for_wall_sequence(&arena, &player_rigid_body);
            if is_grounded {
                continue;
            }

            let Some(wall_contact_time) = self.recent_wall_contact_time.get(player_id).copied()
            else {
                continue;
            };
            let time_since_wall_contact = current_time - wall_contact_time;
            if !(MIN_DELAY_AFTER_WALL_SECONDS..=MAX_DELAY_AFTER_WALL_SECONDS)
                .contains(&time_since_wall_contact)
            {
                continue;
            }
            if Self::player_is_touching_wall(&arena, &player_rigid_body) {
                continue;
            }

            let event = PostWallDodgeEvent {
                time: current_time,
                frame: frame_index,
                player: player_id.clone(),
                player_position: Some(vec_to_glam(&player_rigid_body.location).to_array()),
                is_team_0: processor.get_player_is_team_0(player_id).unwrap_or(false),
                wall_contact_time,
                time_since_wall_contact,
            };
            self.current_frame_post_wall_dodge_events
                .push(event.clone());
            self.post_wall_dodge_events.push(event);
        }

        Ok(())
    }

    fn update_flip_reset_followup_dodge_events(
        &mut self,
        processor: &dyn ProcessorView,
        frame: &boxcars::Frame,
        frame_index: usize,
        touch_state: &TouchState,
    ) -> SubtrActorResult<()> {
        const MIN_DELAY_AFTER_CANDIDATE_TOUCH_SECONDS: f32 = 0.05;
        const MAX_DELAY_AFTER_CANDIDATE_TOUCH_SECONDS: f32 = 1.75;

        self.current_frame_flip_reset_followup_dodge_events.clear();
        let arena = *self.arena.get_or_insert_with(|| {
            processor
                .get_replay_meta()
                .map(|meta| ArenaGeometry::from_replay_meta(&meta))
                .unwrap_or_default()
        });
        let current_time = frame.time;
        let player_ids: Vec<_> = processor.iter_player_ids_in_order().cloned().collect();

        for player_id in &player_ids {
            let Ok(player_rigid_body) = processor.get_normalized_player_rigid_body(player_id)
            else {
                self.recent_flip_reset_candidates.remove(player_id);
                continue;
            };
            if Self::player_is_grounded_for_wall_sequence(&arena, &player_rigid_body) {
                self.recent_flip_reset_candidates.remove(player_id);
            }
        }

        for touch_event in sequential_touch_events(&touch_state.touch_events) {
            let event =
                self.build_flip_reset_followup_touch_candidate(processor, touch_event, frame_index);
            let Some(event) = event else {
                continue;
            };
            self.recent_flip_reset_candidates
                .insert(event.player.clone(), event.clone());
        }

        for player_id in &self.current_frame_dodge_rising_edges {
            let Ok(player_rigid_body) = processor.get_normalized_player_rigid_body(player_id)
            else {
                continue;
            };
            if Self::player_is_grounded_for_wall_sequence(&arena, &player_rigid_body) {
                continue;
            }

            let Some(candidate_event) = self.recent_flip_reset_candidates.get(player_id).cloned()
            else {
                continue;
            };
            let time_since_candidate_touch = current_time - candidate_event.time;
            if !(MIN_DELAY_AFTER_CANDIDATE_TOUCH_SECONDS..=MAX_DELAY_AFTER_CANDIDATE_TOUCH_SECONDS)
                .contains(&time_since_candidate_touch)
            {
                continue;
            }

            let event = FlipResetFollowupDodgeEvent {
                time: current_time,
                frame: frame_index,
                player: player_id.clone(),
                player_position: Some(vec_to_glam(&player_rigid_body.location).to_array()),
                is_team_0: processor.get_player_is_team_0(player_id).unwrap_or(false),
                candidate_touch_time: candidate_event.time,
                time_since_candidate_touch,
                candidate_touch_confidence: candidate_event.confidence,
            };
            self.current_frame_flip_reset_followup_dodge_events
                .push(event.clone());
            self.flip_reset_followup_dodge_events.push(event);
            self.recent_flip_reset_candidates.remove(player_id);
        }

        Ok(())
    }
}

impl Collector for FlipResetTracker {
    fn process_frame(
        &mut self,
        processor: &dyn ProcessorView,
        frame: &boxcars::Frame,
        frame_number: usize,
        _current_time: f32,
    ) -> SubtrActorResult<TimeAdvance> {
        self.on_frame(processor, frame, frame_number)?;
        Ok(TimeAdvance::NextFrame)
    }
}

#[cfg(test)]
#[path = "flip_reset_tests.rs"]
mod tests;
