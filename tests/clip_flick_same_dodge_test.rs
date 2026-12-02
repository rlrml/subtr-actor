//! One dodge yields one flick even when a touch before the dodge byte
//! replicates synthesizes an earlier start for it.

mod common;

use subtr_actor::{EventPayload, FlickEvent, StatsTimelineEventCollector, clip_replay_around};

#[test]
fn jump_contact_and_dodge_contact_of_one_dodge_are_one_flick() {
    // The player touches the ball during the jump (frame 12843) and again
    // after the dodge byte turns on (12850, touch 12851); both touches resolved
    // as flicks, 0.28 s apart.
    let replay =
        common::parse_replay("assets/ballchasing-d0a7cdd4-5c9d-42b2-81aa-24ef85da3f8a.replay");
    let clip = clip_replay_around(&replay, 12820, 12870, 150, 60).expect("clip builds");
    let timeline = StatsTimelineEventCollector::new()
        .get_replay_stats_timeline_scaffold(&clip.to_replay())
        .expect("stats timeline builds");
    let flicks: Vec<&FlickEvent> =
        common::event_payloads_by_stream(&timeline, "flick", |payload| match payload {
            EventPayload::Flick(event) => Some(event),
            _ => None,
        });
    let near = flicks
        .iter()
        .filter(|flick| (492.6..493.1).contains(&flick.dodge_time))
        .count();
    assert_eq!(near, 1, "{flicks:#?}");
}
