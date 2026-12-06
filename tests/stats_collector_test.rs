mod common;

use subtr_actor::{
    ReplayProcessor, StatsCollector, StatsFrameResolution, builtin_stats_module_names,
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
