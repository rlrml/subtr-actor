use super::*;

/// A follow-up touch after an attributed backboard bounce forming a shot-like trajectory.
#[derive(Debug, Clone, PartialEq, Serialize, ts_rs::TS)]
#[ts(export)]
pub struct DoubleTapEvent {
    pub time: f32,
    pub frame: usize,
    #[ts(as = "crate::interop::ts_bindings::RemoteIdTs")]
    pub player: PlayerId,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub player_position: Option<[f32; 3]>,
    pub is_team_0: bool,
    pub backboard_time: f32,
    pub backboard_frame: usize,
}

/// A touch's impulse can reach the ball a physics tick or two after the frame
/// the touch is reported on, so at the game's 120 Hz the follow-up frame may
/// still show the ball's pre-touch velocity. The goal-mouth projection is
/// retried for this long after the follow-up touch.
const FOLLOWUP_IMPULSE_WINDOW_SECONDS: f32 = 0.05;

#[derive(Debug, Clone)]
struct PendingBackboardBounce {
    player_id: PlayerId,
    is_team_0: bool,
    time: f32,
    frame: usize,
    followup: Option<FollowupTouch>,
}

#[derive(Debug, Clone)]
struct FollowupTouch {
    time: f32,
    frame: usize,
    player_position: Option<[f32; 3]>,
}

impl InFlightItem for PendingBackboardBounce {
    fn recognition(&self) -> Recognition {
        // Speculative: a backboard bounce only becomes a double tap if the same
        // player makes a goal-bound follow-up touch; otherwise it is discarded.
        Recognition::speculative(self.time, self.frame)
    }

    fn on_boundary(&mut self, _boundary: Boundary) -> Disposition {
        // A pending bounce that survives to a boundary never resolved.
        Disposition::Discard
    }
}

/// Detects double taps from a backboard-bounce sequence.
///
/// Current heuristic:
///
/// 1. A [`BackboardBounceEvent`] arms a pending double tap for the player who
///    last touched the ball before the bounce. The exact backboard geometry and
///    attribution thresholds live in [`BackboardBounceCalculator`].
/// 2. The touch that armed the backboard bounce must be airborne.
/// 3. The same player must remain off ground, wall, and ceiling surfaces.
/// 4. The same player must make the next attributed ball touch while the replay
///    is in live play.
/// 5. The ball's post-touch ballistic trajectory must reach the goal plane into or
///    close to the opponent goal mouth, on the follow-up frame or within
///    [`FOLLOWUP_IMPULSE_WINDOW_SECONDS`] after it.
///
/// The detector intentionally does not aim at the center of the goal. Near-post
/// shots and cross-goal trajectories can be valid double taps even when their
/// velocity is poorly aligned with the goal center.
#[derive(Debug, Clone, Default)]
pub struct DoubleTapCalculator {
    arena: ArenaGeometry,
    ball: BallShape,
    events: EventStream<DoubleTapEvent>,
    pending_backboard_bounces: KeyedInFlightLedger<PlayerId, PendingBackboardBounce>,
}

impl DoubleTapCalculator {
    pub fn set_arena_geometry(&mut self, arena: ArenaGeometry) {
        self.arena = arena;
    }

    pub fn set_ball_shape(&mut self, ball: BallShape) {
        self.ball = ball;
    }

    pub fn new() -> Self {
        Self::default()
    }

    pub fn events(&self) -> &[DoubleTapEvent] {
        self.events.all()
    }

    pub(crate) fn events_changed(&self) -> bool {
        self.events.changed()
    }

    pub fn new_events(&self) -> &[DoubleTapEvent] {
        self.events.new_events()
    }

    fn record_backboard_bounces(&mut self, state: &BackboardBounceState) {
        for event in &state.bounce_events {
            if self.backboard_touch_was_grounded(event) {
                continue;
            }

            // Arming with the player key replaces any existing pending bounce
            // for that player.
            self.pending_backboard_bounces.arm(
                event.player.clone(),
                PendingBackboardBounce {
                    player_id: event.player.clone(),
                    is_team_0: event.is_team_0,
                    time: event.time,
                    frame: event.frame,
                    followup: None,
                },
            );
        }
    }

    fn backboard_touch_was_grounded(&self, event: &BackboardBounceEvent) -> bool {
        event.player_position.is_some_and(|position| {
            PlayerVerticalBand::from_height(
                self.arena
                    .height_above_floor(glam::Vec3::from_array(position)),
            )
            .is_grounded()
        })
    }

    fn prune_surface_contacts(&mut self, players: &PlayerFrameState) {
        let arena = self.arena;
        self.pending_backboard_bounces.retain(|_, pending| {
            !players
                .player(&pending.player_id)
                .is_some_and(|player| player_sample_is_touching_surface(&arena, player))
        });
    }

    fn resolve_double_tap_touches(
        &mut self,
        frame: &FrameInfo,
        ball: &BallFrameState,
        touch_state: &TouchState,
    ) {
        if self.pending_backboard_bounces.is_empty() {
            return;
        }

        let arena = self.arena;
        let ball_shape = self.ball;
        let touch = touch_state.primary_touch_event();
        let resolved = self
            .pending_backboard_bounces
            .advance(frame.time, |_player, pending| {
                if let Some(touch) = touch
                    && (touch.frame > pending.frame
                        || (touch.frame == pending.frame && touch.time >= pending.time))
                {
                    let is_matching_followup = touch.team_is_team_0 == pending.is_team_0
                        && touch.player.as_ref() == Some(&pending.player_id);
                    if !is_matching_followup {
                        return Disposition::Discard;
                    }
                    pending.followup.get_or_insert_with(|| FollowupTouch {
                        time: touch.time,
                        frame: touch.frame,
                        player_position: touch
                            .player_position
                            .map(|position| vec_to_glam(&position).to_array()),
                    });
                }
                let Some(followup) = &pending.followup else {
                    return Disposition::Keep;
                };
                if Self::followup_touch_projects_on_goal_mouth(
                    &arena,
                    &ball_shape,
                    ball,
                    pending.is_team_0,
                ) {
                    Disposition::Finalize(FinalizeReason::Completed)
                } else if frame.time - followup.time < FOLLOWUP_IMPULSE_WINDOW_SECONDS {
                    Disposition::Keep
                } else {
                    Disposition::Discard
                }
            });

        for (_player, pending, _reason) in resolved {
            let Some(followup) = pending.followup else {
                continue;
            };
            let event = DoubleTapEvent {
                time: followup.time,
                frame: followup.frame,
                player: pending.player_id.clone(),
                player_position: followup.player_position,
                is_team_0: pending.is_team_0,
                backboard_time: pending.time,
                backboard_frame: pending.frame,
            };
            self.record_double_tap(frame, event);
        }
    }

    fn record_double_tap(&mut self, _frame: &FrameInfo, event: DoubleTapEvent) {
        self.events.push(event);
    }

    /// Returns true when the ball's post-touch trajectory reaches the opponent
    /// goal plane within (or close to) the goal mouth.
    ///
    /// The test point is where the ball's surface, not its center, reaches the
    /// goal line, so a ball already skimming across the goal face counts as an
    /// attempt even though its center would only cross the line far wide.
    /// Horizontal motion is straight-line and z is under gravity; floor
    /// bounces, wall bounces, and later touches are ignored. Goal tagging
    /// handles the separate question of whether a nearby goal should receive
    /// the double-tap label.
    fn followup_touch_projects_on_goal_mouth(
        arena: &ArenaGeometry,
        ball_shape: &BallShape,
        ball: &BallFrameState,
        is_team_0: bool,
    ) -> bool {
        let Some(ball) = ball.sample() else {
            return false;
        };

        let position = ball.position();
        let velocity = ball.velocity();
        let Some(mouth) = arena.goal_mouth() else {
            return arena.free_flight_enters_goal(is_team_0, position, velocity, f32::INFINITY);
        };
        let direction = if is_team_0 { 1.0 } else { -1.0 };
        let goalward_speed = velocity.y * direction;
        if goalward_speed <= f32::EPSILON {
            return false;
        }

        let surface_plane_y = mouth.line_y - ball_shape.contact_radius();
        let time = ((surface_plane_y - position.y * direction) / goalward_speed).max(0.0);
        if !time.is_finite() {
            return false;
        }

        let projected_x = position.x + velocity.x * time;
        let projected_z =
            position.z + velocity.z * time + 0.5 * STANDARD_BALL_GRAVITY_Z * time * time;
        projected_x.abs() <= mouth.reach_x() + GOAL_MOUTH_TRAJECTORY_MARGIN
            && projected_z <= mouth.height_z + GOAL_MOUTH_TRAJECTORY_MARGIN
    }

    pub fn update(
        &mut self,
        frame: &FrameInfo,
        ball: &BallFrameState,
        players: &PlayerFrameState,
        touch_state: &TouchState,
        backboard_bounce_state: &BackboardBounceState,
        live_play_state: &LivePlayState,
    ) -> SubtrActorResult<()> {
        self.events.begin_update();
        if !live_play_state.is_live_play {
            self.pending_backboard_bounces
                .apply_boundary(Boundary::LivePlayEnded);
        }

        self.record_backboard_bounces(backboard_bounce_state);
        self.prune_surface_contacts(players);
        self.resolve_double_tap_touches(frame, ball, touch_state);
        Ok(())
    }
}

#[cfg(test)]
#[path = "double_tap_tests.rs"]
mod tests;
