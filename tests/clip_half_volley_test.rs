//! Half volleys belong to the first contact after the floor bounce.

mod common;

use subtr_actor::{EventPayload, HalfVolleyEvent, StatsTimelineEventCollector, clip_replay_around};

fn half_volleys(path: &str, region_start: usize, region_end: usize) -> Vec<HalfVolleyEvent> {
    let replay = common::parse_replay(path);
    let clip = clip_replay_around(&replay, region_start, region_end, 150, 60).expect("clip builds");
    StatsTimelineEventCollector::new()
        .get_replay_stats_timeline_scaffold(&clip.to_replay())
        .expect("stats timeline builds")
        .events
        .events
        .into_iter()
        .filter_map(|event| match event.payload {
            EventPayload::HalfVolley(event) => Some(event),
            _ => None,
        })
        .collect()
}

#[test]
fn save_after_a_shot_off_the_bounce_is_not_a_half_volley() {
    // A blue shot meets the ball one frame after it bounces (frame 2884); the
    // orange defender's dodge save nine frames later had been credited.
    let events = half_volleys(
        "assets/recent-ranked-standard-2026-03-10-a.replay",
        2870,
        2900,
    );
    assert!(
        events
            .iter()
            .all(|event| (event.time - 104.592).abs() > 0.05),
        "{events:?}"
    );
}

#[test]
fn striker_keeps_a_half_volley_completed_by_their_own_second_contact() {
    // The striker meets the bounce at frame 4671 before the dodge byte
    // replicates, so their continuation contact at 4673 carries the event.
    let events = half_volleys("assets/old-ballchasing-midfield-car.replay", 4660, 4680);
    assert!(
        events
            .iter()
            .any(|event| (event.time - 278.48).abs() < 0.05),
        "{events:?}"
    );
}
