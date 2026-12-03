//! Whole-replay fixtures for arena geometry estimation: each replay's arena is
//! measured from car and ball motion alone and compared with its known shape.
//!
//! Hoops dimensions are RocketSim's `ARENA_EXTENT_*_HOOPS` constants. Throwback
//! and Dropshot dimensions are from the RLUtilities collision fields.

use subtr_actor::{
    ArenaExtent, ArenaExtentEvidence, ArenaGeometry, ArenaGeometryEstimate, ArenaGoalStyle,
    ReplayDataCollector, ReplayProcessor, STANDARD_ARENA_BACK_WALL_Y, STANDARD_ARENA_CEILING_Z,
    STANDARD_ARENA_SIDE_WALL_X, STANDARD_BALL_RADIUS, STANDARD_GOAL_MOUTH_HALF_WIDTH_X,
    STANDARD_GOAL_MOUTH_HEIGHT_Z,
    analysis_graph::{AnalysisGraph, AnalysisNodeCollector},
    estimate_arena_geometry,
};

fn parse_replay(path: &str) -> boxcars::Replay {
    let data = std::fs::read(path).unwrap_or_else(|_| panic!("Failed to read replay file: {path}"));
    boxcars::ParserBuilder::new(&data[..])
        .always_check_crc()
        .must_parse_network_data()
        .parse()
        .unwrap_or_else(|_| panic!("Failed to parse replay: {path}"))
}

fn known_arena(path: &str) -> ArenaGeometry {
    ArenaGeometry::from_headers(&parse_replay(path).properties)
}

fn estimate(path: &str) -> ArenaGeometryEstimate {
    let replay = parse_replay(path);
    let replay_data = ReplayDataCollector::new()
        .get_replay_data(&replay)
        .expect("replay data should build");
    estimate_arena_geometry(&replay_data)
}

#[track_caller]
fn assert_extent(extent: Option<ArenaExtent>, expected: f32, tolerance: f32, name: &str) {
    let extent = extent.unwrap_or_else(|| panic!("{name} was not measured"));
    assert!(
        (extent.value - expected).abs() <= tolerance,
        "{name} measured {:.1} from {} {:?} samples, expected {expected} ± {tolerance}",
        extent.value,
        extent.samples,
        extent.evidence,
    );
}

#[test]
fn standard_soccar_dimensions_are_recovered() {
    let estimate = estimate("assets/post-eac-ranked-standard-2026-04-28.replay");

    assert_eq!(estimate.is_standard_soccar(), Some(true), "{estimate:#?}");
    assert_extent(estimate.floor_z, 0.0, 4.0, "floor");
    assert_extent(
        estimate.side_wall_x,
        STANDARD_ARENA_SIDE_WALL_X,
        8.0,
        "side wall",
    );
    assert_extent(
        estimate.back_wall_y,
        STANDARD_ARENA_BACK_WALL_Y,
        8.0,
        "back wall",
    );
    assert_extent(
        estimate.ceiling_z,
        STANDARD_ARENA_CEILING_Z,
        16.0,
        "ceiling",
    );
    assert!((estimate.ball_radius.unwrap() - STANDARD_BALL_RADIUS).abs() < 3.0);
    assert_eq!(
        estimate.refine(ArenaGeometry::STANDARD_SOCCAR),
        ArenaGeometry::STANDARD_SOCCAR
    );

    assert_eq!(estimate.goal_style, Some(ArenaGoalStyle::EndWall));
    let mouth = estimate.goal_mouth.expect("goal mouth should be observed");
    assert!(
        (0.8 * STANDARD_GOAL_MOUTH_HALF_WIDTH_X..=STANDARD_GOAL_MOUTH_HALF_WIDTH_X + 8.0)
            .contains(&mouth.half_width_x),
        "{mouth:?}"
    );
    assert!(
        (0.8 * STANDARD_GOAL_MOUTH_HEIGHT_Z..=STANDARD_GOAL_MOUTH_HEIGHT_Z + 8.0)
            .contains(&mouth.height_z),
        "{mouth:?}"
    );
}

#[test]
fn hoops_arena_is_smaller_with_interior_goals() {
    let estimate = estimate("assets/arena-hoops-dunk-house.replay");

    assert_eq!(estimate.is_standard_soccar(), Some(false), "{estimate:#?}");
    assert_extent(estimate.side_wall_x, 2966.7, 16.0, "side wall");
    assert_extent(estimate.back_wall_y, 3581.0, 16.0, "back wall");
    assert_extent(estimate.ceiling_z, 1820.0, 16.0, "ceiling");
    assert_eq!(estimate.goal_style, Some(ArenaGoalStyle::Interior));
    assert_eq!(estimate.goal_mouth, None);

    let known = known_arena("assets/arena-hoops-dunk-house.replay");
    assert_eq!(known, ArenaGeometry::HOOPS);
    assert_eq!(estimate.refine(known), known);
    for goal in &estimate.goals {
        let above_the_net = goal.ball_position + glam::Vec3::Z * 300.0;
        assert!(
            known.free_flight_enters_goal(
                goal.scoring_team_is_team_0,
                above_the_net,
                glam::Vec3::NEG_Z,
                f32::INFINITY
            ),
            "{goal:?}"
        );
    }
}

#[test]
fn throwback_stadium_has_goals_in_front_of_a_deeper_back_wall() {
    let estimate = estimate("assets/arena-throwback-stadium.replay");

    assert_eq!(estimate.is_standard_soccar(), Some(false), "{estimate:#?}");
    assert_extent(
        estimate.side_wall_x,
        STANDARD_ARENA_SIDE_WALL_X,
        8.0,
        "side wall",
    );
    assert_extent(estimate.back_wall_y, 6910.0, 16.0, "back wall");
    assert_extent(estimate.ceiling_z, 2048.0, 16.0, "ceiling");
    assert_eq!(
        estimate.ceiling_z.map(|ceiling| ceiling.evidence),
        Some(ArenaExtentEvidence::CarContact)
    );
    assert_eq!(estimate.goal_style, Some(ArenaGoalStyle::Interior));
    assert!(!estimate.goals.is_empty());
    for goal in &estimate.goals {
        assert!(
            (goal.ball_position.y.abs() - 5000.0).abs() < 60.0,
            "{goal:?}"
        );
    }

    // Measuring from standard Soccar lands on the arena the map name gives.
    let measured = estimate.refine(ArenaGeometry::STANDARD_SOCCAR);
    let known = ArenaGeometry::THROWBACK_STADIUM;
    assert_eq!(measured.side_wall_x, known.side_wall_x);
    assert!((measured.back_wall_y - known.back_wall_y).abs() < 16.0);
    assert!((measured.goal_y() - known.goal_y()).abs() < 16.0);
    assert!((measured.corner_wall_offset() - known.corner_wall_offset()).abs() < 16.0);
}

#[test]
fn the_stats_graph_takes_its_arena_from_the_replay_map_name() {
    let replay = parse_replay("assets/arena-throwback-stadium.replay");
    let mut collector = AnalysisNodeCollector::new(AnalysisGraph::new());
    ReplayProcessor::new(&replay)
        .expect("processor should build")
        .process(&mut collector)
        .expect("replay should process");

    assert_eq!(
        collector.graph().arena_geometry(),
        &ArenaGeometry::THROWBACK_STADIUM
    );
}

#[test]
fn dropshot_goals_are_scored_through_the_floor() {
    let estimate =
        estimate("assets/replay-format-2026-06-19-v868-32-net11-dropshot-breakout.replay");

    assert_eq!(estimate.is_standard_soccar(), Some(false), "{estimate:#?}");
    assert_extent(estimate.back_wall_y, 4592.0, 16.0, "back wall");
    assert_extent(estimate.ceiling_z, 2024.0, 16.0, "ceiling");
    assert_eq!(estimate.goal_style, Some(ArenaGoalStyle::Floor));

    let known =
        known_arena("assets/replay-format-2026-06-19-v868-32-net11-dropshot-breakout.replay");
    assert_eq!(known, ArenaGeometry::DROPSHOT);
    assert_eq!(estimate.refine(known), known);
    // Every wall cars drove on is one of the hexagon's.
    let walls: Vec<_> = estimate
        .planes
        .iter()
        .filter(|plane| plane.normal.z.abs() < 0.05 && plane.samples >= 100)
        .collect();
    assert!(walls.len() >= 4, "{walls:#?}");
    for plane in walls {
        let on_wall = plane.normal * plane.offset + glam::Vec3::Z * 500.0;
        let (_, outward, distance) = known.nearest_wall(on_wall);
        assert!(distance.abs() < 16.0, "{plane:?} is {distance} from a wall");
        assert!(
            outward.dot(plane.normal) < -0.99,
            "{plane:?} faces {outward:?}"
        );
    }
}
