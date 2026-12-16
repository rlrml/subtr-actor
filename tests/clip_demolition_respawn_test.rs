//! A demolished player stops counting as demolished once they respawn, even
//! though the attacker's car keeps replicating the demolition for longer.

mod common;

use std::collections::BTreeMap;
use subtr_actor::{
    ActivityState, EventPayload, PlayerId, RespawnKind, StatsCollector, StatsFrameResolution,
    StatsTimelineEventCollector, clip_replay_around_times,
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

fn amount_respawned_by_player(module_value: &serde_json::Value) -> BTreeMap<String, f64> {
    module_value["player_stats"]
        .as_array()
        .expect("player_stats array")
        .iter()
        .map(|entry| {
            let key = serde_json::to_string(&entry["player_id"]).expect("player_id json");
            let amount = entry["stats"]["amount_respawned"]
                .as_f64()
                .expect("amount_respawned number");
            (key, amount)
        })
        .collect()
}

fn assert_summed_and_snapshot_respawn_parity(replay: &boxcars::Replay) {
    let summed = StatsCollector::only_modules(["boost"])
        .get_stats(replay)
        .expect("summed boost stats build");
    let summed_json = serde_json::to_value(&summed).expect("summed json");
    let snapshot = StatsCollector::only_modules(["boost"])
        .with_frame_resolution(StatsFrameResolution::TimeStep { seconds: 0.5 })
        .get_snapshot_data(replay)
        .expect("snapshot boost stats build");
    let last_frame = snapshot.frames.last().expect("final snapshot frame");

    assert_eq!(
        amount_respawned_by_player(&summed_json["modules"]["boost"]),
        amount_respawned_by_player(&last_frame.modules["boost"]),
        "aggregate get_stats and timeline get_snapshot_data should agree on amount_respawned"
    );
}

#[test]
fn demo_respawn_timing_matches_car_return_and_agrees_across_frame_input_modes() {
    let replay = common::parse_replay("assets/calemacar-dribble-flick-sequence-2026-06-22.replay");
    let clip = clip_replay_around_times(&replay, 31.0, 37.0, 150, 150)
        .expect("clip builds")
        .to_replay();
    let victim = PlayerId::Epic("8d6bf81b5f2546f38529b7cd88099dfc".to_string());

    assert_summed_and_snapshot_respawn_parity(&clip);

    let events = StatsTimelineEventCollector::new()
        .get_replay_stats_timeline_scaffold(&clip)
        .expect("stats timeline builds")
        .events
        .events;
    let demo_span = events
        .iter()
        .find_map(|event| match &event.payload {
            EventPayload::PlayerActivity(span)
                if span.player == victim && span.state == ActivityState::Demolished =>
            {
                Some(span)
            }
            _ => None,
        })
        .expect("demolished span should exist");
    let demo_respawns: Vec<_> = events
        .iter()
        .filter_map(|event| match &event.payload {
            EventPayload::Respawn(respawn)
                if respawn.player_id == victim && respawn.kind == RespawnKind::Demo =>
            {
                Some(respawn)
            }
            _ => None,
        })
        .collect();
    assert_eq!(demo_respawns.len(), 1, "{demo_respawns:?}");
    assert!(
        (demo_respawns[0].time - demo_span.end_time).abs() < 0.06,
        "demo respawn time {:.3} should match car return {:.3}, not lag by 0.2s",
        demo_respawns[0].time,
        demo_span.end_time
    );
}

#[test]
fn demo_before_goal_does_not_double_count_next_kickoff_in_replay() {
    let replay = common::parse_replay("assets/air-dribble-goal-mouth-2026-05-24.replay");
    // Demo at 354.54s, goal at 356.87s, kickoff respawn at 368.02s.
    let clip = clip_replay_around_times(&replay, 353.0, 370.0, 150, 150)
        .expect("clip builds")
        .to_replay();
    let victim = PlayerId::Epic("b70aaba205564285ba80b143e6f0f56d".to_string());

    assert_summed_and_snapshot_respawn_parity(&clip);

    let snapshot = StatsCollector::only_modules(["boost", "demo"])
        .with_frame_resolution(StatsFrameResolution::TimeStep { seconds: 1.0 })
        .get_snapshot_data(&clip)
        .expect("snapshot builds");
    let victim_respawns: Vec<_> = snapshot
        .events
        .events
        .iter()
        .filter_map(|event| match &event.payload {
            EventPayload::Respawn(respawn)
                if respawn.player_id == victim && respawn.time >= 354.0 =>
            {
                Some(respawn)
            }
            _ => None,
        })
        .collect();
    assert_eq!(
        victim_respawns.len(),
        1,
        "demo interrupted by goal should yield only the kickoff respawn: {victim_respawns:?}"
    );
    assert_eq!(victim_respawns[0].kind, RespawnKind::Kickoff);
}

#[test]
fn post_goal_demo_does_not_double_count_next_kickoff_in_replay() {
    let replay =
        common::parse_replay("assets/ranked-standard-state-name-index-collision-2024-08-25.replay");
    // Goal at 66.14s, post-goal demo at 67.73s, next kickoff shortly after replay playback.
    let clip = clip_replay_around_times(&replay, 65.0, 85.0, 150, 150)
        .expect("clip builds")
        .to_replay();
    let victim = PlayerId::Steam(76561199003615368);

    assert_summed_and_snapshot_respawn_parity(&clip);

    let snapshot = StatsCollector::only_modules(["boost", "demo"])
        .with_frame_resolution(StatsFrameResolution::TimeStep { seconds: 1.0 })
        .get_snapshot_data(&clip)
        .expect("snapshot builds");
    let victim_respawns: Vec<_> = snapshot
        .events
        .events
        .iter()
        .filter_map(|event| match &event.payload {
            EventPayload::Respawn(respawn)
                if respawn.player_id == victim && respawn.time >= 66.0 =>
            {
                Some(respawn)
            }
            _ => None,
        })
        .collect();
    assert_eq!(
        victim_respawns.len(),
        1,
        "post-goal demo should yield only the kickoff respawn: {victim_respawns:?}"
    );
    assert_eq!(victim_respawns[0].kind, RespawnKind::Kickoff);
}
