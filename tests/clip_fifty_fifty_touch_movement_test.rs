//! Ball travel credited to a fifty-fifty winner's touch spans the contest.

mod common;

use subtr_actor::{EventPayload, EventTiming, StatsTimelineEventCollector, clip_replay_around};

#[test]
fn fifty_fifty_winner_touch_movement_spans_the_contest() {
    // Fifty-fifty from 1678 to 1687, won by the touch at 1678.
    let replay = common::parse_replay("assets/air-dribble-goal-mouth-2026-05-24.replay");
    let clip = clip_replay_around(&replay, 1678, 1687, 90, 30).expect("clip builds");
    let touch_frame = clip.provenance.clip_index_of(1678).expect("touch in clip");
    let resolve_frame = clip
        .provenance
        .clip_index_of(1687)
        .expect("resolve in clip");
    let events = StatsTimelineEventCollector::new()
        .get_replay_stats_timeline_scaffold(&clip.to_replay())
        .expect("stats timeline builds")
        .events
        .events;
    let touch = events
        .iter()
        .find(|event| matches!(&event.payload, EventPayload::Touch(touch) if touch.frame == touch_frame))
        .expect("winner's touch present");
    let EventPayload::Touch(payload) = &touch.payload else {
        unreachable!()
    };
    let movement = payload.ball_movement.as_ref().expect("movement credited");
    assert_eq!(movement.end_frame, resolve_frame, "{movement:?}");
    assert_eq!(movement.start_frame, touch_frame, "{movement:?}");
    assert!(movement.duration > 0.0, "{movement:?}");
    assert!(
        matches!(touch.meta.timing, EventTiming::Span { start_frame, end_frame, .. } if end_frame > start_frame),
        "{:?}",
        touch.meta.timing
    );
}
