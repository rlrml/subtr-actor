//! A wall-aerial shot is judged at the shooting touch, not at the frame the
//! replay's shot counter replicates (often a second or more later).

mod common;

use subtr_actor::{
    EventPayload, StatsTimelineEventCollector, WallAerialShotEvent, clip_replay_around,
};

fn wall_aerial_shots(
    path: &str,
    region_start: usize,
    region_end: usize,
) -> Vec<WallAerialShotEvent> {
    let replay = common::parse_replay(path);
    let clip = clip_replay_around(&replay, region_start, region_end, 150, 60).expect("clip builds");
    StatsTimelineEventCollector::new()
        .get_replay_stats_timeline_scaffold(&clip.to_replay())
        .expect("stats timeline builds")
        .events
        .events
        .into_iter()
        .filter_map(|event| match event.payload {
            EventPayload::WallAerialShot(event) => Some(event),
            _ => None,
        })
        .collect()
}

#[test]
fn wall_aerial_shot_is_placed_at_the_shooting_touch() {
    // VantaTV2 leaves the wall at 96.81s and shoots in the air at 98.62s; the
    // shot credit replicates at 99.12s.
    let events = wall_aerial_shots(
        "assets/wall-aerial-false-positive-2026-06-26.replay",
        1700,
        1760,
    );
    assert!(
        events.iter().any(|event| (event.time - 98.618).abs() < 0.02
            && (event.takeoff_time - 96.807).abs() < 0.02),
        "{events:?}"
    );
}

#[test]
fn near_wall_shot_after_takeoff_counts_as_a_wall_aerial_shot() {
    // CaleMaCar leaves the wall at 221.49s and shoots from x=-3878 at 221.86s.
    // The shot credit replicates at 223.55s.
    let events = wall_aerial_shots(
        "assets/calemacar-dribble-flick-sequence-2026-06-22.replay",
        4420,
        4480,
    );
    assert!(
        events
            .iter()
            .any(|event| (event.time - 221.857).abs() < 0.02
                && (event.takeoff_time - 221.493).abs() < 0.02),
        "{events:?}"
    );
}
