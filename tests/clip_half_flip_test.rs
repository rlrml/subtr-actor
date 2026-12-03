//! Clip-backed half-flip recall regression.
//!
//! This replay has a late freeplay-style sequence with repeated half flips
//! that used to be mostly missed. The clip keeps the test fast while still
//! exercising the real replay pipeline and event collector.

mod common;

use subtr_actor::{
    EventPayload, GameplayPhase, HalfFlipEvent, ReplayStatsTimelineScaffold,
    StatsTimelineCollector, StatsTimelineEventCollector, clip_replay_around_times,
};

const HALF_FLIP_RECALL_REPLAY: &str = "assets/half-flip-recall-drill-2026-06-20.replay";
const HALF_FLIP_KICKOFF_REPLAY: &str = "assets/half-flip-kickoff-2026-12-03.replay";

fn half_flip_events(timeline: &ReplayStatsTimelineScaffold) -> Vec<&HalfFlipEvent> {
    timeline
        .events
        .events
        .iter()
        .filter_map(|event| match &event.payload {
            EventPayload::HalfFlip(event) => Some(event),
            _ => None,
        })
        .collect()
}

#[test]
fn clip_late_half_flip_drill_detects_substantial_recall() {
    let replay = common::parse_replay(HALF_FLIP_RECALL_REPLAY);

    // The attached replay ends with a repeated half-flip drill. This window
    // covers the dense cluster around 265s-283s without scanning the whole
    // replay.
    let clip = clip_replay_around_times(&replay, 265.0, 283.5, 120, 90)
        .expect("half-flip drill clip should build");
    let timeline = StatsTimelineEventCollector::new()
        .get_replay_stats_timeline_scaffold(&clip.to_replay())
        .expect("stats timeline should build from the half-flip drill clip");

    let events = half_flip_events(&timeline);
    let event_summary = events
        .iter()
        .map(|event| {
            format!(
                "t={:.3}s frame={} speed={:.1} z={:.1} rev={:.3} vert={:.3} conf={:.3}",
                event.time,
                event.frame,
                event.start_speed,
                event.start_position[2],
                event.best_forward_reversal,
                event.max_forward_vertical,
                event.confidence
            )
        })
        .collect::<Vec<_>>()
        .join(", ");

    assert!(
        events.len() >= 7,
        "expected substantial half-flip recall in the late drill clip; \
         found {} events: [{}]",
        events.len(),
        event_summary
    );
    assert!(
        events.iter().any(|event| event.start_speed < 600.0),
        "the regression clip should include slow/reorienting half flips; \
         found: [{event_summary}]"
    );
    assert!(
        events.iter().any(|event| event.start_position[2] > 70.0),
        "the regression clip should include low-air half flips, not only fully grounded starts; \
         found: [{event_summary}]"
    );
}

#[test]
fn clip_kickoff_half_flip_detected_before_first_touch() {
    let replay = common::parse_replay(HALF_FLIP_KICKOFF_REPLAY);

    // On the last kickoff (countdown ends at ~330.44s), ShortLemur277 half-flips
    // backward for corner boost before the opponent touches the ball (~332.58s).
    let clip = clip_replay_around_times(&replay, 327.0, 334.0, 90, 60)
        .expect("kickoff half-flip clip should build");
    let timeline = StatsTimelineCollector::new()
        .get_legacy_replay_stats_timeline(&clip.to_replay())
        .expect("stats timeline should build from the kickoff half-flip clip");

    let lemur_id = timeline
        .replay_meta
        .player_order()
        .find(|player| player.name.eq_ignore_ascii_case("ShortLemur277"))
        .map(|player| player.remote_id.clone())
        .expect("ShortLemur277 should appear in replay metadata");

    let kickoff_half_flips: Vec<&HalfFlipEvent> = timeline
        .events
        .events
        .iter()
        .filter_map(|event| match &event.payload {
            EventPayload::HalfFlip(hf)
                if hf.player == lemur_id && (330.5..332.5).contains(&hf.time) =>
            {
                Some(hf)
            }
            _ => None,
        })
        .collect();

    assert_eq!(
        kickoff_half_flips.len(),
        1,
        "expected ShortLemur277's kickoff half-flip before first touch to be detected; \
         found: {kickoff_half_flips:#?}"
    );
    let hf = kickoff_half_flips[0];
    assert!(
        hf.confidence >= 0.9,
        "expected high confidence for clean kickoff half-flip, got {}",
        hf.confidence
    );

    let hf_frame = timeline
        .frames
        .iter()
        .find(|frame| frame.frame_number == hf.frame)
        .expect("half-flip frame should exist in timeline");
    assert_eq!(
        hf_frame.gameplay_phase,
        GameplayPhase::KickoffWaitingForTouch,
        "kickoff half-flip should resolve during KickoffWaitingForTouch"
    );
    let hf_stats = &hf_frame
        .players
        .iter()
        .find(|player| player.player_id == lemur_id)
        .expect("ShortLemur277 should be present on half-flip frame")
        .half_flip;
    assert_eq!(
        hf_stats.count, 1,
        "projected HalfFlipStats should record the kickoff half-flip immediately"
    );
    assert!(
        hf_stats.is_last_half_flip,
        "ShortLemur277 should be marked as the last half-flip player on the kickoff frame"
    );

    let first_active_frame = timeline
        .frames
        .iter()
        .find(|frame| frame.frame_number > hf.frame && frame.is_live_play)
        .expect("active play should begin after kickoff touch");
    let active_stats = &first_active_frame
        .players
        .iter()
        .find(|player| player.player_id == lemur_id)
        .expect("ShortLemur277 should be present on first active frame")
        .half_flip;
    assert_eq!(
        active_stats.count, 1,
        "HalfFlipStats count should persist into ActivePlay"
    );
    assert!(
        active_stats.is_last_half_flip,
        "is_last_half_flip should not be cleared when KickoffWaitingForTouch transitions to ActivePlay"
    );
}
