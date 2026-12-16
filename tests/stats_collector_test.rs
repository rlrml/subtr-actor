mod common;

use subtr_actor::{
    ReplayDataCollector, ReplayProcessor, StatsCollector, StatsFrameResolution, StatsSampleKind,
    StatsTimelineEventCollector, builtin_stats_module_names, clip_replay_around_times,
    default_stats_module_names,
};

const SMALL_STATS_FIXTURE: &str = "assets/post-eac-ranked-duel-2026-04-28-a.replay";

#[test]
fn stats_collector_serializes_selected_modules_and_aliases_by_name() {
    let replay = common::parse_replay(SMALL_STATS_FIXTURE);
    let collected = StatsCollector::with_builtin_module_names([
        "air_dribble",
        "ball_carry",
        "boost",
        "movement",
    ])
    .expect("builtin module selection should be valid")
    .get_stats(&replay)
    .expect("stats collection should succeed");

    let value = serde_json::to_value(&collected).expect("stats should serialize to json");
    let modules = value
        .get("modules")
        .and_then(|value| value.as_object())
        .expect("modules should serialize as an object");

    assert!(modules.contains_key("air_dribble"));
    assert!(modules.contains_key("ball_carry"));
    assert!(modules.contains_key("boost"));
    assert!(modules.contains_key("movement"));
    assert!(!modules.contains_key("core"));
}

fn canonicalize_json(value: serde_json::Value) -> serde_json::Value {
    match value {
        serde_json::Value::Array(items) => {
            let mut items: Vec<_> = items.into_iter().map(canonicalize_json).collect();
            items.sort_by_cached_key(|item| item.to_string());
            serde_json::Value::Array(items)
        }
        serde_json::Value::Object(map) => serde_json::Value::Object(
            map.into_iter()
                .map(|(key, value)| (key, canonicalize_json(value)))
                .collect(),
        ),
        other => other,
    }
}

#[test]
fn get_stats_final_only_projection_matches_per_frame_projection() {
    let modules = [
        "ball_half",
        "ball_third",
        "boost",
        "movement",
        "positioning",
        "rotation",
        "territorial_pressure",
        "touch",
    ];
    let replay = common::parse_replay(SMALL_STATS_FIXTURE);

    let final_only = StatsCollector::with_builtin_module_names(modules)
        .expect("builtin module selection should be valid")
        .get_stats(&replay)
        .expect("stats collection should succeed");

    let mut per_frame_collector = StatsCollector::with_builtin_module_names(modules)
        .expect("builtin module selection should be valid");
    ReplayProcessor::new(&replay)
        .expect("processor should build")
        .process(&mut per_frame_collector)
        .expect("replay should process");
    let per_frame = per_frame_collector
        .into_stats()
        .expect("stats collection should succeed");

    assert_eq!(
        canonicalize_json(serde_json::to_value(&final_only).unwrap()),
        canonicalize_json(serde_json::to_value(&per_frame).unwrap()),
    );
}

#[test]
#[ignore = "broad all-module aggregate replay pass is slow; selected-module replay coverage runs in CI"]
fn stats_collector_processes_all_default_modules() {
    let replay = common::parse_replay(SMALL_STATS_FIXTURE);
    let collected = StatsCollector::new()
        .get_stats(&replay)
        .expect("stats collection should succeed");

    let value = serde_json::to_value(&collected).expect("stats should serialize to json");
    let modules = value
        .get("modules")
        .and_then(|value| value.as_object())
        .expect("modules should serialize as an object");

    assert_eq!(modules.len(), default_stats_module_names().len());
    for module_name in default_stats_module_names() {
        assert!(
            modules.contains_key(*module_name),
            "expected serialized modules to include {module_name}"
        );
    }
}

#[test]
fn expected_goals_is_available_but_not_a_default_stats_module() {
    assert!(builtin_stats_module_names().contains(&"expected_goals"));
    assert!(!default_stats_module_names().contains(&"expected_goals"));

    let replay = common::parse_replay(SMALL_STATS_FIXTURE);
    let collected = StatsCollector::with_builtin_module_names(["expected_goals"])
        .expect("expected goals should remain selectable")
        .get_stats(&replay)
        .expect("opt-in expected-goals collection should succeed");
    let value = serde_json::to_value(collected).expect("stats should serialize");
    let modules = value["modules"]
        .as_object()
        .expect("modules should be an object");
    assert_eq!(modules.len(), 1);
    assert!(modules.contains_key("expected_goals"));
}

#[test]
#[ignore = "captured-frame transform test covers the frame capture path in default CI"]
fn stats_collector_captures_module_keyed_snapshot_frames() {
    let replay = common::parse_replay(SMALL_STATS_FIXTURE);
    let snapshot = StatsCollector::with_builtin_module_names(["boost", "movement"])
        .expect("builtin module selection should be valid")
        .with_frame_resolution(StatsFrameResolution::TimeStep { seconds: 1.0 })
        .get_snapshot_data(&replay)
        .expect("snapshot collection should succeed");

    assert!(
        !snapshot.frames.is_empty(),
        "expected snapshot frames to be captured"
    );
    let final_frame = snapshot
        .frames
        .last()
        .expect("expected a final snapshot frame");
    assert!(final_frame.modules.contains_key("boost"));
    assert!(final_frame.modules.contains_key("movement"));
    assert!(!final_frame.modules.contains_key("core"));
}

#[test]
#[allow(clippy::result_large_err)]
fn stats_collector_transforms_captured_frame_modules() {
    let replay = common::parse_replay(SMALL_STATS_FIXTURE);
    let transformed = StatsCollector::with_builtin_module_names(["boost", "movement"])
        .expect("builtin module selection should be valid")
        .with_frame_resolution(StatsFrameResolution::TimeStep { seconds: 1.0 })
        .with_module_transform(|modules| {
            let mut names = modules
                .into_iter()
                .map(|(name, _)| name)
                .collect::<Vec<_>>();
            names.sort();
            Ok(names)
        })
        .capture_frames()
        .get_captured_data(&replay)
        .expect("transformed frame capture should succeed");

    assert!(
        !transformed.frames.is_empty(),
        "expected transformed frames to be captured"
    );
    let final_frame = transformed
        .frames
        .last()
        .expect("expected a final transformed frame");
    assert_eq!(
        final_frame.modules,
        vec!["boost".to_owned(), "movement".to_owned()]
    );
}

/// Rebuilds snapshot frames from `get_sampled_data` and checks they, the rest
/// of the captured data, and the end-of-replay summary serialize identically to
/// `get_snapshot_data` and `StatsTimelineEventCollector`.
#[test]
#[allow(clippy::result_large_err)]
fn get_sampled_data_matches_snapshot_frames_and_event_timeline() {
    let replay = common::parse_replay(SMALL_STATS_FIXTURE);
    let resolution = StatsFrameResolution::TimeStep { seconds: 1.0 };
    let expected = StatsCollector::new()
        .with_frame_resolution(resolution)
        .get_snapshot_data(&replay)
        .expect("snapshot collection should succeed");
    let timeline = StatsTimelineEventCollector::new()
        .get_replay_stats_timeline_scaffold(&replay)
        .expect("event timeline collection should succeed");

    let mut frames = Vec::new();
    let mut final_samples = 0;
    let data = StatsCollector::new()
        .with_frame_resolution(resolution)
        .get_sampled_data(&replay, |sample| {
            let frame = sample.snapshot_frame()?;
            match sample.kind {
                StatsSampleKind::Frame => frames.push(frame),
                StatsSampleKind::FinalAppended => {
                    final_samples += 1;
                    frames.push(frame);
                }
                StatsSampleKind::FinalReplacesPrevious => {
                    final_samples += 1;
                    *frames.last_mut().expect("a previous sample") = frame;
                }
            }
            // The typed projection is what the module JSON is built from.
            let boost = sample.projection()?.boost.player_stats();
            assert_eq!(
                boost.len(),
                sample
                    .module_json("boost")?
                    .and_then(|value| value["player_stats"].as_array().map(Vec::len))
                    .unwrap_or_default(),
            );
            Ok(())
        })
        .expect("sample callback run should succeed");

    assert_eq!(final_samples, 1, "expected exactly one final sample");

    fn json<T: serde::Serialize>(value: &T) -> String {
        serde_json::to_string(value).expect("value should serialize")
    }
    assert!(!timeline.events.events.is_empty());
    assert_eq!(json(&data.events), json(&timeline.events));
    assert!(data.summary.activity_summary.live_play_seconds > 0.0);
    assert_eq!(
        json(&data.summary.activity_summary),
        json(&timeline.activity_summary)
    );
    assert_eq!(
        json(&data.summary.positioning_summary),
        json(&timeline.positioning_summary)
    );
    assert!(!timeline.accumulation_tracks.is_empty());
    assert_eq!(
        json(&data.summary.accumulation_tracks),
        json(&timeline.accumulation_tracks)
    );
    // Typed final state is readable directly on `SampledStatsData`.
    assert!(
        !data
            .projection()
            .expect("final projection should exist")
            .boost
            .player_stats()
            .is_empty()
    );
    assert_eq!(data.module_names(), default_stats_module_names());

    let data = data
        .into_captured_data(frames)
        .expect("captured data conversion should succeed");
    assert_eq!(json(&data), json(&expected));
}

/// Under `EveryFrame`, the final frame is always emitted first as `Frame` and
/// then replaced after `finish` with `FinalReplacesPrevious`.
#[test]
#[allow(clippy::result_large_err)]
fn get_sampled_data_every_frame_replaces_previous_on_finish() {
    let replay = common::parse_replay(SMALL_STATS_FIXTURE);
    let clip = clip_replay_around_times(&replay, 10.0, 14.0, 30, 120)
        .expect("clip should build")
        .to_replay();
    let expected = StatsCollector::only_modules(["boost", "movement", "touch"])
        .with_frame_resolution(StatsFrameResolution::EveryFrame)
        .get_snapshot_data(&clip)
        .expect("snapshot collection should succeed");

    let mut frames = Vec::new();
    let mut replaced_count = 0usize;
    let data = StatsCollector::only_modules(["boost", "movement", "touch"])
        .with_frame_resolution(StatsFrameResolution::EveryFrame)
        .get_sampled_data(&clip, |sample| {
            let frame = sample.snapshot_frame()?;
            match sample.kind {
                StatsSampleKind::Frame | StatsSampleKind::FinalAppended => frames.push(frame),
                StatsSampleKind::FinalReplacesPrevious => {
                    replaced_count += 1;
                    *frames.last_mut().expect("previous sample should exist") = frame;
                }
            }
            Ok(())
        })
        .expect("every-frame sample callback run should succeed");

    assert_eq!(
        replaced_count, 1,
        "EveryFrame must replace the final frame after finish()"
    );
    assert_eq!(data.module_names(), &["boost", "movement", "touch"]);
    let captured = data
        .into_captured_data(frames)
        .expect("captured data conversion should succeed");
    assert_eq!(
        serde_json::to_string(&captured).unwrap(),
        serde_json::to_string(&expected).unwrap(),
    );
}

/// `StatsSampleCollector` implements `Collector`, so it can share a single
/// `ReplayProcessor::process_all` pass with other collectors.
#[test]
#[allow(clippy::result_large_err)]
fn stats_sample_collector_composes_with_process_all() {
    let replay = common::parse_replay(SMALL_STATS_FIXTURE);
    let clip = clip_replay_around_times(&replay, 10.0, 14.0, 30, 120)
        .expect("clip should build")
        .to_replay();

    let mut sampled_frames = Vec::new();
    let mut replay_data = ReplayDataCollector::new();
    let mut sample_collector = StatsCollector::only_modules(["boost", "movement"])
        .with_frame_resolution(StatsFrameResolution::TimeStep { seconds: 0.5 })
        .into_sample_collector(|sample| {
            let entry = (
                sample.frame.frame_number,
                sample.projection()?.boost.player_stats().len(),
            );
            if sample.kind == StatsSampleKind::FinalReplacesPrevious {
                sampled_frames.pop();
            }
            sampled_frames.push(entry);
            Ok(())
        });

    let mut processor = ReplayProcessor::new(&clip).expect("processor should build");
    processor
        .process_all(&mut [&mut replay_data, &mut sample_collector])
        .expect("shared replay pass should succeed");

    let replay_data = replay_data
        .into_replay_data(processor)
        .expect("replay data should build");
    let sampled = sample_collector
        .into_sampled_data()
        .expect("sampled data should build");

    assert!(!sampled_frames.is_empty());
    assert!(replay_data.frame_data.frame_count() >= sampled_frames.len());
    assert_eq!(sampled.module_names(), &["boost", "movement"]);
    let modules = sampled.modules_json().expect("modules JSON should build");
    assert_eq!(modules.len(), 2);
    assert!(modules.contains_key("boost"));
    assert!(modules.contains_key("movement"));
}

#[test]
fn pruned_module_subsets_match_full_collection_for_final_and_snapshot_output() {
    let replay = common::parse_replay(SMALL_STATS_FIXTURE);
    let clip = clip_replay_around_times(&replay, 10.0, 20.0, 30, 120)
        .expect("clip should build")
        .to_replay();
    let resolution = StatsFrameResolution::TimeStep { seconds: 1.0 };

    let full_stats = serde_json::to_value(
        StatsCollector::new()
            .get_stats(&clip)
            .expect("full stats should succeed"),
    )
    .expect("full stats should serialize");
    let full_modules = full_stats["modules"]
        .as_object()
        .expect("full modules should be an object");

    let full_snapshots = StatsCollector::new()
        .with_frame_resolution(resolution)
        .get_snapshot_data(&clip)
        .expect("full snapshot should succeed");

    let subsets: &[&[&str]] = &[
        &["boost", "movement"],
        &["possession"],
        &["whiff"],
        &["ball_carry"],
        &["air_dribble"],
        &["flip_reset"],
        &["dodge_reset"],
        &["core"],
        &["touch"],
        &["positioning", "rotation"],
        &["bump", "demo"],
        &["territorial_pressure"],
        &["powerslide"],
        &["speed_flip", "half_flip", "wavedash"],
        &["dodge"],
        &["aerial_goal"],
    ];

    for subset in subsets {
        let pruned_stats = serde_json::to_value(
            StatsCollector::only_modules(*subset)
                .get_stats(&clip)
                .unwrap_or_else(|err| panic!("pruned get_stats({subset:?}) failed: {err:?}")),
        )
        .expect("pruned stats should serialize");
        let pruned_modules = pruned_stats["modules"]
            .as_object()
            .expect("pruned modules should be an object");
        assert_eq!(pruned_modules.len(), subset.len());
        for &module_name in *subset {
            assert_eq!(
                canonicalize_json(pruned_modules[module_name].clone()),
                canonicalize_json(full_modules[module_name].clone()),
                "pruned get_stats mismatch for module '{module_name}' in subset {subset:?}"
            );
        }

        let pruned_snapshots = StatsCollector::only_modules(*subset)
            .with_frame_resolution(resolution)
            .get_snapshot_data(&clip)
            .unwrap_or_else(|err| panic!("pruned get_snapshot_data({subset:?}) failed: {err:?}"));
        assert_eq!(
            pruned_snapshots.frames.len(),
            full_snapshots.frames.len(),
            "frame count mismatch for subset {subset:?}"
        );
        for (frame_idx, (pruned_frame, full_frame)) in pruned_snapshots
            .frames
            .iter()
            .zip(full_snapshots.frames.iter())
            .enumerate()
        {
            assert_eq!(pruned_frame.frame_number, full_frame.frame_number);
            for (module_name, pruned_value) in &pruned_frame.modules {
                let full_value = full_frame.modules.get(module_name).unwrap_or_else(|| {
                    panic!(
                        "full snapshot missing module '{module_name}' present in subset {subset:?}"
                    )
                });
                assert_eq!(
                    canonicalize_json(pruned_value.clone()),
                    canonicalize_json(full_value.clone()),
                    "snapshot mismatch for module '{module_name}' at frame {frame_idx} in subset {subset:?}"
                );
            }
        }
    }
}
