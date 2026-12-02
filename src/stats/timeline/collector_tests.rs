use super::*;
use std::collections::BTreeMap;

const STATS_TIMELINE_FIXTURE: &str = "assets/post-eac-ranked-duel-2026-04-28-a.replay";

const REPLAY_FORMAT_EVOLUTION_DOC: &str = include_str!("../../../docs/replay-format-evolution.md");

fn parse_replay(path: &str) -> boxcars::Replay {
    let data = std::fs::read(path).unwrap_or_else(|_| panic!("Failed to read replay file: {path}"));
    boxcars::ParserBuilder::new(&data[..])
        .always_check_crc()
        .must_parse_network_data()
        .parse()
        .unwrap_or_else(|_| panic!("Failed to parse replay: {path}"))
}

fn replay_format_fixture_paths() -> Vec<String> {
    REPLAY_FORMAT_EVOLUTION_DOC
        .lines()
        .filter_map(|line| {
            let start = line.find("| `")? + 3;
            let rest = &line[start..];
            let end = rest.find("` |")?;
            let fixture = &rest[..end];
            fixture
                .ends_with(".replay")
                .then(|| format!("assets/{fixture}"))
        })
        .collect()
}

fn asset_replay_fixture_paths() -> Vec<String> {
    let fixture_filter = std::env::var("SUBTR_ACTOR_REPLAY_FIXTURE").ok();
    let mut replay_paths = std::fs::read_dir("assets")
        .expect("expected checked-in replay asset directory")
        .filter_map(|entry| {
            let entry = entry.expect("expected replay asset directory entry");
            let path = entry.path();
            (path
                .extension()
                .is_some_and(|extension| extension == "replay"))
            .then(|| {
                path.to_str()
                    .expect("expected replay fixture path to be valid UTF-8")
                    .to_owned()
            })
        })
        .filter(|path| {
            fixture_filter
                .as_ref()
                .map(|filter| path.contains(filter))
                .unwrap_or(true)
        })
        .collect::<Vec<_>>();
    replay_paths.sort();
    replay_paths
}

fn event_set_counts(events: &ReplayStatsTimelineEvents) -> BTreeMap<String, usize> {
    let mut counts = BTreeMap::new();
    for event in &events.events {
        *counts.entry(event.meta.stream.clone()).or_insert(0) += 1;
    }
    counts
}

fn expected_goals_team_at(
    track: &ExpectedGoalsTeamTimelineTrack,
    frame: usize,
) -> ExpectedGoalsTeamStats {
    track
        .points
        .iter()
        .rev()
        .find(|point| point.frame <= frame)
        .map(|point| point.stats.clone())
        .unwrap_or_default()
}

fn expected_goals_player_at(
    track: Option<&ExpectedGoalsPlayerTimelineTrack>,
    frame: usize,
) -> ExpectedGoalsPlayerStats {
    track
        .and_then(|track| track.points.iter().rev().find(|point| point.frame <= frame))
        .map(|point| point.stats.clone())
        .unwrap_or_default()
}

fn canonical_event_sets(events: &ReplayStatsTimelineEvents) -> BTreeMap<String, Vec<String>> {
    let value = serde_json::to_value(events).expect("events should serialize");
    value
        .as_object()
        .expect("events should serialize as an object")
        .iter()
        .map(|(name, events)| {
            let mut entries = events
                .as_array()
                .unwrap_or_else(|| panic!("event set {name} should serialize as an array"))
                .iter()
                .map(|event| serde_json::to_string(event).expect("event should serialize"))
                .collect::<Vec<_>>();
            entries.sort();
            (name.clone(), entries)
        })
        .collect()
}

fn assert_canonical_event_sets_match(
    context: &str,
    left: &ReplayStatsTimelineEvents,
    right: &ReplayStatsTimelineEvents,
) {
    let left_sets = canonical_event_sets(left);
    let right_sets = canonical_event_sets(right);
    assert_eq!(
        left_sets.keys().collect::<Vec<_>>(),
        right_sets.keys().collect::<Vec<_>>()
    );
    for (name, left_entries) in left_sets {
        let right_entries = right_sets
            .get(&name)
            .unwrap_or_else(|| panic!("missing right event set {name}"));
        if &left_entries == right_entries {
            continue;
        }
        let first_mismatch = left_entries
            .iter()
            .zip(right_entries)
            .position(|(left, right)| left != right);
        let mismatch_detail = first_mismatch
            .map(|index| {
                format!(
                    ", left={}, right={}",
                    left_entries[index], right_entries[index]
                )
            })
            .unwrap_or_default();
        panic!(
            "{context} event set {name} differs: left_count={}, right_count={}, first_mismatch={first_mismatch:?}{mismatch_detail}",
            left_entries.len(),
            right_entries.len(),
        );
    }
}

#[test]
fn event_timeline_graph_does_not_build_full_stats_frame_snapshots() {
    let mut graph = build_timeline_event_graph();
    graph
        .resolve()
        .expect("event timeline graph should resolve");
    let node_names = graph.node_names().collect::<Vec<_>>();

    assert!(node_names.contains(&"stats_timeline_events"));
    assert!(
        !node_names.contains(&"stats_timeline_frame"),
        "event timeline transfer should not evaluate the full partial-sum frame node"
    );
    assert!(
        !node_names.contains(&"stats_projection"),
        "event timeline transfer should not evaluate full partial-sum projections"
    );
    assert!(
        !node_names.contains(&"expected_goals"),
        "model-backed expected goals should be off in the default timeline graph"
    );

    let mut opt_in_graph = build_timeline_event_graph_with_expected_goals(true);
    opt_in_graph
        .resolve()
        .expect("opt-in expected-goals graph should resolve");
    assert!(
        opt_in_graph
            .node_names()
            .any(|name| name == "expected_goals")
    );
}

#[test]
fn legacy_timeline_graph_also_requires_expected_goals_opt_in() {
    let mut default_graph = build_legacy_timeline_graph();
    default_graph
        .resolve()
        .expect("default legacy graph should resolve");
    assert!(
        !default_graph
            .node_names()
            .any(|name| name == "expected_goals")
    );

    let mut opt_in_graph = build_legacy_timeline_graph_with_expected_goals(true);
    opt_in_graph
        .resolve()
        .expect("opt-in legacy graph should resolve");
    assert!(
        opt_in_graph
            .node_names()
            .any(|name| name == "expected_goals")
    );
}

fn assert_event_timeline_scaffold_matches_full_timeline_without_stat_snapshots(replay_path: &str) {
    let replay = parse_replay(replay_path);
    let mut processor = ReplayProcessor::new(&replay).expect("replay processor should initialize");
    let mut full_collector = StatsTimelineCollector::new().with_expected_goals();
    let mut scaffold_collector = StatsTimelineEventCollector::new().with_expected_goals();
    processor
        .process_all(&mut [&mut full_collector, &mut scaffold_collector])
        .expect("full and event stats timelines should collect from the same processor");
    let full_timeline = full_collector
        .into_legacy_replay_stats_timeline()
        .expect("full stats timeline should assemble");
    let scaffold_timeline = scaffold_collector
        .into_replay_stats_timeline_scaffold()
        .expect("event stats timeline scaffold should assemble");

    assert_eq!(scaffold_timeline.config, full_timeline.config);
    assert_eq!(scaffold_timeline.replay_meta, full_timeline.replay_meta);
    assert_eq!(
        event_set_counts(&scaffold_timeline.events),
        event_set_counts(&full_timeline.events),
        "{replay_path} event set counts should match"
    );
    assert_canonical_event_sets_match(
        replay_path,
        &scaffold_timeline.events,
        &full_timeline.events,
    );
    assert_eq!(
        scaffold_timeline.frames.len(),
        full_timeline.frames.len(),
        "{replay_path} frame count should match"
    );
    assert!(scaffold_timeline.activity_summary.live_play_seconds > 0.0);
    assert_eq!(
        scaffold_timeline.activity_summary.players.len(),
        scaffold_timeline.replay_meta.player_count(),
        "{replay_path} activity summary should include every replay player"
    );
    assert!(
        scaffold_timeline
            .activity_summary
            .players
            .iter()
            .all(|player| player.active_seconds >= 0.0 && player.missing_live_play_seconds >= 0.0),
        "{replay_path} activity summary durations should be non-negative"
    );

    for (scaffold_frame, full_frame) in scaffold_timeline.frames.iter().zip(&full_timeline.frames) {
        assert_eq!(
            scaffold_frame.frame_number, full_frame.frame_number,
            "{replay_path} scaffold frame number should match"
        );
        assert_eq!(
            scaffold_frame.time, full_frame.time,
            "{replay_path} scaffold frame time should match"
        );
        assert_eq!(
            scaffold_frame.dt, full_frame.dt,
            "{replay_path} scaffold frame dt should match"
        );
        assert_eq!(
            scaffold_frame.seconds_remaining, full_frame.seconds_remaining,
            "{replay_path} scaffold seconds_remaining should match"
        );
        assert_eq!(
            scaffold_frame.game_state, full_frame.game_state,
            "{replay_path} scaffold game_state should match"
        );
        assert_eq!(
            scaffold_frame.ball_has_been_hit, full_frame.ball_has_been_hit,
            "{replay_path} scaffold ball_has_been_hit should match"
        );
        assert_eq!(
            scaffold_frame.kickoff_countdown_time, full_frame.kickoff_countdown_time,
            "{replay_path} scaffold kickoff_countdown_time should match"
        );
        assert_eq!(
            scaffold_frame.gameplay_phase, full_frame.gameplay_phase,
            "{replay_path} scaffold gameplay_phase should match"
        );
        assert_eq!(
            scaffold_frame.is_live_play, full_frame.is_live_play,
            "{replay_path} scaffold live-play flag should match"
        );

        for (is_team_0, full_stats) in [
            (true, &full_frame.team_zero.expected_goals),
            (false, &full_frame.team_one.expected_goals),
        ] {
            let track = scaffold_timeline
                .expected_goals_tracks
                .teams
                .iter()
                .find(|track| track.is_team_0 == is_team_0)
                .expect("compact timeline should include both expected-goals team tracks");
            assert_eq!(
                expected_goals_team_at(track, scaffold_frame.frame_number),
                *full_stats,
                "{replay_path} compact team expected goals should match full frame"
            );
        }

        assert!(
            scaffold_frame.team_zero.is_empty(),
            "{replay_path} event scaffold should not carry team-zero stat modules"
        );
        assert!(
            scaffold_frame.team_one.is_empty(),
            "{replay_path} event scaffold should not carry team-one stat modules"
        );
        assert_eq!(
            scaffold_frame.players.len(),
            full_frame.players.len(),
            "{replay_path} scaffold player count should match"
        );
        for (scaffold_player, full_player) in scaffold_frame.players.iter().zip(&full_frame.players)
        {
            assert_eq!(
                scaffold_player.player_id, full_player.player_id,
                "{replay_path} scaffold player id should match"
            );
            assert_eq!(
                scaffold_player.name, full_player.name,
                "{replay_path} scaffold player name should match"
            );
            assert_eq!(
                scaffold_player.is_team_0, full_player.is_team_0,
                "{replay_path} scaffold player team should match"
            );
            let track = scaffold_timeline
                .expected_goals_tracks
                .players
                .iter()
                .find(|track| track.player_id == scaffold_player.player_id);
            assert_eq!(
                expected_goals_player_at(track, scaffold_frame.frame_number),
                full_player.expected_goals,
                "{replay_path} compact player expected goals should match full frame"
            );
        }
    }

    let first_scaffold_frame = scaffold_timeline
        .frames
        .iter()
        .find(|frame| !frame.players.is_empty())
        .expect("fixture should produce at least one player frame");
    let serialized_frame =
        serde_json::to_value(first_scaffold_frame).expect("scaffold frame should serialize");
    assert_eq!(
        serialized_frame
            .pointer("/team_zero")
            .and_then(serde_json::Value::as_object)
            .map(serde_json::Map::len),
        Some(0)
    );
    assert_eq!(
        serialized_frame
            .pointer("/team_one")
            .and_then(serde_json::Value::as_object)
            .map(serde_json::Map::len),
        Some(0)
    );
    let player = serialized_frame
        .pointer("/players/0")
        .and_then(serde_json::Value::as_object)
        .expect("scaffold player should serialize as an object");
    assert_eq!(
        player.keys().cloned().collect::<Vec<_>>(),
        ["is_team_0", "name", "player_id"],
        "{replay_path} scaffold player should serialize identity fields only"
    );
}

#[test]
#[ignore = "compact/full timeline scaffold replay parity is slow; run explicitly when changing timeline transfer"]
fn event_timeline_scaffold_matches_full_timeline_without_stat_snapshots() {
    assert_event_timeline_scaffold_matches_full_timeline_without_stat_snapshots(
        STATS_TIMELINE_FIXTURE,
    );
}

#[test]
#[ignore = "wide replay-format parity is slow; run explicitly when changing compact timeline transfer"]
fn replay_format_fixture_event_timeline_scaffolds_match_full_timelines() {
    let fixture_paths = replay_format_fixture_paths();
    assert!(
        fixture_paths.len() >= 10,
        "expected replay-format docs to list checked-in fixtures"
    );
    for replay_path in fixture_paths {
        println!("checking {replay_path}");
        assert_event_timeline_scaffold_matches_full_timeline_without_stat_snapshots(&replay_path);
    }
}

#[test]
#[ignore = "all replay asset scaffold parity is slow; run explicitly before removing transferred partial sums"]
fn all_asset_fixture_event_timeline_scaffolds_match_full_timelines_without_stat_snapshots() {
    let fixture_paths = asset_replay_fixture_paths();
    assert!(
        !fixture_paths.is_empty(),
        "expected checked-in replay asset fixtures"
    );
    assert!(
        std::env::var("SUBTR_ACTOR_REPLAY_FIXTURE").is_ok() || fixture_paths.len() >= 20,
        "expected broad replay fixture coverage"
    );
    for replay_path in fixture_paths {
        println!("checking {replay_path}");
        assert_event_timeline_scaffold_matches_full_timeline_without_stat_snapshots(&replay_path);
    }
}

#[test]
fn timeline_collectors_refresh_same_count_player_replacement() {
    let replay = parse_replay(STATS_TIMELINE_FIXTURE);
    let mut processor = ReplayProcessor::new(&replay).unwrap();
    processor.process_long_enough_to_get_actor_ids().unwrap();
    let frame = &replay.network_frames.as_ref().unwrap().frames[0];
    let mut full = StatsTimelineCollector::new();
    let mut events = StatsTimelineEventCollector::new();
    full.process_frame(&processor, frame, 0, 0.0).unwrap();
    events.process_frame(&processor, frame, 0, 0.0).unwrap();
    let replacement = boxcars::RemoteId::Steam(u64::MAX);
    processor.team_zero[0] = replacement.clone();
    full.process_frame(&processor, frame, 1, 0.1).unwrap();
    events.process_frame(&processor, frame, 1, 0.1).unwrap();
    assert_eq!(
        full.replay_meta.as_ref().unwrap().team_zero[0].remote_id,
        replacement
    );
    assert_eq!(
        events.replay_meta.as_ref().unwrap().team_zero[0].remote_id,
        replacement
    );
}

#[test]
fn activity_summary_live_play_seconds_is_invariant_to_frame_resolution() {
    let replay = parse_replay(STATS_TIMELINE_FIXTURE);
    let every_frame = StatsTimelineEventCollector::new()
        .with_frame_resolution(StatsFrameResolution::EveryFrame)
        .get_replay_stats_timeline_scaffold(&replay)
        .expect("every-frame scaffold should build");
    let coarse = StatsTimelineEventCollector::new()
        .with_frame_resolution(StatsFrameResolution::TimeStep { seconds: 1.0 })
        .get_replay_stats_timeline_scaffold(&replay)
        .expect("time-step scaffold should build");

    assert!(every_frame.frames.len() > coarse.frames.len());
    assert!(
        (every_frame.activity_summary.live_play_seconds
            - coarse.activity_summary.live_play_seconds)
            .abs()
            < 1e-4,
        "live_play_seconds must match across frame resolutions: every_frame={}, coarse={}",
        every_frame.activity_summary.live_play_seconds,
        coarse.activity_summary.live_play_seconds,
    );
    assert_eq!(
        every_frame.activity_summary.has_absent_player,
        coarse.activity_summary.has_absent_player,
    );
    assert_eq!(
        every_frame.activity_summary.players.len(),
        coarse.activity_summary.players.len(),
    );
    for (left, right) in every_frame
        .activity_summary
        .players
        .iter()
        .zip(&coarse.activity_summary.players)
    {
        assert_eq!(left.player_id, right.player_id);
        assert!(
            (left.missing_live_play_seconds - right.missing_live_play_seconds).abs() < 1e-4,
            "missing_live_play_seconds diverged for {:?}: {} vs {}",
            left.player_id,
            left.missing_live_play_seconds,
            right.missing_live_play_seconds,
        );
        assert_eq!(
            left.absent_for_extended_period,
            right.absent_for_extended_period
        );
    }
}
