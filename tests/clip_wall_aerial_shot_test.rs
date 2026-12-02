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
fn shot_taken_from_the_wall_is_not_a_wall_aerial_shot() {
    // CaleMaCar shoots at 221.86s while still on the wall; the shot credit only
    // replicates at 223.55s, after a later takeoff and while airborne.
    let events = wall_aerial_shots(
        "assets/calemacar-dribble-flick-sequence-2026-06-22.replay",
        4420,
        4480,
    );
    assert!(
        events
            .iter()
            .all(|event| !(221.4..=223.6).contains(&event.time)),
        "{events:?}"
    );
}
