use super::*;

/// Read-only processor surface consumed by collectors and stat calculators.
///
/// `ReplayProcessor` still owns replay traversal and actor-state mutation, but
/// collectors should depend on this trait so the same collection pipeline can
/// later be driven by non-replay state sources.
pub trait ProcessorView {
    fn get_replay_meta(&self) -> SubtrActorResult<ReplayMeta>;
    fn get_replay_game_type_details(&self) -> ReplayGameTypeDetails {
        self.get_replay_meta()
            .map(|meta| meta.game_type)
            .unwrap_or_default()
    }
    fn player_count(&self) -> usize;
    fn iter_player_ids_in_order(&self) -> Box<dyn Iterator<Item = &PlayerId> + '_>;
    fn current_in_game_team_player_counts(&self) -> [usize; 2];

    fn get_seconds_remaining(&self) -> SubtrActorResult<i32>;
    fn get_replicated_state_name(&self) -> SubtrActorResult<i32>;
    /// Canonical `GAME_STATE_*` code for the current game state, if any.
    ///
    /// The default passes [`Self::get_replicated_state_name`] through, which is
    /// only correct for views that already carry canonical codes. Views backed
    /// by replay name-table indices must override it.
    fn get_game_state(&self) -> Option<i32> {
        self.get_replicated_state_name().ok()
    }
    fn get_replicated_game_state_time_remaining(&self) -> SubtrActorResult<i32>;
    fn get_ball_has_been_hit(&self) -> SubtrActorResult<bool>;
    fn get_ignore_ball_syncing(&self) -> SubtrActorResult<bool>;
    fn get_team_scores(&self) -> SubtrActorResult<(i32, i32)>;
    fn get_ball_hit_team_num(&self) -> SubtrActorResult<u8>;
    fn get_scored_on_team_num(&self) -> SubtrActorResult<u8>;

    fn get_normalized_ball_rigid_body(&self) -> SubtrActorResult<boxcars::RigidBody>;
    fn get_velocity_applied_ball_rigid_body(
        &self,
        target_time: f32,
    ) -> SubtrActorResult<boxcars::RigidBody>;
    fn get_interpolated_ball_rigid_body(
        &self,
        target_time: f32,
        close_enough_to_frame_time: f32,
    ) -> SubtrActorResult<boxcars::RigidBody>;

    fn get_normalized_player_rigid_body(
        &self,
        player_id: &PlayerId,
    ) -> SubtrActorResult<boxcars::RigidBody>;
    fn get_velocity_applied_player_rigid_body(
        &self,
        player_id: &PlayerId,
        target_time: f32,
    ) -> SubtrActorResult<boxcars::RigidBody>;
    fn get_interpolated_player_rigid_body(
        &self,
        player_id: &PlayerId,
        target_time: f32,
        close_enough_to_frame_time: f32,
    ) -> SubtrActorResult<boxcars::RigidBody>;

    fn get_player_name(&self, player_id: &PlayerId) -> SubtrActorResult<String>;
    fn get_player_car_hitbox(&self, player_id: &PlayerId) -> CarHitbox;
    fn get_player_team_key(&self, player_id: &PlayerId) -> SubtrActorResult<String>;
    fn get_player_is_team_0(&self, player_id: &PlayerId) -> SubtrActorResult<bool>;
    fn get_player_id_from_car_id(&self, actor_id: &boxcars::ActorId) -> SubtrActorResult<PlayerId>;
    fn get_player_boost_level(&self, player_id: &PlayerId) -> SubtrActorResult<f32>;
    fn get_player_last_boost_level(&self, player_id: &PlayerId) -> SubtrActorResult<f32>;
    fn get_player_boost_percentage(&self, player_id: &PlayerId) -> SubtrActorResult<f32>;
    fn get_boost_active(&self, player_id: &PlayerId) -> SubtrActorResult<u8>;
    fn get_jump_active(&self, player_id: &PlayerId) -> SubtrActorResult<u8>;
    fn get_double_jump_active(&self, player_id: &PlayerId) -> SubtrActorResult<u8>;
    fn get_dodge_active(&self, player_id: &PlayerId) -> SubtrActorResult<u8>;
    fn get_powerslide_active(&self, player_id: &PlayerId) -> SubtrActorResult<bool>;
    fn get_throttle(&self, player_id: &PlayerId) -> SubtrActorResult<u8>;
    fn get_steer(&self, player_id: &PlayerId) -> SubtrActorResult<u8>;
    fn get_dodge_impulse(&self, player_id: &PlayerId) -> SubtrActorResult<(f32, f32, f32)>;
    fn get_dodge_torque(&self, player_id: &PlayerId) -> SubtrActorResult<(f32, f32, f32)>;
    fn get_camera_pitch(&self, player_id: &PlayerId) -> SubtrActorResult<u8>;
    fn get_camera_yaw(&self, player_id: &PlayerId) -> SubtrActorResult<u8>;
    fn get_player_match_assists(&self, player_id: &PlayerId) -> SubtrActorResult<i32>;
    fn get_player_match_goals(&self, player_id: &PlayerId) -> SubtrActorResult<i32>;
    fn get_player_match_saves(&self, player_id: &PlayerId) -> SubtrActorResult<i32>;
    fn get_player_match_score(&self, player_id: &PlayerId) -> SubtrActorResult<i32>;
    fn get_player_match_shots(&self, player_id: &PlayerId) -> SubtrActorResult<i32>;

    fn get_active_demos(&self) -> SubtrActorResult<Vec<DemolishAttribute>>;
    fn demolishes(&self) -> &[DemolishInfo];
    fn boost_pad_events(&self) -> &[BoostPadEvent];
    fn touch_events(&self) -> &[TouchEvent];
    fn dodge_refreshed_events(&self) -> &[DodgeRefreshedEvent];
    fn dodge_refreshed_counter_available(&self) -> bool;
    /// Whether a car's dodge-active flag can reach the input after the ball
    /// contact it powered. Replays replicate the dodge component's active byte
    /// up to ~0.25s late; sources that sample it directly each tick do not.
    fn dodge_active_lags_contact(&self) -> bool {
        true
    }
    fn player_camera_events(&self) -> &[(PlayerId, PlayerCameraStateChange)];
    fn player_stat_events(&self) -> &[PlayerStatEvent];
    fn goal_events(&self) -> &[GoalEvent];
    fn current_frame_active_demo_events(&self) -> &[DemoEventSample] {
        &[]
    }
    fn current_frame_demolish_events(&self) -> &[DemolishInfo] {
        &[]
    }
    fn current_frame_boost_pad_events(&self) -> &[BoostPadEvent];
    /// Named contacts directly reported by the game during the sample.
    fn reported_ball_contacts(&self, _since: f32, _through: f32) -> Vec<(PlayerId, f32)> {
        Vec::new()
    }

    /// A named kickoff award or the first timestamped ball-hit callback in this sample.
    fn kickoff_touch_credit(&self, _since: f32) -> Option<KickoffTouchCredit> {
        None
    }
    fn current_frame_touch_events(&self) -> &[TouchEvent];
    fn current_frame_dodge_refreshed_events(&self) -> &[DodgeRefreshedEvent];
    fn current_frame_player_stat_events(&self) -> &[PlayerStatEvent];
    fn current_frame_goal_events(&self) -> &[GoalEvent];

    /// Builds [`GameplayState`] for the current frame.
    ///
    /// Default implementation delegates to the individual getter methods.
    fn build_gameplay_state(&self) -> crate::stats::calculators::GameplayState {
        let team_scores = self.get_team_scores().ok();
        let possession_team_is_team_0 =
            self.get_ball_hit_team_num()
                .ok()
                .and_then(|team_num| match team_num {
                    0 => Some(true),
                    1 => Some(false),
                    _ => None,
                });
        let scored_on_team_is_team_0 =
            self.get_scored_on_team_num()
                .ok()
                .and_then(|team_num| match team_num {
                    0 => Some(true),
                    1 => Some(false),
                    _ => None,
                });
        crate::stats::calculators::GameplayState {
            game_state: self.get_game_state(),
            ball_has_been_hit: self.get_ball_has_been_hit().ok(),
            kickoff_countdown_time: self.get_replicated_game_state_time_remaining().ok(),
            team_zero_score: team_scores.map(|scores| scores.0),
            team_one_score: team_scores.map(|scores| scores.1),
            possession_team_is_team_0,
            scored_on_team_is_team_0,
            current_in_game_team_player_counts: self.current_in_game_team_player_counts(),
        }
    }

    /// Builds [`PlayerFrameState`] and [`PlayerControlState`] for the current frame.
    ///
    /// Default implementation delegates to the individual per-player getter methods.
    fn build_player_frame_and_control_states(
        &self,
        current_time: f32,
    ) -> (
        crate::stats::calculators::PlayerFrameState,
        crate::stats::calculators::PlayerControlState,
    ) {
        let mut players = Vec::new();
        let mut controls = HashMap::default();
        for player_id in self.iter_player_ids_in_order() {
            let dodge_active = self.get_dodge_active(player_id).unwrap_or(0) % 2 == 1;
            controls.insert(
                player_id.clone(),
                crate::stats::calculators::PlayerControlSample {
                    double_jump_active: self.get_double_jump_active(player_id).unwrap_or(0) % 2
                        == 1,
                    dodge_active,
                },
            );
            let Ok(is_team_0) = self.get_player_is_team_0(player_id) else {
                continue;
            };
            players.push(crate::stats::calculators::PlayerSample {
                player_id: player_id.clone(),
                is_team_0,
                hitbox: self.get_player_car_hitbox(player_id),
                rigid_body: self
                    .get_interpolated_player_rigid_body(player_id, current_time, 0.0)
                    .ok()
                    .filter(|rigid_body| !rigid_body.sleeping),
                boost_amount: self.get_player_boost_level(player_id).ok(),
                last_boost_amount: self.get_player_last_boost_level(player_id).ok(),
                boost_active: self.get_boost_active(player_id).unwrap_or(0) % 2 == 1,
                dodge_active,
                dodge_torque: self
                    .get_dodge_torque(player_id)
                    .ok()
                    .map(|(x, y, z)| glam::Vec3::new(x, y, z)),
                powerslide_active: self.get_powerslide_active(player_id).unwrap_or(false),
                match_goals: self.get_player_match_goals(player_id).ok(),
                match_assists: self.get_player_match_assists(player_id).ok(),
                match_saves: self.get_player_match_saves(player_id).ok(),
                match_shots: self.get_player_match_shots(player_id).ok(),
                match_score: self.get_player_match_score(player_id).ok(),
            });
        }
        (
            crate::stats::calculators::PlayerFrameState { players },
            crate::stats::calculators::PlayerControlState { players: controls },
        )
    }
}

impl ProcessorView for ReplayProcessor<'_> {
    fn get_replay_meta(&self) -> SubtrActorResult<ReplayMeta> {
        ReplayProcessor::get_replay_meta(self)
    }

    fn get_replay_game_type_details(&self) -> ReplayGameTypeDetails {
        ReplayProcessor::get_replay_game_type_details(self)
    }

    fn player_count(&self) -> usize {
        ReplayProcessor::player_count(self)
    }

    fn iter_player_ids_in_order(&self) -> Box<dyn Iterator<Item = &PlayerId> + '_> {
        Box::new(ReplayProcessor::iter_player_ids_in_order(self))
    }

    fn current_in_game_team_player_counts(&self) -> [usize; 2] {
        ReplayProcessor::current_in_game_team_player_counts(self)
    }

    fn get_seconds_remaining(&self) -> SubtrActorResult<i32> {
        ReplayProcessor::get_seconds_remaining(self)
    }

    fn get_replicated_state_name(&self) -> SubtrActorResult<i32> {
        ReplayProcessor::get_replicated_state_name(self)
    }

    fn get_game_state(&self) -> Option<i32> {
        ReplayProcessor::get_game_state(self)
    }

    fn get_replicated_game_state_time_remaining(&self) -> SubtrActorResult<i32> {
        ReplayProcessor::get_replicated_game_state_time_remaining(self)
    }

    fn get_ball_has_been_hit(&self) -> SubtrActorResult<bool> {
        ReplayProcessor::get_ball_has_been_hit(self)
    }

    fn get_ignore_ball_syncing(&self) -> SubtrActorResult<bool> {
        ReplayProcessor::get_ignore_ball_syncing(self)
    }

    fn get_team_scores(&self) -> SubtrActorResult<(i32, i32)> {
        ReplayProcessor::get_team_scores(self)
    }

    fn get_ball_hit_team_num(&self) -> SubtrActorResult<u8> {
        ReplayProcessor::get_ball_hit_team_num(self)
    }

    fn get_scored_on_team_num(&self) -> SubtrActorResult<u8> {
        ReplayProcessor::get_scored_on_team_num(self)
    }

    fn get_normalized_ball_rigid_body(&self) -> SubtrActorResult<boxcars::RigidBody> {
        ReplayProcessor::get_normalized_ball_rigid_body(self)
    }

    fn get_velocity_applied_ball_rigid_body(
        &self,
        target_time: f32,
    ) -> SubtrActorResult<boxcars::RigidBody> {
        ReplayProcessor::get_velocity_applied_ball_rigid_body(self, target_time)
    }

    fn get_interpolated_ball_rigid_body(
        &self,
        target_time: f32,
        close_enough_to_frame_time: f32,
    ) -> SubtrActorResult<boxcars::RigidBody> {
        ReplayProcessor::get_interpolated_ball_rigid_body(
            self,
            target_time,
            close_enough_to_frame_time,
        )
    }

    fn get_normalized_player_rigid_body(
        &self,
        player_id: &PlayerId,
    ) -> SubtrActorResult<boxcars::RigidBody> {
        ReplayProcessor::get_normalized_player_rigid_body(self, player_id)
    }

    fn get_velocity_applied_player_rigid_body(
        &self,
        player_id: &PlayerId,
        target_time: f32,
    ) -> SubtrActorResult<boxcars::RigidBody> {
        ReplayProcessor::get_velocity_applied_player_rigid_body(self, player_id, target_time)
    }

    fn get_interpolated_player_rigid_body(
        &self,
        player_id: &PlayerId,
        target_time: f32,
        close_enough_to_frame_time: f32,
    ) -> SubtrActorResult<boxcars::RigidBody> {
        ReplayProcessor::get_interpolated_player_rigid_body(
            self,
            player_id,
            target_time,
            close_enough_to_frame_time,
        )
    }

    fn get_player_name(&self, player_id: &PlayerId) -> SubtrActorResult<String> {
        ReplayProcessor::get_player_name(self, player_id)
    }

    fn get_player_car_hitbox(&self, player_id: &PlayerId) -> CarHitbox {
        ReplayProcessor::get_player_car_hitbox(self, player_id)
    }

    fn get_player_team_key(&self, player_id: &PlayerId) -> SubtrActorResult<String> {
        ReplayProcessor::get_player_team_key(self, player_id)
    }

    fn get_player_is_team_0(&self, player_id: &PlayerId) -> SubtrActorResult<bool> {
        ReplayProcessor::get_player_is_team_0(self, player_id)
    }

    fn get_player_id_from_car_id(&self, actor_id: &boxcars::ActorId) -> SubtrActorResult<PlayerId> {
        ReplayProcessor::get_player_id_from_car_id(self, actor_id)
    }

    fn get_player_boost_level(&self, player_id: &PlayerId) -> SubtrActorResult<f32> {
        ReplayProcessor::get_player_boost_level(self, player_id)
    }

    fn get_player_last_boost_level(&self, player_id: &PlayerId) -> SubtrActorResult<f32> {
        ReplayProcessor::get_player_last_boost_level(self, player_id)
    }

    fn get_player_boost_percentage(&self, player_id: &PlayerId) -> SubtrActorResult<f32> {
        ReplayProcessor::get_player_boost_percentage(self, player_id)
    }

    fn get_boost_active(&self, player_id: &PlayerId) -> SubtrActorResult<u8> {
        ReplayProcessor::get_boost_active(self, player_id)
    }

    fn get_jump_active(&self, player_id: &PlayerId) -> SubtrActorResult<u8> {
        ReplayProcessor::get_jump_active(self, player_id)
    }

    fn get_double_jump_active(&self, player_id: &PlayerId) -> SubtrActorResult<u8> {
        ReplayProcessor::get_double_jump_active(self, player_id)
    }

    fn get_dodge_active(&self, player_id: &PlayerId) -> SubtrActorResult<u8> {
        ReplayProcessor::get_dodge_active(self, player_id)
    }

    fn get_powerslide_active(&self, player_id: &PlayerId) -> SubtrActorResult<bool> {
        ReplayProcessor::get_powerslide_active(self, player_id)
    }

    fn get_throttle(&self, player_id: &PlayerId) -> SubtrActorResult<u8> {
        ReplayProcessor::get_throttle(self, player_id)
    }

    fn get_steer(&self, player_id: &PlayerId) -> SubtrActorResult<u8> {
        ReplayProcessor::get_steer(self, player_id)
    }

    fn get_dodge_impulse(&self, player_id: &PlayerId) -> SubtrActorResult<(f32, f32, f32)> {
        ReplayProcessor::get_dodge_impulse(self, player_id)
    }

    fn get_dodge_torque(&self, player_id: &PlayerId) -> SubtrActorResult<(f32, f32, f32)> {
        ReplayProcessor::get_dodge_torque(self, player_id)
    }

    fn get_camera_pitch(&self, player_id: &PlayerId) -> SubtrActorResult<u8> {
        ReplayProcessor::get_camera_pitch(self, player_id)
    }

    fn get_camera_yaw(&self, player_id: &PlayerId) -> SubtrActorResult<u8> {
        ReplayProcessor::get_camera_yaw(self, player_id)
    }

    fn get_player_match_assists(&self, player_id: &PlayerId) -> SubtrActorResult<i32> {
        ReplayProcessor::get_player_match_assists(self, player_id)
    }

    fn get_player_match_goals(&self, player_id: &PlayerId) -> SubtrActorResult<i32> {
        ReplayProcessor::get_player_match_goals(self, player_id)
    }

    fn get_player_match_saves(&self, player_id: &PlayerId) -> SubtrActorResult<i32> {
        ReplayProcessor::get_player_match_saves(self, player_id)
    }

    fn get_player_match_score(&self, player_id: &PlayerId) -> SubtrActorResult<i32> {
        ReplayProcessor::get_player_match_score(self, player_id)
    }

    fn get_player_match_shots(&self, player_id: &PlayerId) -> SubtrActorResult<i32> {
        ReplayProcessor::get_player_match_shots(self, player_id)
    }

    fn get_active_demos(&self) -> SubtrActorResult<Vec<DemolishAttribute>> {
        // The attacker car keeps its demolish attribute after the victim
        // respawns; a victim already driving a new car is no longer demolished.
        Ok(ReplayProcessor::get_active_demos(self)?
            .filter(|demo| !self.demolish_victim_respawned(demo))
            .collect())
    }

    fn demolishes(&self) -> &[DemolishInfo] {
        &self.demolishes
    }

    fn boost_pad_events(&self) -> &[BoostPadEvent] {
        &self.boost_pad_events
    }

    fn touch_events(&self) -> &[TouchEvent] {
        &self.touch_events
    }

    fn dodge_refreshed_events(&self) -> &[DodgeRefreshedEvent] {
        &self.dodge_refreshed_events
    }

    fn dodge_refreshed_counter_available(&self) -> bool {
        self.cached_object_ids.dodges_refreshed_counter.is_some()
    }

    fn player_camera_events(&self) -> &[(PlayerId, PlayerCameraStateChange)] {
        &self.player_camera_events
    }

    fn player_stat_events(&self) -> &[PlayerStatEvent] {
        &self.player_stat_events
    }

    fn goal_events(&self) -> &[GoalEvent] {
        &self.goal_events
    }

    fn current_frame_demolish_events(&self) -> &[DemolishInfo] {
        ReplayProcessor::current_frame_demolish_events(self)
    }

    fn current_frame_boost_pad_events(&self) -> &[BoostPadEvent] {
        ReplayProcessor::current_frame_boost_pad_events(self)
    }

    fn reported_ball_contacts(&self, since: f32, through: f32) -> Vec<(PlayerId, f32)> {
        let start = self
            .reported_ball_contacts
            .partition_point(|(_, time)| *time < since);
        self.reported_ball_contacts[start..]
            .iter()
            .take_while(|(_, time)| *time <= through)
            .cloned()
            .collect()
    }

    fn kickoff_touch_credit(&self, since: f32) -> Option<KickoffTouchCredit> {
        self.last_first_touch_award
            .as_ref()
            .filter(|credit| credit.time >= since)
            .cloned()
    }

    fn current_frame_touch_events(&self) -> &[TouchEvent] {
        ReplayProcessor::current_frame_touch_events(self)
    }

    fn current_frame_dodge_refreshed_events(&self) -> &[DodgeRefreshedEvent] {
        ReplayProcessor::current_frame_dodge_refreshed_events(self)
    }

    fn current_frame_player_stat_events(&self) -> &[PlayerStatEvent] {
        ReplayProcessor::current_frame_player_stat_events(self)
    }

    fn current_frame_goal_events(&self) -> &[GoalEvent] {
        ReplayProcessor::current_frame_goal_events(self)
    }

    fn build_gameplay_state(&self) -> crate::stats::calculators::GameplayState {
        ReplayProcessor::build_gameplay_state(self)
    }

    fn build_player_frame_and_control_states(
        &self,
        current_time: f32,
    ) -> (
        crate::stats::calculators::PlayerFrameState,
        crate::stats::calculators::PlayerControlState,
    ) {
        ReplayProcessor::build_player_frame_and_control_states(self, current_time)
    }
}
