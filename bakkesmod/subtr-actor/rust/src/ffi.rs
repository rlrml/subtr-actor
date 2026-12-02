use super::*;

/// How often, in game time, the live engine publishes the events detected so
/// far. Each projection re-scans every committed event, so this trades
/// latency against per-frame cost.
const LIVE_PROJECTION_INTERVAL_SECONDS: f32 = 0.25;

pub(crate) fn refresh_timeline_graph_state(engine: &mut SaEngine) {
    refresh_timeline_events(engine);
    if let Some(frame) = current_timeline_frame(&engine.graph) {
        record_timeline_frame(&mut engine.timeline_frames, frame);
    }
}

fn refresh_timeline_events(engine: &mut SaEngine) {
    let Some(events) = current_timeline_events(&engine.graph) else {
        return;
    };
    let first_new_event = engine.pending_events.len();
    push_drainable_events_from_timeline(
        &mut engine.pending_events,
        &mut engine.emitted_mechanic_ids,
        &mut engine.pending_team_events,
        &mut engine.emitted_team_event_ids,
        &mut engine.pending_goal_context_events,
        &mut engine.emitted_goal_context_ids,
        &events,
    );
    if engine.pending_events.len() == first_new_event {
        return;
    }

    // The drained mechanic events only carry a start; pair each new one with
    // the extent of the span it came from.
    let span_ends = events
        .events
        .iter()
        .filter_map(|event| {
            let EventTiming::Span {
                start_frame,
                end_frame,
                end_time,
                ..
            } = event.meta.timing
            else {
                return None;
            };
            let kind = event_mechanic_kind(event)?;
            let player = player_index(event.meta.primary_player.as_ref()?);
            Some((
                (kind as u32, player, start_frame as u64),
                (end_frame as u64, end_time),
            ))
        })
        .collect::<HashMap<_, _>>();
    for event in &engine.pending_events[first_new_event..] {
        let (end_frame, end_time) = span_ends
            .get(&(event.kind as u32, event.player_index, event.frame_number))
            .copied()
            .unwrap_or((event.frame_number, event.time));
        engine.pending_annotations.push(SaReplayAnnotation {
            kind: event.kind,
            player_index: event.player_index,
            is_team_0: event.is_team_0,
            start_frame: event.frame_number,
            end_frame,
            start_time: event.time,
            end_time,
            confidence: event.confidence,
        });
    }
}

struct LiveEventRollbackSnapshot {
    demo_events_len: usize,
    boost_pad_events_len: usize,
    touch_events_len: usize,
    dodge_refreshed_events_len: usize,
    player_stat_events_len: usize,
    goal_events_len: usize,
    live_events: SaLiveEventGenerator,
}

impl LiveEventRollbackSnapshot {
    fn capture(engine: &SaEngine) -> Self {
        Self {
            demo_events_len: engine.live_event_history.demo_events.len(),
            boost_pad_events_len: engine.live_event_history.boost_pad_events.len(),
            touch_events_len: engine.live_event_history.touch_events.len(),
            dodge_refreshed_events_len: engine.live_event_history.dodge_refreshed_events.len(),
            player_stat_events_len: engine.live_event_history.player_stat_events.len(),
            goal_events_len: engine.live_event_history.goal_events.len(),
            live_events: engine.live_events.clone(),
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
        engine.live_events = self.live_events;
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

fn parse_replay_bytes(bytes: &[u8]) -> SubtrActorResult<boxcars::Replay> {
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
    let events = replay_annotation_mechanic_events(&annotations);
    let (player_names, players) = replay_annotation_players(&timeline.replay_meta);
    Ok(SaReplayAnnotations {
        events,
        annotations,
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
            *engine = SaEngine::default();
        }
    })
}

#[unsafe(no_mangle)]
/// Finishes live graph evaluation and refreshes exported graph views.
///
/// This mirrors replay collectors' end-of-replay `AnalysisGraph::finish` call,
/// allowing delayed calculators to flush active state before a live engine is
/// reset or destroyed.
///
/// Returns `0` on success, `-1` for an invalid engine pointer, and `-2` if graph
/// finalization fails.
///
/// # Safety
///
/// `engine` must be a valid engine pointer.
pub unsafe extern "C" fn subtr_actor_bakkesmod_finish(engine: *mut SaEngine) -> i32 {
    crate::ffi_guard(-2, || {
        let Some(engine) = (unsafe { raw_mut(engine) }) else {
            return -1;
        };
        crate::engine_guard(engine, |engine| {
            if !engine.live_replay_meta_initialized {
                return 0;
            }
            if engine.live_graph_finished {
                return 0;
            }
            if engine.graph.finish().is_err() {
                return -2;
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
/// Returns `0` on success, `-1` for invalid pointers, malformed arrays,
/// duplicate `player_index` values, or invalid explicit-event kind
/// discriminants, and `-2` if detector evaluation fails. After a panic during
/// evaluation the engine stays poisoned, returning `-2` until it is reset.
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
    crate::ffi_guard(-2, || {
        let Some(engine) = (unsafe { raw_mut(engine) }) else {
            return -1;
        };
        let Some(frame) = (unsafe { raw_ref(frame) }) else {
            return -1;
        };
        let Ok(players) = (unsafe { checked_slice(frame.players, frame.player_count) }) else {
            return -1;
        };
        if has_duplicate_player_indices(players) {
            return -1;
        }
        let Ok(explicit_events) = (unsafe { frame_event_slices(frame) }) else {
            return -1;
        };
        let Ok(live_frame) = live_frame_from_abi(frame, players, &explicit_events) else {
            return -1;
        };
        crate::engine_guard(engine, |engine| {
            if sync_live_replay_meta(engine, players).is_err() {
                return -2;
            }
            let frame_time = live_frame.time;
            let rollback = LiveEventRollbackSnapshot::capture(engine);
            let frame_input = frame_input_from_live_frame(
                &mut engine.live_events,
                &mut engine.live_event_history,
                engine.live_replay_meta.as_ref(),
                live_frame,
            );
            if engine.graph.evaluate_with_state(&frame_input).is_err() {
                rollback.rollback(engine);
                return -2;
            }

            // Without interim projections nothing is published until the
            // match finishes, which is useless to a live overlay.
            let projection_due = frame_time.is_finite()
                && engine.last_projection_time.is_none_or(|last| {
                    frame_time < last || frame_time - last >= LIVE_PROJECTION_INTERVAL_SECONDS
                });
            let mut projected = false;
            if projection_due && engine.graph.project_events_now().is_ok() {
                engine.last_projection_time = Some(frame_time);
                projected = true;
            }

            engine.live_graph_finished = false;
            if let Some(timeline_frame) = current_timeline_frame(&engine.graph) {
                record_timeline_frame(&mut engine.timeline_frames, timeline_frame);
            }
            if projected {
                refresh_timeline_events(engine);
            }
            0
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
