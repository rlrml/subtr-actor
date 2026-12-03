use super::*;

/// A ball rebound off the opponent backboard attributed to the player who sent it there.
#[derive(Debug, Clone, PartialEq, Serialize, ts_rs::TS)]
#[ts(export)]
pub struct BackboardBounceEvent {
    pub time: f32,
    pub frame: usize,
    #[ts(as = "crate::interop::ts_bindings::RemoteIdTs")]
    pub player: PlayerId,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub player_position: Option<[f32; 3]>,
    pub is_team_0: bool,
}

#[cfg(test)]
#[path = "backboard_bounce_tests.rs"]
mod tests;

/// Per-frame tracking state for backboard bounces.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct BackboardBounceState {
    pub bounce_events: Vec<BackboardBounceEvent>,
    pub last_bounce_event: Option<BackboardBounceEvent>,
}

/// A rebound can take more than one physics tick, so at the game's 120 Hz the
/// sample just before the rebound may already be mid-contact with its goalward
/// speed mostly gone. The approach is read from any sample this recent (since
/// the last bounce), not only the previous one.
const BACKBOARD_CONTACT_WINDOW_SECONDS: f32 = 0.05;

/// A ball pinched between a car and the board reverses several times within a
/// few ticks; that is one bounce for the player, not one per reversal.
const BACKBOARD_REPEAT_BOUNCE_COOLDOWN_SECONDS: f32 = 0.2;

/// Detects backboard bounces and attributes them to the player who sent the ball.
#[derive(Default)]
pub struct BackboardBounceCalculator {
    arena: ArenaGeometry,
    previous_ball_velocity: Option<glam::Vec3>,
    /// `(time, velocity)` ball samples since the last bounce, within
    /// [`BACKBOARD_CONTACT_WINDOW_SECONDS`].
    recent_ball_velocities: VecDeque<(f32, glam::Vec3)>,
    last_touch: Option<TouchEvent>,
    last_bounce_event: Option<BackboardBounceEvent>,
    last_pinch_contact_time: f32,
}

impl BackboardBounceCalculator {
    pub fn set_arena_geometry(&mut self, arena: ArenaGeometry) {
        self.arena = arena;
    }

    pub fn new() -> Self {
        Self::default()
    }

    fn detect_bounce(
        &self,
        frame: &FrameInfo,
        ball: Option<&BallSample>,
        touch_state: &TouchState,
    ) -> Option<BackboardBounceEvent> {
        const BACKBOARD_MIN_BALL_Z: f32 = 500.0;
        const BACKBOARD_MAX_DISTANCE: f32 = 420.0;
        const BACKBOARD_MIN_APPROACH_SPEED_Y: f32 = 350.0;
        const BACKBOARD_MIN_REBOUND_SPEED_Y: f32 = 250.0;
        const BACKBOARD_TOUCH_ATTRIBUTION_MAX_SECONDS: f32 = 2.5;

        let last_touch = self.last_touch.as_ref()?;
        let player = last_touch.player.clone()?;
        let current_ball = ball?;
        let previous_ball_velocity = self.previous_ball_velocity?;

        if (frame.time - last_touch.time).max(0.0) > BACKBOARD_TOUCH_ATTRIBUTION_MAX_SECONDS {
            return None;
        }

        // Another player's contact on this frame explains the rebound.
        if touch_state
            .touch_events
            .iter()
            .any(|touch| touch.player.as_ref() != Some(&player))
        {
            return None;
        }

        if self.last_bounce_event.as_ref().is_some_and(|bounce| {
            bounce.player == player
                && (frame.time - self.last_pinch_contact_time).abs()
                    < BACKBOARD_REPEAT_BOUNCE_COOLDOWN_SECONDS
        }) {
            return None;
        }

        let ball_position = current_ball.position();
        // The whole opponent back wall counts; a rebound off a corner wall does not.
        if ball_position.z < BACKBOARD_MIN_BALL_Z
            || self.arena.nearest_wall(ball_position).0 != ArenaWall::Back
        {
            return None;
        }

        let normalized_position_y = normalized_y(last_touch.team_is_team_0, ball_position);
        if normalized_position_y < self.arena.back_wall_y - BACKBOARD_MAX_DISTANCE {
            return None;
        }

        let normalized_velocity_y = |velocity: glam::Vec3| {
            if last_touch.team_is_team_0 {
                velocity.y
            } else {
                -velocity.y
            }
        };
        let approach_normalized_velocity_y = self
            .recent_ball_velocities
            .iter()
            .filter(|(time, _)| frame.time - time <= BACKBOARD_CONTACT_WINDOW_SECONDS)
            .map(|(_, velocity)| normalized_velocity_y(*velocity))
            .fold(normalized_velocity_y(previous_ball_velocity), f32::max);
        let current_normalized_velocity_y = normalized_velocity_y(current_ball.velocity());

        if approach_normalized_velocity_y < BACKBOARD_MIN_APPROACH_SPEED_Y {
            return None;
        }

        let has_rebound_velocity = current_normalized_velocity_y <= -BACKBOARD_MIN_REBOUND_SPEED_Y;
        let has_simultaneous_same_player_touch =
            touch_state.primary_touch_event().is_some_and(|touch| {
                touch.team_is_team_0 == last_touch.team_is_team_0
                    && touch.player.as_ref() == Some(&player)
                    && normalized_position_y >= self.arena.back_wall_contact_y()
                    && (touch.frame > last_touch.frame
                        || (touch.frame == last_touch.frame && touch.time > last_touch.time))
            });
        if !has_rebound_velocity && !has_simultaneous_same_player_touch {
            return None;
        }

        Some(BackboardBounceEvent {
            time: frame.time,
            frame: frame.frame_number,
            player,
            player_position: last_touch
                .player_position
                .map(|position| vec_to_glam(&position).to_array()),
            is_team_0: last_touch.team_is_team_0,
        })
    }

    pub fn update(
        &mut self,
        frame: &FrameInfo,
        ball: &BallFrameState,
        players: &PlayerFrameState,
        touch_state: &TouchState,
        live_play_state: &LivePlayState,
    ) -> BackboardBounceState {
        if !live_play_state.is_live_play {
            self.previous_ball_velocity = ball.velocity();
            self.recent_ball_velocities.clear();
            self.last_touch = None;
            self.last_bounce_event = None;
            return BackboardBounceState::default();
        }

        if self
            .last_touch
            .as_ref()
            .and_then(|touch| touch.player.as_ref())
            .and_then(|player_id| players.player(player_id))
            .is_some_and(|player| player_sample_is_touching_surface(&self.arena, player))
        {
            self.last_touch = None;
        }

        let bounce_events: Vec<_> = self
            .detect_bounce(frame, ball.sample(), touch_state)
            .into_iter()
            .collect();
        if let Some(last_bounce_event) = bounce_events.last() {
            self.last_pinch_contact_time = frame.time;
            self.last_bounce_event = Some(last_bounce_event.clone());
            self.recent_ball_velocities.clear();
        } else if let (Some(bounce), Some(position)) =
            (self.last_bounce_event.as_ref(), ball.position())
            && frame.time - self.last_pinch_contact_time < BACKBOARD_REPEAT_BOUNCE_COOLDOWN_SECONDS
            && normalized_y(bounce.is_team_0, position) >= self.arena.back_wall_contact_y()
            && self.arena.nearest_wall(position).0 == ArenaWall::Back
            && let Some(player) = players.player(&bounce.player)
            && let Some(body) = &player.rigid_body
            && car_hitbox_ball_contact_gap(position, body, player.hitbox).is_some_and(|gap| {
                gap <= TouchCandidateScoring::DEFAULT.relaxed_contact_gap_threshold
            })
        {
            // Sparse samples can miss every velocity reversal inside a continuing pinch.
            self.last_pinch_contact_time = frame.time;
        }

        if !touch_state.touch_events.is_empty() {
            self.last_touch = touch_state.primary_touch_event().cloned();
        }
        self.previous_ball_velocity = ball.velocity();
        if let Some(velocity) = self.previous_ball_velocity {
            self.recent_ball_velocities
                .push_back((frame.time, velocity));
        }
        while self
            .recent_ball_velocities
            .front()
            .is_some_and(|(time, _)| frame.time - time > BACKBOARD_CONTACT_WINDOW_SECONDS)
        {
            self.recent_ball_velocities.pop_front();
        }

        BackboardBounceState {
            bounce_events,
            last_bounce_event: self.last_bounce_event.clone(),
        }
    }
}
