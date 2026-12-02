//! Backboard bounces are not credited when another player's contact turns the ball.

mod common;

use subtr_actor::{
    BackboardBounceEvent, EventPayload, StatsTimelineEventCollector, clip_replay_around,
};

fn backboards(path: &str, region_start: usize, region_end: usize) -> Vec<BackboardBounceEvent> {
    let replay = common::parse_replay(path);
    let clip = clip_replay_around(&replay, region_start, region_end, 150, 60).expect("clip builds");
    StatsTimelineEventCollector::new()
        .get_replay_stats_timeline_scaffold(&clip.to_replay())
        .expect("stats timeline builds")
        .events
        .events
        .into_iter()
        .filter_map(|event| match event.payload {
            EventPayload::Backboard(event) => Some(event),
            _ => None,
        })
        .collect()
}

#[test]
fn defender_touch_near_the_backboard_is_not_the_attackers_backboard() {
    // A defender meets the ball in their goal mouth at frame 492; the reversal
    // had been credited to the attacker as a backboard bounce.
    let events = backboards("assets/post-eac-private-2026-04-28.replay", 480, 500);
    assert!(
        events
            .iter()
            .all(|event| (event.time - 44.397).abs() > 0.05),
        "{events:?}"
    );
}
