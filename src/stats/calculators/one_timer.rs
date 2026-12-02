use super::*;

const ONE_TIMER_MIN_BALL_SPEED: f32 = 1000.0;
const ONE_TIMER_MIN_GOAL_ALIGNMENT_COSINE: f32 = 0.65;
const GOAL_CENTER_Y: f32 = 5120.0;
const GOAL_MOUTH_HEIGHT_Z: f32 = 642.775;
const GOAL_MOUTH_TRAJECTORY_MARGIN: f32 = BALL_RADIUS_Z * 1.5;
/// The post-touch trajectory must cross the opponent goal mouth within this many
/// seconds for the touch to read as a one-timer (i.e. it must actually be on
/// net, not merely aimed in the goal's general direction).
const ONE_TIMER_MAX_TIME_TO_GOAL_SECONDS: f32 = 4.0;
/// The receiver's impulse can land a few ticks after the frame its touch is
/// reported on (and replay touch frames can precede it by a sample), so the
/// shot gates read the ball sample that follows the largest velocity change
/// from the touch frame through this long after it.
pub(crate) const ONE_TIMER_IMPULSE_WINDOW_SECONDS: f32 = 0.05;
/// The receiver's contact is looked for this far back from its touch frame,
/// which replays can report after the physical contact.
const RECEIVER_CONTACT_LOOKBACK_SECONDS: f32 = 0.4;
const RECEIVER_CONTACT_MIN_BALL_IMPULSE: f32 = 100.0;
/// Whether the ball was coming to the receiver is judged this long before its
/// contact, while the two are still far enough apart for the direction between
/// them to mean something.
const INCOMING_BALL_LEAD_SECONDS: f32 = 0.2;
/// Minimum ball speed toward the receiver's car. Receptions of real passes sit
/// mostly above this; below it the ball was rolling across or away from the
/// receiver, who ran it down.
const ONE_TIMER_MIN_INCOMING_SPEED: f32 = 200.0;
const CONTACT_HISTORY_RETENTION_SECONDS: f32 = RECEIVER_CONTACT_LOOKBACK_SECONDS
    + INCOMING_BALL_LEAD_SECONDS
    + ONE_TIMER_IMPULSE_WINDOW_SECONDS
    + 0.1;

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
    events: EventStream<OneTimerEvent>,
    processed_pass_events: usize,
    pending_passes: Vec<PendingOneTimer>,
    previous_ball: Option<(f32, glam::Vec3)>,
    contact_history: BallContactHistory,
}

#[derive(Debug, Clone)]
struct PendingOneTimer {
    pass: PassEvent,
    post_impulse_ball: Option<(f32, BallSample)>,
}

impl OneTimerCalculator {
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

    fn one_timer_event_for_pass(pass: &PassEvent, ball: &BallSample) -> Option<OneTimerEvent> {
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

        let target_y = if pass.is_team_0 {
            GOAL_CENTER_Y
        } else {
            -GOAL_CENTER_Y
        };
        let goal_direction = glam::Vec3::new(0.0, target_y, ball_position.z) - ball_position;
        let goal_alignment = goal_direction
            .normalize_or_zero()
            .dot(ball_velocity.normalize_or_zero());
        if goal_alignment < ONE_TIMER_MIN_GOAL_ALIGNMENT_COSINE {
            return None;
        }

        if !Self::trajectory_on_net(ball_position, ball_velocity, target_y) {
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
    fn trajectory_on_net(position: glam::Vec3, velocity: glam::Vec3, target_goal_y: f32) -> bool {
        if velocity.y.abs() <= f32::EPSILON {
            return false;
        }
        let time_to_goal_line = (target_goal_y - position.y) / velocity.y;
        if !time_to_goal_line.is_finite()
            || !(0.0..=ONE_TIMER_MAX_TIME_TO_GOAL_SECONDS).contains(&time_to_goal_line)
        {
            return false;
        }
        let projected = position + velocity * time_to_goal_line;
        projected.x.abs() <= BACK_WALL_GOAL_MOUTH_HALF_WIDTH_X + GOAL_MOUTH_TRAJECTORY_MARGIN
            && projected.z >= BALL_RADIUS_Z - GOAL_MOUTH_TRAJECTORY_MARGIN
            && projected.z <= GOAL_MOUTH_HEIGHT_Z + GOAL_MOUTH_TRAJECTORY_MARGIN
    }

    /// The ball's speed toward the receiver's car shortly before the
    /// receiver's contact, when the samples allow measuring it.
    fn incoming_speed_toward_receiver(&self, pass: &PassEvent) -> Option<f32> {
        let window_start = (pass.time - RECEIVER_CONTACT_LOOKBACK_SECONDS).max(pass.start_time);
        let contact_time = self
            .contact_history
            .steps()
            .filter(|(_, current)| current.time > window_start)
            .filter_map(|(previous, current)| {
                BallContactHistory::attributed_step_impulse(previous, current, &pass.receiver)
                    .map(|impulse| (impulse, previous.time))
            })
            .filter(|(impulse, _)| *impulse >= RECEIVER_CONTACT_MIN_BALL_IMPULSE)
            .max_by(|left, right| left.0.total_cmp(&right.0))
            .map_or(pass.time, |(_, time)| time);
        let reference = self
            .contact_history
            .samples()
            .filter(|sample| {
                sample.time >= pass.start_time
                    && sample.time <= contact_time - INCOMING_BALL_LEAD_SECONDS
            })
            .last()
            .or_else(|| {
                self.contact_history
                    .samples()
                    .find(|sample| sample.time >= pass.start_time)
            })?;
        let to_receiver = (reference.player_position(&pass.receiver)? - reference.ball_position)
            .truncate()
            .try_normalize()?;
        Some(reference.ball_velocity.truncate().dot(to_receiver))
    }

    fn resolve(&mut self, frame: &FrameInfo, candidate: &PendingOneTimer) {
        // A one-timer is struck off a ball arriving from the pass, not one the
        // receiver ran down from behind.
        if self
            .incoming_speed_toward_receiver(&candidate.pass)
            .is_some_and(|speed| speed < ONE_TIMER_MIN_INCOMING_SPEED)
        {
            return;
        }
        if let Some(event) = candidate
            .post_impulse_ball
            .as_ref()
            .and_then(|(_, ball)| Self::one_timer_event_for_pass(&candidate.pass, ball))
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
        players: &PlayerFrameState,
        pass_calculator: &PassCalculator,
        touch_state: &TouchState,
        live_play_state: &LivePlayState,
    ) -> SubtrActorResult<()> {
        self.events.begin_update();
        self.contact_history
            .record(frame, ball, players, CONTACT_HISTORY_RETENTION_SECONDS);
        let step_impulse = ball.sample().and_then(|sample| {
            let (previous_time, previous_velocity) = self.previous_ball?;
            let expected_delta = glam::Vec3::new(
                0.0,
                0.0,
                STANDARD_BALL_GRAVITY_Z * (frame.time - previous_time).max(0.0),
            );
            Some((sample.velocity() - previous_velocity - expected_delta).length())
        });
        self.previous_ball = ball.sample().map(|sample| (frame.time, sample.velocity()));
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
                let impulse = step_impulse.unwrap_or(0.0);
                if candidate
                    .post_impulse_ball
                    .as_ref()
                    .is_none_or(|(best, _)| impulse > *best)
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
