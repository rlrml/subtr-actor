//! The replay-walking core: model actor state from raw `boxcars` frames and
//! track derived gameplay events.
//!
//! [`ReplayProcessor`] is the heart of the crate. Construct it from a parsed
//! [`boxcars::Replay`], then drive a [`Collector`] over it
//! with [`process`](ReplayProcessor::process) /
//! [`process_all`](ReplayProcessor::process_all). As it advances through the
//! network frames it maintains modeled [actor state](crate::actor_state),
//! resolves player/car/ball relationships, and records derived events such as
//! touches, boost-pad pickups, dodge refreshes, goals, demolishes, and player
//! stat changes.
//!
//! Collectors observe the processor through the read-only
//! [`ProcessorView`] interface, which exposes the queries
//! defined across this module (player lookups, rigid bodies, boost amounts,
//! etc.).
//!
//! # Per-frame updaters
//!
//! The processor's frame loop applies a fixed sequence of *updaters* — each an
//! `impl ReplayProcessor` method block in the `updaters` submodule (boost,
//! goals, demolishes, camera, player stats, tracking, mappings). They are
//! invoked in order on every frame; there is no central registry beyond that
//! call sequence in the frame loop.

use crate::util::hash::HashMap;
use crate::*;
use boxcars;

pub mod actor_state;
mod boost_pad_resolution;
mod replay_keys;
pub mod view;
pub use actor_state::*;
pub(crate) use boost_pad_resolution::*;
pub(crate) use replay_keys::*;
pub use view::*;

/// The discrete `(ball_cam, behind_view, driving)` toggle state tracked per
/// player to coalesce [`PlayerCameraStateChange`]s. Each is `None` until the
/// replay first replicates it.
pub(crate) type PlayerCameraToggleState = (Option<bool>, Option<bool>, Option<bool>);

/// Identifying payload of a replicated ball goal explosion, used to drop
/// keyframe re-sends at any time distance while accepting distinct goals even
/// when team scores lag.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct GoalExplosionSignature {
    pub(crate) actor: boxcars::ActorId,
    pub(crate) location_bits: [u32; 3],
    pub(crate) secondary_actor: Option<boxcars::ActorId>,
}

impl GoalExplosionSignature {
    pub(crate) fn from_attribute(attribute: &boxcars::Attribute) -> Option<Self> {
        match attribute {
            boxcars::Attribute::Explosion(explosion) => Some(Self {
                actor: explosion.actor,
                location_bits: [
                    explosion.location.x.to_bits(),
                    explosion.location.y.to_bits(),
                    explosion.location.z.to_bits(),
                ],
                secondary_actor: None,
            }),
            boxcars::Attribute::ExtendedExplosion(explosion) => Some(Self {
                actor: explosion.explosion.actor,
                location_bits: [
                    explosion.explosion.location.x.to_bits(),
                    explosion.explosion.location.y.to_bits(),
                    explosion.explosion.location.z.to_bits(),
                ],
                secondary_actor: Some(explosion.secondary_actor),
            }),
            _ => None,
        }
    }

    pub(crate) fn matches_previous(self, previous: Self) -> bool {
        self.actor == previous.actor
            && self.location_bits == previous.location_bits
            && (self.secondary_actor == previous.secondary_actor
                || self.secondary_actor.is_none()
                || previous.secondary_actor.is_none())
    }
}

pub(crate) fn attribute_type_name(attribute: &boxcars::Attribute) -> &'static str {
    match attribute {
        boxcars::Attribute::Boolean(_) => "Boolean",
        boxcars::Attribute::Byte(_) => "Byte",
        boxcars::Attribute::AppliedDamage(_) => "AppliedDamage",
        boxcars::Attribute::DamageState(_) => "DamageState",
        boxcars::Attribute::CamSettings(_) => "CamSettings",
        boxcars::Attribute::ClubColors(_) => "ClubColors",
        boxcars::Attribute::Demolish(_) => "Demolish",
        boxcars::Attribute::HonorDuelChallenge(_) => "HonorDuelChallenge",
        boxcars::Attribute::DemolishExtended(_) => "DemolishExtended",
        boxcars::Attribute::DemolishFx(_) => "DemolishFx",
        boxcars::Attribute::Enum(_) => "Enum",
        boxcars::Attribute::Explosion(_) => "Explosion",
        boxcars::Attribute::ExtendedExplosion(_) => "ExtendedExplosion",
        boxcars::Attribute::FlaggedByte(_, _) => "FlaggedByte",
        boxcars::Attribute::ActiveActor(_) => "ActiveActor",
        boxcars::Attribute::Float(_) => "Float",
        boxcars::Attribute::GameMode(_, _) => "GameMode",
        boxcars::Attribute::Int(_) => "Int",
        boxcars::Attribute::Int64(_) => "Int64",
        boxcars::Attribute::Loadout(_) => "Loadout",
        boxcars::Attribute::TeamLoadout(_) => "TeamLoadout",
        boxcars::Attribute::Location(_) => "Location",
        boxcars::Attribute::MusicStinger(_) => "MusicStinger",
        boxcars::Attribute::PlayerHistoryKey(_) => "PlayerHistoryKey",
        boxcars::Attribute::Pickup(_) => "Pickup",
        boxcars::Attribute::PickupNew(_) => "PickupNew",
        boxcars::Attribute::QWord(_) => "QWord",
        boxcars::Attribute::Welded(_) => "Welded",
        boxcars::Attribute::Title(_, _, _, _, _, _, _, _) => "Title",
        boxcars::Attribute::TeamPaint(_) => "TeamPaint",
        boxcars::Attribute::RigidBody(_) => "RigidBody",
        boxcars::Attribute::String(_) => "String",
        boxcars::Attribute::UniqueId(_) => "UniqueId",
        boxcars::Attribute::Reservation(_) => "Reservation",
        boxcars::Attribute::PartyLeader(_) => "PartyLeader",
        boxcars::Attribute::PrivateMatch(_) => "PrivateMatch",
        boxcars::Attribute::LoadoutOnline(_) => "LoadoutOnline",
        boxcars::Attribute::LoadoutsOnline(_) => "LoadoutsOnline",
        boxcars::Attribute::StatEvent(_) => "StatEvent",
        boxcars::Attribute::Rotation(_) => "Rotation",
        boxcars::Attribute::RepStatTitle(_) => "RepStatTitle",
        boxcars::Attribute::PickupInfo(_) => "PickupInfo",
        boxcars::Attribute::Impulse(_) => "Impulse",
        boxcars::Attribute::ReplicatedBoost(_) => "ReplicatedBoost",
        boxcars::Attribute::LogoData(_) => "LogoData",
        _ => "Unknown",
    }
}

/// Attempts to match an attribute value with the given type.
///
/// # Arguments
///
/// * `$value` - An expression that yields the attribute value.
/// * `$type` - The expected enum path.
///
/// If the attribute matches the specified type, it is returned wrapped in an
/// [`Ok`] variant of a [`Result`]. If the attribute doesn't match, it results in an
/// [`Err`] variant with a [`SubtrActorError`], specifying the expected type and
/// the actual type.
#[macro_export]
macro_rules! attribute_match {
    ($value:expr_2021, $type:path $(,)?) => {{
        let attribute = $value;
        if let $type(value) = attribute {
            Ok(value)
        } else {
            SubtrActorError::new_result(SubtrActorErrorVariant::UnexpectedAttributeType {
                expected_type: stringify!($type),
                actual_type: attribute_type_name(&attribute),
            })
        }
    }};
}

/// Obtains an attribute from a map and ensures it matches the expected type.
///
/// # Arguments
///
/// * `$self` - The struct or instance on which the function is invoked.
/// * `$map` - The data map.
/// * `$prop` - The attribute key.
/// * `$type` - The expected enum path.
#[macro_export]
macro_rules! get_attribute_errors_expected {
    ($self:ident, $map:expr_2021, $prop:expr_2021, $type:path) => {
        $self
            .get_attribute($map, $prop)
            .and_then(|found| attribute_match!(found, $type))
    };
}

/// Obtains an actor attribute and ensures it matches the expected type.
///
/// # Arguments
///
/// * `$self` - The struct or instance on which the function is invoked.
/// * `$actor` - The actor identifier.
/// * `$prop` - The attribute key.
/// * `$type` - The expected enum path.
macro_rules! get_actor_attribute_matching {
    ($self:ident, $actor:expr_2021, $prop:expr_2021, $type:path) => {
        $self
            .get_actor_attribute($actor, $prop)
            .and_then(|found| attribute_match!(found, $type))
    };
}

/// Obtains a derived attribute from a map and ensures it matches the expected
/// type.
///
/// # Arguments
///
/// * `$map` - The data map.
/// * `$key` - The attribute key.
/// * `$type` - The expected enum path.
macro_rules! get_derived_attribute {
    ($map:expr_2021, $key:expr_2021, $type:path) => {
        $map.get($key)
            .ok_or_else(|| {
                SubtrActorError::new(SubtrActorErrorVariant::DerivedKeyValueNotFound {
                    name: $key.to_string(),
                })
            })
            .and_then(|found| attribute_match!(&found.0, $type))
    };
}

#[derive(Clone, Default)]
struct CachedObjectIds {
    player_types: Vec<boxcars::ObjectId>,
    /// Car and car-component archetypes, in object id order.
    car_actor_kinds: Vec<(boxcars::ObjectId, CarActorKind)>,
    /// Ball archetypes, the ball in play ahead of auxiliary props.
    ball_types: Vec<boxcars::ObjectId>,
    unique_id: Option<boxcars::ObjectId>,
    team: Option<boxcars::ObjectId>,
    bot: Option<boxcars::ObjectId>,
    client_loadouts: Option<boxcars::ObjectId>,
    player_replication: Option<boxcars::ObjectId>,
    vehicle: Option<boxcars::ObjectId>,
    boost_replicated: Option<boxcars::ObjectId>,
    boost_amount: Option<boxcars::ObjectId>,
    component_active: Option<boxcars::ObjectId>,
    seconds_remaining: Option<boxcars::ObjectId>,
    replicated_state_name: Option<boxcars::ObjectId>,
    replicated_game_state_time_remaining: Option<boxcars::ObjectId>,
    match_type_class: Option<boxcars::ObjectId>,
    ball_has_been_hit: Option<boxcars::ObjectId>,
    replicated_game_playlist: Option<boxcars::ObjectId>,
    ball_hit_team_num: Option<boxcars::ObjectId>,
    dropshot_tile_damage_state: Option<boxcars::ObjectId>,
    ball_touches: Option<boxcars::ObjectId>,
    dodges_refreshed_counter: Option<boxcars::ObjectId>,
    camera_settings_pri: Option<boxcars::ObjectId>,
    camera_settings_profile: Option<boxcars::ObjectId>,
    game_type: Option<boxcars::ObjectId>,
    rigid_body_state: Option<boxcars::ObjectId>,
    replicated_scored_on_team: Option<boxcars::ObjectId>,
    team_game_score: Option<boxcars::ObjectId>,
    handbrake: Option<boxcars::ObjectId>,
    dodge_torque: Option<boxcars::ObjectId>,
    match_goals: Option<boxcars::ObjectId>,
    match_assists: Option<boxcars::ObjectId>,
    match_saves: Option<boxcars::ObjectId>,
    match_shots: Option<boxcars::ObjectId>,
    match_score: Option<boxcars::ObjectId>,
    match_first_touches: Option<boxcars::ObjectId>,
    player_name: Option<boxcars::ObjectId>,
    ignore_syncing: Option<boxcars::ObjectId>,
    ball_explosion_data: Option<boxcars::ObjectId>,
    ball_explosion_data_extended: Option<boxcars::ObjectId>,
}

impl CachedObjectIds {
    fn car_actor_kind(&self, object_id: boxcars::ObjectId) -> Option<CarActorKind> {
        self.car_actor_kinds
            .iter()
            .find(|(kind_object_id, _)| *kind_object_id == object_id)
            .map(|(_, kind)| *kind)
    }

    fn from_name_map(name_to_object_id: &HashMap<String, boxcars::ObjectId>) -> Self {
        let cached = |name| name_to_object_id.get(name).copied();
        let mut player_types = name_to_object_id
            .iter()
            .filter_map(|(name, object_id)| is_player_type_object_name(name).then_some(*object_id))
            .collect::<Vec<_>>();
        player_types.sort_by_key(|object_id| object_id.0);
        let mut car_actor_kinds = name_to_object_id
            .iter()
            .filter_map(|(name, object_id)| Some((*object_id, car_actor_kind(name)?)))
            .collect::<Vec<_>>();
        car_actor_kinds.sort_by_key(|(object_id, _)| object_id.0);
        let mut ball_types = name_to_object_id
            .iter()
            .filter(|(name, _)| name.starts_with(BALL_TYPE_PREFIX))
            .map(|(name, object_id)| (is_auxiliary_ball_type_object_name(name), *object_id))
            .collect::<Vec<_>>();
        ball_types.sort_by_key(|(is_auxiliary, object_id)| (*is_auxiliary, object_id.0));
        let ball_types = ball_types
            .into_iter()
            .map(|(_, object_id)| object_id)
            .collect();
        Self {
            player_types,
            car_actor_kinds,
            ball_types,
            unique_id: cached(UNIQUE_ID_KEY),
            team: cached(TEAM_KEY),
            bot: cached(BOT_KEY),
            client_loadouts: cached(CLIENT_LOADOUTS_KEY),
            player_replication: cached(PLAYER_REPLICATION_KEY),
            vehicle: cached(VEHICLE_KEY),
            boost_replicated: cached(BOOST_REPLICATED_KEY),
            boost_amount: cached(BOOST_AMOUNT_KEY),
            component_active: cached(COMPONENT_ACTIVE_KEY),
            seconds_remaining: cached(SECONDS_REMAINING_KEY),
            replicated_state_name: cached(REPLICATED_STATE_NAME_KEY),
            replicated_game_state_time_remaining: cached(REPLICATED_GAME_STATE_TIME_REMAINING_KEY),
            match_type_class: cached(MATCH_TYPE_CLASS_KEY),
            ball_has_been_hit: cached(BALL_HAS_BEEN_HIT_KEY),
            replicated_game_playlist: cached(REPLICATED_GAME_PLAYLIST_KEY),
            ball_hit_team_num: cached(BALL_HIT_TEAM_NUM_KEY),
            dropshot_tile_damage_state: cached(DROPSHOT_TILE_DAMAGE_STATE_KEY),
            ball_touches: cached(BALL_TOUCHES_KEY),
            dodges_refreshed_counter: cached(DODGES_REFRESHED_COUNTER_KEY),
            camera_settings_pri: cached(CAMERA_SETTINGS_PRI_KEY),
            camera_settings_profile: cached(CAMERA_SETTINGS_PROFILE_KEY),
            game_type: cached(GAME_TYPE),
            rigid_body_state: cached(RIGID_BODY_STATE_KEY),
            replicated_scored_on_team: cached(REPLICATED_SCORED_ON_TEAM_KEY),
            team_game_score: cached(TEAM_GAME_SCORE_KEY),
            handbrake: cached(HANDBRAKE_KEY),
            dodge_torque: cached(DODGE_TORQUE_KEY),
            match_goals: cached(MATCH_GOALS_KEY),
            match_assists: cached(MATCH_ASSISTS_KEY),
            match_saves: cached(MATCH_SAVES_KEY),
            match_shots: cached(MATCH_SHOTS_KEY),
            match_score: cached(MATCH_SCORE_KEY),
            match_first_touches: cached(MATCH_FIRST_TOUCHES_KEY),
            player_name: cached(PLAYER_NAME_KEY),
            ignore_syncing: cached(IGNORE_SYNCING_KEY),
            ball_explosion_data: cached(BALL_EXPLOSION_DATA_KEY),
            ball_explosion_data_extended: cached(BALL_EXPLOSION_DATA_EXTENDED_KEY),
        }
    }
}

mod bootstrap;
mod debug;
mod player_queries;
mod queries;
mod updaters;

/// The [`ReplayProcessor`] struct is a pivotal component in `subtr-actor`'s
/// replay parsing pipeline. It is designed to process and traverse an actor
/// graph of a Rocket League replay, and expose methods for collectors to gather
/// specific data points as it progresses through the replay.
///
/// The processor pushes frames from a replay through an [`ActorStateModeler`],
/// which models the state all actors in the replay at a given point in time.
/// The [`ReplayProcessor`] also maintains various mappings to allow efficient
/// lookup and traversal of the actor graph, thus assisting [`Collector`]
/// instances in their data accumulation tasks.
///
/// The primary method of this struct is [`process`](ReplayProcessor::process),
/// which takes a collector and processes the replay. As it traverses the
/// replay, it calls the [`Collector::process_frame`] method of the passed
/// collector, passing the current frame along with its contextual data. This
/// allows the collector to extract specific data from each frame as needed.
///
/// The [`ReplayProcessor`] also provides a number of helper methods for
/// navigating the actor graph and extracting information, such as
/// [`get_ball_rigid_body`](ReplayProcessor::get_ball_rigid_body),
/// [`get_player_name`](ReplayProcessor::get_player_name),
/// [`get_player_team_key`](ReplayProcessor::get_player_team_key),
/// [`get_player_is_team_0`](ReplayProcessor::get_player_is_team_0), and
/// [`get_player_rigid_body`](ReplayProcessor::get_player_rigid_body).
///
/// # See Also
///
/// * [`ActorStateModeler`]: A struct used to model the states of multiple
///   actors at a given point in time.
/// * [`Collector`]: A trait implemented by objects that wish to collect data as
///   the `ReplayProcessor` processes a replay.
pub struct ReplayProcessor<'a> {
    /// The replay currently being traversed.
    pub replay: &'a boxcars::Replay,
    spatial_normalization_factor: f32,
    rigid_body_velocity_normalization_factor: f32,
    uses_legacy_rigid_body_rotation: bool,
    cached_object_ids: CachedObjectIds,
    is_boost_pad_object: Vec<bool>,
    /// Modeled actor state for the current replay frame.
    pub actor_state: ActorStateModeler,
    /// Mapping from object ids to their replay object names.
    pub object_id_to_name: HashMap<boxcars::ObjectId, String>,
    /// Reverse lookup from replay object names to object ids.
    pub name_to_object_id: HashMap<String, boxcars::ObjectId>,
    /// Cached actor id for the replay ball when known.
    pub ball_actor_id: Option<boxcars::ActorId>,
    /// Best known game-type metadata for this replay.
    pub game_type_details: ReplayGameTypeDetails,
    /// Stable ordering of team 0 players.
    pub team_zero: Vec<PlayerId>,
    /// Stable ordering of team 1 players.
    pub team_one: Vec<PlayerId>,
    /// Mapping from player ids to their player-controller actor ids.
    pub player_to_actor_id: HashMap<PlayerId, boxcars::ActorId>,
    /// Mapping from player-controller actors to their replicated loadouts.
    pub player_actor_to_loadout: HashMap<boxcars::ActorId, boxcars::TeamLoadout>,
    /// Mapping from player-controller actors to their replicated camera presets.
    ///
    /// Like `player_actor_to_loadout`, this is captured while frames are
    /// processed (camera-settings actors can be deleted mid-replay) and
    /// persists across [`reset`](Self::reset).
    pub player_actor_to_camera_settings: HashMap<boxcars::ActorId, PlayerCameraSettings>,
    /// Mapping from camera-settings actors to the player-controller actor they
    /// replicate for, used to join the two camera attributes whichever order
    /// they arrive in.
    camera_settings_actor_to_player_actor: HashMap<boxcars::ActorId, boxcars::ActorId>,
    /// Reverse of [`Self::camera_settings_actor_to_player_actor`]: maps a
    /// player-controller actor to its camera-settings actor so frame-time
    /// queries can read the per-frame camera state (ball cam, pitch, yaw)
    /// replicated on that actor.
    player_actor_to_camera_settings_actor: HashMap<boxcars::ActorId, boxcars::ActorId>,
    /// Mapping from camera-settings actors to their last replicated preset.
    camera_settings_actor_to_settings: HashMap<boxcars::ActorId, PlayerCameraSettings>,
    /// Mapping from player-controller actors to car actors.
    pub player_to_car: HashMap<boxcars::ActorId, boxcars::ActorId>,
    /// Mapping from player-controller actors to team actors.
    pub player_to_team: HashMap<boxcars::ActorId, boxcars::ActorId>,
    /// Reverse mapping from car actors to player-controller actors.
    pub car_to_player: HashMap<boxcars::ActorId, boxcars::ActorId>,
    /// Mapping from car actors to boost component actors.
    pub car_to_boost: HashMap<boxcars::ActorId, boxcars::ActorId>,
    /// Mapping from car actors to jump component actors.
    pub car_to_jump: HashMap<boxcars::ActorId, boxcars::ActorId>,
    /// Mapping from car actors to double-jump component actors.
    pub car_to_double_jump: HashMap<boxcars::ActorId, boxcars::ActorId>,
    /// Mapping from car actors to dodge component actors.
    pub car_to_dodge: HashMap<boxcars::ActorId, boxcars::ActorId>,
    /// All boost-pad events observed so far in the replay.
    pub boost_pad_events: Vec<BoostPadEvent>,
    current_frame_boost_pad_events: Vec<BoostPadEvent>,
    boost_pad_pickup_sequence_times: HashMap<(String, u8), f32>,
    boost_pad_resolution: BoostPadResolutionState,
    /// All touch events observed so far in the replay.
    pub touch_events: Vec<TouchEvent>,
    current_frame_touch_events: Vec<TouchEvent>,
    /// All Dropshot floor tile state changes observed so far in the replay.
    pub dropshot_tile_events: Vec<DropshotTileEvent>,
    dropshot_tile_states: HashMap<usize, DropshotTileState>,
    /// All dodge-refresh events observed so far in the replay.
    pub dodge_refreshed_events: Vec<DodgeRefreshedEvent>,
    current_frame_dodge_refreshed_events: Vec<DodgeRefreshedEvent>,
    dodge_refreshed_counters: HashMap<(PlayerId, boxcars::ActorId), i32>,
    /// Coalesced camera/vehicle-toggle changes (ball cam, behind-view, driving)
    /// paired with the player they belong to, in frame order. Appended only when
    /// a toggle changes; grouped by player when assembled into `ReplayData`.
    pub player_camera_events: Vec<(PlayerId, PlayerCameraStateChange)>,
    /// Last discrete `(ball_cam, behind_view, driving)` state emitted per
    /// player, used to coalesce [`Self::player_camera_events`].
    player_camera_state_last: HashMap<PlayerId, PlayerCameraToggleState>,
    /// All goal events observed so far in the replay.
    pub goal_events: Vec<GoalEvent>,
    current_frame_goal_events: Vec<GoalEvent>,
    pub(crate) last_goal_explosion_signature: Option<GoalExplosionSignature>,
    /// All shot/save/assist-style stat events observed so far in the replay.
    pub player_stat_events: Vec<PlayerStatEvent>,
    current_frame_player_stat_events: Vec<PlayerStatEvent>,
    ball_touch_counters: HashMap<boxcars::ActorId, i32>,
    reported_ball_contacts: Vec<(PlayerId, f32)>,
    first_touch_counters: HashMap<PlayerId, i32>,
    last_first_touch_award: Option<KickoffTouchCredit>,
    player_stat_counters: HashMap<(PlayerId, PlayerStatEventKind), i32>,
    /// All demolishes observed so far in the replay.
    pub demolishes: Vec<DemolishInfo>,
    current_frame_demolishes: Vec<DemolishInfo>,
    failed_demolishes: Vec<FailedDemolish>,
    deleted_mapping_actor_ids: crate::util::hash::HashSet<boxcars::ActorId>,
    demolish_format: Option<DemolishFormat>,
    kickoff_phase_active_last_frame: bool,
    last_processed_frame_index: Option<usize>,
}

struct FailedDemolish {
    attribute: DemolishAttribute,
    first_frame: usize,
    waiting_for_players: bool,
}

impl<'a> ReplayProcessor<'a> {
    const LEGACY_RIGID_BODY_NET_VERSION_CUTOFF: i32 = 5;
    const LEGACY_RIGID_BODY_ROTATION_NET_VERSION_CUTOFF: i32 = 7;
    const LEGACY_RIGID_BODY_LOCATION_FACTOR: f32 = 100.0;
    const LEGACY_RIGID_BODY_VELOCITY_FACTOR: f32 = 10.0;

    fn uses_legacy_rigid_body_vector_scale(net_version: Option<i32>) -> bool {
        net_version.is_none_or(|version| version < Self::LEGACY_RIGID_BODY_NET_VERSION_CUTOFF)
    }

    fn uses_legacy_rigid_body_rotation_for_net_version(net_version: Option<i32>) -> bool {
        net_version
            .is_none_or(|version| version < Self::LEGACY_RIGID_BODY_ROTATION_NET_VERSION_CUTOFF)
    }

    fn rigid_body_location_normalization_factor_for_net_version(net_version: Option<i32>) -> f32 {
        if Self::uses_legacy_rigid_body_vector_scale(net_version) {
            Self::LEGACY_RIGID_BODY_LOCATION_FACTOR
        } else {
            1.0
        }
    }

    fn rigid_body_velocity_normalization_factor_for_net_version(net_version: Option<i32>) -> f32 {
        if Self::uses_legacy_rigid_body_vector_scale(net_version) {
            Self::LEGACY_RIGID_BODY_VELOCITY_FACTOR
        } else {
            1.0
        }
    }

    /// Constructs a new [`ReplayProcessor`] instance with the provided replay.
    ///
    /// # Arguments
    ///
    /// * `replay` - A reference to the [`boxcars::Replay`] to be processed.
    ///
    /// # Returns
    ///
    /// Returns a [`SubtrActorResult`] of [`ReplayProcessor`]. In the process of
    /// initialization, the [`ReplayProcessor`]: - Maps each object id in the
    /// replay to its corresponding name. - Initializes empty state and
    /// attribute maps. - Sets the player order from either replay headers or
    /// frames, if available.
    pub fn new(replay: &'a boxcars::Replay) -> SubtrActorResult<Self> {
        let mut object_id_to_name = HashMap::default();
        let mut name_to_object_id = HashMap::default();
        let spatial_normalization_factor =
            Self::rigid_body_location_normalization_factor_for_net_version(replay.net_version);
        let rigid_body_velocity_normalization_factor =
            Self::rigid_body_velocity_normalization_factor_for_net_version(replay.net_version);
        let uses_legacy_rigid_body_rotation =
            Self::uses_legacy_rigid_body_rotation_for_net_version(replay.net_version);
        for (id, name) in replay.objects.iter().enumerate() {
            let object_id = boxcars::ObjectId(id as i32);
            object_id_to_name.insert(object_id, name.clone());
            name_to_object_id.insert(name.clone(), object_id);
        }
        let cached_object_ids = CachedObjectIds::from_name_map(&name_to_object_id);
        let game_type_details = ReplayGameTypeDetails::from_headers(&replay.properties)
            .with_game_mode_signals(
                replay
                    .objects
                    .iter()
                    .find_map(|name| game_info_class_name(name))
                    .map(ToOwned::to_owned),
                cached_object_ids
                    .ball_types
                    .first()
                    .and_then(|object_id| object_id_to_name.get(object_id))
                    .and_then(|name| name.strip_prefix(BALL_TYPE_PREFIX))
                    .map(ToOwned::to_owned),
            );
        let mut processor = Self {
            actor_state: ActorStateModeler::new(),
            replay,
            spatial_normalization_factor,
            rigid_body_velocity_normalization_factor,
            uses_legacy_rigid_body_rotation,
            cached_object_ids,
            is_boost_pad_object: replay
                .objects
                .iter()
                .map(|name| name.contains("VehiclePickup_Boost_TA"))
                .collect(),
            object_id_to_name,
            name_to_object_id,
            game_type_details,
            team_zero: Vec::new(),
            team_one: Vec::new(),
            ball_actor_id: None,
            player_to_car: HashMap::default(),
            player_to_team: HashMap::default(),
            player_to_actor_id: HashMap::default(),
            player_actor_to_loadout: HashMap::default(),
            player_actor_to_camera_settings: HashMap::default(),
            camera_settings_actor_to_player_actor: HashMap::default(),
            player_actor_to_camera_settings_actor: HashMap::default(),
            camera_settings_actor_to_settings: HashMap::default(),
            car_to_player: HashMap::default(),
            car_to_boost: HashMap::default(),
            car_to_jump: HashMap::default(),
            car_to_double_jump: HashMap::default(),
            car_to_dodge: HashMap::default(),
            boost_pad_events: Vec::new(),
            current_frame_boost_pad_events: Vec::new(),
            boost_pad_pickup_sequence_times: HashMap::default(),
            boost_pad_resolution: BoostPadResolutionState::for_layout(
                crate::boost_pad_locations::boost_pad_layout_for_arena(
                    ArenaGeometry::for_replay_headers(&replay.properties).as_ref(),
                ),
            ),
            touch_events: Vec::new(),
            current_frame_touch_events: Vec::new(),
            dropshot_tile_events: Vec::new(),
            dropshot_tile_states: HashMap::default(),
            dodge_refreshed_events: Vec::new(),
            current_frame_dodge_refreshed_events: Vec::new(),
            dodge_refreshed_counters: HashMap::default(),
            player_camera_events: Vec::new(),
            player_camera_state_last: HashMap::default(),
            goal_events: Vec::new(),
            current_frame_goal_events: Vec::new(),
            last_goal_explosion_signature: None,
            player_stat_events: Vec::new(),
            current_frame_player_stat_events: Vec::new(),
            ball_touch_counters: HashMap::default(),
            reported_ball_contacts: Vec::new(),
            first_touch_counters: HashMap::default(),
            last_first_touch_award: None,
            player_stat_counters: HashMap::default(),
            demolishes: Vec::new(),
            current_frame_demolishes: Vec::new(),
            failed_demolishes: Vec::new(),
            deleted_mapping_actor_ids: Default::default(),
            demolish_format: None,
            kickoff_phase_active_last_frame: false,
            last_processed_frame_index: None,
        };
        processor
            .set_player_order_from_headers()
            .or_else(|_| processor.set_player_order_from_frames())?;

        Ok(processor)
    }

    /// Returns the scale factor applied when normalizing replay spatial values.
    pub fn spatial_normalization_factor(&self) -> f32 {
        self.spatial_normalization_factor
    }

    /// Returns the scale factor applied when normalizing rigid-body linear and angular velocity.
    pub fn rigid_body_velocity_normalization_factor(&self) -> f32 {
        self.rigid_body_velocity_normalization_factor
    }

    fn sync_player_order_from_known_mappings(&mut self) {
        let mut updates = Vec::new();
        for player_id in self.player_to_actor_id.keys() {
            // Keep existing player order stable for collectors such as
            // `NDArrayCollector` that expect a fixed column layout.
            if self.team_zero.contains(player_id) || self.team_one.contains(player_id) {
                continue;
            }
            let Ok(is_team_0) = self.get_player_is_team_0(player_id) else {
                continue;
            };
            updates.push((player_id.clone(), is_team_0));
        }
        if updates.len() > 1 {
            updates.sort_by(|(left, _), (right, _)| {
                crate::util::debug_key::cmp_player_ids(left, right)
            });
        }
        for (player_id, is_team_0) in updates {
            if is_team_0 {
                self.team_zero.push(player_id);
            } else {
                self.team_one.push(player_id);
            }
        }
    }

    pub(crate) fn insert_player_actor_id(
        &mut self,
        player_id: PlayerId,
        actor_id: boxcars::ActorId,
    ) {
        let stale_player_ids = self
            .player_to_actor_id
            .iter()
            .filter(|(existing_player_id, existing_actor_id)| {
                **existing_actor_id == actor_id && **existing_player_id != player_id
            })
            .map(|(existing_player_id, _existing_actor_id)| existing_player_id.clone())
            .collect::<Vec<_>>();

        for stale_player_id in stale_player_ids {
            self.player_to_actor_id.remove(&stale_player_id);
            self.team_zero
                .retain(|ordered_player_id| ordered_player_id != &stale_player_id);
            self.team_one
                .retain(|ordered_player_id| ordered_player_id != &stale_player_id);
        }

        self.player_to_actor_id.insert(player_id, actor_id);
    }

    fn normalize_vector_by_factor(
        &self,
        vector: boxcars::Vector3f,
        factor: f32,
    ) -> boxcars::Vector3f {
        if (factor - 1.0).abs() < f32::EPSILON {
            vector
        } else {
            boxcars::Vector3f {
                x: vector.x * factor,
                y: vector.y * factor,
                z: vector.z * factor,
            }
        }
    }

    fn normalize_vector(&self, vector: boxcars::Vector3f) -> boxcars::Vector3f {
        self.normalize_vector_by_factor(vector, self.spatial_normalization_factor)
    }

    fn normalize_rigid_body_velocity(&self, vector: boxcars::Vector3f) -> boxcars::Vector3f {
        self.normalize_vector_by_factor(vector, self.rigid_body_velocity_normalization_factor)
    }

    fn normalize_optional_rigid_body_velocity(
        &self,
        vector: Option<boxcars::Vector3f>,
    ) -> Option<boxcars::Vector3f> {
        vector.map(|value| self.normalize_rigid_body_velocity(value))
    }

    fn normalize_rigid_body_rotation(&self, rotation: boxcars::Quaternion) -> boxcars::Quaternion {
        if !self.uses_legacy_rigid_body_rotation {
            return rotation;
        }

        // Older replays store rigid-body rotation as fixed compressed
        // (pitch, yaw, roll), not as the modern quaternion shape. The decoded
        // legacy roll component is opposite the modern angular-velocity sign.
        let normalized = glam::Quat::from_euler(
            glam::EulerRot::ZYX,
            rotation.y * std::f32::consts::PI,
            rotation.x * std::f32::consts::PI,
            -rotation.z * std::f32::consts::PI,
        );
        boxcars::Quaternion {
            x: normalized.x,
            y: normalized.y,
            z: normalized.z,
            w: normalized.w,
        }
    }

    fn normalize_rigid_body(&self, rigid_body: &boxcars::RigidBody) -> boxcars::RigidBody {
        if (self.spatial_normalization_factor - 1.0).abs() < f32::EPSILON
            && (self.rigid_body_velocity_normalization_factor - 1.0).abs() < f32::EPSILON
            && !self.uses_legacy_rigid_body_rotation
        {
            *rigid_body
        } else {
            boxcars::RigidBody {
                sleeping: rigid_body.sleeping,
                location: self.normalize_vector(rigid_body.location),
                rotation: self.normalize_rigid_body_rotation(rigid_body.rotation),
                linear_velocity: self
                    .normalize_optional_rigid_body_velocity(rigid_body.linear_velocity),
                angular_velocity: self
                    .normalize_optional_rigid_body_velocity(rigid_body.angular_velocity),
            }
        }
    }

    fn required_cached_object_id(
        &self,
        object_id: Option<boxcars::ObjectId>,
        name: &'static str,
    ) -> SubtrActorResult<boxcars::ObjectId> {
        object_id
            .ok_or_else(|| SubtrActorError::new(SubtrActorErrorVariant::ObjectIdNotFound { name }))
    }

    /// [`Self::process`] takes a [`Collector`] as an argument and iterates over
    /// each frame in the replay, updating the internal state of the processor
    /// and other relevant mappings based on the current frame.
    ///
    /// After each a frame is processed, [`Collector::process_frame`] of the
    /// collector is called. The [`TimeAdvance`] return value of this call into
    /// [`Collector::process_frame`] is used to determine what happens next: in
    /// the case of [`TimeAdvance::Time`], the current time is set to the provided
    /// absolute timestamp. It must be finite and later than the current sample,
    /// or processing returns an error. Only when it exceeds the frame timestamp
    /// do we process the next frame. This mechanism allows fine
    /// grained control of frame processing, and the frequency of invocations of
    /// the [`Collector`]. If time is advanced by less than the delay between
    /// frames, the collector will be called more than once per frame, and can
    /// use functions like [`Self::get_interpolated_player_rigid_body`] to get
    /// values that are interpolated between frames. Its also possible to skip
    /// over frames by providing time advance values that are sufficiently
    /// large.
    ///
    /// At the end of processing, it checks to make sure that no unknown players
    /// were encountered during the replay. If any unknown players are found, an
    /// error is returned.
    pub fn process<H: Collector>(&mut self, handler: &mut H) -> SubtrActorResult<()> {
        // Initially, we set target_time to NextFrame to ensure the collector
        // will process the first frame.
        let mut target_time = TimeAdvance::NextFrame;
        for (index, frame) in self
            .replay
            .network_frames
            .as_ref()
            .ok_or_else(|| SubtrActorError::new(SubtrActorErrorVariant::NoNetworkFrames))?
            .frames
            .iter()
            .enumerate()
        {
            // Update the internal state of the processor based on the current frame
            self.advance_frame(frame, index)?;

            // Get the time to process for this frame. If target_time is set to
            // NextFrame, we use the time of the current frame.
            let mut current_time = match &target_time {
                TimeAdvance::Time(t) => *t,
                TimeAdvance::NextFrame => frame.time,
            };

            while current_time <= frame.time {
                // Call the handler to process the frame and get the time for
                // the next frame the handler wants to process
                target_time = handler.process_frame(self, frame, index, current_time)?;
                // If the handler specified a specific time, update current_time
                // to that time. If the handler specified NextFrame, we break
                // out of the loop to move on to the next frame in the replay.
                // This design allows the handler to have control over the frame
                // rate, including the possibility of skipping frames.
                if let TimeAdvance::Time(new_target) = target_time {
                    if !new_target.is_finite() || new_target <= current_time {
                        return SubtrActorError::new_result(
                            SubtrActorErrorVariant::InvalidTimeAdvance {
                                frame_index: index,
                                current_time,
                                target_time: new_target,
                            },
                        );
                    }
                    current_time = new_target;
                } else {
                    break;
                }
            }
        }
        handler.finish_replay(self)?;
        Ok(())
    }

    fn advance_frame(&mut self, frame: &boxcars::Frame, index: usize) -> SubtrActorResult<()> {
        self.last_processed_frame_index = Some(index);
        self.actor_state.process_frame(frame, index)?;
        self.update_game_type_details();
        self.update_mappings(frame)?;
        self.update_ball_id(frame)?;
        self.update_boost_amounts(frame, index)?;
        self.update_boost_pad_events(frame, index)?;
        self.update_touch_events(frame, index)?;
        self.update_dropshot_tile_events(frame, index);
        self.update_dodge_refreshed_events(frame, index)?;
        self.update_player_camera_events(frame, index)?;
        self.update_goal_events(frame, index)?;
        self.update_player_stat_events(frame, index)?;
        self.update_demolishes(frame, index)?;
        Ok(())
    }

    /// Process multiple collectors simultaneously over the same replay frames.
    ///
    /// All collectors receive the same frame data for each frame. This is useful
    /// when you have multiple independent collectors that each gather different
    /// aspects of replay data.
    ///
    /// Note: This method always advances frame-by-frame. If collectors return
    /// [`TimeAdvance::Time`] values, those are ignored.
    pub fn process_all(&mut self, collectors: &mut [&mut dyn Collector]) -> SubtrActorResult<()> {
        for (index, frame) in self
            .replay
            .network_frames
            .as_ref()
            .ok_or_else(|| SubtrActorError::new(SubtrActorErrorVariant::NoNetworkFrames))?
            .frames
            .iter()
            .enumerate()
        {
            self.advance_frame(frame, index)?;

            for collector in collectors.iter_mut() {
                collector.process_frame(self, frame, index, frame.time)?;
            }
        }
        for collector in collectors.iter_mut() {
            collector.finish_replay(self)?;
        }
        Ok(())
    }

    /// Reset the state of the [`ReplayProcessor`].
    pub fn reset(&mut self) {
        self.ball_actor_id = None;
        // Keep bootstrapped player/car mappings. Some old replays expose
        // player identity late during bootstrap, but the actor ids are already
        // valid for earlier frames once frame processing restarts.
        self.actor_state = ActorStateModeler::new();
        self.deleted_mapping_actor_ids.clear();
        self.boost_pad_events = Vec::new();
        self.current_frame_boost_pad_events = Vec::new();
        self.boost_pad_pickup_sequence_times = HashMap::default();
        self.boost_pad_resolution.reset();
        self.touch_events = Vec::new();
        self.current_frame_touch_events = Vec::new();
        self.dropshot_tile_events = Vec::new();
        self.dropshot_tile_states = HashMap::default();
        self.dodge_refreshed_events = Vec::new();
        self.current_frame_dodge_refreshed_events = Vec::new();
        self.dodge_refreshed_counters = HashMap::default();
        self.player_camera_events = Vec::new();
        self.player_camera_state_last = HashMap::default();
        self.goal_events = Vec::new();
        self.current_frame_goal_events = Vec::new();
        self.last_goal_explosion_signature = None;
        self.player_stat_events = Vec::new();
        self.current_frame_player_stat_events = Vec::new();
        self.ball_touch_counters.clear();
        self.reported_ball_contacts.clear();
        self.first_touch_counters.clear();
        self.last_first_touch_award = None;
        self.player_stat_counters = HashMap::default();
        self.demolishes = Vec::new();
        self.current_frame_demolishes = Vec::new();
        self.failed_demolishes.clear();
        self.demolish_format = None;
        self.kickoff_phase_active_last_frame = false;
        self.last_processed_frame_index = None;
    }
}

#[cfg(test)]
#[path = "mod_tests.rs"]
mod tests;
