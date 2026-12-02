use super::*;

const PASS_MAX_DURATION_SECONDS: f32 = 3.5;
const PASS_MIN_BALL_TRAVEL_DISTANCE: f32 = 500.0;
/// A touch's frame can trail the physical contact (replay touch markers lag it
/// by up to ~0.4 s) or precede it (a 120 Hz touch is reported before the
/// impulse lands), so the passer's contact evidence is gathered over a window
/// around the touch rather than on the touch frame.
const PASSER_CONTACT_LOOKBACK_SECONDS: f32 = 0.4;
const PASSER_CONTACT_LOOKAHEAD_SECONDS: f32 = 0.2;
/// Car-to-ball centre distance within which a ball impulse is credited to the
/// passer's car.
const PASSER_CONTACT_MAX_BALL_DISTANCE: f32 = 300.0;
/// Largest single-sample gravity-compensated ball velocity change the passer's
/// contact must produce. Touches without a real contact stay below ~50 uu/s.
const PASSER_MIN_BALL_IMPULSE: f32 = 100.0;
/// A passer whose car never exceeded this speed in the lookback window was
/// parked; the ball merely deflected off it.
const PASSER_STATIONARY_MAX_SPEED: f32 = 200.0;

/// The kind of pass.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum PassKind {
    Direct,
    Backboard,
    FiftyFifty,
    FiftyFiftyBackboard,
}

/// A same-team touch sequence where one player sends the ball to a different teammate.
#[derive(Debug, Clone, PartialEq, Serialize, ts_rs::TS)]
#[ts(export)]
pub struct PassEvent {
    pub time: f32,
    pub frame: usize,
    pub sample_time: f32,
    pub sample_frame: usize,
    #[ts(as = "crate::interop::ts_bindings::RemoteIdTs")]
    pub passer: PlayerId,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub passer_position: Option<[f32; 3]>,
    #[ts(as = "crate::interop::ts_bindings::RemoteIdTs")]
    pub receiver: PlayerId,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub receiver_position: Option<[f32; 3]>,
    pub is_team_0: bool,
    pub start_time: f32,
    pub start_frame: usize,
    pub duration: f32,
    pub ball_travel_distance: f32,
    pub ball_advance_distance: f32,
    pub pass_kind: PassKind,
}

#[derive(Debug, Clone)]
struct PendingPassTouch {
    player: PlayerId,
    player_position: Option<[f32; 3]>,
    is_team_0: bool,
    time: f32,
    frame: usize,
    ball_position: glam::Vec3,
    from_fifty_fifty: bool,
    contact: PasserContactEvidence,
}

/// What the passer's car did to the ball around its touch. A `None` field was
/// not observable (no car or ball samples in the window) and does not gate.
#[derive(Debug, Clone, Copy, Default)]
struct PasserContactEvidence {
    peak_ball_impulse: Option<f32>,
    max_speed: Option<f32>,
}

impl PasserContactEvidence {
    fn moved_ball(&self) -> bool {
        self.peak_ball_impulse
            .is_none_or(|impulse| impulse >= PASSER_MIN_BALL_IMPULSE)
            && self
                .max_speed
                .is_none_or(|speed| speed >= PASSER_STATIONARY_MAX_SPEED)
    }

    fn add_impulse(&mut self, impulse: f32) {
        self.peak_ball_impulse = Some(
            self.peak_ball_impulse
                .map_or(impulse, |peak| peak.max(impulse)),
        );
    }

    fn add_speed(&mut self, speed: f32) {
        self.max_speed = Some(self.max_speed.map_or(speed, |max| max.max(speed)));
    }

    fn merge(&mut self, other: Self) {
        if let Some(impulse) = other.peak_ball_impulse {
            self.add_impulse(impulse);
        }
        if let Some(speed) = other.max_speed {
            self.add_speed(speed);
        }
    }
}

#[derive(Debug, Clone)]
struct ContactSample {
    time: f32,
    ball_position: glam::Vec3,
    ball_velocity: glam::Vec3,
    players: Vec<(PlayerId, Option<glam::Vec3>, Option<f32>)>,
}

impl ContactSample {
    fn player(&self, player: &PlayerId) -> Option<(Option<glam::Vec3>, Option<f32>)> {
        self.players
            .iter()
            .find(|(id, _, _)| id == player)
            .map(|(_, position, speed)| (*position, *speed))
    }

    fn player_near_ball(&self, player: &PlayerId) -> Option<bool> {
        let (position, _) = self.player(player)?;
        let position = position?;
        Some(position.distance(self.ball_position) <= PASSER_CONTACT_MAX_BALL_DISTANCE)
    }
}

/// Detects passes between teammates.
#[derive(Debug, Clone, Default)]
pub struct PassCalculator {
    events: EventStream<PassEvent>,
    last_touch: Option<PendingPassTouch>,
    contact_samples: VecDeque<ContactSample>,
}

impl PassCalculator {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn events(&self) -> &[PassEvent] {
        self.events.all()
    }

    pub(crate) fn events_changed(&self) -> bool {
        self.events.changed()
    }

    pub fn new_events(&self) -> &[PassEvent] {
        self.events.new_events()
    }

    fn pass_event_for_touch(
        &self,
        touch: &TouchEvent,
        receiver: &PlayerId,
        ball_position: glam::Vec3,
        backboard_bounce_state: &BackboardBounceState,
    ) -> Option<PassEvent> {
        let previous = self.last_touch.as_ref()?;
        if previous.player == *receiver || previous.is_team_0 != touch.team_is_team_0 {
            return None;
        }
        if !previous.contact.moved_ball() {
            return None;
        }

        let duration = touch.time - previous.time;
        if !(0.0..=PASS_MAX_DURATION_SECONDS).contains(&duration) {
            return None;
        }

        let ball_delta = ball_position - previous.ball_position;
        let ball_travel_distance = ball_delta.length();
        if ball_travel_distance < PASS_MIN_BALL_TRAVEL_DISTANCE {
            return None;
        }

        let team_forward_sign = if touch.team_is_team_0 { 1.0 } else { -1.0 };
        let went_off_backboard = Self::has_backboard_bounce_between(
            previous,
            touch,
            backboard_bounce_state.last_bounce_event.as_ref(),
        );
        Some(PassEvent {
            time: touch.time,
            frame: touch.frame,
            sample_time: touch.time,
            sample_frame: touch.frame,
            passer: previous.player.clone(),
            passer_position: previous.player_position,
            receiver: receiver.clone(),
            receiver_position: touch
                .player_position
                .map(|position| vec_to_glam(&position).to_array()),
            is_team_0: touch.team_is_team_0,
            start_time: previous.time,
            start_frame: previous.frame,
            duration,
            ball_travel_distance,
            ball_advance_distance: ball_delta.y * team_forward_sign,
            pass_kind: Self::pass_kind(previous.from_fifty_fifty, went_off_backboard),
        })
    }

    fn pass_kind(from_fifty_fifty: bool, went_off_backboard: bool) -> PassKind {
        match (from_fifty_fifty, went_off_backboard) {
            (true, true) => PassKind::FiftyFiftyBackboard,
            (true, false) => PassKind::FiftyFifty,
            (false, true) => PassKind::Backboard,
            (false, false) => PassKind::Direct,
        }
    }

    fn has_backboard_bounce_between(
        previous: &PendingPassTouch,
        touch: &TouchEvent,
        bounce_event: Option<&BackboardBounceEvent>,
    ) -> bool {
        bounce_event.is_some_and(|event| {
            event.player == previous.player
                && event.is_team_0 == previous.is_team_0
                && event.time >= previous.time
                && event.time <= touch.time
        })
    }

    fn touch_from_fifty_fifty(touch: &TouchEvent, fifty_fifty_state: &FiftyFiftyState) -> bool {
        fifty_fifty_state
            .active_event
            .as_ref()
            .is_some_and(|event| {
                Self::fifty_fifty_involves_touch(
                    event.start_time,
                    event.last_touch_time,
                    event.team_zero_player.as_ref(),
                    event.team_one_player.as_ref(),
                    touch,
                )
            })
            || fifty_fifty_state
                .last_resolved_event
                .as_ref()
                .is_some_and(|event| {
                    Self::fifty_fifty_involves_touch(
                        event.start_time,
                        event.resolve_time,
                        event.team_zero_player.as_ref(),
                        event.team_one_player.as_ref(),
                        touch,
                    )
                })
    }

    fn fifty_fifty_involves_touch(
        start_time: f32,
        end_time: f32,
        team_zero_player: Option<&PlayerId>,
        team_one_player: Option<&PlayerId>,
        touch: &TouchEvent,
    ) -> bool {
        if touch.time < start_time || touch.time > end_time {
            return false;
        }

        match (touch.team_is_team_0, touch.player.as_ref()) {
            (true, Some(player)) => team_zero_player == Some(player),
            (false, Some(player)) => team_one_player == Some(player),
            _ => false,
        }
    }

    fn record_contact_sample(
        &mut self,
        frame: &FrameInfo,
        ball_position: glam::Vec3,
        ball: &BallFrameState,
        players: &PlayerFrameState,
    ) {
        let cutoff = frame.time - PASSER_CONTACT_LOOKBACK_SECONDS;
        // Keep one sample older than the window as the first step's anchor.
        while self.contact_samples.len() > 1 && self.contact_samples[1].time <= cutoff {
            self.contact_samples.pop_front();
        }
        self.contact_samples.push_back(ContactSample {
            time: frame.time,
            ball_position,
            ball_velocity: ball.velocity().unwrap_or(glam::Vec3::ZERO),
            players: players
                .players
                .iter()
                .map(|player| (player.player_id.clone(), player.position(), player.speed()))
                .collect(),
        });
    }

    /// Gravity-compensated ball velocity change between two consecutive
    /// samples, if `player`'s car was close enough to the ball to cause it.
    fn attributed_step_impulse(
        previous: &ContactSample,
        current: &ContactSample,
        player: &PlayerId,
    ) -> Option<f32> {
        let near = [previous, current]
            .into_iter()
            .filter_map(|sample| sample.player_near_ball(player))
            .collect::<Vec<_>>();
        if near.is_empty() {
            return None;
        }
        if !near.contains(&true) {
            return Some(0.0);
        }
        let elapsed = (current.time - previous.time).max(0.0);
        let expected_delta = glam::Vec3::new(0.0, 0.0, STANDARD_BALL_GRAVITY_Z * elapsed);
        Some((current.ball_velocity - previous.ball_velocity - expected_delta).length())
    }

    fn contact_evidence_for_touch(
        &self,
        player: &PlayerId,
        touch_time: f32,
    ) -> PasserContactEvidence {
        let window_start = touch_time - PASSER_CONTACT_LOOKBACK_SECONDS;
        let mut evidence = PasserContactEvidence::default();
        for sample in self
            .contact_samples
            .iter()
            .filter(|sample| sample.time >= window_start && sample.time <= touch_time)
        {
            if let Some((_, Some(speed))) = sample.player(player) {
                evidence.add_speed(speed);
            }
        }
        for (previous, current) in self
            .contact_samples
            .iter()
            .zip(self.contact_samples.iter().skip(1))
            .filter(|(_, current)| current.time >= window_start)
        {
            if let Some(impulse) = Self::attributed_step_impulse(previous, current, player) {
                evidence.add_impulse(impulse);
            }
        }
        evidence
    }

    fn extend_pending_contact(&mut self, frame: &FrameInfo) {
        let Some(pending) = self.last_touch.as_mut() else {
            return;
        };
        if frame.time - pending.time > PASSER_CONTACT_LOOKAHEAD_SECONDS {
            return;
        }
        let len = self.contact_samples.len();
        if len < 2 {
            return;
        }
        if let Some(impulse) = Self::attributed_step_impulse(
            &self.contact_samples[len - 2],
            &self.contact_samples[len - 1],
            &pending.player,
        ) {
            pending.contact.add_impulse(impulse);
        }
    }

    fn record_pass(&mut self, frame: &FrameInfo, mut event: PassEvent) {
        event.sample_time = frame.time;
        event.sample_frame = frame.frame_number;
        self.events.push(event);
    }

    #[allow(clippy::too_many_arguments)]
    pub fn update(
        &mut self,
        frame: &FrameInfo,
        ball: &BallFrameState,
        players: &PlayerFrameState,
        touch_state: &TouchState,
        backboard_bounce_state: &BackboardBounceState,
        fifty_fifty_state: &FiftyFiftyState,
        live_play_state: &LivePlayState,
    ) -> SubtrActorResult<()> {
        self.events.begin_update();
        // Sampled outside live play too, so a kickoff touch can see the
        // impulse on the frame live play starts.
        if let Some(ball_position) = ball.position() {
            self.record_contact_sample(frame, ball_position, ball, players);
        }
        if !live_play_state.is_live_play {
            self.last_touch = None;
            return Ok(());
        }

        let Some(ball_position) = ball.position() else {
            return Ok(());
        };
        self.extend_pending_contact(frame);

        for touch in sequential_touch_events(&touch_state.touch_events) {
            let Some(player) = touch.player.clone() else {
                self.last_touch = None;
                continue;
            };

            if let Some(pass_event) =
                self.pass_event_for_touch(touch, &player, ball_position, backboard_bounce_state)
            {
                self.record_pass(frame, pass_event);
            }

            let mut contact = self.contact_evidence_for_touch(&player, touch.time);
            if let Some(previous) = self
                .last_touch
                .as_ref()
                .filter(|previous| previous.player == player)
            {
                // Consecutive touches by one player are one possession; its
                // contact evidence carries over to the latest touch.
                contact.merge(previous.contact);
            }
            self.last_touch = Some(PendingPassTouch {
                contact,
                player,
                player_position: touch
                    .player_position
                    .map(|position| vec_to_glam(&position).to_array()),
                is_team_0: touch.team_is_team_0,
                time: touch.time,
                frame: touch.frame,
                ball_position,
                from_fifty_fifty: Self::touch_from_fifty_fifty(touch, fifty_fifty_state),
            });
        }
        Ok(())
    }
}

#[cfg(test)]
#[path = "pass_tests.rs"]
mod tests;
