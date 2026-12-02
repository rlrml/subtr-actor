//! A wide touch the game credits as the toucher's own shot is not a center.

mod common;

use subtr_actor::{CenterEvent, EventPayload, StatsTimelineEventCollector, clip_replay_around};

fn centers(path: &str, region_start: usize, region_end: usize) -> Vec<CenterEvent> {
    let replay = common::parse_replay(path);
    let clip =
        clip_replay_around(&replay, region_start, region_end, 150, 150).expect("clip builds");
    StatsTimelineEventCollector::new()
        .get_replay_stats_timeline_scaffold(&clip.to_replay())
        .expect("stats timeline builds")
        .events
        .events
        .into_iter()
        .filter_map(|event| match event.payload {
            EventPayload::Center(event) => Some(event),
            _ => None,
        })
        .collect()
}

#[test]
fn shot_credited_after_the_ball_reaches_the_middle_is_not_a_center() {
    // The touch at 201.16 s drives the ball from the wing at the far post; the
    // ball crosses into the middle 0.3 s later, but the game credits the
    // toucher with a shot only 1.48 s after the touch.
    let events = centers("assets/post-eac-private-2026-04-28.replay", 4805, 4860);
    assert!(
        events
            .iter()
            .all(|event| (event.start_time - 201.16).abs() > 0.05),
        "{events:?}"
    );
}
