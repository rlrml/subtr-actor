use super::wall_aerial::{
    WALL_AERIAL_MIN_TOUCH_BALL_Z, WALL_AERIAL_MIN_TOUCH_PLAYER_Z,
    arena_wall_aerial_surface_contact, player_is_on_wall_surface, wall_aerial_goal_alignment,
    wall_aerial_normalize_score, wall_aerial_wall_classification,
};
use super::*;

const WALL_AERIAL_SHOT_MAX_WALL_CONTACT_TO_TAKEOFF_SECONDS: f32 = 2.25;
/// The takeoff is the frame the car genuinely leaves the wall surface, so the
/// whole flight to the shot counts against this window.
const WALL_AERIAL_SHOT_MAX_TAKEOFF_TO_SHOT_SECONDS: f32 = 2.75;
const WALL_AERIAL_SHOT_GROUND_CONTACT_MAX_PLAYER_Z: f32 = 80.0;

/// A shot whose shooting touch came in the air shortly after the shooter took
/// off from a wall. `time`/`frame` and the positions are the shooting touch's.
#[derive(Debug, Clone, PartialEq, Serialize, ts_rs::TS)]
#[ts(export)]
pub struct WallAerialShotEvent {
    pub time: f32,
    pub frame: usize,
    #[ts(as = "crate::interop::ts_bindings::RemoteIdTs")]
    pub player: PlayerId,
    pub is_team_0: bool,
    pub wall: WallAerialWall,
    pub wall_contact_time: f32,
    pub wall_contact_frame: usize,
    pub takeoff_time: f32,
    pub takeoff_frame: usize,
    pub time_since_takeoff: f32,
    pub wall_contact_position: [f32; 3],
    pub takeoff_position: [f32; 3],
    pub player_position: [f32; 3],
    pub ball_position: [f32; 3],
    pub ball_speed: Option<f32>,
    pub goal_alignment: Option<f32>,
    pub confidence: f32,
}

#[derive(Debug, Clone, PartialEq)]
struct RecentWallContact {
    player: PlayerId,
    is_team_0: bool,
    wall_direction: WallAerialWall,
    time: f32,
    frame: usize,
    position: glam::Vec3,
}

/// The airborne off-the-wall touch a later `Shot` credit may resolve to.
#[derive(Debug, Clone, PartialEq)]
struct WallAerialShotTouch {
    armed: ArmedWallAerialShot,
    time: f32,
    frame: usize,
    player_position: glam::Vec3,
    ball_position: glam::Vec3,
    ball_speed: f32,
    goal_alignment: f32,
}

#[derive(Debug, Clone, PartialEq)]
struct ArmedWallAerialShot {
    player: PlayerId,
    is_team_0: bool,
    wall_direction: WallAerialWall,
    wall_contact_time: f32,
    wall_contact_frame: usize,
    wall_contact_position: glam::Vec3,
    takeoff_time: f32,
    takeoff_frame: usize,
    takeoff_position: glam::Vec3,
}

/// Detects wall-aerial shots during live play.
#[derive(Debug, Clone, Default)]
pub struct WallAerialShotCalculator {
    arena: ArenaGeometry,
    events: EventStream<WallAerialShotEvent>,
    recent_wall_contacts: HashMap<PlayerId, RecentWallContact>,
    armed_shots: HashMap<PlayerId, ArmedWallAerialShot>,
    /// Each player's latest touch, as a wall-aerial shooting touch when it
    /// qualified (`None` when it did not). Cleared when a teammate touches
    /// after it, since a later `Shot` credit then belongs to that play.
    last_touches: HashMap<PlayerId, Option<WallAerialShotTouch>>,
    last_emitted_takeoff_frame: HashMap<PlayerId, usize>,
}

impl WallAerialShotCalculator {
    pub fn set_arena_geometry(&mut self, arena: ArenaGeometry) {
        self.arena = arena;
    }

    pub fn new() -> Self {
        Self::default()
    }

    pub fn events(&self) -> &[WallAerialShotEvent] {
        self.events.all()
    }

    pub fn new_events(&self) -> &[WallAerialShotEvent] {
        self.events.new_events()
    }

    fn update_wall_contacts_and_takeoffs(&mut self, frame: &FrameInfo, players: &PlayerFrameState) {
        let arena = self.arena;
        for player in &players.players {
            let Some(position) = player.position() else {
                continue;
            };
            if arena.height_above_floor(position) <= WALL_AERIAL_SHOT_GROUND_CONTACT_MAX_PLAYER_Z {
                self.recent_wall_contacts.remove(&player.player_id);
                self.armed_shots.remove(&player.player_id);
                continue;
            }

            if player
                .rigid_body
                .as_ref()
                .and_then(|body| arena_wall_aerial_surface_contact(&arena, body))
                .is_some()
            {
                let wall_direction =
                    wall_aerial_wall_classification(&arena, player.is_team_0, position);
                self.recent_wall_contacts.insert(
                    player.player_id.clone(),
                    RecentWallContact {
                        player: player.player_id.clone(),
                        is_team_0: player.is_team_0,
                        wall_direction,
                        time: frame.time,
                        frame: frame.frame_number,
                        position,
                    },
                );
                continue;
            }

            if arena.height_above_floor(position) < WALL_AERIAL_MIN_TOUCH_PLAYER_Z {
                self.armed_shots.remove(&player.player_id);
                continue;
            }

            if self.armed_shots.contains_key(&player.player_id) {
                continue;
            }

            let Some(contact) = self.recent_wall_contacts.remove(&player.player_id) else {
                continue;
            };
            if frame.time - contact.time > WALL_AERIAL_SHOT_MAX_WALL_CONTACT_TO_TAKEOFF_SECONDS {
                continue;
            }
            self.armed_shots.insert(
                player.player_id.clone(),
                ArmedWallAerialShot {
                    player: contact.player,
                    is_team_0: contact.is_team_0,
                    wall_direction: contact.wall_direction,
                    wall_contact_time: contact.time,
                    wall_contact_frame: contact.frame,
                    wall_contact_position: contact.position,
                    takeoff_time: frame.time,
                    takeoff_frame: frame.frame_number,
                    takeoff_position: position,
                },
            );
        }
    }

    fn prune_armed_shots(&mut self, current_time: f32) {
        self.armed_shots.retain(|_, armed| {
            current_time - armed.takeoff_time <= WALL_AERIAL_SHOT_MAX_TAKEOFF_TO_SHOT_SECONDS
        });
    }

    fn shooting_touch(
        &self,
        ball: &BallFrameState,
        players: &PlayerFrameState,
        touch: &TouchEvent,
    ) -> Option<WallAerialShotTouch> {
        let player_id = touch.player.as_ref()?;
        let armed = self.armed_shots.get(player_id)?;
        let time_since_takeoff = touch.time - armed.takeoff_time;
        if !(0.0..=WALL_AERIAL_SHOT_MAX_TAKEOFF_TO_SHOT_SECONDS).contains(&time_since_takeoff) {
            return None;
        }
        let player = players.player(player_id);
        let player_rigid_body = player.and_then(|sample| sample.rigid_body.as_ref());
        let player_position = player
            .and_then(PlayerSample::position)
            .or_else(|| touch.player_position.as_ref().map(vec_to_glam))?;
        if player_is_on_wall_surface(&self.arena, player_rigid_body, Some(player_position))
            || self.arena.height_above_floor(player_position) < WALL_AERIAL_MIN_TOUCH_PLAYER_Z
        {
            return None;
        }
        let ball = ball.sample()?;
        let ball_position = ball.position();
        if self.arena.height_above_floor(ball_position) < WALL_AERIAL_MIN_TOUCH_BALL_Z {
            return None;
        }
        Some(WallAerialShotTouch {
            armed: armed.clone(),
            time: touch.time,
            frame: touch.frame,
            player_position,
            ball_position,
            ball_speed: ball.velocity().length(),
            goal_alignment: wall_aerial_goal_alignment(
                &self.arena,
                touch.team_is_team_0,
                ball_position,
                ball.velocity(),
            ),
        })
    }

    fn observe_touches(
        &mut self,
        ball: &BallFrameState,
        players: &PlayerFrameState,
        touch_state: &TouchState,
    ) {
        for touch in &touch_state.touch_events {
            let Some(player_id) = touch.player.as_ref() else {
                continue;
            };
            let candidate = self.shooting_touch(ball, players, touch);
            self.last_touches.retain(|other, _| {
                other == player_id
                    || players
                        .player(other)
                        .is_none_or(|other| other.is_team_0 != touch.team_is_team_0)
            });
            self.last_touches.insert(player_id.clone(), candidate);
        }
    }

    /// Resolve a `Shot` credit to the shooter's last touch (the replay's shot
    /// counter replicates well after the touch). Opponent touches in between
    /// (saves, blocks) do not change which touch was the shot.
    fn shot_event(&mut self, event: &PlayerStatEvent) -> Option<WallAerialShotEvent> {
        if event.kind != PlayerStatEventKind::Shot {
            return None;
        }
        let touch = self.last_touches.get_mut(&event.player)?.take()?;
        let armed = &touch.armed;
        if self.last_emitted_takeoff_frame.get(&event.player) == Some(&armed.takeoff_frame) {
            return None;
        }
        let time_since_takeoff = touch.time - armed.takeoff_time;
        let confidence = 0.42
            + 0.20
                * (1.0
                    - wall_aerial_normalize_score(
                        time_since_takeoff,
                        0.15,
                        WALL_AERIAL_SHOT_MAX_TAKEOFF_TO_SHOT_SECONDS,
                    ))
            + 0.16
                * wall_aerial_normalize_score(
                    touch.player_position.z,
                    WALL_AERIAL_MIN_TOUCH_PLAYER_Z,
                    850.0,
                )
            + 0.12 * touch.goal_alignment.clamp(0.0, 1.0)
            + 0.10 * wall_aerial_normalize_score(touch.ball_speed, 600.0, 1800.0);

        Some(WallAerialShotEvent {
            time: touch.time,
            frame: touch.frame,
            player: event.player.clone(),
            is_team_0: event.is_team_0,
            wall: armed.wall_direction,
            wall_contact_time: armed.wall_contact_time,
            wall_contact_frame: armed.wall_contact_frame,
            takeoff_time: armed.takeoff_time,
            takeoff_frame: armed.takeoff_frame,
            time_since_takeoff,
            wall_contact_position: armed.wall_contact_position.to_array(),
            takeoff_position: armed.takeoff_position.to_array(),
            player_position: touch.player_position.to_array(),
            ball_position: touch.ball_position.to_array(),
            ball_speed: Some(touch.ball_speed),
            goal_alignment: Some(touch.goal_alignment),
            confidence: confidence.clamp(0.0, 1.0),
        })
    }

    fn record_event(&mut self, event: WallAerialShotEvent) {
        if self
            .armed_shots
            .get(&event.player)
            .is_some_and(|armed| armed.takeoff_frame == event.takeoff_frame)
        {
            self.recent_wall_contacts.remove(&event.player);
            self.armed_shots.remove(&event.player);
        }
        self.last_emitted_takeoff_frame
            .insert(event.player.clone(), event.takeoff_frame);
        self.events.push(event);
    }

    pub fn update(
        &mut self,
        frame: &FrameInfo,
        ball: &BallFrameState,
        players: &PlayerFrameState,
        touch_state: &TouchState,
        frame_events: &FrameEventsState,
        live_play_state: &LivePlayState,
    ) -> SubtrActorResult<()> {
        self.events.begin_update();
        if !live_play_state.is_live_play {
            self.recent_wall_contacts.clear();
            self.armed_shots.clear();
            self.last_touches.clear();
            return Ok(());
        }

        self.update_wall_contacts_and_takeoffs(frame, players);
        self.prune_armed_shots(frame.time);
        self.observe_touches(ball, players, touch_state);

        for stat_event in &frame_events.player_stat_events {
            if let Some(event) = self.shot_event(stat_event) {
                self.record_event(event);
            }
        }
        Ok(())
    }
}

#[cfg(test)]
#[path = "wall_aerial_shot_tests.rs"]
mod tests;
