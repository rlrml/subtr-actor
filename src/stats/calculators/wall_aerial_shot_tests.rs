use super::*;

fn rigid_body(position: glam::Vec3, velocity: glam::Vec3) -> boxcars::RigidBody {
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

fn frame(frame_number: usize, time: f32) -> FrameInfo {
    FrameInfo {
        frame_number,
        time,
        dt: 0.2,
        seconds_remaining: None,
    }
}

fn player_at(position: glam::Vec3) -> PlayerSample {
    PlayerSample {
        player_id: boxcars::RemoteId::Steam(1),
        is_team_0: true,
        hitbox: default_car_hitbox(),
        rigid_body: Some(rigid_body(position, glam::Vec3::ZERO)),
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

fn players(position: glam::Vec3) -> PlayerFrameState {
    PlayerFrameState {
        players: vec![player_at(position)],
    }
}

fn teammate_at(position: glam::Vec3) -> PlayerSample {
    PlayerSample {
        player_id: boxcars::RemoteId::Steam(2),
        ..player_at(position)
    }
}

fn touch(player: u64, frame: usize, time: f32) -> TouchEvent {
    TouchEvent {
        touch_id: None,
        time,
        frame,
        team_is_team_0: true,
        player: Some(boxcars::RemoteId::Steam(player)),
        player_position: None,
        closest_approach_distance: Some(0.0),
        contact_local_ball_position: None,
        contact_local_hitbox_point: None,
        contact_world_hitbox_point: None,
        dodge_contact: false,
    }
}

fn shot_ball() -> boxcars::RigidBody {
    rigid_body(
        glam::Vec3::new(3300.0, 0.0, 410.0),
        glam::Vec3::new(-300.0, 1400.0, 20.0),
    )
}

fn ball_at(body: &boxcars::RigidBody) -> BallFrameState {
    BallFrameState::Present(BallSample { rigid_body: *body })
}

#[derive(Default)]
struct Step {
    touches: Vec<TouchEvent>,
    shot: bool,
}

fn step(
    calculator: &mut WallAerialShotCalculator,
    frame_number: usize,
    time: f32,
    players: &PlayerFrameState,
    step: Step,
) {
    let ball = shot_ball();
    calculator
        .update(
            &frame(frame_number, time),
            &ball_at(&ball),
            players,
            &TouchState {
                touch_events: step.touches,
                ..TouchState::default()
            },
            &FrameEventsState {
                player_stat_events: if step.shot {
                    vec![shot_event(frame_number, time, &ball)]
                } else {
                    Vec::new()
                },
                ..FrameEventsState::default()
            },
            &LivePlayState::active_play(),
        )
        .unwrap();
}

fn take_off_from_left_wall(calculator: &mut WallAerialShotCalculator) {
    step(
        calculator,
        1,
        0.0,
        &players_on_wall(glam::Vec3::new(4080.0, 0.0, 260.0)),
        Step::default(),
    );
    step(
        calculator,
        2,
        0.2,
        &players(glam::Vec3::new(3350.0, 0.0, 330.0)),
        Step::default(),
    );
}

fn players_on_wall(position: glam::Vec3) -> PlayerFrameState {
    let (outward, _) = wall_outward_normal_and_distance(position);
    let rotation = glam_to_quat(&glam::Quat::from_rotation_arc(
        glam::Vec3::Z,
        (-outward).normalize(),
    ));
    let mut player = player_at(position);
    if let Some(rigid_body) = player.rigid_body.as_mut() {
        rigid_body.rotation = rotation;
    }
    PlayerFrameState {
        players: vec![player],
    }
}

fn shot_event(frame: usize, time: f32, ball_body: &boxcars::RigidBody) -> PlayerStatEvent {
    let player = boxcars::RemoteId::Steam(1);
    let player_body = rigid_body(glam::Vec3::new(3350.0, 0.0, 340.0), glam::Vec3::ZERO);
    PlayerStatEvent {
        time,
        frame,
        player: player.clone(),
        player_position: None,
        is_team_0: true,
        kind: PlayerStatEventKind::Shot,
        shot: Some(ShotEventMetadata::from_rigid_bodies(
            true,
            ball_body,
            Some(&player_body),
        )),
    }
}

#[test]
fn records_wall_aerial_shot_at_the_shooting_touch() {
    let player = boxcars::RemoteId::Steam(1);
    let mut calculator = WallAerialShotCalculator::new();
    take_off_from_left_wall(&mut calculator);
    step(
        &mut calculator,
        3,
        0.4,
        &players(glam::Vec3::new(3350.0, 0.0, 340.0)),
        Step {
            touches: vec![touch(1, 3, 0.4)],
            ..Step::default()
        },
    );
    // The shot credit replicates later, after the shooter has landed.
    step(
        &mut calculator,
        4,
        1.6,
        &players(glam::Vec3::new(2000.0, 0.0, 300.0)),
        Step::default(),
    );
    step(
        &mut calculator,
        5,
        1.7,
        &players(glam::Vec3::new(1000.0, 0.0, 17.0)),
        Step {
            shot: true,
            ..Step::default()
        },
    );

    let event = calculator.events().first().expect("wall aerial shot event");
    assert_eq!(event.player, player.clone());
    assert_eq!(event.wall, WallAerialWall::Left);
    assert_eq!(event.frame, 3);
    assert_eq!(event.player_position, [3350.0, 0.0, 340.0]);
    let stats = calculator.player_stats().get(&player).unwrap();
    assert_eq!(stats.count, 1);
}

#[test]
fn rejects_shooting_touch_with_wheels_back_on_the_wall() {
    let mut calculator = WallAerialShotCalculator::new();
    take_off_from_left_wall(&mut calculator);
    step(
        &mut calculator,
        3,
        0.4,
        &players_on_wall(glam::Vec3::new(4080.0, 0.0, 330.0)),
        Step {
            touches: vec![touch(1, 3, 0.4)],
            ..Step::default()
        },
    );
    step(
        &mut calculator,
        4,
        0.7,
        &players(glam::Vec3::new(3350.0, 0.0, 340.0)),
        Step {
            shot: true,
            ..Step::default()
        },
    );

    assert!(calculator.events().is_empty());
}

#[test]
fn rejects_wall_aerial_shot_whose_shooting_touch_preceded_the_takeoff() {
    let player = boxcars::RemoteId::Steam(1);
    let mut calculator = WallAerialShotCalculator::new();
    // Shot from the ground, then a wall ride and takeoff before the credit.
    step(
        &mut calculator,
        1,
        0.0,
        &players(glam::Vec3::new(3000.0, 0.0, 17.0)),
        Step {
            touches: vec![touch(1, 1, 0.0)],
            ..Step::default()
        },
    );
    step(
        &mut calculator,
        2,
        0.5,
        &players_on_wall(glam::Vec3::new(4080.0, 0.0, 260.0)),
        Step::default(),
    );
    step(
        &mut calculator,
        3,
        0.7,
        &players(glam::Vec3::new(3350.0, 0.0, 330.0)),
        Step {
            shot: true,
            ..Step::default()
        },
    );

    assert!(calculator.player_stats().get(&player).is_none());
    assert!(calculator.events().is_empty());
}

#[test]
fn rejects_wall_aerial_shot_after_a_teammate_touch() {
    let mut calculator = WallAerialShotCalculator::new();
    take_off_from_left_wall(&mut calculator);
    let both = |position: glam::Vec3| PlayerFrameState {
        players: vec![
            player_at(position),
            teammate_at(glam::Vec3::new(0.0, 3000.0, 17.0)),
        ],
    };
    step(
        &mut calculator,
        3,
        0.4,
        &both(glam::Vec3::new(3350.0, 0.0, 340.0)),
        Step {
            touches: vec![touch(1, 3, 0.4)],
            ..Step::default()
        },
    );
    step(
        &mut calculator,
        4,
        0.9,
        &both(glam::Vec3::new(2500.0, 0.0, 200.0)),
        Step {
            touches: vec![touch(2, 4, 0.9)],
            ..Step::default()
        },
    );
    step(
        &mut calculator,
        5,
        1.2,
        &both(glam::Vec3::new(2000.0, 0.0, 17.0)),
        Step {
            shot: true,
            ..Step::default()
        },
    );

    assert!(calculator.events().is_empty());
}

#[test]
fn rejects_wall_aerial_shot_after_returning_low_from_wall() {
    let player = boxcars::RemoteId::Steam(1);
    let mut calculator = WallAerialShotCalculator::new();
    step(
        &mut calculator,
        1,
        0.0,
        &players_on_wall(glam::Vec3::new(4080.0, 0.0, 260.0)),
        Step::default(),
    );
    step(
        &mut calculator,
        2,
        0.2,
        &players(glam::Vec3::new(2500.0, 0.0, 80.0)),
        Step::default(),
    );
    step(
        &mut calculator,
        3,
        0.4,
        &players(glam::Vec3::new(3350.0, 0.0, 340.0)),
        Step {
            touches: vec![touch(1, 3, 0.4)],
            shot: true,
        },
    );

    assert!(calculator.player_stats().get(&player).is_none());
    assert!(calculator.events().is_empty());
}

#[test]
fn rejects_wall_aerial_shot_from_stale_wall_contact() {
    let player = boxcars::RemoteId::Steam(1);
    let mut calculator = WallAerialShotCalculator::new();
    step(
        &mut calculator,
        1,
        0.0,
        &players_on_wall(glam::Vec3::new(4080.0, 0.0, 260.0)),
        Step::default(),
    );
    step(
        &mut calculator,
        2,
        2.6,
        &players(glam::Vec3::new(3350.0, 0.0, 330.0)),
        Step::default(),
    );
    step(
        &mut calculator,
        3,
        2.8,
        &players(glam::Vec3::new(3350.0, 0.0, 340.0)),
        Step {
            touches: vec![touch(1, 3, 2.8)],
            shot: true,
        },
    );

    assert!(calculator.player_stats().get(&player).is_none());
    assert!(calculator.events().is_empty());
}

#[test]
fn rejects_wall_aerial_shot_without_wall_takeoff() {
    let player = boxcars::RemoteId::Steam(1);
    let mut calculator = WallAerialShotCalculator::new();
    step(
        &mut calculator,
        1,
        0.0,
        &players(glam::Vec3::new(3350.0, 0.0, 340.0)),
        Step {
            touches: vec![touch(1, 1, 0.0)],
            shot: true,
        },
    );

    assert!(calculator.player_stats().get(&player).is_none());
    assert!(calculator.events().is_empty());
}
