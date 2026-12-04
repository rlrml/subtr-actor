use super::*;

#[repr(C)]
#[derive(Debug, Clone, Copy, Default)]
pub struct SaVec3 {
    pub x: f32,
    pub y: f32,
    pub z: f32,
}

#[repr(C)]
#[derive(Debug, Clone, Copy)]
pub struct SaQuat {
    pub x: f32,
    pub y: f32,
    pub z: f32,
    pub w: f32,
}

impl Default for SaQuat {
    fn default() -> Self {
        Self {
            x: 0.0,
            y: 0.0,
            z: 0.0,
            w: 1.0,
        }
    }
}

#[repr(C)]
#[derive(Debug, Clone, Copy, Default)]
pub struct SaRigidBody {
    pub location: SaVec3,
    pub rotation: SaQuat,
    pub linear_velocity: SaVec3,
    pub angular_velocity: SaVec3,
    pub has_linear_velocity: u8,
    pub has_angular_velocity: u8,
    pub sleeping: u8,
}

#[repr(C)]
#[derive(Debug, Clone, Copy, Default)]
pub struct SaPlayerFrame {
    pub player_index: u32,
    pub player_name: *const c_char,
    pub is_team_0: u8,
    pub has_rigid_body: u8,
    pub rigid_body: SaRigidBody,
    pub boost_amount: f32,
    pub last_boost_amount: f32,
    pub boost_active: u8,
    pub jump_active: u8,
    pub double_jump_active: u8,
    pub dodge_active: u8,
    pub powerslide_active: u8,
    pub car_body_id: i32,
    pub has_car_body_id: u8,
    pub has_match_stats: u8,
    pub match_goals: i32,
    pub match_assists: i32,
    pub match_saves: i32,
    pub match_shots: i32,
    pub match_score: i32,
}

#[repr(C)]
#[derive(Debug, Clone, Copy, Default)]
pub struct SaEventTiming {
    pub frame_number: u64,
    pub time: f32,
    pub seconds_remaining: i32,
    pub has_timing: u8,
    pub has_seconds_remaining: u8,
}

#[repr(C)]
#[derive(Debug, Clone, Copy, Default)]
pub struct SaTouchEvent {
    pub timing: SaEventTiming,
    pub player_index: u32,
    pub has_player: u8,
    pub is_team_0: u8,
    pub closest_approach_distance: f32,
    pub has_closest_approach_distance: u8,
}

#[repr(C)]
#[derive(Debug, Clone, Copy, Default)]
pub struct SaDodgeRefreshedEvent {
    pub timing: SaEventTiming,
    pub player_index: u32,
    pub is_team_0: u8,
    pub counter_value: i32,
    /// `SA_WHEEL_CONTACT_*`, read only by the `*_contact_frame` entry points.
    /// Occupies what was trailing padding, so the layout is unchanged.
    pub wheel_contact: u8,
}

/// The most recent dodge torque of one sampled car, exactly as the game's
/// `DodgeComponentWrapper::GetDodgeTorque()` reports it. Passed beside the frame
/// to the `*_torque_contact_frame` entry points; a car without an entry has no
/// torque reading.
#[repr(C)]
#[derive(Debug, Clone, Copy, Default)]
pub struct SaPlayerDodgeTorque {
    pub player_index: u32,
    pub torque: SaVec3,
}

/// The refreshing wheels rested on the ball.
pub const SA_WHEEL_CONTACT_BALL: u8 = 0;
/// The refreshing wheels rested on another car.
pub const SA_WHEEL_CONTACT_CAR: u8 = 1;
/// The counter changed without a verified wheel surface.
pub const SA_WHEEL_CONTACT_UNKNOWN: u8 = 2;

#[repr(u32)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SaBoostPadEventKind {
    PickedUp = 1,
    Available = 2,
}

impl SaBoostPadEventKind {
    pub fn from_raw(value: u32) -> Option<Self> {
        match value {
            1 => Some(Self::PickedUp),
            2 => Some(Self::Available),
            _ => None,
        }
    }
}

#[repr(C)]
#[derive(Debug, Clone, Copy, Default)]
pub struct SaBoostPadEvent {
    pub timing: SaEventTiming,
    pub pad_id: u32,
    pub kind: u32,
    pub sequence: u8,
    pub player_index: u32,
    pub has_player: u8,
}

#[repr(C)]
#[derive(Debug, Clone, Copy, Default)]
pub struct SaGoalEvent {
    pub timing: SaEventTiming,
    pub scoring_team_is_team_0: u8,
    pub player_index: u32,
    pub has_player: u8,
    pub team_zero_score: i32,
    pub has_team_zero_score: u8,
    pub team_one_score: i32,
    pub has_team_one_score: u8,
}

#[repr(u32)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SaPlayerStatEventKind {
    Shot = 1,
    Save = 2,
    Assist = 3,
}

impl SaPlayerStatEventKind {
    pub fn from_raw(value: u32) -> Option<Self> {
        match value {
            1 => Some(Self::Shot),
            2 => Some(Self::Save),
            3 => Some(Self::Assist),
            _ => None,
        }
    }
}

#[repr(C)]
#[derive(Debug, Clone, Copy, Default)]
pub struct SaPlayerStatEvent {
    pub timing: SaEventTiming,
    pub player_index: u32,
    pub is_team_0: u8,
    pub kind: u32,
    pub has_shot_ball: u8,
    pub shot_ball: SaRigidBody,
    pub has_shot_player: u8,
    pub shot_player: SaRigidBody,
}

#[repr(C)]
#[derive(Debug, Clone, Copy, Default)]
pub struct SaDemolishEvent {
    pub timing: SaEventTiming,
    pub attacker_index: u32,
    pub victim_index: u32,
    pub attacker_velocity: SaVec3,
    pub victim_velocity: SaVec3,
    pub victim_location: SaVec3,
    pub active_duration_seconds: f32,
}

#[repr(C)]
#[derive(Debug, Clone, Copy, Default)]
pub struct SaLiveFrame {
    pub frame_number: u64,
    pub time: f32,
    pub dt: f32,
    pub seconds_remaining: i32,
    pub has_seconds_remaining: u8,
    pub game_state: i32,
    pub has_game_state: u8,
    pub kickoff_countdown_time: i32,
    pub has_kickoff_countdown_time: u8,
    pub ball_has_been_hit: u8,
    pub has_ball_has_been_hit: u8,
    pub has_replicated_car_components: u8,
    pub team_zero_score: i32,
    pub has_team_zero_score: u8,
    pub team_one_score: i32,
    pub has_team_one_score: u8,
    pub possession_team_is_team_0: u8,
    pub has_possession_team: u8,
    pub scored_on_team_is_team_0: u8,
    pub has_scored_on_team: u8,
    pub live_play: u8,
    pub has_live_play: u8,
    pub has_ball: u8,
    pub ball: SaRigidBody,
    pub players: *const SaPlayerFrame,
    pub player_count: usize,
    pub touches: *const SaTouchEvent,
    pub touch_count: usize,
    pub dodge_refreshes: *const SaDodgeRefreshedEvent,
    pub dodge_refresh_count: usize,
    pub boost_pad_events: *const SaBoostPadEvent,
    pub boost_pad_event_count: usize,
    pub goals: *const SaGoalEvent,
    pub goal_count: usize,
    pub player_stat_events: *const SaPlayerStatEvent,
    pub player_stat_event_count: usize,
    pub demolishes: *const SaDemolishEvent,
    pub demolish_count: usize,
}

#[repr(C)]
#[derive(Debug, Clone, Copy, Default)]
pub struct SaReplayScore {
    pub team_zero_score: i32,
    pub has_team_zero_score: u8,
    pub team_one_score: i32,
    pub has_team_one_score: u8,
}

#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SaMechanicKind {
    SpeedFlip = 1,
    HalfFlip = 2,
    Wavedash = 3,
    BallCarry = 4,
    AirDribble = 5,
    CeilingShot = 6,
    WallAerial = 7,
    WallAerialShot = 8,
    Center = 9,
    FlipReset = 10,
    DoubleTap = 11,
    Flick = 12,
    OneTimer = 14,
    Pass = 15,
    HalfVolley = 16,
    Whiff = 17,
    Bump = 18,
    Backboard = 19,
    BoostPickup = 20,
    Demo = 21,
    FiftyFifty = 22,
    AerialGoal = 23,
    HighAerialGoal = 24,
    LongDistanceGoal = 25,
    OwnHalfGoal = 26,
    EmptyNetGoal = 27,
    CounterAttackGoal = 28,
    FlickGoal = 29,
    DoubleTapGoal = 30,
    OneTimerGoal = 31,
    AirDribbleGoal = 32,
    FlipResetGoal = 33,
    HalfVolleyGoal = 34,
    Goal = 35,
    Shot = 36,
    Save = 37,
    Assist = 38,
    Death = 39,
    PassingGoal = 40,
    BumpGoal = 41,
    DemoGoal = 42,
    CeilingShotGoal = 43,
    SustainedPressureGoal = 44,
    KickoffGoal = 45,
    FlipIntoBallGoal = 46,
    /// A flip reset being used: spans from the reset (shared with its
    /// `FlipReset` acquisition, which has the same player and start frame) to
    /// the touch that used it.
    FlipResetUsed = 47,
    Pinch = 48,
    PinchGoal = 49,
}

/// `player_index` of an event credited to a team but no known player, such as
/// a goal whose scorer is unknown.
pub const SA_NO_PLAYER_INDEX: u32 = u32::MAX;

/// `process_frame` result for a frame that was analysed but whose events could
/// not be published yet.
pub const SA_PROCESS_FRAME_ACCEPTED_UNPUBLISHED: i32 = 1;
/// Result of an engine call when the engine is unusable until it is reset.
pub const SA_PROCESS_FRAME_ENGINE_UNUSABLE: i32 = -3;

/// Returned by `subtr_actor_bakkesmod_abi_version`. Bump it on any change to
/// an exported signature, a `#[repr(C)]` type, an enum value or a result code
/// that an existing caller can observe. New exports, and fields in former
/// padding that only new exports read, keep it.
pub const SA_ABI_VERSION: u32 = 5;

/// The initial `subtr_actor_bakkesmod_set_frame_history_limit`: about 20
/// minutes of samples at the plugin's 8 ms cadence, a few hundred MiB.
pub const SA_DEFAULT_FRAME_HISTORY_LIMIT: usize = 150_000;

#[repr(C)]
#[derive(Debug, Clone, Copy)]
pub struct SaMechanicEvent {
    pub kind: SaMechanicKind,
    pub player_index: u32,
    pub is_team_0: u8,
    pub frame_number: u64,
    pub time: f32,
    pub confidence: f32,
}

/// A replay annotation with its full extent. Moment events have equal start
/// and end; span events (ball carries, air dribbles) cover their duration.
///
/// A flip reset is one `FlipReset` at its acquisition, extended to its use
/// when that is already known, plus one `FlipResetUsed` if it is used.
#[repr(C)]
#[derive(Debug, Clone, Copy)]
pub struct SaReplayAnnotation {
    pub kind: SaMechanicKind,
    pub player_index: u32,
    pub is_team_0: u8,
    pub start_frame: u64,
    pub end_frame: u64,
    pub start_time: f32,
    pub end_time: f32,
    pub confidence: f32,
}

#[repr(C)]
#[derive(Debug, Clone, Copy)]
pub struct SaReplayPlayerInfo {
    pub player_index: u32,
    pub is_team_0: u8,
    pub name: *const c_char,
}

#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SaTeamEventKind {
    Rush = 1,
}

#[repr(C)]
#[derive(Debug, Clone, Copy)]
pub struct SaTeamEvent {
    pub kind: SaTeamEventKind,
    pub is_team_0: u8,
    pub start_frame: u64,
    pub end_frame: u64,
    pub start_time: f32,
    pub end_time: f32,
    pub attackers: u32,
    pub defenders: u32,
    pub confidence: f32,
}

#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SaGoalBuildupKind {
    CounterAttack = 1,
    SustainedPressure = 2,
    Other = 3,
}

#[repr(C)]
#[derive(Debug, Clone, Copy)]
pub struct SaGoalContextEvent {
    pub frame_number: u64,
    pub time: f32,
    pub scoring_team_is_team_0: u8,
    pub has_scorer: u8,
    pub scorer_index: u32,
    pub has_scoring_team_most_back_player: u8,
    pub scoring_team_most_back_player_index: u32,
    pub has_defending_team_most_back_player: u8,
    pub defending_team_most_back_player_index: u32,
    pub has_ball_position: u8,
    pub ball_position: SaVec3,
    pub has_ball_air_time_before_goal: u8,
    pub ball_air_time_before_goal: f32,
    pub goal_buildup: SaGoalBuildupKind,
}

/// Snapshot of an in-progress or completed air dribble for live HUD display.
#[repr(C)]
#[derive(Debug, Clone, Copy, Default)]
pub struct SaAirDribbleSnapshot {
    pub start_frame: u64,
    pub player_index: u32,
    pub touch_count: u32,
    pub duration: f32,
    pub ball_advance: f32,
    pub ball_distance: f32,
    pub is_team_0: u8,
    pub qualified: u8,
}

/// Cumulative boost stats for one live player. Amounts are in HUD boost points.
#[repr(C)]
#[derive(Debug, Clone, Copy, Default)]
pub struct SaBoostStats {
    pub tracked_seconds: f32,
    pub average_boost: f32,
    pub collected: f32,
    pub stolen: f32,
    pub used: f32,
    pub wasted: f32,
    pub collected_per_minute: f32,
    pub empty_seconds: f32,
    pub full_seconds: f32,
    pub small_pads: u32,
    pub large_pads: u32,
    pub small_steals: u32,
    pub large_steals: u32,
}

#[repr(C)]
#[derive(Debug, Clone, Copy, Default)]
pub struct SaPlayerActivityStats {
    pub touches: u32,
    pub first_touches: u32,
    pub control_touches: u32,
    pub ground_touches: u32,
    pub aerial_touches: u32,
    pub high_aerial_touches: u32,
    pub wall_touches: u32,
    pub possessions: u32,
    pub possession_seconds: f32,
    pub positioning_seconds: f32,
    pub defensive_seconds: f32,
    pub neutral_seconds: f32,
    pub attacking_seconds: f32,
    pub behind_ball_seconds: f32,
    pub ahead_of_ball_seconds: f32,
}

#[repr(C)]
#[derive(Debug, Clone, Copy, Default)]
pub struct SaTeamActivityStats {
    pub possession_tracked_seconds: f32,
    pub possession_seconds: [f32; 3],
    pub ball_tracked_seconds: f32,
    pub ball_third_seconds: [f32; 3],
}

#[repr(C)]
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum SaFlickKind {
    #[default]
    Other = 0,
    Forward = 1,
    Reverse = 2,
    Side = 3,
    Musty = 4,
    Breezi = 5,
}

#[repr(C)]
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum SaFlickDirection {
    #[default]
    Center = 0,
    Left = 1,
    Right = 2,
}

/// Detailed classification and launch metrics for a detected flick event.
#[repr(C)]
#[derive(Debug, Clone, Copy, Default)]
pub struct SaFlickDetail {
    pub frame_number: u64,
    pub player_index: u32,
    pub kind: SaFlickKind,
    pub direction: SaFlickDirection,
    pub ball_speed_change: f32,
    pub setup_duration: f32,
    pub confidence: f32,
}

/// Cumulative per-player flick breakdown and launch metrics.
#[repr(C)]
#[derive(Debug, Clone, Copy, Default)]
pub struct SaFlickStats {
    pub count: u32,
    pub forward_count: u32,
    pub reverse_count: u32,
    pub side_count: u32,
    pub musty_count: u32,
    pub breezi_count: u32,
    pub other_count: u32,
    pub left_count: u32,
    pub right_count: u32,
    pub center_count: u32,
    pub average_ball_speed_change: f32,
    pub best_ball_speed_change: f32,
    pub average_setup_duration: f32,
}

/// Cumulative per-player pinch breakdown and exit speeds. A team pinch counts
/// for both teammates.
#[repr(C)]
#[derive(Debug, Clone, Copy, Default)]
pub struct SaPinchStats {
    pub count: u32,
    pub floor_count: u32,
    pub wall_count: u32,
    pub ceiling_count: u32,
    pub teammate_count: u32,
    pub average_ball_speed: f32,
    pub fastest_ball_speed: f32,
}
