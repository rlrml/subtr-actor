//! One-timer detection on clipped real-replay segments.

mod common;

use subtr_actor::{EventPayload, OneTimerEvent, StatsTimelineEventCollector, clip_replay_around};

fn one_timers(path: &str, region_start: usize, region_end: usize) -> Vec<OneTimerEvent> {
    let replay = common::parse_replay(path);
    let clip = clip_replay_around(&replay, region_start, region_end, 150, 60).expect("clip builds");
    StatsTimelineEventCollector::new()
        .get_replay_stats_timeline_scaffold(&clip.to_replay())
        .expect("stats timeline builds")
        .events
        .events
        .into_iter()
        .filter_map(|event| match event.payload {
            EventPayload::OneTimer(event) => Some(event),
            _ => None,
        })
        .collect()
}

fn at(events: &[OneTimerEvent], time: f32) -> bool {
    events.iter().any(|event| (event.time - time).abs() < 0.05)
}

#[test]
fn shot_impulse_landing_after_the_touch_frame_is_read() {
    // The receiver's touch is reported at frame 6691 while the ball still
    // carries the pass; the shot on net shows on the next sample.
    let events = one_timers(
        "assets/recent-ranked-standard-2026-03-10-a.replay",
        6610,
        6700,
    );
    assert!(at(&events, 237.194), "{events:?}");
}

#[test]
fn incoming_pass_on_the_touch_frame_is_not_read_as_the_shot() {
    // On the touch frame (2069) the ball still has the pass's velocity, which
    // happens to point at the net; the receiver's touch sends it wide.
    let events = one_timers(
        "assets/replay-format-2016-07-21-v868-12-net-none-lan.replay",
        2025,
        2075,
    );
    assert!(!at(&events, 1422.56), "{events:?}");
}

#[test]
fn ball_run_down_from_behind_is_not_a_one_timer() {
    // The ball heads away from the receiver, who flies up behind it and hits
    // it on net at frame 1176; it was never coming to them.
    let events = one_timers(
        "assets/replay-format-2018-03-15-v868-20-net5-modern-vectors-legacy-rotation.replay",
        1100,
        1185,
    );
    assert!(!at(&events, 63.655), "{events:?}");
}
