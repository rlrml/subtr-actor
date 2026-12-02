//! A replay publishes `bBallHasBeenHit` only once it is true, so the opening
//! kickoff carries no value until the first touch. Live play must still begin
//! at that touch, as on every later kickoff and in live capture.

mod common;

use subtr_actor::{
    EventPayload, ProcessorView, ReplayProcessor, StatsTimelineEventCollector, SubtrActorResult,
    TimeAdvance, clip_replay_around_times,
};

const REPLAY: &str = "assets/calemacar-dribble-flick-sequence-2026-06-22.replay";
const GO_TIME: f32 = 14.285;
const FIRST_TOUCH_TIME: f32 = 16.287;

#[test]
#[allow(clippy::result_large_err)]
fn opening_ball_is_unhit_only_once_the_match_starts_and_until_it_moves() {
    let replay = common::parse_replay(REPLAY);
    let mut processor = ReplayProcessor::new(&replay).expect("processor builds");
    let mut samples = Vec::new();
    let mut handler = |view: &dyn ProcessorView, _: &boxcars::Frame, _: usize, time: f32| {
        if time < FIRST_TOUCH_TIME + 1.0 {
            samples.push((time, view.get_ball_has_been_hit().ok()));
        }
        SubtrActorResult::Ok(TimeAdvance::NextFrame)
    };
    processor.process(&mut handler).expect("replay processes");

    // Frame 0 is the pre-match wait, before the game event publishes play.
    assert_eq!(samples[0].1, None, "{:?}", &samples[..3]);
    for (time, hit) in &samples[1..] {
        let expected = if *time < FIRST_TOUCH_TIME - 0.01 {
            Some(false)
        } else {
            Some(true)
        };
        assert_eq!(*hit, expected, "at {time}");
    }
}

#[test]
fn opening_live_play_starts_at_the_first_touch() {
    let replay = common::parse_replay(REPLAY);
    let clip = clip_replay_around_times(&replay, 10.0, 20.0, 150, 30).expect("clip builds");
    let events = StatsTimelineEventCollector::new()
        .get_replay_stats_timeline_scaffold(&clip.to_replay())
        .expect("stats timeline builds")
        .events
        .events;

    let kickoff = events
        .iter()
        .find_map(|event| match &event.payload {
            EventPayload::Kickoff(kickoff) => Some(kickoff.clone()),
            _ => None,
        })
        .expect("opening kickoff");
    assert!(
        (kickoff.movement_start_time - GO_TIME).abs() < 0.01,
        "{kickoff:?}"
    );
    assert!(
        kickoff
            .first_touch_time
            .is_some_and(|time| (time - FIRST_TOUCH_TIME).abs() < 0.01),
        "{kickoff:?}"
    );

    let first_field_half = events
        .iter()
        .filter_map(|event| match &event.payload {
            EventPayload::FieldHalf(span) => Some(span.time),
            _ => None,
        })
        .min_by(f32::total_cmp)
        .expect("field-half spans");
    assert!(
        (first_field_half - FIRST_TOUCH_TIME).abs() < 0.05,
        "positioning began at {first_field_half}"
    );
    assert!(
        !events.iter().any(|event| matches!(
            &event.payload,
            EventPayload::BeatenToBall(beaten) if beaten.time < FIRST_TOUCH_TIME + 0.05
        )),
        "the kickoff touch is not a live-play race to the ball"
    );
}

#[test]
#[allow(clippy::result_large_err)]
fn dropshot_opening_ball_remains_unhit_during_its_vertical_launch() {
    let replay = common::parse_replay(
        "assets/replay-format-2026-06-19-v868-32-net11-dropshot-breakout.replay",
    );
    let mut processor = ReplayProcessor::new(&replay).unwrap();
    let mut airborne_samples = 0;
    processor
        .process(
            &mut |view: &dyn ProcessorView, _: &boxcars::Frame, _: usize, time: f32| {
                if (16.5..17.5).contains(&time) {
                    assert!(view.get_normalized_ball_rigid_body()?.location.z > 300.0);
                    assert!(!view.get_ball_has_been_hit()?);
                    airborne_samples += 1;
                }
                Ok(TimeAdvance::NextFrame)
            },
        )
        .unwrap();
    assert!(airborne_samples > 0);
}
