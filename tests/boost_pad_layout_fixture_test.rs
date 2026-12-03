mod common;

use std::collections::{BTreeMap, HashMap};
use subtr_actor::{
    ArenaGeometry, BoostCalculator, BoostPadEventKind, BoostPadSize, ReplayDataCollector,
    ReplayProcessor,
    analysis_graph::{AnalysisGraph, AnalysisNodeCollector, BoostNode},
    vec_to_glam,
};

#[test]
fn throwback_fixture_resolves_all_observed_pads_on_throwback_layout() {
    let replay = common::parse_replay("assets/arena-throwback-stadium.replay");
    let data = ReplayDataCollector::new()
        .get_replay_data(&replay)
        .expect("Throwback replay data should build");

    assert_eq!(data.arena, Some(ArenaGeometry::THROWBACK_STADIUM));
    assert_eq!(data.boost_pads.len(), 44);
    assert_eq!(
        data.boost_pads
            .iter()
            .filter(|pad| pad.size == BoostPadSize::Big)
            .count(),
        8
    );
    assert_eq!(
        data.boost_pads
            .iter()
            .filter(|pad| pad.size == BoostPadSize::Small)
            .count(),
        36
    );

    let mut per_pad_positions: BTreeMap<&str, Vec<glam::Vec3>> = BTreeMap::new();
    for event in &data.boost_pad_events {
        if let BoostPadEventKind::PickedUp { .. } = event.kind
            && let Some(position) = &event.player_position
        {
            per_pad_positions
                .entry(event.pad_id.as_str())
                .or_default()
                .push(vec_to_glam(position));
        }
    }
    assert_eq!(per_pad_positions.len(), 42);

    let resolved_by_id: HashMap<&str, _> = data
        .boost_pads
        .iter()
        .filter_map(|pad| pad.pad_id.as_deref().map(|id| (id, pad)))
        .collect();
    assert_eq!(
        resolved_by_id.len(),
        per_pad_positions.len(),
        "every observed Throwback pad actor should map to a unique layout entry"
    );

    for (pad_id, positions) in &per_pad_positions {
        let resolved = resolved_by_id
            .get(pad_id)
            .unwrap_or_else(|| panic!("missing resolved pad for {pad_id}"));
        let pad_pos = vec_to_glam(&resolved.position);
        let match_radius = match resolved.size {
            BoostPadSize::Big => 1000.0,
            BoostPadSize::Small => 450.0,
        };
        let inlier_count = positions
            .iter()
            .filter(|position| position.distance(pad_pos) <= match_radius)
            .count();
        assert!(
            inlier_count * 2 >= positions.len(),
            "{pad_id} resolved to {pad_pos:?} ({:?}) with only {inlier_count}/{} pickups within {match_radius}",
            resolved.size,
            positions.len(),
        );
    }

    // The behind-goal big pads (0, ±6528) must be resolved as big pads.
    let behind_goal_big_resolved = data
        .boost_pads
        .iter()
        .filter(|pad| {
            pad.size == BoostPadSize::Big && pad.position.y.abs() > 6000.0 && pad.pad_id.is_some()
        })
        .count();
    assert_eq!(behind_goal_big_resolved, 2);
}

#[test]
fn boost_node_uses_arena_pad_layout_for_throwback_and_dropshot() {
    {
        let throwback = common::parse_replay("assets/arena-throwback-stadium.replay");
        let mut throwback_collector =
            AnalysisNodeCollector::new(AnalysisGraph::new().with_node(BoostNode::new()));
        ReplayProcessor::new(&throwback)
            .expect("Throwback processor should build")
            .process(&mut throwback_collector)
            .expect("Throwback replay should process");
        let throwback_boost = throwback_collector
            .graph()
            .state::<BoostCalculator>()
            .expect("BoostCalculator state should exist");
        let resolved = throwback_boost.resolved_boost_pads();
        assert_eq!(resolved.len(), 44);
        assert_eq!(
            resolved
                .iter()
                .filter(|pad| {
                    pad.size == BoostPadSize::Big
                        && pad.position.y.abs() > 6000.0
                        && pad.pad_id.is_some()
                })
                .count(),
            2,
            "BoostCalculator should resolve both behind-goal Throwback big pads"
        );
    }

    {
        let dropshot = common::parse_replay(
            "assets/replay-format-2026-06-19-v868-32-net11-dropshot-breakout.replay",
        );
        let mut dropshot_collector =
            AnalysisNodeCollector::new(AnalysisGraph::new().with_node(BoostNode::new()));
        ReplayProcessor::new(&dropshot)
            .expect("Dropshot processor should build")
            .process(&mut dropshot_collector)
            .expect("Dropshot replay should process");
        let dropshot_boost = dropshot_collector
            .graph()
            .state::<BoostCalculator>()
            .expect("BoostCalculator state should exist");
        assert!(dropshot_boost.resolved_boost_pads().is_empty());
        assert!(dropshot_boost.pickup_events().is_empty());
        assert_eq!(dropshot_boost.team_zero_boost_stats().big_pads_collected, 0);
        assert_eq!(
            dropshot_boost.team_zero_boost_stats().small_pads_collected,
            0
        );
        assert_eq!(dropshot_boost.team_one_boost_stats().big_pads_collected, 0);
        assert_eq!(
            dropshot_boost.team_one_boost_stats().small_pads_collected,
            0
        );
        assert!(dropshot_boost.team_zero_boost_stats().tracked_time > 0.0);
    }
}
