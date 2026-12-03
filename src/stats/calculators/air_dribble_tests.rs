use super::*;
use crate::stats::calculators::ball_control_test_support::{ball, frame, player, rigid_body};

fn live_play() -> LivePlayState {
    LivePlayState {
        is_live_play: true,
        ..LivePlayState::default()
    }
}

fn player_with_id(
    player_id: PlayerId,
    is_team_0: bool,
    position: glam::Vec3,
    velocity: glam::Vec3,
) -> PlayerSample {
    PlayerSample {
        player_id,
        is_team_0,
        hitbox: default_car_hitbox(),
        rigid_body: Some(rigid_body(position, velocity)),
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

fn touch(
    frame: usize,
    time: f32,
    player: (PlayerId, bool),
    tags: (&str, &str),
    positions: (glam::Vec3, glam::Vec3),
) -> TouchClassificationEvent {
    let (player_position, ball_position) = positions;
    TouchClassificationEvent {
        touch_id: None,
        time,
        frame,
        sample_time: time,
        sample_frame: frame,
        player: player.0,
        player_position: Some(player_position.to_array()),
        ball_position: Some(ball_position.to_array()),
        is_team_0: player.1,
        tags: TouchClassificationEvent::classification_tags(
            tags.0, "high", tags.1, "none", None, false, false,
        ),
        role: RoleState::Unknown,
        play_depth: PlayDepthState::Unknown,
        ball_speed_change: 120.0,
        ball_movement: None,
    }
}

fn update(
    calculator: &mut AirDribbleCalculator,
    frame_number: usize,
    time: f32,
    player_position: glam::Vec3,
    ball_position: glam::Vec3,
    touches: &[TouchClassificationEvent],
) {
    calculator
        .update_with_touch_classification_events(
            &frame(frame_number, time),
            &ball(ball_position, glam::Vec3::new(200.0, 0.0, 0.0)),
            &PlayerFrameState {
                players: vec![player(player_position, glam::Vec3::new(200.0, 0.0, 0.0))],
            },
            &live_play(),
            touches,
        )
        .unwrap();
}

#[test]
fn low_ball_at_ground_opener_does_not_break_before_first_qualifying_air_touch() {
    let player_id = boxcars::RemoteId::Steam(1);
    let mut calculator = AirDribbleCalculator::new();
    let mut touches = Vec::new();

    let ground_player_position = glam::Vec3::new(0.0, 0.0, 17.0);
    let ground_ball_position = glam::Vec3::new(30.0, 0.0, 98.0);
    touches.push(touch(
        1,
        0.0,
        (player_id.clone(), true),
        ("control", "ground"),
        (ground_player_position, ground_ball_position),
    ));
    update(
        &mut calculator,
        1,
        0.0,
        ground_player_position,
        ground_ball_position,
        &touches,
    );
    update(
        &mut calculator,
        2,
        0.2,
        glam::Vec3::new(60.0, 0.0, 17.0),
        glam::Vec3::new(90.0, 0.0, 120.0),
        &touches,
    );

    for (frame_number, time, x, kind, player_z, ball_z) in [
        (3, 0.4, 120.0, "medium_hit", 360.0, 649.0),
        (5, 0.8, 260.0, "control", 365.0, 655.0),
    ] {
        let player_position = glam::Vec3::new(x, 0.0, player_z);
        let ball_position = glam::Vec3::new(x + 30.0, 0.0, ball_z);
        touches.push(touch(
            frame_number,
            time,
            (player_id.clone(), true),
            (kind, "air"),
            (player_position, ball_position),
        ));
        update(
            &mut calculator,
            frame_number,
            time,
            player_position,
            ball_position,
            &touches,
        );
    }

    calculator.finish().unwrap();

    assert_eq!(calculator.events().len(), 1);
    let event = &calculator.events()[0];
    assert_eq!(event.player_id, player_id);
    assert_eq!(event.kind, BallCarryKind::AirDribble);
    assert_eq!(event.touch_count, 3);
    assert_eq!(event.air_touch_count, 2);
    assert_eq!(
        event.air_dribble_origin,
        Some(AirDribbleOrigin::GroundToAir)
    );
}

#[test]
fn ball_returning_to_ground_between_touches_anchors_dribble_at_second_ground_opener() {
    let player_id = boxcars::RemoteId::Steam(1);
    let mut calculator = AirDribbleCalculator::new();
    let mut touches = Vec::new();

    // First ground touch pops the ball up...
    let first_opener_player = glam::Vec3::new(0.0, 0.0, 17.0);
    let first_opener_ball = glam::Vec3::new(30.0, 0.0, 98.0);
    touches.push(touch(
        1,
        0.0,
        (player_id.clone(), true),
        ("control", "ground"),
        (first_opener_player, first_opener_ball),
    ));
    update(
        &mut calculator,
        1,
        0.0,
        first_opener_player,
        first_opener_ball,
        &touches,
    );
    // ...the ball peaks in the air, then falls all the way back to resting
    // height before the player touches it again.
    update(
        &mut calculator,
        3,
        0.4,
        glam::Vec3::new(80.0, 0.0, 17.0),
        glam::Vec3::new(110.0, 0.0, 540.0),
        &touches,
    );
    update(
        &mut calculator,
        5,
        0.8,
        glam::Vec3::new(160.0, 0.0, 17.0),
        glam::Vec3::new(190.0, 0.0, 95.0),
        &touches,
    );

    // A second ground opener within the max touch gap must start a fresh
    // dribble instead of bridging across the grounded ball.
    let second_opener_player = glam::Vec3::new(220.0, 0.0, 17.0);
    let second_opener_ball = glam::Vec3::new(250.0, 0.0, 98.0);
    touches.push(touch(
        7,
        1.2,
        (player_id.clone(), true),
        ("control", "ground"),
        (second_opener_player, second_opener_ball),
    ));
    update(
        &mut calculator,
        7,
        1.2,
        second_opener_player,
        second_opener_ball,
        &touches,
    );

    for (frame_number, time, x) in [(9, 1.5, 300.0), (11, 1.9, 380.0)] {
        let player_position = glam::Vec3::new(x, 0.0, 360.0);
        let ball_position = glam::Vec3::new(x + 30.0, 0.0, 540.0);
        touches.push(touch(
            frame_number,
            time,
            (player_id.clone(), true),
            ("control", "air"),
            (player_position, ball_position),
        ));
        update(
            &mut calculator,
            frame_number,
            time,
            player_position,
            ball_position,
            &touches,
        );
    }

    calculator.finish().unwrap();

    assert_eq!(calculator.events().len(), 1);
    let event = &calculator.events()[0];
    assert_eq!(event.start_frame, 7);
    assert_eq!(event.start_time, 1.2);
    assert_eq!(event.touch_count, 3);
    assert_eq!(event.air_touch_count, 2);
    assert_eq!(
        event.air_dribble_origin,
        Some(AirDribbleOrigin::GroundToAir)
    );
}

#[test]
fn ground_opened_dribble_with_ball_staying_airborne_extends_across_gap() {
    let player_id = boxcars::RemoteId::Steam(1);
    let mut calculator = AirDribbleCalculator::new();
    let mut touches = Vec::new();

    let opener_player = glam::Vec3::new(0.0, 0.0, 17.0);
    let opener_ball = glam::Vec3::new(30.0, 0.0, 98.0);
    touches.push(touch(
        1,
        0.0,
        (player_id.clone(), true),
        ("control", "ground"),
        (opener_player, opener_ball),
    ));
    update(
        &mut calculator,
        1,
        0.0,
        opener_player,
        opener_ball,
        &touches,
    );
    // The ball stays well above resting height across a long between-touch
    // gap comparable to the grounded case above.
    for (frame_number, time, ball_z) in [(10, 0.4, 500.0), (30, 1.2, 640.0), (50, 2.0, 610.0)] {
        update(
            &mut calculator,
            frame_number,
            time,
            glam::Vec3::new(100.0, 0.0, 17.0),
            glam::Vec3::new(130.0, 0.0, ball_z),
            &touches,
        );
    }

    for (frame_number, time, x) in [(63, 2.5, 300.0), (73, 2.9, 380.0)] {
        let player_position = glam::Vec3::new(x, 0.0, 360.0);
        let ball_position = glam::Vec3::new(x + 30.0, 0.0, 540.0);
        touches.push(touch(
            frame_number,
            time,
            (player_id.clone(), true),
            ("control", "air"),
            (player_position, ball_position),
        ));
        update(
            &mut calculator,
            frame_number,
            time,
            player_position,
            ball_position,
            &touches,
        );
    }

    calculator.finish().unwrap();

    assert_eq!(calculator.events().len(), 1);
    let event = &calculator.events()[0];
    assert_eq!(event.start_frame, 1);
    assert_eq!(event.touch_count, 3);
    assert_eq!(event.air_touch_count, 2);
    assert_eq!(
        event.air_dribble_origin,
        Some(AirDribbleOrigin::GroundToAir)
    );
}

#[test]
fn low_ball_after_qualifying_air_touches_breaks_sequence() {
    let player_id = boxcars::RemoteId::Steam(1);
    let mut calculator = AirDribbleCalculator::new();
    let mut touches = Vec::new();

    for (frame_number, time, x, surface, player_z, ball_z) in [
        (1, 0.0, 0.0, "ground", 17.0, 98.0),
        (3, 0.4, 120.0, "air", 360.0, 520.0),
        (5, 0.8, 260.0, "air", 365.0, 530.0),
    ] {
        let player_position = glam::Vec3::new(x, 0.0, player_z);
        let ball_position = glam::Vec3::new(x + 30.0, 0.0, ball_z);
        touches.push(touch(
            frame_number,
            time,
            (player_id.clone(), true),
            ("control", surface),
            (player_position, ball_position),
        ));
        update(
            &mut calculator,
            frame_number,
            time,
            player_position,
            ball_position,
            &touches,
        );
    }

    update(
        &mut calculator,
        6,
        1.0,
        glam::Vec3::new(320.0, 0.0, 365.0),
        glam::Vec3::new(350.0, 0.0, 120.0),
        &touches,
    );

    assert_eq!(calculator.events().len(), 1);
    let event = &calculator.events()[0];
    assert_eq!(event.touch_count, 3);
    assert_eq!(event.air_touch_count, 2);
    assert_eq!(event.end_frame, 5);

    let player_position = glam::Vec3::new(260.0, 0.0, 360.0);
    let ball_position = glam::Vec3::new(290.0, 0.0, 520.0);
    touches.push(touch(
        7,
        1.2,
        (player_id, true),
        ("control", "air"),
        (player_position, ball_position),
    ));
    update(
        &mut calculator,
        7,
        1.2,
        player_position,
        ball_position,
        &touches,
    );

    calculator.finish().unwrap();

    assert_eq!(calculator.events().len(), 1);
}

#[test]
fn fewer_than_two_qualifying_air_touches_does_not_emit() {
    let player_id = boxcars::RemoteId::Steam(1);
    let mut calculator = AirDribbleCalculator::new();
    let mut touches = Vec::new();

    for (frame_number, time, surface) in [(1, 0.0, "ground"), (3, 0.4, "ground"), (5, 0.8, "air")] {
        let x = frame_number as f32 * 60.0;
        let player_position = glam::Vec3::new(x, 0.0, 360.0);
        let ball_position = glam::Vec3::new(x + 30.0, 0.0, 520.0);
        touches.push(touch(
            frame_number,
            time,
            (player_id.clone(), true),
            ("control", surface),
            (player_position, ball_position),
        ));
        update(
            &mut calculator,
            frame_number,
            time,
            player_position,
            ball_position,
            &touches,
        );
    }

    calculator.finish().unwrap();

    assert!(calculator.events().is_empty());
}

#[test]
fn wall_touches_do_not_count_toward_air_touch_threshold() {
    let player_id = boxcars::RemoteId::Steam(1);
    let mut calculator = AirDribbleCalculator::new();
    let mut touches = Vec::new();

    for (frame_number, time, surface, player_position, ball_position) in [
        (
            1,
            0.0,
            "wall",
            glam::Vec3::new(3300.0, 0.0, 180.0),
            glam::Vec3::new(3328.0, 0.0, 390.0),
        ),
        (
            3,
            0.4,
            "wall",
            glam::Vec3::new(3330.0, 0.0, 260.0),
            glam::Vec3::new(3358.0, 0.0, 460.0),
        ),
        (
            5,
            0.8,
            "air",
            glam::Vec3::new(340.0, 0.0, 360.0),
            glam::Vec3::new(370.0, 0.0, 540.0),
        ),
    ] {
        touches.push(touch(
            frame_number,
            time,
            (player_id.clone(), true),
            ("control", surface),
            (player_position, ball_position),
        ));
        update(
            &mut calculator,
            frame_number,
            time,
            player_position,
            ball_position,
            &touches,
        );
    }

    calculator.finish().unwrap();

    assert!(calculator.events().is_empty());
}

#[test]
fn wall_opener_plus_two_air_touches_emits_with_two_air_touches() {
    let player_id = boxcars::RemoteId::Steam(1);
    let mut calculator = AirDribbleCalculator::new();
    let mut touches = Vec::new();

    for (frame_number, time, surface, player_position, ball_position) in [
        (
            1,
            0.0,
            "wall",
            glam::Vec3::new(3300.0, 0.0, 180.0),
            glam::Vec3::new(3328.0, 0.0, 390.0),
        ),
        (
            3,
            0.4,
            "air",
            glam::Vec3::new(220.0, 0.0, 360.0),
            glam::Vec3::new(250.0, 0.0, 540.0),
        ),
        (
            5,
            0.8,
            "air",
            glam::Vec3::new(360.0, 0.0, 365.0),
            glam::Vec3::new(390.0, 0.0, 560.0),
        ),
    ] {
        touches.push(touch(
            frame_number,
            time,
            (player_id.clone(), true),
            ("control", surface),
            (player_position, ball_position),
        ));
        update(
            &mut calculator,
            frame_number,
            time,
            player_position,
            ball_position,
            &touches,
        );
    }

    calculator.finish().unwrap();

    assert_eq!(calculator.events().len(), 1);
    let event = &calculator.events()[0];
    assert_eq!(event.touch_count, 3);
    assert_eq!(event.air_touch_count, 2);
    assert_eq!(event.air_dribble_origin, Some(AirDribbleOrigin::WallToAir));
}

#[test]
fn different_player_touch_starts_a_new_sequence() {
    let first_player = boxcars::RemoteId::Steam(1);
    let second_player = boxcars::RemoteId::Steam(2);
    let mut calculator = AirDribbleCalculator::new();
    let mut touches = Vec::new();

    for (frame_number, time, player_id) in [
        (1, 0.0, first_player.clone()),
        (3, 0.4, first_player),
        (5, 0.8, second_player),
    ] {
        let x = frame_number as f32 * 60.0;
        let player_position = glam::Vec3::new(x, 0.0, 360.0);
        let ball_position = glam::Vec3::new(x + 30.0, 0.0, 520.0);
        touches.push(touch(
            frame_number,
            time,
            (player_id.clone(), true),
            ("control", "air"),
            (player_position, ball_position),
        ));
        calculator
            .update_with_touch_classification_events(
                &frame(frame_number, time),
                &ball(ball_position, glam::Vec3::new(200.0, 0.0, 0.0)),
                &PlayerFrameState {
                    players: vec![player_with_id(
                        player_id,
                        true,
                        player_position,
                        glam::Vec3::new(200.0, 0.0, 0.0),
                    )],
                },
                &live_play(),
                &touches,
            )
            .unwrap();
    }

    calculator.finish().unwrap();

    assert!(calculator.events().is_empty());
}

#[allow(clippy::too_many_arguments)]
fn update_full(
    calculator: &mut AirDribbleCalculator,
    frame_number: usize,
    time: f32,
    player_id: PlayerId,
    is_team_0: bool,
    player_position: glam::Vec3,
    ball_state: &BallFrameState,
    live_play_state: &LivePlayState,
    touches: &[TouchClassificationEvent],
) {
    calculator
        .update_with_touch_classification_events(
            &frame(frame_number, time),
            ball_state,
            &PlayerFrameState {
                players: vec![player_with_id(
                    player_id,
                    is_team_0,
                    player_position,
                    glam::Vec3::new(200.0, 0.0, 0.0),
                )],
            },
            live_play_state,
            touches,
        )
        .unwrap();
}

fn assert_approx(actual: f32, expected: f32) {
    assert!(
        (actual - expected).abs() < 1e-3,
        "expected {expected}, got {actual}"
    );
}

#[test]
fn preview_lifecycle_tracks_real_samples_and_freezes_completed_metrics_at_last_touch() {
    let player_id = boxcars::RemoteId::Steam(1);
    let mut calculator = AirDribbleCalculator::new();
    let mut touches = Vec::new();

    // 1. Ground opener: no preview yet.
    let opener_player = glam::Vec3::new(0.0, -500.0, 17.0);
    let opener_ball = glam::Vec3::new(100.0, -400.0, 98.0);
    touches.push(touch(
        10,
        1.0,
        (player_id.clone(), true),
        ("control", "ground"),
        (opener_player, opener_ball),
    ));
    update_full(
        &mut calculator,
        10,
        1.0,
        player_id.clone(),
        true,
        opener_player,
        &ball(opener_ball, glam::Vec3::new(0.0, 400.0, 500.0)),
        &live_play(),
        &touches,
    );
    assert!(calculator.active_preview(1.0).is_none());
    assert!(calculator.events().is_empty());

    // 2. First qualifying air touch: still no preview.
    let air1_player = glam::Vec3::new(150.0, -100.0, 380.0);
    let air1_ball = glam::Vec3::new(200.0, -50.0, 520.0);
    touches.push(touch(
        12,
        1.25,
        (player_id.clone(), true),
        ("control", "air"),
        (air1_player, air1_ball),
    ));
    update_full(
        &mut calculator,
        12,
        1.25,
        player_id.clone(),
        true,
        air1_player,
        &ball(air1_ball, glam::Vec3::new(0.0, 400.0, 200.0)),
        &live_play(),
        &touches,
    );
    assert!(calculator.active_preview(1.25).is_none());
    assert!(calculator.events().is_empty());

    // 3. Second qualifying air touch at 1.5s (last-touch duration 0.5s < 0.65s):
    // preview is exposed with touch_count=3 (incl. opener), air_touch_count=2,
    // qualified=false, and no emitted event yet.
    let air2_player = glam::Vec3::new(350.0, 0.0, 440.0);
    let air2_ball = glam::Vec3::new(400.0, 0.0, 580.0);
    touches.push(touch(
        15,
        1.5,
        (player_id.clone(), true),
        ("control", "air"),
        (air2_player, air2_ball),
    ));
    update_full(
        &mut calculator,
        15,
        1.5,
        player_id.clone(),
        true,
        air2_player,
        &ball(air2_ball, glam::Vec3::new(0.0, 400.0, 150.0)),
        &live_play(),
        &touches,
    );
    let preview: crate::stats::calculators::AirDribbleSnapshot = calculator
        .active_preview(1.5)
        .expect("preview should be exposed after second qualifying air touch");
    assert_eq!(preview.player_id, player_id);
    assert!(preview.is_team_0);
    assert_eq!(preview.start_frame, 10);
    assert_eq!(preview.last_touch_frame, 15);
    assert_eq!(preview.start_time, 1.0);
    assert_eq!(preview.last_touch_time, 1.5);
    assert_eq!(preview.touch_count, 3);
    assert_eq!(preview.air_touch_count, 2);
    assert_approx(preview.ball_advance, 400.0);
    assert_approx(preview.ball_distance, 500.0); // hypot(300, 400)
    assert!(!preview.qualified);
    assert!(calculator.events().is_empty());
    assert!(calculator.completed_preview(10).is_none());

    // 4. Subsequent frame at 1.8s (current_time - start_time = 0.8s >= 0.65s,
    // but last_touch_time - start_time = 0.5s < 0.65s): qualification MUST stay
    // false for UI continuity, while ball metrics track the real ball sample.
    let mid_ball = glam::Vec3::new(500.0, 200.0, 620.0);
    update_full(
        &mut calculator,
        18,
        1.8,
        player_id.clone(),
        true,
        glam::Vec3::new(450.0, 150.0, 480.0),
        &ball(mid_ball, glam::Vec3::new(0.0, 400.0, 100.0)),
        &live_play(),
        &touches,
    );
    let preview = calculator.active_preview(1.8).unwrap();
    assert!(!preview.qualified);
    assert_eq!(preview.last_touch_frame, 15);
    assert_eq!(preview.last_touch_time, 1.5);
    assert_approx(preview.ball_advance, 600.0);
    assert_approx(preview.ball_distance, (400.0_f32).hypot(600.0));
    assert!(calculator.events().is_empty());

    // 5. Third qualifying air touch at 2.0s (last-touch duration 1.0s >= 0.65s):
    // preview becomes qualified, still without emitting a completed event.
    let air3_player = glam::Vec3::new(650.0, 350.0, 500.0);
    let air3_ball = glam::Vec3::new(700.0, 400.0, 640.0);
    touches.push(touch(
        20,
        2.0,
        (player_id.clone(), true),
        ("control", "air"),
        (air3_player, air3_ball),
    ));
    update_full(
        &mut calculator,
        20,
        2.0,
        player_id.clone(),
        true,
        air3_player,
        &ball(air3_ball, glam::Vec3::new(0.0, 400.0, 50.0)),
        &live_play(),
        &touches,
    );
    let preview = calculator.active_preview(2.0).unwrap();
    assert!(preview.qualified);
    assert_eq!(preview.touch_count, 4);
    assert_eq!(preview.air_touch_count, 3);
    assert_eq!(preview.last_touch_frame, 20);
    assert_eq!(preview.last_touch_time, 2.0);
    assert_approx(preview.ball_advance, 800.0);
    assert_approx(preview.ball_distance, 1000.0); // hypot(600, 800)
    assert!(calculator.events().is_empty());

    // 6. Post-touch airborne flight advances active preview metrics...
    let flight_ball = glam::Vec3::new(1000.0, 800.0, 500.0);
    update_full(
        &mut calculator,
        22,
        2.2,
        player_id.clone(),
        true,
        glam::Vec3::new(850.0, 600.0, 460.0),
        &ball(flight_ball, glam::Vec3::new(0.0, 400.0, -200.0)),
        &live_play(),
        &touches,
    );
    let preview = calculator.active_preview(2.2).unwrap();
    assert_approx(preview.ball_advance, 1200.0);
    assert_approx(preview.ball_distance, (900.0_f32).hypot(1200.0));

    // ...and a frame missing a ball sample preserves the last real ball sample.
    update_full(
        &mut calculator,
        23,
        2.3,
        player_id.clone(),
        true,
        glam::Vec3::new(880.0, 640.0, 450.0),
        &BallFrameState::default(),
        &live_play(),
        &touches,
    );
    let preview = calculator.active_preview(2.3).unwrap();
    assert_approx(preview.ball_advance, 1200.0);
    assert_approx(preview.ball_distance, (900.0_f32).hypot(1200.0));

    // 7. Ball drops below AIR_DRIBBLE_MIN_BALL_Z far downfield: active preview
    // clears, event emits, and completed_preview freezes metrics at frame 20
    // (the last accepted touch), NOT the post-touch flight or drop positions.
    update_full(
        &mut calculator,
        25,
        2.5,
        player_id.clone(),
        true,
        glam::Vec3::new(900.0, 700.0, 420.0),
        &ball(
            glam::Vec3::new(1300.0, 1200.0, 220.0),
            glam::Vec3::new(0.0, 400.0, -400.0),
        ),
        &live_play(),
        &touches,
    );
    assert!(calculator.active_preview(2.5).is_none());
    assert_eq!(calculator.events().len(), 1);
    let event = &calculator.events()[0];
    let completed = calculator
        .completed_preview(event.start_frame)
        .expect("completed preview should match completed event start_frame");
    assert_eq!(completed.player_id, event.player_id);
    assert_eq!(completed.is_team_0, event.is_team_0);
    assert_eq!(completed.start_frame, event.start_frame);
    assert_eq!(completed.last_touch_frame, event.end_frame);
    assert_eq!(completed.start_time, event.start_time);
    assert_eq!(completed.last_touch_time, event.end_time);
    assert_eq!(completed.touch_count, event.touch_count);
    assert_eq!(completed.air_touch_count, event.air_touch_count);
    assert!(completed.qualified);
    assert_approx(completed.ball_advance, 800.0);
    assert_approx(completed.ball_distance, 1000.0);
    assert!(
        calculator
            .completed_preview(event.start_frame + 1)
            .is_none()
    );
}

#[test]
fn ball_metrics_sign_and_horizontal_displacement_work_for_both_teams() {
    for (is_team_0, start_y, forward_y, retreat_y) in [
        (true, -1000.0_f32, 200.0_f32, -1400.0_f32),
        (false, 1000.0_f32, -200.0_f32, 1400.0_f32),
    ] {
        let player_id = boxcars::RemoteId::Steam(if is_team_0 { 10 } else { 20 });
        let mut calculator = AirDribbleCalculator::new();
        let mut touches = Vec::new();

        let opener_ball = glam::Vec3::new(100.0, start_y, 98.0);
        let air1_ball = glam::Vec3::new(250.0, (start_y + forward_y) * 0.5, 520.0);
        let air2_ball = glam::Vec3::new(400.0, forward_y, 580.0);

        for (frame_number, time, surface, player_z, ball_pos) in [
            (1, 0.0, "ground", 17.0, opener_ball),
            (4, 0.4, "air", 380.0, air1_ball),
            (8, 0.9, "air", 420.0, air2_ball),
        ] {
            let player_pos = glam::Vec3::new(ball_pos.x - 30.0, ball_pos.y, player_z);
            touches.push(touch(
                frame_number,
                time,
                (player_id.clone(), is_team_0),
                ("control", surface),
                (player_pos, ball_pos),
            ));
            update_full(
                &mut calculator,
                frame_number,
                time,
                player_id.clone(),
                is_team_0,
                player_pos,
                &ball(ball_pos, glam::Vec3::new(0.0, 0.0, 50.0)),
                &live_play(),
                &touches,
            );
        }

        // Forward advance toward the team's attacking goal is positive for both teams.
        let forward_preview = calculator.active_preview(0.9).unwrap();
        assert_eq!(forward_preview.is_team_0, is_team_0);
        assert!(forward_preview.qualified);
        assert_approx(forward_preview.ball_advance, 1200.0);
        assert_approx(forward_preview.ball_distance, (300.0_f32).hypot(1200.0));

        // Retreating toward own goal produces negative signed ball_advance while
        // keeping horizontal ball_distance non-negative for Free Play.
        let retreat_ball = glam::Vec3::new(500.0, retreat_y, 550.0);
        update_full(
            &mut calculator,
            10,
            1.1,
            player_id.clone(),
            is_team_0,
            glam::Vec3::new(470.0, retreat_y, 410.0),
            &ball(retreat_ball, glam::Vec3::new(0.0, 0.0, 0.0)),
            &live_play(),
            &touches,
        );
        let retreat_preview = calculator.active_preview(1.1).unwrap();
        assert_approx(retreat_preview.ball_advance, -400.0);
        assert_approx(retreat_preview.ball_distance, (400.0_f32).hypot(400.0));

        // Completing freezes metrics at the last accepted touch (air2_ball).
        calculator.finish().unwrap();
        assert_eq!(calculator.events().len(), 1);
        let completed = calculator.completed_preview(1).unwrap();
        assert_eq!(completed.is_team_0, is_team_0);
        assert_approx(completed.ball_advance, 1200.0);
        assert_approx(completed.ball_distance, (300.0_f32).hypot(1200.0));
    }
}

#[test]
fn pure_air_two_touch_preview_abandons_without_unearned_credit_on_landing() {
    let player_id = boxcars::RemoteId::Steam(1);
    let mut calculator = AirDribbleCalculator::new();
    let mut touches = Vec::new();

    for (frame_number, time, y) in [(1, 0.0, 0.0), (5, 0.8, 400.0)] {
        let player_pos = glam::Vec3::new(0.0, y - 30.0, 420.0);
        let ball_pos = glam::Vec3::new(0.0, y, 560.0);
        touches.push(touch(
            frame_number,
            time,
            (player_id.clone(), true),
            ("control", "air"),
            (player_pos, ball_pos),
        ));
        update_full(
            &mut calculator,
            frame_number,
            time,
            player_id.clone(),
            true,
            player_pos,
            &ball(ball_pos, glam::Vec3::new(0.0, 300.0, 0.0)),
            &live_play(),
            &touches,
        );
    }

    // Two air touches (no opener) expose an unqualified preview even when duration >= 0.65s.
    let preview = calculator.active_preview(0.8).unwrap();
    assert_eq!(preview.touch_count, 2);
    assert_eq!(preview.air_touch_count, 2);
    assert!(!preview.qualified);
    assert!(calculator.events().is_empty());

    // Dribbler lands on the ground: stale preview terminates with no credit.
    update_full(
        &mut calculator,
        7,
        1.0,
        player_id,
        true,
        glam::Vec3::new(0.0, 500.0, 17.0),
        &ball(
            glam::Vec3::new(0.0, 500.0, 520.0),
            glam::Vec3::new(0.0, 300.0, 0.0),
        ),
        &live_play(),
        &touches,
    );
    assert!(calculator.active_preview(1.0).is_none());
    assert!(calculator.events().is_empty());
    assert!(calculator.completed_preview(1).is_none());
}

#[test]
fn ceiling_bounce_terminates_unqualified_and_qualified_previews_immediately() {
    let player_id = boxcars::RemoteId::Steam(1);

    // Unqualified preview (2 air touches only): ceiling bounce clears preview without credit.
    let mut unqualified = AirDribbleCalculator::new();
    let mut touches = Vec::new();
    for (frame_number, time, y) in [(1, 0.0, 0.0), (5, 0.8, 300.0)] {
        let player_pos = glam::Vec3::new(0.0, y, 1600.0);
        let ball_pos = glam::Vec3::new(0.0, y, 1750.0);
        touches.push(touch(
            frame_number,
            time,
            (player_id.clone(), true),
            ("control", "air"),
            (player_pos, ball_pos),
        ));
        update_full(
            &mut unqualified,
            frame_number,
            time,
            player_id.clone(),
            true,
            player_pos,
            &ball(ball_pos, glam::Vec3::new(0.0, 200.0, 400.0)),
            &live_play(),
            &touches,
        );
    }
    assert!(unqualified.active_preview(0.8).is_some());

    // Ball touches the ceiling (SOCCAR_CEILING_Z - BALL_RADIUS_Z ≈ 1951.25) while player stays airborne.
    update_full(
        &mut unqualified,
        6,
        0.9,
        player_id.clone(),
        true,
        glam::Vec3::new(0.0, 350.0, 1650.0),
        &ball(
            glam::Vec3::new(0.0, 400.0, 1945.0),
            glam::Vec3::new(0.0, 200.0, -300.0),
        ),
        &live_play(),
        &touches,
    );
    assert!(unqualified.active_preview(0.9).is_none());
    assert!(unqualified.events().is_empty());
    assert!(unqualified.completed_preview(1).is_none());

    // Qualified preview: wall rebound immediately finalizes and freezes metrics at last touch.
    let mut qualified = AirDribbleCalculator::new();
    let mut q_touches = Vec::new();
    for (frame_number, time, surface, player_pos, ball_pos) in [
        (
            1,
            0.0,
            "ground",
            glam::Vec3::new(3500.0, 0.0, 17.0),
            glam::Vec3::new(3500.0, 0.0, 98.0),
        ),
        (
            4,
            0.4,
            "air",
            glam::Vec3::new(3650.0, 300.0, 420.0),
            glam::Vec3::new(3700.0, 300.0, 560.0),
        ),
        (
            8,
            0.9,
            "air",
            glam::Vec3::new(3750.0, 600.0, 480.0),
            glam::Vec3::new(3800.0, 600.0, 600.0),
        ),
    ] {
        q_touches.push(touch(
            frame_number,
            time,
            (player_id.clone(), true),
            ("control", surface),
            (player_pos, ball_pos),
        ));
        update_full(
            &mut qualified,
            frame_number,
            time,
            player_id.clone(),
            true,
            player_pos,
            &ball(ball_pos, glam::Vec3::new(300.0, 200.0, 0.0)),
            &live_play(),
            &q_touches,
        );
    }
    assert!(qualified.active_preview(0.9).unwrap().qualified);
    assert!(qualified.events().is_empty());

    // Ball rebounds off the side wall (|x| = 4096, radius 92.75 => contact at x >= 3988.25).
    update_full(
        &mut qualified,
        9,
        1.0,
        player_id,
        true,
        glam::Vec3::new(3500.0, 700.0, 480.0),
        &ball(
            glam::Vec3::new(3995.0, 900.0, 620.0),
            glam::Vec3::new(-250.0, 200.0, 0.0),
        ),
        &live_play(),
        &q_touches,
    );
    assert!(qualified.active_preview(1.0).is_none());
    assert_eq!(qualified.events().len(), 1);
    let completed = qualified.completed_preview(1).unwrap();
    assert_eq!(completed.last_touch_frame, 8);
    assert_approx(completed.ball_advance, 600.0);
    assert_approx(completed.ball_distance, (300.0_f32).hypot(600.0));
}

#[test]
fn high_ball_no_touch_timeout_terminates_stale_preview() {
    let player_id = boxcars::RemoteId::Steam(1);

    // Unqualified preview times out while ball stays high and player stays airborne.
    let mut unqualified = AirDribbleCalculator::new();
    let mut u_touches = Vec::new();
    for (frame_number, time, y) in [(1, 0.0, 0.0), (4, 0.5, 200.0)] {
        let player_pos = glam::Vec3::new(0.0, y, 500.0);
        let ball_pos = glam::Vec3::new(0.0, y, 700.0);
        u_touches.push(touch(
            frame_number,
            time,
            (player_id.clone(), true),
            ("control", "air"),
            (player_pos, ball_pos),
        ));
        update_full(
            &mut unqualified,
            frame_number,
            time,
            player_id.clone(),
            true,
            player_pos,
            &ball(ball_pos, glam::Vec3::new(0.0, 100.0, 0.0)),
            &live_play(),
            &u_touches,
        );
    }
    assert!(unqualified.active_preview(3.4).is_some());
    assert!(unqualified.active_preview(3.6).is_none());

    update_full(
        &mut unqualified,
        40,
        3.6,
        player_id.clone(),
        true,
        glam::Vec3::new(0.0, 300.0, 520.0),
        &ball(
            glam::Vec3::new(0.0, 500.0, 900.0),
            glam::Vec3::new(0.0, 100.0, 0.0),
        ),
        &live_play(),
        &u_touches,
    );
    assert!(unqualified.active_preview(3.6).is_none());
    assert!(unqualified.events().is_empty());
    assert!(unqualified.completed_preview(1).is_none());

    // Qualified preview times out while ball stays high: finalizes with frozen last-touch metrics.
    let mut qualified = AirDribbleCalculator::new();
    let mut q_touches = Vec::new();
    for (frame_number, time, surface, player_z, ball_pos) in [
        (1, 0.0, "ground", 17.0, glam::Vec3::new(0.0, 0.0, 98.0)),
        (4, 0.4, "air", 420.0, glam::Vec3::new(0.0, 200.0, 620.0)),
        (8, 0.9, "air", 460.0, glam::Vec3::new(100.0, 500.0, 720.0)),
    ] {
        let player_pos = glam::Vec3::new(ball_pos.x, ball_pos.y - 30.0, player_z);
        q_touches.push(touch(
            frame_number,
            time,
            (player_id.clone(), true),
            ("control", surface),
            (player_pos, ball_pos),
        ));
        update_full(
            &mut qualified,
            frame_number,
            time,
            player_id.clone(),
            true,
            player_pos,
            &ball(ball_pos, glam::Vec3::new(0.0, 150.0, 0.0)),
            &live_play(),
            &q_touches,
        );
    }
    assert!(qualified.active_preview(3.8).is_some());
    assert!(qualified.active_preview(4.0).is_none());

    update_full(
        &mut qualified,
        45,
        4.0,
        player_id,
        true,
        glam::Vec3::new(200.0, 900.0, 520.0),
        &ball(
            glam::Vec3::new(400.0, 1400.0, 950.0),
            glam::Vec3::new(0.0, 150.0, 0.0),
        ),
        &live_play(),
        &q_touches,
    );
    assert!(qualified.active_preview(4.0).is_none());
    assert_eq!(qualified.events().len(), 1);
    let completed = qualified.completed_preview(1).unwrap();
    assert_eq!(completed.last_touch_frame, 8);
    assert_approx(completed.ball_advance, 500.0);
    assert_approx(completed.ball_distance, (100.0_f32).hypot(500.0));
}

#[test]
fn non_live_play_clears_unqualified_and_finalizes_qualified_previews() {
    let player_id = boxcars::RemoteId::Steam(1);
    let non_live = LivePlayState::default();

    // Unqualified preview abandoned on non-live play without unearned credit.
    let mut unqualified = AirDribbleCalculator::new();
    let mut u_touches = Vec::new();
    for (frame_number, time, y) in [(1, 0.0, 0.0), (4, 0.5, 250.0)] {
        let player_pos = glam::Vec3::new(0.0, y, 420.0);
        let ball_pos = glam::Vec3::new(0.0, y, 560.0);
        u_touches.push(touch(
            frame_number,
            time,
            (player_id.clone(), true),
            ("control", "air"),
            (player_pos, ball_pos),
        ));
        update_full(
            &mut unqualified,
            frame_number,
            time,
            player_id.clone(),
            true,
            player_pos,
            &ball(ball_pos, glam::Vec3::new(0.0, 200.0, 0.0)),
            &live_play(),
            &u_touches,
        );
    }
    assert!(unqualified.active_preview(0.5).is_some());

    update_full(
        &mut unqualified,
        5,
        0.6,
        player_id.clone(),
        true,
        glam::Vec3::new(0.0, 300.0, 420.0),
        &ball(
            glam::Vec3::new(0.0, 320.0, 560.0),
            glam::Vec3::new(0.0, 200.0, 0.0),
        ),
        &non_live,
        &u_touches,
    );
    assert!(unqualified.active_preview(0.6).is_none());
    assert!(unqualified.events().is_empty());
    assert!(unqualified.completed_preview(1).is_none());

    // Qualified preview finalizes on non-live play (e.g. goal scored) frozen at last touch.
    let mut qualified = AirDribbleCalculator::new();
    let mut q_touches = Vec::new();
    for (frame_number, time, surface, player_z, ball_pos) in [
        (1, 0.0, "ground", 17.0, glam::Vec3::new(0.0, 3500.0, 98.0)),
        (4, 0.4, "air", 400.0, glam::Vec3::new(0.0, 4200.0, 540.0)),
        (8, 0.9, "air", 420.0, glam::Vec3::new(0.0, 4800.0, 560.0)),
    ] {
        let player_pos = glam::Vec3::new(0.0, ball_pos.y - 30.0, player_z);
        q_touches.push(touch(
            frame_number,
            time,
            (player_id.clone(), true),
            ("control", surface),
            (player_pos, ball_pos),
        ));
        update_full(
            &mut qualified,
            frame_number,
            time,
            player_id.clone(),
            true,
            player_pos,
            &ball(ball_pos, glam::Vec3::new(0.0, 600.0, 0.0)),
            &live_play(),
            &q_touches,
        );
    }
    assert!(qualified.active_preview(0.9).unwrap().qualified);

    update_full(
        &mut qualified,
        10,
        1.1,
        player_id,
        true,
        glam::Vec3::new(0.0, 5000.0, 420.0),
        &ball(
            glam::Vec3::new(0.0, 5300.0, 520.0),
            glam::Vec3::new(0.0, 600.0, 0.0),
        ),
        &non_live,
        &q_touches,
    );
    assert!(qualified.active_preview(1.1).is_none());
    assert_eq!(qualified.events().len(), 1);
    let completed = qualified.completed_preview(1).unwrap();
    assert_eq!(completed.last_touch_frame, 8);
    assert_approx(completed.ball_advance, 1300.0);
    assert_approx(completed.ball_distance, 1300.0);
}

#[test]
fn rewind_abandons_in_progress_previews_without_credit_and_recovers_cleanly() {
    let player_id = boxcars::RemoteId::Steam(1);
    let mut calculator = AirDribbleCalculator::new();
    let mut touches = Vec::new();

    for (frame_number, time, surface, player_z, ball_pos) in [
        (10, 1.0, "ground", 17.0, glam::Vec3::new(0.0, 0.0, 98.0)),
        (14, 1.4, "air", 400.0, glam::Vec3::new(0.0, 300.0, 540.0)),
        (18, 1.9, "air", 420.0, glam::Vec3::new(0.0, 600.0, 560.0)),
    ] {
        let player_pos = glam::Vec3::new(0.0, ball_pos.y - 30.0, player_z);
        touches.push(touch(
            frame_number,
            time,
            (player_id.clone(), true),
            ("control", surface),
            (player_pos, ball_pos),
        ));
        update_full(
            &mut calculator,
            frame_number,
            time,
            player_id.clone(),
            true,
            player_pos,
            &ball(ball_pos, glam::Vec3::new(0.0, 300.0, 0.0)),
            &live_play(),
            &touches,
        );
    }

    assert!(calculator.active_preview(1.9).unwrap().qualified);
    // Querying active_preview at a rewound or non-finite time hides the preview.
    assert!(calculator.active_preview(1.5).is_none());
    assert!(calculator.active_preview(f32::NAN).is_none());

    // Rewinding frame/time and truncating touches must abandon the unfinished
    // preview without panicking or crediting a completed event.
    touches.clear();
    update_full(
        &mut calculator,
        2,
        0.2,
        player_id.clone(),
        true,
        glam::Vec3::new(0.0, 0.0, 400.0),
        &ball(
            glam::Vec3::new(0.0, 0.0, 540.0),
            glam::Vec3::new(0.0, 100.0, 0.0),
        ),
        &live_play(),
        &touches,
    );
    assert!(calculator.active_preview(0.2).is_none());
    assert!(calculator.events().is_empty());
    assert!(calculator.completed_preview(10).is_none());

    // A fresh air dribble after the rewind tracks and completes normally.
    for (frame_number, time, surface, player_z, ball_pos) in [
        (5, 0.5, "ground", 17.0, glam::Vec3::new(0.0, -200.0, 98.0)),
        (8, 0.9, "air", 400.0, glam::Vec3::new(0.0, 100.0, 540.0)),
        (12, 1.3, "air", 420.0, glam::Vec3::new(300.0, 200.0, 560.0)),
    ] {
        let player_pos = glam::Vec3::new(ball_pos.x, ball_pos.y - 30.0, player_z);
        touches.push(touch(
            frame_number,
            time,
            (player_id.clone(), true),
            ("control", surface),
            (player_pos, ball_pos),
        ));
        update_full(
            &mut calculator,
            frame_number,
            time,
            player_id.clone(),
            true,
            player_pos,
            &ball(ball_pos, glam::Vec3::new(0.0, 300.0, 0.0)),
            &live_play(),
            &touches,
        );
    }

    let preview = calculator.active_preview(1.3).unwrap();
    assert_eq!(preview.start_frame, 5);
    assert!(preview.qualified);
    calculator.finish().unwrap();

    assert_eq!(calculator.events().len(), 1);
    let completed = calculator.completed_preview(5).unwrap();
    assert_eq!(completed.start_frame, 5);
    assert_eq!(completed.last_touch_frame, 12);
    assert_approx(completed.ball_advance, 400.0);
    assert_approx(completed.ball_distance, 500.0);
}

#[test]
fn multiple_completed_dribbles_retain_distinct_completed_previews() {
    let player_id = boxcars::RemoteId::Steam(1);
    let mut calculator = AirDribbleCalculator::new();
    let mut touches = Vec::new();

    // First dribble starting at frame 1.
    for (frame_number, time, surface, player_z, ball_pos) in [
        (1, 0.0, "ground", 17.0, glam::Vec3::new(0.0, 0.0, 98.0)),
        (4, 0.4, "air", 400.0, glam::Vec3::new(0.0, 200.0, 540.0)),
        (8, 0.8, "air", 420.0, glam::Vec3::new(0.0, 500.0, 560.0)),
    ] {
        let player_pos = glam::Vec3::new(0.0, ball_pos.y - 30.0, player_z);
        touches.push(touch(
            frame_number,
            time,
            (player_id.clone(), true),
            ("control", surface),
            (player_pos, ball_pos),
        ));
        update_full(
            &mut calculator,
            frame_number,
            time,
            player_id.clone(),
            true,
            player_pos,
            &ball(ball_pos, glam::Vec3::new(0.0, 300.0, 0.0)),
            &live_play(),
            &touches,
        );
    }
    // End first dribble via low ball.
    update_full(
        &mut calculator,
        10,
        1.0,
        player_id.clone(),
        true,
        glam::Vec3::new(0.0, 600.0, 420.0),
        &ball(
            glam::Vec3::new(0.0, 650.0, 200.0),
            glam::Vec3::new(0.0, 300.0, -300.0),
        ),
        &live_play(),
        &touches,
    );

    // Second dribble starting at frame 20.
    for (frame_number, time, surface, player_z, ball_pos) in [
        (20, 2.0, "ground", 17.0, glam::Vec3::new(0.0, -1000.0, 98.0)),
        (24, 2.4, "air", 400.0, glam::Vec3::new(300.0, -600.0, 540.0)),
        (28, 2.9, "air", 420.0, glam::Vec3::new(600.0, -200.0, 560.0)),
    ] {
        let player_pos = glam::Vec3::new(ball_pos.x, ball_pos.y - 30.0, player_z);
        touches.push(touch(
            frame_number,
            time,
            (player_id.clone(), true),
            ("control", surface),
            (player_pos, ball_pos),
        ));
        update_full(
            &mut calculator,
            frame_number,
            time,
            player_id.clone(),
            true,
            player_pos,
            &ball(ball_pos, glam::Vec3::new(0.0, 300.0, 0.0)),
            &live_play(),
            &touches,
        );
    }
    calculator.finish().unwrap();

    assert_eq!(calculator.events().len(), 2);
    let first = calculator.completed_preview(1).unwrap();
    let second = calculator.completed_preview(20).unwrap();
    assert_eq!(first.last_touch_frame, 8);
    assert_approx(first.ball_advance, 500.0);
    assert_approx(first.ball_distance, 500.0);
    assert_eq!(second.last_touch_frame, 28);
    assert_approx(second.ball_advance, 800.0);
    assert_approx(second.ball_distance, 1000.0);
}

#[test]
fn a_dribble_started_on_a_dropshot_slanted_wall_comes_off_the_wall() {
    // On a slanted wall of the hexagon, far from both its x and y extents.
    let arena = ArenaGeometry::DROPSHOT;
    let (wall, outward, distance) = arena.nearest_wall(glam::Vec3::new(3500.0, 2000.0, 400.0));
    assert_eq!(wall, ArenaWall::Corner);
    let start = glam::Vec3::new(3500.0, 2000.0, 400.0) + outward * (distance - 40.0);
    assert_eq!(
        AirDribblePolicy::origin(&arena, start),
        AirDribbleOrigin::WallToAir
    );
    assert_eq!(
        AirDribblePolicy::origin(
            &ArenaGeometry::STANDARD_SOCCAR,
            glam::Vec3::new(1500.0, 2000.0, 400.0)
        ),
        AirDribbleOrigin::GroundToAir
    );
}
