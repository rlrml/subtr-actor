use crate::util::hash::{HashMap, HashSet};
use std::collections::BTreeSet;

use super::*;
use crate::stats::accumulators::*;
use crate::stats::calculators::*;
use crate::{BOOST_MAX_AMOUNT, PlayerId, SubtrActorResult};

/// Aggregated per-stat accumulators forming the incremental stats projection.
#[derive(Debug, Clone, Default)]
pub struct StatsProjectionState {
    pub core: CoreStatsAccumulator,
    pub backboard: BackboardStatsAccumulator,
    pub ceiling_shot: CeilingShotStatsAccumulator,
    pub wall_aerial: WallAerialStatsAccumulator,
    pub wall_aerial_shot: WallAerialShotStatsAccumulator,
    pub double_tap: DoubleTapStatsAccumulator,
    pub one_timer: OneTimerStatsAccumulator,
    pub pass: PassStatsAccumulator,
    pub fifty_fifty: FiftyFiftyStatsAccumulator,
    pub kickoff: KickoffStatsAccumulator,
    pub possession: PossessionStatsAccumulator,
    pub ball_half: BallHalfStatsAccumulator,
    pub ball_third: BallThirdStatsAccumulator,
    pub territorial_pressure: TerritorialPressureStatsAccumulator,
    pub rotation: RotationStatsAccumulator,
    pub rush: RushStatsAccumulator,
    pub touch: TouchStatsAccumulator,
    pub whiff: WhiffStatsAccumulator,
    pub wavedash: WavedashStatsAccumulator,
    pub speed_flip: SpeedFlipStatsAccumulator,
    pub half_flip: HalfFlipStatsAccumulator,
    pub flick: FlickStatsAccumulator,
    pub dodge_reset: DodgeResetStatsAccumulator,
    pub flip_reset: FlipResetStatsAccumulator,
    pub ball_carry: BallCarryStatsAccumulator,
    pub boost: BoostStatsAccumulator,
    pub bump: BumpStatsAccumulator,
    pub half_volley: HalfVolleyStatsAccumulator,
    pub pinch: PinchStatsAccumulator,
    pub movement: MovementStatsAccumulator,
    pub positioning: PositioningStatsAccumulator,
    pub powerslide: PowerslideStatsAccumulator,
    pub demo: DemoStatsAccumulator,
    pub center: CenterStatsAccumulator,
    pub controlled_play: ControlledPlayStatsAccumulator,
    pub expected_goals: ExpectedGoalsStatsAccumulator,
}

#[derive(Debug, Clone, Default)]
struct PowerslideProjectionState {
    active_players: HashMap<PlayerId, bool>,
    player_teams: HashMap<PlayerId, bool>,
}

impl PowerslideProjectionState {
    fn apply_frame(
        &mut self,
        stats: &mut PowerslideStatsAccumulator,
        frame: &FrameInfo,
        events: &[PowerslideEvent],
        counts_toward_motion: bool,
    ) {
        let mut has_started_this_frame = false;
        for event in events {
            if let Some(team) = self.player_teams.get_mut(&event.player) {
                *team = event.is_team_0;
            } else {
                self.player_teams
                    .insert(event.player.clone(), event.is_team_0);
            }
            if event.active {
                stats.apply_sample(
                    &event.player,
                    event.is_team_0,
                    true,
                    false,
                    frame.dt,
                    counts_toward_motion,
                );
                if let Some(active) = self.active_players.get_mut(&event.player) {
                    *active = true;
                } else {
                    self.active_players.insert(event.player.clone(), true);
                }
                has_started_this_frame = true;
            } else if let Some(active) = self.active_players.get_mut(&event.player) {
                *active = false;
            } else {
                self.active_players.insert(event.player.clone(), false);
            }
        }

        for (player_id, &active) in &self.active_players {
            if !active {
                continue;
            }
            if has_started_this_frame
                && events
                    .iter()
                    .any(|event| event.active && &event.player == player_id)
            {
                continue;
            }
            let Some(is_team_0) = self.player_teams.get(player_id).copied() else {
                continue;
            };
            stats.apply_sample(
                player_id,
                is_team_0,
                true,
                true,
                frame.dt,
                counts_toward_motion,
            );
        }
    }
}

/// Incrementally maintained movement-stats projection.
///
/// The movement calculator coalesces samples into a small set of in-progress
/// *pending* events (one per active player) that keep mutating until a player's
/// classification changes, at which point they finalize into the immutable,
/// append-only committed stream. The published per-frame snapshot has to
/// reflect committed + pending, but re-accumulating the entire committed
/// history every frame is O(n^2) over a replay and stalls on long,
/// movement-heavy replays.
///
/// Instead, each committed event is folded into a persistent `base` exactly
/// once (tracked by `committed_cursor`), and the bounded pending set is overlaid
/// on a clone of that base to produce the frame snapshot. `MovementStats`
/// accumulation is purely additive, so this is identical to a full rebuild while
/// keeping per-frame work proportional to (newly committed events + players).
#[derive(Debug, Clone, Default)]
struct IncrementalMovementProjection {
    base: MovementStatsAccumulator,
    committed_cursor: usize,
    /// Total committed events folded into `base` over this projection's
    /// lifetime. Tests assert this stays equal to the committed event count
    /// (each folded exactly once), which is what distinguishes the incremental
    /// fold from the previous quadratic per-frame rebuild.
    #[cfg(test)]
    committed_folds: usize,
}

impl IncrementalMovementProjection {
    /// Fold any newly committed events into `base`, then materialize `base`
    /// plus the (bounded) pending overlay in place into `dst`.
    fn project_into<'a>(
        &mut self,
        committed: &[MovementEvent],
        pending: impl IntoIterator<Item = &'a MovementEvent>,
        dst: &mut MovementStatsAccumulator,
    ) {
        for event in committed.get(self.committed_cursor..).unwrap_or(&[]) {
            self.base.apply_event(event);
            #[cfg(test)]
            {
                self.committed_folds += 1;
            }
        }
        self.committed_cursor = committed.len();

        dst.copy_from(&self.base);
        for event in pending {
            dst.apply_event(event);
        }
    }

    #[cfg(test)]
    fn project(
        &mut self,
        committed: &[MovementEvent],
        pending: &[MovementEvent],
    ) -> MovementStatsAccumulator {
        let mut snapshot = MovementStatsAccumulator::default();
        self.project_into(committed, pending.iter(), &mut snapshot);
        snapshot
    }
}

/// Incrementally maintained ball-half projection: folds each committed
/// `BallHalfEvent` once into `base` and overlays the single pending span.
#[derive(Debug, Clone, Default)]
struct IncrementalBallHalfProjection {
    base: BallHalfStatsAccumulator,
    committed_cursor: usize,
}

impl IncrementalBallHalfProjection {
    fn project(
        &mut self,
        committed: &[BallHalfEvent],
        pending: Option<&BallHalfEvent>,
    ) -> BallHalfStatsAccumulator {
        for event in committed.get(self.committed_cursor..).unwrap_or(&[]) {
            self.base.apply_event(event);
        }
        self.committed_cursor = committed.len();

        let mut snapshot = self.base.clone();
        if let Some(event) = pending {
            snapshot.apply_event(event);
        }
        snapshot
    }
}

/// Incrementally maintained ball-third projection: folds each committed
/// `BallThirdEvent` once into `base` and overlays the single pending span.
#[derive(Debug, Clone, Default)]
struct IncrementalBallThirdProjection {
    base: BallThirdStatsAccumulator,
    committed_cursor: usize,
}

impl IncrementalBallThirdProjection {
    fn project(
        &mut self,
        committed: &[BallThirdEvent],
        pending: Option<&BallThirdEvent>,
    ) -> BallThirdStatsAccumulator {
        for event in committed.get(self.committed_cursor..).unwrap_or(&[]) {
            self.base.apply_event(event);
        }
        self.committed_cursor = committed.len();

        let mut snapshot = self.base.clone();
        if let Some(event) = pending {
            snapshot.apply_event(event);
        }
        snapshot
    }
}

/// Incrementally maintained territorial-pressure projection: folds each
/// finalized session once into `base` and overlays the at-most-one active
/// session.
#[derive(Debug, Clone, Default)]
struct IncrementalTerritorialPressureProjection {
    base: TerritorialPressureStatsAccumulator,
    committed_cursor: usize,
}

impl IncrementalTerritorialPressureProjection {
    fn project(
        &mut self,
        committed: &[TerritorialPressureEvent],
        active: Option<&TerritorialPressureEvent>,
        tracked_time: f32,
    ) -> TerritorialPressureStatsAccumulator {
        for event in committed.get(self.committed_cursor..).unwrap_or(&[]) {
            self.base.apply_event(event);
        }
        self.committed_cursor = committed.len();

        let mut snapshot = self.base.clone();
        snapshot.set_tracked_time(tracked_time);
        if let Some(event) = active {
            snapshot.apply_event(event);
        }
        snapshot
    }
}

/// Positioning stats over the committed span streams plus the open spans.
///
/// Committed spans are folded into `base` once; the open spans and the
/// distance signal are overlaid on a clone each frame. Every facet writes its
/// own fields, so this equals a full rebuild applied in projection order.
#[derive(Debug, Clone, Default)]
struct IncrementalPositioningProjection {
    base: PositioningStatsAccumulator,
    cursors: [usize; 7],
}

impl IncrementalPositioningProjection {
    fn project_into(
        &mut self,
        positioning: &PositioningCalculator,
        dst: &mut PositioningStatsAccumulator,
    ) {
        let base = &mut self.base;
        let [
            activity,
            field_third,
            field_half,
            ball_depth,
            depth_role,
            proximity,
            shadow,
        ] = &mut self.cursors;
        for event in events_since(activity, positioning.activity_spans().events()) {
            base.apply_activity_event(event);
        }
        for event in events_since(field_third, positioning.field_third_spans().events()) {
            base.apply_field_third_event(event);
        }
        for event in events_since(field_half, positioning.field_half_spans().events()) {
            base.apply_field_half_event(event);
        }
        for event in events_since(ball_depth, positioning.ball_depth_spans().events()) {
            base.apply_ball_depth_event(event);
        }
        for event in events_since(depth_role, positioning.depth_role_spans().events()) {
            base.apply_depth_role_event(event);
        }
        for event in events_since(proximity, positioning.ball_proximity_spans().events()) {
            base.apply_ball_proximity_event(event);
        }
        for event in events_since(shadow, positioning.shadow_defense_spans().events()) {
            base.apply_shadow_defense_event(event);
        }

        dst.copy_from(&self.base);
        for event in positioning.activity_spans().open_events_slice() {
            dst.apply_activity_event(event);
        }
        for event in positioning.field_third_spans().open_events_slice() {
            dst.apply_field_third_event(event);
        }
        for event in positioning.field_half_spans().open_events_slice() {
            dst.apply_field_half_event(event);
        }
        for event in positioning.ball_depth_spans().open_events_slice() {
            dst.apply_ball_depth_event(event);
        }
        for event in positioning.depth_role_spans().open_events_slice() {
            dst.apply_depth_role_event(event);
        }
        for event in positioning.ball_proximity_spans().open_events_slice() {
            dst.apply_ball_proximity_event(event);
        }
        for event in positioning.shadow_defense_spans().open_events_slice() {
            dst.apply_shadow_defense_event(event);
        }
        for (player, signal) in positioning.signals() {
            dst.apply_signal(player, signal);
        }
    }
}

/// Rotation stats over committed role spans and first-man changes plus the
/// open role spans. Role spans and first-man changes write disjoint fields, so
/// folding them interleaved equals the full rebuild.
#[derive(Debug, Clone, Default)]
struct IncrementalRotationProjection {
    base: Option<RotationStatsAccumulator>,
    role_cursor: usize,
    first_man_change_cursor: usize,
}

impl IncrementalRotationProjection {
    fn project_into(&mut self, rotation: &RotationCalculator, dst: &mut RotationStatsAccumulator) {
        let base = self.base.get_or_insert_with(|| {
            RotationStatsAccumulator::with_first_man_stint_end_grace_seconds(
                rotation.config().first_man_stint_end_grace_seconds,
            )
        });
        for event in events_since(&mut self.role_cursor, rotation.role_spans().events()) {
            base.apply_role_event(event);
        }
        for event in events_since(
            &mut self.first_man_change_cursor,
            rotation.first_man_change_events(),
        ) {
            base.apply_first_man_change_event(event);
        }
        dst.copy_from(base);
        for event in rotation.role_spans().open_events_slice() {
            dst.apply_role_event(event);
        }
    }
}

fn events_since<'a, E>(cursor: &mut usize, events: &'a [E]) -> &'a [E] {
    let start = (*cursor).min(events.len());
    *cursor = events.len();
    &events[start..]
}

/// Incrementally maintained touch-stats projection.
///
/// `TouchCalculator` retroactively updates a small bounded set of recent
/// touches in place (pending dodge-lag, control-follow, shot-projection,
/// outcome shot/save confirmation, and active ball-movement credit). Once a
/// touch leaves `TouchCalculator::mutable_event_indices()` (and no earlier
/// touch by the same player is still mutable), it is folded once into `base`
/// and never re-folded. Each frame clones `base`, refreshes recency timers
/// against the latest live frame (freezing timers and `is_last_touch` during
/// non-live stoppages to match JS event derivation), and overlays the small
/// deferred set in chronological order.
#[derive(Debug, Clone, Default)]
struct IncrementalTouchProjection {
    base: TouchStatsAccumulator,
    next_event_index: usize,
    deferred_indices: BTreeSet<usize>,
    last_live_frame: Option<FrameInfo>,
    #[cfg(test)]
    base_folds: usize,
}

impl IncrementalTouchProjection {
    #[cfg(test)]
    fn project(
        &mut self,
        events: &[TouchClassificationEvent],
        mutable_indices: &BTreeSet<usize>,
        frame: &FrameInfo,
        live_play: bool,
    ) -> TouchStatsAccumulator {
        self.fold(events, mutable_indices, frame, live_play);
        let mut snapshot = TouchStatsAccumulator::default();
        self.snapshot_into(events, frame, live_play, &mut snapshot);
        snapshot
    }

    fn has_pending_work(&self, events_len: usize) -> bool {
        !self.deferred_indices.is_empty() || self.next_event_index < events_len
    }

    fn sample_frame<'a>(&'a self, frame: &'a FrameInfo, live_play: bool) -> &'a FrameInfo {
        if live_play {
            frame
        } else {
            self.last_live_frame.as_ref().unwrap_or(frame)
        }
    }

    fn record_live_frame(&mut self, frame: &FrameInfo, live_play: bool) {
        if live_play {
            self.last_live_frame = Some(frame.clone());
        }
    }

    /// Folds settled touches into `base`. Runs every frame because each fold
    /// samples the frame it happens on.
    fn fold(
        &mut self,
        events: &[TouchClassificationEvent],
        mutable_indices: &BTreeSet<usize>,
        frame: &FrameInfo,
        live_play: bool,
    ) {
        self.record_live_frame(frame, live_play);
        if !self.has_pending_work(events.len()) {
            return;
        }
        let sample_frame = self.sample_frame(frame, live_play).clone();
        let sample_frame = &sample_frame;

        for index in self.next_event_index..events.len() {
            self.deferred_indices.insert(index);
        }
        self.next_event_index = events.len();

        let mut blocked_players = HashSet::<&PlayerId>::default();
        let mut still_deferred = BTreeSet::new();
        for &index in &self.deferred_indices {
            let Some(event) = events.get(index) else {
                continue;
            };
            if mutable_indices.contains(&index) || blocked_players.contains(&event.player) {
                blocked_players.insert(&event.player);
                still_deferred.insert(index);
            } else {
                self.base.apply_touch_event(event, sample_frame);
                #[cfg(test)]
                {
                    self.base_folds += 1;
                }
            }
        }
        self.deferred_indices = still_deferred;
    }

    fn snapshot_into(
        &self,
        events: &[TouchClassificationEvent],
        frame: &FrameInfo,
        live_play: bool,
        dst: &mut TouchStatsAccumulator,
    ) {
        let sample_frame = self.sample_frame(frame, live_play);
        dst.copy_from(&self.base);
        dst.begin_sample(sample_frame);
        for &index in &self.deferred_indices {
            if let Some(event) = events.get(index) {
                dst.apply_touch_event(event, sample_frame);
            }
        }
        dst.set_current_last_touch_player_ref(events.last().map(|event| &event.player));
    }
}

/// Optional per-frame input state for [`StatsProjectionNode`]: whether the
/// node should materialize [`StatsProjectionState`] on this frame.
///
/// Without it, the node materializes on every frame (unless built
/// [`with_final_only_materialization`](StatsProjectionNode::with_final_only_materialization)).
/// A driver that reads the state only on sampled frames passes it alongside
/// the frame input, with `materialize` set on those frames. Events are still
/// folded every frame, so the state read on a materialized frame is identical
/// either way. On other frames, the overlay-based projections (touch,
/// movement, positioning, rotation, ball half/third, territorial pressure,
/// boost) are stale. `finish` always materializes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StatsProjectionMaterialization {
    pub materialize: bool,
}

/// Bitset of builtin stat projections maintained by [`StatsProjectionNode`].
///
/// By default (`ProjectedStatsModules::ALL_DEFAULT`), every standard projection
/// except `EXPECTED_GOALS` is enabled. Callers that only inspect a subset of
/// modules (such as [`crate::StatsCollector::with_builtin_module_names`]) can
/// construct a smaller set so [`StatsProjectionNode::dependencies`] only pulls
/// in the calculators required by those modules.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ProjectedStatsModules(u64);

impl ProjectedStatsModules {
    pub const EMPTY: Self = Self(0);
    pub const CORE: Self = Self(1 << 0);
    pub const BACKBOARD: Self = Self(1 << 1);
    pub const CEILING_SHOT: Self = Self(1 << 2);
    pub const WALL_AERIAL: Self = Self(1 << 3);
    pub const WALL_AERIAL_SHOT: Self = Self(1 << 4);
    pub const DOUBLE_TAP: Self = Self(1 << 5);
    pub const ONE_TIMER: Self = Self(1 << 6);
    pub const PASS: Self = Self(1 << 7);
    pub const FIFTY_FIFTY: Self = Self(1 << 8);
    pub const KICKOFF: Self = Self(1 << 9);
    pub const POSSESSION: Self = Self(1 << 10);
    pub const BALL_HALF: Self = Self(1 << 11);
    pub const BALL_THIRD: Self = Self(1 << 12);
    pub const TERRITORIAL_PRESSURE: Self = Self(1 << 13);
    pub const ROTATION: Self = Self(1 << 14);
    pub const RUSH: Self = Self(1 << 15);
    pub const TOUCH: Self = Self(1 << 16);
    pub const WHIFF: Self = Self(1 << 17);
    pub const WAVEDASH: Self = Self(1 << 18);
    pub const SPEED_FLIP: Self = Self(1 << 19);
    pub const HALF_FLIP: Self = Self(1 << 20);
    pub const FLICK: Self = Self(1 << 21);
    pub const DODGE_RESET: Self = Self(1 << 22);
    pub const FLIP_RESET: Self = Self(1 << 23);
    pub const BALL_CARRY: Self = Self(1 << 24);
    pub const AIR_DRIBBLE: Self = Self(1 << 25);
    pub const BOOST: Self = Self(1 << 26);
    pub const BUMP: Self = Self(1 << 27);
    pub const HALF_VOLLEY: Self = Self(1 << 28);
    pub const PINCH: Self = Self(1 << 29);
    pub const MOVEMENT: Self = Self(1 << 30);
    pub const POSITIONING: Self = Self(1 << 31);
    pub const POWERSLIDE: Self = Self(1 << 32);
    pub const DEMO: Self = Self(1 << 33);
    pub const CENTER: Self = Self(1 << 34);
    pub const CONTROLLED_PLAY: Self = Self(1 << 35);
    pub const EXPECTED_GOALS: Self = Self(1 << 36);

    pub const ALL_DEFAULT: Self = Self((1 << 36) - 1);
    pub const ALL: Self = Self((1 << 37) - 1);

    pub const fn is_empty(self) -> bool {
        self.0 == 0
    }

    pub const fn contains(self, other: Self) -> bool {
        (self.0 & other.0) == other.0
    }

    pub const fn intersects(self, other: Self) -> bool {
        (self.0 & other.0) != 0
    }

    pub const fn union(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }

    pub fn insert(&mut self, other: Self) {
        self.0 |= other.0;
    }

    /// Maps a builtin stats module name to the projection bit(s) it requires.
    ///
    /// Modules whose outputs are read directly from their own calculator node
    /// without touching [`StatsProjectionState`] (such as `*_goal`, `dodge`,
    /// `player_possession`, and `beaten_to_ball`) map to [`Self::EMPTY`].
    pub const fn from_module_name(module_name: &str) -> Self {
        match module_name.as_bytes() {
            b"core" => Self::CORE,
            b"backboard" => Self::BACKBOARD,
            b"ceiling_shot" => Self::CEILING_SHOT,
            b"wall_aerial" => Self::WALL_AERIAL,
            b"wall_aerial_shot" => Self::WALL_AERIAL_SHOT,
            b"center" => Self::CENTER,
            b"double_tap" => Self::DOUBLE_TAP,
            b"one_timer" => Self::ONE_TIMER,
            b"half_volley" => Self::HALF_VOLLEY,
            b"pinch" => Self::PINCH,
            b"pass" => Self::PASS,
            b"fifty_fifty" => Self::FIFTY_FIFTY,
            b"kickoff" => Self::KICKOFF,
            b"possession" => Self::POSSESSION,
            b"ball_half" => Self::BALL_HALF,
            b"ball_third" => Self::BALL_THIRD,
            b"territorial_pressure" => Self::TERRITORIAL_PRESSURE,
            b"rotation" => Self::ROTATION,
            b"rush" => Self::RUSH,
            b"touch" => Self::TOUCH,
            b"whiff" => Self::WHIFF,
            b"wavedash" => Self::WAVEDASH,
            b"speed_flip" => Self::SPEED_FLIP,
            b"half_flip" => Self::HALF_FLIP,
            b"flick" => Self::FLICK,
            b"dodge_reset" => Self::DODGE_RESET,
            b"flip_reset" => Self::FLIP_RESET,
            b"ball_carry" => Self::BALL_CARRY,
            b"controlled_play" => Self::CONTROLLED_PLAY,
            b"air_dribble" => Self::AIR_DRIBBLE,
            b"expected_goals" => Self::EXPECTED_GOALS,
            b"boost" => Self::BOOST,
            b"bump" => Self::BUMP,
            b"movement" => Self::MOVEMENT,
            b"positioning" => Self::POSITIONING,
            b"powerslide" => Self::POWERSLIDE,
            b"demo" => Self::DEMO,
            _ => Self::EMPTY,
        }
    }
}

impl Default for ProjectedStatsModules {
    fn default() -> Self {
        Self::ALL_DEFAULT
    }
}

/// Folds selected mechanic/state calculators' events into per-frame cumulative stat accumulators.
#[derive(Debug, Clone, Default)]
pub struct StatsProjectionNode {
    projected_modules: ProjectedStatsModules,
    final_only: bool,
    state: StatsProjectionState,
    cursors: StatsProjectionCursors,
    movement_projection: IncrementalMovementProjection,
    ball_half_projection: IncrementalBallHalfProjection,
    ball_third_projection: IncrementalBallThirdProjection,
    territorial_pressure_projection: IncrementalTerritorialPressureProjection,
    touch_projection: IncrementalTouchProjection,
    positioning_projection: IncrementalPositioningProjection,
    rotation_projection: IncrementalRotationProjection,
    powerslide: PowerslideProjectionState,
    boost_current_amount_consistency: BoostCurrentAmountConsistencyTracker,
    last_powerslide_sample_frame: Option<usize>,
    last_possession_sample_frame: Option<usize>,
    last_territorial_pressure_sample_frame: Option<usize>,
    /// Live frames awaiting a possession label. Backdated loss means a frame's
    /// owning team is only known once a later touch (or timeout) resolves it, so
    /// these are accumulated when the resolver finalizes the segment that covers
    /// them — not eagerly on the live frame itself.
    possession_frame_buffer: Vec<PossessionFrameSample>,
    territorial_pressure_tracked_time: f32,
    previous_live_play: Option<bool>,
    previous_player_motion: Option<bool>,
}

/// A buffered live frame's possession-zone sample, held until the resolver
/// decides which team (if any) owned the frame.
#[derive(Debug, Clone, Default)]
struct PossessionFrameSample {
    frame: usize,
    dt: f32,
    field_third: Option<String>,
    field_half: Option<String>,
}

#[derive(Debug, Clone, Default)]
struct StatsProjectionCursors {
    core_player: usize,
    core_player_goal_context: usize,
    backboard: usize,
    ceiling_shot: usize,
    wall_aerial: usize,
    wall_aerial_shot: usize,
    double_tap: usize,
    one_timer: usize,
    pass: usize,
    fifty_fifty: usize,
    kickoff: usize,
    rush: usize,
    whiff: usize,
    beaten_to_ball: usize,
    wavedash: usize,
    speed_flip: usize,
    half_flip: usize,
    flick: usize,
    dodge_reset: usize,
    flip_reset: usize,
    dodge_reset_flip_reset_outcome: usize,
    ball_carry: usize,
    air_dribble: usize,
    bump: usize,
    half_volley: usize,
    pinch: usize,
    powerslide: usize,
    demo_timeline: usize,
    center: usize,
    controlled_play: usize,
    expected_goals_touch: usize,
    expected_goals_episode: usize,
}

impl StatsProjectionNode {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn with_projected_modules(projected_modules: ProjectedStatsModules) -> Self {
        Self {
            projected_modules,
            ..Self::default()
        }
    }

    pub fn projected_modules(&self) -> ProjectedStatsModules {
        self.projected_modules
    }

    pub fn with_expected_goals(mut self) -> Self {
        self.projected_modules
            .insert(ProjectedStatsModules::EXPECTED_GOALS);
        self
    }

    /// Only materialize the overlay-based projections (touch, movement,
    /// positioning, rotation, ball half/third, territorial pressure, boost)
    /// in `finish`. Their per-frame values are then stale, so use this only
    /// when the state is read after the replay finishes.
    ///
    /// To read the state on some frames only, pass a
    /// [`StatsProjectionMaterialization`] input state instead.
    pub fn with_final_only_materialization(mut self) -> Self {
        self.final_only = true;
        self
    }

    /// Fold buffered possession frames up to (and including) `end_frame` into the
    /// stats under `label`, the team the resolver assigned them.
    fn drain_possession_buffer_through(&mut self, end_frame: usize, label: &str) {
        let mut drained = 0;
        while drained < self.possession_frame_buffer.len() {
            if self.possession_frame_buffer[drained].frame > end_frame {
                break;
            }
            let (dt, field_third, field_half) = {
                let sample = &self.possession_frame_buffer[drained];
                (
                    sample.dt,
                    sample.field_third.clone(),
                    sample.field_half.clone(),
                )
            };
            self.state.possession.apply_frame(
                label,
                field_third.as_deref(),
                field_half.as_deref(),
                dt,
            );
            drained += 1;
        }
        self.possession_frame_buffer.drain(0..drained);
    }

    /// Flush any still-unresolved possession frames as neutral. The trailing
    /// open segment never got a follow-up, so on the model its time is neutral.
    fn flush_possession_buffer_as_neutral(&mut self) {
        if self.possession_frame_buffer.is_empty() {
            return;
        }
        self.drain_possession_buffer_through(usize::MAX, "neutral");
    }

    fn begin_sample(
        &mut self,
        frame: &FrameInfo,
        live_play: bool,
        counts_toward_player_motion: bool,
    ) {
        let modules = self.projected_modules;
        if modules.contains(ProjectedStatsModules::BACKBOARD) {
            self.state.backboard.begin_sample(frame);
        }
        if modules.contains(ProjectedStatsModules::CENTER) {
            self.state.center.begin_sample(frame);
            if !live_play {
                self.state.center.clear_current_last();
            }
        }
        if modules.contains(ProjectedStatsModules::DOUBLE_TAP) {
            self.state.double_tap.begin_sample(frame);
        }
        if modules.contains(ProjectedStatsModules::HALF_VOLLEY) {
            self.state.half_volley.begin_sample(frame);
            if !live_play {
                self.state.half_volley.reset_current_last_event_marker();
            }
        }
        if modules.contains(ProjectedStatsModules::PINCH) {
            self.state.pinch.begin_sample(frame);
            if !live_play {
                self.state.pinch.reset_current_last_event_marker();
            }
        }
        if modules.contains(ProjectedStatsModules::ONE_TIMER) {
            self.state.one_timer.begin_sample(frame);
            if !live_play {
                self.state.one_timer.clear_current_last();
            }
        }
        if modules.contains(ProjectedStatsModules::PASS) {
            self.state.pass.begin_sample(frame);
            if !live_play {
                self.state.pass.clear_current_last();
            }
        }
        if modules.contains(ProjectedStatsModules::WALL_AERIAL) {
            self.state.wall_aerial.begin_sample(frame);
            if !live_play {
                self.state.wall_aerial.reset_current_last_event_marker();
            }
        }
        if modules.contains(ProjectedStatsModules::WALL_AERIAL_SHOT) {
            self.state.wall_aerial_shot.begin_sample(frame);
            if !live_play {
                self.state
                    .wall_aerial_shot
                    .reset_current_last_event_marker();
            }
        }

        if live_play && self.previous_live_play == Some(false) {
            if modules.contains(ProjectedStatsModules::CEILING_SHOT) {
                self.state.ceiling_shot.reset_current_last_event_marker();
            }
            if modules.contains(ProjectedStatsModules::FLICK) {
                self.state.flick.reset_current_last_event_marker();
            }
            if modules.contains(ProjectedStatsModules::WAVEDASH) {
                self.state.wavedash.reset_current_last_event_marker();
            }
            if modules.contains(ProjectedStatsModules::WHIFF) {
                self.state.whiff.reset_current_last_event_marker();
            }
        }

        if counts_toward_player_motion
            && self.previous_player_motion == Some(false)
            && modules.contains(ProjectedStatsModules::HALF_FLIP)
        {
            self.state.half_flip.reset_current_last_event_marker();
        }

        if live_play {
            if modules.contains(ProjectedStatsModules::CEILING_SHOT) {
                self.state.ceiling_shot.begin_sample(frame);
            }
            if modules.contains(ProjectedStatsModules::FLICK) {
                self.state.flick.begin_sample(frame);
            }
            if modules.contains(ProjectedStatsModules::WAVEDASH) {
                self.state.wavedash.begin_sample(frame);
            }
            if modules.contains(ProjectedStatsModules::WHIFF) {
                self.state.whiff.begin_sample(frame);
            }
        }

        if counts_toward_player_motion && modules.contains(ProjectedStatsModules::HALF_FLIP) {
            self.state.half_flip.begin_sample(frame);
        }
    }

    fn finish_sample(&mut self) {
        let modules = self.projected_modules;
        if modules.contains(ProjectedStatsModules::CENTER) {
            self.state.center.finish_sample();
        }
        if modules.contains(ProjectedStatsModules::DOUBLE_TAP) {
            self.state.double_tap.finish_sample();
        }
        if modules.contains(ProjectedStatsModules::ONE_TIMER) {
            self.state.one_timer.finish_sample();
        }
        if modules.contains(ProjectedStatsModules::PASS) {
            self.state.pass.finish_sample();
        }
        if modules.contains(ProjectedStatsModules::HALF_VOLLEY) {
            self.state.half_volley.restore_current_last_event_marker();
        }
        if modules.contains(ProjectedStatsModules::PINCH) {
            self.state.pinch.restore_current_last_event_marker();
        }
        if modules.contains(ProjectedStatsModules::TOUCH) {
            self.state.touch.restore_current_last_touch_marker();
        }
        if modules.contains(ProjectedStatsModules::WALL_AERIAL) {
            self.state.wall_aerial.restore_current_last_event_marker();
        }
        if modules.contains(ProjectedStatsModules::WALL_AERIAL_SHOT) {
            self.state
                .wall_aerial_shot
                .restore_current_last_event_marker();
        }
        if modules.contains(ProjectedStatsModules::WHIFF) {
            self.state.whiff.restore_current_last_event_marker();
        }
    }

    fn events_since<'a, E>(cursor: &mut usize, events: &'a [E]) -> &'a [E] {
        events_since(cursor, events)
    }

    fn check_boost_current_amount_consistency(
        &mut self,
        frame: &FrameInfo,
        players: &PlayerFrameState,
        boost_stats: &BoostStatsAccumulator,
    ) {
        let empty = BoostStats::default();
        for player in &players.players {
            if player.boost_active {
                continue;
            }
            let Some(observed_byte) = player
                .last_boost_amount
                .map(|amount| amount.round().clamp(0.0, BOOST_MAX_AMOUNT) as u8)
            else {
                continue;
            };
            let stats = boost_stats
                .player_stats()
                .get(&player.player_id)
                .unwrap_or(&empty);
            self.boost_current_amount_consistency.observe(
                frame.frame_number,
                frame.time,
                &player.player_id,
                stats,
                observed_byte,
            );
        }
    }

    fn warn_for_unresolved_boost_current_amount_drift(&self) {
        for warning in self.boost_current_amount_consistency.unresolved_warnings() {
            log::warn!(
                "Boost invariant violation for player {:?} at frame {} (t={:.3}): {}",
                warning.player_id,
                warning.frame,
                warning.time,
                warning.message(),
            );
        }
    }

    fn project_frame(
        &mut self,
        ctx: &AnalysisStateContext<'_>,
        finishing: bool,
    ) -> SubtrActorResult<()> {
        let modules = self.projected_modules;
        let live_play_state = ctx.get::<LivePlayState>()?;
        let live_play = live_play_state.is_live_play;
        let counts_toward_player_motion = live_play_state.counts_toward_player_motion();
        if modules.is_empty() {
            self.previous_live_play = Some(live_play);
            self.previous_player_motion = Some(counts_toward_player_motion);
            return Ok(());
        }

        let requested = ctx
            .maybe_get::<StatsProjectionMaterialization>()
            .is_none_or(|request| request.materialize);
        let materialize = finishing || (!self.final_only && requested);
        let frame = ctx.get::<FrameInfo>()?;
        let gameplay = ctx.get::<GameplayState>()?;
        self.begin_sample(frame, live_play, counts_toward_player_motion);

        if modules.contains(ProjectedStatsModules::CORE) {
            let match_stats = ctx.get::<MatchStatsCalculator>()?;
            for event in Self::events_since(
                &mut self.cursors.core_player,
                match_stats.core_player_events(),
            ) {
                self.state.core.apply_scoreboard_event(event);
            }
            for event in Self::events_since(
                &mut self.cursors.core_player_goal_context,
                match_stats.core_player_goal_context_events(),
            ) {
                self.state.core.apply_goal_context_event(event);
            }
        }

        if modules.contains(ProjectedStatsModules::BACKBOARD) {
            let backboard = ctx.get::<BackboardCalculator>()?;
            self.state.backboard.apply_events(
                frame,
                Self::events_since(&mut self.cursors.backboard, backboard.events()),
            );
        }

        if modules.contains(ProjectedStatsModules::CEILING_SHOT) {
            let ceiling_shot = ctx.get::<CeilingShotCalculator>()?;
            if live_play {
                for event in
                    Self::events_since(&mut self.cursors.ceiling_shot, ceiling_shot.events())
                {
                    self.state.ceiling_shot.apply_event(event, frame);
                }
            }
        }
        if modules.contains(ProjectedStatsModules::WALL_AERIAL) {
            let wall_aerial = ctx.get::<WallAerialCalculator>()?;
            if live_play {
                for event in Self::events_since(&mut self.cursors.wall_aerial, wall_aerial.events())
                {
                    self.state.wall_aerial.apply_event(event, frame);
                }
            }
        }
        if modules.contains(ProjectedStatsModules::WALL_AERIAL_SHOT) {
            let wall_aerial_shot = ctx.get::<WallAerialShotCalculator>()?;
            if live_play {
                for event in Self::events_since(
                    &mut self.cursors.wall_aerial_shot,
                    wall_aerial_shot.events(),
                ) {
                    self.state.wall_aerial_shot.apply_event(event, frame);
                }
            }
        }
        if modules.contains(ProjectedStatsModules::DOUBLE_TAP) {
            let double_tap = ctx.get::<DoubleTapCalculator>()?;
            for event in Self::events_since(&mut self.cursors.double_tap, double_tap.events()) {
                self.state.double_tap.apply_event(frame, event);
            }
        }
        if modules.contains(ProjectedStatsModules::ONE_TIMER) {
            let one_timer = ctx.get::<OneTimerCalculator>()?;
            if live_play {
                for event in Self::events_since(&mut self.cursors.one_timer, one_timer.events()) {
                    self.state.one_timer.apply_event(frame, event);
                }
            }
        }
        if modules.contains(ProjectedStatsModules::PASS) {
            let pass = ctx.get::<PassCalculator>()?;
            if live_play {
                for event in Self::events_since(&mut self.cursors.pass, pass.events()) {
                    self.state.pass.apply_event(frame, event);
                }
            }
        }
        if modules.contains(ProjectedStatsModules::FIFTY_FIFTY) {
            let fifty_fifty = ctx.get::<FiftyFiftyCalculator>()?;
            for event in Self::events_since(&mut self.cursors.fifty_fifty, fifty_fifty.events()) {
                self.state.fifty_fifty.apply_event(event);
            }
        }
        if modules.contains(ProjectedStatsModules::KICKOFF) {
            let kickoff = ctx.get::<KickoffCalculator>()?;
            for event in Self::events_since(&mut self.cursors.kickoff, kickoff.events()) {
                self.state.kickoff.apply_event(event);
            }
        }
        // Possession's zone cross-tab is a per-frame join: possession events
        // carry only who-has-the-ball, and the ball's third/half come from the
        // canonical ball_third / ball_half streams. The accumulator is
        // cumulative (not rebuilt each frame), so guard against finish()
        // re-processing the final frame.
        //
        // Backdated loss means a live frame's owning team is not known when the
        // frame is processed: a possession's tail only becomes that team's credit
        // once they re-touch, and goes neutral otherwise. So buffer each live
        // frame's zone sample and only fold it into the stats when the resolver
        // finalizes the segment that covers it.
        if modules.contains(ProjectedStatsModules::POSSESSION) {
            let possession = ctx.get::<PossessionCalculator>()?;
            let ball_third = ctx.get::<BallThirdCalculator>()?;
            let ball_half_calculator = ctx.get::<BallHalfCalculator>()?;
            if live_play && self.last_possession_sample_frame != Some(frame.frame_number) {
                let field_third = ball_third
                    .current_event()
                    .filter(|event| event.active)
                    .map(|event| event.field_third.clone());
                let field_half = ball_half_calculator
                    .current_event()
                    .filter(|event| event.active)
                    .map(|event| event.field_half.clone());
                self.possession_frame_buffer.push(PossessionFrameSample {
                    frame: frame.frame_number,
                    dt: frame.dt,
                    field_third,
                    field_half,
                });
            }
            self.last_possession_sample_frame = Some(frame.frame_number);
            for segment in possession.new_resolved() {
                self.drain_possession_buffer_through(
                    segment.end_frame,
                    segment.label.as_label_value(),
                );
            }
        }
        if modules.contains(ProjectedStatsModules::TERRITORIAL_PRESSURE) {
            let territorial_pressure = ctx.get::<TerritorialPressureCalculator>()?;
            if live_play && self.last_territorial_pressure_sample_frame != Some(frame.frame_number)
            {
                self.territorial_pressure_tracked_time += frame.dt;
            }
            self.last_territorial_pressure_sample_frame = Some(frame.frame_number);
            if materialize {
                let active_territorial_pressure_event =
                    territorial_pressure.active_projected_event();
                self.state.territorial_pressure = self.territorial_pressure_projection.project(
                    territorial_pressure.events(),
                    active_territorial_pressure_event.as_ref(),
                    self.territorial_pressure_tracked_time,
                );
            }
        }
        if materialize {
            if modules.contains(ProjectedStatsModules::BALL_HALF) {
                let ball_half = ctx.get::<BallHalfCalculator>()?;
                self.state.ball_half = self
                    .ball_half_projection
                    .project(ball_half.events(), ball_half.pending_event());
            }
            if modules.contains(ProjectedStatsModules::BALL_THIRD) {
                let ball_third = ctx.get::<BallThirdCalculator>()?;
                self.state.ball_third = self
                    .ball_third_projection
                    .project(ball_third.events(), ball_third.pending_event());
            }
            if modules.contains(ProjectedStatsModules::ROTATION) {
                let rotation = ctx.get::<RotationCalculator>()?;
                self.rotation_projection
                    .project_into(rotation, &mut self.state.rotation);
            }
        }
        if modules.contains(ProjectedStatsModules::RUSH) {
            let rush = ctx.get::<RushCalculator>()?;
            for event in Self::events_since(&mut self.cursors.rush, rush.events()) {
                self.state.rush.apply_event(event);
            }
        }
        if modules.contains(ProjectedStatsModules::TOUCH) {
            let touch = ctx.get::<TouchCalculator>()?;
            if self.touch_projection.has_pending_work(touch.events().len()) {
                let mutable_touch_indices = touch.mutable_event_indices();
                self.touch_projection.fold(
                    touch.events(),
                    &mutable_touch_indices,
                    frame,
                    live_play,
                );
            } else {
                self.touch_projection.record_live_frame(frame, live_play);
            }
            if materialize {
                self.touch_projection.snapshot_into(
                    touch.events(),
                    frame,
                    live_play,
                    &mut self.state.touch,
                );
            }
        }
        if modules.contains(ProjectedStatsModules::WHIFF) {
            let whiff = ctx.get::<WhiffCalculator>()?;
            if live_play {
                for event in Self::events_since(&mut self.cursors.whiff, whiff.events()) {
                    self.state.whiff.apply_event(event, frame);
                }
            }
            let beaten_to_ball = ctx.get::<BeatenToBallCalculator>()?;
            if live_play {
                for event in
                    Self::events_since(&mut self.cursors.beaten_to_ball, beaten_to_ball.events())
                {
                    self.state.whiff.apply_beaten_to_ball_event(event);
                }
            }
        }
        if modules.contains(ProjectedStatsModules::WAVEDASH) {
            let wavedash = ctx.get::<WavedashCalculator>()?;
            if live_play {
                for event in Self::events_since(&mut self.cursors.wavedash, wavedash.events()) {
                    self.state.wavedash.apply_event(event);
                }
            }
        }
        if modules.contains(ProjectedStatsModules::SPEED_FLIP) {
            let speed_flip = ctx.get::<SpeedFlipCalculator>()?;
            let speed_flip_stats_advance = live_play || gameplay.ball_has_been_hit == Some(false);
            if speed_flip_stats_advance {
                self.state.speed_flip.begin_sample(frame);
                for event in Self::events_since(&mut self.cursors.speed_flip, speed_flip.events()) {
                    self.state.speed_flip.apply_event(event);
                }
            }
        }
        if modules.contains(ProjectedStatsModules::HALF_FLIP) {
            let half_flip = ctx.get::<HalfFlipCalculator>()?;
            if counts_toward_player_motion {
                for event in Self::events_since(&mut self.cursors.half_flip, half_flip.events()) {
                    self.state.half_flip.apply_event(event);
                }
            }
        }
        if modules.contains(ProjectedStatsModules::FLICK) {
            let flick = ctx.get::<FlickCalculator>()?;
            if live_play {
                for event in Self::events_since(&mut self.cursors.flick, flick.events()) {
                    self.state.flick.apply_event(event, frame);
                }
            }
        }
        if modules
            .intersects(ProjectedStatsModules::DODGE_RESET.union(ProjectedStatsModules::FLIP_RESET))
        {
            let dodge_reset = ctx.get::<DodgeResetCalculator>()?;
            if modules.contains(ProjectedStatsModules::DODGE_RESET) {
                for event in Self::events_since(&mut self.cursors.dodge_reset, dodge_reset.events())
                {
                    self.state.dodge_reset.apply_event(event);
                }
                for event in Self::events_since(
                    &mut self.cursors.dodge_reset_flip_reset_outcome,
                    dodge_reset.flip_reset_outcome_events(),
                ) {
                    self.state.dodge_reset.apply_flip_reset_outcome_event(event);
                }
            }
            if modules.contains(ProjectedStatsModules::FLIP_RESET) {
                for event in Self::events_since(
                    &mut self.cursors.flip_reset,
                    dodge_reset.confirmed_flip_reset_events(),
                ) {
                    self.state.flip_reset.apply_event(event);
                }
            }
        }
        if modules.contains(ProjectedStatsModules::BALL_CARRY) {
            let ball_carry = ctx.get::<BallCarryCalculator>()?;
            for event in Self::events_since(&mut self.cursors.ball_carry, ball_carry.carry_events())
            {
                self.state.ball_carry.apply_event(event);
            }
        }
        if modules.contains(ProjectedStatsModules::AIR_DRIBBLE) {
            let air_dribble = ctx.get::<AirDribbleCalculator>()?;
            for event in Self::events_since(&mut self.cursors.air_dribble, air_dribble.events()) {
                self.state.ball_carry.apply_event(event);
            }
        }
        if modules.contains(ProjectedStatsModules::BOOST) {
            let boost = ctx.get::<BoostCalculator>()?;
            // The boost calculator now accumulates BoostStats directly as it processes frames, so we
            // mirror its accumulator instead of replaying projected ledger/state events.
            let boost_stats = boost.boost_stats();
            if materialize {
                self.state.boost.copy_from(boost_stats);
            }
            if live_play {
                let players = ctx.get::<PlayerFrameState>()?;
                self.check_boost_current_amount_consistency(frame, players, boost_stats);
            }
        }
        if modules.contains(ProjectedStatsModules::BUMP) {
            let bump = ctx.get::<BumpCalculator>()?;
            for event in Self::events_since(&mut self.cursors.bump, bump.events()) {
                self.state.bump.apply_event(event);
            }
        }
        if modules.contains(ProjectedStatsModules::HALF_VOLLEY) {
            let half_volley = ctx.get::<HalfVolleyCalculator>()?;
            if live_play {
                for event in Self::events_since(&mut self.cursors.half_volley, half_volley.events())
                {
                    self.state.half_volley.apply_event(event, frame);
                }
            }
        }
        if modules.contains(ProjectedStatsModules::PINCH) {
            let pinch = ctx.get::<PinchCalculator>()?;
            if live_play {
                for event in Self::events_since(&mut self.cursors.pinch, pinch.events()) {
                    self.state.pinch.apply_event(event, frame);
                }
            }
        }
        if materialize {
            if modules.contains(ProjectedStatsModules::MOVEMENT) {
                let movement = ctx.get::<MovementCalculator>()?;
                let pending_movement = movement.pending_events_sorted_refs();
                self.movement_projection.project_into(
                    movement.events(),
                    pending_movement,
                    &mut self.state.movement,
                );
            }
            if modules.contains(ProjectedStatsModules::POSITIONING) {
                let positioning = ctx.get::<PositioningCalculator>()?;
                self.positioning_projection
                    .project_into(positioning, &mut self.state.positioning);
            }
        }
        if modules.contains(ProjectedStatsModules::POWERSLIDE) {
            let powerslide = ctx.get::<PowerslideCalculator>()?;
            let powerslide_events =
                Self::events_since(&mut self.cursors.powerslide, powerslide.events());
            let should_sample_powerslide =
                self.last_powerslide_sample_frame != Some(frame.frame_number);
            if should_sample_powerslide {
                self.powerslide.apply_frame(
                    &mut self.state.powerslide,
                    frame,
                    powerslide_events,
                    counts_toward_player_motion,
                );
                self.last_powerslide_sample_frame = Some(frame.frame_number);
            }
        }
        if modules.contains(ProjectedStatsModules::DEMO) {
            let demo = ctx.get::<DemoCalculator>()?;
            for event in Self::events_since(&mut self.cursors.demo_timeline, demo.events()) {
                self.state.demo.apply_demolition_event(event);
            }
        }
        if modules.contains(ProjectedStatsModules::CENTER) {
            let center = ctx.get::<CenterCalculator>()?;
            for event in Self::events_since(&mut self.cursors.center, center.events()) {
                self.state.center.apply_event(frame, event);
            }
        }
        if modules.contains(ProjectedStatsModules::CONTROLLED_PLAY) {
            let controlled_play = ctx.get::<ControlledPlayCalculator>()?;
            for event in
                Self::events_since(&mut self.cursors.controlled_play, controlled_play.events())
            {
                self.state.controlled_play.apply_event(event);
            }
        }
        if modules.contains(ProjectedStatsModules::EXPECTED_GOALS) {
            let expected_goals = ctx.get::<ExpectedGoalsCalculator>()?;
            for event in Self::events_since(
                &mut self.cursors.expected_goals_touch,
                expected_goals.touch_events(),
            ) {
                self.state.expected_goals.apply_touch_event(event);
            }
            for event in Self::events_since(
                &mut self.cursors.expected_goals_episode,
                expected_goals.episode_events(),
            ) {
                self.state.expected_goals.apply_episode_event(event);
            }
            // Refresh cumulative pressure independently of touch xG.
            self.state
                .expected_goals
                .set_team_threat_integrals(expected_goals.team_threat_integrals());
            self.state
                .expected_goals
                .set_current_values(expected_goals.current_values());
        }

        self.finish_sample();
        self.previous_live_play = Some(live_play);
        self.previous_player_motion = Some(counts_toward_player_motion);
        Ok(())
    }
}

impl AnalysisNode for StatsProjectionNode {
    type State = StatsProjectionState;

    fn name(&self) -> &'static str {
        "stats_projection"
    }

    fn dependencies(&self) -> NodeDependencies {
        let modules = self.projected_modules;
        let mut dependencies = vec![
            frame_info_dependency(),
            gameplay_state_dependency(),
            live_play_dependency(),
        ];
        if modules.contains(ProjectedStatsModules::BOOST) {
            dependencies.push(player_frame_state_dependency());
        }
        if modules.contains(ProjectedStatsModules::CORE) {
            dependencies.push(match_stats_dependency());
        }
        if modules.contains(ProjectedStatsModules::BACKBOARD) {
            dependencies.push(backboard_dependency());
        }
        if modules.contains(ProjectedStatsModules::CEILING_SHOT) {
            dependencies.push(ceiling_shot_dependency());
        }
        if modules.contains(ProjectedStatsModules::WALL_AERIAL) {
            dependencies.push(wall_aerial_dependency());
        }
        if modules.contains(ProjectedStatsModules::WALL_AERIAL_SHOT) {
            dependencies.push(wall_aerial_shot_dependency());
        }
        if modules.contains(ProjectedStatsModules::DOUBLE_TAP) {
            dependencies.push(double_tap_dependency());
        }
        if modules.contains(ProjectedStatsModules::ONE_TIMER) {
            dependencies.push(one_timer_dependency());
        }
        if modules.contains(ProjectedStatsModules::PASS) {
            dependencies.push(pass_dependency());
        }
        if modules.contains(ProjectedStatsModules::FIFTY_FIFTY) {
            dependencies.push(fifty_fifty_dependency());
        }
        if modules.contains(ProjectedStatsModules::KICKOFF) {
            dependencies.push(kickoff_dependency());
        }
        if modules.contains(ProjectedStatsModules::POSSESSION) {
            dependencies.push(possession_dependency());
        }
        if modules
            .intersects(ProjectedStatsModules::BALL_HALF.union(ProjectedStatsModules::POSSESSION))
        {
            dependencies.push(ball_half_dependency());
        }
        if modules
            .intersects(ProjectedStatsModules::BALL_THIRD.union(ProjectedStatsModules::POSSESSION))
        {
            dependencies.push(ball_third_dependency());
        }
        if modules.contains(ProjectedStatsModules::TERRITORIAL_PRESSURE) {
            dependencies.push(territorial_pressure_dependency());
        }
        if modules.contains(ProjectedStatsModules::ROTATION) {
            dependencies.push(rotation_dependency());
        }
        if modules.contains(ProjectedStatsModules::RUSH) {
            dependencies.push(rush_dependency());
        }
        if modules.contains(ProjectedStatsModules::TOUCH) {
            dependencies.push(touch_dependency());
        }
        if modules.contains(ProjectedStatsModules::WHIFF) {
            dependencies.push(whiff_dependency());
            dependencies.push(beaten_to_ball_dependency());
        }
        if modules.contains(ProjectedStatsModules::WAVEDASH) {
            dependencies.push(wavedash_dependency());
        }
        if modules.contains(ProjectedStatsModules::SPEED_FLIP) {
            dependencies.push(speed_flip_dependency());
        }
        if modules.contains(ProjectedStatsModules::HALF_FLIP) {
            dependencies.push(half_flip_dependency());
        }
        if modules.contains(ProjectedStatsModules::FLICK) {
            dependencies.push(flick_dependency());
        }
        if modules
            .intersects(ProjectedStatsModules::DODGE_RESET.union(ProjectedStatsModules::FLIP_RESET))
        {
            dependencies.push(dodge_reset_dependency());
        }
        if modules.contains(ProjectedStatsModules::BALL_CARRY) {
            dependencies.push(ball_carry_dependency());
        }
        if modules.contains(ProjectedStatsModules::AIR_DRIBBLE) {
            dependencies.push(air_dribble_dependency());
        }
        if modules.contains(ProjectedStatsModules::BOOST) {
            dependencies.push(boost_dependency());
        }
        if modules.contains(ProjectedStatsModules::BUMP) {
            dependencies.push(bump_dependency());
        }
        if modules.contains(ProjectedStatsModules::HALF_VOLLEY) {
            dependencies.push(half_volley_dependency());
        }
        if modules.contains(ProjectedStatsModules::PINCH) {
            dependencies.push(pinch_dependency());
        }
        if modules.contains(ProjectedStatsModules::MOVEMENT) {
            dependencies.push(movement_dependency());
        }
        if modules.contains(ProjectedStatsModules::POSITIONING) {
            dependencies.push(positioning_dependency());
        }
        if modules.contains(ProjectedStatsModules::POWERSLIDE) {
            dependencies.push(powerslide_dependency());
        }
        if modules.contains(ProjectedStatsModules::DEMO) {
            dependencies.push(demo_dependency());
        }
        if modules.contains(ProjectedStatsModules::CENTER) {
            dependencies.push(center_dependency());
        }
        if modules.contains(ProjectedStatsModules::CONTROLLED_PLAY) {
            dependencies.push(controlled_play_dependency());
        }
        if modules.contains(ProjectedStatsModules::EXPECTED_GOALS) {
            dependencies.push(expected_goals_dependency());
        }
        dependencies
    }

    fn evaluate(&mut self, ctx: &AnalysisStateContext<'_>) -> SubtrActorResult<()> {
        self.project_frame(ctx, false)
    }

    fn finish(&mut self, ctx: &AnalysisStateContext<'_>) -> SubtrActorResult<()> {
        self.project_frame(ctx, true)?;
        if self
            .projected_modules
            .contains(ProjectedStatsModules::POSSESSION)
        {
            self.flush_possession_buffer_as_neutral();
        }
        if self
            .projected_modules
            .contains(ProjectedStatsModules::BOOST)
        {
            self.warn_for_unresolved_boost_current_amount_drift();
        }
        Ok(())
    }

    fn state(&self) -> &Self::State {
        &self.state
    }
}

pub(crate) fn boxed_default() -> Box<dyn AnalysisNodeDyn> {
    Box::new(StatsProjectionNode::new())
}

#[cfg(test)]
#[path = "stats_projection_tests.rs"]
mod tests;
