//! Touch ball-movement credit stays within its own live-play stretch, and a
//! replay kickoff contact sampled before the ball-hit flag is still a touch.

mod common;

use subtr_actor::{
    EventPayload, StatsTimelineEventCollector, TouchClassificationEvent, clip_replay_around,
};

// The goal at source frame 10660 follows a touch at 10640. After the next
// kickoff countdown both takers reach the ball at 10926 and 10927, while the
// replicated ball-hit flag stays clear until 10986.
const GOAL_TOUCH_FRAME: usize = 10640;
const GOAL_FRAME: usize = 10660;
const KICKOFF_TOUCH_FRAMES: [usize; 2] = [10926, 10927];

#[test]
fn touch_credit_closes_at_goal_and_kickoff_contacts_are_touches() {
    let replay = common::parse_replay("assets/rocket-sense-019f05c8-goal-5-flip-reset.replay");
    let clip = clip_replay_around(&replay, GOAL_TOUCH_FRAME, 10990, 30, 30).expect("clip builds");
    let frame = |source| {
        clip.provenance
            .clip_index_of(source)
            .expect("frame in clip")
    };
    let touches: Vec<TouchClassificationEvent> = StatsTimelineEventCollector::new()
        .get_replay_stats_timeline_scaffold(&clip.to_replay())
        .expect("stats timeline builds")
        .events
        .events
        .into_iter()
        .filter_map(|event| match event.payload {
            EventPayload::Touch(touch) => Some(touch),
            _ => None,
        })
        .collect();

    let goal_touch = touches
        .iter()
        .find(|touch| touch.frame == frame(GOAL_TOUCH_FRAME))
        .expect("goal touch present");
    let movement = goal_touch
        .ball_movement
        .as_ref()
        .expect("movement credited");
    assert!(movement.end_frame <= frame(GOAL_FRAME), "{movement:?}");

    for source in KICKOFF_TOUCH_FRAMES {
        assert!(
            touches.iter().any(|touch| touch.frame == frame(source)),
            "kickoff touch at source frame {source}: {:?}",
            touches.iter().map(|touch| touch.frame).collect::<Vec<_>>()
        );
    }
    for touch in &touches {
        if let Some(movement) = &touch.ball_movement {
            assert!(
                (movement.start_time - touch.time).abs() <= 0.5,
                "touch at {} credited from {}",
                touch.time,
                movement.start_time
            );
        }
    }
}
