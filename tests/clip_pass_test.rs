//! Pass detection on clipped real-replay segments.

mod common;

use subtr_actor::{EventPayload, PassEvent, StatsTimelineEventCollector, clip_replay_around};

fn passes(path: &str, region_start: usize, region_end: usize) -> Vec<PassEvent> {
    let replay = common::parse_replay(path);
    let clip = clip_replay_around(&replay, region_start, region_end, 150, 60).expect("clip builds");
    StatsTimelineEventCollector::new()
        .get_replay_stats_timeline_scaffold(&clip.to_replay())
        .expect("stats timeline builds")
        .events
        .events
        .into_iter()
        .filter_map(|event| match event.payload {
            EventPayload::Pass(event) => Some(event),
            _ => None,
        })
        .collect()
}

fn starts_near(events: &[PassEvent], time: f32) -> bool {
    events
        .iter()
        .any(|event| (event.start_time - time).abs() < 0.05)
}

#[test]
fn touch_that_never_moved_the_ball_does_not_start_a_pass() {
    // The credited passer's car passes the ball at frame 2466 without changing
    // its velocity; the ball was already travelling to the receiver.
    let events = passes("assets/old-ballchasing-midfield-car.replay", 2440, 2540);
    assert!(!starts_near(&events, 145.011), "{events:?}");
}

#[test]
fn ball_hit_by_an_opponent_is_not_the_credited_passers_pass() {
    // The impulse around the touch credited at frame 5685 came from an
    // opponent; the credited passer was over 1600 uu from the ball.
    let events = passes(
        "assets/replay-format-2016-11-09-v868-14-net-none-rlcs-lan.replay",
        5670,
        5700,
    );
    assert!(!starts_near(&events, 1781.944), "{events:?}");
}
