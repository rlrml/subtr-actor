#![allow(clippy::result_large_err)]

use js_sys::{Array, Function, Object, Reflect, Uint8Array};
use subtr_actor::{
    Collector, FrameRateDecorator, NDArrayCollector, ReplayProcessor, StatsCollector,
    StatsTimelineEventCollector, SubtrActorError, SubtrActorErrorVariant, SubtrActorResult,
    collector::CallbackCollector,
    collector::replay_data::{ReplayData, ReplayDataCollector},
};
use wasm_bindgen::prelude::*;

pub mod training;

#[wasm_bindgen(start)]
pub fn main() {
    console_error_panic_hook::set_once();
}

// Default feature adders (same as Python bindings)
const DEFAULT_GLOBAL_FEATURE_ADDERS: &[&str] = &["BallRigidBody"];
const DEFAULT_PLAYER_FEATURE_ADDERS: &[&str] = &["PlayerRigidBody", "PlayerBoost", "PlayerAnyJump"];
const DEFAULT_STATS_TIMELINE_FRAME_CHUNK_BYTES: usize = 32 * 1024 * 1024;

fn json_to_js(value: &serde_json::Value) -> Result<JsValue, serde_wasm_bindgen::Error> {
    use serde::Serialize;
    value.serialize(&serde_wasm_bindgen::Serializer::new().serialize_maps_as_objects(true))
}

fn callback_error_message(error: JsValue) -> String {
    error
        .as_string()
        .or_else(|| {
            Reflect::get(&error, &JsValue::from_str("message"))
                .ok()
                .and_then(|message| message.as_string())
        })
        .unwrap_or_else(|| "Progress callback threw a non-string error".to_string())
}

fn parse_replay_from_data(data: &[u8]) -> Result<boxcars::Replay, JsValue> {
    boxcars::ParserBuilder::new(data)
        .must_parse_network_data()
        .on_error_check_crc()
        .parse()
        .map_err(|e| JsValue::from_str(&format!("Failed to parse replay: {e}")))
}

fn get_total_frames(replay: &boxcars::Replay) -> Result<usize, JsValue> {
    replay
        .network_frames
        .as_ref()
        .map(|network_frames| network_frames.frames.len())
        .ok_or_else(|| JsValue::from_str("Replay has no network frames"))
}

fn emit_progress(
    callback: &Function,
    stage: &str,
    processed_frames: usize,
    total_frames: usize,
) -> SubtrActorResult<()> {
    let progress = if total_frames == 0 {
        1.0
    } else {
        processed_frames as f64 / total_frames as f64
    };
    let payload = json_to_js(&serde_json::json!({
        "stage": stage,
        "processedFrames": processed_frames,
        "totalFrames": total_frames,
        "progress": progress,
    }))
    .map_err(|error| {
        SubtrActorError::new(SubtrActorErrorVariant::CallbackError(format!(
            "Failed to serialize progress payload: {error}"
        )))
    })?;

    callback.call1(&JsValue::NULL, &payload).map_err(|error| {
        SubtrActorError::new(SubtrActorErrorVariant::CallbackError(
            callback_error_message(error),
        ))
    })?;
    Ok(())
}

fn emit_stage_progress(callback: &Function, stage: &str, progress: f64) -> SubtrActorResult<()> {
    let payload = json_to_js(&serde_json::json!({
        "stage": stage,
        "progress": progress.clamp(0.0, 1.0),
    }))
    .map_err(|error| {
        SubtrActorError::new(SubtrActorErrorVariant::CallbackError(format!(
            "Failed to serialize progress payload: {error}"
        )))
    })?;

    callback.call1(&JsValue::NULL, &payload).map_err(|error| {
        SubtrActorError::new(SubtrActorErrorVariant::CallbackError(
            callback_error_message(error),
        ))
    })?;
    Ok(())
}

fn emit_stats_timeline_progress(callback: &Function, progress: f64) -> SubtrActorResult<()> {
    emit_stage_progress(callback, "stats-timeline", progress)
}

fn collect_replay_data_with_optional_progress(
    replay: &boxcars::Replay,
    progress: Option<(&Function, usize)>,
) -> Result<ReplayData, JsValue> {
    let total_frames = get_total_frames(replay)?;
    let mut processor = ReplayProcessor::new(replay).map_err(|e| {
        JsValue::from_str(&format!(
            "Failed to initialize replay processor: {}",
            e.variant
        ))
    })?;
    let mut replay_data_collector = ReplayDataCollector::new();
    let mut last_reported_frames = 0usize;
    let mut progress_collector = progress
        .map(|(callback, frame_interval)| {
            emit_progress(callback, "processing", 0, total_frames)?;
            Ok::<_, SubtrActorError>(CallbackCollector::with_frame_interval(
                |_frame, frame_number, _current_time| {
                    last_reported_frames = frame_number + 1;
                    emit_progress(callback, "processing", last_reported_frames, total_frames)
                },
                frame_interval.max(1),
            ))
        })
        .transpose()
        .map_err(|error| {
            JsValue::from_str(&format!("Failed to emit progress: {}", error.variant))
        })?;

    let mut collectors: Vec<&mut dyn Collector> = vec![&mut replay_data_collector];
    if let Some(progress_collector) = progress_collector.as_mut() {
        collectors.push(progress_collector);
    }

    processor
        .process_all(&mut collectors)
        .map_err(|e| JsValue::from_str(&format!("Failed to process replay: {}", e.variant)))?;

    if let Some((callback, _)) = progress
        && last_reported_frames < total_frames
    {
        emit_progress(callback, "processing", total_frames, total_frames).map_err(|error| {
            JsValue::from_str(&format!("Failed to emit progress: {}", error.variant))
        })?;
    }

    replay_data_collector
        .into_replay_data(processor)
        .map_err(|e| JsValue::from_str(&format!("Failed to assemble replay data: {}", e.variant)))
}

fn collect_replay_bundle_with_optional_progress(
    replay: &boxcars::Replay,
    progress: Option<(&Function, usize)>,
    include_expected_goals: bool,
) -> Result<(ReplayData, subtr_actor::ReplayStatsTimelineScaffold), JsValue> {
    let total_frames = get_total_frames(replay)?;
    let mut processor = ReplayProcessor::new(replay).map_err(|e| {
        JsValue::from_str(&format!(
            "Failed to initialize replay processor: {}",
            e.variant
        ))
    })?;
    let mut replay_data_collector = ReplayDataCollector::new();
    let stats_collector = StatsTimelineEventCollector::new();
    let mut stats_collector = if include_expected_goals {
        stats_collector.with_expected_goals()
    } else {
        stats_collector
    };
    let mut last_reported_frames = 0usize;
    let mut progress_collector = progress
        .map(|(callback, frame_interval)| {
            emit_progress(callback, "processing", 0, total_frames)?;
            Ok::<_, SubtrActorError>(CallbackCollector::with_frame_interval(
                |_frame, frame_number, _current_time| {
                    last_reported_frames = frame_number + 1;
                    emit_progress(callback, "processing", last_reported_frames, total_frames)
                },
                frame_interval.max(1),
            ))
        })
        .transpose()
        .map_err(|error| {
            JsValue::from_str(&format!("Failed to emit progress: {}", error.variant))
        })?;

    let mut collectors: Vec<&mut dyn Collector> =
        vec![&mut replay_data_collector, &mut stats_collector];
    if let Some(progress_collector) = progress_collector.as_mut() {
        collectors.push(progress_collector);
    }

    processor
        .process_all(&mut collectors)
        .map_err(|e| JsValue::from_str(&format!("Failed to process replay: {}", e.variant)))?;

    if let Some((callback, _)) = progress {
        if last_reported_frames < total_frames {
            emit_progress(callback, "processing", total_frames, total_frames).map_err(|error| {
                JsValue::from_str(&format!("Failed to emit progress: {}", error.variant))
            })?;
        }
        emit_stage_progress(callback, "building-stats", 0.0).map_err(|error| {
            JsValue::from_str(&format!("Failed to emit progress: {}", error.variant))
        })?;
    }

    let stats_timeline = stats_collector
        .into_replay_stats_timeline_scaffold()
        .map_err(|e| {
            JsValue::from_str(&format!("Failed to assemble stats timeline: {}", e.variant))
        })?;
    if let Some((callback, _)) = progress {
        emit_stage_progress(callback, "building-stats", 1.0).map_err(|error| {
            JsValue::from_str(&format!("Failed to emit progress: {}", error.variant))
        })?;
    }

    let replay_data = replay_data_collector
        .into_replay_data(processor)
        .map_err(|e| {
            JsValue::from_str(&format!("Failed to assemble replay data: {}", e.variant))
        })?;
    if let Some((callback, _)) = progress {
        emit_stats_timeline_progress(callback, 0.35).map_err(|error| {
            JsValue::from_str(&format!("Failed to emit progress: {}", error.variant))
        })?;
    }
    Ok((replay_data, stats_timeline))
}

fn set_json_bytes<T: serde::Serialize>(
    object: &Object,
    key: &str,
    value: &T,
) -> Result<(), JsValue> {
    let bytes = serde_json::to_vec(value)
        .map_err(|e| JsValue::from_str(&format!("Failed to serialize {key}: {e}")))?;
    Reflect::set(
        object,
        &JsValue::from_str(key),
        &Uint8Array::from(bytes.as_slice()),
    )?;
    Ok(())
}

fn stats_timeline_json_parts(
    timeline: subtr_actor::ReplayStatsTimelineScaffold,
    max_frame_chunk_bytes: Option<usize>,
    progress: Option<(&Function, usize, f64, f64)>,
) -> Result<JsValue, JsValue> {
    let max_frame_chunk_bytes = max_frame_chunk_bytes
        .unwrap_or(DEFAULT_STATS_TIMELINE_FRAME_CHUNK_BYTES)
        .max(1024);
    let result = Object::new();
    set_json_bytes(&result, "config", &timeline.config)?;
    if let Some((callback, _, start, end)) = progress {
        emit_stats_timeline_progress(callback, start + ((end - start) * 0.05)).map_err(
            |error| JsValue::from_str(&format!("Failed to emit progress: {}", error.variant)),
        )?;
    }
    set_json_bytes(&result, "replayMeta", &timeline.replay_meta)?;
    if let Some((callback, _, start, end)) = progress {
        emit_stats_timeline_progress(callback, start + ((end - start) * 0.1)).map_err(|error| {
            JsValue::from_str(&format!("Failed to emit progress: {}", error.variant))
        })?;
    }
    set_json_bytes(&result, "events", &timeline.events)?;
    set_json_bytes(&result, "activitySummary", &timeline.activity_summary)?;
    set_json_bytes(&result, "positioningSummary", &timeline.positioning_summary)?;
    set_json_bytes(&result, "accumulationTracks", &timeline.accumulation_tracks)?;
    set_json_bytes(
        &result,
        "expectedGoalsTracks",
        &timeline.expected_goals_tracks,
    )?;
    if let Some((callback, _, start, end)) = progress {
        emit_stats_timeline_progress(callback, start + ((end - start) * 0.15)).map_err(
            |error| JsValue::from_str(&format!("Failed to emit progress: {}", error.variant)),
        )?;
    }

    let frame_chunks = Array::new();
    let mut current_chunk = Vec::new();
    current_chunk.push(b'[');
    let mut current_chunk_frames = 0usize;
    let total_frames = timeline.frames.len();

    for (frame_index, frame) in timeline.frames.iter().enumerate() {
        let frame_bytes = serde_json::to_vec(frame)
            .map_err(|e| JsValue::from_str(&format!("Failed to serialize stats frame: {e}")))?;
        let separator_bytes = usize::from(current_chunk_frames > 0);
        if current_chunk_frames > 0
            && current_chunk.len() + separator_bytes + frame_bytes.len() + 1 > max_frame_chunk_bytes
        {
            current_chunk.push(b']');
            frame_chunks.push(&Uint8Array::from(current_chunk.as_slice()));
            current_chunk = Vec::new();
            current_chunk.push(b'[');
            current_chunk_frames = 0;
        }
        if current_chunk_frames > 0 {
            current_chunk.push(b',');
        }
        current_chunk.extend_from_slice(&frame_bytes);
        current_chunk_frames += 1;

        if let Some((callback, report_every_n_frames, start, end)) = progress {
            let processed_frames = frame_index + 1;
            if processed_frames == total_frames
                || processed_frames.is_multiple_of(report_every_n_frames.max(1))
            {
                let frame_progress = if total_frames == 0 {
                    1.0
                } else {
                    processed_frames as f64 / total_frames as f64
                };
                let weighted_progress = start + ((end - start) * (0.15 + (frame_progress * 0.85)));
                emit_stats_timeline_progress(callback, weighted_progress).map_err(|error| {
                    JsValue::from_str(&format!("Failed to emit progress: {}", error.variant))
                })?;
            }
        }
    }

    current_chunk.push(b']');
    frame_chunks.push(&Uint8Array::from(current_chunk.as_slice()));
    Reflect::set(
        &result,
        &JsValue::from_str("frameChunks"),
        &frame_chunks.into(),
    )?;
    if let Some((callback, _, _, end)) = progress {
        emit_stats_timeline_progress(callback, end).map_err(|error| {
            JsValue::from_str(&format!("Failed to emit progress: {}", error.variant))
        })?;
    }
    Ok(result.into())
}

fn validate_fps(fps: Option<f32>) -> Result<f32, JsValue> {
    let fps = fps.unwrap_or(10.0);
    if !fps.is_finite() || fps <= 0.0 {
        return Err(JsValue::from_str(&format!(
            "fps must be a finite value greater than 0, got {fps}"
        )));
    }
    Ok(fps)
}

/// Parse a replay file and return the raw replay data as JavaScript object
#[wasm_bindgen]
pub fn parse_replay(data: &[u8]) -> Result<JsValue, JsValue> {
    let replay = parse_replay_from_data(data)?;
    let replay_value = serde_json::to_value(&replay)
        .map_err(|e| JsValue::from_str(&format!("Failed to serialize replay: {e}")))?;
    drop(replay);

    json_to_js(&replay_value)
        .map_err(|e| JsValue::from_str(&format!("Failed to convert to JS: {e}")))
}

/// Get NDArray data with metadata from replay data
#[wasm_bindgen]
pub fn get_ndarray_with_info(
    data: &[u8],
    global_feature_adders: Option<Vec<String>>,
    player_feature_adders: Option<Vec<String>>,
    fps: Option<f32>,
) -> Result<JsValue, JsValue> {
    let fps = validate_fps(fps)?;
    let mut collector = build_ndarray_collector(global_feature_adders, player_feature_adders)?;
    let replay = parse_replay_from_data(data)?;

    // Use FrameRateDecorator with specified FPS (default 10.0)
    let mut decorated_collector = FrameRateDecorator::new_from_fps(fps, &mut collector);

    let mut processor = ReplayProcessor::new(&replay)
        .map_err(|e| JsValue::from_str(&format!("Failed to create processor: {}", e.variant)))?;

    processor
        .process(&mut decorated_collector)
        .map_err(|e| JsValue::from_str(&format!("Failed to process replay: {}", e.variant)))?;
    drop(processor);
    drop(replay);

    let (replay_meta_with_headers, ndarray) = collector
        .get_meta_and_ndarray()
        .map_err(|e| JsValue::from_str(&format!("Failed to get data: {}", e.variant)))?;

    // Convert ndarray to nested Vec for JavaScript
    let shape = ndarray.shape();
    let array_data: Vec<Vec<f32>> = ndarray.outer_iter().map(|row| row.to_vec()).collect();

    let result = serde_json::json!({
        "metadata": replay_meta_with_headers,
        "array_data": array_data,
        "shape": shape
    });

    json_to_js(&result).map_err(|e| JsValue::from_str(&format!("Failed to convert to JS: {e}")))
}

/// Get only the replay metadata (without processing frames)
#[wasm_bindgen]
pub fn get_replay_meta(
    data: &[u8],
    global_feature_adders: Option<Vec<String>>,
    player_feature_adders: Option<Vec<String>>,
) -> Result<JsValue, JsValue> {
    let mut collector = build_ndarray_collector(global_feature_adders, player_feature_adders)?;
    let replay = parse_replay_from_data(data)?;

    let replay_meta = collector
        .process_and_get_meta_and_headers(&replay)
        .map_err(|e| JsValue::from_str(&format!("Failed to get metadata: {}", e.variant)))?;
    drop(replay);

    serde_wasm_bindgen::to_value(&replay_meta)
        .map_err(|e| JsValue::from_str(&format!("Failed to convert to JS: {e}")))
}

/// Get column headers for the NDArray (useful for understanding the data structure)
#[wasm_bindgen]
pub fn get_column_headers(
    global_feature_adders: Option<Vec<String>>,
    player_feature_adders: Option<Vec<String>>,
) -> Result<JsValue, JsValue> {
    let collector = build_ndarray_collector(global_feature_adders, player_feature_adders)?;
    let headers = collector.get_column_headers();

    serde_wasm_bindgen::to_value(&headers)
        .map_err(|e| JsValue::from_str(&format!("Failed to convert to JS: {e}")))
}

/// Get structured frame data using ReplayDataCollector
/// This matches Python behavior - no FPS resampling, so goal frame numbers align
#[wasm_bindgen]
pub fn get_replay_frames_data(data: &[u8]) -> Result<JsValue, JsValue> {
    let replay = parse_replay_from_data(data)?;
    let replay_data = collect_replay_data_with_optional_progress(&replay, None)?;
    drop(replay);

    serde_wasm_bindgen::to_value(&replay_data)
        .map_err(|e| JsValue::from_str(&format!("Failed to convert to JS: {e}")))
}

#[wasm_bindgen]
pub fn get_replay_frames_data_with_progress(
    data: &[u8],
    callback: Function,
    report_every_n_frames: Option<usize>,
) -> Result<JsValue, JsValue> {
    let replay = parse_replay_from_data(data)?;
    let replay_data = collect_replay_data_with_optional_progress(
        &replay,
        Some((&callback, report_every_n_frames.unwrap_or(1000))),
    )?;
    drop(replay);

    serde_wasm_bindgen::to_value(&replay_data)
        .map_err(|e| JsValue::from_str(&format!("Failed to convert to JS: {e}")))
}

#[wasm_bindgen]
pub fn get_replay_frames_data_json_with_progress(
    data: &[u8],
    callback: Function,
    report_every_n_frames: Option<usize>,
) -> Result<Vec<u8>, JsValue> {
    let replay = parse_replay_from_data(data)?;
    let replay_data = collect_replay_data_with_optional_progress(
        &replay,
        Some((&callback, report_every_n_frames.unwrap_or(1000))),
    )?;
    drop(replay);
    serde_json::to_vec(&replay_data)
        .map_err(|e| JsValue::from_str(&format!("Failed to serialize replay data: {e}")))
}

#[wasm_bindgen]
pub fn get_replay_bundle_json_with_progress(
    data: &[u8],
    callback: Function,
    report_every_n_frames: Option<usize>,
    include_expected_goals: Option<bool>,
) -> Result<JsValue, JsValue> {
    let replay = parse_replay_from_data(data)?;
    let (replay_data, stats_timeline) = collect_replay_bundle_with_optional_progress(
        &replay,
        Some((&callback, report_every_n_frames.unwrap_or(1000))),
        include_expected_goals.unwrap_or(false),
    )?;
    drop(replay);

    let result = Object::new();
    {
        emit_stats_timeline_progress(&callback, 0.4).map_err(|error| {
            JsValue::from_str(&format!("Failed to emit progress: {}", error.variant))
        })?;
        let replay_data_bytes = serde_json::to_vec(&replay_data)
            .map_err(|e| JsValue::from_str(&format!("Failed to serialize replay data: {e}")))?;
        Reflect::set(
            &result,
            &JsValue::from_str("rawReplayData"),
            &Uint8Array::from(replay_data_bytes.as_slice()),
        )?;
        emit_stats_timeline_progress(&callback, 0.65).map_err(|error| {
            JsValue::from_str(&format!("Failed to emit progress: {}", error.variant))
        })?;
    }
    drop(replay_data);

    {
        emit_stats_timeline_progress(&callback, 0.75).map_err(|error| {
            JsValue::from_str(&format!("Failed to emit progress: {}", error.variant))
        })?;
        let stats_timeline_bytes = serde_json::to_vec(&stats_timeline)
            .map_err(|e| JsValue::from_str(&format!("Failed to serialize stats timeline: {e}")))?;
        Reflect::set(
            &result,
            &JsValue::from_str("statsTimeline"),
            &Uint8Array::from(stats_timeline_bytes.as_slice()),
        )?;
        emit_stats_timeline_progress(&callback, 1.0).map_err(|error| {
            JsValue::from_str(&format!("Failed to emit progress: {}", error.variant))
        })?;
    }
    Ok(result.into())
}

#[wasm_bindgen]
pub fn get_replay_bundle_json_parts_with_progress(
    data: &[u8],
    callback: Function,
    report_every_n_frames: Option<usize>,
    max_frame_chunk_bytes: Option<usize>,
    include_expected_goals: Option<bool>,
) -> Result<JsValue, JsValue> {
    let replay = parse_replay_from_data(data)?;
    let (replay_data, stats_timeline) = collect_replay_bundle_with_optional_progress(
        &replay,
        Some((&callback, report_every_n_frames.unwrap_or(1000))),
        include_expected_goals.unwrap_or(false),
    )?;
    drop(replay);

    let result = Object::new();
    {
        emit_stats_timeline_progress(&callback, 0.4).map_err(|error| {
            JsValue::from_str(&format!("Failed to emit progress: {}", error.variant))
        })?;
        let replay_data_bytes = serde_json::to_vec(&replay_data)
            .map_err(|e| JsValue::from_str(&format!("Failed to serialize replay data: {e}")))?;
        Reflect::set(
            &result,
            &JsValue::from_str("rawReplayData"),
            &Uint8Array::from(replay_data_bytes.as_slice()),
        )?;
        emit_stats_timeline_progress(&callback, 0.55).map_err(|error| {
            JsValue::from_str(&format!("Failed to emit progress: {}", error.variant))
        })?;
    }
    drop(replay_data);

    let report_every_n_frames = report_every_n_frames.unwrap_or(1000);
    Reflect::set(
        &result,
        &JsValue::from_str("statsTimelineParts"),
        &stats_timeline_json_parts(
            stats_timeline,
            max_frame_chunk_bytes,
            Some((&callback, report_every_n_frames, 0.6, 0.9)),
        )?,
    )?;
    emit_stats_timeline_progress(&callback, 0.92).map_err(|error| {
        JsValue::from_str(&format!("Failed to emit progress: {}", error.variant))
    })?;

    Ok(result.into())
}

/// Get compact event-backed stats frames for each replay sample.
#[wasm_bindgen]
pub fn get_stats_timeline(
    data: &[u8],
    include_expected_goals: Option<bool>,
) -> Result<JsValue, JsValue> {
    let replay = parse_replay_from_data(data)?;

    let collector = StatsTimelineEventCollector::new();
    let collector = if include_expected_goals.unwrap_or(false) {
        collector.with_expected_goals()
    } else {
        collector
    };
    let stats_timeline = collector
        .get_replay_stats_timeline_scaffold(&replay)
        .map_err(|e| {
            JsValue::from_str(&format!("Failed to process replay stats: {}", e.variant))
        })?;
    drop(replay);

    serde_wasm_bindgen::to_value(&stats_timeline)
        .map_err(|e| JsValue::from_str(&format!("Failed to convert to JS: {e}")))
}

#[wasm_bindgen]
pub fn get_stats_timeline_json(
    data: &[u8],
    include_expected_goals: Option<bool>,
) -> Result<Vec<u8>, JsValue> {
    let replay = parse_replay_from_data(data)?;

    let collector = StatsTimelineEventCollector::new();
    let collector = if include_expected_goals.unwrap_or(false) {
        collector.with_expected_goals()
    } else {
        collector
    };
    let stats_timeline = collector
        .get_replay_stats_timeline_scaffold(&replay)
        .map_err(|e| {
            JsValue::from_str(&format!("Failed to process replay stats: {}", e.variant))
        })?;
    drop(replay);

    serde_json::to_vec(&stats_timeline)
        .map_err(|e| JsValue::from_str(&format!("Failed to serialize stats timeline: {e}")))
}

#[wasm_bindgen]
pub fn get_legacy_stats_timeline_json(data: &[u8]) -> Result<Vec<u8>, JsValue> {
    let replay = parse_replay_from_data(data)?;

    let stats_timeline = StatsCollector::new()
        .get_legacy_replay_stats_timeline(&replay)
        .map_err(|e| {
            JsValue::from_str(&format!("Failed to process replay stats: {}", e.variant))
        })?;
    drop(replay);

    serde_json::to_vec(&stats_timeline)
        .map_err(|e| JsValue::from_str(&format!("Failed to serialize stats timeline: {e}")))
}

#[wasm_bindgen]
pub fn get_stats_timeline_json_parts(
    data: &[u8],
    max_frame_chunk_bytes: Option<usize>,
    include_expected_goals: Option<bool>,
) -> Result<JsValue, JsValue> {
    let replay = parse_replay_from_data(data)?;

    let collector = StatsTimelineEventCollector::new();
    let collector = if include_expected_goals.unwrap_or(false) {
        collector.with_expected_goals()
    } else {
        collector
    };
    let stats_timeline = collector
        .get_replay_stats_timeline_scaffold(&replay)
        .map_err(|e| {
            JsValue::from_str(&format!("Failed to process replay stats: {}", e.variant))
        })?;
    drop(replay);

    stats_timeline_json_parts(stats_timeline, max_frame_chunk_bytes, None)
}

/// Validate that a replay file can be parsed
#[wasm_bindgen]
pub fn validate_replay(data: &[u8]) -> Result<JsValue, JsValue> {
    match parse_replay_from_data(data) {
        Ok(_) => json_to_js(&serde_json::json!({
            "valid": true,
            "message": "Replay is valid"
        })),
        Err(e) => json_to_js(&serde_json::json!({
            "valid": false,
            "error": e.as_string().unwrap_or_else(|| "Unknown error".to_string())
        })),
    }
    .map_err(|e| JsValue::from_str(&format!("Failed to convert to JS: {e}")))
}

/// Get basic replay information (version, etc.)
#[wasm_bindgen]
pub fn get_replay_info(data: &[u8]) -> Result<JsValue, JsValue> {
    let replay = parse_replay_from_data(data)?;

    let info = serde_json::json!({
        "header_size": replay.header_size,
        "major_version": replay.major_version,
        "minor_version": replay.minor_version,
        "net_version": replay.net_version,
        "properties_count": replay.properties.len()
    });
    drop(replay);

    json_to_js(&info).map_err(|e| JsValue::from_str(&format!("Failed to convert to JS: {e}")))
}

fn build_ndarray_collector(
    global_feature_adders: Option<Vec<String>>,
    player_feature_adders: Option<Vec<String>>,
) -> Result<NDArrayCollector<f32>, JsValue> {
    let global_feature_adders = global_feature_adders.unwrap_or_else(|| {
        DEFAULT_GLOBAL_FEATURE_ADDERS
            .iter()
            .map(|s| s.to_string())
            .collect()
    });
    let player_feature_adders = player_feature_adders.unwrap_or_else(|| {
        DEFAULT_PLAYER_FEATURE_ADDERS
            .iter()
            .map(|s| s.to_string())
            .collect()
    });

    let global_strs: Vec<&str> = global_feature_adders.iter().map(|s| s.as_str()).collect();
    let player_strs: Vec<&str> = player_feature_adders.iter().map(|s| s.as_str()).collect();

    NDArrayCollector::<f32>::from_strings(&global_strs, &player_strs)
        .map_err(|e| JsValue::from_str(&format!("Failed to build collector: {}", e.variant)))
}
