//! Pinches need the ball squeezed into a surface, not just a fast exit.

mod common;

use subtr_actor::{
    EventPayload, PinchEvent, PinchSurface, StatsTimelineEventCollector, clip_replay_around,
};

fn pinches(path: &str, region_start: usize, region_end: usize) -> Vec<PinchEvent> {
    let replay = common::parse_replay(path);
    let clip = clip_replay_around(&replay, region_start, region_end, 150, 60).expect("clip builds");
    StatsTimelineEventCollector::new()
        .get_replay_stats_timeline_scaffold(&clip.to_replay())
        .expect("stats timeline builds")
        .events
        .events
        .into_iter()
        .filter_map(|event| match event.payload {
            EventPayload::Pinch(event) => Some(event),
            _ => None,
        })
        .collect()
}

#[test]
fn dodging_down_onto_a_rolling_ball_is_a_floor_pinch() {
    // The car rides alongside the rolling ball and dodges onto it, driving it
    // into the floor; it leaves at ~4970 uu/s from ~1890.
    let events = pinches("assets/ground-pinch-2026-12-03.replay", 6690, 6720);
    assert_eq!(events.len(), 1, "{events:?}");
    let event = &events[0];
    assert!((event.time - 285.81).abs() < 0.05, "{event:?}");
    assert_eq!(event.surface, PinchSurface::Floor);
    assert!(event.ball_speed > 4800.0, "{event:?}");
}

#[test]
fn three_car_kickoff_is_not_a_pinch() {
    // The kickoff ball leaves at ~5170 uu/s, squeezed between opposing cars.
    let events = pinches(
        "assets/replay-format-2026-03-03-v868-32-net11-dodge-refresh-counter.replay",
        1020,
        1050,
    );
    assert!(events.is_empty(), "{events:?}");
}
