use super::*;
use subtr_actor::{
    BoostCalculator, FlickCalculator, FlickEvent, PlayerId, PlayerPossessionCalculator, StatLabel,
    boost_amount_to_percent, stats::analysis_graph::StatsProjectionState,
};

/// Copies a live player's cumulative boost stats, including after match finish.
/// Returns zero without writing when no stats are available.
///
/// # Safety
/// `engine` must be null or a valid engine pointer. `out_stats` must be null or
/// point to writable storage for one `SaBoostStats`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn subtr_actor_bakkesmod_read_boost_stats(
    engine: *const SaEngine,
    player_index: u32,
    out_stats: *mut SaBoostStats,
) -> u8 {
    crate::ffi_guard(0, || {
        let Some(engine) = (unsafe { raw_ref(engine) }) else {
            return 0;
        };
        if out_stats.is_null() || engine.poisoned {
            return 0;
        }
        let Some(snapshot) = engine
            .graph
            .state::<BoostCalculator>()
            .and_then(|calculator| boost_stats_snapshot(calculator, &player_id(player_index)))
        else {
            return 0;
        };
        u8::from(unsafe { write_one(out_stats, snapshot) })
    })
}

pub(crate) fn boost_stats_snapshot(
    calculator: &BoostCalculator,
    player: &PlayerId,
) -> Option<SaBoostStats> {
    let stats = calculator.player_boost_stats().get(player)?;
    Some(SaBoostStats {
        tracked_seconds: stats.tracked_time,
        average_boost: boost_amount_to_percent(stats.average_boost_amount()),
        collected: boost_amount_to_percent(stats.amount_collected),
        stolen: boost_amount_to_percent(stats.amount_stolen),
        used: boost_amount_to_percent(stats.amount_used),
        wasted: boost_amount_to_percent(stats.overfill_total),
        collected_per_minute: boost_amount_to_percent(stats.bpm()),
        empty_seconds: stats.time_zero_boost,
        full_seconds: stats.time_hundred_boost,
        small_pads: stats.small_pads_collected,
        large_pads: stats.big_pads_collected,
        small_steals: stats.small_pads_stolen,
        large_steals: stats.big_pads_stolen,
    })
}

fn activity_projection(engine: &SaEngine) -> Option<&StatsProjectionState> {
    if engine.poisoned || engine.last_frame_time.is_none() {
        return None;
    }
    engine.graph.state::<StatsProjectionState>()
}

/// Copies cumulative touches, player possessions, and car positioning for a live player.
///
/// # Safety
/// `engine` must be null or a valid engine pointer. `out_stats` must be null or
/// point to writable storage for one `SaPlayerActivityStats`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn subtr_actor_bakkesmod_read_player_activity_stats(
    engine: *const SaEngine,
    player_index: u32,
    out_stats: *mut SaPlayerActivityStats,
) -> u8 {
    crate::ffi_guard(0, || {
        let Some(engine) = (unsafe { raw_ref(engine) }) else {
            return 0;
        };
        let Some(projection) = activity_projection(engine) else {
            return 0;
        };
        let player = player_id(player_index);
        if !engine
            .live_replay_meta
            .as_ref()
            .is_some_and(|meta| meta.player_order().any(|entry| entry.remote_id == player))
        {
            return 0;
        }

        let snapshot = player_activity_snapshot(
            projection,
            engine.graph.state::<PlayerPossessionCalculator>(),
            &player,
        );
        u8::from(unsafe { write_one(out_stats, snapshot) })
    })
}

/// Copies confirmed team possession and ball thirds for the current match.
///
/// # Safety
/// `engine` must be null or a valid engine pointer. `out_stats` must be null or
/// point to writable storage for one `SaTeamActivityStats`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn subtr_actor_bakkesmod_read_team_activity_stats(
    engine: *const SaEngine,
    out_stats: *mut SaTeamActivityStats,
) -> u8 {
    crate::ffi_guard(0, || {
        let Some(projection) = (unsafe { raw_ref(engine) }).and_then(activity_projection) else {
            return 0;
        };
        u8::from(unsafe { write_one(out_stats, team_activity_snapshot(projection)) })
    })
}

pub(crate) fn player_activity_snapshot(
    projection: &StatsProjectionState,
    possession: Option<&PlayerPossessionCalculator>,
    player: &PlayerId,
) -> SaPlayerActivityStats {
    let mut snapshot = SaPlayerActivityStats::default();
    if let Some(touch) = projection.touch.player_stats().get(player) {
        snapshot.touches = touch.touch_count;
        snapshot.first_touches = touch.first_touch_count;
        snapshot.control_touches = touch.control_touch_count;
        snapshot.ground_touches =
            touch.touch_count_with_labels(&[StatLabel::new("surface", "ground")]);
        snapshot.wall_touches = touch.touch_count_with_labels(&[StatLabel::new("surface", "wall")]);
        snapshot.aerial_touches = touch.touch_count_with_labels(&[
            StatLabel::new("surface", "air"),
            StatLabel::new("height_band", "low_air"),
        ]);
        snapshot.high_aerial_touches = touch.touch_count_with_labels(&[
            StatLabel::new("surface", "air"),
            StatLabel::new("height_band", "high_air"),
        ]);
    }
    if let Some(calc) = possession {
        (snapshot.possessions, snapshot.possession_seconds) = calc.player_totals(player);
    }
    if let Some(positioning) = projection.positioning.player_stats().get(player) {
        snapshot.positioning_seconds = positioning.tracked_time;
        snapshot.defensive_seconds = positioning.time_defensive_zone;
        snapshot.neutral_seconds = positioning.time_neutral_zone;
        snapshot.attacking_seconds = positioning.time_offensive_zone;
        snapshot.behind_ball_seconds = positioning.time_behind_ball;
        snapshot.ahead_of_ball_seconds = positioning.time_in_front_of_ball;
    }
    snapshot
}

pub(crate) fn team_activity_snapshot(projection: &StatsProjectionState) -> SaTeamActivityStats {
    let possession = projection.possession.stats();
    let ball = projection.ball_third.stats();
    SaTeamActivityStats {
        possession_tracked_seconds: possession.tracked_time,
        possession_seconds: [
            possession.team_zero_time,
            possession.neutral_time,
            possession.team_one_time,
        ],
        ball_tracked_seconds: ball.tracked_time,
        ball_third_seconds: [
            ball.team_zero_third_time,
            ball.neutral_third_time,
            ball.team_one_third_time,
        ],
    }
}

pub(crate) fn sa_flick_kind(kind: &str) -> SaFlickKind {
    match kind {
        "forward" => SaFlickKind::Forward,
        "reverse" => SaFlickKind::Reverse,
        "side" => SaFlickKind::Side,
        "musty" => SaFlickKind::Musty,
        "breezi" => SaFlickKind::Breezi,
        _ => SaFlickKind::Other,
    }
}

pub(crate) fn sa_flick_direction(direction: &str) -> SaFlickDirection {
    match direction {
        "left" => SaFlickDirection::Left,
        "right" => SaFlickDirection::Right,
        _ => SaFlickDirection::Center,
    }
}

pub(crate) fn sa_flick_detail(event: &FlickEvent, player_index: u32) -> SaFlickDetail {
    SaFlickDetail {
        frame_number: event.frame as u64,
        player_index,
        kind: sa_flick_kind(&event.kind),
        direction: sa_flick_direction(&event.direction),
        ball_speed_change: event.ball_speed_change,
        setup_duration: event.setup_duration,
        confidence: event.confidence,
    }
}

pub(crate) fn flick_stats_snapshot(
    projection: &StatsProjectionState,
    calculator: Option<&FlickCalculator>,
    player: &PlayerId,
) -> SaFlickStats {
    let mut snapshot = SaFlickStats::default();
    if let Some(stats) = projection.flick.player_stats().get(player) {
        snapshot.count = stats.count;
        snapshot.forward_count =
            stats.event_count_with_labels(&[StatLabel::new("kind", "forward")]);
        snapshot.reverse_count =
            stats.event_count_with_labels(&[StatLabel::new("kind", "reverse")]);
        snapshot.side_count = stats.event_count_with_labels(&[StatLabel::new("kind", "side")]);
        snapshot.musty_count = stats.event_count_with_labels(&[StatLabel::new("kind", "musty")]);
        snapshot.breezi_count = stats.event_count_with_labels(&[StatLabel::new("kind", "breezi")]);
        snapshot.other_count = stats.event_count_with_labels(&[StatLabel::new("kind", "other")]);
        snapshot.left_count = stats.event_count_with_labels(&[StatLabel::new("direction", "left")]);
        snapshot.right_count =
            stats.event_count_with_labels(&[StatLabel::new("direction", "right")]);
        snapshot.center_count =
            stats.event_count_with_labels(&[StatLabel::new("direction", "center")]);
        snapshot.average_ball_speed_change = stats.average_ball_speed_change();
        snapshot.average_setup_duration = stats.average_setup_duration();
    }
    if let Some(calculator) = calculator {
        snapshot.best_ball_speed_change = calculator
            .events()
            .iter()
            .filter(|event| &event.player == player)
            .map(|event| event.ball_speed_change)
            .fold(0.0_f32, f32::max);
    }
    snapshot
}

/// Reads detailed classification and launch metrics for a live flick matching
/// `frame_number` (either the launch touch frame or setup start frame) and
/// `player_index`. Remains readable after `subtr_actor_bakkesmod_finish`.
///
/// # Safety
/// `engine` must be null or a valid engine pointer. `out_detail` must be null
/// or point to writable storage for one `SaFlickDetail`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn subtr_actor_bakkesmod_read_flick_detail(
    engine: *const SaEngine,
    frame_number: u64,
    player_index: u32,
    out_detail: *mut SaFlickDetail,
) -> u8 {
    crate::ffi_guard(0, || {
        let Some(engine) = (unsafe { raw_ref(engine) }) else {
            return 0;
        };
        if out_detail.is_null() || engine.poisoned {
            return 0;
        }
        let Ok(frame_number) = usize::try_from(frame_number) else {
            return 0;
        };
        let player = player_id(player_index);
        let Some(calculator) = engine.graph.state::<FlickCalculator>() else {
            return 0;
        };
        let event =
            calculator
                .events()
                .iter()
                .rev()
                .find(|event| event.player == player && event.frame == frame_number)
                .or_else(|| {
                    calculator.events().iter().rev().find(|event| {
                        event.player == player && event.setup_start_frame == frame_number
                    })
                });
        let Some(event) = event else {
            return 0;
        };
        u8::from(unsafe { write_one(out_detail, sa_flick_detail(event, player_index)) })
    })
}

/// Copies cumulative flick stats for a live player, including after match finish.
///
/// # Safety
/// `engine` must be null or a valid engine pointer. `out_stats` must be null or
/// point to writable storage for one `SaFlickStats`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn subtr_actor_bakkesmod_read_flick_stats(
    engine: *const SaEngine,
    player_index: u32,
    out_stats: *mut SaFlickStats,
) -> u8 {
    crate::ffi_guard(0, || {
        let Some(engine) = (unsafe { raw_ref(engine) }) else {
            return 0;
        };
        let Some(projection) = activity_projection(engine) else {
            return 0;
        };
        let player = player_id(player_index);
        if !engine
            .live_replay_meta
            .as_ref()
            .is_some_and(|meta| meta.player_order().any(|entry| entry.remote_id == player))
        {
            return 0;
        }
        let snapshot =
            flick_stats_snapshot(projection, engine.graph.state::<FlickCalculator>(), &player);
        u8::from(unsafe { write_one(out_stats, snapshot) })
    })
}

pub(crate) fn pinch_stats_snapshot(
    projection: &StatsProjectionState,
    player: &PlayerId,
) -> SaPinchStats {
    projection
        .pinch
        .player_stats()
        .get(player)
        .map(|stats| SaPinchStats {
            count: stats.count,
            floor_count: stats.floor_count,
            wall_count: stats.wall_count,
            ceiling_count: stats.ceiling_count,
            teammate_count: stats.teammate_count,
            average_ball_speed: stats.average_ball_speed(),
            fastest_ball_speed: stats.fastest_ball_speed,
        })
        .unwrap_or_default()
}

/// Copies cumulative pinch stats for a live player, including after match finish.
///
/// # Safety
/// `engine` must be null or a valid engine pointer. `out_stats` must be null or
/// point to writable storage for one `SaPinchStats`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn subtr_actor_bakkesmod_read_pinch_stats(
    engine: *const SaEngine,
    player_index: u32,
    out_stats: *mut SaPinchStats,
) -> u8 {
    crate::ffi_guard(0, || {
        let Some(engine) = (unsafe { raw_ref(engine) }) else {
            return 0;
        };
        let Some(projection) = activity_projection(engine) else {
            return 0;
        };
        let player = player_id(player_index);
        if !engine
            .live_replay_meta
            .as_ref()
            .is_some_and(|meta| meta.player_order().any(|entry| entry.remote_id == player))
        {
            return 0;
        }
        u8::from(unsafe { write_one(out_stats, pinch_stats_snapshot(projection, &player)) })
    })
}

unsafe fn live_graph_output_len(engine: *const SaEngine, output_name: &str) -> usize {
    unsafe { raw_ref(engine) }
        .and_then(|engine| serialize_live_graph_output(engine, output_name))
        .map(|bytes| bytes.len())
        .unwrap_or(0)
}

unsafe fn write_live_graph_output(
    engine: *const SaEngine,
    output_name: &str,
    out_bytes: *mut u8,
    max_bytes: usize,
) -> usize {
    let Some(engine) = (unsafe { raw_ref(engine) }) else {
        return 0;
    };
    let Some(bytes) = serialize_live_graph_output(engine, output_name) else {
        return 0;
    };
    let written = unsafe { copy_to_raw(&bytes, out_bytes, max_bytes) };
    release_written_graph_output(engine, output_name);
    written
}

/// Callers size their buffer with a length call and then write, so the
/// full-timeline export is cached between the two and dropped after the write.
fn release_written_graph_output(engine: &SaEngine, output_name: &str) {
    if output_name == "timeline" {
        engine.timeline_frames.release_encoded();
    }
}

unsafe fn write_bytes(bytes: &[u8], out_bytes: *mut u8, max_bytes: usize) -> usize {
    unsafe { copy_to_raw(bytes, out_bytes, max_bytes) }
}

unsafe fn drain_pending<T: Copy>(
    pending: &mut Vec<T>,
    out_events: *mut T,
    max_events: usize,
) -> usize {
    let count = unsafe { copy_to_raw(pending, out_events, max_events) };
    pending.drain(..count);
    count
}

#[unsafe(no_mangle)]
/// Returns the UTF-8 byte length of the current serialized graph event bundle.
///
/// The JSON payload is a `ReplayStatsTimelineEvents` value produced by the live
/// analysis graph after the most recent successful frame.
///
/// # Safety
///
/// `engine` must either be null or a valid pointer returned by
/// `subtr_actor_bakkesmod_engine_create`.
pub unsafe extern "C" fn subtr_actor_bakkesmod_events_json_len(engine: *const SaEngine) -> usize {
    crate::ffi_guard(0, || unsafe { live_graph_output_len(engine, "events") })
}

#[unsafe(no_mangle)]
/// Writes the current serialized graph event bundle into caller-owned storage.
///
/// Returns the number of bytes written. Call
/// `subtr_actor_bakkesmod_events_json_len` first to size the destination buffer.
///
/// # Safety
///
/// `engine` must be a valid engine pointer. `out_bytes` must point to writable
/// storage for at least `max_bytes` bytes.
pub unsafe extern "C" fn subtr_actor_bakkesmod_write_events_json(
    engine: *const SaEngine,
    out_bytes: *mut u8,
    max_bytes: usize,
) -> usize {
    crate::ffi_guard(0, || unsafe {
        write_live_graph_output(engine, "events", out_bytes, max_bytes)
    })
}

#[unsafe(no_mangle)]
/// Returns the UTF-8 byte length of the current serialized graph frame snapshot.
///
/// The JSON payload is a `ReplayStatsFrame` value produced by the live analysis
/// graph after the most recent successful frame.
///
/// # Safety
///
/// `engine` must either be null or a valid pointer returned by
/// `subtr_actor_bakkesmod_engine_create`.
pub unsafe extern "C" fn subtr_actor_bakkesmod_frame_json_len(engine: *const SaEngine) -> usize {
    crate::ffi_guard(0, || unsafe { live_graph_output_len(engine, "frame") })
}

#[unsafe(no_mangle)]
/// Writes the current serialized graph frame snapshot into caller-owned storage.
///
/// Returns the number of bytes written. Call
/// `subtr_actor_bakkesmod_frame_json_len` first to size the destination buffer.
///
/// # Safety
///
/// `engine` must be a valid engine pointer. `out_bytes` must point to writable
/// storage for at least `max_bytes` bytes.
pub unsafe extern "C" fn subtr_actor_bakkesmod_write_frame_json(
    engine: *const SaEngine,
    out_bytes: *mut u8,
    max_bytes: usize,
) -> usize {
    crate::ffi_guard(0, || unsafe {
        write_live_graph_output(engine, "frame", out_bytes, max_bytes)
    })
}

#[unsafe(no_mangle)]
/// Returns the UTF-8 byte length of the current serialized live stats timeline.
///
/// The JSON payload is a `ReplayStatsTimeline` value produced by the live
/// analysis graph. It contains the graph config, live replay metadata, all
/// timeline event families, and every frame snapshot observed by this engine.
///
/// # Safety
///
/// `engine` must either be null or a valid pointer returned by
/// `subtr_actor_bakkesmod_engine_create`.
pub unsafe extern "C" fn subtr_actor_bakkesmod_timeline_json_len(engine: *const SaEngine) -> usize {
    crate::ffi_guard(0, || unsafe { live_graph_output_len(engine, "timeline") })
}

#[unsafe(no_mangle)]
/// Writes the current serialized live stats timeline into caller-owned storage.
///
/// Returns the number of bytes written. Call
/// `subtr_actor_bakkesmod_timeline_json_len` first to size the destination
/// buffer.
///
/// # Safety
///
/// `engine` must be a valid engine pointer. `out_bytes` must point to writable
/// storage for at least `max_bytes` bytes.
pub unsafe extern "C" fn subtr_actor_bakkesmod_write_timeline_json(
    engine: *const SaEngine,
    out_bytes: *mut u8,
    max_bytes: usize,
) -> usize {
    crate::ffi_guard(0, || unsafe {
        write_live_graph_output(engine, "timeline", out_bytes, max_bytes)
    })
}

#[unsafe(no_mangle)]
/// Returns the UTF-8 byte length of the current serialized live stats snapshot.
///
/// The JSON payload exposes the same builtin stats module surface as
/// `StatsCollector`: selected module names, snapshot config, aggregate module
/// JSON, and the current module-keyed frame snapshot when replay metadata and
/// frame state are available.
///
/// # Safety
///
/// `engine` must either be null or a valid pointer returned by
/// `subtr_actor_bakkesmod_engine_create`.
pub unsafe extern "C" fn subtr_actor_bakkesmod_stats_json_len(engine: *const SaEngine) -> usize {
    crate::ffi_guard(0, || unsafe { live_graph_output_len(engine, "stats") })
}

#[unsafe(no_mangle)]
/// Writes the current serialized live stats snapshot into caller-owned storage.
///
/// Returns the number of bytes written. Call
/// `subtr_actor_bakkesmod_stats_json_len` first to size the destination buffer.
///
/// # Safety
///
/// `engine` must be a valid engine pointer. `out_bytes` must point to writable
/// storage for at least `max_bytes` bytes.
pub unsafe extern "C" fn subtr_actor_bakkesmod_write_stats_json(
    engine: *const SaEngine,
    out_bytes: *mut u8,
    max_bytes: usize,
) -> usize {
    crate::ffi_guard(0, || unsafe {
        write_live_graph_output(engine, "stats", out_bytes, max_bytes)
    })
}

#[unsafe(no_mangle)]
/// Returns the UTF-8 byte length of one named builtin stats module JSON payload.
///
/// `module_name` must be one of the UTF-8 names reported by
/// `builtin_stats_module_names` in graph info JSON.
///
/// # Safety
///
/// `engine` must either be null or a valid pointer returned by
/// `subtr_actor_bakkesmod_engine_create`. `module_name` must be a valid
/// null-terminated UTF-8 string.
pub unsafe extern "C" fn subtr_actor_bakkesmod_stats_module_json_len(
    engine: *const SaEngine,
    module_name: *const c_char,
) -> usize {
    crate::ffi_guard(0, || unsafe {
        serialize_named_stats_module(engine, module_name).len()
    })
}

#[unsafe(no_mangle)]
/// Writes one named builtin stats module JSON payload into caller-owned storage.
///
/// Returns the number of bytes written. Call
/// `subtr_actor_bakkesmod_stats_module_json_len` first to size the destination
/// buffer.
///
/// # Safety
///
/// `engine` must be a valid engine pointer. `module_name` must be a valid
/// null-terminated UTF-8 string. `out_bytes` must point to writable storage for
/// at least `max_bytes` bytes.
pub unsafe extern "C" fn subtr_actor_bakkesmod_write_stats_module_json(
    engine: *const SaEngine,
    module_name: *const c_char,
    out_bytes: *mut u8,
    max_bytes: usize,
) -> usize {
    crate::ffi_guard(0, || {
        let bytes = unsafe { serialize_named_stats_module(engine, module_name) };
        unsafe { write_bytes(&bytes, out_bytes, max_bytes) }
    })
}

#[unsafe(no_mangle)]
/// Returns the UTF-8 byte length of one named builtin stats module frame JSON payload.
///
/// Known modules with no per-frame snapshot return JSON `null`; unknown modules
/// and invalid inputs return length `0`.
///
/// # Safety
///
/// `engine` must either be null or a valid pointer returned by
/// `subtr_actor_bakkesmod_engine_create`. `module_name` must be a valid
/// null-terminated UTF-8 string.
pub unsafe extern "C" fn subtr_actor_bakkesmod_stats_module_frame_json_len(
    engine: *const SaEngine,
    module_name: *const c_char,
) -> usize {
    crate::ffi_guard(0, || unsafe {
        serialize_named_stats_module_frame(engine, module_name).len()
    })
}

#[unsafe(no_mangle)]
/// Writes one named builtin stats module frame JSON payload into caller-owned storage.
///
/// Returns the number of bytes written. Call
/// `subtr_actor_bakkesmod_stats_module_frame_json_len` first to size the
/// destination buffer.
///
/// # Safety
///
/// `engine` must be a valid engine pointer. `module_name` must be a valid
/// null-terminated UTF-8 string. `out_bytes` must point to writable storage for
/// at least `max_bytes` bytes.
pub unsafe extern "C" fn subtr_actor_bakkesmod_write_stats_module_frame_json(
    engine: *const SaEngine,
    module_name: *const c_char,
    out_bytes: *mut u8,
    max_bytes: usize,
) -> usize {
    crate::ffi_guard(0, || {
        let bytes = unsafe { serialize_named_stats_module_frame(engine, module_name) };
        unsafe { write_bytes(&bytes, out_bytes, max_bytes) }
    })
}

#[unsafe(no_mangle)]
/// Returns the UTF-8 byte length of one named builtin stats module config JSON payload.
///
/// Known modules with no snapshot config return JSON `null`; unknown modules and
/// invalid inputs return length `0`.
///
/// # Safety
///
/// `engine` must either be null or a valid pointer returned by
/// `subtr_actor_bakkesmod_engine_create`. `module_name` must be a valid
/// null-terminated UTF-8 string.
pub unsafe extern "C" fn subtr_actor_bakkesmod_stats_module_config_json_len(
    engine: *const SaEngine,
    module_name: *const c_char,
) -> usize {
    crate::ffi_guard(0, || unsafe {
        serialize_named_stats_module_config(engine, module_name).len()
    })
}

#[unsafe(no_mangle)]
/// Writes one named builtin stats module config JSON payload into caller-owned storage.
///
/// Returns the number of bytes written. Call
/// `subtr_actor_bakkesmod_stats_module_config_json_len` first to size the
/// destination buffer.
///
/// # Safety
///
/// `engine` must be a valid engine pointer. `module_name` must be a valid
/// null-terminated UTF-8 string. `out_bytes` must point to writable storage for
/// at least `max_bytes` bytes.
pub unsafe extern "C" fn subtr_actor_bakkesmod_write_stats_module_config_json(
    engine: *const SaEngine,
    module_name: *const c_char,
    out_bytes: *mut u8,
    max_bytes: usize,
) -> usize {
    crate::ffi_guard(0, || {
        let bytes = unsafe { serialize_named_stats_module_config(engine, module_name) };
        unsafe { write_bytes(&bytes, out_bytes, max_bytes) }
    })
}

#[unsafe(no_mangle)]
/// Returns the UTF-8 byte length of one named live graph output JSON payload.
///
/// `output_name` must be one of `events`, `frame`, `timeline`, `stats`,
/// `analysis_nodes`, `event_history`, or `graph_info`, which are also reported
/// by graph info JSON.
///
/// # Safety
///
/// `engine` must either be null or a valid pointer returned by
/// `subtr_actor_bakkesmod_engine_create`. `output_name` must be a valid
/// null-terminated UTF-8 string.
pub unsafe extern "C" fn subtr_actor_bakkesmod_graph_output_json_len(
    engine: *const SaEngine,
    output_name: *const c_char,
) -> usize {
    crate::ffi_guard(0, || {
        let Some(engine) = (unsafe { raw_ref(engine) }) else {
            return 0;
        };
        let Some(output_name) = (unsafe { c_string_arg(output_name) }) else {
            return 0;
        };
        serialize_live_graph_output(engine, &output_name)
            .map(|bytes| bytes.len())
            .unwrap_or(0)
    })
}

#[unsafe(no_mangle)]
/// Writes one named live graph output JSON payload into caller-owned storage.
///
/// Returns the number of bytes written. Call
/// `subtr_actor_bakkesmod_graph_output_json_len` first to size the destination
/// buffer.
///
/// # Safety
///
/// `engine` must be a valid engine pointer. `output_name` must be a valid
/// null-terminated UTF-8 string. `out_bytes` must point to writable storage for
/// at least `max_bytes` bytes.
pub unsafe extern "C" fn subtr_actor_bakkesmod_write_graph_output_json(
    engine: *const SaEngine,
    output_name: *const c_char,
    out_bytes: *mut u8,
    max_bytes: usize,
) -> usize {
    crate::ffi_guard(0, || {
        let Some(engine) = (unsafe { raw_ref(engine) }) else {
            return 0;
        };
        let Some(output_name) = (unsafe { c_string_arg(output_name) }) else {
            return 0;
        };
        let Some(bytes) = serialize_live_graph_output(engine, &output_name) else {
            return 0;
        };
        let written = unsafe { write_bytes(&bytes, out_bytes, max_bytes) };
        release_written_graph_output(engine, &output_name);
        written
    })
}

#[unsafe(no_mangle)]
/// Returns the UTF-8 byte length of one named live analysis-node JSON payload.
///
/// `node_name` must be one of the names reported by
/// `subtr_actor_bakkesmod_analysis_node_names_json_len`. Calculator nodes use
/// the same graph-backed payloads as stats modules; signal/state nodes use
/// structured snapshots of their current graph state.
///
/// # Safety
///
/// `engine` must either be null or a valid pointer returned by
/// `subtr_actor_bakkesmod_engine_create`. `node_name` must be a valid
/// null-terminated UTF-8 string.
pub unsafe extern "C" fn subtr_actor_bakkesmod_analysis_node_json_len(
    engine: *const SaEngine,
    node_name: *const c_char,
) -> usize {
    crate::ffi_guard(0, || unsafe {
        serialize_named_analysis_node(engine, node_name).len()
    })
}

#[unsafe(no_mangle)]
/// Writes one named live analysis-node JSON payload into caller-owned storage.
///
/// Returns the number of bytes written. Call
/// `subtr_actor_bakkesmod_analysis_node_json_len` first to size the destination
/// buffer.
///
/// # Safety
///
/// `engine` must be a valid engine pointer. `node_name` must be a valid
/// null-terminated UTF-8 string. `out_bytes` must point to writable storage for
/// at least `max_bytes` bytes.
pub unsafe extern "C" fn subtr_actor_bakkesmod_write_analysis_node_json(
    engine: *const SaEngine,
    node_name: *const c_char,
    out_bytes: *mut u8,
    max_bytes: usize,
) -> usize {
    crate::ffi_guard(0, || {
        let bytes = unsafe { serialize_named_analysis_node(engine, node_name) };
        unsafe { write_bytes(&bytes, out_bytes, max_bytes) }
    })
}

#[unsafe(no_mangle)]
/// Returns the UTF-8 byte length of the callable analysis-node name registry.
///
/// The payload is a JSON string array containing every supported name for
/// `subtr_actor_bakkesmod_analysis_node_json_len`.
///
/// # Safety
///
/// `engine` must either be null or a valid pointer returned by
/// `subtr_actor_bakkesmod_engine_create`.
pub unsafe extern "C" fn subtr_actor_bakkesmod_analysis_node_names_json_len(
    engine: *const SaEngine,
) -> usize {
    crate::ffi_guard(0, || unsafe { serialize_analysis_node_names(engine).len() })
}

#[unsafe(no_mangle)]
/// Writes the callable analysis-node name registry into caller-owned storage.
///
/// Returns the number of bytes written. Call
/// `subtr_actor_bakkesmod_analysis_node_names_json_len` first to size the
/// destination buffer.
///
/// # Safety
///
/// `engine` must be a valid engine pointer. `out_bytes` must point to writable
/// storage for at least `max_bytes` bytes.
pub unsafe extern "C" fn subtr_actor_bakkesmod_write_analysis_node_names_json(
    engine: *const SaEngine,
    out_bytes: *mut u8,
    max_bytes: usize,
) -> usize {
    crate::ffi_guard(0, || {
        let bytes = unsafe { serialize_analysis_node_names(engine) };
        unsafe { write_bytes(&bytes, out_bytes, max_bytes) }
    })
}

#[unsafe(no_mangle)]
/// Returns the UTF-8 byte length of the serialized live graph metadata.
///
/// The JSON payload includes the builtin analysis-node registry, the actual
/// node names configured in this engine, and an ASCII DAG rendering.
///
/// # Safety
///
/// `engine` must either be null or a valid pointer returned by
/// `subtr_actor_bakkesmod_engine_create`.
pub unsafe extern "C" fn subtr_actor_bakkesmod_graph_info_json_len(
    engine: *const SaEngine,
) -> usize {
    crate::ffi_guard(0, || {
        unsafe { raw_ref(engine) }
            .map(|engine| engine.graph_info_json.len())
            .unwrap_or(0)
    })
}

#[unsafe(no_mangle)]
/// Writes the serialized live graph metadata into caller-owned storage.
///
/// Returns the number of bytes written. Call
/// `subtr_actor_bakkesmod_graph_info_json_len` first to size the destination
/// buffer.
///
/// # Safety
///
/// `engine` must be a valid engine pointer. `out_bytes` must point to writable
/// storage for at least `max_bytes` bytes.
pub unsafe extern "C" fn subtr_actor_bakkesmod_write_graph_info_json(
    engine: *const SaEngine,
    out_bytes: *mut u8,
    max_bytes: usize,
) -> usize {
    crate::ffi_guard(0, || {
        let Some(engine) = (unsafe { raw_ref(engine) }) else {
            return 0;
        };
        unsafe { write_bytes(&engine.graph_info_json, out_bytes, max_bytes) }
    })
}

#[unsafe(no_mangle)]
/// Copies and removes pending events from the engine.
///
/// Returns the number of events copied into `out_events`.
///
/// # Safety
///
/// `engine` must be a valid engine pointer. `out_events` must point to writable
/// storage for at least `max_events` `SaMechanicEvent` values.
pub unsafe extern "C" fn subtr_actor_bakkesmod_drain_events(
    engine: *mut SaEngine,
    out_events: *mut SaMechanicEvent,
    max_events: usize,
) -> usize {
    crate::ffi_guard(0, || {
        let Some(engine) = (unsafe { raw_mut(engine) }) else {
            return 0;
        };
        unsafe { drain_pending(&mut engine.pending_events, out_events, max_events) }
    })
}

#[unsafe(no_mangle)]
/// Copies and removes pending mechanic events together with their span
/// extents. Every event drained by `subtr_actor_bakkesmod_drain_events` is
/// also queued here; a consumer that wants durations drains this instead of
/// reading them from that queue.
///
/// # Safety
///
/// `engine` must be a valid engine pointer. `out_annotations` must point to
/// writable storage for at least `max_annotations` `SaReplayAnnotation` values.
pub unsafe extern "C" fn subtr_actor_bakkesmod_drain_annotations(
    engine: *mut SaEngine,
    out_annotations: *mut SaReplayAnnotation,
    max_annotations: usize,
) -> usize {
    crate::ffi_guard(0, || {
        let Some(engine) = (unsafe { raw_mut(engine) }) else {
            return 0;
        };
        unsafe {
            drain_pending(
                &mut engine.pending_annotations,
                out_annotations,
                max_annotations,
            )
        }
    })
}

#[unsafe(no_mangle)]
/// Copies and removes pending team-owned events from the engine.
///
/// Returns the number of events copied into `out_events`.
///
/// # Safety
///
/// `engine` must be a valid engine pointer. `out_events` must point to writable
/// storage for at least `max_events` `SaTeamEvent` values.
pub unsafe extern "C" fn subtr_actor_bakkesmod_drain_team_events(
    engine: *mut SaEngine,
    out_events: *mut SaTeamEvent,
    max_events: usize,
) -> usize {
    crate::ffi_guard(0, || {
        let Some(engine) = (unsafe { raw_mut(engine) }) else {
            return 0;
        };
        unsafe { drain_pending(&mut engine.pending_team_events, out_events, max_events) }
    })
}

#[unsafe(no_mangle)]
/// Copies and removes pending goal-context events from the engine.
///
/// Returns the number of events copied into `out_events`.
///
/// # Safety
///
/// `engine` must be a valid engine pointer. `out_events` must point to writable
/// storage for at least `max_events` `SaGoalContextEvent` values.
pub unsafe extern "C" fn subtr_actor_bakkesmod_drain_goal_context_events(
    engine: *mut SaEngine,
    out_events: *mut SaGoalContextEvent,
    max_events: usize,
) -> usize {
    crate::ffi_guard(0, || {
        let Some(engine) = (unsafe { raw_mut(engine) }) else {
            return 0;
        };
        unsafe {
            drain_pending(
                &mut engine.pending_goal_context_events,
                out_events,
                max_events,
            )
        }
    })
}

#[unsafe(no_mangle)]
/// Reads the currently active air-dribble preview snapshot, if available and
/// not stale at the latest processed frame time.
///
/// Writes into `out_snapshot` and returns `1` on success, or returns `0`
/// without writing if `engine` or `out_snapshot` is null, the engine is
/// poisoned or finished, no frame has been processed, or no active preview is
/// available.
///
/// # Safety
///
/// `engine` must either be null or a valid pointer returned by
/// `subtr_actor_bakkesmod_engine_create`. `out_snapshot` must either be null
/// or point to writable storage for one `SaAirDribbleSnapshot`.
pub unsafe extern "C" fn subtr_actor_bakkesmod_read_active_air_dribble(
    engine: *const SaEngine,
    out_snapshot: *mut SaAirDribbleSnapshot,
) -> u8 {
    crate::ffi_guard(0, || {
        let Some(engine) = (unsafe { raw_ref(engine) }) else {
            return 0;
        };
        if out_snapshot.is_null() || engine.poisoned || engine.live_graph_finished {
            return 0;
        }
        let Some(current_time) = engine.last_frame_time.filter(|time| time.is_finite()) else {
            return 0;
        };
        let Some(snapshot) = engine
            .graph
            .state::<AirDribbleCalculator>()
            .and_then(|calculator| calculator.active_preview(current_time))
        else {
            return 0;
        };
        u8::from(unsafe {
            write_one(
                out_snapshot,
                sa_air_dribble_snapshot(&snapshot, current_time),
            )
        })
    })
}

#[unsafe(no_mangle)]
/// Reads the completed air-dribble snapshot matching `start_frame`.
///
/// Writes into `out_snapshot` and returns `1` when a completed air dribble
/// with `start_frame` exists, or returns `0` without writing if `engine` or
/// `out_snapshot` is null, the engine is poisoned, or no matching completed
/// air dribble exists. Remains readable after `subtr_actor_bakkesmod_finish`.
///
/// # Safety
///
/// `engine` must either be null or a valid pointer returned by
/// `subtr_actor_bakkesmod_engine_create`. `out_snapshot` must either be null
/// or point to writable storage for one `SaAirDribbleSnapshot`.
pub unsafe extern "C" fn subtr_actor_bakkesmod_read_completed_air_dribble(
    engine: *const SaEngine,
    start_frame: u64,
    out_snapshot: *mut SaAirDribbleSnapshot,
) -> u8 {
    crate::ffi_guard(0, || {
        let Some(engine) = (unsafe { raw_ref(engine) }) else {
            return 0;
        };
        if out_snapshot.is_null() || engine.poisoned {
            return 0;
        }
        let Ok(start_frame) = usize::try_from(start_frame) else {
            return 0;
        };
        let Some(snapshot) = engine
            .graph
            .state::<AirDribbleCalculator>()
            .and_then(|calculator| calculator.completed_preview(start_frame))
        else {
            return 0;
        };
        u8::from(unsafe {
            write_one(
                out_snapshot,
                sa_air_dribble_snapshot(&snapshot, snapshot.last_touch_time),
            )
        })
    })
}
