//! A jump that pops the ball off the roof, followed by a dodge that misses
//! it, is not a flick: the ball gains no impulse from the dodge contact.

mod common;

use subtr_actor::{EventPayload, FlickEvent, StatsTimelineEventCollector, clip_replay_around};

fn flicks(path: &str, region_start: usize, region_end: usize) -> Vec<FlickEvent> {
    let replay = common::parse_replay(path);
    let clip = clip_replay_around(&replay, region_start, region_end, 150, 60).expect("clip builds");
    StatsTimelineEventCollector::new()
        .get_replay_stats_timeline_scaffold(&clip.to_replay())
        .expect("stats timeline builds")
        .events
        .events
        .into_iter()
        .filter_map(|event| match event.payload {
            EventPayload::Flick(event) => Some(event),
            _ => None,
        })
        .collect()
}

#[test]
fn jump_pop_then_missed_dodge_is_not_a_flick() {
    // colonelpanic8 jumps with the ball on the roof (touch at frame 635) and
    // dodges at frame 640; the ball's velocity is unchanged through the dodge.
    // The same happens at frames 1032/1039.
    for (region_start, region_end, dodge_time) in [(625, 650, 25.319), (1022, 1050, 38.732)] {
        let events = flicks(
            "assets/reverse-flick-vs-backflip-2026-06-26.replay",
            region_start,
            region_end,
        );
        assert!(
            events
                .iter()
                .all(|event| (event.dodge_time - dodge_time).abs() > 0.05),
            "{events:?}"
        );
    }
}

#[test]
fn flick_of_the_same_drill_is_still_detected() {
    // The flick at frame 433: the dodge launches the ball off the car.
    let events = flicks(
        "assets/reverse-flick-vs-backflip-2026-06-26.replay",
        420,
        450,
    );
    assert_eq!(events.len(), 1, "{events:?}");
}
