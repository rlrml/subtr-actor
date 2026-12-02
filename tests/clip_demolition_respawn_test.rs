//! A demolished player stops counting as demolished once they respawn, even
//! though the attacker's car keeps replicating the demolition for longer.

mod common;

use subtr_actor::{
    ActivityState, EventPayload, StatsTimelineEventCollector, clip_replay_around_times,
};

#[test]
fn demolished_span_ends_at_respawn() {
    let replay = common::parse_replay("assets/calemacar-dribble-flick-sequence-2026-06-22.replay");
    let clip = clip_replay_around_times(&replay, 31.0, 37.0, 150, 150).expect("clip builds");
    let events = StatsTimelineEventCollector::new()
        .get_replay_stats_timeline_scaffold(&clip.to_replay())
        .expect("stats timeline builds")
        .events
        .events;
    let demolition_times: Vec<f32> = events
        .iter()
        .filter_map(|event| match &event.payload {
            EventPayload::Demolition(demo) => Some(demo.time),
            _ => None,
        })
        .collect();
    let demolished: Vec<_> = events
        .iter()
        .filter_map(|event| match &event.payload {
            EventPayload::PlayerActivity(span) if span.state == ActivityState::Demolished => {
                Some(span.clone())
            }
            _ => None,
        })
        .collect();
    assert_eq!(demolition_times.len(), 1, "{demolition_times:?}");
    assert_eq!(demolished.len(), 1, "{demolished:?}");
    let span = &demolished[0];
    assert!((span.time - demolition_times[0]).abs() < 0.1, "{span:?}");
    // Rocket League respawns a demolished car after three seconds.
    assert!((span.end_time - span.time - 3.0).abs() < 0.1, "{span:?}");
    assert!(
        events.iter().any(|event| matches!(
            &event.payload,
            EventPayload::PlayerActivity(next)
                if next.player == span.player
                    && next.state == ActivityState::Tracked
                    && (next.time - span.end_time).abs() < 0.05
        )),
        "the respawned player should be tracked again from the respawn"
    );
}
