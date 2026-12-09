use super::*;

const DEFAULT_HALF_VOLLEY_MAX_BOUNCE_TO_TOUCH_SECONDS: f32 = 0.45;
const DEFAULT_HALF_VOLLEY_MIN_BALL_SPEED: f32 = 1000.0;
const HALF_VOLLEY_FLOOR_BOUNCE_MAX_HEIGHT_ABOVE_REST: f32 = 45.0;
const HALF_VOLLEY_FLOOR_BOUNCE_MIN_APPROACH_SPEED_Z: f32 = 250.0;
const HALF_VOLLEY_FLOOR_BOUNCE_MIN_REBOUND_SPEED_Z: f32 = 150.0;
/// The floor contact can span several samples: the approach speed is already
/// shed on the last falling sample, or the first rising one carries only part
/// of the rebound. The approach is read from the previous sample and from any
/// sample since the last touch or bounce that is at most this much older than
/// the previous sample, so a 30 Hz sample landing mid-contact still sees the
/// fall before it.
const HALF_VOLLEY_FLOOR_CONTACT_WINDOW_SECONDS: f32 = 0.05;
/// A touch's impulse can reach the ball a physics tick or two after the frame
/// the touch is reported on, so at 120 Hz the touch frame may still hold the
/// ball's incoming velocity. The strike's speed and direction are read from the
/// fastest ball sample within this long after the touch, until the next touch.
/// The first sample after the touch frame is always read, since a sparser or
/// hitching capture may not deliver one inside the window.
const HALF_VOLLEY_IMPULSE_WINDOW_SECONDS: f32 = 0.05;
const HALF_VOLLEY_MAX_DODGE_TO_TOUCH_SECONDS: f32 = 0.35;
const HALF_VOLLEY_MAX_GROUND_TO_DODGE_SECONDS: f32 = 0.45;

/// Configuration thresholds for half-volley detection.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, ts_rs::TS)]
#[ts(export)]
pub struct HalfVolleyCalculatorConfig {
    pub max_bounce_to_touch_seconds: f32,
    pub min_ball_speed: f32,
}

impl Default for HalfVolleyCalculatorConfig {
    fn default() -> Self {
        Self {
            max_bounce_to_touch_seconds: DEFAULT_HALF_VOLLEY_MAX_BOUNCE_TO_TOUCH_SECONDS,
            min_ball_speed: DEFAULT_HALF_VOLLEY_MIN_BALL_SPEED,
        }
    }
}

/// A fast touch shortly after the ball bounces off the floor, paired with a recent dodge.
#[derive(Debug, Clone, PartialEq, Serialize, ts_rs::TS)]
#[ts(export)]
pub struct HalfVolleyEvent {
    pub time: f32,
    pub frame: usize,
    pub sample_time: f32,
    pub sample_frame: usize,
    #[ts(as = "crate::interop::ts_bindings::RemoteIdTs")]
    pub player: PlayerId,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub player_position: Option<[f32; 3]>,
    pub is_team_0: bool,
    pub bounce_time: f32,
    pub bounce_frame: usize,
    pub bounce_to_touch_seconds: f32,
    pub ball_speed: f32,
    pub goal_alignment: f32,
}

#[derive(Debug, Clone, PartialEq)]
struct FloorBounce {
    time: f32,
    frame: usize,
    /// The frame of the first contact after the bounce and who touched then;
    /// only they can still strike the half volley.
    first_contact: Option<(usize, Vec<Option<PlayerId>>)>,
}

#[derive(Debug, Clone, PartialEq)]
struct GroundContact {
    time: f32,
}

#[derive(Debug, Clone, PartialEq)]
struct DodgeStart {
    time: f32,
    ground_contact: GroundContact,
}

/// The ball's vertical velocity carried to floor height under gravity, so a
/// sample taken a tick or a 30 Hz frame away from the contact reads the same
/// approach and rebound speed. The ball cannot have flown freely for longer
/// than the gap to the neighbouring sample, which bounds the correction for a
/// ball that never reached the floor.
fn floor_velocity_z(ball: &BallShape, sample: &BallVerticalSample, max_flight_seconds: f32) -> f32 {
    let speed = sample.velocity_z.abs();
    let height = (sample.z - ball.resting_height()).max(0.0);
    let gravity = -STANDARD_BALL_GRAVITY_Z;
    (speed * speed + 2.0 * gravity * height)
        .sqrt()
        .min(speed + gravity * max_flight_seconds.max(0.0))
        .copysign(sample.velocity_z)
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct BallVerticalSample {
    time: f32,
    z: f32,
    velocity_z: f32,
}

impl BallVerticalSample {
    fn new(time: f32, ball: &BallSample) -> Self {
        Self {
            time,
            z: ball.position().z,
            velocity_z: ball.velocity().z,
        }
    }
}

#[derive(Debug, Clone)]
struct PendingStrike {
    event: HalfVolleyEvent,
    sampled_after_touch: bool,
}

/// Detects half-volleys from ball/player state and touches.
#[derive(Debug, Clone, Default)]
pub struct HalfVolleyCalculator {
    arena: ArenaGeometry,
    ball: BallShape,
    config: HalfVolleyCalculatorConfig,
    events: EventStream<HalfVolleyEvent>,
    last_floor_bounce: Option<FloorBounce>,
    last_ground_contacts: HashMap<PlayerId, GroundContact>,
    recent_dodge_starts: HashMap<PlayerId, DodgeStart>,
    previous_dodge_active: HashMap<PlayerId, bool>,
    /// Ball samples since the last touch or bounce, within
    /// [`HALF_VOLLEY_FLOOR_CONTACT_WINDOW_SECONDS`] of the latest one.
    recent_ball_samples: VecDeque<BallVerticalSample>,
    previous_ball_velocity: Option<glam::Vec3>,
    /// Half-volley touches whose ball speed is still being measured.
    pending_strikes: Vec<PendingStrike>,
}

impl HalfVolleyCalculator {
    pub fn set_arena_geometry(&mut self, arena: ArenaGeometry) {
        self.arena = arena;
    }

    pub fn set_ball_shape(&mut self, ball: BallShape) {
        self.ball = ball;
    }

    pub fn new() -> Self {
        Self::with_config(HalfVolleyCalculatorConfig::default())
    }

    pub fn with_config(config: HalfVolleyCalculatorConfig) -> Self {
        Self {
            config,
            ..Self::default()
        }
    }

    pub fn config(&self) -> &HalfVolleyCalculatorConfig {
        &self.config
    }

    pub fn events(&self) -> &[HalfVolleyEvent] {
        self.events.all()
    }

    pub(crate) fn events_changed(&self) -> bool {
        self.events.changed()
    }

    pub fn new_events(&self) -> &[HalfVolleyEvent] {
        self.events.new_events()
    }

    fn detect_floor_bounce(
        &self,
        frame: &FrameInfo,
        ball: Option<&BallSample>,
        touch_events: &[TouchEvent],
    ) -> Option<FloorBounce> {
        if !touch_events.is_empty() {
            return None;
        }
        let ball = ball?;
        if ball.position().z
            > self.ball.resting_height() + HALF_VOLLEY_FLOOR_BOUNCE_MAX_HEIGHT_ABOVE_REST
        {
            return None;
        }
        self.previous_ball_velocity?;
        let previous = self.recent_ball_samples.back()?;
        let next_times = self
            .recent_ball_samples
            .iter()
            .skip(1)
            .map(|sample| sample.time)
            .chain(std::iter::once(frame.time));
        let approach_velocity_z = self
            .recent_ball_samples
            .iter()
            .zip(next_times)
            .map(|(sample, next_time)| {
                floor_velocity_z(&self.ball, sample, next_time - sample.time)
            })
            .fold(f32::INFINITY, f32::min);
        if approach_velocity_z > -HALF_VOLLEY_FLOOR_BOUNCE_MIN_APPROACH_SPEED_Z {
            return None;
        }
        let rebound_velocity_z = floor_velocity_z(
            &self.ball,
            &BallVerticalSample::new(frame.time, ball),
            frame.time - previous.time,
        );
        if rebound_velocity_z < HALF_VOLLEY_FLOOR_BOUNCE_MIN_REBOUND_SPEED_Z {
            return None;
        }

        Some(FloorBounce {
            time: frame.time,
            frame: frame.frame_number,
            first_contact: None,
        })
    }

    fn record_ball_velocity(&mut self, frame: &FrameInfo, ball: &BallFrameState, cleared: bool) {
        self.previous_ball_velocity = ball.velocity();
        if cleared {
            self.recent_ball_samples.clear();
        }
        if let Some(sample) = ball.sample() {
            self.recent_ball_samples
                .push_back(BallVerticalSample::new(frame.time, sample));
        }
        while self.recent_ball_samples.front().is_some_and(|sample| {
            frame.time - sample.time > HALF_VOLLEY_FLOOR_CONTACT_WINDOW_SECONDS
        }) {
            self.recent_ball_samples.pop_front();
        }
    }

    fn event_for_touch(
        &self,
        ball: &BallFrameState,
        touch: &TouchEvent,
    ) -> Option<HalfVolleyEvent> {
        let player = touch.player.clone()?;
        let bounce = self.last_floor_bounce.as_ref()?;
        if let Some((first_frame, first_players)) = &bounce.first_contact
            && *first_frame != touch.frame
            && !first_players.contains(&touch.player)
        {
            return None;
        }
        let bounce_to_touch_seconds = touch.time - bounce.time;
        if !(0.0..=self.config.max_bounce_to_touch_seconds).contains(&bounce_to_touch_seconds) {
            return None;
        }
        let dodge_start = self.recent_dodge_starts.get(&player)?;
        let dodge_to_touch_seconds = touch.time - dodge_start.time;
        if !(0.0..=HALF_VOLLEY_MAX_DODGE_TO_TOUCH_SECONDS).contains(&dodge_to_touch_seconds) {
            return None;
        }
        let ground_to_dodge_seconds = dodge_start.time - dodge_start.ground_contact.time;
        if !(0.0..=HALF_VOLLEY_MAX_GROUND_TO_DODGE_SECONDS).contains(&ground_to_dodge_seconds) {
            return None;
        }

        let ball = ball.sample()?;
        let (ball_speed, goal_alignment) =
            Self::strike_measurement(&self.arena, ball, touch.team_is_team_0);

        Some(HalfVolleyEvent {
            time: touch.time,
            frame: touch.frame,
            sample_time: touch.time,
            sample_frame: touch.frame,
            player,
            player_position: touch
                .player_position
                .map(|position| vec_to_glam(&position).to_array()),
            is_team_0: touch.team_is_team_0,
            bounce_time: bounce.time,
            bounce_frame: bounce.frame,
            bounce_to_touch_seconds,
            ball_speed,
            goal_alignment,
        })
    }

    fn strike_measurement(
        arena: &ArenaGeometry,
        ball: &BallSample,
        team_is_team_0: bool,
    ) -> (f32, f32) {
        let ball_position = ball.position();
        let ball_velocity = ball.velocity();
        let target_y = arena.attacking_goal_y(team_is_team_0);
        let goal_direction = glam::Vec3::new(0.0, target_y, ball_position.z) - ball_position;
        let goal_alignment = goal_direction
            .normalize_or_zero()
            .dot(ball_velocity.normalize_or_zero());
        (ball_velocity.length(), goal_alignment)
    }

    /// Feed this frame's ball to the pending strikes and settle those whose
    /// window closed. A touch on this frame closes every window before its own
    /// impulse is sampled.
    fn advance_pending_strikes(
        &mut self,
        frame: &FrameInfo,
        ball: &BallFrameState,
        touched_this_frame: bool,
    ) {
        let arena = self.arena;
        let mut settled = Vec::new();
        let mut still_pending = Vec::new();
        for mut strike in std::mem::take(&mut self.pending_strikes) {
            let elapsed = frame.time - strike.event.time;
            if touched_this_frame
                || (strike.sampled_after_touch && elapsed > HALF_VOLLEY_IMPULSE_WINDOW_SECONDS)
            {
                settled.push(strike.event);
                continue;
            }
            if let Some(ball) = ball.sample() {
                let event = &mut strike.event;
                let (ball_speed, goal_alignment) =
                    Self::strike_measurement(&arena, ball, event.is_team_0);
                if ball_speed > event.ball_speed {
                    event.ball_speed = ball_speed;
                    event.goal_alignment = goal_alignment;
                }
                strike.sampled_after_touch = true;
            }
            if elapsed >= HALF_VOLLEY_IMPULSE_WINDOW_SECONDS {
                settled.push(strike.event);
            } else {
                still_pending.push(strike);
            }
        }
        self.pending_strikes = still_pending;
        for strike in settled {
            self.settle_strike(frame, strike);
        }
    }

    fn settle_strike(&mut self, frame: &FrameInfo, mut event: HalfVolleyEvent) {
        if event.ball_speed < self.config.min_ball_speed {
            return;
        }
        event.sample_time = frame.time;
        event.sample_frame = frame.frame_number;
        self.events.push(event);
    }

    fn settle_all_pending_strikes(&mut self, frame: &FrameInfo) {
        for strike in std::mem::take(&mut self.pending_strikes) {
            self.settle_strike(frame, strike.event);
        }
    }

    pub fn finish(&mut self) {
        let Some(last) = self.pending_strikes.last() else {
            return;
        };
        let frame = FrameInfo {
            frame_number: last.event.frame,
            time: last.event.time,
            ..FrameInfo::default()
        };
        self.settle_all_pending_strikes(&frame);
    }

    fn update_player_movement_state(&mut self, frame: &FrameInfo, players: &PlayerFrameState) {
        for player in &players.players {
            if player.position().is_some_and(|position| {
                self.arena.height_above_floor(position) <= PLAYER_GROUND_Z_THRESHOLD
            }) {
                self.last_ground_contacts
                    .insert(player.player_id.clone(), GroundContact { time: frame.time });
            }

            let was_dodge_active = self
                .previous_dodge_active
                .insert(player.player_id.clone(), player.dodge_active)
                .unwrap_or(false);
            if !player.dodge_active || was_dodge_active {
                continue;
            }

            if let Some(ground_contact) = self.last_ground_contacts.get(&player.player_id) {
                self.recent_dodge_starts.insert(
                    player.player_id.clone(),
                    DodgeStart {
                        time: frame.time,
                        ground_contact: ground_contact.clone(),
                    },
                );
            }
        }

        self.recent_dodge_starts.retain(|_, dodge_start| {
            frame.time - dodge_start.time <= HALF_VOLLEY_MAX_DODGE_TO_TOUCH_SECONDS
        });
        self.last_ground_contacts.retain(|_, ground_contact| {
            frame.time - ground_contact.time
                <= HALF_VOLLEY_MAX_GROUND_TO_DODGE_SECONDS + HALF_VOLLEY_MAX_DODGE_TO_TOUCH_SECONDS
        });
    }

    pub fn update(
        &mut self,
        frame: &FrameInfo,
        ball: &BallFrameState,
        players: &PlayerFrameState,
        touch_state: &TouchState,
        live_play_state: &LivePlayState,
    ) -> SubtrActorResult<()> {
        self.events.begin_update();
        if !live_play_state.is_live_play {
            self.settle_all_pending_strikes(frame);
            self.last_floor_bounce = None;
            self.last_ground_contacts.clear();
            self.recent_dodge_starts.clear();
            self.previous_dodge_active.clear();
            self.record_ball_velocity(frame, ball, true);
            return Ok(());
        }

        self.update_player_movement_state(frame, players);

        let bounce = self.detect_floor_bounce(frame, ball.sample(), &touch_state.touch_events);
        let bounced = bounce.is_some();
        if bounce.is_some() {
            self.last_floor_bounce = bounce;
        }

        self.advance_pending_strikes(frame, ball, !touch_state.touch_events.is_empty());
        for touch in chronological_touch_events(&touch_state.touch_events) {
            if let Some(event) = self.event_for_touch(ball, touch) {
                self.pending_strikes.push(PendingStrike {
                    event,
                    sampled_after_touch: false,
                });
            }
            if let Some(bounce) = self.last_floor_bounce.as_mut() {
                let (first_frame, first_players) = bounce
                    .first_contact
                    .get_or_insert_with(|| (touch.frame, Vec::new()));
                if *first_frame == touch.frame {
                    first_players.push(touch.player.clone());
                }
            }
        }

        self.record_ball_velocity(frame, ball, bounced || !touch_state.touch_events.is_empty());

        Ok(())
    }
}

#[cfg(test)]
#[path = "half_volley_tests.rs"]
mod tests;
