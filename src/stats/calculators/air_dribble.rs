use super::*;

const AIR_DRIBBLE_MIN_BALL_Z: f32 = 300.0;
pub(crate) const AIR_DRIBBLE_MIN_PLAYER_Z: f32 = 100.0;
pub(crate) const AIR_DRIBBLE_MIN_DURATION: f32 = 0.65;
const AIR_DRIBBLE_MIN_TOUCHES: u32 = 3;
const AIR_DRIBBLE_MIN_AIR_TOUCHES: u32 = 2;
const AIR_DRIBBLE_TOUCH_MAX_GAP_SECONDS: f32 = 3.0;
/// A ball whose center descends to this height above its resting height
/// between touches has effectively returned to the ground and any active
/// dribble must not bridge across it; the margin absorbs physics/sampling
/// jitter.
/// The gate deliberately keys on genuine ground-level height rather than wall
/// proximity: a ball hugging a wall at ~100uu is sitting in the ground corner,
/// where breaking the dribble is correct, while a true wall dribble keeps the
/// ball well above resting height.
const AIR_DRIBBLE_BALL_GROUND_RETURN_MAX_HEIGHT_ABOVE_REST: f32 = 110.0 - BALL_RADIUS_Z;
/// Ball clearance from a wall or the ceiling at which the ball is touching it.
const AIR_DRIBBLE_BALL_SURFACE_CONTACT_MAX_GAP: f32 = 15.0;
/// A sampled frame can miss the contact itself, so within this clearance a
/// reversal of the ball's velocity along the surface normal (toward it, then
/// away, by at least [`AIR_DRIBBLE_BALL_SURFACE_REBOUND_MIN_SPEED`]) also counts.
const AIR_DRIBBLE_BALL_SURFACE_REBOUND_MAX_GAP: f32 = 80.0;
const AIR_DRIBBLE_BALL_SURFACE_REBOUND_MIN_SPEED: f32 = 50.0;
const WALL_TAKEOFF_MIN_Z: f32 = 120.0;
const SIDE_WALL_START_MARGIN: f32 = 896.0;
const BACK_WALL_START_MARGIN: f32 = 520.0;

/// Where an air dribble originated (ground vs wall).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[ts(export)]
#[serde(rename_all = "snake_case")]
pub enum AirDribbleOrigin {
    GroundToAir,
    WallToAir,
}

impl AirDribbleOrigin {
    pub fn as_label_value(self) -> &'static str {
        match self {
            Self::GroundToAir => "ground_to_air",
            Self::WallToAir => "wall_to_air",
        }
    }
}

/// Live or completed summary of an air dribble sequence with ball-travel metrics.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct AirDribbleSnapshot {
    pub player_id: PlayerId,
    pub is_team_0: bool,
    pub start_frame: usize,
    pub last_touch_frame: usize,
    pub start_time: f32,
    pub last_touch_time: f32,
    pub touch_count: u32,
    pub air_touch_count: u32,
    pub ball_advance: f32,
    pub ball_distance: f32,
    pub qualified: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct AirDribbleBallMetrics {
    ball_advance: f32,
    ball_distance: f32,
}

impl AirDribbleBallMetrics {
    fn between(
        is_team_0: bool,
        start_ball_position: glam::Vec3,
        ball_position: glam::Vec3,
    ) -> Self {
        Self {
            ball_advance: normalized_y(is_team_0, ball_position)
                - normalized_y(is_team_0, start_ball_position),
            ball_distance: start_ball_position
                .truncate()
                .distance(ball_position.truncate()),
        }
    }
}

pub(crate) struct AirDribblePolicy;

impl AirDribblePolicy {
    pub(crate) fn is_air_touch_position(
        arena: &ArenaGeometry,
        player_position: glam::Vec3,
    ) -> bool {
        arena.height_above_floor(player_position) > PLAYER_GROUND_Z_THRESHOLD
            && !arena.is_on_wall(player_position)
    }

    pub(crate) fn origin(arena: &ArenaGeometry, start_position: glam::Vec3) -> AirDribbleOrigin {
        if arena.height_above_floor(start_position) >= WALL_TAKEOFF_MIN_Z
            && (start_position.x.abs() >= arena.side_wall_x - SIDE_WALL_START_MARGIN
                || start_position.y.abs() >= arena.back_wall_y - BACK_WALL_START_MARGIN
                || arena.is_in_corner_wall_band(start_position))
        {
            AirDribbleOrigin::WallToAir
        } else {
            AirDribbleOrigin::GroundToAir
        }
    }
}

#[derive(Debug, Clone)]
struct ActiveAirDribble {
    player_id: PlayerId,
    is_team_0: bool,
    start_frame: usize,
    end_frame: usize,
    start_time: f32,
    end_time: f32,
    start_position: glam::Vec3,
    end_position: glam::Vec3,
    start_ball_position: glam::Vec3,
    last_touch_ball_position: glam::Vec3,
    current_ball_position: glam::Vec3,
    path_distance: f32,
    horizontal_gap_sum: f32,
    vertical_gap_sum: f32,
    touch_count: u32,
    air_touch_count: u32,
    /// Lowest ball height observed on frames since this dribble's most recent
    /// touch. Touch events sample with lag (a touch can register with the
    /// ball already back above ground level), so the between-touch per-frame
    /// minimum — not the touch's own ball height — is what detects the ball
    /// returning to the ground between touches.
    min_ball_z_since_last_touch: f32,
}

impl ActiveAirDribble {
    fn from_touch(arena: &ArenaGeometry, touch: &TouchClassificationEvent) -> Option<Self> {
        let player_position = touch.player_position.map(glam::Vec3::from_array)?;
        let ball_position = touch.ball_position.map(glam::Vec3::from_array)?;
        let (horizontal_gap, vertical_gap) = touch_gaps(player_position, ball_position);
        Some(Self {
            player_id: touch.player.clone(),
            is_team_0: touch.is_team_0,
            start_frame: touch.frame,
            end_frame: touch.frame,
            start_time: touch.time,
            end_time: touch.time,
            start_position: player_position,
            end_position: player_position,
            start_ball_position: ball_position,
            last_touch_ball_position: ball_position,
            current_ball_position: ball_position,
            path_distance: 0.0,
            horizontal_gap_sum: horizontal_gap,
            vertical_gap_sum: vertical_gap,
            touch_count: 1,
            air_touch_count: u32::from(is_qualifying_air_dribble_touch(arena, touch)),
            min_ball_z_since_last_touch: f32::INFINITY,
        })
    }

    fn extend(&mut self, arena: &ArenaGeometry, touch: &TouchClassificationEvent) -> Option<()> {
        let player_position = touch.player_position.map(glam::Vec3::from_array)?;
        let ball_position = touch.ball_position.map(glam::Vec3::from_array)?;
        let (horizontal_gap, vertical_gap) = touch_gaps(player_position, ball_position);
        self.path_distance += player_position.distance(self.end_position);
        self.end_position = player_position;
        self.end_time = touch.time;
        self.end_frame = touch.frame;
        self.last_touch_ball_position = ball_position;
        self.current_ball_position = ball_position;
        self.horizontal_gap_sum += horizontal_gap;
        self.vertical_gap_sum += vertical_gap;
        self.touch_count += 1;
        self.air_touch_count += u32::from(is_qualifying_air_dribble_touch(arena, touch));
        self.min_ball_z_since_last_touch = f32::INFINITY;
        Some(())
    }

    fn observe_ball_sample(&mut self, arena: &ArenaGeometry, ball_position: glam::Vec3) {
        self.min_ball_z_since_last_touch = self
            .min_ball_z_since_last_touch
            .min(arena.height_above_floor(ball_position));
        self.current_ball_position = ball_position;
    }

    fn observe_current_ball_position(&mut self, ball_position: glam::Vec3) {
        self.current_ball_position = ball_position;
    }

    fn ball_left_the_dribble_since_last_touch(&self, ball: &BallShape) -> bool {
        self.min_ball_z_since_last_touch
            <= ball.resting_height() + AIR_DRIBBLE_BALL_GROUND_RETURN_MAX_HEIGHT_ABOVE_REST
    }

    fn is_qualified(&self) -> bool {
        self.touch_count >= AIR_DRIBBLE_MIN_TOUCHES
            && self.air_touch_count >= AIR_DRIBBLE_MIN_AIR_TOUCHES
            && self.end_time - self.start_time >= AIR_DRIBBLE_MIN_DURATION
    }

    fn snapshot(&self, ball_position: glam::Vec3) -> AirDribbleSnapshot {
        let metrics =
            AirDribbleBallMetrics::between(self.is_team_0, self.start_ball_position, ball_position);
        AirDribbleSnapshot {
            player_id: self.player_id.clone(),
            is_team_0: self.is_team_0,
            start_frame: self.start_frame,
            last_touch_frame: self.end_frame,
            start_time: self.start_time,
            last_touch_time: self.end_time,
            touch_count: self.touch_count,
            air_touch_count: self.air_touch_count,
            ball_advance: metrics.ball_advance,
            ball_distance: metrics.ball_distance,
            qualified: self.is_qualified(),
        }
    }

    fn finish(self, arena: &ArenaGeometry) -> Option<(BallCarryEvent, AirDribbleBallMetrics)> {
        if !self.is_qualified() {
            return None;
        }
        let duration = self.end_time - self.start_time;
        let average_speed = if duration > 0.0 {
            self.path_distance / duration
        } else {
            0.0
        };
        let metrics = AirDribbleBallMetrics::between(
            self.is_team_0,
            self.start_ball_position,
            self.last_touch_ball_position,
        );
        let event = BallCarryEvent {
            player_id: self.player_id,
            is_team_0: self.is_team_0,
            kind: BallCarryKind::AirDribble,
            start_position: self.start_position.to_array(),
            end_position: self.end_position.to_array(),
            start_frame: self.start_frame,
            end_frame: self.end_frame,
            start_time: self.start_time,
            end_time: self.end_time,
            duration,
            straight_line_distance: self
                .start_position
                .truncate()
                .distance(self.end_position.truncate()),
            path_distance: self.path_distance,
            average_horizontal_gap: self.horizontal_gap_sum / self.touch_count as f32,
            average_vertical_gap: self.vertical_gap_sum / self.touch_count as f32,
            average_speed,
            touch_count: self.touch_count,
            air_touch_count: self.air_touch_count,
            air_dribble_origin: Some(AirDribblePolicy::origin(arena, self.start_position)),
        };
        Some((event, metrics))
    }

    fn has_qualifying_air_touch(&self) -> bool {
        self.air_touch_count > 0
    }
}

fn touch_gaps(player_position: glam::Vec3, ball_position: glam::Vec3) -> (f32, f32) {
    (
        player_position
            .truncate()
            .distance(ball_position.truncate()),
        ball_position.z - player_position.z,
    )
}

/// Whether the ball is touching, or has just rebounded off, a wall or the
/// ceiling (goal mouths are openings, not walls).
fn ball_contacts_wall_or_ceiling(
    arena: &ArenaGeometry,
    ball: &BallShape,
    position: glam::Vec3,
    velocity: glam::Vec3,
    previous_velocity: Option<glam::Vec3>,
) -> bool {
    let (wall, outward, wall_distance) = arena.nearest_wall(position);
    let in_goal_mouth =
        wall == ArenaWall::Back && arena.is_in_goal_mouth_opening(position, ball.contact_radius());
    let ceiling = (
        glam::Vec3::Z,
        arena.ceiling_z - position.z - ball.resting_height(),
    );
    let wall = (!in_goal_mouth).then_some((outward, wall_distance - ball.contact_radius()));
    std::iter::once(ceiling)
        .chain(wall)
        .any(|(normal, clearance)| {
            clearance <= AIR_DRIBBLE_BALL_SURFACE_CONTACT_MAX_GAP
                || (clearance <= AIR_DRIBBLE_BALL_SURFACE_REBOUND_MAX_GAP
                    && previous_velocity.is_some_and(|previous| {
                        previous.dot(normal) >= AIR_DRIBBLE_BALL_SURFACE_REBOUND_MIN_SPEED
                            && velocity.dot(normal) <= -AIR_DRIBBLE_BALL_SURFACE_REBOUND_MIN_SPEED
                    }))
        })
}

/// Whether the car is on the floor, a wall or the ceiling.
fn player_touches_surface(arena: &ArenaGeometry, player: &PlayerSample) -> bool {
    let (Some(body), Some(position)) = (player.rigid_body.as_ref(), player.position()) else {
        return false;
    };
    let floor_z = arena.floor_z_at(position.x, position.y);
    PlayerVerticalBand::from_height(position.z - floor_z).is_grounded()
        || car_hitbox_touches_floor_at(body, player.hitbox, floor_z)
        || arena_wall_aerial_surface_contact(arena, body).is_some()
        || arena.is_on_ceiling(position)
}

fn is_qualifying_air_dribble_touch(
    arena: &ArenaGeometry,
    touch: &TouchClassificationEvent,
) -> bool {
    matches!(touch.tag("surface"), Some("air"))
        && touch.ball_position.is_some_and(|position| {
            arena.height_above_floor(glam::Vec3::from_array(position)) >= AIR_DRIBBLE_MIN_BALL_Z
        })
}

/// Detects air dribbles from continuous same-player touches.
#[derive(Debug, Clone, Default)]
pub struct AirDribbleCalculator {
    arena: ArenaGeometry,
    ball: BallShape,
    events: EventStream<BallCarryEvent>,
    completed_metrics: HashMap<usize, (usize, AirDribbleBallMetrics)>,
    active: Option<ActiveAirDribble>,
    processed_touch_count: usize,
    previous_ball_velocity: Option<glam::Vec3>,
    last_frame_number: Option<usize>,
    last_frame_time: Option<f32>,
}

impl AirDribbleCalculator {
    pub fn set_arena_geometry(&mut self, arena: ArenaGeometry) {
        self.arena = arena;
    }

    pub fn set_ball_shape(&mut self, ball: BallShape) {
        self.ball = ball;
    }

    pub fn new() -> Self {
        Self::default()
    }

    pub fn events(&self) -> &[BallCarryEvent] {
        self.events.all()
    }

    pub(crate) fn events_changed(&self) -> bool {
        self.events.changed()
    }

    pub fn new_events(&self) -> &[BallCarryEvent] {
        self.events.new_events()
    }

    /// Returns a live preview of an in-progress air dribble once it has reached
    /// the second qualifying air touch, without emitting a completed event.
    pub fn active_preview(&self, current_time: f32) -> Option<AirDribbleSnapshot> {
        let active = self.active.as_ref()?;
        if active.air_touch_count < AIR_DRIBBLE_MIN_AIR_TOUCHES
            || active.ball_left_the_dribble_since_last_touch(&self.ball)
            || !current_time.is_finite()
            || current_time < active.end_time
            || self
                .last_frame_time
                .is_some_and(|last_time| current_time < last_time)
            || current_time - active.end_time > AIR_DRIBBLE_TOUCH_MAX_GAP_SECONDS
        {
            return None;
        }
        Some(active.snapshot(active.current_ball_position))
    }

    /// Returns the frozen snapshot for a completed air dribble event identified
    /// by its `start_frame`.
    pub fn completed_preview(&self, start_frame: usize) -> Option<AirDribbleSnapshot> {
        let &(event_index, metrics) = self.completed_metrics.get(&start_frame)?;
        let event = self.events.all().get(event_index)?;
        Some(AirDribbleSnapshot {
            player_id: event.player_id.clone(),
            is_team_0: event.is_team_0,
            start_frame: event.start_frame,
            last_touch_frame: event.end_frame,
            start_time: event.start_time,
            last_touch_time: event.end_time,
            touch_count: event.touch_count,
            air_touch_count: event.air_touch_count,
            ball_advance: metrics.ball_advance,
            ball_distance: metrics.ball_distance,
            qualified: true,
        })
    }

    fn finish_active(&mut self) {
        if let Some((event, metrics)) = self
            .active
            .take()
            .and_then(|active| active.finish(&self.arena))
        {
            let event_index = self.events.len();
            self.completed_metrics
                .insert(event.start_frame, (event_index, metrics));
            self.events.push(event);
        }
    }

    fn observe_touch(&mut self, touch: &TouchClassificationEvent) {
        if self
            .active
            .as_ref()
            .is_some_and(|active| touch.frame < active.end_frame || touch.time < active.end_time)
        {
            self.active = None;
            return;
        }
        let same_sequence = self.active.as_ref().is_some_and(|active| {
            active.player_id == touch.player
                && active.is_team_0 == touch.is_team_0
                && touch.time - active.end_time <= AIR_DRIBBLE_TOUCH_MAX_GAP_SECONDS
                && !active.ball_left_the_dribble_since_last_touch(&self.ball)
        });
        let arena = self.arena;
        if same_sequence {
            if self
                .active
                .as_mut()
                .and_then(|active| active.extend(&arena, touch))
                .is_none()
            {
                self.finish_active();
            }
            return;
        }

        self.finish_active();
        self.active = ActiveAirDribble::from_touch(&arena, touch);
    }

    pub fn update(
        &mut self,
        frame: &FrameInfo,
        ball: &BallFrameState,
        players: &PlayerFrameState,
        live_play: &LivePlayState,
        touch: &TouchCalculator,
    ) -> SubtrActorResult<()> {
        self.update_with_touch_classification_events(
            frame,
            ball,
            players,
            live_play,
            touch.events(),
        )
    }

    pub(crate) fn update_with_touch_classification_events(
        &mut self,
        frame: &FrameInfo,
        ball: &BallFrameState,
        players: &PlayerFrameState,
        live_play: &LivePlayState,
        touch_events: &[TouchClassificationEvent],
    ) -> SubtrActorResult<()> {
        self.events.begin_update();
        if !frame.time.is_finite() {
            self.active = None;
            self.processed_touch_count = touch_events.len();
            self.previous_ball_velocity = ball.velocity();
            return Ok(());
        }
        let rewound = self
            .last_frame_number
            .is_some_and(|last| frame.frame_number < last)
            || self.last_frame_time.is_some_and(|last| frame.time < last)
            || touch_events.len() < self.processed_touch_count;
        self.last_frame_number = Some(frame.frame_number);
        self.last_frame_time = Some(frame.time);
        if rewound {
            // Abandon in-progress state without crediting an event so replay
            // scrubs or shot resets cannot finalize stale previews.
            self.active = None;
            self.processed_touch_count = touch_events.len();
            self.previous_ball_velocity = ball.velocity();
            return Ok(());
        }
        if !live_play.is_live_play {
            self.finish_active();
            self.processed_touch_count = touch_events.len();
            self.previous_ball_velocity = ball.velocity();
            return Ok(());
        }
        let touched_this_frame = touch_events[self.processed_touch_count..]
            .iter()
            .any(|touch| touch.frame <= frame.frame_number);
        let previous_ball_velocity =
            std::mem::replace(&mut self.previous_ball_velocity, ball.velocity());
        let hit_surface_after_air_touch =
            if let (Some(active), Some(sample)) = (self.active.as_mut(), ball.sample()) {
                let ball_position = sample.position();
                active.observe_ball_sample(&self.arena, ball_position);
                // A wall or ceiling bounce between airborne touches breaks the
                // dribble; a wall carry before them does not.
                active.has_qualifying_air_touch()
                    && !touched_this_frame
                    && ball_contacts_wall_or_ceiling(
                        &self.arena,
                        &self.ball,
                        ball_position,
                        sample.velocity(),
                        previous_ball_velocity,
                    )
            } else {
                false
            };
        if hit_surface_after_air_touch {
            self.finish_active();
        }
        // Once airborne touches have started, the dribbler landing on any
        // surface ends the dribble.
        if self.active.as_ref().is_some_and(|active| {
            active.has_qualifying_air_touch()
                && players
                    .player(&active.player_id)
                    .is_some_and(|player| player_touches_surface(&self.arena, player))
        }) {
            self.finish_active();
        }
        if self
            .active
            .as_ref()
            .is_some_and(ActiveAirDribble::has_qualifying_air_touch)
            && ball.position().is_some_and(|position| {
                self.arena.height_above_floor(position) < AIR_DRIBBLE_MIN_BALL_Z
            })
        {
            self.finish_active();
        }
        for touch in &touch_events[self.processed_touch_count..] {
            if touch.frame > frame.frame_number {
                break;
            }
            self.observe_touch(touch);
            self.processed_touch_count += 1;
        }
        if let (Some(active), Some(sample)) = (self.active.as_mut(), ball.sample())
            && active.end_frame < frame.frame_number
        {
            active.observe_current_ball_position(sample.position());
        }
        if self
            .active
            .as_ref()
            .is_some_and(|active| frame.time - active.end_time > AIR_DRIBBLE_TOUCH_MAX_GAP_SECONDS)
        {
            self.finish_active();
        }
        Ok(())
    }

    pub fn finish(&mut self) -> SubtrActorResult<()> {
        self.events.begin_update();
        self.finish_active();
        Ok(())
    }
}

#[cfg(test)]
#[path = "air_dribble_tests.rs"]
mod tests;
