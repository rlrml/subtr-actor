use super::*;
use crate::{GoalEvent, TouchEvent, default_car_hitbox};
use boxcars::RemoteId;

fn player(id: u32) -> PlayerId {
    RemoteId::SplitScreen(id)
}

#[allow(clippy::too_many_arguments)]
fn movement_event(
    player_id: PlayerId,
    is_team_0: bool,
    frame: usize,
    dt: f32,
    speed: f32,
    distance: f32,
    speed_band: &str,
    height_band: &str,
) -> MovementEvent {
    MovementEvent {
        time: frame as f32,
        frame,
        end_time: frame as f32,
        end_frame: frame,
        player: player_id,
        player_position: None,
        is_team_0,
        dt,
        speed,
        distance,
        speed_band: speed_band.to_owned(),
        height_band: height_band.to_owned(),
    }
}

/// Reference projection: a fresh accumulator folded over the full committed
/// history plus the pending overlay. This is what the old per-frame rebuild did,
/// and what the incremental projection must reproduce exactly.
fn full_rebuild(
    committed: &[MovementEvent],
    pending: &[MovementEvent],
) -> MovementStatsAccumulator {
    let mut accumulator = MovementStatsAccumulator::default();
    for event in committed {
        accumulator.apply_event(event);
    }
    for event in pending {
        accumulator.apply_event(event);
    }
    accumulator
}

#[test]
fn movement_projection_matches_full_rebuild_and_folds_each_event_once() {
    let p0 = player(0);
    let p1 = player(1);
    let bands = [
        ("slow", "ground"),
        ("boost", "low_air"),
        ("supersonic", "high_air"),
    ];

    let mut projection = IncrementalMovementProjection::default();
    let mut committed: Vec<MovementEvent> = Vec::new();
    // What a per-frame full rebuild would have folded in total (the quadratic
    // amount): the sum of the committed length at every frame.
    let mut per_frame_rebuild_folds = 0usize;

    for frame in 0..60usize {
        let (speed_band, height_band) = bands[frame % bands.len()];

        // Each active player carries one in-progress pending event this frame
        // whose accumulated dt/distance grow with the frame index.
        let pending = vec![
            movement_event(
                p0.clone(),
                true,
                frame,
                1.0 + frame as f32 * 0.01,
                500.0 + frame as f32,
                12.0,
                speed_band,
                height_band,
            ),
            movement_event(
                p1.clone(),
                false,
                frame,
                0.8,
                1400.0,
                9.5,
                "boost",
                "ground",
            ),
        ];

        // Periodically a pending event finalizes into the committed stream,
        // mirroring how the calculator commits on classification changes.
        if frame % 4 == 0 {
            committed.push(movement_event(
                p0.clone(),
                true,
                frame,
                1.0,
                600.0,
                30.0,
                speed_band,
                height_band,
            ));
        }
        if frame % 6 == 0 {
            committed.push(movement_event(
                p1.clone(),
                false,
                frame,
                1.0,
                1500.0,
                25.0,
                "supersonic",
                "high_air",
            ));
        }

        let actual = projection.project(&committed, &pending);
        let expected = full_rebuild(&committed, &pending);
        assert_eq!(
            actual, expected,
            "frame {frame}: incremental projection diverged from full rebuild"
        );

        per_frame_rebuild_folds += committed.len();
    }

    // Anti-quadratic guarantee: each committed event is folded into the base
    // exactly once across the whole run, not re-folded every frame.
    assert_eq!(
        projection.committed_folds,
        committed.len(),
        "each committed event must be folded into the base exactly once"
    );
    assert!(
        per_frame_rebuild_folds > committed.len(),
        "the scenario must span many frames over a growing committed stream"
    );
    assert!(
        projection.committed_folds < per_frame_rebuild_folds,
        "incremental fold work ({}) must stay below the per-frame-rebuild work ({per_frame_rebuild_folds})",
        projection.committed_folds,
    );
}

#[test]
fn movement_projection_does_not_refold_unchanged_committed_events() {
    let p0 = player(0);
    let committed = vec![
        movement_event(p0.clone(), true, 0, 1.0, 700.0, 40.0, "boost", "low_air"),
        movement_event(
            p0.clone(),
            true,
            1,
            1.0,
            2300.0,
            55.0,
            "supersonic",
            "high_air",
        ),
    ];

    let mut projection = IncrementalMovementProjection::default();

    // First projection folds both committed events into the base.
    let first = projection.project(&committed, &[]);
    assert_eq!(projection.committed_folds, committed.len());
    assert_eq!(first, full_rebuild(&committed, &[]));

    // Re-projecting with the same committed stream (only the pending overlay
    // changes) must not re-fold or double-count committed events into the base.
    let pending = vec![movement_event(
        p0.clone(),
        true,
        2,
        0.5,
        900.0,
        10.0,
        "boost",
        "ground",
    )];
    let second = projection.project(&committed, &pending);
    assert_eq!(
        projection.committed_folds,
        committed.len(),
        "committed events must not be re-folded when the committed stream is unchanged"
    );
    assert_eq!(second, full_rebuild(&committed, &pending));
}

fn rebuilt_positioning(positioning: &PositioningCalculator) -> PositioningStatsAccumulator {
    let mut stats = PositioningStatsAccumulator::default();
    for event in positioning.activity_events().iter() {
        stats.apply_activity_event(event);
    }
    for event in positioning.field_third_events().iter() {
        stats.apply_field_third_event(event);
    }
    for event in positioning.field_half_events().iter() {
        stats.apply_field_half_event(event);
    }
    for event in positioning.ball_depth_events().iter() {
        stats.apply_ball_depth_event(event);
    }
    for event in positioning.depth_role_events().iter() {
        stats.apply_depth_role_event(event);
    }
    for event in positioning.ball_proximity_events().iter() {
        stats.apply_ball_proximity_event(event);
    }
    for event in positioning.shadow_defense_events().iter() {
        stats.apply_shadow_defense_event(event);
    }
    for (player, signal) in positioning.signals() {
        stats.apply_signal(player, signal);
    }
    stats
}

fn rebuilt_rotation(rotation: &RotationCalculator) -> RotationStatsAccumulator {
    let mut stats = RotationStatsAccumulator::with_first_man_stint_end_grace_seconds(
        rotation.config().first_man_stint_end_grace_seconds,
    );
    for event in rotation.role_events().iter() {
        stats.apply_role_event(event);
    }
    for event in rotation.first_man_change_events() {
        stats.apply_first_man_change_event(event);
    }
    stats
}

fn rebuilt<A: Default, E>(events: &[E], apply: impl Fn(&mut A, &E)) -> A {
    let mut stats = A::default();
    for event in events {
        apply(&mut stats, event);
    }
    stats
}

/// The stats projection used to rebuild these accumulators from every event
/// on every frame; the incremental folds must reproduce that bit for bit.
#[test]
fn incremental_stats_projections_match_full_rebuilds_over_a_replay() {
    use crate::stats::analysis_graph::graph_with_all_analysis_nodes;
    use crate::stats::analysis_graph::replay_test_support::{drive_graphs, parse_test_replay};

    let replay = parse_test_replay("assets/rlcs-2025-worlds-grand-final-flcn-nrg-g5.replay");
    let mut graphs = [graph_with_all_analysis_nodes()];
    let mut previous_touch_count = None;
    let mut touch_comparisons = 0;
    // About 80 seconds, covering two goals and their kickoffs.
    drive_graphs(&replay, &mut graphs, 2400, |graphs, input| {
        let graph = &graphs[0];
        let projection = graph.state::<StatsProjectionState>().unwrap();
        assert_eq!(
            projection.positioning,
            rebuilt_positioning(graph.state().unwrap())
        );
        assert_eq!(
            projection.rotation,
            rebuilt_rotation(graph.state().unwrap())
        );
        let ball_half = graph.state::<BallHalfCalculator>().unwrap();
        assert_eq!(
            projection.ball_half,
            rebuilt(
                &ball_half.projected_events(),
                BallHalfStatsAccumulator::apply_event
            )
        );
        let ball_third = graph.state::<BallThirdCalculator>().unwrap();
        assert_eq!(
            projection.ball_third,
            rebuilt(
                &ball_third.projected_events(),
                BallThirdStatsAccumulator::apply_event
            )
        );
        let territorial_pressure = graph.state::<TerritorialPressureCalculator>().unwrap();
        let mut expected_territorial_pressure: TerritorialPressureStatsAccumulator = rebuilt(
            &territorial_pressure.projected_events(),
            TerritorialPressureStatsAccumulator::apply_event,
        );
        expected_territorial_pressure
            .set_tracked_time(projection.territorial_pressure.stats().tracked_time);
        assert_eq!(
            projection.territorial_pressure,
            expected_territorial_pressure
        );

        // Touch stats are only re-derived on live frames or when a touch lands.
        let touch = graph.state::<TouchCalculator>().unwrap();
        let live_play = graph.state::<LivePlayState>().unwrap().is_live_play;
        if live_play || previous_touch_count != Some(touch.events().len()) {
            let frame = input.frame_info();
            let mut expected_touch = TouchStatsAccumulator::default();
            for event in touch.events() {
                expected_touch.apply_touch_event(event, &frame);
            }
            expected_touch.restore_current_last_touch_marker();
            assert_eq!(
                projection.touch, expected_touch,
                "frame {}",
                frame.frame_number
            );
            touch_comparisons += 1;
        }
        previous_touch_count = Some(touch.events().len());
    });
    assert!(touch_comparisons > 0);
}

fn touch_event(
    player_id: PlayerId,
    is_team_0: bool,
    frame: usize,
    time: f32,
    action: Option<&str>,
    travel_distance: Option<f32>,
) -> TouchClassificationEvent {
    let tags = TouchClassificationEvent::classification_tags(
        "medium_hit",
        "ground",
        "ground",
        "no_dodge",
        action,
        true,
        false,
    );
    TouchClassificationEvent {
        touch_id: Some(frame as u64),
        time,
        frame,
        sample_time: time,
        sample_frame: frame,
        player: player_id,
        player_position: None,
        ball_position: None,
        is_team_0,
        tags,
        role: RoleState::FirstMan,
        play_depth: PlayDepthState::BehindPlay,
        ball_speed_change: 500.0,
        ball_movement: travel_distance.map(|travel| TouchBallMovement {
            start_time: time,
            start_frame: frame,
            end_time: time + 0.1,
            end_frame: frame + 1,
            duration: 0.1,
            travel_distance: travel,
            advance_distance: travel,
            retreat_distance: 0.0,
            finalized: false,
        }),
    }
}

fn full_touch_rebuild(
    events: &[TouchClassificationEvent],
    sample_frame: &FrameInfo,
) -> TouchStatsAccumulator {
    let mut acc = TouchStatsAccumulator::default();
    acc.begin_sample(sample_frame);
    for event in events {
        acc.apply_touch_event(event, sample_frame);
    }
    acc.restore_current_last_touch_marker();
    acc
}

#[test]
fn touch_projection_matches_full_rebuild_with_retroactive_updates_and_non_live_freeze() {
    let p0 = player(0);
    let p1 = player(1);
    let mut projection = IncrementalTouchProjection::default();
    let mut events = vec![
        touch_event(p0.clone(), true, 1, 0.1, Some("clear"), Some(100.0)),
        touch_event(p1.clone(), false, 2, 0.2, None, None),
    ];

    let f2 = FrameInfo {
        frame_number: 2,
        time: 0.2,
        dt: 0.1,
        seconds_remaining: Some(300),
    };
    let mutable = BTreeSet::from([0usize, 1usize]);
    let mut actual = projection.project(&events, &mutable, &f2, true);
    actual.restore_current_last_touch_marker();
    assert_eq!(actual, full_touch_rebuild(&events, &f2));
    assert!(actual.player_stats()[&p1].is_last_touch);
    assert!(!actual.player_stats()[&p0].is_last_touch);
    assert_eq!(projection.base_folds, 0);

    // Retroactively mutate touch 0 (upgrade action + add ball movement) and push touch 2 for p0.
    events[0].tags.push(TouchTag {
        group: "possession".to_owned(),
        value: "advance".to_owned(),
    });
    events[0].ball_movement.as_mut().unwrap().travel_distance += 250.0;
    events.push(touch_event(p0.clone(), true, 3, 0.3, Some("shot"), None));

    // Touch 0 is no longer mutable; touches 1 and 2 are active per-player.
    let f3 = FrameInfo {
        frame_number: 3,
        time: 0.3,
        dt: 0.1,
        seconds_remaining: Some(300),
    };
    let mutable = BTreeSet::from([1usize, 2usize]);
    let mut actual = projection.project(&events, &mutable, &f3, true);
    actual.restore_current_last_touch_marker();
    assert_eq!(actual, full_touch_rebuild(&events, &f3));
    assert!(actual.player_stats()[&p0].is_last_touch);
    assert!(!actual.player_stats()[&p1].is_last_touch);
    assert_eq!(projection.base_folds, 1);

    // Non-live stoppage freezes recency timers at the last live frame (f3) and
    // preserves the last-touch marker while still folding finalized events.
    let f4 = FrameInfo {
        frame_number: 4,
        time: 0.4,
        dt: 0.1,
        seconds_remaining: Some(300),
    };
    let mutable = BTreeSet::from([2usize]);
    let mut actual = projection.project(&events, &mutable, &f4, false);
    actual.restore_current_last_touch_marker();
    assert_eq!(actual, full_touch_rebuild(&events, &f3));
    assert!(actual.player_stats()[&p0].is_last_touch);
    assert_eq!(actual.player_stats()[&p0].frames_since_last_touch, Some(0));
    assert_eq!(projection.base_folds, 2);
}

#[allow(clippy::too_many_arguments)]
fn test_frame_input(
    frame_number: usize,
    time: f32,
    dt: f32,
    ball_y: f32,
    game_state: Option<i32>,
    ball_has_been_hit: Option<bool>,
    kickoff_countdown_time: Option<i32>,
    touches: Vec<TouchEvent>,
    goal_events: Vec<GoalEvent>,
) -> FrameInput {
    let p0 = PlayerId::Steam(1);
    let p1 = PlayerId::Steam(2);
    FrameInput::from_parts(
        FrameInfo {
            frame_number,
            time,
            dt,
            seconds_remaining: Some(300),
        },
        GameplayState {
            game_state,
            ball_has_been_hit,
            kickoff_countdown_time,
            team_zero_score: Some(0),
            team_one_score: Some(0),
            current_in_game_team_player_counts: [1, 1],
            ..GameplayState::default()
        },
        BallFrameState::Present(BallSample {
            rigid_body: boxcars::RigidBody {
                sleeping: false,
                location: boxcars::Vector3f {
                    x: 0.0,
                    y: ball_y,
                    z: 93.0,
                },
                rotation: boxcars::Quaternion {
                    x: 0.0,
                    y: 0.0,
                    z: 0.0,
                    w: 1.0,
                },
                linear_velocity: Some(boxcars::Vector3f {
                    x: 0.0,
                    y: 0.0,
                    z: 0.0,
                }),
                angular_velocity: Some(boxcars::Vector3f {
                    x: 0.0,
                    y: 0.0,
                    z: 0.0,
                }),
            },
        }),
        PlayerFrameState {
            players: vec![
                PlayerSample {
                    player_id: p0,
                    is_team_0: true,
                    hitbox: default_car_hitbox(),
                    rigid_body: Some(boxcars::RigidBody {
                        sleeping: false,
                        location: boxcars::Vector3f {
                            x: 0.0,
                            y: -1000.0,
                            z: 17.0,
                        },
                        rotation: boxcars::Quaternion {
                            x: 0.0,
                            y: 0.0,
                            z: 0.0,
                            w: 1.0,
                        },
                        linear_velocity: Some(boxcars::Vector3f {
                            x: 0.0,
                            y: 0.0,
                            z: 0.0,
                        }),
                        angular_velocity: Some(boxcars::Vector3f {
                            x: 0.0,
                            y: 0.0,
                            z: 0.0,
                        }),
                    }),
                    boost_amount: Some(33.0),
                    last_boost_amount: Some(33.0),
                    boost_active: false,
                    dodge_active: false,
                    dodge_torque: None,
                    powerslide_active: false,
                    match_goals: Some(0),
                    match_assists: Some(0),
                    match_saves: Some(0),
                    match_shots: Some(0),
                    match_score: Some(0),
                },
                PlayerSample {
                    player_id: p1,
                    is_team_0: false,
                    hitbox: default_car_hitbox(),
                    rigid_body: Some(boxcars::RigidBody {
                        sleeping: false,
                        location: boxcars::Vector3f {
                            x: 0.0,
                            y: 1000.0,
                            z: 17.0,
                        },
                        rotation: boxcars::Quaternion {
                            x: 0.0,
                            y: 0.0,
                            z: 0.0,
                            w: 1.0,
                        },
                        linear_velocity: Some(boxcars::Vector3f {
                            x: 0.0,
                            y: 0.0,
                            z: 0.0,
                        }),
                        angular_velocity: Some(boxcars::Vector3f {
                            x: 0.0,
                            y: 0.0,
                            z: 0.0,
                        }),
                    }),
                    boost_amount: Some(33.0),
                    last_boost_amount: Some(33.0),
                    boost_active: false,
                    dodge_active: false,
                    dodge_torque: None,
                    powerslide_active: false,
                    match_goals: Some(0),
                    match_assists: Some(0),
                    match_saves: Some(0),
                    match_shots: Some(0),
                    match_score: Some(0),
                },
            ],
        },
        FrameEventsState {
            touch_events: touches,
            goal_events,
            ..FrameEventsState::default()
        },
    )
}

#[test]
fn live_ending_clip_does_not_double_count_pressure_time_and_matches_possession_backdating() {
    let mut graph = AnalysisGraph::new()
        .with_input_state_type::<FrameInput>()
        .with_node(StatsProjectionNode::new());
    let p0 = PlayerId::Steam(1);

    // 10 live frames at 0.5s each (total live time = 5.0s, dt = 0.5s per frame).
    // Team 0 touches at frame 2 (t=1.0) and frame 5 (t=2.5), then ball stays
    // loose until live clip ends at frame 10 (t=5.0).
    for frame_number in 1..=10usize {
        let time = frame_number as f32 * 0.5;
        let touches = if matches!(frame_number, 2 | 5) {
            vec![TouchEvent {
                touch_id: Some(frame_number as u64),
                time,
                frame: frame_number,
                team_is_team_0: true,
                player: Some(p0.clone()),
                player_position: None,
                closest_approach_distance: Some(50.0),
                contact_local_ball_position: None,
                contact_local_hitbox_point: None,
                contact_world_hitbox_point: None,
                dodge_contact: false,
            }]
        } else {
            Vec::new()
        };
        let input = test_frame_input(
            frame_number,
            time,
            0.5,
            2500.0,
            Some(1),
            Some(true),
            None,
            touches,
            Vec::new(),
        );
        graph.evaluate_with_state(&input).unwrap();
    }
    graph.finish().unwrap();

    let projection = graph.state::<StatsProjectionState>().unwrap();
    let possession_calc = graph.state::<PossessionCalculator>().unwrap();

    // Territorial pressure tracked_time must NOT double-count the final frame's dt (0.5s).
    assert!(
        (projection.territorial_pressure.stats().tracked_time - 5.0).abs() < 1e-4,
        "expected tracked_time=5.0, got {}",
        projection.territorial_pressure.stats().tracked_time
    );

    // Possession timeline events and StatsProjectionState must agree on the
    // backdated final stretch: [0.5..1.0] neutral, [1.0..2.5] team_zero, [2.5..5.0] neutral.
    let timeline_team_zero: f32 = possession_calc
        .events()
        .iter()
        .filter(|e| e.active && e.possession_state == "team_zero")
        .map(|e| e.duration)
        .sum();
    let timeline_neutral: f32 = possession_calc
        .events()
        .iter()
        .filter(|e| e.active && e.possession_state == "neutral")
        .map(|e| e.duration)
        .sum();
    let acc_stats = projection.possession.stats();

    assert!(
        (timeline_team_zero - 1.5).abs() < 1e-4,
        "expected backdated timeline team_zero=1.5s, got {timeline_team_zero}"
    );
    assert!(
        (timeline_neutral - 3.0).abs() < 1e-4,
        "expected backdated timeline neutral=3.0s, got {timeline_neutral}"
    );
    // Stats accumulator credits frame 1..=2 (1.0s) as neutral, frames 3..=5
    // (1.5s, matching the backdated timeline interval [1.0..2.5]) as team_zero,
    // and frames 6..=10 (2.5s) as neutral, for a total of 5.0s tracked time.
    assert!(
        (acc_stats.tracked_time - 5.0).abs() < 1e-4,
        "expected possession tracked_time=5.0, got {}",
        acc_stats.tracked_time
    );
    assert!(
        (acc_stats.team_zero_time - 1.5).abs() < 1e-4,
        "expected accumulator team_zero_time=1.5, got {}",
        acc_stats.team_zero_time
    );
    assert!(
        (acc_stats.neutral_time - 3.5).abs() < 1e-4,
        "expected accumulator neutral_time=3.5, got {}",
        acc_stats.neutral_time
    );
}

#[test]
fn incremental_touch_projection_freezes_timers_and_marker_during_non_live_frames() {
    let p0 = PlayerId::Steam(1);
    let mut projection = IncrementalTouchProjection::default();
    let touch = TouchClassificationEvent {
        touch_id: Some(10),
        time: 1.0,
        frame: 10,
        sample_time: 1.0,
        sample_frame: 10,
        player: p0.clone(),
        player_position: None,
        ball_position: None,
        is_team_0: true,
        tags: TouchClassificationEvent::classification_tags(
            "control", "ground", "ground", "no_dodge", None, true, false,
        ),
        role: RoleState::FirstMan,
        play_depth: PlayDepthState::BehindPlay,
        ball_speed_change: 500.0,
        ball_movement: None,
    };

    let live_frame = FrameInfo {
        frame_number: 20,
        time: 2.0,
        dt: 0.1,
        seconds_remaining: Some(298),
    };
    let mut live_stats = projection.project(
        std::slice::from_ref(&touch),
        &BTreeSet::new(),
        &live_frame,
        true,
    );
    live_stats.restore_current_last_touch_marker();
    let live_player = &live_stats.player_stats()[&p0];
    assert!(live_player.is_last_touch);
    assert_eq!(live_player.frames_since_last_touch, Some(10));
    assert_eq!(live_player.time_since_last_touch, Some(1.0));

    let non_live_frame = FrameInfo {
        frame_number: 25,
        time: 2.5,
        dt: 0.1,
        seconds_remaining: Some(298),
    };
    let mut frozen_stats = projection.project(&[touch], &BTreeSet::new(), &non_live_frame, false);
    frozen_stats.restore_current_last_touch_marker();
    let frozen_player = &frozen_stats.player_stats()[&p0];
    assert!(
        frozen_player.is_last_touch,
        "non-live stoppage should preserve master's frozen is_last_touch marker"
    );
    assert_eq!(
        frozen_player.frames_since_last_touch,
        Some(10),
        "non-live stoppage should freeze frames_since_last_touch at last live frame"
    );
    assert_eq!(
        frozen_player.time_since_last_touch,
        Some(1.0),
        "non-live stoppage should freeze time_since_last_touch at last live frame"
    );
}

#[test]
fn projection_materialization_request_skips_non_sampled_frames_and_matches_on_sampled_frames() {
    let mut always_graph = AnalysisGraph::new()
        .with_input_state_type::<FrameInput>()
        .with_node(StatsProjectionNode::new());
    let mut sampled_graph = AnalysisGraph::new()
        .with_input_state_type::<FrameInput>()
        .with_node(StatsProjectionNode::new());
    let p0 = PlayerId::Steam(1);

    for frame_number in 1..=20usize {
        let time = frame_number as f32 * 0.1;
        let input = test_frame_input(
            frame_number,
            time,
            0.1,
            2500.0,
            Some(1),
            Some(true),
            None,
            Vec::new(),
            Vec::new(),
        );

        let materialize = frame_number % 5 == 0;
        let request = StatsProjectionMaterialization { materialize };
        always_graph.evaluate_with_state(&input).unwrap();
        sampled_graph
            .evaluate_with_states(&[AnalysisStateRef::of(&input), AnalysisStateRef::of(&request)])
            .unwrap();

        let always = always_graph.state::<StatsProjectionState>().unwrap();
        let sampled = sampled_graph.state::<StatsProjectionState>().unwrap();
        if materialize {
            assert_eq!(
                sampled.movement.player_stats()[&p0],
                always.movement.player_stats()[&p0],
                "movement stats should match on materialized frame {frame_number}"
            );
            assert_eq!(
                sampled.ball_half.stats(),
                always.ball_half.stats(),
                "ball_half stats should match on materialized frame {frame_number}"
            );
            assert_eq!(
                sampled.boost.player_stats().get(&p0),
                always.boost.player_stats().get(&p0),
                "boost stats should match on materialized frame {frame_number}"
            );
        } else if frame_number < 5 {
            // Before the first materialized frame, overlay projections stay empty.
            assert!(
                sampled.movement.player_stats().is_empty(),
                "expected movement overlay to stay unmaterialized on frame {frame_number}"
            );
        }
    }

    always_graph.finish().unwrap();
    sampled_graph.finish().unwrap();

    let always = always_graph.state::<StatsProjectionState>().unwrap();
    let sampled = sampled_graph.state::<StatsProjectionState>().unwrap();
    assert_eq!(
        sampled.movement.player_stats()[&p0],
        always.movement.player_stats()[&p0]
    );
    assert_eq!(sampled.ball_half.stats(), always.ball_half.stats());
    assert_eq!(sampled.ball_third.stats(), always.ball_third.stats());
    assert_eq!(
        sampled.boost.player_stats().get(&p0),
        always.boost.player_stats().get(&p0)
    );
    assert_eq!(
        sampled.positioning.player_stats().get(&p0),
        always.positioning.player_stats().get(&p0)
    );
    assert_eq!(
        sampled.rotation.player_stats().get(&p0),
        always.rotation.player_stats().get(&p0)
    );
}

#[test]
fn boost_consistency_check_avoids_false_warnings_when_materialization_is_skipped() {
    let mut node = StatsProjectionNode::new();
    let mut boost = BoostCalculator::new();
    let p0 = PlayerId::Steam(1);

    for frame_number in 1..=10usize {
        let time = frame_number as f32 * 0.1;
        let input = test_frame_input(
            frame_number,
            time,
            0.1,
            2500.0,
            Some(1),
            Some(true),
            None,
            Vec::new(),
            Vec::new(),
        );
        let frame = input.frame_info();
        let gameplay = input.gameplay_state();
        let players = input.player_frame_state();
        let events = input.frame_events_state();
        let live_play = LivePlayState {
            gameplay_phase: GameplayPhase::ActivePlay,
            is_live_play: true,
        };

        // Players start with boost=33.0; if the consistency check read stale
        // `node.state.boost` (still empty while not materializing), it would
        // accumulate > BOOST_CURRENT_AMOUNT_SETTLE_FRAME_WINDOW frames of
        // bogus drift.
        boost
            .update_parts(
                &frame,
                &gameplay,
                &players,
                &events,
                &PlayerVerticalState::default(),
                &live_play,
            )
            .unwrap();
        node.check_boost_current_amount_consistency(&frame, &players, boost.boost_stats());
    }

    assert!(
        boost.boost_stats().player_stats().contains_key(&p0),
        "expected boost calculator to track player"
    );
    assert!(
        node.boost_current_amount_consistency
            .unresolved_warnings()
            .is_empty(),
        "expected no false-positive boost drift warnings when projection state is unmaterialized"
    );
}

#[test]
fn projected_stats_modules_prunes_dependencies_without_duplicates() {
    let empty_node = StatsProjectionNode::with_projected_modules(ProjectedStatsModules::EMPTY);
    let empty_deps = AnalysisNode::dependencies(&empty_node);
    let empty_names: Vec<_> = empty_deps.iter().map(|dep| dep.state_type_name()).collect();
    assert_eq!(empty_names.len(), 3);

    let boost_movement = StatsProjectionNode::with_projected_modules(
        ProjectedStatsModules::BOOST.union(ProjectedStatsModules::MOVEMENT),
    );
    let mut graph = AnalysisGraph::new()
        .with_input_state_type::<FrameInput>()
        .with_node(boost_movement);
    graph.resolve().expect("boost + movement graph resolves");
    let nodes: HashSet<&str> = graph.node_names().collect();
    assert!(nodes.contains("boost"));
    assert!(nodes.contains("movement"));
    assert!(!nodes.contains("touch"));
    assert!(!nodes.contains("bump"));
    assert!(!nodes.contains("positioning"));
    assert!(!nodes.contains("rotation"));
    assert!(!nodes.contains("possession"));

    // Shared dependencies (`ball_half`/`ball_third` for possession and
    // `dodge_reset` for dodge_reset + flip_reset) must not be duplicated.
    let shared = StatsProjectionNode::with_projected_modules(
        ProjectedStatsModules::POSSESSION
            .union(ProjectedStatsModules::BALL_HALF)
            .union(ProjectedStatsModules::BALL_THIRD)
            .union(ProjectedStatsModules::DODGE_RESET)
            .union(ProjectedStatsModules::FLIP_RESET),
    );
    let dep_ids: Vec<_> = AnalysisNode::dependencies(&shared)
        .into_iter()
        .map(|dep| dep.state_type_id())
        .collect();
    let unique_dep_ids: HashSet<_> = dep_ids.iter().copied().collect();
    assert_eq!(
        dep_ids.len(),
        unique_dep_ids.len(),
        "dependencies must not contain duplicates"
    );

    let default_node = StatsProjectionNode::new();
    let default_dep_ids: HashSet<_> = AnalysisNode::dependencies(&default_node)
        .into_iter()
        .map(|dep| dep.state_type_id())
        .collect();
    let with_xg_node = StatsProjectionNode::new().with_expected_goals();
    let with_xg_dep_ids: HashSet<_> = AnalysisNode::dependencies(&with_xg_node)
        .into_iter()
        .map(|dep| dep.state_type_id())
        .collect();
    assert_eq!(with_xg_dep_ids.len(), default_dep_ids.len() + 1);
}
