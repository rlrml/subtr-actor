use super::*;

const DEFAULT_PINCH_MIN_BALL_SPEED: f32 = 4000.0;
const DEFAULT_PINCH_MIN_SPEED_GAIN: f32 = 1000.0;
/// Largest gap (uu) between the ball's surface and an arena surface for the
/// ball to count as squeezed against it. A 30 Hz sample can land a frame
/// either side of the contact, so the gap is the smaller of the samples just
/// before and at the touch.
const PINCH_MAX_SURFACE_GAP: f32 = 40.0;
/// How squarely the car must drive the ball into the surface: the cosine
/// between the contact normal (car contact point toward ball center) and the
/// direction into the surface.
const PINCH_MIN_PUSH_INTO_SURFACE: f32 = 0.3;
/// Teammates squeeze the ball between them when their contact normals point
/// roughly at each other.
const PINCH_MAX_TEAMMATE_NORMAL_DOT: f32 = -0.3;
const PINCH_TEAMMATE_WINDOW_SECONDS: f32 = 0.05;
/// An opponent touching the ball this recently makes the touch a 50/50 rather
/// than a pinch.
const PINCH_OPPONENT_CONTEST_WINDOW_SECONDS: f32 = 0.1;
/// The compression of a pinch releases over several physics ticks, so the exit
/// speed is the fastest ball sample within this long after the touch, until the
/// next touch.
const PINCH_IMPULSE_WINDOW_SECONDS: f32 = 0.1;

/// Configuration thresholds for pinch detection.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, ts_rs::TS)]
#[ts(export)]
pub struct PinchCalculatorConfig {
    pub min_ball_speed: f32,
    pub min_speed_gain: f32,
}

impl Default for PinchCalculatorConfig {
    fn default() -> Self {
        Self {
            min_ball_speed: DEFAULT_PINCH_MIN_BALL_SPEED,
            min_speed_gain: DEFAULT_PINCH_MIN_SPEED_GAIN,
        }
    }
}

/// What the ball was squeezed against.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum PinchSurface {
    Floor,
    Wall,
    Ceiling,
    Teammate,
}

impl PinchSurface {
    pub const ALL: [Self; 4] = [Self::Floor, Self::Wall, Self::Ceiling, Self::Teammate];

    pub fn as_label(self) -> &'static str {
        match self {
            Self::Floor => "floor",
            Self::Wall => "wall",
            Self::Ceiling => "ceiling",
            Self::Teammate => "teammate",
        }
    }
}

/// A touch that squeezes the ball against an arena surface or a teammate's
/// car, launching it far faster than a plain hit could.
#[derive(Debug, Clone, PartialEq, Serialize, ts_rs::TS)]
#[ts(export)]
pub struct PinchEvent {
    pub time: f32,
    pub frame: usize,
    pub sample_time: f32,
    pub sample_frame: usize,
    #[ts(as = "crate::interop::ts_bindings::RemoteIdTs")]
    pub player: PlayerId,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub player_position: Option<[f32; 3]>,
    pub is_team_0: bool,
    pub surface: PinchSurface,
    #[ts(as = "Option<crate::interop::ts_bindings::RemoteIdTs>")]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub teammate: Option<PlayerId>,
    pub ball_position: [f32; 3],
    pub incoming_ball_speed: f32,
    pub ball_speed: f32,
}

#[derive(Debug, Clone)]
struct TouchContact {
    time: f32,
    frame: usize,
    player: PlayerId,
    player_position: Option<[f32; 3]>,
    is_team_0: bool,
    /// Unit direction the car drives the ball, from its contact point toward
    /// the ball center.
    normal: glam::Vec3,
}

#[derive(Debug, Clone)]
struct PendingPinch {
    event: PinchEvent,
    surface: Option<PinchSurface>,
    normal: glam::Vec3,
    created_frame: usize,
    window_start: f32,
    sampled_after_touch: bool,
}

/// Detects pinches from touches, ball state, and arena geometry.
///
/// A touch arms a candidate when the ball sits against the floor, a wall, or
/// the ceiling and the car drives it into that surface, or when a teammate
/// touches it from the opposite side at the same moment. The candidate
/// becomes a pinch when the ball leaves faster than
/// [`PinchCalculatorConfig::min_ball_speed`] having gained at least
/// [`PinchCalculatorConfig::min_speed_gain`]. Touches contested by an opponent
/// are 50/50s and never arm a candidate.
#[derive(Debug, Clone, Default)]
pub struct PinchCalculator {
    arena: ArenaGeometry,
    ball: BallShape,
    config: PinchCalculatorConfig,
    events: EventStream<PinchEvent>,
    previous_ball: Option<BallSample>,
    recent_contacts: Vec<TouchContact>,
    pending: Vec<PendingPinch>,
}

impl PinchCalculator {
    pub fn set_arena_geometry(&mut self, arena: ArenaGeometry) {
        self.arena = arena;
    }

    pub fn set_ball_shape(&mut self, ball: BallShape) {
        self.ball = ball;
    }

    pub fn new() -> Self {
        Self::with_config(PinchCalculatorConfig::default())
    }

    pub fn with_config(config: PinchCalculatorConfig) -> Self {
        Self {
            config,
            ..Self::default()
        }
    }

    pub fn config(&self) -> &PinchCalculatorConfig {
        &self.config
    }

    pub fn events(&self) -> &[PinchEvent] {
        self.events.all()
    }

    pub(crate) fn events_changed(&self) -> bool {
        self.events.changed()
    }

    pub fn new_events(&self) -> &[PinchEvent] {
        self.events.new_events()
    }

    fn contact(touch: &TouchEvent, ball: &BallSample) -> Option<TouchContact> {
        let player = touch.player.clone()?;
        let ball_position = ball.position();
        let contact_point = touch
            .contact_world_hitbox_point
            .map(glam::Vec3::from_array)
            .or_else(|| touch.player_position.map(|position| vec_to_glam(&position)))?;
        let normal = (ball_position - contact_point).normalize_or_zero();
        if normal == glam::Vec3::ZERO {
            return None;
        }
        Some(TouchContact {
            time: touch.time,
            frame: touch.frame,
            player,
            player_position: touch
                .player_position
                .map(|position| vec_to_glam(&position).to_array()),
            is_team_0: touch.team_is_team_0,
            normal,
        })
    }

    /// The arena surface the car drives the ball into, if the ball is against
    /// one.
    fn squeezed_surface(&self, ball: &BallSample, normal: glam::Vec3) -> Option<PinchSurface> {
        let samples = std::iter::once(ball.position())
            .chain(self.previous_ball.as_ref().map(BallSample::position));
        let mut best: Option<(PinchSurface, f32)> = None;
        for position in samples {
            for (surface, gap, into) in self.surface_gaps(position) {
                let push = normal.dot(into);
                if gap > PINCH_MAX_SURFACE_GAP || push < PINCH_MIN_PUSH_INTO_SURFACE {
                    continue;
                }
                if best.is_none_or(|(_, best_push)| push > best_push) {
                    best = Some((surface, push));
                }
            }
        }
        best.map(|(surface, _)| surface)
    }

    fn surface_gaps(&self, position: glam::Vec3) -> [(PinchSurface, f32, glam::Vec3); 3] {
        let floor_gap = self.arena.height_above_floor(position) - self.ball.half_height;
        let ceiling_gap = self.arena.ceiling_z - position.z - self.ball.half_height;
        let (wall, outward, wall_distance) = self.arena.nearest_wall(position);
        let wall_gap = if wall == ArenaWall::Back
            && self
                .arena
                .is_in_goal_mouth_opening(position, self.ball.half_height)
        {
            f32::INFINITY
        } else {
            wall_distance - self.ball.radius
        };
        [
            (PinchSurface::Floor, floor_gap, glam::Vec3::NEG_Z),
            (PinchSurface::Ceiling, ceiling_gap, glam::Vec3::Z),
            (PinchSurface::Wall, wall_gap, outward),
        ]
    }

    fn opponent_contested(&self, contact: &TouchContact) -> bool {
        self.recent_contacts.iter().any(|other| {
            other.is_team_0 != contact.is_team_0
                && (contact.time - other.time).abs() <= PINCH_OPPONENT_CONTEST_WINDOW_SECONDS
        })
    }

    fn is_teammate_squeeze(pending: &PendingPinch, contact: &TouchContact) -> bool {
        pending.event.is_team_0 == contact.is_team_0
            && pending.event.player != contact.player
            && pending.event.teammate.is_none()
            && contact.time - pending.event.time <= PINCH_TEAMMATE_WINDOW_SECONDS
            && pending.normal.dot(contact.normal) <= PINCH_MAX_TEAMMATE_NORMAL_DOT
    }

    fn merge_teammate(pending: &mut PendingPinch, contact: &TouchContact) {
        pending.surface = Some(PinchSurface::Teammate);
        pending.event.surface = PinchSurface::Teammate;
        pending.event.teammate = Some(contact.player.clone());
        pending.window_start = contact.time;
        pending.sampled_after_touch = false;
    }

    fn sample_pending(pending: &mut PendingPinch, ball: &BallFrameState) {
        if let Some(speed) = ball.sample().map(|ball| ball.velocity().length()) {
            pending.event.ball_speed = pending.event.ball_speed.max(speed);
            pending.sampled_after_touch = true;
        }
    }

    /// Settles candidates whose window closed and merges a teammate's
    /// squeezing touch into an earlier candidate. Returns which of this
    /// frame's contacts were merged.
    fn advance_pending(
        &mut self,
        frame: &FrameInfo,
        ball: &BallFrameState,
        contacts: &[TouchContact],
    ) -> Vec<bool> {
        let mut merged = vec![false; contacts.len()];
        let opponent_touched = |pending: &PendingPinch| {
            contacts
                .iter()
                .any(|contact| contact.is_team_0 != pending.event.is_team_0)
        };
        let mut still_pending = Vec::new();
        for mut pending in std::mem::take(&mut self.pending) {
            if !contacts.is_empty() {
                let teammate = (!opponent_touched(&pending))
                    .then(|| {
                        contacts.iter().enumerate().find(|(index, contact)| {
                            !merged[*index] && Self::is_teammate_squeeze(&pending, contact)
                        })
                    })
                    .flatten();
                if let Some((index, contact)) = teammate {
                    merged[index] = true;
                    Self::merge_teammate(&mut pending, contact);
                    Self::sample_pending(&mut pending, ball);
                    still_pending.push(pending);
                } else {
                    self.settle(frame, pending);
                }
                continue;
            }
            Self::sample_pending(&mut pending, ball);
            if pending.sampled_after_touch
                && frame.time - pending.window_start >= PINCH_IMPULSE_WINDOW_SECONDS
            {
                self.settle(frame, pending);
            } else {
                still_pending.push(pending);
            }
        }
        self.pending = still_pending;
        merged
    }

    fn settle(&mut self, frame: &FrameInfo, pending: PendingPinch) {
        let Some(surface) = pending.surface else {
            return;
        };
        let mut event = pending.event;
        if event.ball_speed < self.config.min_ball_speed
            || event.ball_speed - event.incoming_ball_speed < self.config.min_speed_gain
        {
            return;
        }
        event.surface = surface;
        event.sample_time = frame.time;
        event.sample_frame = frame.frame_number;
        self.events.push(event);
    }

    fn settle_all(&mut self, frame: &FrameInfo) {
        for pending in std::mem::take(&mut self.pending) {
            self.settle(frame, pending);
        }
    }

    pub fn finish(&mut self) {
        let Some(last) = self.pending.last() else {
            return;
        };
        let frame = FrameInfo {
            frame_number: last.event.frame,
            time: last.event.time,
            ..FrameInfo::default()
        };
        self.settle_all(&frame);
    }

    fn arm(&mut self, frame: &FrameInfo, ball: &BallSample, contact: TouchContact) {
        let incoming_ball_speed = self
            .previous_ball
            .as_ref()
            .map_or(0.0, |previous| previous.velocity().length());
        let surface = self.squeezed_surface(ball, contact.normal);
        self.pending.push(PendingPinch {
            event: PinchEvent {
                time: contact.time,
                frame: contact.frame,
                sample_time: contact.time,
                sample_frame: contact.frame,
                player: contact.player,
                player_position: contact.player_position,
                is_team_0: contact.is_team_0,
                surface: surface.unwrap_or(PinchSurface::Teammate),
                teammate: None,
                ball_position: ball.position().to_array(),
                incoming_ball_speed,
                ball_speed: ball.velocity().length(),
            },
            surface,
            normal: contact.normal,
            created_frame: frame.frame_number,
            window_start: contact.time,
            sampled_after_touch: false,
        });
    }

    pub fn update(
        &mut self,
        frame: &FrameInfo,
        ball: &BallFrameState,
        touch_state: &TouchState,
        live_play_state: &LivePlayState,
    ) -> SubtrActorResult<()> {
        self.events.begin_update();
        if !live_play_state.is_live_play {
            self.settle_all(frame);
            self.recent_contacts.clear();
            self.previous_ball = ball.sample().cloned();
            return Ok(());
        }

        let contacts: Vec<TouchContact> = ball
            .sample()
            .map(|sample| {
                chronological_touch_events(&touch_state.touch_events)
                    .into_iter()
                    .filter_map(|touch| Self::contact(touch, sample))
                    .collect()
            })
            .unwrap_or_default();

        let merged = self.advance_pending(frame, ball, &contacts);
        self.recent_contacts
            .retain(|contact| frame.time - contact.time <= PINCH_OPPONENT_CONTEST_WINDOW_SECONDS);
        self.recent_contacts.extend(contacts.iter().cloned());

        if let Some(sample) = ball.sample() {
            for (contact, merged) in contacts.into_iter().zip(merged) {
                if merged || self.opponent_contested(&contact) {
                    continue;
                }
                if let Some(pending) = self.pending.iter_mut().find(|pending| {
                    pending.created_frame == frame.frame_number
                        && Self::is_teammate_squeeze(pending, &contact)
                }) {
                    Self::merge_teammate(pending, &contact);
                    continue;
                }
                self.arm(frame, sample, contact);
            }
        }

        self.previous_ball = ball.sample().cloned();
        Ok(())
    }
}

#[cfg(test)]
#[path = "pinch_tests.rs"]
mod tests;
