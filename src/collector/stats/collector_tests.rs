use super::*;

#[test]
fn maps_stats_modules_to_their_providing_nodes() {
    // Most modules share their providing node's name; `core` and `flip_reset`
    // are the only second-view exceptions.
    assert_eq!(stats_module_analysis_node_name("core"), "match_stats");
    assert_eq!(
        stats_module_analysis_node_name("air_dribble"),
        "air_dribble"
    );
    assert_eq!(stats_module_analysis_node_name("boost"), "boost");
    assert_eq!(stats_module_analysis_node_name("ball_carry"), "ball_carry");
}

#[test]
fn air_dribble_and_ball_carry_modules_use_separate_nodes() {
    let selection = BuiltinModuleSelection::from_names(["air_dribble", "ball_carry"])
        .expect("air_dribble and ball_carry are builtin stats modules");
    let mut graph = selection.graph().expect("selection should build a graph");
    graph.resolve().expect("graph should resolve");

    let air_dribble_nodes = graph
        .node_names()
        .filter(|name| *name == "air_dribble")
        .count();
    let ball_carry_nodes = graph
        .node_names()
        .filter(|name| *name == "ball_carry")
        .count();
    assert_eq!(air_dribble_nodes, 1);
    assert_eq!(ball_carry_nodes, 1);
    assert!(graph.state::<AirDribbleCalculator>().is_some());
    assert!(graph.state::<BallCarryCalculator>().is_some());
}

#[test]
fn module_selection_prunes_unrelated_analysis_nodes() {
    let selection = BuiltinModuleSelection::from_names(["boost", "movement"])
        .expect("boost and movement are builtin stats modules");
    let mut graph = selection.graph().expect("selection should build a graph");
    graph.resolve().expect("graph should resolve");

    let nodes: HashSet<&str> = graph.node_names().collect();
    assert!(nodes.contains("boost"));
    assert!(nodes.contains("movement"));
    assert!(nodes.contains("stats_projection"));
    for excluded in [
        "touch",
        "touch_state",
        "bump",
        "positioning",
        "rotation",
        "possession",
        "ball_half",
        "ball_third",
        "territorial_pressure",
        "flick",
        "whiff",
        "beaten_to_ball",
        "ball_carry",
        "air_dribble",
        "expected_goals",
    ] {
        assert!(
            !nodes.contains(excluded),
            "expected pruned [boost, movement] graph to omit '{excluded}', got: {nodes:?}"
        );
    }

    // Possession cross-tab requires ball_half and ball_third, but not boost/bump/movement.
    let mut possession_graph = BuiltinModuleSelection::from_names(["possession"])
        .unwrap()
        .graph()
        .unwrap();
    possession_graph.resolve().unwrap();
    let possession_nodes: HashSet<&str> = possession_graph.node_names().collect();
    assert!(possession_nodes.contains("possession"));
    assert!(possession_nodes.contains("ball_half"));
    assert!(possession_nodes.contains("ball_third"));
    assert!(!possession_nodes.contains("boost"));
    assert!(!possession_nodes.contains("bump"));
    assert!(!possession_nodes.contains("movement"));

    // Whiff projection folds beaten_to_ball events.
    let mut whiff_graph = BuiltinModuleSelection::from_names(["whiff"])
        .unwrap()
        .graph()
        .unwrap();
    whiff_graph.resolve().unwrap();
    let whiff_nodes: HashSet<&str> = whiff_graph.node_names().collect();
    assert!(whiff_nodes.contains("whiff"));
    assert!(whiff_nodes.contains("beaten_to_ball"));
    assert!(!whiff_nodes.contains("boost"));
    assert!(!whiff_nodes.contains("bump"));

    // Non-projected modules like `dodge` do not pull in unrelated calculators.
    let mut dodge_graph = BuiltinModuleSelection::from_names(["dodge"])
        .unwrap()
        .graph()
        .unwrap();
    dodge_graph.resolve().unwrap();
    let dodge_nodes: HashSet<&str> = dodge_graph.node_names().collect();
    assert!(dodge_nodes.contains("dodge"));
    assert!(dodge_nodes.contains("stats_projection"));
    assert!(!dodge_nodes.contains("touch"));
    assert!(!dodge_nodes.contains("boost"));
    assert!(!dodge_nodes.contains("movement"));
    assert!(!dodge_nodes.contains("bump"));
}

#[test]
fn every_builtin_stats_module_resolves_independently() {
    for &module_name in builtin_stats_module_names() {
        let selection = BuiltinModuleSelection::from_names([module_name])
            .unwrap_or_else(|err| panic!("module '{module_name}' should be selectable: {err:?}"));
        let mut graph = selection
            .graph()
            .unwrap_or_else(|err| panic!("module '{module_name}' should build graph: {err:?}"));
        graph
            .resolve()
            .unwrap_or_else(|err| panic!("module '{module_name}' graph should resolve: {err:?}"));
    }
}
