use std::collections::VecDeque;

use super::*;

const ONE_TIMER_MIN_BALL_SPEED: f32 = 1000.0;
const ONE_TIMER_MIN_GOAL_ALIGNMENT_COSINE: f32 = 0.65;
/// The post-touch trajectory must cross the opponent goal mouth within this many
/// seconds for the touch to read as a one-timer (i.e. it must actually be on
/// net, not merely aimed in the goal's general direction).
const ONE_TIMER_MAX_TIME_TO_GOAL_SECONDS: f32 = 4.0;
/// The receiver's impulse can land a few ticks after the frame its touch is
/// reported on (and replay touch frames can precede it by a sample), so the
/// shot gates read the ball sample that follows the largest velocity change
/// from the touch frame through this long after it.
pub(crate) const ONE_TIMER_IMPULSE_WINDOW_SECONDS: f32 = 0.05;
/// A spread contact keeps pushing the ball the same way (consecutive steps of
/// one strike align at cosine ~1.0), while a separate contact such as a block
/// turns it (cosine ~0 or below).
const ONE_TIMER_SAME_CONTACT_MIN_COSINE: f32 = 0.9;

#[derive(Debug, Clone, Copy)]
struct RecentBall {
    time: f32,
    position: glam::Vec3,
    velocity: glam::Vec3,
}

/// The velocity change of the receiver's contact and where the ball was on the
/// sample before it.
#[derive(Debug, Clone, Copy)]
struct ContactImpulse {
    magnitude: f32,
    origin: glam::Vec3,
}

/// A first-touch shot taken off an incoming pass without trapping the ball.
#[derive(Debug, Clone, PartialEq, Serialize, ts_rs::TS)]
#[ts(export)]
pub struct OneTimerEvent {
    pub time: f32,
    pub frame: usize,
    #[ts(as = "crate::interop::ts_bindings::RemoteIdTs")]
    pub player: PlayerId,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub player_position: Option<[f32; 3]>,
    #[ts(as = "crate::interop::ts_bindings::RemoteIdTs")]
    pub passer: PlayerId,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub passer_position: Option<[f32; 3]>,
    pub is_team_0: bool,
    pub pass_start_time: f32,
    pub pass_start_frame: usize,
    pub pass_duration: f32,
    pub pass_travel_distance: f32,
    pub pass_advance_distance: f32,
    pub ball_speed: f32,
    pub goal_alignment: f32,
}

/// Detects one-timers from ball state and upstream pass detection.
#[derive(Debug, Clone, Default)]
pub struct OneTimerCalculator {
    arena: ArenaGeometry,
    events: EventStream<OneTimerEvent>,
    processed_pass_events: usize,
    pending_passes: Vec<PendingOneTimer>,
    /// Recent ball samples, newest last.
    recent_balls: VecDeque<RecentBall>,
}

#[derive(Debug, Clone)]
struct PendingOneTimer {
    pass: PassEvent,
    post_impulse_ball: Option<(ContactImpulse, BallSample)>,
}

impl OneTimerCalculator {
    pub fn set_arena_geometry(&mut self, arena: ArenaGeometry) {
        self.arena = arena;
    }

    pub fn new() -> Self {
        Self::default()
    }

    pub fn events(&self) -> &[OneTimerEvent] {
        self.events.all()
    }

    pub(crate) fn events_changed(&self) -> bool {
        self.events.changed()
    }

    pub fn new_events(&self) -> &[OneTimerEvent] {
        self.events.new_events()
    }

    /// Gates the shot read after the receiver's impulse. Goal alignment is
    /// taken from `strike_origin`, where the ball was struck: near goal the
    /// direction to the goal centre turns quickly as the ball travels, so a
    /// sample 8 ms or 33 ms after the strike would read different angles for
    /// the same shot.
    fn one_timer_event_for_pass(
        arena: &ArenaGeometry,
        pass: &PassEvent,
        ball: &BallSample,
        strike_origin: glam::Vec3,
    ) -> Option<OneTimerEvent> {
        // A one-timer is a direct first-touch redirect of a pass. If the ball
        // bounced off the backboard between the passer's touch and the
        // receiver's finish, that is a double tap / backboard play, not a
        // one-timer, so exclude the backboard pass kinds here.
        if pass.pass_kind == PassKind::Backboard {
            return None;
        }

        let ball_position = ball.position();
        let ball_velocity = ball.velocity();
        let ball_speed = ball_velocity.length();
        if ball_speed < ONE_TIMER_MIN_BALL_SPEED {
            return None;
        }

        let target_y = arena.attacking_goal_y(pass.is_team_0);
        let goal_direction = glam::Vec3::new(0.0, target_y, strike_origin.z) - strike_origin;
        let goal_alignment = goal_direction
            .normalize_or_zero()
            .dot(ball_velocity.normalize_or_zero());
        if goal_alignment < ONE_TIMER_MIN_GOAL_ALIGNMENT_COSINE {
            return None;
        }

        if !Self::trajectory_on_net(arena, ball_position, ball_velocity, pass.is_team_0) {
            return None;
        }

        Some(OneTimerEvent {
            time: pass.time,
            frame: pass.frame,
            player: pass.receiver.clone(),
            player_position: pass.receiver_position,
            passer: pass.passer.clone(),
            passer_position: pass.passer_position,
            is_team_0: pass.is_team_0,
            pass_start_time: pass.start_time,
            pass_start_frame: pass.start_frame,
            pass_duration: pass.duration,
            pass_travel_distance: pass.ball_travel_distance,
            pass_advance_distance: pass.ball_advance_distance,
            ball_speed,
            goal_alignment,
        })
    }

    /// Whether the post-touch ball trajectory, extended in a straight line to
    /// the opponent goal plane, actually crosses the goal mouth (the shot is "on
    /// net"). This is stricter than the goal-direction alignment check, which
    /// only requires the ball to be heading toward the goal's general area.
    fn trajectory_on_net(
        arena: &ArenaGeometry,
        position: glam::Vec3,
        velocity: glam::Vec3,
        is_team_0: bool,
    ) -> bool {
        let Some(mouth) = arena.goal_mouth() else {
            return arena.free_flight_enters_goal(
                is_team_0,
                position,
                velocity,
                ONE_TIMER_MAX_TIME_TO_GOAL_SECONDS,
            );
        };
        if velocity.y.abs() <= f32::EPSILON {
            return false;
        }
        let time_to_goal_line = (arena.attacking_goal_y(is_team_0) - position.y) / velocity.y;
        if !time_to_goal_line.is_finite()
            || !(0.0..=ONE_TIMER_MAX_TIME_TO_GOAL_SECONDS).contains(&time_to_goal_line)
        {
            return false;
        }
        let projected = position + velocity * time_to_goal_line;
        projection_is_in_goal_mouth(&mouth, projected.x, projected.z)
    }

    /// Largest gravity-compensated ball velocity change from the previous
    /// sample, or across earlier steps that continue the same push.
    fn contact_impulse(&self, current: RecentBall) -> ContactImpulse {
        let step = |from: RecentBall, to: RecentBall| {
            let expected_delta = glam::Vec3::new(
                0.0,
                0.0,
                STANDARD_BALL_GRAVITY_Z * (to.time - from.time).max(0.0),
            );
            to.velocity - from.velocity - expected_delta
        };
        let mut later = current;
        let mut later_step: Option<glam::Vec3> = None;
        let mut total = glam::Vec3::ZERO;
        let mut impulse = ContactImpulse {
            magnitude: 0.0,
            origin: current.position,
        };
        for &sample in self.recent_balls.iter().rev() {
            let this_step = step(sample, later);
            if later_step.is_some_and(|after| {
                this_step.normalize_or_zero().dot(after.normalize_or_zero())
                    < ONE_TIMER_SAME_CONTACT_MIN_COSINE
            }) {
                break;
            }
            total += this_step;
            if total.length() > impulse.magnitude {
                impulse = ContactImpulse {
                    magnitude: total.length(),
                    origin: sample.position,
                };
            }
            later = sample;
            later_step = Some(this_step);
        }
        impulse
    }

    fn resolve(&mut self, frame: &FrameInfo, candidate: &PendingOneTimer) {
        if let Some(event) = candidate
            .post_impulse_ball
            .as_ref()
            .and_then(|(impulse, ball)| {
                Self::one_timer_event_for_pass(&self.arena, &candidate.pass, ball, impulse.origin)
            })
        {
            self.record_one_timer(frame, event);
        }
    }

    fn record_one_timer(&mut self, _frame: &FrameInfo, event: OneTimerEvent) {
        self.events.push(event);
    }

    pub fn update(
        &mut self,
        frame: &FrameInfo,
        ball: &BallFrameState,
        pass_calculator: &PassCalculator,
        touch_state: &TouchState,
        live_play_state: &LivePlayState,
    ) -> SubtrActorResult<()> {
        self.events.begin_update();
        let contact_impulse =
            if let Some(sample) = ball.sample() {
                if self
                    .recent_balls
                    .back()
                    .is_some_and(|recent| recent.time >= frame.time)
                {
                    self.recent_balls.clear();
                }
                // Retain the sample preceding the first step inside the strike window.
                while self.recent_balls.get(1).is_some_and(|recent| {
                    frame.time - recent.time > ONE_TIMER_IMPULSE_WINDOW_SECONDS
                }) {
                    self.recent_balls.pop_front();
                }
                let current = RecentBall {
                    time: frame.time,
                    position: sample.position(),
                    velocity: sample.velocity(),
                };
                let impulse = self.contact_impulse(current);
                self.recent_balls.push_back(current);
                Some(impulse)
            } else {
                self.recent_balls.clear();
                None
            };
        if !live_play_state.is_live_play {
            self.processed_pass_events = pass_calculator.events().len();
            for candidate in std::mem::take(&mut self.pending_passes) {
                self.resolve(frame, &candidate);
            }
            return Ok(());
        }

        self.pending_passes.extend(
            pass_calculator.events()[self.processed_pass_events..]
                .iter()
                .filter(|pass| pass.frame == frame.frame_number)
                .map(|pass| PendingOneTimer {
                    pass: pass.clone(),
                    post_impulse_ball: None,
                }),
        );
        self.processed_pass_events = pass_calculator.events().len();

        let mut pending = std::mem::take(&mut self.pending_passes);
        pending.retain_mut(|candidate| {
            let elapsed = frame.time - candidate.pass.time;
            let interrupted = touch_state
                .touch_events
                .iter()
                .any(|touch| touch.time > candidate.pass.time);
            if !interrupted
                && elapsed <= ONE_TIMER_IMPULSE_WINDOW_SECONDS
                && let Some(sample) = ball.sample()
            {
                let impulse = contact_impulse.unwrap_or(ContactImpulse {
                    magnitude: 0.0,
                    origin: sample.position(),
                });
                if candidate
                    .post_impulse_ball
                    .as_ref()
                    .is_none_or(|(best, _)| impulse.magnitude > best.magnitude)
                {
                    candidate.post_impulse_ball = Some((impulse, sample.clone()));
                }
            }
            if !interrupted && elapsed < ONE_TIMER_IMPULSE_WINDOW_SECONDS {
                return true;
            }
            self.resolve(frame, candidate);
            false
        });
        self.pending_passes = pending;

        Ok(())
    }
}

#[cfg(test)]
#[path = "one_timer_tests.rs"]
mod tests;
