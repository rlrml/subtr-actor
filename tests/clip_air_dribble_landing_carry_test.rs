//! The car lands out of an air dribble with the ball on its roof and carries it
//! into a flick. Midway through, the ball slides past the car's footprint for
//! a few frames; that wobble must not split the carry into two pieces that are
//! each too short to count.

mod common;

use subtr_actor::{EventPayload, StatsTimelineEventCollector, clip_replay_around_times};

const REPLAY: &str = "assets/air-dribble-landing-carry-flick-2026-12-02.replay";
const AIR_DRIBBLE_END_TIME: f32 = 345.14;
const FLICK_TIME: f32 = 346.98;

#[test]
fn clip_counts_carry_after_landing_out_of_an_air_dribble() {
    let replay = common::parse_replay(REPLAY);
    let clip = clip_replay_around_times(&replay, 340.0, 348.0, 90, 60).expect("clip should build");
    let timeline = StatsTimelineEventCollector::new()
        .get_replay_stats_timeline_scaffold(&clip.to_replay())
        .expect("failed to collect stats timeline for landing carry clip");

    let carries: Vec<(f32, f32)> = timeline
        .events
        .events
        .iter()
        .filter(|event| event.meta.stream == "ball_carry")
        .filter(|event| {
            common::mechanic_event_player_name_in_meta(&timeline.replay_meta, event)
                == Some("ShortLemur277")
        })
        .map(common::mechanic_event_time_span)
        .collect();
    assert!(
        carries
            .iter()
            .any(|&(start, end)| start > AIR_DRIBBLE_END_TIME
                && start < 345.8
                && (end - FLICK_TIME).abs() < 0.1),
        "{carries:?}"
    );
    assert!(
        timeline
            .events
            .events
            .iter()
            .any(|event| matches!(event.payload, EventPayload::BallCarry(_))
                && event.meta.stream == "air_dribble"),
        "expected the preceding air dribble to stay detected"
    );
}
