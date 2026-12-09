use super::*;

fn rigid_body(position: glam::Vec3) -> boxcars::RigidBody {
    moving_rigid_body(position, glam::Vec3::ZERO)
}

fn moving_rigid_body(position: glam::Vec3, velocity: glam::Vec3) -> boxcars::RigidBody {
    boxcars::RigidBody {
        sleeping: false,
        location: glam_to_vec(&position),
        rotation: boxcars::Quaternion {
            x: 0.0,
            y: 0.0,
            z: 0.0,
            w: 1.0,
        },
        linear_velocity: Some(glam_to_vec(&velocity)),
        angular_velocity: Some(glam_to_vec(&glam::Vec3::ZERO)),
    }
}

fn moving_ball(position: glam::Vec3, velocity: glam::Vec3) -> BallFrameState {
    BallFrameState::Present(BallSample {
        rigid_body: moving_rigid_body(position, velocity),
    })
}

fn moving_player(
    id: u64,
    is_team_0: bool,
    position: glam::Vec3,
    velocity: glam::Vec3,
) -> PlayerSample {
    PlayerSample {
        rigid_body: Some(moving_rigid_body(position, velocity)),
        ..player(id, is_team_0, position)
    }
}

fn ball(position: glam::Vec3) -> BallFrameState {
    BallFrameState::Present(BallSample {
        rigid_body: rigid_body(position),
    })
}

fn player(id: u64, is_team_0: bool, position: glam::Vec3) -> PlayerSample {
    PlayerSample {
        player_id: boxcars::RemoteId::Steam(id),
        is_team_0,
        hitbox: default_car_hitbox(),
        rigid_body: Some(rigid_body(position)),
        boost_amount: None,
        last_boost_amount: None,
        boost_active: false,
        dodge_active: false,
        dodge_torque: None,
        powerslide_active: false,
        match_goals: None,
        match_assists: None,
        match_saves: None,
        match_shots: None,
        match_score: None,
    }
}

fn frame(frame_number: usize, time: f32) -> FrameInfo {
    FrameInfo {
        frame_number,
        time,
        dt: 0.1,
        seconds_remaining: None,
    }
}

fn active_gameplay() -> GameplayState {
    GameplayState {
        ball_has_been_hit: Some(true),
        current_in_game_team_player_counts: [2, 0],
        ..Default::default()
    }
}

#[test]
fn positioning_excludes_nonfinite_candidates_from_proximity_ranking() {
    for invalid in [f32::NAN, f32::from_bits(0xffc0_0000), f32::INFINITY] {
        let mut calculator = PositioningCalculator::new();
        let players = PlayerFrameState {
            players: vec![
                player(1, true, glam::Vec3::splat(invalid)),
                player(2, true, glam::vec3(0.0, 1000.0, 0.0)),
            ],
        };
        calculator
            .update(
                &frame(1, 0.1),
                &active_gameplay(),
                &ball(glam::Vec3::ZERO),
                &players,
                &FrameEventsState::default(),
                &LivePlayState::active_play(),
                None,
            )
            .unwrap();
        let events = calculator.ball_proximity_events();
        let closest = events
            .iter()
            .find(|event| event.state.closest_to_ball_absolute)
            .unwrap();
        assert_eq!(closest.player, boxcars::RemoteId::Steam(2));
        assert!(closest.state.closest_to_ball_team);
        assert!(
            !events
                .iter()
                .any(|event| event.player == boxcars::RemoteId::Steam(1)
                    && (event.state.closest_to_ball_absolute
                        || event.state.closest_to_ball_team
                        || event.state.farthest_from_ball))
        );
    }
}

#[test]
fn proximity_debouncer_drops_nonfinite_current_candidate() {
    let player_one = boxcars::RemoteId::Steam(1);
    let player_two = boxcars::RemoteId::Steam(2);
    for invalid in [f32::NAN, f32::from_bits(0xffc0_0000), f32::INFINITY] {
        let mut selector = ClosestToBallDebouncer::default();
        let mut candidates = vec![
            ClosestToBallCandidate {
                player_idx: 0,
                player_id: &player_one,
                distance: 1.0,
            },
            ClosestToBallCandidate {
                player_idx: 1,
                player_id: &player_two,
                distance: 2.0,
            },
        ];
        assert_eq!(
            selector
                .select(&candidates, 0.1, 10.0, 1.0)
                .unwrap()
                .player_id,
            candidates[0].player_id
        );
        candidates[0].distance = invalid;
        assert_eq!(
            selector
                .select(&candidates, 0.1, 10.0, 1.0)
                .unwrap()
                .player_id,
            candidates[1].player_id
        );
    }
}

fn active_gameplay_with_teams(team_zero: usize, team_one: usize) -> GameplayState {
    GameplayState {
        ball_has_been_hit: Some(true),
        current_in_game_team_player_counts: [team_zero, team_one],
        ..Default::default()
    }
}

fn ball_depth_segments(margin: f32, start: f32, end: f32) -> Vec<(BallDepthState, f32)> {
    scalar_state_segments(
        start,
        end,
        &[-margin, margin],
        &[
            BallDepthState::BehindBall,
            BallDepthState::LevelWithBall,
            BallDepthState::AheadOfBall,
        ],
    )
}

#[test]
fn ball_depth_segments_treat_near_ball_band_as_level() {
    let segments = ball_depth_segments(150.0, -100.0, 100.0);
    assert_eq!(segments, vec![(BallDepthState::LevelWithBall, 1.0)]);
}

#[test]
fn ball_depth_segments_split_crossing_time_across_all_three_buckets() {
    let segments = ball_depth_segments(150.0, -300.0, 300.0);
    assert_eq!(segments.len(), 3);
    assert_eq!(segments[0].0, BallDepthState::BehindBall);
    assert!((segments[0].1 - 0.25).abs() < 1e-6);
    assert_eq!(segments[1].0, BallDepthState::LevelWithBall);
    assert!((segments[1].1 - 0.5).abs() < 1e-6);
    assert_eq!(segments[2].0, BallDepthState::AheadOfBall);
    assert!((segments[2].1 - 0.25).abs() < 1e-6);
}

#[test]
fn ball_depth_segments_count_boundary_point_as_in_front_not_level() {
    let segments = ball_depth_segments(150.0, 150.0, 150.0);
    assert_eq!(segments, vec![(BallDepthState::AheadOfBall, 1.0)]);
}

#[test]
fn positioning_facets_emit_coalesced_spans() {
    let mut calculator = PositioningCalculator::new();
    let gameplay = active_gameplay();
    let ball = ball(glam::Vec3::ZERO);
    let players = PlayerFrameState {
        players: vec![
            player(1, true, glam::vec3(0.0, -1000.0, 0.0)),
            player(2, true, glam::vec3(0.0, 1000.0, 0.0)),
        ],
    };

    for frame_number in 0..3 {
        calculator
            .update(
                &frame(frame_number, frame_number as f32 * 0.1),
                &gameplay,
                &ball,
                &players,
                &FrameEventsState::default(),
                &LivePlayState::active_play(),
                None,
            )
            .expect("positioning update should succeed");
    }
    calculator.flush_pending_events();

    let activity_events = calculator.activity_events();
    assert_eq!(activity_events.len(), 2);
    for event in &activity_events {
        assert_eq!(event.state, ActivityState::Tracked);
        assert_eq!(event.frame, 0);
        assert_eq!(event.end_frame, 2);
        assert!((event.duration - 0.3).abs() < 1e-6);
    }

    let depth_role_events = calculator.depth_role_events();
    let back_event = depth_role_events
        .iter()
        .find(|event| event.player == boxcars::RemoteId::Steam(1))
        .expect("back player depth role span should be emitted");
    assert_eq!(back_event.state, DepthRoleState::MostBack);
    let forward_event = depth_role_events
        .iter()
        .find(|event| event.player == boxcars::RemoteId::Steam(2))
        .expect("forward player depth role span should be emitted");
    assert_eq!(forward_event.state, DepthRoleState::MostForward);
}

#[test]
fn closest_to_ball_requires_stable_challenger_before_switching() {
    let mut calculator = PositioningCalculator::with_config(PositioningCalculatorConfig {
        closest_to_ball_switch_margin: 0.0,
        closest_to_ball_switch_min_seconds: 0.3,
        ..PositioningCalculatorConfig::default()
    });
    let gameplay = active_gameplay();
    let ball = ball(glam::Vec3::ZERO);

    let closest_player_by_frame = [
        (glam::vec3(100.0, 0.0, 0.0), glam::vec3(120.0, 0.0, 0.0), 1),
        (glam::vec3(100.0, 0.0, 0.0), glam::vec3(50.0, 0.0, 0.0), 1),
        (glam::vec3(100.0, 0.0, 0.0), glam::vec3(50.0, 0.0, 0.0), 1),
        (glam::vec3(100.0, 0.0, 0.0), glam::vec3(50.0, 0.0, 0.0), 2),
    ];

    for (frame_number, (player_one_position, player_two_position, expected_closest)) in
        closest_player_by_frame.iter().enumerate()
    {
        let players = PlayerFrameState {
            players: vec![
                player(1, true, *player_one_position),
                player(2, true, *player_two_position),
            ],
        };
        calculator
            .update(
                &frame(frame_number, frame_number as f32 * 0.1),
                &gameplay,
                &ball,
                &players,
                &FrameEventsState::default(),
                &LivePlayState::active_play(),
                None,
            )
            .expect("positioning update should succeed");

        let events = calculator.ball_proximity_events();
        let closest = events
            .iter()
            .find(|event| event.end_frame == frame_number && event.state.closest_to_ball_team)
            .expect("team closest span should cover the current frame");
        assert_eq!(closest.player, boxcars::RemoteId::Steam(*expected_closest));
        let absolute_closest = events
            .iter()
            .find(|event| event.end_frame == frame_number && event.state.closest_to_ball_absolute)
            .expect("absolute closest span should cover the current frame");
        assert_eq!(
            absolute_closest.player,
            boxcars::RemoteId::Steam(*expected_closest)
        );
    }
}

#[test]
fn shadow_defense_detects_retreating_goal_side_defender() {
    let mut calculator = PositioningCalculator::new();
    let gameplay = active_gameplay_with_teams(1, 1);
    let defender_id = boxcars::RemoteId::Steam(1);
    let attacker_id = boxcars::RemoteId::Steam(2);

    let samples = [
        (-1900.0, -700.0, -400.0),
        (-2000.0, -800.0, -500.0),
        (-2100.0, -900.0, -600.0),
    ];
    let retreat = glam::vec3(0.0, -1000.0, 0.0);
    for (frame_number, (defender_y, ball_y, attacker_y)) in samples.iter().enumerate() {
        let players = PlayerFrameState {
            players: vec![
                moving_player(1, true, glam::vec3(0.0, *defender_y, 0.0), retreat),
                moving_player(2, false, glam::vec3(0.0, *attacker_y, 0.0), retreat),
            ],
        };
        calculator
            .update(
                &frame(frame_number, frame_number as f32 * 0.1),
                &gameplay,
                &moving_ball(glam::vec3(0.0, *ball_y, 0.0), retreat),
                &players,
                &FrameEventsState::default(),
                &LivePlayState::active_play(),
                Some(&attacker_id),
            )
            .expect("positioning update should succeed");
    }
    calculator.flush_pending_events();

    let events = calculator.shadow_defense_events();
    assert_eq!(events.len(), 1);
    let event = &events[0];
    assert_eq!(event.player, defender_id);
    assert_eq!(event.state, ShadowDefenseState::Shadowing);
    assert_eq!(event.frame, 0);
    assert_eq!(event.end_frame, 2);
    assert!((event.duration - 0.3).abs() < 1e-6);
}

#[test]
fn shadow_defense_reads_sampled_velocity_not_position_steps() {
    // Replay positions often repeat or jump between samples while the car's
    // replicated velocity stays steady; the retreat test must not follow
    // those steps.
    let mut calculator = PositioningCalculator::new();
    let gameplay = active_gameplay_with_teams(1, 1);
    let attacker_id = boxcars::RemoteId::Steam(2);
    let retreat = glam::vec3(0.0, -700.0, 0.0);
    let steps = [0.0, -45.0, -45.0, -95.0, -95.0, -140.0, -140.0, -190.0];
    for (frame_number, step) in steps.iter().enumerate() {
        let players = PlayerFrameState {
            players: vec![
                moving_player(1, true, glam::vec3(0.0, -2000.0 + step, 0.0), retreat),
                moving_player(2, false, glam::vec3(0.0, -500.0 + step, 0.0), retreat),
            ],
        };
        let frame = FrameInfo {
            frame_number,
            time: frame_number as f32 / 30.0,
            dt: 1.0 / 30.0,
            seconds_remaining: None,
        };
        calculator
            .update(
                &frame,
                &gameplay,
                &moving_ball(glam::vec3(0.0, -700.0 + step, 0.0), retreat),
                &players,
                &FrameEventsState::default(),
                &LivePlayState::active_play(),
                Some(&attacker_id),
            )
            .expect("positioning update should succeed");
    }
    calculator.flush_pending_events();

    let events = calculator.shadow_defense_events();
    assert_eq!(events.len(), 1, "{events:?}");
    assert_eq!(events[0].frame, 0);
    assert_eq!(events[0].end_frame, steps.len() - 1);
}

include!("positioning_shadow_capture.rs.inc");

/// Feeds the live capture, either every frame or every `stride`-th frame with
/// the skipped frames' time folded in (as a 30 Hz replay would sample it).
fn shadow_spans_from_capture(stride: usize) -> Vec<(f32, f32)> {
    let mut calculator = PositioningCalculator::new();
    let gameplay = active_gameplay_with_teams(1, 1);
    let attacker_id = boxcars::RemoteId::Steam(2);
    let mut time = SHADOW_CAPTURE_START_TIME;
    let mut pending_dt = 0.0;
    let mut output_frame = 0;
    for (
        index,
        (dt, defender, defender_velocity, attacker, attacker_velocity, ball, ball_velocity),
    ) in SHADOW_CAPTURE.iter().enumerate()
    {
        time += dt;
        pending_dt += dt;
        if (index + 1) % stride != 0 {
            continue;
        }
        let players = PlayerFrameState {
            players: vec![
                moving_player(
                    1,
                    true,
                    glam::Vec3::from_array(*defender),
                    glam::Vec3::from_array(*defender_velocity),
                ),
                moving_player(
                    2,
                    false,
                    glam::Vec3::from_array(*attacker),
                    glam::Vec3::from_array(*attacker_velocity),
                ),
            ],
        };
        let frame = FrameInfo {
            frame_number: output_frame,
            time,
            dt: pending_dt,
            seconds_remaining: None,
        };
        calculator
            .update(
                &frame,
                &gameplay,
                &moving_ball(
                    glam::Vec3::from_array(*ball),
                    glam::Vec3::from_array(*ball_velocity),
                ),
                &players,
                &FrameEventsState::default(),
                &LivePlayState::active_play(),
                Some(&attacker_id),
            )
            .expect("positioning update should succeed");
        output_frame += 1;
        pending_dt = 0.0;
    }
    calculator.flush_pending_events();
    calculator
        .shadow_defense_events()
        .iter()
        .map(|event| (event.time, event.duration))
        .collect()
}

#[test]
fn shadow_defense_agrees_between_120hz_and_30hz_samples_of_a_live_capture() {
    let full_rate = shadow_spans_from_capture(1);
    let replay_rate = shadow_spans_from_capture(4);
    assert!(!full_rate.is_empty());
    assert_eq!(
        full_rate.len(),
        replay_rate.len(),
        "{full_rate:?} vs {replay_rate:?}"
    );
    for ((full_start, full_duration), (replay_start, replay_duration)) in
        full_rate.iter().zip(&replay_rate)
    {
        assert!(
            (full_start - replay_start).abs() <= 0.05,
            "{full_rate:?} vs {replay_rate:?}"
        );
        assert!(
            (full_duration - replay_duration).abs() <= 0.05,
            "{full_rate:?} vs {replay_rate:?}"
        );
    }
}

#[test]
fn shadow_defense_requires_opponent_possession() {
    let mut calculator = PositioningCalculator::new();
    let gameplay = active_gameplay_with_teams(1, 1);

    let samples = [(-1900.0, -700.0), (-2000.0, -800.0)];
    for (frame_number, (defender_y, ball_y)) in samples.iter().enumerate() {
        let players = PlayerFrameState {
            players: vec![
                player(1, true, glam::vec3(0.0, *defender_y, 0.0)),
                player(2, false, glam::vec3(0.0, -500.0, 0.0)),
            ],
        };
        calculator
            .update(
                &frame(frame_number, frame_number as f32 * 0.1),
                &gameplay,
                &ball(glam::vec3(0.0, *ball_y, 0.0)),
                &players,
                &FrameEventsState::default(),
                &LivePlayState::active_play(),
                None,
            )
            .expect("positioning update should succeed");
    }
    calculator.flush_pending_events();

    assert!(calculator.shadow_defense_events().is_empty());
}

#[test]
fn shadow_defense_excludes_immediate_close_challenge() {
    let mut calculator = PositioningCalculator::new();
    let gameplay = active_gameplay_with_teams(1, 1);
    let attacker_id = boxcars::RemoteId::Steam(2);

    let samples = [(-850.0, -700.0, -400.0), (-950.0, -800.0, -500.0)];
    for (frame_number, (defender_y, ball_y, attacker_y)) in samples.iter().enumerate() {
        let players = PlayerFrameState {
            players: vec![
                player(1, true, glam::vec3(0.0, *defender_y, 0.0)),
                player(2, false, glam::vec3(0.0, *attacker_y, 0.0)),
            ],
        };
        calculator
            .update(
                &frame(frame_number, frame_number as f32 * 0.1),
                &gameplay,
                &ball(glam::vec3(0.0, *ball_y, 0.0)),
                &players,
                &FrameEventsState::default(),
                &LivePlayState::active_play(),
                Some(&attacker_id),
            )
            .expect("positioning update should succeed");
    }
    calculator.flush_pending_events();

    assert!(calculator.shadow_defense_events().is_empty());
}
