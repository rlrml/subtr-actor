use super::*;

/// How often, in game time, the live engine publishes the events detected so
/// far. Only the nodes owning `LIVE_DRAINED_STREAMS` are projected, so this
/// mostly sets HUD latency.
const LIVE_PROJECTION_INTERVAL_SECONDS: f32 = 0.25;
/// Longest wait between retries of a failing projection.
const LIVE_PROJECTION_MAX_BACKOFF_SECONDS: f32 = 8.0;

/// When the live engine next publishes. A failing projection is retried with
/// doubling backoff rather than on every frame.
#[derive(Debug, Default)]
pub(crate) struct ProjectionSchedule {
    last_success: Option<f32>,
    last_failure: Option<f32>,
    backoff: f32,
}

impl ProjectionSchedule {
    pub(crate) fn due(&self, time: f32) -> bool {
        if !time.is_finite() {
            return false;
        }
        // Game time going backwards starts a new schedule.
        if let Some(failed) = self.last_failure {
            return time < failed || time - failed >= self.backoff;
        }
        self.last_success
            .is_none_or(|last| time < last || time - last >= LIVE_PROJECTION_INTERVAL_SECONDS)
    }

    pub(crate) fn succeeded(&mut self, time: f32) {
        *self = Self {
            last_success: Some(time),
            ..Self::default()
        };
    }

    pub(crate) fn failed(&mut self, time: f32) {
        self.backoff = (self.backoff * 2.0).clamp(
            LIVE_PROJECTION_INTERVAL_SECONDS,
            LIVE_PROJECTION_MAX_BACKOFF_SECONDS,
        );
        self.last_failure = Some(time);
    }
}

pub(crate) fn refresh_timeline_graph_state(engine: &mut SaEngine) {
    refresh_timeline_events(engine);
    engine.timeline_frames.finish();
}

fn refresh_timeline_events(engine: &mut SaEngine) {
    if engine.graph.state::<StatsTimelineEventsState>().is_none() {
        return;
    }
    engine.drain_index.push_new_events(
        engine.graph.event_transaction_log(),
        DrainQueues {
            mechanics: MechanicSink {
                events: &mut engine.pending_events,
                annotations: &mut engine.pending_annotations,
                emitted_ids: &mut engine.emitted_mechanic_ids,
                player_indices: None,
            },
            team_events: &mut engine.pending_team_events,
            emitted_team_event_ids: &mut engine.emitted_team_event_ids,
            goal_context_events: &mut engine.pending_goal_context_events,
            emitted_goal_context_ids: &mut engine.emitted_goal_context_ids,
        },
    );
}

struct LiveEventRollbackSnapshot {
    demo_events_len: usize,
    boost_pad_events_len: usize,
    touch_events_len: usize,
    dodge_refreshed_events_len: usize,
    player_stat_events_len: usize,
    goal_events_len: usize,
    live_events: SaLiveEventGenerator,
    pickup_times: Vec<((String, u8), Option<f32>)>,
}

impl LiveEventRollbackSnapshot {
    fn capture(engine: &mut SaEngine, frame: &LiveFrame) -> Self {
        // Only this frame's pickup keys can change in the match-long deduplication table.
        let times = std::mem::take(&mut engine.live_events.boost_pad_pickup_sequence_times);
        let live_events = engine.live_events.clone();
        let pickup_times = frame
            .events
            .boost_pad_events
            .iter()
            .filter(|event| matches!(event.kind, LiveBoostPadEventKind::PickedUp))
            .map(|event| {
                let key = (event.pad_id.clone(), event.sequence);
                let previous = times.get(&key).copied();
                (key, previous)
            })
            .collect();
        engine.live_events.boost_pad_pickup_sequence_times = times;
        Self {
            demo_events_len: engine.live_event_history.demo_events.len(),
            boost_pad_events_len: engine.live_event_history.boost_pad_events.len(),
            touch_events_len: engine.live_event_history.touch_events.len(),
            dodge_refreshed_events_len: engine.live_event_history.dodge_refreshed_events.len(),
            player_stat_events_len: engine.live_event_history.player_stat_events.len(),
            goal_events_len: engine.live_event_history.goal_events.len(),
            live_events,
            pickup_times,
        }
    }

    fn rollback(self, engine: &mut SaEngine) {
        engine
            .live_event_history
            .demo_events
            .truncate(self.demo_events_len);
        engine
            .live_event_history
            .boost_pad_events
            .truncate(self.boost_pad_events_len);
        engine
            .live_event_history
            .touch_events
            .truncate(self.touch_events_len);
        engine
            .live_event_history
            .dodge_refreshed_events
            .truncate(self.dodge_refreshed_events_len);
        engine
            .live_event_history
            .player_stat_events
            .truncate(self.player_stat_events_len);
        engine
            .live_event_history
            .goal_events
            .truncate(self.goal_events_len);
        let mut times = std::mem::take(&mut engine.live_events.boost_pad_pickup_sequence_times);
        for (key, previous) in self.pickup_times {
            if let Some(time) = previous {
                times.insert(key, time);
            } else {
                times.remove(&key);
            }
        }
        engine.live_events = self.live_events;
        engine.live_events.boost_pad_pickup_sequence_times = times;
    }
}

/// Converts a game actor's location, rotator (Unreal units), velocity, and
/// angular velocity (rad/s) into the replay rigid-body convention
/// `subtr_actor_bakkesmod_process_frame` expects.
#[unsafe(no_mangle)]
pub extern "C" fn subtr_actor_bakkesmod_rigid_body_from_unreal(
    location: SaVec3,
    pitch: i32,
    yaw: i32,
    roll: i32,
    linear_velocity: SaVec3,
    angular_velocity: SaVec3,
) -> SaRigidBody {
    crate::ffi_guard(SaRigidBody::default(), || {
        rigid_body_from_unreal(
            location,
            pitch,
            yaw,
            roll,
            linear_velocity,
            angular_velocity,
        )
    })
}

/// Creates an opaque live-analysis engine.
///
/// The caller owns the returned pointer and must free it with
/// `subtr_actor_bakkesmod_engine_destroy`.
#[unsafe(no_mangle)]
pub extern "C" fn subtr_actor_bakkesmod_engine_create() -> *mut SaEngine {
    crate::ffi_guard(std::ptr::null_mut(), || {
        Box::into_raw(Box::new(SaEngine::default()))
    })
}

pub(crate) fn parse_replay_bytes(bytes: &[u8]) -> SubtrActorResult<boxcars::Replay> {
    ParserBuilder::new(bytes)
        .must_parse_network_data()
        .on_error_check_crc()
        .parse()
        .map_err(|error| {
            SubtrActorError::new(SubtrActorErrorVariant::CallbackError(format!(
                "could not parse replay: {error}"
            )))
        })
}

pub(crate) fn replay_stats_frames(bytes: &[u8]) -> SubtrActorResult<Vec<ReplayStatsFrame>> {
    let replay = parse_replay_bytes(bytes)?;
    Ok(StatsTimelineCollector::new()
        .get_legacy_replay_stats_timeline(&replay)?
        .frames)
}

pub(crate) fn build_replay_annotations(path: &CStr) -> SubtrActorResult<SaReplayAnnotations> {
    let path = path.to_str().map_err(|error| {
        SubtrActorError::new(SubtrActorErrorVariant::CallbackError(format!(
            "invalid replay path utf-8: {error}"
        )))
    })?;
    let replay_bytes = std::fs::read(path).map_err(|error| {
        SubtrActorError::new(SubtrActorErrorVariant::CallbackError(format!(
            "could not read replay file {path}: {error}"
        )))
    })?;
    let replay = parse_replay_bytes(&replay_bytes)?;
    let timeline =
        StatsTimelineEventCollector::new().get_replay_stats_timeline_scaffold(&replay)?;
    let annotations = replay_annotations_from_timeline(&timeline.replay_meta, &timeline.events);
    let flick_details = replay_flick_details_from_timeline(&timeline.replay_meta, &timeline.events);
    let events = replay_annotation_mechanic_events(&annotations);
    let (player_names, players) = replay_annotation_players(&timeline.replay_meta);
    Ok(SaReplayAnnotations {
        events,
        annotations,
        flick_details,
        replay_bytes,
        frames: std::sync::OnceLock::new(),
        players,
        _player_names: player_names,
        cursor: 0,
        last_poll_time: 0.0,
        initialized: false,
    })
}

/// Parses a replay file through the normal replay processor and precomputes
/// time-indexed annotation events for replay playback overlays.
///
/// Returns null on failure. The returned handle must be destroyed with
/// `subtr_actor_bakkesmod_replay_annotations_destroy`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn subtr_actor_bakkesmod_replay_annotations_create(
    replay_path: *const c_char,
) -> *mut SaReplayAnnotations {
    crate::ffi_guard(std::ptr::null_mut(), || {
        let Some(replay_path) = (unsafe { raw_c_str(replay_path) }) else {
            return ptr::null_mut();
        };
        match build_replay_annotations(replay_path) {
            Ok(annotations) => Box::into_raw(Box::new(annotations)),
            Err(_) => ptr::null_mut(),
        }
    })
}

/// Destroys a replay annotation handle allocated by
/// `subtr_actor_bakkesmod_replay_annotations_create`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn subtr_actor_bakkesmod_replay_annotations_destroy(
    annotations: *mut SaReplayAnnotations,
) {
    crate::ffi_guard((), || {
        unsafe { drop_raw_box(annotations) };
    })
}

/// Returns the number of precomputed replay annotation events.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn subtr_actor_bakkesmod_replay_annotation_count(
    annotations: *const SaReplayAnnotations,
) -> usize {
    crate::ffi_guard(0, || {
        unsafe { raw_ref(annotations) }
            .map(|annotations| annotations.events.len())
            .unwrap_or(0)
    })
}

/// Copies every replay annotation, ordered by start time, into
/// `out_annotations`. Unlike the polling API this exposes span end times, so
/// a caller can render any replay time statelessly.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn subtr_actor_bakkesmod_write_replay_annotations(
    annotations: *const SaReplayAnnotations,
    out_annotations: *mut SaReplayAnnotation,
    max_annotations: usize,
) -> usize {
    crate::ffi_guard(0, || {
        let Some(annotations) = (unsafe { raw_ref(annotations) }) else {
            return 0;
        };
        unsafe { copy_to_raw(&annotations.annotations, out_annotations, max_annotations) }
    })
}

/// Reads detailed classification and launch metrics for a replay flick matching
/// `frame_number` (either launch touch frame or setup start frame) and
/// `player_index`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn subtr_actor_bakkesmod_read_replay_flick_detail(
    annotations: *const SaReplayAnnotations,
    frame_number: u64,
    player_index: u32,
    out_detail: *mut SaFlickDetail,
) -> u8 {
    crate::ffi_guard(0, || {
        let Some(annotations) = (unsafe { raw_ref(annotations) }) else {
            return 0;
        };
        if out_detail.is_null() {
            return 0;
        }
        let detail = annotations
            .flick_details
            .iter()
            .find(|(_, detail)| {
                detail.player_index == player_index && detail.frame_number == frame_number
            })
            .or_else(|| {
                annotations
                    .flick_details
                    .iter()
                    .find(|(setup_frame, detail)| {
                        detail.player_index == player_index && *setup_frame == frame_number
                    })
            })
            .map(|(_, detail)| *detail);
        let Some(detail) = detail else {
            return 0;
        };
        u8::from(unsafe { write_one(out_detail, detail) })
    })
}

/// Returns the number of replay players available for annotation labels.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn subtr_actor_bakkesmod_replay_annotation_player_count(
    annotations: *const SaReplayAnnotations,
) -> usize {
    crate::ffi_guard(0, || {
        unsafe { raw_ref(annotations) }
            .map(|annotations| annotations.players.len())
            .unwrap_or(0)
    })
}

/// Copies replay player metadata into `out_players`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn subtr_actor_bakkesmod_write_replay_annotation_players(
    annotations: *const SaReplayAnnotations,
    out_players: *mut SaReplayPlayerInfo,
    max_players: usize,
) -> usize {
    crate::ffi_guard(0, || {
        let Some(annotations) = (unsafe { raw_ref(annotations) }) else {
            return 0;
        };
        unsafe { copy_to_raw(&annotations.players, out_players, max_players) }
    })
}

/// Copies replay players and current-frame core stats for replay playback.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn subtr_actor_bakkesmod_write_replay_annotation_frame_players(
    annotations: *const SaReplayAnnotations,
    replay_time: f32,
    out_players: *mut SaPlayerFrame,
    max_players: usize,
) -> usize {
    crate::ffi_guard(0, || {
        let Some(annotations) = (unsafe { raw_ref(annotations) }) else {
            return 0;
        };
        if max_players == 0 || out_players.is_null() {
            return 0;
        }
        let Some(frame) = replay_annotation_frame_at_time(annotations, replay_time) else {
            return 0;
        };

        let players: Vec<_> = frame
            .players
            .iter()
            .take(max_players)
            .enumerate()
            .map(|(index, player)| {
                let player_info = annotations.players.get(index);
                SaPlayerFrame {
                    player_index: player_info
                        .map(|info| info.player_index)
                        .unwrap_or(index as u32),
                    player_name: player_info.map(|info| info.name).unwrap_or(ptr::null()),
                    is_team_0: player.is_team_0 as u8,
                    has_match_stats: 1,
                    match_goals: player.core.goals,
                    match_assists: player.core.assists,
                    match_saves: player.core.saves,
                    match_shots: player.core.shots,
                    match_score: player.core.score,
                    ..SaPlayerFrame::default()
                }
            })
            .collect();
        unsafe { copy_to_raw(&players, out_players, max_players) }
    })
}

pub(crate) fn serialize_replay_annotation_frame(
    annotations: &SaReplayAnnotations,
    replay_time: f32,
) -> Option<Vec<u8>> {
    replay_annotation_frame_at_time(annotations, replay_time)
        .and_then(|frame| serde_json::to_vec(frame).ok())
}

/// Returns the UTF-8 byte length of the replay stats frame at `replay_time`.
///
/// The JSON payload is a `ReplayStatsFrame` from the preprocessed replay
/// timeline. It is the replay-mode counterpart of
/// `subtr_actor_bakkesmod_frame_json_len`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn subtr_actor_bakkesmod_replay_annotation_frame_json_len(
    annotations: *const SaReplayAnnotations,
    replay_time: f32,
) -> usize {
    crate::ffi_guard(0, || {
        unsafe { raw_ref(annotations) }
            .and_then(|annotations| serialize_replay_annotation_frame(annotations, replay_time))
            .map(|bytes| bytes.len())
            .unwrap_or(0)
    })
}

/// Writes the replay stats frame at `replay_time` into caller-owned storage.
///
/// Returns the number of bytes written. Call
/// `subtr_actor_bakkesmod_replay_annotation_frame_json_len` first to size the
/// destination buffer.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn subtr_actor_bakkesmod_write_replay_annotation_frame_json(
    annotations: *const SaReplayAnnotations,
    replay_time: f32,
    out_bytes: *mut u8,
    max_bytes: usize,
) -> usize {
    crate::ffi_guard(0, || {
        let Some(annotations) = (unsafe { raw_ref(annotations) }) else {
            return 0;
        };
        let Some(bytes) = serialize_replay_annotation_frame(annotations, replay_time) else {
            return 0;
        };
        unsafe { copy_to_raw(&bytes, out_bytes, max_bytes) }
    })
}

/// Returns the scoreboard value for the latest processed replay frame at or before
/// `replay_time`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn subtr_actor_bakkesmod_replay_annotation_score_at_time(
    annotations: *const SaReplayAnnotations,
    replay_time: f32,
    out_score: *mut SaReplayScore,
) -> i32 {
    crate::ffi_guard(-2, || {
        let Some(annotations) = (unsafe { raw_ref(annotations) }) else {
            return -1;
        };
        if out_score.is_null() {
            return -1;
        }
        let Some(frame) = replay_annotation_frame_at_time(annotations, replay_time) else {
            return -2;
        };

        if unsafe {
            write_one(
                out_score,
                SaReplayScore {
                    team_zero_score: frame.team_zero.core.goals,
                    has_team_zero_score: 1,
                    team_one_score: frame.team_one.core.goals,
                    has_team_one_score: 1,
                },
            )
        } {
            0
        } else {
            -1
        }
    })
}

/// Drains annotation events whose normal replay-processing timestamp has been
/// reached by the supplied replay playback time.
///
/// The cursor resets automatically after seeking backwards. Events are copied
/// into `out_events` and the return value is the number of copied events.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn subtr_actor_bakkesmod_poll_replay_annotations(
    annotations: *mut SaReplayAnnotations,
    replay_time: f32,
    out_events: *mut SaMechanicEvent,
    max_events: usize,
) -> usize {
    crate::ffi_guard(0, || {
        let Some(annotations) = (unsafe { raw_mut(annotations) }) else {
            return 0;
        };
        if max_events == 0 || out_events.is_null() {
            return 0;
        }

        const SEEK_BACK_RESET_SECONDS: f32 = 0.25;
        const LOOKBACK_SECONDS: f32 = 0.20;
        const LOOKAHEAD_SECONDS: f32 = 0.05;

        if !annotations.initialized
            || replay_time + SEEK_BACK_RESET_SECONDS < annotations.last_poll_time
        {
            let restart_time = (replay_time - LOOKBACK_SECONDS).max(0.0);
            annotations.cursor = annotations
                .events
                .partition_point(|event| event.time < restart_time);
            annotations.initialized = true;
        }
        annotations.last_poll_time = replay_time;

        let max_time = replay_time + LOOKAHEAD_SECONDS;
        let start = annotations.cursor;
        while annotations.cursor < annotations.events.len()
            && annotations.cursor - start < max_events
        {
            let event = annotations.events[annotations.cursor];
            if event.time > max_time {
                break;
            }
            annotations.cursor += 1;
        }
        let events = &annotations.events[start..annotations.cursor];
        unsafe { copy_to_raw(events, out_events, max_events) }
    })
}

#[unsafe(no_mangle)]
/// Destroys an engine allocated by `subtr_actor_bakkesmod_engine_create`.
///
/// # Safety
///
/// `engine` must either be null or a pointer returned by
/// `subtr_actor_bakkesmod_engine_create` that has not already been destroyed.
pub unsafe extern "C" fn subtr_actor_bakkesmod_engine_destroy(engine: *mut SaEngine) {
    crate::ffi_guard((), || {
        unsafe { drop_raw_box(engine) };
    })
}

#[unsafe(no_mangle)]
/// Resets an existing engine to its initial state.
///
/// # Safety
///
/// `engine` must either be null or a valid pointer returned by
/// `subtr_actor_bakkesmod_engine_create`.
pub unsafe extern "C" fn subtr_actor_bakkesmod_engine_reset(engine: *mut SaEngine) {
    crate::ffi_guard((), || {
        if let Some(engine) = unsafe { raw_mut(engine) } {
            let frame_history_limit = engine.timeline_frames.limit();
            *engine = SaEngine::default();
            engine.timeline_frames.set_limit(frame_history_limit);
        }
    })
}

#[unsafe(no_mangle)]
/// The version of this C ABI. A caller built against a header whose
/// `SA_ABI_VERSION` differs must not use the library.
pub extern "C" fn subtr_actor_bakkesmod_abi_version() -> u32 {
    SA_ABI_VERSION
}

#[unsafe(no_mangle)]
/// Sets how many processed frames the engine keeps for the full historical
/// timeline export (`timeline`). Once a session processes more, the export
/// reports no frames and `frames_truncated`. `0` keeps none. The limit
/// survives `subtr_actor_bakkesmod_engine_reset`.
///
/// # Safety
///
/// `engine` must either be null or a valid pointer returned by
/// `subtr_actor_bakkesmod_engine_create`.
pub unsafe extern "C" fn subtr_actor_bakkesmod_set_frame_history_limit(
    engine: *mut SaEngine,
    max_frames: usize,
) {
    crate::ffi_guard((), || {
        if let Some(engine) = unsafe { raw_mut(engine) } {
            engine.timeline_frames.set_limit(max_frames);
        }
    })
}

#[unsafe(no_mangle)]
/// Writes a description of the engine's most recent failure into `out_text`,
/// NUL-terminated and truncated to fit `max_bytes`, and returns the full
/// description's length in bytes, or `0` if nothing has failed since the
/// engine was created or reset.
///
/// # Safety
///
/// `engine` must either be null or a valid engine pointer. `out_text` must
/// either be null or point to writable storage for at least `max_bytes` bytes.
pub unsafe extern "C" fn subtr_actor_bakkesmod_engine_last_error(
    engine: *const SaEngine,
    out_text: *mut c_char,
    max_bytes: usize,
) -> usize {
    crate::ffi_guard(0, || {
        let Some(error) = unsafe { raw_ref(engine) }.and_then(|engine| engine.last_error.as_ref())
        else {
            return 0;
        };
        if !out_text.is_null() && max_bytes > 0 {
            let mut length = error.len().min(max_bytes - 1);
            while !error.is_char_boundary(length) {
                length -= 1;
            }
            unsafe {
                ptr::copy_nonoverlapping(error.as_ptr(), out_text.cast::<u8>(), length);
                *out_text.add(length) = 0;
            }
        }
        error.len()
    })
}

#[unsafe(no_mangle)]
/// Finishes live graph evaluation and refreshes exported graph views.
///
/// This mirrors replay collectors' end-of-replay `AnalysisGraph::finish` call,
/// allowing delayed calculators to flush active state before a live engine is
/// reset or destroyed.
///
/// Returns `0` on success, `-1` for an invalid engine pointer, `-2` if graph
/// finalization fails, and `-3` if the engine is unusable until reset.
/// `subtr_actor_bakkesmod_engine_last_error` describes a failure.
///
/// # Safety
///
/// `engine` must be a valid engine pointer.
pub unsafe extern "C" fn subtr_actor_bakkesmod_finish(engine: *mut SaEngine) -> i32 {
    crate::ffi_guard(-2, || {
        let Some(engine) = (unsafe { raw_mut(engine) }) else {
            return -1;
        };
        crate::engine_guard(engine, "finish", |engine| {
            if !engine.live_replay_meta_initialized {
                return 0;
            }
            if engine.live_graph_finished {
                return 0;
            }
            if let Err(error) = engine.graph.finish() {
                return engine.fail(-2, "finish", error.variant);
            }
            refresh_timeline_graph_state(engine);
            engine.live_graph_finished = true;
            0
        })
    })
}

#[unsafe(no_mangle)]
/// Feeds one sampled Rocket League frame into the live mechanics engine.
///
/// Returns `0` on success; `1` if the frame was analysed but its events could
/// not be published yet (publication is retried with backoff); `-1` for invalid
/// pointers, malformed arrays, duplicate `player_index` values, or invalid
/// explicit-event kind discriminants; `-2` if detector evaluation fails, in
/// which case the frame's inputs were not consumed; and `-3` if the engine is
/// unusable (after a panic during evaluation) until it is reset.
/// `subtr_actor_bakkesmod_engine_last_error` describes any of these.
///
/// # Safety
///
/// `engine` must be a valid engine pointer. `frame` must point to a valid
/// `SaLiveFrame`; when `player_count` is nonzero, `frame.players` must point to
/// an array containing at least `player_count` `SaPlayerFrame` values.
pub unsafe extern "C" fn subtr_actor_bakkesmod_process_frame(
    engine: *mut SaEngine,
    frame: *const SaLiveFrame,
) -> i32 {
    unsafe {
        process_frame(
            engine,
            frame,
            RefreshContacts::Unverified,
            None,
            NO_DODGE_TORQUES,
        )
    }
}

#[unsafe(no_mangle)]
/// Processes a frame from a sampler that verifies dodge refreshes against wheel contacts.
/// An empty refresh list is authoritative for this frame.
///
/// # Safety
/// The engine, frame, and all arrays must meet the requirements of
/// [`subtr_actor_bakkesmod_process_frame`].
pub unsafe extern "C" fn subtr_actor_bakkesmod_process_wheel_contact_frame(
    engine: *mut SaEngine,
    frame: *const SaLiveFrame,
) -> i32 {
    unsafe { process_frame(engine, frame, RefreshContacts::Ball, None, NO_DODGE_TORQUES) }
}

#[unsafe(no_mangle)]
/// Processes replicated match state and local-car wheel contacts. The sampler
/// supplies ticker demolitions. Other event families come from sampled state.
///
/// # Safety
/// Same pointer requirements as [`subtr_actor_bakkesmod_process_frame`].
pub unsafe extern "C" fn subtr_actor_bakkesmod_process_client_frame(
    engine: *mut SaEngine,
    frame: *const SaLiveFrame,
    local_player_index: u32,
) -> i32 {
    unsafe {
        process_frame(
            engine,
            frame,
            RefreshContacts::Ball,
            Some(local_player_index),
            NO_DODGE_TORQUES,
        )
    }
}

#[unsafe(no_mangle)]
/// Like [`subtr_actor_bakkesmod_process_wheel_contact_frame`], but each dodge
/// refresh's `wheel_contact` says what its wheels rested on. A refresh from
/// wheels on another car is a dodge reset that is never a flip reset. Returns
/// `-1` for a `wheel_contact` value outside `SA_WHEEL_CONTACT_*`.
///
/// # Safety
/// Same pointer requirements as [`subtr_actor_bakkesmod_process_frame`].
pub unsafe extern "C" fn subtr_actor_bakkesmod_process_contact_frame(
    engine: *mut SaEngine,
    frame: *const SaLiveFrame,
) -> i32 {
    unsafe {
        process_frame(
            engine,
            frame,
            RefreshContacts::Reported,
            None,
            NO_DODGE_TORQUES,
        )
    }
}

#[unsafe(no_mangle)]
/// [`subtr_actor_bakkesmod_process_client_frame`] with `wheel_contact` read as
/// in [`subtr_actor_bakkesmod_process_contact_frame`].
///
/// # Safety
/// Same pointer requirements as [`subtr_actor_bakkesmod_process_frame`].
pub unsafe extern "C" fn subtr_actor_bakkesmod_process_client_contact_frame(
    engine: *mut SaEngine,
    frame: *const SaLiveFrame,
    local_player_index: u32,
) -> i32 {
    unsafe {
        process_frame(
            engine,
            frame,
            RefreshContacts::Reported,
            Some(local_player_index),
            NO_DODGE_TORQUES,
        )
    }
}

#[unsafe(no_mangle)]
/// [`subtr_actor_bakkesmod_process_contact_frame`] with a dodge torque sidecar:
/// each entry gives one sampled car's raw `GetDodgeTorque()` vector. A car
/// without an entry has no torque reading. Returns `-1` without consuming the
/// frame for an entry whose `player_index` is not in the frame or repeats, or
/// whose torque is not finite.
///
/// # Safety
/// Same pointer requirements as [`subtr_actor_bakkesmod_process_frame`]; when
/// `dodge_torque_count` is nonzero, `dodge_torques` must point to that many
/// `SaPlayerDodgeTorque` values.
pub unsafe extern "C" fn subtr_actor_bakkesmod_process_torque_contact_frame(
    engine: *mut SaEngine,
    frame: *const SaLiveFrame,
    dodge_torques: *const SaPlayerDodgeTorque,
    dodge_torque_count: usize,
) -> i32 {
    unsafe {
        process_frame(
            engine,
            frame,
            RefreshContacts::Reported,
            None,
            (dodge_torques, dodge_torque_count),
        )
    }
}

#[unsafe(no_mangle)]
/// [`subtr_actor_bakkesmod_process_client_contact_frame`] with the dodge torque
/// sidecar of [`subtr_actor_bakkesmod_process_torque_contact_frame`]. Set
/// `has_replicated_car_components` when the sampler reads remote activity and torque.
///
/// # Safety
/// Same pointer requirements as
/// [`subtr_actor_bakkesmod_process_torque_contact_frame`].
pub unsafe extern "C" fn subtr_actor_bakkesmod_process_client_torque_contact_frame(
    engine: *mut SaEngine,
    frame: *const SaLiveFrame,
    local_player_index: u32,
    dodge_torques: *const SaPlayerDodgeTorque,
    dodge_torque_count: usize,
) -> i32 {
    unsafe {
        process_frame(
            engine,
            frame,
            RefreshContacts::Reported,
            Some(local_player_index),
            (dodge_torques, dodge_torque_count),
        )
    }
}

const NO_DODGE_TORQUES: (*const SaPlayerDodgeTorque, usize) = (ptr::null(), 0);

#[derive(Default)]
struct RefreshSurfaces {
    off_ball: Vec<LiveDodgeRefreshedEvent>,
    unknown: Vec<LiveDodgeRefreshedEvent>,
}

fn dodge_refresh_surfaces(
    refresh_contacts: RefreshContacts,
    events: &SaFrameEventSlices<'_>,
) -> Result<RefreshSurfaces, ()> {
    let mut surfaces = RefreshSurfaces::default();
    if refresh_contacts != RefreshContacts::Reported {
        return Ok(surfaces);
    }
    for event in events.dodge_refreshes {
        match event.wheel_contact {
            SA_WHEEL_CONTACT_BALL => {}
            SA_WHEEL_CONTACT_CAR => surfaces.off_ball.push(live_dodge_refreshed_event(event)),
            SA_WHEEL_CONTACT_UNKNOWN => surfaces.unknown.push(live_dodge_refreshed_event(event)),
            _ => return Err(()),
        }
    }
    Ok(surfaces)
}

/// What the caller knows about the surface under each dodge refresh's wheels.
#[derive(Clone, Copy, PartialEq, Eq)]
enum RefreshContacts {
    /// Refreshes come from the game's counter; the ball's position decides.
    Unverified,
    /// Every refresh was verified against wheels on the ball.
    Ball,
    /// Each refresh's `wheel_contact` names the surface.
    Reported,
}

/// The plugin's goal-replay hooks mark playback with its host phase code, or
/// the canonical code when client sampling. Playback re-renders the goal and
/// is not in replay files, so it never reaches the detectors; the celebration
/// before it is ordinary post-goal play and is analyzed.
const HOST_GOAL_REPLAY_PLAYBACK: i32 = 86;

fn is_goal_replay_playback(frame: &SaLiveFrame, client: bool) -> bool {
    let playback = if client {
        subtr_actor::GAME_STATE_GOAL_SCORED_REPLAY
    } else {
        HOST_GOAL_REPLAY_PLAYBACK
    };
    frame.has_game_state != 0 && frame.game_state == playback
}

unsafe fn process_frame(
    engine: *mut SaEngine,
    frame: *const SaLiveFrame,
    refresh_contacts: RefreshContacts,
    client_local_index: Option<u32>,
    dodge_torques: (*const SaPlayerDodgeTorque, usize),
) -> i32 {
    crate::ffi_guard(-2, || {
        let Some(engine) = (unsafe { raw_mut(engine) }) else {
            return -1;
        };
        let Some(frame) = (unsafe { raw_ref(frame) }) else {
            return engine.fail(-1, "process_frame", "null frame");
        };
        let context = format!("frame {}", frame.frame_number);
        let Ok(players) = (unsafe { checked_slice(frame.players, frame.player_count) }) else {
            return engine.fail(-1, &context, "invalid player array");
        };
        if has_duplicate_player_indices(players) {
            return engine.fail(-1, &context, "duplicate player_index");
        }
        let Ok(explicit_events) = (unsafe { frame_event_slices(frame) }) else {
            return engine.fail(-1, &context, "invalid explicit event array");
        };
        let Ok(mut live_frame) = live_frame_from_abi(frame, players, &explicit_events) else {
            return engine.fail(-1, &context, "invalid explicit event kind");
        };
        let Ok(dodge_torques) = (unsafe { checked_slice(dodge_torques.0, dodge_torques.1) }) else {
            return engine.fail(-1, &context, "invalid dodge torque array");
        };
        if apply_dodge_torques(&mut live_frame, dodge_torques).is_err() {
            return engine.fail(-1, &context, "invalid dodge torque");
        }
        let Ok(mut surfaces) = dodge_refresh_surfaces(refresh_contacts, &explicit_events) else {
            return engine.fail(-1, &context, "invalid explicit event kind");
        };
        if is_goal_replay_playback(frame, client_local_index.is_some()) {
            return 0;
        }
        if let Some(local) = client_local_index
            && frame.has_replicated_car_components != 0
        {
            crate::client_sampling::discard_uninitialized_replicas(&mut live_frame, local);
        }
        crate::engine_guard(engine, &context, |engine| {
            #[cfg(feature = "testbed")]
            assert_ne!(frame.dt, f32::NEG_INFINITY, "offline test-bed fault");
            if let Err(error) = sync_live_replay_meta(engine, &live_frame.players) {
                return engine.fail(-2, &context, error.variant);
            }
            let next_client = client_local_index.map(|local| {
                if frame.has_replicated_car_components == 0 {
                    let local_id = player_id(local);
                    live_frame
                        .events
                        .dodge_refreshes
                        .retain(|e| e.player == local_id);
                    surfaces.off_ball.retain(|e| e.player == local_id);
                    surfaces.unknown.retain(|e| e.player == local_id);
                    live_frame.events.touches.clear();
                }
                live_frame.events.goals.clear();
                live_frame.events.player_stat_events.clear();
                let next = engine.client_sample.derive(
                    &mut live_frame,
                    (frame.has_replicated_car_components == 0).then_some(local),
                );
                if frame.has_replicated_car_components != 0 {
                    next.advance_remote_cars(&mut live_frame, local);
                }
                next
            });
            let frame_time = live_frame.time;
            let rollback = LiveEventRollbackSnapshot::capture(engine, &live_frame);
            // Standard ball radius plus tolerance for a sampled contact between frames.
            engine.live_events.max_touch_center_to_hitbox = client_local_index.map(|_| 100.0);
            let mut frame_input = frame_input_from_live_frame(
                &mut engine.live_events,
                &mut engine.live_event_history,
                engine.live_replay_meta.as_ref(),
                live_frame,
                &surfaces.off_ball,
                &surfaces.unknown,
            );
            if let Some(local) = client_local_index
                && frame.has_replicated_car_components != 0
            {
                frame_input.use_replicated_dodge_timing(
                    (local != SA_NO_PLAYER_INDEX).then(|| player_id(local)),
                );
            }
            if refresh_contacts != RefreshContacts::Unverified {
                frame_input.mark_wheel_verified_dodge_refreshes();
            }
            if let Err(error) = engine.graph.evaluate_with_state(&frame_input) {
                rollback.rollback(engine);
                engine.timeline_frames.frame_rejected();
                return engine.fail(-2, &context, error.variant);
            }

            if let Some(next) = next_client {
                engine.client_sample = next;
            }
            engine.last_frame_time = Some(frame_time);

            // Without interim projections nothing is published until the
            // match finishes, which is useless to a live overlay.
            let mut projected = false;
            let mut result = 0;
            let air_dribble_completed = engine
                .graph
                .state::<AirDribbleCalculator>()
                .is_some_and(|calculator| !calculator.new_events().is_empty());
            if engine.projection.due(frame_time) {
                match engine
                    .graph
                    .project_events_now_for_streams(LIVE_DRAINED_STREAMS)
                {
                    Ok(()) => {
                        engine.projection.succeeded(frame_time);
                        projected = true;
                    }
                    Err(error) => {
                        engine.projection.failed(frame_time);
                        result = engine.fail(
                            SA_PROCESS_FRAME_ACCEPTED_UNPUBLISHED,
                            &context,
                            format!("publishing events failed: {}", error.variant),
                        );
                    }
                }
            } else if air_dribble_completed {
                // Project the completed air dribble immediately without
                // disturbing the cadence or backoff of the other streams, so
                // the live HUD can hand off from active preview to completion
                // on the same frame without blinking.
                match engine
                    .graph
                    .project_events_now_for_streams(&["air_dribble"])
                {
                    Ok(()) => {
                        projected = true;
                    }
                    Err(error) => {
                        result = engine.fail(
                            SA_PROCESS_FRAME_ACCEPTED_UNPUBLISHED,
                            &context,
                            format!("publishing air_dribble events failed: {}", error.variant),
                        );
                    }
                }
            }

            engine.live_graph_finished = false;
            engine.timeline_frames.record(frame_input);
            if projected {
                refresh_timeline_events(engine);
            }
            result
        })
    })
}

#[unsafe(no_mangle)]
/// Returns the number of pending events currently buffered by the engine.
///
/// # Safety
///
/// `engine` must either be null or a valid pointer returned by
/// `subtr_actor_bakkesmod_engine_create`.
pub unsafe extern "C" fn subtr_actor_bakkesmod_pending_event_count(
    engine: *const SaEngine,
) -> usize {
    crate::ffi_guard(0, || {
        unsafe { raw_ref(engine) }
            .map(|engine| engine.pending_events.len())
            .unwrap_or(0)
    })
}

#[unsafe(no_mangle)]
/// Returns the number of pending team-owned events currently buffered by the engine.
///
/// # Safety
///
/// `engine` must either be null or a valid pointer returned by
/// `subtr_actor_bakkesmod_engine_create`.
pub unsafe extern "C" fn subtr_actor_bakkesmod_pending_team_event_count(
    engine: *const SaEngine,
) -> usize {
    crate::ffi_guard(0, || {
        unsafe { raw_ref(engine) }
            .map(|engine| engine.pending_team_events.len())
            .unwrap_or(0)
    })
}

#[unsafe(no_mangle)]
/// Returns the number of pending goal-context events currently buffered by the engine.
///
/// # Safety
///
/// `engine` must either be null or a valid pointer returned by
/// `subtr_actor_bakkesmod_engine_create`.
pub unsafe extern "C" fn subtr_actor_bakkesmod_pending_goal_context_event_count(
    engine: *const SaEngine,
) -> usize {
    crate::ffi_guard(0, || {
        unsafe { raw_ref(engine) }
            .map(|engine| engine.pending_goal_context_events.len())
            .unwrap_or(0)
    })
}

#[unsafe(no_mangle)]
/// Returns the UTF-8 byte length of a decoded stats-player config JSON payload.
///
/// Accepts the compressed base64url `cfg` value emitted by the web stats
/// evaluation player. Raw JSON is accepted as a compatibility fallback.
///
/// # Safety
///
/// `encoded_config` must either be null or point to a valid null-terminated
/// UTF-8 string.
pub unsafe extern "C" fn subtr_actor_bakkesmod_decoded_stats_player_config_json_len(
    encoded_config: *const c_char,
) -> usize {
    crate::ffi_guard(0, || {
        let Some(encoded_config) = (unsafe { raw_c_str(encoded_config) }) else {
            return 0;
        };
        decode_stats_player_config_json(encoded_config)
            .map(|bytes| bytes.len())
            .unwrap_or(0)
    })
}

#[unsafe(no_mangle)]
/// Writes a decoded stats-player config JSON payload into caller-owned storage.
///
/// Returns the number of bytes written. Call
/// `subtr_actor_bakkesmod_decoded_stats_player_config_json_len` first to size
/// the destination buffer.
///
/// # Safety
///
/// `encoded_config` must point to a valid null-terminated UTF-8 string.
/// `out_bytes` must point to writable storage for at least `max_bytes` bytes.
pub unsafe extern "C" fn subtr_actor_bakkesmod_write_decoded_stats_player_config_json(
    encoded_config: *const c_char,
    out_bytes: *mut u8,
    max_bytes: usize,
) -> usize {
    crate::ffi_guard(0, || {
        let Some(encoded_config) = (unsafe { raw_c_str(encoded_config) }) else {
            return 0;
        };
        let Some(bytes) = decode_stats_player_config_json(encoded_config) else {
            return 0;
        };
        unsafe { copy_to_raw(&bytes, out_bytes, max_bytes) }
    })
}

#[unsafe(no_mangle)]
/// Returns the byte length of the compressed base64url stats-player cfg value.
///
/// The output format matches the web stats evaluation player's `cfg` payload:
/// raw deflate of UTF-8 JSON, encoded as unpadded base64url.
///
/// # Safety
///
/// `json_config` must either be null or point to a valid null-terminated UTF-8
/// JSON string.
pub unsafe extern "C" fn subtr_actor_bakkesmod_encoded_stats_player_config_len(
    json_config: *const c_char,
) -> usize {
    crate::ffi_guard(0, || {
        let Some(json_config) = (unsafe { raw_c_str(json_config) }) else {
            return 0;
        };
        encode_stats_player_config_json(json_config)
            .map(|bytes| bytes.len())
            .unwrap_or(0)
    })
}

#[unsafe(no_mangle)]
/// Writes the compressed base64url stats-player cfg value into caller storage.
///
/// Returns the number of bytes written. Call
/// `subtr_actor_bakkesmod_encoded_stats_player_config_len` first to size the
/// destination buffer.
///
/// # Safety
///
/// `json_config` must point to a valid null-terminated UTF-8 JSON string.
/// `out_bytes` must point to writable storage for at least `max_bytes` bytes.
pub unsafe extern "C" fn subtr_actor_bakkesmod_write_encoded_stats_player_config(
    json_config: *const c_char,
    out_bytes: *mut u8,
    max_bytes: usize,
) -> usize {
    crate::ffi_guard(0, || {
        let Some(json_config) = (unsafe { raw_c_str(json_config) }) else {
            return 0;
        };
        let Some(bytes) = encode_stats_player_config_json(json_config) else {
            return 0;
        };
        unsafe { copy_to_raw(&bytes, out_bytes, max_bytes) }
    })
}
