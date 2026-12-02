use super::*;
use crate::stats::analysis_graph::graph_with_all_analysis_nodes;
use crate::stats::analysis_graph::replay_test_support::{drive_graphs, parse_test_replay};

#[test]
fn cached_goal_tags_track_full_updates_and_new_event_boundaries() {
    let replay = parse_test_replay("assets/rlcs-2025-worlds-grand-final-flcn-nrg-g5.replay");
    let mut graphs = [graph_with_all_analysis_nodes()];
    let mut empty_net = EmptyNetGoalCalculator::new();
    let mut flip_into_ball = FlipIntoBallGoalCalculator::new();
    let mut passing = PassingGoalCalculator::new();
    let mut goals_seen = 0;
    drive_graphs(&replay, &mut graphs, 2400, |graphs, _| {
        let graph = &graphs[0];
        let goals = graph.state::<MatchStatsCalculator>().unwrap();
        goals_seen = goals.goal_context_events().len();
        empty_net.update(goals).unwrap();
        flip_into_ball
            .update(goals, graph.state().unwrap())
            .unwrap();
        passing.update(goals, graph.state().unwrap()).unwrap();
        assert_eq!(graph.state(), Some(&empty_net));
        assert_eq!(graph.state(), Some(&flip_into_ball));
        assert_eq!(graph.state(), Some(&passing));
    });
    assert!(goals_seen >= 2);
}
