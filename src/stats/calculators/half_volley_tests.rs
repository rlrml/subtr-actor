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

fn ball(z: f32, velocity: glam::Vec3) -> BallFrameState {
    BallFrameState::Present(BallSample {
        rigid_body: rigid_body(glam::Vec3::new(0.0, 0.0, z), velocity),
    })
}

fn frame(frame_number: usize) -> FrameInfo {
    FrameInfo {
        frame_number,
        time: frame_number as f32 * 0.1,
        dt: 0.1,
        seconds_remaining: None,
    }
}

fn player(player_id: PlayerId, z: f32, dodge_active: bool) -> PlayerSample {
    PlayerSample {
        player_id,
        is_team_0: true,
        hitbox: default_car_hitbox(),
        rigid_body: Some(rigid_body(glam::Vec3::new(0.0, 0.0, z), glam::Vec3::ZERO)),
        boost_amount: None,
        last_boost_amount: None,
        boost_active: false,
        dodge_active,
        dodge_torque: None,
        powerslide_active: false,
        match_goals: None,
        match_assists: None,
        match_saves: None,
        match_shots: None,
        match_score: None,
    }
}

fn players(player_id: PlayerId, z: f32, dodge_active: bool) -> PlayerFrameState {
    PlayerFrameState {
        players: vec![player(player_id, z, dodge_active)],
    }
}

fn touch(frame_number: usize, player_id: PlayerId) -> TouchEvent {
    TouchEvent {
        touch_id: None,
        time: frame_number as f32 * 0.1,
        frame: frame_number,
        team_is_team_0: true,
        player: Some(player_id),
        player_position: None,
        closest_approach_distance: Some(0.0),
        contact_local_ball_position: None,
        contact_local_hitbox_point: None,
        contact_world_hitbox_point: None,
        dodge_contact: false,
    }
}

#[test]
fn records_half_volley_touch_after_floor_bounce() {
    let player_id = boxcars::RemoteId::Steam(1);
    let mut calculator = HalfVolleyCalculator::new();

    calculator
        .update(
            &frame(1),
            &ball(BALL_RADIUS_Z + 200.0, glam::Vec3::new(0.0, 0.0, -900.0)),
            &players(player_id.clone(), PLAYER_GROUND_Z_THRESHOLD, false),
            &TouchState::default(),
            &LivePlayState::active_play(),
        )
        .unwrap();
    calculator
        .update(
            &frame(2),
            &ball(BALL_RADIUS_Z + 5.0, glam::Vec3::new(0.0, 0.0, 400.0)),
            &players(player_id.clone(), PLAYER_GROUND_Z_THRESHOLD + 25.0, true),
            &TouchState::default(),
            &LivePlayState::active_play(),
        )
        .unwrap();
    calculator
        .update(
            &frame(4),
            &ball(BALL_RADIUS_Z + 80.0, glam::Vec3::new(0.0, 1600.0, 100.0)),
            &players(player_id.clone(), PLAYER_GROUND_Z_THRESHOLD + 80.0, true),
            &TouchState {
                touch_events: vec![touch(4, player_id.clone())],
                ..TouchState::default()
            },
            &LivePlayState::active_play(),
        )
        .unwrap();

    let event = calculator.events().first().expect("half-volley event");
    assert_eq!(event.player, player_id.clone());
    assert_eq!(event.bounce_frame, 2);
    assert_eq!(event.frame, 4);
    assert_eq!(calculator.team_zero_stats().count, 1);
    assert_eq!(calculator.player_stats().get(&player_id).unwrap().count, 1);
}

#[test]
fn rejects_slow_post_bounce_touches() {
    let player_id = boxcars::RemoteId::Steam(1);
    let mut calculator = HalfVolleyCalculator::new();

    calculator
        .update(
            &frame(1),
            &ball(BALL_RADIUS_Z + 200.0, glam::Vec3::new(0.0, 0.0, -900.0)),
            &players(player_id.clone(), PLAYER_GROUND_Z_THRESHOLD, false),
            &TouchState::default(),
            &LivePlayState::active_play(),
        )
        .unwrap();
    calculator
        .update(
            &frame(2),
            &ball(BALL_RADIUS_Z + 5.0, glam::Vec3::new(0.0, 0.0, 400.0)),
            &players(player_id.clone(), PLAYER_GROUND_Z_THRESHOLD + 25.0, true),
            &TouchState::default(),
            &LivePlayState::active_play(),
        )
        .unwrap();
    calculator
        .update(
            &frame(3),
            &ball(BALL_RADIUS_Z + 60.0, glam::Vec3::new(0.0, 800.0, 50.0)),
            &players(player_id.clone(), PLAYER_GROUND_Z_THRESHOLD + 80.0, true),
            &TouchState {
                touch_events: vec![touch(3, player_id)],
                ..TouchState::default()
            },
            &LivePlayState::active_play(),
        )
        .unwrap();

    assert!(calculator.events().is_empty());
}

#[test]
fn rejects_stale_bounces() {
    let player_id = boxcars::RemoteId::Steam(1);
    let mut calculator = HalfVolleyCalculator::with_config(HalfVolleyCalculatorConfig {
        max_bounce_to_touch_seconds: 0.2,
        ..HalfVolleyCalculatorConfig::default()
    });

    calculator
        .update(
            &frame(1),
            &ball(BALL_RADIUS_Z + 200.0, glam::Vec3::new(0.0, 0.0, -900.0)),
            &players(player_id.clone(), PLAYER_GROUND_Z_THRESHOLD, false),
            &TouchState::default(),
            &LivePlayState::active_play(),
        )
        .unwrap();
    calculator
        .update(
            &frame(2),
            &ball(BALL_RADIUS_Z + 5.0, glam::Vec3::new(0.0, 0.0, 400.0)),
            &players(player_id.clone(), PLAYER_GROUND_Z_THRESHOLD + 25.0, true),
            &TouchState::default(),
            &LivePlayState::active_play(),
        )
        .unwrap();
    calculator
        .update(
            &frame(6),
            &ball(BALL_RADIUS_Z + 60.0, glam::Vec3::new(0.0, 1600.0, 50.0)),
            &players(player_id.clone(), PLAYER_GROUND_Z_THRESHOLD + 80.0, true),
            &TouchState {
                touch_events: vec![touch(6, player_id)],
                ..TouchState::default()
            },
            &LivePlayState::active_play(),
        )
        .unwrap();

    assert!(calculator.events().is_empty());
}

#[test]
fn rejects_post_bounce_touch_without_dodge() {
    let player_id = boxcars::RemoteId::Steam(1);
    let mut calculator = HalfVolleyCalculator::new();

    calculator
        .update(
            &frame(1),
            &ball(BALL_RADIUS_Z + 200.0, glam::Vec3::new(0.0, 0.0, -900.0)),
            &players(player_id.clone(), PLAYER_GROUND_Z_THRESHOLD, false),
            &TouchState::default(),
            &LivePlayState::active_play(),
        )
        .unwrap();
    calculator
        .update(
            &frame(2),
            &ball(BALL_RADIUS_Z + 5.0, glam::Vec3::new(0.0, 0.0, 400.0)),
            &players(player_id.clone(), PLAYER_GROUND_Z_THRESHOLD + 25.0, false),
            &TouchState::default(),
            &LivePlayState::active_play(),
        )
        .unwrap();
    calculator
        .update(
            &frame(4),
            &ball(BALL_RADIUS_Z + 80.0, glam::Vec3::new(0.0, 1600.0, 100.0)),
            &players(player_id.clone(), PLAYER_GROUND_Z_THRESHOLD + 80.0, false),
            &TouchState {
                touch_events: vec![touch(4, player_id)],
                ..TouchState::default()
            },
            &LivePlayState::active_play(),
        )
        .unwrap();

    assert!(calculator.events().is_empty());
}

#[test]
fn rejects_dodge_without_recent_ground_contact() {
    let player_id = boxcars::RemoteId::Steam(1);
    let mut calculator = HalfVolleyCalculator::new();

    calculator
        .update(
            &frame(1),
            &ball(BALL_RADIUS_Z + 200.0, glam::Vec3::new(0.0, 0.0, -900.0)),
            &players(player_id.clone(), PLAYER_GROUND_Z_THRESHOLD + 120.0, false),
            &TouchState::default(),
            &LivePlayState::active_play(),
        )
        .unwrap();
    calculator
        .update(
            &frame(2),
            &ball(BALL_RADIUS_Z + 5.0, glam::Vec3::new(0.0, 0.0, 400.0)),
            &players(player_id.clone(), PLAYER_GROUND_Z_THRESHOLD + 120.0, true),
            &TouchState::default(),
            &LivePlayState::active_play(),
        )
        .unwrap();
    calculator
        .update(
            &frame(4),
            &ball(BALL_RADIUS_Z + 80.0, glam::Vec3::new(0.0, 1600.0, 100.0)),
            &players(player_id.clone(), PLAYER_GROUND_Z_THRESHOLD + 120.0, true),
            &TouchState {
                touch_events: vec![touch(4, player_id)],
                ..TouchState::default()
            },
            &LivePlayState::active_play(),
        )
        .unwrap();

    assert!(calculator.events().is_empty());
}

type RecordedHalfVolleyFrame = (usize, f32, [f32; 3], [f32; 3], f32, bool);

// Live capture soak-3 at 120 Hz (goal at 292.95 s): the ball lands on frames
// 34293-34295 (vz -394 -> +34 -> +234), so no adjacent pair holds both the
// approach and the rebound. Car 3 jumps from the ground, dodges on frame 34332,
// and strikes it on 34343. Frames between the bounce and the jump are elided.
#[allow(clippy::excessive_precision)]
const LIVE_MULTI_SAMPLE_FLOOR_BOUNCE: &[RecordedHalfVolleyFrame] = &[
    (
        34288,
        292.2570,
        [-18.426, -4879.698, 107.275],
        [233.510, -49.867, -367.204],
        17.0,
        false,
    ),
    (
        34289,
        292.2653,
        [-16.476, -4880.108, 104.171],
        [233.450, -49.847, -372.524],
        17.0,
        false,
    ),
    (
        34290,
        292.2737,
        [-14.532, -4880.519, 101.024],
        [233.390, -49.827, -377.844],
        17.0,
        false,
    ),
    (
        34291,
        292.2820,
        [-12.592, -4880.929, 97.830],
        [233.330, -49.807, -383.164],
        17.0,
        false,
    ),
    (
        34292,
        292.2904,
        [-10.652, -4881.338, 94.592],
        [233.270, -49.787, -388.478],
        17.0,
        false,
    ),
    (
        34293,
        292.2988,
        [-8.712, -4881.749, 91.308],
        [233.210, -49.767, -393.788],
        17.0,
        false,
    ),
    (
        34294,
        292.3071,
        [-7.288, -4881.961, 92.139],
        [170.907, -25.542, 34.358],
        17.0,
        false,
    ),
    (
        34295,
        292.3155,
        [-6.108, -4882.082, 94.341],
        [141.484, -14.104, 233.508],
        17.0,
        false,
    ),
    (
        34296,
        292.3239,
        [-4.928, -4882.201, 96.244],
        [141.444, -14.094, 228.027],
        17.0,
        false,
    ),
    (
        34314,
        292.4785,
        [16.822, -4884.422, 123.185],
        [140.704, -13.909, 126.884],
        17.0,
        false,
    ),
    (
        34331,
        292.6249,
        [37.298, -4886.395, 134.341],
        [140.004, -13.734, 31.656],
        58.4,
        false,
    ),
    (
        34332,
        292.6332,
        [38.468, -4886.505, 134.556],
        [139.964, -13.724, 26.226],
        60.6,
        true,
    ),
    (
        34343,
        292.7336,
        [52.887, -4891.509, 134.536],
        [187.542, -1033.510, 203.143],
        83.1,
        true,
    ),
];

#[test]
fn detects_a_floor_bounce_spread_over_several_high_rate_samples() {
    let player_id = boxcars::RemoteId::Steam(3);
    let mut calculator = HalfVolleyCalculator::new();
    let touch_frame = 34343;
    for &(frame_number, time, ball_position, ball_velocity, car_z, dodge_active) in
        LIVE_MULTI_SAMPLE_FLOOR_BOUNCE
    {
        let touch_events = if frame_number == touch_frame {
            vec![TouchEvent {
                time,
                team_is_team_0: false,
                ..touch(frame_number, player_id.clone())
            }]
        } else {
            Vec::new()
        };
        calculator
            .update(
                &FrameInfo {
                    frame_number,
                    time,
                    dt: 1.0 / 120.0,
                    seconds_remaining: None,
                },
                &BallFrameState::Present(BallSample {
                    rigid_body: rigid_body(
                        glam::Vec3::from_array(ball_position),
                        glam::Vec3::from_array(ball_velocity),
                    ),
                }),
                &players(player_id.clone(), car_z, dodge_active),
                &TouchState {
                    touch_events,
                    ..TouchState::default()
                },
                &LivePlayState::active_play(),
            )
            .unwrap();
    }

    let event = calculator.events().first().expect("half-volley event");
    assert_eq!(event.frame, touch_frame);
    assert_eq!(event.bounce_frame, 34295);
}
