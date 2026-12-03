/// Every ball archetype the game has shipped lives under this prefix
/// (`Ball_Default`, `Ball_Basketball`, `Ball_Puck`, `CubeBall`, `Ball_Breakout`,
/// `Ball_WorldCup`, ...). Matching the prefix rather than an explicit whitelist
/// means limited-time modes that introduce new ball archetypes are recognized
/// automatically instead of silently disabling touch detection match-wide.
pub(crate) static BALL_TYPE_PREFIX: &str = "Archetypes.Ball.";

pub(crate) static CAR_TYPE: &str = "Archetypes.Car.Car_Default";
/// Modes that customize the car (Knockout, offline Season, online freeplay)
/// spawn it from an archetype nested under their game event or mutator.
static NESTED_CAR_TYPE_SUFFIX: &str = ":CarArchetype";
static CAR_COMPONENT_TYPE_PREFIX: &str = "Archetypes.CarComponents.CarComponent_";
static NESTED_CAR_COMPONENT_TYPE_MARKER: &str = ":CarArchetype.";
static MUTATOR_TYPE_PREFIX: &str = "Archetypes.Mutators.";
pub(crate) static GAME_TYPE: &str = "Archetypes.GameEvent.GameEvent_Soccar";
/// Suffix of the game replication info archetype, whose package names the
/// rule set being played (`GameInfo_Basketball.GameInfo.GameInfo_Basketball:...`).
pub(crate) static GAME_INFO_TYPE_SUFFIX: &str = ":GameReplicationInfoArchetype";
pub(crate) static PLAYER_REPLICATION_KEY: &str = "Engine.Pawn:PlayerReplicationInfo";
pub(crate) static PLAYER_TYPE: &str = "TAGame.Default__PRI_TA";
pub(crate) static PLAYER_TYPE_PREFIX: &str = "TAGame.Default__PRI";

pub(crate) static BOOST_AMOUNT_KEY: &str = "TAGame.CarComponent_Boost_TA:ReplicatedBoostAmount";
pub(crate) static BOOST_REPLICATED_KEY: &str = "TAGame.CarComponent_Boost_TA:ReplicatedBoost";
pub(crate) static BALL_HIT_TEAM_NUM_KEY: &str = "TAGame.Ball_TA:HitTeamNum";
pub(crate) static DROPSHOT_TILE_DAMAGE_STATE_KEY: &str =
    "TAGame.BreakOutActor_Platform_TA:DamageState";
pub(crate) static BALL_EXPLOSION_DATA_KEY: &str = "TAGame.Ball_TA:ReplicatedExplosionData";
pub(crate) static BALL_EXPLOSION_DATA_EXTENDED_KEY: &str =
    "TAGame.Ball_TA:ReplicatedExplosionDataExtended";
pub(crate) static BOT_KEY: &str = "Engine.PlayerReplicationInfo:bBot";
pub(crate) static CAMERA_SETTINGS_PRI_KEY: &str = "TAGame.CameraSettingsActor_TA:PRI";
pub(crate) static CAMERA_SETTINGS_PROFILE_KEY: &str =
    "TAGame.CameraSettingsActor_TA:ProfileSettings";
// Dynamic, per-frame camera state replicated on the
// `TAGame.CameraSettingsActor_TA` actor (linked back to a player actor via
// [`CAMERA_SETTINGS_PRI_KEY`]). These let us reconstruct a player's actual
// in-game camera (ball cam toggle + look direction) during playback rather
// than synthesizing one from car/ball geometry.
pub(crate) static CAMERA_BALL_CAM_KEY: &str = "TAGame.CameraSettingsActor_TA:bUsingSecondaryCamera";
pub(crate) static CAMERA_BEHIND_VIEW_KEY: &str = "TAGame.CameraSettingsActor_TA:bUsingBehindView";
pub(crate) static CAMERA_PITCH_KEY: &str = "TAGame.CameraSettingsActor_TA:CameraPitch";
pub(crate) static CAMERA_YAW_KEY: &str = "TAGame.CameraSettingsActor_TA:CameraYaw";
pub(crate) static CLIENT_LOADOUTS_KEY: &str = "TAGame.PRI_TA:ClientLoadouts";
pub(crate) static COMPONENT_ACTIVE_KEY: &str = "TAGame.CarComponent_TA:ReplicatedActive";
pub(crate) static DEMOLISH_EXTENDED_KEY: &str = "TAGame.Car_TA:ReplicatedDemolishExtended";
pub(crate) static DEMOLISH_GOAL_EXPLOSION_KEY: &str =
    "TAGame.Car_TA:ReplicatedDemolishGoalExplosion";
pub(crate) static DODGES_REFRESHED_COUNTER_KEY: &str = "TAGame.Car_TA:DodgesRefreshedCounter";
pub(crate) static IGNORE_SYNCING_KEY: &str = "TAGame.RBActor_TA:bIgnoreSyncing";
pub(crate) static HANDBRAKE_KEY: &str = "TAGame.Vehicle_TA:bReplicatedHandbrake";
// Per-frame vehicle inputs replicated on the car's `TAGame.Vehicle_TA` actor.
// These drive accurate wheel steering/spin and engine state during playback.
pub(crate) static THROTTLE_KEY: &str = "TAGame.Vehicle_TA:ReplicatedThrottle";
pub(crate) static STEER_KEY: &str = "TAGame.Vehicle_TA:ReplicatedSteer";
pub(crate) static DRIVING_KEY: &str = "TAGame.Vehicle_TA:bDriving";
// Dodge impulse/torque replicated on the dodge component the instant a dodge
// fires; combined with `dodge_active` they give the exact flip direction.
pub(crate) static DODGE_IMPULSE_KEY: &str = "TAGame.CarComponent_Dodge_TA:DodgeImpulse";
pub(crate) static DODGE_TORQUE_KEY: &str = "TAGame.CarComponent_Dodge_TA:DodgeTorque";
pub(crate) static LAST_BOOST_AMOUNT_KEY: &str =
    "TAGame.CarComponent_Boost_TA:ReplicatedBoostAmount.Last";
pub(crate) static MATCH_ASSISTS_KEY: &str = "TAGame.PRI_TA:MatchAssists";
pub(crate) static MATCH_GOALS_KEY: &str = "TAGame.PRI_TA:MatchGoals";
pub(crate) static MATCH_SAVES_KEY: &str = "TAGame.PRI_TA:MatchSaves";
pub(crate) static MATCH_SCORE_KEY: &str = "TAGame.PRI_TA:MatchScore";
pub(crate) static BALL_TOUCHES_KEY: &str = "TAGame.PRI_TA:BallTouches";
pub(crate) static MATCH_FIRST_TOUCHES_KEY: &str = "TAGame.PRI_TA:MatchFirstTouches";
pub(crate) static MATCH_SHOTS_KEY: &str = "TAGame.PRI_TA:MatchShots";
pub(crate) static PLAYER_NAME_KEY: &str = "Engine.PlayerReplicationInfo:PlayerName";
pub(crate) static REPLICATED_SCORED_ON_TEAM_KEY: &str =
    "TAGame.GameEvent_Soccar_TA:ReplicatedScoredOnTeam";
pub(crate) static RIGID_BODY_STATE_KEY: &str = "TAGame.RBActor_TA:ReplicatedRBState";
pub(crate) static SECONDS_REMAINING_KEY: &str = "TAGame.GameEvent_Soccar_TA:SecondsRemaining";
pub(crate) static TEAM_GAME_SCORE_KEY: &str = "TAGame.Team_Soccar_TA:GameScore";
pub(crate) static TEAM_INFO_SCORE_KEY: &str = "Engine.TeamInfo:Score";
pub(crate) static REPLICATED_STATE_NAME_KEY: &str = "TAGame.GameEvent_TA:ReplicatedStateName";
pub(crate) static REPLICATED_GAME_STATE_TIME_REMAINING_KEY: &str =
    "TAGame.GameEvent_TA:ReplicatedGameStateTimeRemaining";
pub(crate) static MATCH_TYPE_CLASS_KEY: &str = "TAGame.GameEvent_TA:MatchTypeClass";
pub(crate) static BALL_HAS_BEEN_HIT_KEY: &str = "TAGame.GameEvent_Soccar_TA:bBallHasBeenHit";
pub(crate) static REPLICATED_GAME_PLAYLIST_KEY: &str = "ProjectX.GRI_X:ReplicatedGamePlaylist";
pub(crate) static TEAM_KEY: &str = "Engine.PlayerReplicationInfo:Team";
pub(crate) static UNIQUE_ID_KEY: &str = "Engine.PlayerReplicationInfo:UniqueId";
pub(crate) static VEHICLE_KEY: &str = "TAGame.CarComponent_TA:Vehicle";

pub(crate) static EMPTY_ACTOR_IDS: [boxcars::ActorId; 0] = [];

pub(crate) static MAX_DEMOLISH_KNOWN_FRAMES_PASSED: usize = 150;

pub(crate) fn is_player_type_object_name(name: &str) -> bool {
    name.starts_with(PLAYER_TYPE_PREFIX) && name.ends_with("_TA")
}

/// The car, or one of the car components the processor links to it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum CarActorKind {
    Car,
    Boost,
    Dodge,
    Jump,
    DoubleJump,
}

/// Classifies the archetype of a car or car component. Components are named
/// `CarComponent_<Kind>` by default, `<car archetype>.<Kind>` when the mode
/// customizes the car, and `Mutator_<Name>:<Kind>` when a mutator replaces one.
pub(crate) fn car_actor_kind(name: &str) -> Option<CarActorKind> {
    if name == CAR_TYPE || name.ends_with(NESTED_CAR_TYPE_SUFFIX) {
        return Some(CarActorKind::Car);
    }
    let component = name
        .strip_prefix(CAR_COMPONENT_TYPE_PREFIX)
        .or_else(|| {
            name.rsplit_once(NESTED_CAR_COMPONENT_TYPE_MARKER)
                .map(|(_, component)| component)
        })
        .or_else(|| {
            name.strip_prefix(MUTATOR_TYPE_PREFIX)?
                .split_once(':')
                .map(|(_, component)| component)
        })?;
    match component {
        "Boost" => Some(CarActorKind::Boost),
        "Dodge" => Some(CarActorKind::Dodge),
        "Jump" => Some(CarActorKind::Jump),
        "DoubleJump" => Some(CarActorKind::DoubleJump),
        _ => None,
    }
}

/// The class named by a game replication info archetype, such as
/// `GameInfo_Basketball`.
pub(crate) fn game_info_class_name(name: &str) -> Option<&str> {
    let path = name.strip_suffix(GAME_INFO_TYPE_SUFFIX)?;
    Some(path.rsplit_once('.').map_or(path, |(_, class)| class))
}

/// Whether a ball-prefixed archetype is a prop some modes spawn alongside the
/// ball in play (trajectory previews, obstacles, spawners, attached components).
pub(crate) fn is_auxiliary_ball_type_object_name(name: &str) -> bool {
    let Some(name) = name.strip_prefix(BALL_TYPE_PREFIX) else {
        return false;
    };
    name.starts_with("BallComponent")
        || ["Trajectory", "Obstacle", "Spawner"]
            .iter()
            .any(|marker| name.contains(marker))
}

#[cfg(test)]
#[path = "replay_keys_tests.rs"]
mod tests;
