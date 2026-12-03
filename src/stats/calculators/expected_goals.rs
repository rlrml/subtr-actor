//! Continuous five-second scoring threat and touch-anchored expected goals.
//!
//! Threat episodes summarize sustained pressure. Their peaks are display
//! intensity and their integrals are duration-weighted threat, not chance xG.
//! Touch xG uses the state before contact and is summed independently of
//! episode boundaries and eventual goal outcomes.

use super::*;

/// Episode threshold on V. This keeps episodes focused on elevated scoring
/// probability rather than ordinary offensive-half possession.
pub const THREAT_EPISODE_THRESHOLD: f32 = 0.15;

/// Release threshold for an open threat incident. Keeping this below the
/// opening threshold provides hysteresis: a small dip no longer fragments one
/// developing chance into multiple incidents.
pub const THREAT_EPISODE_END_THRESHOLD: f32 = 0.05;

/// A ballistic trajectory must cross the goal line within this many seconds
/// for the `on_target` feature to fire. Slightly looser than the shot
/// detector's 2.5s so slower-developing on-frame balls still register; beyond
/// this a wall/ground bounce almost certainly intervenes.
const ON_TARGET_MAX_SECONDS: f32 = 3.0;

/// Normalizer for player-to-ball / player-to-goal context distances. Distances
/// are clamped to this before dividing, so the features saturate at "too far
/// to matter" rather than scaling with arena diagonals.
const PLAYER_DISTANCE_NORM: f32 = 4000.0;

/// Maximum in-field distance to the goal center (far corner at ceiling
/// height), used to normalize ball/player goal distances into [0, 1].
const GOAL_DISTANCE_NORM: f32 = 11_200.0;

/// Ball-center height of a ball resting on the goal line; the aim point used
/// for goal-center distances and radial speed.
const GOAL_CENTER_Z: f32 = BALL_RADIUS_Z;

/// Net-region box for each player's `in_net` feature.
const NET_REGION_DEPTH_Y: f32 = 650.0;
const NET_REGION_MARGIN: f32 = 150.0;

/// How long after a stoppage closes an episode a goal may still resolve it as
/// a goal episode. Goal attribution (score change / goal event) can trail the
/// moment live play ends by the length of the goal-replay intro, so
/// stoppage-closed episodes are held pending until a goal arrives, the next
/// kickoff phase begins, or this grace expires.
const PENDING_EPISODE_GOAL_GRACE_SECONDS: f32 = 10.0;

/// Two goal records for the same team within this window are treated as one
/// goal (a replicated goal event plus the scoreboard increment).
const GOAL_RECORD_DEDUPE_SECONDS: f32 = 2.0;

pub const PLAYER_THREAT_FEATURE_COUNT: usize = 16;
pub const TEAM_THREAT_FEATURE_COUNT: usize = 2 * PLAYER_THREAT_FEATURE_COUNT;
pub const THREAT_FEATURE_COUNT: usize = 8 + 2 * TEAM_THREAT_FEATURE_COUNT;
pub const THREAT_HISTORY_FEATURE_COUNT: usize = 40;
pub const THREAT_HISTORY_LAGS_SECONDS: [f32; 2] = [0.5, 1.0];
pub const THREAT_MODEL_FEATURE_COUNT: usize =
    THREAT_FEATURE_COUNT + THREAT_HISTORY_LAGS_SECONDS.len() * (THREAT_HISTORY_FEATURE_COUNT + 1);
pub const THREAT_ENTITY_GLOBAL_COUNT: usize = THREAT_MODEL_FEATURE_COUNT + 6;
pub const THREAT_ENTITY_PLAYER_FEATURE_COUNT: usize = PLAYER_THREAT_FEATURE_COUNT + 1;
pub const THREAT_ENTITY_FEATURE_COUNT: usize =
    THREAT_ENTITY_GLOBAL_COUNT + 4 * THREAT_ENTITY_PLAYER_FEATURE_COUNT;

/// Instantaneous fields whose causal changes give the model motion context
/// that cannot be recovered from one state alone. The selection preserves the
/// permutation-invariant team mean/spread representation.
const THREAT_HISTORY_FEATURE_INDICES: [usize; THREAT_HISTORY_FEATURE_COUNT] = [
    0, 1, 2, 3, 4, 5, 6, 7, 9, 10, 12, 13, 15, 17, 18, 19, 22, 23, 25, 26, 28, 29, 33, 35, 41, 42,
    44, 45, 47, 49, 50, 51, 54, 55, 57, 58, 60, 61, 65, 67,
];

/// History samples must land near the requested lag. This is deliberately
/// narrower than one 4 Hz training interval, while full-frame replay updates
/// normally make the actual error much smaller.
const THREAT_HISTORY_TOLERANCE_SECONDS: f32 = 0.1875;

/// Identically shaped state computed for every player before any team
/// aggregation. No player receives a positional role or a distinct schema.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize)]
pub struct PlayerThreatFeatures {
    pub state_valid: f32,
    pub position_x: f32,
    pub position_y: f32,
    pub position_z: f32,
    pub velocity_x: f32,
    pub velocity_y: f32,
    pub velocity_z: f32,
    pub forward_x: f32,
    pub forward_y: f32,
    pub forward_z: f32,
    pub distance_to_ball: f32,
    pub distance_to_goal: f32,
    pub boost: f32,
    pub is_goalside: f32,
    pub in_net: f32,
    pub dodge_available: f32,
    pub demoed: f32,
}

impl PlayerThreatFeatures {
    pub const FEATURE_NAMES: [&'static str; PLAYER_THREAT_FEATURE_COUNT] = [
        "position_x",
        "position_y",
        "position_z",
        "velocity_x",
        "velocity_y",
        "velocity_z",
        "forward_x",
        "forward_y",
        "forward_z",
        "distance_to_ball",
        "distance_to_goal",
        "boost",
        "is_goalside",
        "in_net",
        "dodge_available",
        "demoed",
    ];

    pub fn to_array(self) -> [f32; PLAYER_THREAT_FEATURE_COUNT] {
        [
            self.position_x,
            self.position_y,
            self.position_z,
            self.velocity_x,
            self.velocity_y,
            self.velocity_z,
            self.forward_x,
            self.forward_y,
            self.forward_z,
            self.distance_to_ball,
            self.distance_to_goal,
            self.boost,
            self.is_goalside,
            self.in_net,
            self.dodge_available,
            self.demoed,
        ]
    }

    fn from_array(values: [f32; PLAYER_THREAT_FEATURE_COUNT]) -> Self {
        Self {
            state_valid: 0.0,
            position_x: values[0],
            position_y: values[1],
            position_z: values[2],
            velocity_x: values[3],
            velocity_y: values[4],
            velocity_z: values[5],
            forward_x: values[6],
            forward_y: values[7],
            forward_z: values[8],
            distance_to_ball: values[9],
            distance_to_goal: values[10],
            boost: values[11],
            is_goalside: values[12],
            in_net: values[13],
            dodge_available: values[14],
            demoed: values[15],
        }
    }
}

/// Permutation-invariant representation of one two-player team. `mean`
/// captures the team's center state and `spread` is the component-wise
/// absolute difference between its players. Both are unchanged when the two
/// players are swapped.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize)]
pub struct TeamThreatFeatures {
    pub mean: PlayerThreatFeatures,
    pub spread: PlayerThreatFeatures,
    pub players: [PlayerThreatFeatures; 2],
}

impl TeamThreatFeatures {
    fn from_players(first: PlayerThreatFeatures, second: PlayerThreatFeatures) -> Self {
        let players = [first, second];
        let first = first.to_array();
        let second = second.to_array();
        Self {
            players,
            mean: PlayerThreatFeatures::from_array(std::array::from_fn(|index| {
                (first[index] + second[index]) * 0.5
            })),
            spread: PlayerThreatFeatures::from_array(std::array::from_fn(|index| {
                (first[index] - second[index]).abs()
            })),
        }
    }

    fn to_array(self) -> [f32; TEAM_THREAT_FEATURE_COUNT] {
        let mut values = [0.0; TEAM_THREAT_FEATURE_COUNT];
        values[..PLAYER_THREAT_FEATURE_COUNT].copy_from_slice(&self.mean.to_array());
        values[PLAYER_THREAT_FEATURE_COUNT..].copy_from_slice(&self.spread.to_array());
        values
    }
}

/// Per-frame, per-team threat features, normalized so the team under
/// evaluation always attacks +Y (team one's world is rotated 180 degrees
/// about the z axis). Ball and per-player values are normalized into [-1, 1]
/// or [0, 1]; absolute pair spreads are therefore bounded by [0, 2].
///
/// [`ThreatFeatures::FEATURE_NAMES`] and [`ThreatFeatures::to_array`] share
/// one order -- that contract is what the offline training pipeline joins on.
/// This schema is defined only for 2v2. Every player passes through the same
/// feature transform, then each perspective-relative team pair is aggregated
/// without ordering. Team affiliation remains explicit because the output is
/// conditioned on which side is trying to score; there are no learned
/// near/far or first/second-player roles.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct ThreatFeatures {
    /// Attacking-frame ball position and velocity, normalized by arena/speed scales.
    pub ball_state: [f32; 6],
    /// Ball y in the attacking frame / the goal line: -1 at own goal line, +1
    /// at the opponent goal line.
    pub ball_forward_y: f32,
    /// Ball distance to the opponent goal center (on the goal line at ball
    /// radius height), normalized by [`GOAL_DISTANCE_NORM`].
    pub ball_dist_to_goal: f32,
    /// Ball height / ceiling height.
    pub ball_height: f32,
    /// Ball speed / the 6000 uu/s ball speed cap.
    pub ball_speed: f32,
    /// Radial ball speed toward the opponent goal center, / 6000 (negative
    /// when moving away).
    pub ball_speed_toward_goal: f32,
    /// Horizontal angle subtended by the goal mouth (posts at x = +/-893)
    /// from the ball, / pi.
    pub goal_open_angle: f32,
    /// 1.0 when the ballistic trajectory (gravity -650 uu/s^2) crosses the
    /// goal plane inside the mouth within [`ON_TARGET_MAX_SECONDS`].
    pub on_target: f32,
    /// 1 / (1 + seconds until the ball crosses the goal-line plane), or 0
    /// when it is not moving toward the plane. Higher = sooner.
    pub time_to_goal_line: f32,
    pub own_team: TeamThreatFeatures,
    pub opponent_team: TeamThreatFeatures,
}

/// Exact causal input to the trained threat model. It retains the canonical
/// instantaneous row and appends selected changes over 0.5 and 1.0 seconds,
/// each followed by an availability flag. Unavailable history is represented
/// by zero deltas plus a zero flag, never by a sample across a live-play gap.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ThreatModelFeatures {
    current: ThreatFeatures,
    history_deltas: [[f32; THREAT_HISTORY_FEATURE_COUNT]; 2],
    history_available: [f32; 2],
}

impl ThreatModelFeatures {
    /// Legacy context followed by full ball physics and four complete player vectors.
    /// Player ordering is arbitrary; the entity model pools within each team.
    pub fn to_entity_array(&self) -> [f32; THREAT_ENTITY_FEATURE_COUNT] {
        let mut values = [0.0; THREAT_ENTITY_FEATURE_COUNT];
        values[..THREAT_MODEL_FEATURE_COUNT].copy_from_slice(&self.to_array());
        values[THREAT_MODEL_FEATURE_COUNT..THREAT_ENTITY_GLOBAL_COUNT]
            .copy_from_slice(&self.current.ball_state);
        for (index, player) in self
            .current
            .own_team
            .players
            .iter()
            .chain(self.current.opponent_team.players.iter())
            .enumerate()
        {
            let start = THREAT_ENTITY_GLOBAL_COUNT + index * THREAT_ENTITY_PLAYER_FEATURE_COUNT;
            values[start..start + PLAYER_THREAT_FEATURE_COUNT].copy_from_slice(&player.to_array());
            values[start + PLAYER_THREAT_FEATURE_COUNT] = player.state_valid;
        }
        values
    }

    pub fn entity_feature_names() -> &'static [&'static str] {
        static NAMES: std::sync::OnceLock<Vec<&'static str>> = std::sync::OnceLock::new();
        NAMES.get_or_init(|| {
            let mut names = Self::feature_names().to_vec();
            names.extend([
                "ball_position_x",
                "ball_position_y",
                "ball_position_z",
                "ball_velocity_x",
                "ball_velocity_y",
                "ball_velocity_z",
            ]);
            for team in ["own", "opponent"] {
                for player in 0..2 {
                    for field in PlayerThreatFeatures::FEATURE_NAMES
                        .into_iter()
                        .chain(["state_valid"])
                    {
                        names.push(Box::leak(
                            format!("{team}_player_{player}_{field}").into_boxed_str(),
                        ));
                    }
                }
            }
            names
        })
    }

    pub(crate) fn new(current: ThreatFeatures, history: [Option<ThreatFeatures>; 2]) -> Self {
        let current_values = current.to_array();
        let mut history_deltas = [[0.0; THREAT_HISTORY_FEATURE_COUNT]; 2];
        let mut history_available = [0.0; 2];
        for (lag_index, previous) in history.into_iter().enumerate() {
            let Some(previous) = previous else {
                continue;
            };
            let previous_values = previous.to_array();
            for (output_index, feature_index) in
                THREAT_HISTORY_FEATURE_INDICES.into_iter().enumerate()
            {
                history_deltas[lag_index][output_index] =
                    current_values[feature_index] - previous_values[feature_index];
            }
            history_available[lag_index] = 1.0;
        }
        Self {
            current,
            history_deltas,
            history_available,
        }
    }

    /// Column names for [`Self::to_array`], in the same order.
    pub fn feature_names() -> &'static [&'static str] {
        static NAMES: std::sync::OnceLock<Vec<&'static str>> = std::sync::OnceLock::new();
        NAMES.get_or_init(|| {
            let mut names = ThreatFeatures::FEATURE_NAMES.to_vec();
            for lag_label in ["0.5", "1"] {
                names.extend(THREAT_HISTORY_FEATURE_INDICES.iter().map(|&index| {
                    let name: &'static mut str = Box::leak(
                        format!(
                            "delta_{lag_label}s_{}",
                            ThreatFeatures::FEATURE_NAMES[index]
                        )
                        .into_boxed_str(),
                    );
                    &*name
                }));
                let availability: &'static mut str =
                    Box::leak(format!("history_{lag_label}s_available").into_boxed_str());
                names.push(&*availability);
            }
            names
        })
    }

    /// The feature vector, ordered exactly as [`Self::feature_names`].
    pub fn to_array(&self) -> [f32; THREAT_MODEL_FEATURE_COUNT] {
        let mut values = [0.0; THREAT_MODEL_FEATURE_COUNT];
        values[..THREAT_FEATURE_COUNT].copy_from_slice(&self.current.to_array());
        let mut offset = THREAT_FEATURE_COUNT;
        for lag_index in 0..THREAT_HISTORY_LAGS_SECONDS.len() {
            values[offset..offset + THREAT_HISTORY_FEATURE_COUNT]
                .copy_from_slice(&self.history_deltas[lag_index]);
            offset += THREAT_HISTORY_FEATURE_COUNT;
            values[offset] = self.history_available[lag_index];
            offset += 1;
        }
        values
    }
}

/// A snapshot selected from the fixed pre-contact window by [`ThreatFeaturesState`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PreContactThreatFeatures(ThreatModelFeatures);

impl PreContactThreatFeatures {
    pub fn model_features(&self) -> &ThreatModelFeatures {
        &self.0
    }

    pub fn to_entity_array(&self) -> [f32; THREAT_ENTITY_FEATURE_COUNT] {
        self.0.to_entity_array()
    }
}

/// Canonical per-frame threat state published for ndarray extraction and model
/// evaluation. `current` preserves the instantaneous schema for general
/// consumers; `current_model` is the exact causal input used by inference.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ThreatFeaturesState {
    current: Option<[ThreatFeatures; 2]>,
    current_model: Option<[ThreatModelFeatures; 2]>,
    history: std::collections::VecDeque<(f32, [ThreatFeatures; 2])>,
    model_history: std::collections::VecDeque<(f32, [ThreatModelFeatures; 2])>,
    observed_stoppage: bool,
    arena: ArenaGeometry,
}

impl ThreatFeaturesState {
    pub fn current(&self) -> Option<&[ThreatFeatures; 2]> {
        self.current.as_ref()
    }

    /// The arena features are computed in. On an arena without a goal mouth
    /// no features are produced.
    pub(crate) fn set_arena_geometry(&mut self, arena: ArenaGeometry) {
        self.arena = arena;
    }

    pub fn current_model(&self) -> Option<&[ThreatModelFeatures; 2]> {
        self.current_model.as_ref()
    }

    pub(crate) fn clear(&mut self) {
        self.current = None;
        self.current_model = None;
        self.history.clear();
        self.model_history.clear();
    }

    /// The last observed live state strictly before contact, never after it.
    pub fn before_touch(&self, time: f32, is_team_0: bool) -> Option<PreContactThreatFeatures> {
        self.model_history
            .iter()
            .rev()
            .find(|(sample_time, _)| *sample_time <= time - 0.1 && time - sample_time <= 0.2)
            .map(|(_, features)| PreContactThreatFeatures(features[usize::from(!is_team_0)]))
    }

    fn history_at(&self, target_time: f32) -> Option<[ThreatFeatures; 2]> {
        self.history
            .iter()
            .min_by(|(left_time, _), (right_time, _)| {
                (left_time - target_time)
                    .abs()
                    .total_cmp(&(right_time - target_time).abs())
            })
            .filter(|(time, _)| (time - target_time).abs() <= THREAT_HISTORY_TOLERANCE_SECONDS)
            .map(|(_, features)| *features)
    }

    pub(crate) fn update(
        &mut self,
        current_time: f32,
        ball: &BallFrameState,
        players: &PlayerFrameState,
        events: &FrameEventsState,
        dodge_available: &HashMap<PlayerId, bool>,
        live_play_state: &LivePlayState,
    ) {
        self.observed_stoppage = !live_play_state.is_live_play;
        let Some(ball_sample) = ball.sample().filter(|_| live_play_state.is_live_play) else {
            self.current = None;
            self.current_model = None;
            self.history.clear();
            return;
        };
        if self.current.is_none() {
            self.model_history.clear();
        }
        if self
            .history
            .back()
            .is_some_and(|(time, _)| current_time < *time)
        {
            self.clear();
        }
        let demoed_players: HashSet<PlayerId> = events
            .active_demos
            .iter()
            .map(|demo| demo.victim.clone())
            .collect();
        let current = compute_arena_threat_features(
            &self.arena,
            ball_sample.position(),
            ball_sample.velocity(),
            players,
            &demoed_players,
            dodge_available,
            true,
        )
        .zip(compute_arena_threat_features(
            &self.arena,
            ball_sample.position(),
            ball_sample.velocity(),
            players,
            &demoed_players,
            dodge_available,
            false,
        ))
        .map(|(team_zero, team_one)| [team_zero, team_one]);
        let Some(current) = current else {
            self.clear();
            return;
        };
        let history = THREAT_HISTORY_LAGS_SECONDS.map(|lag| self.history_at(current_time - lag));
        self.current_model = Some(std::array::from_fn(|team_index| {
            ThreatModelFeatures::new(
                current[team_index],
                history.map(|snapshot| snapshot.map(|features| features[team_index])),
            )
        }));
        self.current = Some(current);
        self.model_history
            .push_back((current_time, self.current_model.expect("model computed")));
        while self
            .model_history
            .front()
            .is_some_and(|(time, _)| current_time - time > 1.5)
        {
            self.model_history.pop_front();
        }
        self.history.push_back((current_time, current));
        let oldest_time = current_time
            - THREAT_HISTORY_LAGS_SECONDS[THREAT_HISTORY_LAGS_SECONDS.len() - 1]
            - THREAT_HISTORY_TOLERANCE_SECONDS;
        while self
            .history
            .front()
            .is_some_and(|(time, _)| *time < oldest_time)
        {
            self.history.pop_front();
        }
    }
}

impl ThreatFeatures {
    /// Column names for [`Self::to_array`], in the same order. The offline
    /// training pipeline joins on these names.
    pub const FEATURE_NAMES: [&'static str; THREAT_FEATURE_COUNT] = [
        "ball_forward_y",
        "ball_dist_to_goal",
        "ball_height",
        "ball_speed",
        "ball_speed_toward_goal",
        "goal_open_angle",
        "on_target",
        "time_to_goal_line",
        "own_team_mean_position_x",
        "own_team_mean_position_y",
        "own_team_mean_position_z",
        "own_team_mean_velocity_x",
        "own_team_mean_velocity_y",
        "own_team_mean_velocity_z",
        "own_team_mean_forward_x",
        "own_team_mean_forward_y",
        "own_team_mean_forward_z",
        "own_team_mean_distance_to_ball",
        "own_team_mean_distance_to_goal",
        "own_team_mean_boost",
        "own_team_mean_is_goalside",
        "own_team_mean_in_net",
        "own_team_mean_dodge_available",
        "own_team_mean_demoed",
        "own_team_spread_position_x",
        "own_team_spread_position_y",
        "own_team_spread_position_z",
        "own_team_spread_velocity_x",
        "own_team_spread_velocity_y",
        "own_team_spread_velocity_z",
        "own_team_spread_forward_x",
        "own_team_spread_forward_y",
        "own_team_spread_forward_z",
        "own_team_spread_distance_to_ball",
        "own_team_spread_distance_to_goal",
        "own_team_spread_boost",
        "own_team_spread_is_goalside",
        "own_team_spread_in_net",
        "own_team_spread_dodge_available",
        "own_team_spread_demoed",
        "opponent_team_mean_position_x",
        "opponent_team_mean_position_y",
        "opponent_team_mean_position_z",
        "opponent_team_mean_velocity_x",
        "opponent_team_mean_velocity_y",
        "opponent_team_mean_velocity_z",
        "opponent_team_mean_forward_x",
        "opponent_team_mean_forward_y",
        "opponent_team_mean_forward_z",
        "opponent_team_mean_distance_to_ball",
        "opponent_team_mean_distance_to_goal",
        "opponent_team_mean_boost",
        "opponent_team_mean_is_goalside",
        "opponent_team_mean_in_net",
        "opponent_team_mean_dodge_available",
        "opponent_team_mean_demoed",
        "opponent_team_spread_position_x",
        "opponent_team_spread_position_y",
        "opponent_team_spread_position_z",
        "opponent_team_spread_velocity_x",
        "opponent_team_spread_velocity_y",
        "opponent_team_spread_velocity_z",
        "opponent_team_spread_forward_x",
        "opponent_team_spread_forward_y",
        "opponent_team_spread_forward_z",
        "opponent_team_spread_distance_to_ball",
        "opponent_team_spread_distance_to_goal",
        "opponent_team_spread_boost",
        "opponent_team_spread_is_goalside",
        "opponent_team_spread_in_net",
        "opponent_team_spread_dodge_available",
        "opponent_team_spread_demoed",
    ];

    /// The feature vector, ordered exactly as [`Self::FEATURE_NAMES`].
    pub fn to_array(&self) -> [f32; THREAT_FEATURE_COUNT] {
        let mut values = [0.0; THREAT_FEATURE_COUNT];
        values[..8].copy_from_slice(&[
            self.ball_forward_y,
            self.ball_dist_to_goal,
            self.ball_height,
            self.ball_speed,
            self.ball_speed_toward_goal,
            self.goal_open_angle,
            self.on_target,
            self.time_to_goal_line,
        ]);
        values[8..8 + TEAM_THREAT_FEATURE_COUNT].copy_from_slice(&self.own_team.to_array());
        values[8 + TEAM_THREAT_FEATURE_COUNT..].copy_from_slice(&self.opponent_team.to_array());
        values
    }
}

/// Rotate a world-frame vector into the attacking frame for the given team:
/// team zero attacks +Y already; team one's world is rotated 180 degrees
/// about the z axis so it also attacks +Y.
fn attacking_frame(vector: glam::Vec3, attacking_team_is_team_0: bool) -> glam::Vec3 {
    if attacking_team_is_team_0 {
        vector
    } else {
        glam::Vec3::new(-vector.x, -vector.y, vector.z)
    }
}

/// Seconds until a ballistic trajectory reaches the goal-line plane in the
/// attacking frame, or `None` when it never does. The horizontal path is
/// straight; only z is under gravity, so the crossing time is the
/// straight-line y solution.
fn seconds_to_goal_plane(
    mouth: &ArenaGoalMouth,
    position: glam::Vec3,
    velocity: glam::Vec3,
) -> Option<f32> {
    if velocity.y <= f32::EPSILON {
        return None;
    }
    let time = (mouth.line_y - position.y) / velocity.y;
    (time.is_finite() && time >= 0.0).then_some(time)
}

/// Whether the ballistic trajectory (gravity on z only) crosses the goal
/// plane inside the mouth within [`ON_TARGET_MAX_SECONDS`].
fn ballistic_on_target(mouth: &ArenaGoalMouth, position: glam::Vec3, velocity: glam::Vec3) -> bool {
    let Some(time) = seconds_to_goal_plane(mouth, position, velocity) else {
        return false;
    };
    if time > ON_TARGET_MAX_SECONDS {
        return false;
    }
    let crossing_x = position.x + velocity.x * time;
    let crossing_z = position.z + velocity.z * time + 0.5 * STANDARD_BALL_GRAVITY_Z * time * time;
    crossing_x.abs() < mouth.half_width_x && crossing_z > 0.0 && crossing_z < mouth.height_z
}

/// Horizontal angle subtended by the goal mouth from the ball, in radians.
/// The angle between the xy-plane rays from the ball to each post.
fn goal_open_angle_radians(mouth: &ArenaGoalMouth, position: glam::Vec3) -> f32 {
    let to_post = |post_x: f32| {
        glam::Vec2::new(post_x - position.x, mouth.line_y - position.y).normalize_or_zero()
    };
    let left = to_post(-mouth.half_width_x);
    let right = to_post(mouth.half_width_x);
    left.dot(right).clamp(-1.0, 1.0).acos()
}

fn normalized_distance(distance: f32, norm: f32) -> f32 {
    (distance / norm).clamp(0.0, 1.0)
}

/// Compute one team's [`ThreatFeatures`] from raw world-frame ball and player
/// samples on the standard Soccar field. Pure function of its inputs; the
/// export tooling calls this same path through the calculator, so training
/// rows and inference can never diverge.
pub fn compute_threat_features(
    ball_position: glam::Vec3,
    ball_velocity: glam::Vec3,
    players: &PlayerFrameState,
    demoed_players: &HashSet<PlayerId>,
    dodge_available: &HashMap<PlayerId, bool>,
    attacking_team_is_team_0: bool,
) -> Option<ThreatFeatures> {
    compute_arena_threat_features(
        &ArenaGeometry::STANDARD_SOCCAR,
        ball_position,
        ball_velocity,
        players,
        demoed_players,
        dodge_available,
        attacking_team_is_team_0,
    )
}

/// [`compute_threat_features`] in `arena`. The model was trained on standard
/// Soccar, so positions are normalized by the arena's own walls, ceiling and
/// goal line, and goal-relative features are taken against its own goal
/// mouth. An arena without a goal mouth has no features.
pub fn compute_arena_threat_features(
    arena: &ArenaGeometry,
    ball_position: glam::Vec3,
    ball_velocity: glam::Vec3,
    players: &PlayerFrameState,
    demoed_players: &HashSet<PlayerId>,
    dodge_available: &HashMap<PlayerId, bool>,
    attacking_team_is_team_0: bool,
) -> Option<ThreatFeatures> {
    let mouth = arena.goal_mouth()?;
    let ball = attacking_frame(ball_position, attacking_team_is_team_0);
    let ball_vel = attacking_frame(ball_velocity, attacking_team_is_team_0);
    let goal_center = glam::Vec3::new(0.0, mouth.line_y, GOAL_CENTER_Z);
    let to_goal = goal_center - ball;
    let ball_dist_to_goal = to_goal.length();
    let ball_speed_toward_goal = ball_vel.dot(to_goal.normalize_or_zero());

    let team = |same_team: bool| {
        let team = players
            .players
            .iter()
            .filter(|player| (player.is_team_0 == attacking_team_is_team_0) == same_team)
            .collect::<Vec<_>>();
        (team.len() == 2).then_some(team)
    };
    let own_team = team(true)?;
    let opponent_team = team(false)?;

    let player_features = |player: &PlayerSample| {
        let demoed = demoed_players.contains(&player.player_id);
        let position = player
            .position()
            .map(|value| attacking_frame(value, attacking_team_is_team_0));
        let velocity = player
            .velocity()
            .map(|value| attacking_frame(value, attacking_team_is_team_0))
            .unwrap_or(glam::Vec3::ZERO);
        let forward = player
            .rigid_body
            .as_ref()
            .map(|body| quat_to_glam(&body.rotation) * glam::Vec3::X)
            .map(|value| attacking_frame(value, attacking_team_is_team_0))
            .unwrap_or(glam::Vec3::ZERO);
        let distance_to_ball = position
            .map(|value| normalized_distance((value - ball).length(), PLAYER_DISTANCE_NORM))
            .unwrap_or(1.0);
        let distance_to_goal = position
            .map(|value| normalized_distance((value - goal_center).length(), GOAL_DISTANCE_NORM))
            .unwrap_or(1.0);
        let position = position.unwrap_or(glam::Vec3::ZERO);
        let in_net = !demoed
            && position.y >= mouth.line_y - NET_REGION_DEPTH_Y
            && position.x.abs() <= mouth.half_width_x + NET_REGION_MARGIN
            && position.z <= mouth.height_z + NET_REGION_MARGIN;

        PlayerThreatFeatures {
            state_valid: f32::from(u8::from(player.position().is_some())),
            position_x: (position.x / arena.side_wall_x).clamp(-1.0, 1.0),
            position_y: (position.y / mouth.line_y).clamp(-1.0, 1.0),
            position_z: (position.z / arena.ceiling_z).clamp(0.0, 1.0),
            velocity_x: (velocity.x / CAR_MAX_SPEED).clamp(-1.0, 1.0),
            velocity_y: (velocity.y / CAR_MAX_SPEED).clamp(-1.0, 1.0),
            velocity_z: (velocity.z / CAR_MAX_SPEED).clamp(-1.0, 1.0),
            forward_x: forward.x.clamp(-1.0, 1.0),
            forward_y: forward.y.clamp(-1.0, 1.0),
            forward_z: forward.z.clamp(-1.0, 1.0),
            distance_to_ball,
            distance_to_goal,
            boost: (player.boost_amount.unwrap_or(0.0) / BOOST_MAX_AMOUNT).clamp(0.0, 1.0),
            is_goalside: f32::from(u8::from(!demoed && position.y >= ball.y)),
            in_net: f32::from(u8::from(in_net)),
            dodge_available: f32::from(u8::from(
                dodge_available
                    .get(&player.player_id)
                    .copied()
                    .unwrap_or(false),
            )),
            demoed: f32::from(u8::from(demoed)),
        }
    };

    Some(ThreatFeatures {
        ball_state: [
            ball.x / arena.side_wall_x,
            ball.y / mouth.line_y,
            ball.z / arena.ceiling_z,
            ball_vel.x / STANDARD_BALL_MAX_SPEED,
            ball_vel.y / STANDARD_BALL_MAX_SPEED,
            ball_vel.z / STANDARD_BALL_MAX_SPEED,
        ],
        ball_forward_y: (ball.y / mouth.line_y).clamp(-1.0, 1.0),
        ball_dist_to_goal: normalized_distance(ball_dist_to_goal, GOAL_DISTANCE_NORM),
        ball_height: (ball.z / arena.ceiling_z).clamp(0.0, 1.0),
        ball_speed: (ball_vel.length() / STANDARD_BALL_MAX_SPEED).clamp(0.0, 1.0),
        ball_speed_toward_goal: (ball_speed_toward_goal / STANDARD_BALL_MAX_SPEED).clamp(-1.0, 1.0),
        goal_open_angle: (goal_open_angle_radians(&mouth, ball) / std::f32::consts::PI)
            .clamp(0.0, 1.0),
        on_target: f32::from(u8::from(ballistic_on_target(&mouth, ball, ball_vel))),
        time_to_goal_line: seconds_to_goal_plane(&mouth, ball, ball_vel)
            .map(|time| 1.0 / (1.0 + time))
            .unwrap_or(0.0),
        own_team: TeamThreatFeatures::from_players(
            player_features(own_team[0]),
            player_features(own_team[1]),
        ),
        opponent_team: TeamThreatFeatures::from_players(
            player_features(opponent_team[0]),
            player_features(opponent_team[1]),
        ),
    })
}

/// The detection-frame change in the touching team's V for one touch.
///
/// A touch recovered from the candidate cache can be *backdated*: its contact
/// moment precedes the frame the stats pipeline detected it on. Fields
/// therefore split into two groups:
///
/// - Contact-time fields, copied from the underlying [`TouchEvent`]: `time`,
///   `frame`, and `touch_id` (the touch's stable join key, when assigned).
/// - Detection-time fields: `detection_frame` / `detection_time` are the live
///   processing frame the touch surfaced on. `value_before` is the toucher's
///   team's V on the live frame *before* detection and `value_after` is the V
///   on the detection frame itself. The ΔV bracketing deliberately anchors on
///   detection rather than contact: V is only evaluated on processed live
///   frames, and the detection frame is the first frame whose ball/player
///   state reflects the touch. Consequently, [`Self::delta`] is an observed
///   one-frame state-value change, not a causal estimate of the touch's full
///   multi-frame impulse.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ThreatTouchEvent {
    /// Probability of scoring within ten seconds, before the next own-team
    /// touch or live-play end, evaluated 100–200 ms before contact.
    /// `None` when pre-contact history is unavailable.
    pub xg: Option<f32>,
    /// Causal training input retained only in memory for dataset export.
    #[serde(skip)]
    pub pre_touch_features: Option<PreContactThreatFeatures>,
    /// Contact time of the underlying touch (can precede `detection_time`).
    pub time: f32,
    /// Contact frame of the underlying touch (can precede `detection_frame`).
    pub frame: usize,
    /// Stable id of the underlying attributed touch, `None` when the touch
    /// pipeline had not assigned one.
    pub touch_id: Option<u64>,
    /// Frame the touch was detected on; `value_before`/`value_after` bracket
    /// this frame.
    pub detection_frame: usize,
    /// Time of the detection frame.
    pub detection_time: f32,
    pub team_is_team_0: bool,
    pub player: Option<PlayerId>,
    pub value_before: f32,
    pub value_after: f32,
}

impl ThreatTouchEvent {
    pub fn delta(&self) -> f32 {
        self.value_after - self.value_before
    }
}

/// Why a threat episode closed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, ts_rs::TS)]
#[ts(export)]
#[serde(rename_all = "snake_case")]
pub enum ThreatEpisodeEndReason {
    /// V dropped back to/under the threshold during live play.
    ValueDropped,
    /// The attacking team scored while the episode was open (or during the
    /// post-close goal grace).
    Goal,
    /// Live play ended (goal replay, other stoppage, or missing ball data)
    /// and no goal for the attacking team followed.
    Stoppage,
    ReplayEnd,
}

/// A contiguous span where one team's V exceeded the episode threshold.
/// `credited_player` is the attacking team's most recent toucher when the
/// episode reached `peak_value`, `None` when the team had not touched during
/// the live stretch by that point -- team-only credit. Later touches at lower
/// V do not take credit for threat accumulated before them.
#[derive(Debug, Clone, PartialEq, Serialize, ts_rs::TS)]
#[ts(export)]
pub struct ThreatEpisodeEvent {
    pub start_time: f32,
    pub start_frame: usize,
    pub end_time: f32,
    pub end_frame: usize,
    pub team_is_team_0: bool,
    /// Duration-weighted threat over this episode: `sum(V * dt) / 5`.
    pub threat_integral: f32,
    /// Peak V over the span, kept for display and intensity ranking.
    pub peak_value: f32,
    /// Frame/time where [`Self::peak_value`] occurred.
    pub peak_frame: usize,
    pub peak_time: f32,
    #[ts(as = "Option<crate::interop::ts_bindings::RemoteIdTs>")]
    pub credited_player: Option<PlayerId>,
    pub ended_in_goal: bool,
    pub end_reason: ThreatEpisodeEndReason,
}

/// A goal observed while processing (from replicated goal events, with a
/// scoreboard-increment fallback), kept for episode outcomes and dataset
/// labeling.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ThreatGoalRecord {
    pub time: f32,
    pub frame: usize,
    pub scoring_team_is_team_0: bool,
}

/// A contiguous observed live-play stretch. An open final stretch is censored.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ThreatLiveSegment {
    pub start_time: f32,
    pub end_time: f32,
    pub resolved: bool,
    pub scoring_team_is_team_0: Option<bool>,
    pub goal_time: Option<f32>,
}

/// Configuration for [`ExpectedGoalsCalculator`].
#[derive(Debug, Clone, PartialEq, Serialize, ts_rs::TS)]
#[ts(export)]
pub struct ExpectedGoalsCalculatorConfig {
    /// V required to open an incident.
    pub episode_threshold: f32,
    /// V at or below which an open incident closes. This is deliberately
    /// lower than `episode_threshold` to avoid splitting on small dips.
    pub episode_end_threshold: f32,
}

impl Default for ExpectedGoalsCalculatorConfig {
    fn default() -> Self {
        Self {
            episode_threshold: THREAT_EPISODE_THRESHOLD,
            episode_end_threshold: THREAT_EPISODE_END_THRESHOLD,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
struct ActiveThreatEpisode {
    start_time: f32,
    start_frame: usize,
    peak_value: f32,
    peak_frame: usize,
    peak_time: f32,
    /// Running `sum(V * dt) / tau` over the episode's evaluated live frames.
    threat_integral: f64,
    /// Most recent attacking toucher when `peak_value` was established.
    credited_player: Option<PlayerId>,
}

/// A stoppage-closed episode held until its goal outcome is known (a goal for
/// the team resolves it as a goal episode; the next kickoff phase or the goal
/// grace expiring resolves it as a plain stoppage).
#[derive(Debug, Clone, PartialEq)]
struct PendingThreatEpisode {
    event: ThreatEpisodeEvent,
    closed_at: f32,
}

#[derive(Debug, Clone, Default, PartialEq)]
struct TeamThreatState {
    active_episode: Option<ActiveThreatEpisode>,
    pending_episode: Option<PendingThreatEpisode>,
    /// Most recent toucher on this team within the current live stretch.
    last_toucher: Option<PlayerId>,
    /// Contact time of that team's most recent touch in the live stretch,
    /// retained separately because some authoritative touches lack a player.
    last_touch_time: Option<f32>,
}

/// Evaluates the continuous threat value for both teams each live-play frame
/// and derives touch threat deltas and threat episodes.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ExpectedGoalsCalculator {
    config: ExpectedGoalsCalculatorConfig,
    touch_events: EventStream<ThreatTouchEvent>,
    episode_events: EventStream<ThreatEpisodeEvent>,
    goal_records: Vec<ThreatGoalRecord>,
    live_segments: Vec<ThreatLiveSegment>,
    team_states: [TeamThreatState; 2],
    /// Per-team full-match `sum(V * dt) / tau`, accumulated over EVERY
    /// evaluated live-play frame (sub-threshold frames included), indexed
    /// `[team zero, team one]`. This is duration-weighted pressure, separate from touch xG.
    team_threat_integrals: [f64; 2],
    /// Both teams' V on the previous live frame, if it was live.
    previous_values: Option<[f32; 2]>,
    last_score: Option<(i32, i32)>,
    last_frame: Option<(usize, f32)>,
    was_live: bool,
}

fn team_index(is_team_0: bool) -> usize {
    usize::from(!is_team_0)
}

impl ExpectedGoalsCalculator {
    pub fn new() -> Self {
        Self::with_config(ExpectedGoalsCalculatorConfig::default())
    }

    pub fn with_config(config: ExpectedGoalsCalculatorConfig) -> Self {
        assert!(
            config.episode_threshold.is_finite() && (0.0..=1.0).contains(&config.episode_threshold),
            "episode_threshold must be a finite probability"
        );
        assert!(
            config.episode_end_threshold.is_finite()
                && (0.0..=config.episode_threshold).contains(&config.episode_end_threshold),
            "episode_end_threshold must be finite and no greater than episode_threshold"
        );
        Self {
            config,
            ..Self::default()
        }
    }

    pub fn config(&self) -> &ExpectedGoalsCalculatorConfig {
        &self.config
    }

    pub fn touch_events(&self) -> &[ThreatTouchEvent] {
        self.touch_events.all()
    }

    pub fn new_touch_events(&self) -> &[ThreatTouchEvent] {
        self.touch_events.new_events()
    }

    pub fn episode_events(&self) -> &[ThreatEpisodeEvent] {
        self.episode_events.all()
    }

    pub fn new_episode_events(&self) -> &[ThreatEpisodeEvent] {
        self.episode_events.new_events()
    }

    pub fn goal_records(&self) -> &[ThreatGoalRecord] {
        &self.goal_records
    }

    pub fn live_segments(&self) -> &[ThreatLiveSegment] {
        &self.live_segments
    }

    /// Cumulative threat `sum(V * dt) / tau` over every evaluated live-play
    /// frame, ordered `[team zero, team one]`.
    pub fn team_threat_integrals(&self) -> [f64; 2] {
        self.team_threat_integrals
    }

    /// Both teams' V on the most recent live frame (`[team zero, team one]`),
    /// `None` outside live play.
    pub fn current_values(&self) -> Option<[f32; 2]> {
        self.previous_values
    }

    /// Time of the last processed frame (any phase), for downstream
    /// censoring: seconds-to-replay-end labels.
    pub fn last_frame_time(&self) -> Option<f32> {
        self.last_frame.map(|(_, time)| time)
    }

    fn record_goal(&mut self, frame: &FrameInfo, time: f32, scoring_team_is_team_0: bool) {
        let duplicate = self.goal_records.iter().any(|record| {
            record.scoring_team_is_team_0 == scoring_team_is_team_0
                && (time - record.time).abs() <= GOAL_RECORD_DEDUPE_SECONDS
        });
        if duplicate {
            return;
        }
        self.goal_records.push(ThreatGoalRecord {
            time,
            frame: frame.frame_number,
            scoring_team_is_team_0,
        });
        if let Some(segment) = self.live_segments.last_mut().filter(|segment| {
            (self.was_live || segment.resolved)
                && time >= segment.start_time
                && time <= segment.end_time + PENDING_EPISODE_GOAL_GRACE_SECONDS
        }) {
            segment.scoring_team_is_team_0 = Some(scoring_team_is_team_0);
            segment.goal_time = Some(time);
            segment.resolved = true;
        }
        self.close_episode_as_goal(frame, time, scoring_team_is_team_0);
    }

    fn close_episode_as_goal(
        &mut self,
        frame: &FrameInfo,
        time: f32,
        scoring_team_is_team_0: bool,
    ) {
        let state = &mut self.team_states[team_index(scoring_team_is_team_0)];
        if let Some(active) = state.active_episode.take() {
            let event = Self::event_from_active(
                &active,
                frame.frame_number,
                frame.time,
                scoring_team_is_team_0,
                ThreatEpisodeEndReason::Goal,
            );
            self.episode_events.push(event);
            return;
        }
        if let Some(pending) = state.pending_episode.take() {
            let mut event = pending.event;
            // Enforce the goal grace inside attribution too: goal detection
            // runs before stale-pending expiry within a frame, so without
            // this bound a goal arriving long after the stoppage (a later,
            // unrelated attack on a quiet scoreboard) would still upgrade the
            // stale episode. A goal past the grace resolves it as the plain
            // stoppage it already was.
            if time - pending.closed_at <= PENDING_EPISODE_GOAL_GRACE_SECONDS {
                event.ended_in_goal = true;
                event.end_reason = ThreatEpisodeEndReason::Goal;
            }
            self.episode_events.push(event);
        }
    }

    fn event_from_active(
        active: &ActiveThreatEpisode,
        end_frame: usize,
        end_time: f32,
        team_is_team_0: bool,
        end_reason: ThreatEpisodeEndReason,
    ) -> ThreatEpisodeEvent {
        ThreatEpisodeEvent {
            start_time: active.start_time,
            start_frame: active.start_frame,
            end_time,
            end_frame,
            team_is_team_0,
            threat_integral: active.threat_integral as f32,
            peak_value: active.peak_value,
            peak_frame: active.peak_frame,
            peak_time: active.peak_time,
            credited_player: active.credited_player.clone(),
            ended_in_goal: end_reason == ThreatEpisodeEndReason::Goal,
            end_reason,
        }
    }

    /// One frame's contribution to cumulative threat: `V * dt / tau`.
    fn integral_contribution(value: f32, dt: f32) -> f64 {
        f64::from(value) * f64::from(dt) / f64::from(expected_goals_model::THREAT_HORIZON_SECONDS)
    }

    fn detect_goals(
        &mut self,
        frame: &FrameInfo,
        gameplay: &GameplayState,
        events: &FrameEventsState,
    ) {
        for goal in events.goal_events.clone() {
            self.record_goal(frame, goal.time, goal.scoring_team_is_team_0);
        }
        // Scoreboard fallback: some replays attribute goals only through the
        // team score, mirroring the live-play tracker's score-change path.
        if let (Some((team_zero, team_one)), Some((last_zero, last_one))) =
            (gameplay.current_score(), self.last_score)
        {
            if team_zero > last_zero {
                self.record_goal(frame, frame.time, true);
            }
            if team_one > last_one {
                self.record_goal(frame, frame.time, false);
            }
        }
        if let Some(score) = gameplay.current_score() {
            self.last_score = Some(score);
        }
    }

    /// Resolve stoppage-closed episodes whose goal grace has passed (or once
    /// the next kickoff phase begins) as plain stoppages.
    fn resolve_stale_pending_episodes(&mut self, frame: &FrameInfo, kickoff_phase_active: bool) {
        for team_index in 0..2 {
            let expired = self.team_states[team_index]
                .pending_episode
                .as_ref()
                .is_some_and(|pending| {
                    kickoff_phase_active
                        || frame.time - pending.closed_at > PENDING_EPISODE_GOAL_GRACE_SECONDS
                });
            if expired {
                let pending = self.team_states[team_index]
                    .pending_episode
                    .take()
                    .expect("pending episode exists when expired");
                self.episode_events.push(pending.event);
            }
        }
    }

    /// Close any active episodes because live play ended. The closed episode
    /// is held pending: the goal that caused the stoppage may only be
    /// attributed a few frames later.
    fn suspend_active_episodes(&mut self, frame: &FrameInfo) {
        for (team_index, state) in self.team_states.iter_mut().enumerate() {
            let Some(active) = state.active_episode.take() else {
                continue;
            };
            let event = Self::event_from_active(
                &active,
                frame.frame_number,
                frame.time,
                team_index == 0,
                ThreatEpisodeEndReason::Stoppage,
            );
            // A newer stoppage-closed episode supersedes an unresolved older
            // one; flush the older one un-goaled first.
            if let Some(previous) = state.pending_episode.take() {
                self.episode_events.push(previous.event);
            }
            state.pending_episode = Some(PendingThreatEpisode {
                event,
                closed_at: frame.time,
            });
        }
    }

    /// Observe primary touches before goal detection. A goal and its final
    /// touch can surface on the same processing frame. Contact time anchors
    /// the pre-contact feature lookup even though V is evaluated later.
    fn observe_touches(&mut self, touch_state: &TouchState) {
        for is_team_0 in [true, false] {
            let Some(touch) = touch_state.primary_touch_event_for_team(is_team_0) else {
                continue;
            };
            let state = &mut self.team_states[team_index(is_team_0)];
            state.last_touch_time = Some(touch.time);
            if let Some(player) = touch.player.clone() {
                state.last_toucher = Some(player);
            }
        }
    }

    /// Emit at most one [`ThreatTouchEvent`] per team per frame.
    ///
    /// [`TouchState`] can report several simultaneous contacts on one frame
    /// (contested 50/50s, same-team double commits), but the change from the
    /// previous live frame's V to this frame's V is a single transition:
    /// crediting it to every same-team touch would count it once per toucher
    /// in the accumulator. The team's *primary* touch -- the latest,
    /// best-evidence contact per
    /// [`TouchState::primary_touch_event_for_team`], the same notion of "the"
    /// decisive touch that `TouchState` already encodes for the rest of the
    /// stats pipeline -- receives the whole transition.
    fn emit_touch_events(
        &mut self,
        frame: &FrameInfo,
        touch_state: &TouchState,
        values: [f32; 2],
        threat_features: &ThreatFeaturesState,
    ) {
        for is_team_0 in [true, false] {
            let Some(touch) = touch_state.primary_touch_event_for_team(is_team_0) else {
                continue;
            };
            if self.live_segments.last().is_some_and(|segment| {
                segment
                    .goal_time
                    .is_some_and(|goal_time| touch.time > goal_time)
            }) {
                continue;
            }
            let index = team_index(is_team_0);
            let value_before = self
                .previous_values
                .map(|previous| previous[index])
                .unwrap_or(values[index]);
            let pre_touch_features = threat_features.before_touch(touch.time, is_team_0);
            self.touch_events.push(ThreatTouchEvent {
                xg: pre_touch_features.as_ref().map(touch_xg_value),
                pre_touch_features,
                time: touch.time,
                frame: touch.frame,
                touch_id: touch.touch_id,
                detection_frame: frame.frame_number,
                detection_time: frame.time,
                team_is_team_0: is_team_0,
                player: touch.player.clone(),
                value_before,
                value_after: values[index],
            });
        }
    }

    /// Track episode state for one evaluated live frame. Episodes integrate
    /// `V * dt / tau` over exactly these frames -- the same live-play frames
    /// where V is evaluated -- from the frame that opens the episode through
    /// the frame that closes it (a value-drop close's final sub-threshold
    /// frame contributes too; stoppage/replay-end closes end at the last
    /// evaluated live frame, since non-live frames are never evaluated).
    fn update_episodes(&mut self, frame: &FrameInfo, values: [f32; 2]) {
        for (team_index, state) in self.team_states.iter_mut().enumerate() {
            let value = values[team_index];
            let last_toucher = state.last_toucher.clone();
            match state.active_episode.as_mut() {
                Some(active) => {
                    if value > active.peak_value {
                        active.peak_value = value;
                        active.peak_frame = frame.frame_number;
                        active.peak_time = frame.time;
                        active.credited_player = last_toucher;
                    }
                    active.threat_integral += Self::integral_contribution(value, frame.dt);
                    if value <= self.config.episode_end_threshold {
                        let active = state
                            .active_episode
                            .take()
                            .expect("active episode exists when closing");
                        self.episode_events.push(Self::event_from_active(
                            &active,
                            frame.frame_number,
                            frame.time,
                            team_index == 0,
                            ThreatEpisodeEndReason::ValueDropped,
                        ));
                    }
                }
                None => {
                    if value > self.config.episode_threshold {
                        state.active_episode = Some(ActiveThreatEpisode {
                            start_time: frame.time,
                            start_frame: frame.frame_number,
                            peak_value: value,
                            peak_frame: frame.frame_number,
                            peak_time: frame.time,
                            threat_integral: Self::integral_contribution(value, frame.dt),
                            credited_player: last_toucher,
                        });
                    }
                }
            }
        }
    }

    pub fn update_parts(
        &mut self,
        frame: &FrameInfo,
        gameplay: &GameplayState,
        events: &FrameEventsState,
        touch_state: &TouchState,
        threat_features: &ThreatFeaturesState,
    ) -> SubtrActorResult<()> {
        self.touch_events.begin_update();
        self.episode_events.begin_update();
        self.last_frame = Some((frame.frame_number, frame.time));

        self.observe_touches(touch_state);
        self.detect_goals(frame, gameplay, events);
        self.resolve_stale_pending_episodes(frame, gameplay.kickoff_phase_active());

        let Some(features) = threat_features.current_model().copied() else {
            if self.was_live
                || [true, false].into_iter().any(|team| {
                    touch_state
                        .primary_touch_event_for_team(team)
                        .is_some_and(|touch| {
                            frame.time - touch.time <= 0.5
                                && threat_features.before_touch(touch.time, team).is_some()
                        })
                })
            {
                self.emit_touch_events(
                    frame,
                    touch_state,
                    self.previous_values.unwrap_or([0.0; 2]),
                    threat_features,
                );
            }
            self.suspend_active_episodes(frame);
            if self.was_live {
                if let Some(segment) = self.live_segments.last_mut() {
                    segment.end_time = frame.time;
                    segment.resolved |= threat_features.observed_stoppage;
                }
                for state in self.team_states.iter_mut() {
                    state.last_toucher = None;
                    state.last_touch_time = None;
                }
            }
            self.previous_values = None;
            self.was_live = false;
            return Ok(());
        };
        if !self.was_live {
            self.live_segments.push(ThreatLiveSegment {
                start_time: frame.time,
                end_time: frame.time,
                resolved: false,
                scoring_team_is_team_0: None,
                goal_time: None,
            });
        } else if let Some(segment) = self.live_segments.last_mut() {
            segment.end_time = frame.time;
        }
        let values = [
            expected_goals_model::threat_value(&features[0]),
            expected_goals_model::threat_value(&features[1]),
        ];

        // Include sub-threshold frames in cumulative threat.
        for (team_index, value) in values.iter().enumerate() {
            self.team_threat_integrals[team_index] += Self::integral_contribution(*value, frame.dt);
        }

        self.emit_touch_events(frame, touch_state, values, threat_features);
        self.update_episodes(frame, values);
        self.previous_values = Some(values);
        self.was_live = true;
        Ok(())
    }

    pub fn finish_calculation(&mut self) -> SubtrActorResult<()> {
        self.touch_events.begin_update();
        self.episode_events.begin_update();
        let (end_frame, end_time) = self.last_frame.unwrap_or((0, 0.0));
        for (team_index, state) in self.team_states.iter_mut().enumerate() {
            if let Some(active) = state.active_episode.take() {
                let event = Self::event_from_active(
                    &active,
                    end_frame,
                    end_time,
                    team_index == 0,
                    ThreatEpisodeEndReason::ReplayEnd,
                );
                self.episode_events.push(event);
            }
            if let Some(pending) = state.pending_episode.take() {
                self.episode_events.push(pending.event);
            }
        }
        Ok(())
    }
}

#[cfg(test)]
#[path = "expected_goals_tests.rs"]
mod tests;
