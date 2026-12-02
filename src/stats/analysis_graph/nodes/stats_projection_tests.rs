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
    frame: &FrameInfo,
    live_play: bool,
) -> TouchStatsAccumulator {
    let mut acc = TouchStatsAccumulator::default();
    acc.begin_sample(frame);
    for event in events {
        acc.apply_touch_event(event, frame);
    }
    if !live_play {
        acc.set_current_last_touch_player(None);
    }
    acc.restore_current_last_touch_marker();
    acc
}

#[test]
fn touch_projection_matches_full_rebuild_with_retroactive_updates_and_non_live_marker() {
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
    assert_eq!(actual, full_touch_rebuild(&events, &f2, true));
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
    assert_eq!(actual, full_touch_rebuild(&events, &f3, true));
    assert!(actual.player_stats()[&p0].is_last_touch);
    assert!(!actual.player_stats()[&p1].is_last_touch);
    assert_eq!(projection.base_folds, 1);

    // Non-live frame with a new touch event must NEVER leave is_last_touch = true.
    events.push(touch_event(p1.clone(), false, 4, 0.4, Some("shot"), None));
    let f4 = FrameInfo {
        frame_number: 4,
        time: 0.4,
        dt: 0.1,
        seconds_remaining: Some(300),
    };
    let mutable = BTreeSet::from([2usize, 3usize]);
    let mut actual = projection.project(&events, &mutable, &f4, false);
    actual.restore_current_last_touch_marker();
    assert_eq!(actual, full_touch_rebuild(&events, &f4, false));
    assert!(
        actual
            .player_stats()
            .values()
            .all(|stats| !stats.is_last_touch),
        "non-live frame must never leave is_last_touch true"
    );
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
    // Stats accumulator credits frame 1 (dt=0.5s) as well as frames 2..=5 (2.0s)
    // / frames 6..=10 (2.5s): verify team_zero credit is non-zero and matches
    // the backdated frame range rather than being flushed entirely to neutral.
    assert!(
        acc_stats.team_zero_time > 0.0,
        "live-ending clip must credit team_zero possession in StatsProjectionState, got {:?}",
        acc_stats
    );
    assert!(
        (acc_stats.tracked_time - 5.0).abs() < 1e-4,
        "expected possession tracked_time=5.0, got {}",
        acc_stats.tracked_time
    );
    assert!(
        (acc_stats.team_zero_time - 1.5).abs() < 0.51,
        "expected accumulator team_zero_time near backdated 1.5s, got {}",
        acc_stats.team_zero_time
    );
}

struct StubWhiffNode {
    calculator: WhiffCalculator,
    event_to_emit_on_non_live: Option<WhiffEvent>,
}

impl AnalysisNode for StubWhiffNode {
    type State = WhiffCalculator;

    fn name(&self) -> &'static str {
        "whiff"
    }

    fn dependencies(&self) -> NodeDependencies {
        vec![live_play_dependency()]
    }

    fn evaluate(&mut self, ctx: &AnalysisStateContext<'_>) -> SubtrActorResult<()> {
        if !ctx.get::<LivePlayState>()?.is_live_play
            && let Some(event) = self.event_to_emit_on_non_live.take()
        {
            self.calculator.push_test_event(event);
        }
        Ok(())
    }

    fn state(&self) -> &Self::State {
        &self.calculator
    }
}

struct StubBeatenToBallNode {
    calculator: BeatenToBallCalculator,
    event_to_emit_on_non_live: Option<BeatenToBallEvent>,
}

impl AnalysisNode for StubBeatenToBallNode {
    type State = BeatenToBallCalculator;

    fn name(&self) -> &'static str {
        "beaten_to_ball"
    }

    fn dependencies(&self) -> NodeDependencies {
        vec![live_play_dependency()]
    }

    fn evaluate(&mut self, ctx: &AnalysisStateContext<'_>) -> SubtrActorResult<()> {
        if !ctx.get::<LivePlayState>()?.is_live_play
            && let Some(event) = self.event_to_emit_on_non_live.take()
        {
            self.calculator.push_test_event(event);
        }
        Ok(())
    }

    fn state(&self) -> &Self::State {
        &self.calculator
    }
}

#[test]
fn non_live_whiff_and_beaten_to_ball_events_are_not_dropped() {
    let p0 = PlayerId::Steam(1);
    let p1 = PlayerId::Steam(2);

    let mut graph = AnalysisGraph::new()
        .with_input_state_type::<FrameInput>()
        .with_node(StubWhiffNode {
            calculator: WhiffCalculator::new(),
            event_to_emit_on_non_live: Some(WhiffEvent {
                kind: WhiffEventKind::Whiff,
                start_time: 0.6,
                start_frame: 1,
                time: 0.8,
                frame: 1,
                resolved_time: 1.0,
                resolved_frame: 2,
                resolution_reason: WhiffResolutionReason::AttemptClassified,
                player: p0.clone(),
                player_position: None,
                is_team_0: true,
                closest_approach_distance: 150.0,
                forward_alignment: 0.9,
                approach_speed: 800.0,
                closing_speed_at_closest: Some(800.0),
                velocity_alignment_at_closest: Some(0.9),
                local_ball_position_at_closest: Some([150.0, 0.0, 0.0]),
                resolved_distance: Some(250.0),
                dodge_active: false,
                aerial: false,
                confidence: Some(0.9),
                disrupted_by: None,
            }),
        })
        .with_node(StubBeatenToBallNode {
            calculator: BeatenToBallCalculator::new(),
            event_to_emit_on_non_live: Some(BeatenToBallEvent {
                time: 0.9,
                frame: 2,
                player: p1.clone(),
                winner: p0.clone(),
                player_position: None,
                is_team_0: false,
                distance_at_touch: 200.0,
                margin_seconds: 0.25,
                approach_speed: 900.0,
                velocity_alignment: 0.9,
                aerial: false,
                dodge_active: false,
            }),
        })
        .with_node(StatsProjectionNode::new());

    // Frame 1: live play.
    let f1 = test_frame_input(
        1,
        0.5,
        0.5,
        0.0,
        Some(1),
        Some(true),
        None,
        Vec::new(),
        Vec::new(),
    );
    graph.evaluate_with_state(&f1).unwrap();

    // Frame 2: PostGoal (!live_play) where both whiff and beaten_to_ball resolve.
    let f2 = test_frame_input(
        2,
        1.0,
        0.5,
        0.0,
        Some(3),
        Some(true),
        None,
        Vec::new(),
        vec![GoalEvent {
            time: 1.0,
            frame: 2,
            scoring_team_is_team_0: true,
            player: Some(p0.clone()),
            player_position: None,
            team_zero_score: Some(1),
            team_one_score: Some(0),
        }],
    );
    graph.evaluate_with_state(&f2).unwrap();
    assert!(!graph.state::<LivePlayState>().unwrap().is_live_play);

    let projection = graph.state::<StatsProjectionState>().unwrap();
    assert_eq!(
        projection.whiff.player_stats()[&p0].whiff_count,
        1,
        "whiff resolved on a non-live frame must be folded into StatsProjectionState"
    );
    assert_eq!(
        projection.whiff.player_stats()[&p1].beaten_to_ball_count,
        1,
        "beaten_to_ball resolved on a non-live frame must be folded into StatsProjectionState"
    );
}

#[test]
fn opening_kickoff_speed_flip_window_stays_open_when_ball_has_been_hit_is_none() {
    let mut graph = AnalysisGraph::new()
        .with_input_state_type::<FrameInput>()
        .with_node(StatsProjectionNode::new());

    // Frame 1: countdown active opens kickoff window.
    let f1 = test_frame_input(
        1,
        0.1,
        0.1,
        0.0,
        Some(1),
        None,
        Some(3),
        Vec::new(),
        Vec::new(),
    );
    graph.evaluate_with_state(&f1).unwrap();
    assert!(
        graph
            .state::<SpeedFlipCalculator>()
            .unwrap()
            .kickoff_window_open()
    );

    // Frame 2: countdown ends, ball_has_been_hit is still None (opening kickoff).
    let f2 = test_frame_input(
        2,
        0.2,
        0.1,
        0.0,
        Some(1),
        None,
        Some(0),
        Vec::new(),
        Vec::new(),
    );
    graph.evaluate_with_state(&f2).unwrap();
    assert!(
        graph
            .state::<SpeedFlipCalculator>()
            .unwrap()
            .kickoff_window_open(),
        "opening kickoff with ball_has_been_hit == None must keep kickoff_window_open true"
    );

    // Frame 3: ball hit closes kickoff window.
    let f3 = test_frame_input(
        3,
        0.3,
        0.1,
        100.0,
        Some(1),
        Some(true),
        Some(0),
        Vec::new(),
        Vec::new(),
    );
    graph.evaluate_with_state(&f3).unwrap();
    assert!(
        !graph
            .state::<SpeedFlipCalculator>()
            .unwrap()
            .kickoff_window_open()
    );
}
