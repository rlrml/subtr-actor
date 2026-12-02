use super::*;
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
