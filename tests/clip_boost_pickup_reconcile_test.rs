//! A reported pad pickup and the boost-amount jump it causes land a few frames
//! apart in replays; both halves must resolve to a single pickup event.

mod common;

use subtr_actor::stats::analysis_graph::{
    AnalysisNodeCollector, graph_with_builtin_analysis_nodes,
};
use subtr_actor::*;

/// Pickups between the `start` and `end` source frames.
fn pickups_near(path: &str, start: usize, end: usize) -> Vec<(PlayerId, BoostPickupEvent)> {
    let replay = common::parse_replay(path);
    let clip = clip_replay_around(&replay, start, end, 90, 30).expect("clip builds");
    let first = clip.provenance.clip_index_of(start).expect("start in clip");
    let last = clip.provenance.clip_index_of(end).expect("end in clip");
    let collector = AnalysisNodeCollector::new(
        graph_with_builtin_analysis_nodes(["boost"]).expect("boost graph builds"),
    )
    .process_replay(&clip.to_replay())
    .expect("clip processes");
    collector
        .graph()
        .state::<BoostCalculator>()
        .expect("boost calculator present")
        .pickup_events()
        .iter()
        .filter(|event| (first..=last).contains(&event.frame))
        .map(|event| (event.player_id.clone(), event.clone()))
        .collect()
}

fn assert_single_corroborated_pickup(path: &str, start: usize, end: usize) {
    let pickups = pickups_near(path, start, end);
    assert_eq!(pickups.len(), 1, "{pickups:#?}");
    assert_eq!(
        pickups[0].1.detection,
        BoostPickupDetection::Both,
        "{pickups:#?}"
    );
}

#[test]
fn deferred_report_matches_the_gain_it_waited_for() {
    // Small pad reported at 7217; the replicated boost only rises at 7221.
    assert_single_corroborated_pickup(
        "assets/air-dribble-goal-mouth-2026-05-24.replay",
        7217,
        7221,
    );
}

#[test]
fn report_after_the_gain_matches_the_pending_gain() {
    // Boost rises 0 -> 31 at 10555; the pad report arrives at 10556 with no further gain.
    assert_single_corroborated_pickup(
        "assets/rocket-sense-019f05c8-goal-5-flip-reset.replay",
        10555,
        10556,
    );
}

#[test]
fn gain_after_an_emitted_report_is_absorbed() {
    // Pad reported at 4408 with a 2 boost uptick; the real +30 lands at 4409.
    assert_single_corroborated_pickup(
        "assets/ballchasing-d0a7cdd4-5c9d-42b2-81aa-24ef85da3f8a.replay",
        4408,
        4409,
    );
}
