use super::*;

fn ball(position: glam::Vec3, velocity: glam::Vec3) -> BallFrameState {
    BallFrameState::Present(BallSample {
        rigid_body: boxcars::RigidBody {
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
        },
    })
}

fn frame(frame_number: usize) -> FrameInfo {
    FrameInfo {
        frame_number,
        time: frame_number as f32 / 30.0,
        dt: 1.0 / 30.0,
        seconds_remaining: None,
    }
}

fn touch(frame_number: usize, player: u64, is_team_0: bool, contact: glam::Vec3) -> TouchEvent {
    TouchEvent {
        touch_id: None,
        time: frame_number as f32 / 30.0,
        frame: frame_number,
        team_is_team_0: is_team_0,
        player: Some(boxcars::RemoteId::Steam(player)),
        player_position: Some(glam_to_vec(&contact)),
        closest_approach_distance: Some(0.0),
        contact_local_ball_position: None,
        contact_local_hitbox_point: None,
        contact_world_hitbox_point: Some(contact.to_array()),
        dodge_contact: false,
    }
}

fn touches(touch_events: Vec<TouchEvent>) -> TouchState {
    TouchState {
        touch_events,
        ..TouchState::default()
    }
}

/// Runs a ball against the given surface position, touched on frame 2 by the
/// supplied touches, then launched at `exit_speed` along `exit_direction`.
fn run(
    ball_position: glam::Vec3,
    incoming: glam::Vec3,
    touch_events: Vec<TouchEvent>,
    exit: glam::Vec3,
) -> PinchCalculator {
    let mut calculator = PinchCalculator::new();
    let live = LivePlayState::active_play();
    calculator
        .update(
            &frame(1),
            &ball(ball_position, incoming),
            &TouchState::default(),
            &live,
        )
        .unwrap();
    calculator
        .update(
            &frame(2),
            &ball(ball_position, incoming),
            &touches(touch_events),
            &live,
        )
        .unwrap();
    for frame_number in 3..8 {
        calculator
            .update(
                &frame(frame_number),
                &ball(ball_position + exit * 0.03, exit),
                &TouchState::default(),
                &live,
            )
            .unwrap();
    }
    calculator.finish();
    calculator
}

const FLOOR_BALL: glam::Vec3 = glam::Vec3::new(-2000.0, 0.0, 95.0);

#[test]
fn car_driving_ball_into_floor_is_a_floor_pinch() {
    let calculator = run(
        FLOOR_BALL,
        glam::Vec3::new(0.0, 1800.0, 0.0),
        vec![touch(
            2,
            1,
            true,
            FLOOR_BALL + glam::Vec3::new(0.0, -40.0, 80.0),
        )],
        glam::Vec3::new(0.0, 4800.0, 300.0),
    );

    let event = calculator.events().first().expect("pinch event");
    assert_eq!(event.surface, PinchSurface::Floor);
    assert_eq!(event.player, boxcars::RemoteId::Steam(1));
    assert!(event.ball_speed > 4800.0);
}

#[test]
fn car_driving_ball_into_side_wall_is_a_wall_pinch() {
    let ball_position = glam::Vec3::new(4096.0 - 95.0, 500.0, 300.0);
    let calculator = run(
        ball_position,
        glam::Vec3::new(0.0, 900.0, 0.0),
        vec![touch(
            2,
            1,
            true,
            ball_position + glam::Vec3::new(-80.0, -40.0, 0.0),
        )],
        glam::Vec3::new(-200.0, 4600.0, 400.0),
    );

    assert_eq!(
        calculator.events().first().map(|event| event.surface),
        Some(PinchSurface::Wall)
    );
}

#[test]
fn hitting_a_floor_ball_from_below_its_center_is_not_a_pinch() {
    let calculator = run(
        FLOOR_BALL,
        glam::Vec3::ZERO,
        vec![touch(
            2,
            1,
            true,
            FLOOR_BALL + glam::Vec3::new(0.0, -90.0, -20.0),
        )],
        glam::Vec3::new(0.0, 4600.0, 500.0),
    );

    assert!(calculator.events().is_empty());
}

#[test]
fn slow_exit_is_not_a_pinch() {
    let calculator = run(
        FLOOR_BALL,
        glam::Vec3::new(0.0, 1800.0, 0.0),
        vec![touch(
            2,
            1,
            true,
            FLOOR_BALL + glam::Vec3::new(0.0, -40.0, 80.0),
        )],
        glam::Vec3::new(0.0, 3200.0, 200.0),
    );

    assert!(calculator.events().is_empty());
}

#[test]
fn opponent_contested_touch_is_a_fifty_fifty_not_a_pinch() {
    let calculator = run(
        FLOOR_BALL,
        glam::Vec3::ZERO,
        vec![
            touch(2, 1, true, FLOOR_BALL + glam::Vec3::new(0.0, -40.0, 80.0)),
            touch(2, 2, false, FLOOR_BALL + glam::Vec3::new(0.0, 90.0, 0.0)),
        ],
        glam::Vec3::new(4800.0, 0.0, 200.0),
    );

    assert!(calculator.events().is_empty());
}

#[test]
fn teammates_squeezing_the_ball_between_them_is_a_team_pinch() {
    let ball_position = glam::Vec3::new(0.0, 0.0, 600.0);
    let calculator = run(
        ball_position,
        glam::Vec3::new(0.0, 0.0, -300.0),
        vec![
            touch(2, 1, true, ball_position + glam::Vec3::new(-90.0, 0.0, 0.0)),
            touch(2, 2, true, ball_position + glam::Vec3::new(90.0, 0.0, 0.0)),
        ],
        glam::Vec3::new(0.0, 5200.0, 300.0),
    );

    assert_eq!(calculator.events().len(), 1);
    let event = &calculator.events()[0];
    assert_eq!(event.surface, PinchSurface::Teammate);
    assert_eq!(event.player, boxcars::RemoteId::Steam(1));
    assert_eq!(event.teammate, Some(boxcars::RemoteId::Steam(2)));
}
