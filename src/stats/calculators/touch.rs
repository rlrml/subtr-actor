use super::wall_aerial::player_is_on_wall_surface;
use super::*;

const SOFT_TOUCH_BALL_SPEED_CHANGE_THRESHOLD: f32 = 320.0;
const HARD_TOUCH_BALL_SPEED_CHANGE_THRESHOLD: f32 = 900.0;
const AERIAL_TOUCH_MIN_PLAYER_Z: f32 = AIR_DRIBBLE_MIN_PLAYER_Z;

/// How long after a touch we keep watching the toucher's dodge component before
/// giving up on associating a flip with it. The `CarComponent_Dodge`
/// `ReplicatedActive` byte routinely replicates *after* the ball-hit it produced
/// (the hit and the dodge-activation land on adjacent frames), so a flip-into-ball
/// contact can be sampled on the one frame where the dodge flag has not yet
/// flipped on. Re-checking for a brief window lets such touches be recognized as
/// dodge contacts after the fact. Shared with the flick detector and flip-reset
/// confirmation via [`DODGE_ACTIVE_BYTE_LAG_TOLERANCE_SECONDS`].
const DODGE_LAG_TOLERANCE_SECONDS: f32 = DODGE_ACTIVE_BYTE_LAG_TOLERANCE_SECONDS;

/// On input whose dodge flag is sampled directly each physics tick, a dodge
/// that powered the contact is active on the touch frame or within a tick or
/// two of it. The time cap keeps low-rate input, whose next sample is already
/// past that, from getting any post-touch allowance.
const LAG_FREE_DODGE_START_MAX_FRAMES: usize = 2;
const LAG_FREE_DODGE_START_MAX_SECONDS: f32 = 0.025;

/// How long after a touch a replay-reported shot/save stat event may land and
/// still be attributed to that touch. The counter increment routinely
/// replicates a fraction of a second after the touch that caused it.
const STAT_EVENT_OUTCOME_WINDOW_SECONDS: f32 = 0.75;

/// How long before a goal the scoring touch may have happened and still be
/// attributed as the shot. Covers slow rollers and screened shots while
/// rejecting a stale cross-play touch by the same player.
const GOAL_SHOT_ATTRIBUTION_WINDOW_SECONDS: f32 = 10.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum TouchKind {
    Control,
    MediumHit,
    HardHit,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum TouchSurface {
    Ground,
    Air,
    Wall,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum TouchDodgeState {
    NoDodge,
    Dodge,
}

impl TouchKind {
    fn as_label_value(self) -> &'static str {
        match self {
            Self::Control => "control",
            Self::MediumHit => "medium_hit",
            Self::HardHit => "hard_hit",
        }
    }
}

impl TouchSurface {
    fn as_label_value(self) -> &'static str {
        match self {
            Self::Ground => "ground",
            Self::Air => "air",
            Self::Wall => "wall",
        }
    }
}

impl TouchDodgeState {
    fn from_dodge_active(dodge_active: bool) -> Self {
        if dodge_active {
            Self::Dodge
        } else {
            Self::NoDodge
        }
    }

    fn as_label_value(self) -> &'static str {
        match self {
            Self::NoDodge => "no_dodge",
            Self::Dodge => "dodge",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct TouchClassification {
    kind: TouchKind,
    height_band: PlayerVerticalBand,
    surface: TouchSurface,
    dodge_state: TouchDodgeState,
}

/// One classification tag on a touch: a `(group, value)` pair, mirroring the
/// [`StatLabel`](crate::stats::StatLabel) `(key, value)` model the accumulators
/// already count by. A touch carries a *set* of these instead of a fixed list
/// of bespoke fields, so independent classifications coexist (a `boom` action
/// and an `advance` possession outcome are separate tags, not rivals for one
/// slot). Within a single-valued group (e.g. `kind`, `surface`, `possession`)
/// at most one tag is present; flag groups (`contested`) are present or absent.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[ts(export)]
pub struct TouchTag {
    pub group: String,
    pub value: String,
}

impl TouchTag {
    fn new(group: &str, value: &str) -> Self {
        Self {
            group: group.to_owned(),
            value: value.to_owned(),
        }
    }
}

/// A classified ball touch, carrying its classification as a set of [`TouchTag`]s
/// (strength kind, surface/height context, action, possession outcome, and a
/// contested flag) rather than fixed fields.
#[derive(Debug, Clone, PartialEq, Serialize, ts_rs::TS)]
#[ts(export)]
pub struct TouchClassificationEvent {
    /// Identity of the source [`TouchEvent`](crate::TouchEvent) this
    /// classification was derived from. Join on this instead of player + frame.
    /// `None` only for data serialized before touch ids existed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(type = "number")]
    pub touch_id: Option<u64>,
    pub time: f32,
    pub frame: usize,
    pub sample_time: f32,
    pub sample_frame: usize,
    #[ts(as = "crate::interop::ts_bindings::RemoteIdTs")]
    pub player: PlayerId,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub player_position: Option<[f32; 3]>,
    // Ball position (uu) at the touch's sample frame: the actual point of contact
    // on the ball's trajectory, unlike `player_position` (the car centre, up to a
    // hitbox+ball-radius away). Diagrams placing a touch on the ball's path prefer
    // this. Non-doc comment so ts-rs keeps the binding in sync with `player_position`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ball_position: Option<[f32; 3]>,
    pub is_team_0: bool,
    /// The touch's classification tags (group + value). See [`TouchTag`].
    /// Groups: `kind`, `height_band`, `surface`, `dodge_state`, `reception`,
    /// `action`, optional `possession`, and the optional `contested` flag.
    #[serde(default)]
    pub tags: Vec<TouchTag>,
    #[serde(default)]
    pub role: RoleState,
    #[serde(default)]
    pub play_depth: PlayDepthState,
    pub ball_speed_change: f32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ball_movement: Option<TouchBallMovement>,
}

impl TouchClassificationEvent {
    /// The always-present classification tags for a touch: `kind`,
    /// `height_band`, `surface`, `dodge_state`, `reception`, `action`, and the
    /// optional `contested` flag. The retroactive `possession` tag is added
    /// later via [`Self::set_tag`], so it is not built here. Shared by the live
    /// construction path and test fixtures so they cannot drift.
    pub(crate) fn classification_tags(
        kind: &str,
        height_band: &str,
        surface: &str,
        dodge_state: &str,
        action: Option<&str>,
        first_touch: bool,
        contested: bool,
    ) -> Vec<TouchTag> {
        let mut tags = vec![
            TouchTag::new("kind", kind),
            TouchTag::new("height_band", height_band),
            TouchTag::new("surface", surface),
            TouchTag::new("dodge_state", dodge_state),
            TouchTag::new(
                "reception",
                if first_touch {
                    "first_touch"
                } else {
                    "continuation"
                },
            ),
        ];
        if let Some(action) = action {
            tags.push(TouchTag::new("action", action));
        }
        if contested {
            tags.push(TouchTag::new("contested", "contested"));
        }
        tags
    }

    /// Value of the single-valued tag in `group`, if present.
    pub fn tag(&self, group: &str) -> Option<&str> {
        self.tags
            .iter()
            .find(|tag| tag.group == group)
            .map(|tag| tag.value.as_str())
    }

    /// Whether a tag with this exact group and value is present.
    pub fn has_tag(&self, group: &str, value: &str) -> bool {
        self.tags
            .iter()
            .any(|tag| tag.group == group && tag.value == value)
    }

    /// Set (replace or insert) the single-valued tag for `group`. Used by the
    /// retroactive upgrades (dodge-lag, possession) that revise an
    /// already-emitted touch.
    fn set_tag(&mut self, group: &str, value: &str) {
        if let Some(tag) = self.tags.iter_mut().find(|tag| tag.group == group) {
            tag.value = value.to_owned();
        } else {
            self.tags.push(TouchTag::new(group, value));
        }
    }
}

/// Ball movement produced by a touch.
#[derive(Debug, Clone, PartialEq, Serialize, ts_rs::TS)]
#[ts(export)]
pub struct TouchBallMovement {
    pub start_time: f32,
    pub start_frame: usize,
    pub end_time: f32,
    pub end_frame: usize,
    pub duration: f32,
    pub travel_distance: f32,
    pub advance_distance: f32,
    pub retreat_distance: f32,
    pub finalized: bool,
}

impl TouchBallMovement {
    fn absorb_delta(&mut self, event: Self) {
        self.end_time = event.end_time;
        self.end_frame = event.end_frame;
        self.duration += event.duration;
        self.travel_distance += event.travel_distance;
        self.advance_distance += event.advance_distance;
        self.retreat_distance += event.retreat_distance;
    }

    fn finalized(mut self) -> Self {
        self.finalized = true;
        self
    }
}

/// A `no_dodge` touch still within [`DODGE_LAG_TOLERANCE_SECONDS`] of being
/// retroactively upgraded to a dodge contact, should the toucher's dodge
/// component go active in the frames immediately following the hit.
#[derive(Debug, Clone, PartialEq)]
struct PendingDodgeUpgrade {
    touch_index: usize,
    player_id: PlayerId,
    touch_time: f32,
    touch_sample_frame: usize,
}

#[derive(Debug, Clone, Default, PartialEq)]
struct PendingFiftyFiftyMovement {
    start_frame: usize,
    travel_distance: f32,
    y_delta: f32,
}

#[derive(Debug, Clone, PartialEq)]
struct PendingTouchBallMovementCredit {
    touch_index: usize,
    movement: TouchBallMovement,
}

impl InFlightItem for PendingTouchBallMovementCredit {
    fn recognition(&self) -> Recognition {
        // A touch credit always corresponds to a real touch, so it is committed
        // from the moment it is armed.
        Recognition::committed(self.movement.start_time, self.movement.start_frame)
    }

    fn on_boundary(&mut self, boundary: Boundary) -> Disposition {
        // The credit window always closes at a boundary: the accumulated travel
        // up to the goal / stoppage / end of replay is exactly what we keep.
        Disposition::Finalize(FinalizeReason::Boundary(boundary))
    }
}

/// Classifies ball touches into typed touch events.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct TouchCalculator {
    arena: ArenaGeometry,
    ball: BallShape,
    events: EventStream<TouchClassificationEvent>,
    earliest_changed_time: Option<f32>,
    ball_movement: InFlightLedger<PendingTouchBallMovementCredit>,
    active_touch_index_by_player: HashMap<PlayerId, usize>,
    kickoff_contact_seen: bool,
    previous_ball_velocity: Option<glam::Vec3>,
    previous_ball_position: Option<glam::Vec3>,
    pending_fifty_fifty_movement: Option<PendingFiftyFiftyMovement>,
    pending_dodge_upgrades: Vec<PendingDodgeUpgrade>,
    dodge_active_lag_free: bool,
    pub(crate) locally_simulated_dodge_player: Option<PlayerId>,
    intention_classifier: TouchIntentionClassifier,
    control_follow: ControlFollowTracker,
    shot_projection: ShotProjectionTracker,
}

/// Precedence of a touch's action tag. Retroactive upgrades may only raise this
/// rank, never lower it, so an outcome-confirmed shot/save is never clobbered by
/// a later weaker read and vice versa. Mirrors the at-touch action ladder in
/// [`TouchIntentionClassifier::classify`]. `None` (no action tag) ranks lowest.
/// `contested` and `possession` are independent tag axes and are not ranked
/// here.
fn action_rank(action: Option<&str>) -> u8 {
    match action {
        Some("save") => 5,
        Some("shot") => 4,
        Some("clear") => 3,
        Some("pass") => 2,
        Some("boom") => 1,
        _ => 0,
    }
}

impl TouchCalculator {
    pub fn set_ball_shape(&mut self, ball: BallShape) {
        self.ball = ball;
    }

    pub fn set_arena_geometry(&mut self, arena: ArenaGeometry) {
        self.arena = arena;
        self.intention_classifier.set_arena_geometry(arena);
        self.shot_projection.set_arena_geometry(arena);
    }

    pub fn new() -> Self {
        Self::default()
    }

    /// See [`crate::ProcessorView::dodge_active_lags_contact`].
    pub fn set_dodge_active_lags_contact(&mut self, lags: bool) {
        self.dodge_active_lag_free = !lags;
    }

    pub fn events(&self) -> &[TouchClassificationEvent] {
        self.events.all()
    }

    pub(crate) fn earliest_changed_time(&self) -> Option<f32> {
        self.earliest_changed_time
    }

    fn note_changed_time(&mut self, time: f32) {
        self.earliest_changed_time = Some(match self.earliest_changed_time {
            Some(current) => current.min(time),
            None => time,
        });
    }

    pub fn new_events(&self) -> &[TouchClassificationEvent] {
        self.events.new_events()
    }

    /// Indices in [`Self::events`] that may still be mutated in place by
    /// retroactive touch updates (dodge-lag upgrade, control-follow resolution,
    /// shot-projection upgrade, outcome shot/save confirmation, or active
    /// ball-movement credit). Once an index leaves this set it is immutable for
    /// the remainder of the replay.
    pub(crate) fn mutable_event_indices(&self) -> std::collections::BTreeSet<usize> {
        let mut indices = std::collections::BTreeSet::new();
        indices.extend(self.active_touch_index_by_player.values().copied());
        indices.extend(
            self.pending_dodge_upgrades
                .iter()
                .map(|pending| pending.touch_index),
        );
        indices.extend(
            self.ball_movement
                .in_flight()
                .iter()
                .map(|pending| pending.touch_index),
        );
        if let Some(index) = self.control_follow.window_touch_index() {
            indices.insert(index);
        }
        if let Some(index) = self.shot_projection.window_touch_index() {
            indices.insert(index);
        }
        indices
    }

    pub fn flush_pending_ball_movement_credit(&mut self) {
        let finalized = self.ball_movement.finalize_all(FinalizeReason::Completed);
        self.write_finalized_ball_movement(finalized);
    }

    /// Finalize any pending ball-movement credit at end of stream. Routed
    /// through the ledger so the boundary is handled uniformly and can't be
    /// forgotten.
    pub fn finish(&mut self) {
        let finalized = self.ball_movement.finish();
        self.write_finalized_ball_movement(finalized);
        let resolution = self.control_follow.flush();
        self.apply_possession_resolution(resolution);
        let shot_resolution = self.shot_projection.flush();
        self.apply_shot_projection_resolution(shot_resolution);
    }

    fn finalize_ball_movement_at_boundary(&mut self, boundary: Boundary) {
        let finalized = self.ball_movement.apply_boundary(boundary);
        self.write_finalized_ball_movement(finalized);
    }

    fn write_finalized_ball_movement(
        &mut self,
        finalized: Vec<(PendingTouchBallMovementCredit, FinalizeReason)>,
    ) {
        for (pending, _reason) in finalized {
            if let Some(event) = self.events.get_mut(pending.touch_index) {
                let time = event.time;
                event.ball_movement = Some(pending.movement.finalized());
                self.note_changed_time(time);
            }
        }
    }

    fn ball_speed_change(
        frame: &FrameInfo,
        ball: &BallFrameState,
        previous_ball_velocity: Option<glam::Vec3>,
    ) -> f32 {
        const BALL_GRAVITY_Z: f32 = -650.0;

        let Some(ball) = ball.sample() else {
            return 0.0;
        };
        let Some(previous_ball_velocity) = previous_ball_velocity else {
            return 0.0;
        };

        let expected_linear_delta = glam::Vec3::new(0.0, 0.0, BALL_GRAVITY_Z * frame.dt.max(0.0));
        let residual_linear_impulse =
            ball.velocity() - previous_ball_velocity - expected_linear_delta;
        residual_linear_impulse.length()
    }

    fn classify_touch(
        height_band: PlayerVerticalBand,
        surface: TouchSurface,
        dodge_state: TouchDodgeState,
        ball_speed_change: f32,
        controlled_touch_kind: Option<BallCarryKind>,
    ) -> TouchClassification {
        let kind = if controlled_touch_kind.is_some()
            || ball_speed_change <= SOFT_TOUCH_BALL_SPEED_CHANGE_THRESHOLD
        {
            TouchKind::Control
        } else if ball_speed_change < HARD_TOUCH_BALL_SPEED_CHANGE_THRESHOLD {
            TouchKind::MediumHit
        } else {
            TouchKind::HardHit
        };

        TouchClassification {
            kind,
            height_band,
            surface,
            dodge_state,
        }
    }

    fn height_band_for_touch(sample: Option<&PlayerVerticalSample>) -> PlayerVerticalBand {
        let Some(sample) = sample else {
            return PlayerVerticalBand::Ground;
        };

        if sample.height < AERIAL_TOUCH_MIN_PLAYER_Z {
            PlayerVerticalBand::Ground
        } else {
            sample.band
        }
    }

    fn surface_for_touch(
        arena: &ArenaGeometry,
        player_rigid_body: Option<&boxcars::RigidBody>,
        fallback_position: Option<glam::Vec3>,
        height_band: PlayerVerticalBand,
    ) -> TouchSurface {
        if player_is_on_wall_surface(arena, player_rigid_body, fallback_position) {
            TouchSurface::Wall
        } else if height_band.is_grounded() {
            TouchSurface::Ground
        } else {
            TouchSurface::Air
        }
    }

    fn controlled_touch_kind(
        arena: &ArenaGeometry,
        ball_shape: &BallShape,
        ball: &BallFrameState,
        players: &PlayerFrameState,
        player_id: &PlayerId,
    ) -> Option<BallCarryKind> {
        let ball = ball.sample()?;
        players
            .players
            .iter()
            .find(|player| &player.player_id == player_id)
            .and_then(|player| {
                BallCarryCalculator::carry_frame_sample(arena, ball_shape, player, ball)
                    .map(|sample| sample.kind)
            })
    }

    fn player_rigid_body<'a>(
        players: &'a PlayerFrameState,
        player_id: &PlayerId,
    ) -> Option<&'a boxcars::RigidBody> {
        players
            .player(player_id)
            .and_then(|player| player.rigid_body.as_ref())
    }

    fn player_position(players: &PlayerFrameState, player_id: &PlayerId) -> Option<glam::Vec3> {
        players.player(player_id).and_then(PlayerSample::position)
    }

    fn player_dodge_active(players: &PlayerFrameState, player_id: &PlayerId) -> bool {
        players
            .players
            .iter()
            .find(|player| &player.player_id == player_id)
            .is_some_and(|player| player.dodge_active)
    }

    fn teammate_positions(
        players: &PlayerFrameState,
        player_id: &PlayerId,
        is_team_0: bool,
    ) -> Vec<glam::Vec3> {
        players
            .players
            .iter()
            .filter(|player| player.is_team_0 == is_team_0 && &player.player_id != player_id)
            .filter_map(PlayerSample::position)
            .collect()
    }

    #[allow(clippy::too_many_arguments)]
    fn apply_touch_events(
        &mut self,
        frame: &FrameInfo,
        ball: &BallFrameState,
        players: &PlayerFrameState,
        vertical_state: &PlayerVerticalState,
        rotation: &RotationCalculator,
        touch_events: &[TouchEvent],
        fifty_fifty_state: &FiftyFiftyState,
    ) {
        let ball_speed_change = Self::ball_speed_change(frame, ball, self.previous_ball_velocity);
        let contested_frame = touch_events.iter().any(|touch| touch.team_is_team_0)
            && touch_events.iter().any(|touch| !touch.team_is_team_0);

        for touch_event in touch_events {
            let Some(player_id) = touch_event.player.as_ref() else {
                continue;
            };
            let height_band = Self::height_band_for_touch(vertical_state.sample(player_id));
            let surface = Self::surface_for_touch(
                &self.arena,
                Self::player_rigid_body(players, player_id),
                touch_event.player_position.as_ref().map(vec_to_glam),
                height_band,
            );
            let dodge_state = TouchDodgeState::from_dodge_active(
                touch_event.dodge_contact || Self::player_dodge_active(players, player_id),
            );
            let controlled_touch_kind =
                Self::controlled_touch_kind(&self.arena, &self.ball, ball, players, player_id);
            let (role, play_depth) = rotation.current_role_and_depth(player_id);
            let classification = Self::classify_touch(
                height_band,
                surface,
                dodge_state,
                ball_speed_change,
                controlled_touch_kind,
            );
            let contested = contested_frame
                || fifty_fifty_state
                    .active_event
                    .as_ref()
                    .is_some_and(|active| {
                        fifty_fifty_involves_player(active, player_id, touch_event.team_is_team_0)
                    });
            let teammate_positions =
                Self::teammate_positions(players, player_id, touch_event.team_is_team_0);
            let possession_resolution = self
                .control_follow
                .observe_touch(player_id, touch_event.time);
            self.apply_possession_resolution(possession_resolution);
            // This new touch ends the previous touch's free flight; resolve its
            // shot projection from the settled trajectory shortly before now.
            let shot_resolution = self.shot_projection.observe_touch(touch_event.time);
            self.apply_shot_projection_resolution(shot_resolution);
            let resolution = self.intention_classifier.classify(
                touch_event,
                player_id,
                &TouchIntentionFrameContext {
                    ball_position: ball.position(),
                    ball_velocity: ball.velocity(),
                    previous_ball_position: self.previous_ball_position,
                    previous_ball_velocity: self.previous_ball_velocity,
                    teammate_positions: &teammate_positions,
                    contested,
                },
            );
            let tags = TouchClassificationEvent::classification_tags(
                classification.kind.as_label_value(),
                classification.height_band.as_label().value,
                classification.surface.as_label_value(),
                classification.dodge_state.as_label_value(),
                resolution.action.map(TouchAction::as_label_value),
                resolution.first_touch,
                resolution.contested,
            );
            let event = TouchClassificationEvent {
                touch_id: touch_event.touch_id,
                time: touch_event.time,
                frame: touch_event.frame,
                sample_time: frame.time,
                sample_frame: frame.frame_number,
                player: player_id.clone(),
                player_position: touch_event
                    .player_position
                    .map(|position| vec_to_glam(&position).to_array())
                    .or_else(|| {
                        Self::player_position(players, player_id)
                            .map(|position| position.to_array())
                    }),
                ball_position: ball.position().map(|position| position.to_array()),
                is_team_0: touch_event.team_is_team_0,
                tags,
                role,
                play_depth,
                ball_speed_change,
                ball_movement: None,
            };
            let touch_index = self.events.len();
            let event_time = event.time;
            self.events.push(event);
            self.note_changed_time(event_time);
            self.active_touch_index_by_player
                .insert(player_id.clone(), touch_index);
            // The dodge byte often lags the hit by a frame or two; if this touch
            // looked dodge-less, keep watching the toucher's dodge component so a
            // flip-into-ball contact still gets recognized once it activates.
            if matches!(classification.dodge_state, TouchDodgeState::NoDodge) {
                self.pending_dodge_upgrades.push(PendingDodgeUpgrade {
                    touch_index,
                    player_id: player_id.clone(),
                    touch_time: touch_event.time,
                    touch_sample_frame: frame.frame_number,
                });
            }
            // Watch the possession outcome for the looser, recoverable touches —
            // passes, clears, booms, and action-less loose pokes — but not shots
            // or saves, which are not possession plays.
            if resolution
                .action
                .is_none_or(TouchAction::watches_possession)
            {
                self.control_follow
                    .open(touch_index, player_id, touch_event.time);
            }
            // Every touch is a potential shot whose touch-frame trajectory was
            // sampled before the impulse finished landing; watch its free flight
            // and upgrade from the settled trajectory if it turns out goalward.
            self.shot_projection
                .open(touch_index, touch_event.team_is_team_0, touch_event.time);
        }
    }

    /// Apply a closed control-follow window: tag the touch's possession outcome
    /// (control or advance) when the toucher kept the ball (stayed with it, or
    /// won the follow-up touch). The action tag is left untouched, so a
    /// recovered boom stays a boom.
    fn apply_possession_resolution(&mut self, resolution: Option<PossessionResolution>) {
        let Some(resolution) = resolution else {
            return;
        };
        let Some(possession) = resolution.possession else {
            return;
        };
        if let Some(event) = self.events.get_mut(resolution.touch_index) {
            let time = event.time;
            event.set_tag("possession", possession.as_label_value());
            self.note_changed_time(time);
        }
    }

    /// Apply a closed shot-projection window: a settled free-flight trajectory
    /// that crosses the opponent goal mouth upgrades the touch's action to a
    /// shot. Goes through the action-rank gate, so it never rewrites a higher
    /// action (an outcome-confirmed shot, or a save). `contested` is an
    /// independent tag, so a contested touch that flew in still becomes a shot.
    fn apply_shot_projection_resolution(&mut self, resolution: Option<ShotProjectionResolution>) {
        let Some(resolution) = resolution else {
            return;
        };
        if !resolution.is_shot {
            return;
        }
        self.raise_action(resolution.touch_index, TouchAction::Shot);
    }

    /// Raise a touch's action tag to `target` only when `target` outranks the
    /// current action, so retroactive upgrades never downgrade a touch's action.
    fn raise_action(&mut self, touch_index: usize, target: TouchAction) {
        let target_label = target.as_label_value();
        let should_raise = self.events.get(touch_index).is_some_and(|event| {
            action_rank(Some(target_label)) > action_rank(event.tag("action"))
        });
        if should_raise && let Some(event) = self.events.get_mut(touch_index) {
            let time = event.time;
            event.set_tag("action", target_label);
            self.note_changed_time(time);
        }
    }

    /// Promote the toucher's most recent touch to `target` from an
    /// outcome-authoritative signal (a replay shot/save stat event, or a scored
    /// goal), matching by player within `window` of `signal_time`.
    fn confirm_outcome_action(
        &mut self,
        player: &PlayerId,
        signal_time: f32,
        window: f32,
        target: TouchAction,
    ) {
        let Some(&touch_index) = self.active_touch_index_by_player.get(player) else {
            return;
        };
        let Some(event) = self.events.get(touch_index) else {
            return;
        };
        if signal_time < event.time || signal_time - event.time > window {
            return;
        }
        self.raise_action(touch_index, target);
    }

    /// Upgrade the scorer's most recent touch to a shot for each goal observed
    /// this frame. The touch that scores is a shot regardless of what its
    /// at-touch trajectory projection read.
    fn confirm_goal_shots(&mut self, events_state: &FrameEventsState) {
        for goal in &events_state.goal_events {
            let Some(scorer) = goal.player.as_ref() else {
                continue;
            };
            self.confirm_outcome_action(
                scorer,
                goal.time,
                GOAL_SHOT_ATTRIBUTION_WINDOW_SECONDS,
                TouchAction::Shot,
            );
        }
    }

    /// Attach replay-reported shot/save stat events that land *after* the touch
    /// they describe. The classifier matches stat events that precede the touch;
    /// this covers the common case where the counter increment replicates a
    /// fraction of a second after the touch (so the touch was already emitted).
    fn confirm_stat_event_actions(&mut self, events_state: &FrameEventsState) {
        for stat in &events_state.player_stat_events {
            let target = match stat.kind {
                PlayerStatEventKind::Shot => TouchAction::Shot,
                PlayerStatEventKind::Save => TouchAction::Save,
                PlayerStatEventKind::Assist => continue,
            };
            self.confirm_outcome_action(
                &stat.player,
                stat.time,
                STAT_EVENT_OUTCOME_WINDOW_SECONDS,
                target,
            );
        }
    }

    /// Re-examine recent `no_dodge` touches against this frame's dodge state.
    /// The dodge component's active byte frequently replicates a frame or two
    /// after the ball-hit it caused, so a flip-into-ball contact can be sampled
    /// on the one frame where the flag has not yet flipped on. Any pending touch
    /// whose toucher is now dodging within [`DODGE_LAG_TOLERANCE_SECONDS`] is
    /// upgraded to a dodge contact; entries that age out are dropped. On
    /// lag-free input the dodge must instead appear within a tick or two of the
    /// touch with the car still against the ball.
    fn advance_dodge_upgrades(
        &mut self,
        frame: &FrameInfo,
        ball: &BallFrameState,
        players: &PlayerFrameState,
    ) {
        if self.pending_dodge_upgrades.is_empty() {
            return;
        }

        let mut resolved = Vec::new();
        let ball_shape = self.ball;
        self.pending_dodge_upgrades.retain(|pending| {
            let lag_free = self.dodge_active_lag_free
                || self.locally_simulated_dodge_player.as_ref() == Some(&pending.player_id);
            let elapsed = frame.time - pending.touch_time;
            let in_window = if lag_free {
                frame
                    .frame_number
                    .saturating_sub(pending.touch_sample_frame)
                    <= LAG_FREE_DODGE_START_MAX_FRAMES
                    && elapsed <= LAG_FREE_DODGE_START_MAX_SECONDS
            } else {
                elapsed <= DODGE_LAG_TOLERANCE_SECONDS
            };
            if !in_window {
                return false;
            }
            if Self::player_dodge_active(players, &pending.player_id) {
                if !lag_free
                    || Self::player_in_ball_contact(&ball_shape, ball, players, &pending.player_id)
                {
                    resolved.push(pending.touch_index);
                }
                return false;
            }
            true
        });
        for touch_index in resolved {
            if let Some(event) = self.events.get_mut(touch_index) {
                let time = event.time;
                event.set_tag("dodge_state", TouchDodgeState::Dodge.as_label_value());
                self.note_changed_time(time);
            }
        }
    }

    fn player_in_ball_contact(
        ball_shape: &BallShape,
        ball: &BallFrameState,
        players: &PlayerFrameState,
        player_id: &PlayerId,
    ) -> bool {
        let Some(ball_position) = ball.position() else {
            return false;
        };
        players
            .players
            .iter()
            .find(|player| &player.player_id == player_id)
            .and_then(|player| {
                let body = player.rigid_body.as_ref()?;
                car_hitbox_ball_shape_contact_gap(ball_shape, ball_position, body, player.hitbox)
            })
            .is_some_and(|gap| gap <= TouchCandidateScoring::DEFAULT.relaxed_contact_gap_threshold)
    }

    /// Feed this frame's ball and toucher samples to any open control-follow
    /// window and apply its resolution once it ages out.
    fn advance_control_follow(
        &mut self,
        frame: &FrameInfo,
        ball: &BallFrameState,
        players: &PlayerFrameState,
    ) {
        let Some(window_player) = self.control_follow.window_player().cloned() else {
            return;
        };
        let player_sample = players
            .players
            .iter()
            .find(|player| player.player_id == window_player);
        let resolution = self.control_follow.advance(
            frame,
            ball.position(),
            ball.velocity(),
            player_sample.and_then(PlayerSample::position),
            player_sample.and_then(PlayerSample::velocity),
        );
        self.apply_possession_resolution(resolution);
    }

    /// Feed this frame's free-flight ball sample to any open shot-projection
    /// window and apply its resolution once it ages out.
    fn advance_shot_projection(&mut self, frame: &FrameInfo, ball: &BallFrameState) {
        let resolution = self
            .shot_projection
            .advance(frame, ball.position(), ball.velocity());
        self.apply_shot_projection_resolution(resolution);
    }

    #[allow(clippy::too_many_arguments)]
    fn apply_ball_movement_credit(
        &mut self,
        frame: usize,
        time: f32,
        duration: f32,
        player_id: &PlayerId,
        team_is_team_0: bool,
        delta: glam::Vec3,
        travel_distance: f32,
    ) {
        let team_forward_sign = if team_is_team_0 { 1.0 } else { -1.0 };
        let advance_distance = delta.y * team_forward_sign;
        let (advance_distance, retreat_distance) = if advance_distance >= 0.0 {
            (advance_distance, 0.0)
        } else {
            (0.0, -advance_distance)
        };
        let movement = TouchBallMovement {
            start_time: time,
            start_frame: frame,
            end_time: time,
            end_frame: frame,
            duration,
            travel_distance,
            advance_distance,
            retreat_distance,
            finalized: false,
        };
        self.record_ball_movement_credit(player_id, movement);
    }

    fn record_ball_movement_credit(&mut self, player_id: &PlayerId, movement: TouchBallMovement) {
        let Some(&touch_index) = self.active_touch_index_by_player.get(player_id) else {
            return;
        };
        let pending_index = self
            .ball_movement
            .in_flight()
            .first()
            .map(|pending| pending.touch_index);

        if pending_index == Some(touch_index) {
            // Same touch still in flight: fold this frame's travel into it.
            let merged = {
                let pending = self
                    .ball_movement
                    .in_flight_mut()
                    .first_mut()
                    .expect("pending credit present");
                pending.movement.absorb_delta(movement);
                pending.movement.clone()
            };
            if let Some(event) = self.events.get_mut(touch_index) {
                let time = event.time;
                event.ball_movement = Some(merged);
                self.note_changed_time(time);
            }
            return;
        }

        // A different touch (or none) is in flight: supersede the old credit and
        // arm a fresh one for this touch.
        if pending_index.is_some() {
            let finalized = self.ball_movement.finalize_all(FinalizeReason::Superseded);
            self.write_finalized_ball_movement(finalized);
        }
        if let Some(event) = self.events.get_mut(touch_index) {
            let time = event.time;
            event.ball_movement = Some(movement.clone());
            self.note_changed_time(time);
        }
        self.ball_movement.arm(PendingTouchBallMovementCredit {
            touch_index,
            movement,
        });
    }

    fn resolved_fifty_fifty_winner(event: &FiftyFiftyEvent) -> Option<(&PlayerId, bool)> {
        let winning_team_is_team_0 = event.winning_team_is_team_0?;
        let player = if winning_team_is_team_0 {
            event.team_zero_player.as_ref()
        } else {
            event.team_one_player.as_ref()
        }?;
        Some((player, winning_team_is_team_0))
    }

    fn buffer_fifty_fifty_movement(
        &mut self,
        start_frame: usize,
        delta: glam::Vec3,
        travel_distance: f32,
    ) {
        let pending = self
            .pending_fifty_fifty_movement
            .get_or_insert(PendingFiftyFiftyMovement {
                start_frame,
                travel_distance: 0.0,
                y_delta: 0.0,
            });
        if pending.start_frame != start_frame {
            *pending = PendingFiftyFiftyMovement {
                start_frame,
                travel_distance: 0.0,
                y_delta: 0.0,
            };
        }
        pending.travel_distance += travel_distance;
        pending.y_delta += delta.y;
    }

    fn flush_fifty_fifty_movement(&mut self, event: &FiftyFiftyEvent) {
        let Some(pending) = self.pending_fifty_fifty_movement.take() else {
            return;
        };
        if pending.start_frame != event.start_frame {
            return;
        }
        let Some((player_id, team_is_team_0)) = Self::resolved_fifty_fifty_winner(event) else {
            return;
        };

        let team_forward_sign = if team_is_team_0 { 1.0 } else { -1.0 };
        let advance_distance = pending.y_delta * team_forward_sign;
        let (advance_distance, retreat_distance) = if advance_distance >= 0.0 {
            (advance_distance, 0.0)
        } else {
            (0.0, -advance_distance)
        };
        let movement = TouchBallMovement {
            start_time: event.start_time,
            start_frame: event.start_frame,
            end_time: event.resolve_time,
            end_frame: event.resolve_frame,
            duration: (event.resolve_time - event.start_time).max(0.0),
            travel_distance: pending.travel_distance,
            advance_distance,
            retreat_distance,
            finalized: false,
        };
        self.flush_pending_ball_movement_credit();
        self.record_ball_movement_credit(player_id, movement);
        self.flush_pending_ball_movement_credit();
    }

    fn credit_ball_movement(
        &mut self,
        frame: &FrameInfo,
        ball: &BallFrameState,
        possession_state: &PossessionState,
        fifty_fifty_state: &FiftyFiftyState,
        is_live_play: bool,
    ) {
        let current_ball_position = ball.position();
        if !is_live_play {
            self.finalize_ball_movement_at_boundary(Boundary::LivePlayEnded);
            self.previous_ball_position = current_ball_position;
            self.pending_fifty_fifty_movement = None;
            return;
        }

        let Some(current_ball_position) = current_ball_position else {
            self.flush_pending_ball_movement_credit();
            self.previous_ball_position = None;
            self.pending_fifty_fifty_movement = None;
            return;
        };
        let Some(previous_ball_position) = self.previous_ball_position else {
            self.previous_ball_position = Some(current_ball_position);
            return;
        };
        self.previous_ball_position = Some(current_ball_position);

        let delta = current_ball_position - previous_ball_position;
        let travel_distance = delta.length();
        if travel_distance <= f32::EPSILON {
            return;
        }

        if let Some(active_event) = fifty_fifty_state.active_event.as_ref() {
            self.flush_pending_ball_movement_credit();
            self.buffer_fifty_fifty_movement(active_event.start_frame, delta, travel_distance);
            return;
        }

        if let Some(event) = fifty_fifty_state.resolved_events.last() {
            self.buffer_fifty_fifty_movement(event.start_frame, delta, travel_distance);
            self.flush_fifty_fifty_movement(event);
            return;
        }

        self.pending_fifty_fifty_movement = None;

        let (Some(player_id), Some(team_is_team_0)) = (
            possession_state.active_player_before_sample.as_ref(),
            possession_state.active_team_before_sample,
        ) else {
            self.flush_pending_ball_movement_credit();
            return;
        };

        self.apply_ball_movement_credit(
            frame.frame_number,
            frame.time,
            frame.dt,
            player_id,
            team_is_team_0,
            delta,
            travel_distance,
        );
    }

    #[allow(clippy::too_many_arguments)]
    pub fn update(
        &mut self,
        frame: &FrameInfo,
        ball: &BallFrameState,
        players: &PlayerFrameState,
        vertical_state: &PlayerVerticalState,
        rotation: &RotationCalculator,
        touch_state: &TouchState,
        possession_state: &PossessionState,
        fifty_fifty_state: &FiftyFiftyState,
        events_state: &FrameEventsState,
        live_play_state: &LivePlayState,
    ) -> SubtrActorResult<()> {
        self.events.begin_update();
        self.earliest_changed_time = None;
        // The kickoff contact itself starts live play; a sampled feed can see it
        // before the ball-hit flag that ends the kickoff phase.
        self.kickoff_contact_seen = live_play_state.gameplay_phase
            == GameplayPhase::KickoffWaitingForTouch
            && (self.kickoff_contact_seen || !touch_state.touch_events.is_empty());
        let is_live_play = live_play_state.is_live_play || self.kickoff_contact_seen;
        if is_live_play
            || (live_play_state.gameplay_phase == GameplayPhase::PostGoal
                && !touch_state.touch_events.is_empty())
        {
            self.intention_classifier
                .begin_frame(frame, &events_state.player_stat_events);
            self.apply_touch_events(
                frame,
                ball,
                players,
                vertical_state,
                rotation,
                &touch_state.touch_events,
                fifty_fifty_state,
            );
        }
        // A contact coalesced with the score is eligible to be the scorer's last shot.
        self.confirm_goal_shots(events_state);
        if !is_live_play {
            self.finalize_ball_movement_at_boundary(Boundary::LivePlayEnded);
            self.previous_ball_velocity = ball.velocity();
            self.previous_ball_position = ball.position();
            self.pending_fifty_fifty_movement = None;
            self.pending_dodge_upgrades.clear();
            self.intention_classifier.reset();
            let resolution = self.control_follow.flush();
            self.apply_possession_resolution(resolution);
            let shot_resolution = self.shot_projection.flush();
            self.apply_shot_projection_resolution(shot_resolution);
            return Ok(());
        }
        // Replay shot/save stat events that land after their touch (the common
        // case) are attached here; the classifier handles ones that precede it.
        self.confirm_stat_event_actions(events_state);
        self.advance_dodge_upgrades(frame, ball, players);
        self.advance_control_follow(frame, ball, players);
        self.advance_shot_projection(frame, ball);
        self.credit_ball_movement(
            frame,
            ball,
            possession_state,
            fifty_fifty_state,
            is_live_play,
        );
        self.previous_ball_velocity = ball.velocity();

        Ok(())
    }
}

#[cfg(test)]
#[path = "touch_tests.rs"]
mod tests;
