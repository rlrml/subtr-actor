use super::*;

fn rigid_body(
    position: glam::Vec3,
    velocity: glam::Vec3,
    angular_velocity: glam::Vec3,
) -> boxcars::RigidBody {
    rigid_body_with_yaw(position, velocity, 0.0, angular_velocity)
}

fn rigid_body_with_yaw(
    position: glam::Vec3,
    velocity: glam::Vec3,
    yaw: f32,
    local_angular_velocity: glam::Vec3,
) -> boxcars::RigidBody {
    let rotation = glam::Quat::from_rotation_z(yaw);
    boxcars::RigidBody {
        sleeping: false,
        location: glam_to_vec(&position),
        rotation: glam_to_quat(&rotation),
        linear_velocity: Some(glam_to_vec(&velocity)),
        angular_velocity: Some(glam_to_vec(&(rotation * local_angular_velocity))),
    }
}

fn player(dodge_active: bool) -> PlayerSample {
    player_with_yaw_and_angular_velocity(dodge_active, 0.0, glam::Vec3::new(0.0, 5.0, 0.0))
}

fn player_with_yaw_and_angular_velocity(
    dodge_active: bool,
    yaw: f32,
    local_angular_velocity: glam::Vec3,
) -> PlayerSample {
    PlayerSample {
        player_id: boxcars::RemoteId::Steam(1),
        is_team_0: true,
        hitbox: default_car_hitbox(),
        rigid_body: Some(rigid_body_with_yaw(
            glam::Vec3::new(0.0, 0.0, 17.0),
            // Setup balls in these fixtures sit at a fixed position (a stationary
            // carry), so the car shares their velocity — otherwise the carry gate
            // (ball must track the car) would read a car driving under a loose
            // ball. Car linear velocity is otherwise unused by flick detection.
            glam::Vec3::ZERO,
            yaw,
            local_angular_velocity,
        )),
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

fn ball(position: glam::Vec3, velocity: glam::Vec3) -> BallFrameState {
    BallFrameState::Present(BallSample {
        rigid_body: rigid_body(position, velocity, glam::Vec3::ZERO),
    })
}

fn frame(frame_number: usize, time: f32) -> FrameInfo {
    FrameInfo {
        frame_number,
        time,
        dt: 0.1,
        seconds_remaining: None,
    }
}

fn players(dodge_active: bool) -> PlayerFrameState {
    PlayerFrameState {
        players: vec![player(dodge_active)],
    }
}

/// A single team-zero car with an explicit linear velocity, for exercising the
/// carry gate (ball-tracks-car) against a moving car.
fn moving_players(dodge_active: bool, velocity: glam::Vec3) -> PlayerFrameState {
    PlayerFrameState {
        players: vec![PlayerSample {
            player_id: boxcars::RemoteId::Steam(1),
            is_team_0: true,
            hitbox: default_car_hitbox(),
            rigid_body: Some(rigid_body(
                glam::Vec3::new(0.0, 0.0, 17.0),
                velocity,
                glam::Vec3::new(0.0, 5.0, 0.0),
            )),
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
        }],
    }
}

fn touch_state(touch_events: Vec<TouchEvent>) -> TouchState {
    TouchState {
        touch_events,
        last_touch_player: Some(boxcars::RemoteId::Steam(1)),
        last_touch_team_is_team_0: Some(true),
        ..TouchState::default()
    }
}

fn live_play() -> LivePlayState {
    LivePlayState {
        is_live_play: true,
        ..LivePlayState::default()
    }
}

/// Horizontal run velocity shared by the car and the carried ball through a
/// flick setup, so the carry gate (ball tracks the car) is satisfied. The dodge
/// direction is read from the car-relative `dodge_torque`, not from this.
const FLICK_CARRY_VELOCITY: glam::Vec3 = glam::Vec3::new(1000.0, 0.0, 0.0);

fn flick_player(dodge_active: bool, dodge_torque: Option<glam::Vec3>) -> PlayerSample {
    PlayerSample {
        player_id: boxcars::RemoteId::Steam(1),
        is_team_0: true,
        hitbox: default_car_hitbox(),
        rigid_body: Some(rigid_body(
            glam::Vec3::new(0.0, 0.0, 17.0),
            FLICK_CARRY_VELOCITY,
            glam::Vec3::new(0.0, 5.0, 0.0),
        )),
        boost_amount: None,
        last_boost_amount: None,
        boost_active: false,
        dodge_active,
        dodge_torque,
        powerslide_active: false,
        match_goals: None,
        match_assists: None,
        match_saves: None,
        match_shots: None,
        match_score: None,
    }
}

fn flick_players(dodge_active: bool, dodge_torque: Option<glam::Vec3>) -> PlayerFrameState {
    PlayerFrameState {
        players: vec![flick_player(dodge_active, dodge_torque)],
    }
}

/// A flick player oriented with `yaw` (about Z) and `roll` (about its forward
/// axis), and optional explicit linear velocity, for testing reverse-flick
/// setup and launch geometry.
fn oriented_flick_players(
    dodge_active: bool,
    dodge_torque: Option<glam::Vec3>,
    yaw: f32,
    roll: f32,
    velocity: glam::Vec3,
) -> PlayerFrameState {
    let rotation = glam::Quat::from_rotation_z(yaw) * glam::Quat::from_rotation_x(roll);
    let local_angular_velocity = glam::Vec3::new(0.0, 5.0, 0.0);
    PlayerFrameState {
        players: vec![PlayerSample {
            player_id: boxcars::RemoteId::Steam(1),
            is_team_0: true,
            hitbox: default_car_hitbox(),
            rigid_body: Some(boxcars::RigidBody {
                sleeping: false,
                location: glam_to_vec(&glam::Vec3::new(0.0, 0.0, 17.0)),
                rotation: glam_to_quat(&rotation),
                linear_velocity: Some(glam_to_vec(&velocity)),
                angular_velocity: Some(glam_to_vec(&(rotation * local_angular_velocity))),
            }),
            boost_amount: None,
            last_boost_amount: None,
            boost_active: false,
            dodge_active,
            dodge_torque,
            powerslide_active: false,
            match_goals: None,
            match_assists: None,
            match_saves: None,
            match_shots: None,
            match_score: None,
        }],
    }
}

/// Run a carry-then-dodge flick: three setup frames carrying the ball on the
/// hood at [`FLICK_CARRY_VELOCITY`], with the dodge transition (carrying
/// `dodge_torque`, a car-relative flip axis) on the third frame, then a launch
/// touch whose gravity-compensated ball impulse is `launch_impulse` (added to
/// the carry velocity). Returns the resolved calculator.
fn run_flick_scenario(dodge_torque: glam::Vec3, launch_impulse: glam::Vec3) -> FlickCalculator {
    run_flick_scenario_with_setup_pose(dodge_torque, launch_impulse, 0.0, 0.0)
}

/// Like [`run_flick_scenario`] but rotates the car by `(yaw, roll)` on the
/// pre-dodge setup frame, dodge frame, and launch frame (matching a real
/// reverse 45 / 180 flick where the player turns and rolls before dodging).
fn run_flick_scenario_with_setup_pose(
    dodge_torque: glam::Vec3,
    launch_impulse: glam::Vec3,
    yaw: f32,
    roll: f32,
) -> FlickCalculator {
    let player_id = boxcars::RemoteId::Steam(1);
    let mut calculator = FlickCalculator::new();
    let live_play = live_play();

    // Frame 1: straight ground carry; Frame 2: airborne pre-dodge setup turn/roll;
    // Frame 3: dodge onset with the rotated pose.
    for (frame_number, time) in [(1, 0.1), (2, 0.2), (3, 0.3)] {
        let dodging = frame_number == 3;
        let (frame_yaw, frame_roll) = if frame_number == 1 {
            (0.0, 0.0)
        } else {
            (yaw, roll)
        };
        let ball_pos = if frame_number == 1 {
            glam::Vec3::new(60.0, 0.0, 112.0)
        } else {
            // Keep the ball centered above the car in world space while the car
            // turns/rolls so it stays inside the local carry volume.
            glam::Vec3::new(0.0, 0.0, 145.0)
        };
        calculator
            .update(
                &frame(frame_number, time),
                &ball(ball_pos, FLICK_CARRY_VELOCITY),
                &oriented_flick_players(
                    dodging,
                    dodging.then_some(dodge_torque),
                    frame_yaw,
                    frame_roll,
                    FLICK_CARRY_VELOCITY,
                ),
                &touch_state(Vec::new()),
                &TouchCalculator::new(),
                &live_play,
            )
            .unwrap();
    }

    calculator
        .update(
            &frame(4, 0.4),
            &ball(
                glam::Vec3::new(180.0, 0.0, 160.0),
                FLICK_CARRY_VELOCITY + launch_impulse,
            ),
            &oriented_flick_players(true, Some(dodge_torque), yaw, roll, FLICK_CARRY_VELOCITY),
            &touch_state(vec![TouchEvent {
                touch_id: None,
                time: 0.4,
                frame: 4,
                team_is_team_0: true,
                player: Some(player_id.clone()),
                player_position: None,
                closest_approach_distance: Some(0.0),
                contact_local_ball_position: None,
                contact_local_hitbox_point: None,
                contact_world_hitbox_point: None,
                dodge_contact: false,
            }]),
            &TouchCalculator::new(),
            &live_play,
        )
        .unwrap();
    calculator
}

// dodge_torque is the car-relative flip axis: y = forward/back (+forward,
// -backflip), x = left/right (+left, -right). The classifier reads these
// components directly (no travel frame); `dodge_side = -x`, so +dodge_side = right.
const FORWARD_DODGE_TORQUE: glam::Vec3 = glam::Vec3::new(0.0, 2.6, 0.0);
const BACKFLIP_DODGE_TORQUE: glam::Vec3 = glam::Vec3::new(0.0, -2.6, 0.0);
const SIDE_DODGE_TORQUE: glam::Vec3 = glam::Vec3::new(2.6, 0.0, 0.0);
// Diagonal backflips: y < 0 is the backflip (fb < 0); x is the side/roll
// component that decides handedness (x < 0 = right, since dodge_side = -x).
const REVERSE_RIGHT_DODGE_TORQUE: glam::Vec3 = glam::Vec3::new(-1.84, -1.84, 0.0);
const REVERSE_LEFT_DODGE_TORQUE: glam::Vec3 = glam::Vec3::new(1.84, -1.84, 0.0);

// A reverse flick rolls the car onto its side; the classifier requires
// `|underside_rotation| >= 0.2` (here sin(0.5) ~= 0.48 clears it).
const REVERSE_FLICK_ROLL: f32 = 0.5;
const REVERSE_45_YAW_RADIANS: f32 = 50.0_f32.to_radians();
const REVERSE_180_YAW_RADIANS: f32 = 150.0_f32.to_radians();
// A forward-and-flat launch: the ball is sent ahead of the car and low, like a
// real reverse flick. vfrac = 520 / |(1350, 0, 520)| ~= 0.36.
const FLAT_FORWARD_LAUNCH: glam::Vec3 = glam::Vec3::new(1350.0, 0.0, 520.0);
// A high-arc reverse 45 launch (~42 deg elevation): vfrac ~= 0.67, under the
// 0.75 cap so real top-shelf reverse 45s stay classified as reverse.
const HIGH_ARC_FORWARD_LAUNCH: glam::Vec3 = glam::Vec3::new(800.0, 0.0, 720.0);
// A near-vertical pop, like a plain backflip "flick": the ball goes up, not out.
// vfrac = 1400 / |(300, 0, 1400)| ~= 0.98, well over the 0.75 cap.
const VERTICAL_POP_LAUNCH: glam::Vec3 = glam::Vec3::new(300.0, 0.0, 1400.0);

#[test]
fn counts_controlled_dodge_touch_with_large_ball_impulse() {
    let player_id = boxcars::RemoteId::Steam(1);
    let mut calculator = FlickCalculator::new();
    let live_play = live_play();

    for (frame_number, time) in [(1, 0.1), (2, 0.2), (3, 0.3)] {
        calculator
            .update(
                &frame(frame_number, time),
                &ball(glam::Vec3::new(60.0, 0.0, 112.0), glam::Vec3::ZERO),
                &players(frame_number == 3),
                &touch_state(Vec::new()),
                &TouchCalculator::new(),
                &live_play,
            )
            .unwrap();
    }

    calculator
        .update(
            &frame(4, 0.4),
            &ball(
                glam::Vec3::new(180.0, 0.0, 160.0),
                glam::Vec3::new(1350.0, 0.0, 520.0),
            ),
            &players(true),
            &touch_state(vec![TouchEvent {
                touch_id: None,
                time: 0.4,
                frame: 4,
                team_is_team_0: true,
                player: Some(player_id.clone()),
                player_position: None,
                closest_approach_distance: Some(0.0),
                contact_local_ball_position: None,
                contact_local_hitbox_point: None,
                contact_world_hitbox_point: None,
                dodge_contact: false,
            }]),
            &TouchCalculator::new(),
            &live_play,
        )
        .unwrap();

    let stats = calculator.player_stats().get(&player_id).unwrap();
    assert_eq!(stats.count, 1);
    assert_eq!(calculator.events().len(), 1);
    assert!(calculator.events()[0].setup_duration >= FLICK_MIN_SETUP_SECONDS);
    assert!(calculator.events()[0].ball_speed_change >= FLICK_MIN_BALL_SPEED_CHANGE);
    assert_eq!(calculator.events()[0].kind, "other");
}

#[test]
fn counts_dodge_contact_touch_when_dodge_transition_is_late() {
    let player_id = boxcars::RemoteId::Steam(1);
    let mut calculator = FlickCalculator::new();
    let live_play = live_play();

    for (frame_number, time) in [(1, 0.1), (2, 0.2)] {
        calculator
            .update(
                &frame(frame_number, time),
                &ball(glam::Vec3::new(60.0, 0.0, 112.0), glam::Vec3::ZERO),
                &players(false),
                &touch_state(Vec::new()),
                &TouchCalculator::new(),
                &live_play,
            )
            .unwrap();
    }

    calculator
        .update_with_touch_classification_events(
            &frame(3, 0.3),
            &ball(
                glam::Vec3::new(180.0, 0.0, 160.0),
                glam::Vec3::new(1350.0, 0.0, 520.0),
            ),
            &players(false),
            &touch_state(vec![TouchEvent {
                touch_id: None,
                time: 0.3,
                frame: 3,
                team_is_team_0: true,
                player: Some(player_id.clone()),
                player_position: None,
                closest_approach_distance: Some(0.0),
                contact_local_ball_position: None,
                contact_local_hitbox_point: None,
                contact_world_hitbox_point: None,
                dodge_contact: false,
            }]),
            &[],
            &live_play,
        )
        .unwrap();

    calculator
        .update_with_touch_classification_events(
            &FrameInfo {
                frame_number: 4,
                time: 0.35,
                dt: 0.05,
                seconds_remaining: None,
            },
            &ball(
                glam::Vec3::new(180.0, 0.0, 160.0),
                glam::Vec3::new(1350.0, 0.0, 520.0),
            ),
            &players(true),
            &touch_state(Vec::new()),
            &[TouchClassificationEvent {
                touch_id: None,
                time: 0.3,
                frame: 3,
                sample_time: 0.3,
                sample_frame: 3,
                player: player_id.clone(),
                player_position: None,
                ball_position: None,
                is_team_0: true,
                tags: TouchClassificationEvent::classification_tags(
                    "hard_hit",
                    "ground",
                    "ground",
                    "dodge",
                    Some("shot"),
                    false,
                    false,
                ),
                role: RoleState::Unknown,
                play_depth: PlayDepthState::Unknown,
                ball_speed_change: 1350.0,
                ball_movement: None,
            }],
            &live_play,
        )
        .unwrap();

    assert_eq!(calculator.events().len(), 1);
    assert_eq!(calculator.events()[0].player, player_id);
    assert_eq!(calculator.events()[0].dodge_time, 0.3);
    assert_eq!(calculator.events()[0].time_since_dodge, 0.0);
}

#[test]
fn rejects_late_dodge_touch_with_only_single_frame_setup() {
    let player_id = boxcars::RemoteId::Steam(1);
    let mut calculator = FlickCalculator::new();
    let live_play = live_play();

    calculator
        .update(
            &FrameInfo {
                frame_number: 1,
                time: 0.046,
                dt: 0.046,
                seconds_remaining: None,
            },
            &ball(glam::Vec3::new(60.0, 0.0, 112.0), glam::Vec3::ZERO),
            &players(false),
            &touch_state(Vec::new()),
            &TouchCalculator::new(),
            &live_play,
        )
        .unwrap();

    calculator
        .update_with_touch_classification_events(
            &FrameInfo {
                frame_number: 2,
                time: 0.092,
                dt: 0.046,
                seconds_remaining: None,
            },
            &ball(
                glam::Vec3::new(180.0, 0.0, 160.0),
                glam::Vec3::new(1800.0, 0.0, 750.0),
            ),
            &players(false),
            &touch_state(vec![TouchEvent {
                touch_id: None,
                time: 0.092,
                frame: 2,
                team_is_team_0: true,
                player: Some(player_id.clone()),
                player_position: None,
                closest_approach_distance: Some(0.0),
                contact_local_ball_position: None,
                contact_local_hitbox_point: None,
                contact_world_hitbox_point: None,
                dodge_contact: false,
            }]),
            &[],
            &live_play,
        )
        .unwrap();

    calculator
        .update_with_touch_classification_events(
            &FrameInfo {
                frame_number: 3,
                time: 0.138,
                dt: 0.046,
                seconds_remaining: None,
            },
            &ball(
                glam::Vec3::new(180.0, 0.0, 160.0),
                glam::Vec3::new(1800.0, 0.0, 750.0),
            ),
            &players(true),
            &touch_state(Vec::new()),
            &[TouchClassificationEvent {
                touch_id: None,
                time: 0.092,
                frame: 2,
                sample_time: 0.092,
                sample_frame: 2,
                player: player_id,
                player_position: None,
                ball_position: None,
                is_team_0: true,
                tags: TouchClassificationEvent::classification_tags(
                    "hard_hit",
                    "ground",
                    "ground",
                    "dodge",
                    Some("shot"),
                    false,
                    false,
                ),
                role: RoleState::Unknown,
                play_depth: PlayDepthState::Unknown,
                ball_speed_change: 1800.0,
                ball_movement: None,
            }],
            &live_play,
        )
        .unwrap();

    assert!(calculator.events().is_empty());
}

#[test]
fn labels_forward_flick_from_forward_dodge() {
    let player_id = boxcars::RemoteId::Steam(1);
    let calculator = run_flick_scenario(FORWARD_DODGE_TORQUE, glam::Vec3::new(1350.0, 0.0, 520.0));

    let event = calculator.events().first().unwrap();
    assert_eq!(event.kind, "forward");
    assert_eq!(event.direction, "center");
    assert!(event.dodge_forward_back > 0.0);

    let stats = calculator.player_stats().get(&player_id).unwrap();
    assert_eq!(
        stats.event_count_with_labels(&[StatLabel::new("kind", "forward")]),
        1
    );
    assert_eq!(
        stats.event_count_with_labels(&[StatLabel::new("kind", "reverse")]),
        0
    );
}

#[test]
fn labels_reverse_flick_from_backflip_dodge() {
    let player_id = boxcars::RemoteId::Steam(1);
    // A 180-turned car that rolls onto its side and backflips to throw the ball
    // forward and flat is a reverse flick. No sideways dodge component -> center.
    let calculator = run_flick_scenario_with_setup_pose(
        BACKFLIP_DODGE_TORQUE,
        FLAT_FORWARD_LAUNCH,
        REVERSE_180_YAW_RADIANS,
        REVERSE_FLICK_ROLL,
    );

    let event = calculator.events().first().unwrap();
    assert_eq!(event.kind, "reverse");
    assert_eq!(event.direction, "center");
    assert!(event.dodge_forward_back <= -REVERSE_FLICK_MIN_BACKWARD);

    let stats = calculator.player_stats().get(&player_id).unwrap();
    assert_eq!(
        stats.event_count_with_labels(&[StatLabel::new("kind", "reverse")]),
        1
    );
    assert_eq!(
        stats.event_count_with_labels(&[StatLabel::new("direction", "center")]),
        1
    );
}

#[test]
fn plain_backflip_without_roll_is_not_reverse() {
    // The same backward dodge, but the car never turns or rolls onto its side —
    // a plain backflip, not a reverse flick.
    let calculator = run_flick_scenario(BACKFLIP_DODGE_TORQUE, FLAT_FORWARD_LAUNCH);
    let event = calculator.events().first().unwrap();
    assert_ne!(event.kind, "reverse");
}

#[test]
fn plain_backflip_that_rolls_only_during_dodge_is_not_reverse() {
    // A car pointed straight ahead and flat before dodging that only rolls
    // during a diagonal backflip is a plain backflip, not a reverse flick,
    // even if the launch elevation is low.
    let player_id = boxcars::RemoteId::Steam(1);
    let mut calculator = FlickCalculator::new();
    let live_play = live_play();

    for (frame_number, time) in [(1, 0.1), (2, 0.2), (3, 0.3)] {
        let dodging = frame_number == 3;
        calculator
            .update(
                &frame(frame_number, time),
                &ball(glam::Vec3::new(60.0, 0.0, 112.0), FLICK_CARRY_VELOCITY),
                &oriented_flick_players(
                    dodging,
                    dodging.then_some(glam::Vec3::new(-1.21, -1.98, 0.0)),
                    0.0,
                    0.0,
                    FLICK_CARRY_VELOCITY,
                ),
                &touch_state(Vec::new()),
                &TouchCalculator::new(),
                &live_play,
            )
            .unwrap();
    }

    calculator
        .update(
            &frame(4, 0.4),
            &ball(
                glam::Vec3::new(180.0, 0.0, 160.0),
                FLICK_CARRY_VELOCITY + FLAT_FORWARD_LAUNCH,
            ),
            &oriented_flick_players(
                true,
                Some(glam::Vec3::new(-1.21, -1.98, 0.0)),
                0.0,
                -REVERSE_FLICK_ROLL,
                FLICK_CARRY_VELOCITY,
            ),
            &touch_state(vec![TouchEvent {
                touch_id: None,
                time: 0.4,
                frame: 4,
                team_is_team_0: true,
                player: Some(player_id),
                player_position: None,
                closest_approach_distance: Some(0.0),
                contact_local_ball_position: None,
                contact_local_hitbox_point: None,
                contact_world_hitbox_point: None,
                dodge_contact: false,
            }]),
            &TouchCalculator::new(),
            &live_play,
        )
        .unwrap();

    let event = calculator.events().first().unwrap();
    assert_ne!(event.kind, "reverse");
}

#[test]
fn vertical_backflip_pop_is_not_reverse() {
    // A turned, rolled backward dodge that pops the ball nearly straight up
    // (not forward and flat) is a vertical pop, not a reverse flick: the
    // verticality gate rejects it even with a reverse setup pose.
    let calculator = run_flick_scenario_with_setup_pose(
        BACKFLIP_DODGE_TORQUE,
        VERTICAL_POP_LAUNCH,
        REVERSE_180_YAW_RADIANS,
        REVERSE_FLICK_ROLL,
    );
    let event = calculator.events().first().unwrap();
    assert!(event.launch_vertical_fraction > REVERSE_FLICK_MAX_LAUNCH_VERTICAL_FRACTION);
    assert_ne!(event.kind, "reverse");
}

#[test]
fn labels_right_reverse_flick_from_rightward_dodge() {
    let player_id = boxcars::RemoteId::Steam(1);
    // A reverse 45 to the right: car yaws left (-yaw => positive travel offset)
    // and rolls right (-roll => positive underside_rotation), then back-right
    // diagonal dodges.
    let calculator = run_flick_scenario_with_setup_pose(
        REVERSE_RIGHT_DODGE_TORQUE,
        FLAT_FORWARD_LAUNCH,
        -REVERSE_45_YAW_RADIANS,
        -REVERSE_FLICK_ROLL,
    );

    let event = calculator.events().first().unwrap();
    assert_eq!(event.kind, "reverse");
    assert_eq!(event.direction, "right");
    assert!(event.dodge_side > 0.0);

    let stats = calculator.player_stats().get(&player_id).unwrap();
    assert_eq!(
        stats.event_count_with_labels(&[
            StatLabel::new("kind", "reverse"),
            StatLabel::new("direction", "right"),
        ]),
        1
    );
}

#[test]
fn labels_high_arc_reverse_45_as_reverse() {
    // A high-arc reverse 45 (~42 deg launch elevation, vfrac ~= 0.67) must
    // still classify as reverse rather than falling through to side.
    let calculator = run_flick_scenario_with_setup_pose(
        REVERSE_RIGHT_DODGE_TORQUE,
        HIGH_ARC_FORWARD_LAUNCH,
        -REVERSE_45_YAW_RADIANS,
        -REVERSE_FLICK_ROLL,
    );

    let event = calculator.events().first().unwrap();
    assert!(event.launch_vertical_fraction > 0.60);
    assert!(event.launch_vertical_fraction <= REVERSE_FLICK_MAX_LAUNCH_VERTICAL_FRACTION);
    assert_eq!(event.kind, "reverse");
    assert_eq!(event.direction, "right");
}

#[test]
fn labels_cutting_reverse_45_with_sideways_impulse_as_reverse() {
    // A fast carry redirected diagonally across a defender has a mostly
    // sideways impulse delta (launch_forward_alignment < 0.4) even though the
    // ball's resulting velocity is strongly forward.
    let calculator = run_flick_scenario_with_setup_pose(
        REVERSE_LEFT_DODGE_TORQUE,
        glam::Vec3::new(300.0, 900.0, 380.0),
        REVERSE_45_YAW_RADIANS,
        REVERSE_FLICK_ROLL,
    );

    let event = calculator.events().first().unwrap();
    assert!(event.launch_forward_alignment > REVERSE_FLICK_MIN_LAUNCH_FORWARD);
    assert!(event.launch_forward_alignment < 0.4);
    assert_eq!(event.kind, "reverse");
    assert_eq!(event.direction, "left");
}

#[test]
fn backward_deflected_backflip_is_not_reverse() {
    // Even with a turned/rolled setup pose, knocking the ball clearly backward
    // relative to pre-dodge travel must not classify as a reverse flick.
    let pre_rot = glam::Quat::from_euler(
        glam::EulerRot::ZYX,
        REVERSE_45_YAW_RADIANS,
        0.0,
        REVERSE_FLICK_ROLL,
    );
    let reverse_setup = ReverseSetupSignals {
        pre_dodge_travel_offset: FlickCalculator::horizontal_travel_offset_radians(
            pre_rot,
            FLICK_CARRY_VELOCITY,
        ),
        pre_dodge_roll: -(pre_rot * glam::Vec3::Y).z,
        dodge_roll: -(pre_rot * glam::Vec3::Y).z,
        pre_dodge_pose: Some((pre_rot, FLICK_CARRY_VELOCITY)),
        musty_breezi: None,
    };
    let (kind, _, _, _) = FlickCalculator::classify_dodge(
        Some(REVERSE_LEFT_DODGE_TORQUE),
        -0.5,
        0.35,
        -0.48,
        reverse_setup,
    );
    assert_ne!(kind, FlickKind::Reverse);
}

#[test]
fn labels_left_reverse_flick_from_leftward_dodge() {
    let player_id = boxcars::RemoteId::Steam(1);
    let calculator = run_flick_scenario_with_setup_pose(
        REVERSE_LEFT_DODGE_TORQUE,
        FLAT_FORWARD_LAUNCH,
        REVERSE_45_YAW_RADIANS,
        REVERSE_FLICK_ROLL,
    );

    let event = calculator.events().first().unwrap();
    assert_eq!(event.kind, "reverse");
    assert_eq!(event.direction, "left");
    assert!(event.dodge_side < 0.0);

    let stats = calculator.player_stats().get(&player_id).unwrap();
    assert_eq!(
        stats.event_count_with_labels(&[
            StatLabel::new("kind", "reverse"),
            StatLabel::new("direction", "left"),
        ]),
        1
    );
}

#[test]
fn reverse_45_strips_prior_jump_pop_from_dodge_impulse() {
    // A jump touch pops the ball upward ~0.16s before the back-right diagonal
    // dodge launches it forward. Measuring from the dodge (instead of
    // inheriting the pre-jump velocity) keeps launch_vertical_fraction low so
    // the reverse 45 is not misclassified as side.
    let player_id = boxcars::RemoteId::Steam(1);
    let mut calculator = FlickCalculator::new();
    let live_play = live_play();
    let dt = 0.04;
    let step = |frame_number: usize| FrameInfo {
        frame_number,
        time: frame_number as f32 * dt,
        dt,
        seconds_remaining: None,
    };

    // Frames 1..=5 (0.04..0.20s): ground carry.
    for f in 1..=5 {
        calculator
            .update(
                &step(f),
                &ball(glam::Vec3::new(60.0, 0.0, 112.0), FLICK_CARRY_VELOCITY),
                &oriented_flick_players(false, None, 0.0, 0.0, FLICK_CARRY_VELOCITY),
                &touch_state(Vec::new()),
                &TouchCalculator::new(),
                &live_play,
            )
            .unwrap();
    }

    // Frame 6 (0.24s): jump pops the ball straight up (+450 Z) and opens a pending flick.
    let post_jump_vel = FLICK_CARRY_VELOCITY + glam::Vec3::new(0.0, 0.0, 450.0);
    calculator
        .update(
            &step(6),
            &ball(glam::Vec3::new(40.0, 0.0, 130.0), post_jump_vel),
            &oriented_flick_players(false, None, -0.2, -0.1, FLICK_CARRY_VELOCITY),
            &touch_state(vec![carry_touch(6, 6.0 * dt)]),
            &TouchCalculator::new(),
            &live_play,
        )
        .unwrap();

    // Frames 7..=9 (0.28..0.36s): airborne reverse-45 setup yaw + roll while ball coasts.
    for f in 7..=9 {
        let vz = 450.0 + BALL_GRAVITY_Z * ((f - 6) as f32 * dt);
        calculator
            .update(
                &step(f),
                &ball(
                    glam::Vec3::new(0.0, 0.0, 145.0),
                    FLICK_CARRY_VELOCITY + glam::Vec3::new(0.0, 0.0, vz),
                ),
                &oriented_flick_players(
                    false,
                    None,
                    -REVERSE_45_YAW_RADIANS,
                    -REVERSE_FLICK_ROLL,
                    FLICK_CARRY_VELOCITY,
                ),
                &touch_state(Vec::new()),
                &TouchCalculator::new(),
                &live_play,
            )
            .unwrap();
    }

    // Frame 10 (0.40s): back-right diagonal dodge + launch touch adding forward-flat impulse.
    let pre_dodge_vz = 450.0 + BALL_GRAVITY_Z * (3.0 * dt);
    let post_dodge_vel = FLICK_CARRY_VELOCITY
        + glam::Vec3::new(850.0, 0.0, pre_dodge_vz + BALL_GRAVITY_Z * dt + 320.0);
    calculator
        .update(
            &step(10),
            &ball(glam::Vec3::new(140.0, 0.0, 155.0), post_dodge_vel),
            &oriented_flick_players(
                true,
                Some(REVERSE_RIGHT_DODGE_TORQUE),
                -REVERSE_45_YAW_RADIANS,
                -REVERSE_FLICK_ROLL,
                FLICK_CARRY_VELOCITY,
            ),
            &touch_state(vec![carry_touch(10, 10.0 * dt)]),
            &TouchCalculator::new(),
            &live_play,
        )
        .unwrap();

    let event = calculator
        .events()
        .first()
        .expect("expected reverse 45 flick");
    assert_eq!(event.player, player_id);
    assert_eq!(event.kind, "reverse");
    assert_eq!(event.direction, "right");
    assert!(
        event.launch_vertical_fraction < 0.50,
        "dodge-anchored launch_vertical_fraction should exclude the jump pop; got {}",
        event.launch_vertical_fraction
    );
}

#[test]
fn labels_side_flick_from_side_dodge() {
    let player_id = boxcars::RemoteId::Steam(1);
    // A sideways (roll) dodge whose torque lies along travel: a side flick, not a
    // reverse one even though the ball still goes forward.
    let calculator = run_flick_scenario(SIDE_DODGE_TORQUE, glam::Vec3::new(1350.0, 0.0, 520.0));

    let event = calculator.events().first().unwrap();
    assert_eq!(event.kind, "side");
    assert!(event.dodge_side.abs() >= SIDE_FLICK_MIN_SIDE);

    let stats = calculator.player_stats().get(&player_id).unwrap();
    assert_eq!(
        stats.event_count_with_labels(&[StatLabel::new("kind", "side")]),
        1
    );
    assert_eq!(
        stats.event_count_with_labels(&[StatLabel::new("kind", "reverse")]),
        0
    );
}

#[test]
fn forward_dodge_is_not_labeled_reverse() {
    // A forward dodge launching the ball forward is a forward flick, never a
    // reverse one — the dodge direction, not the ball going forward, decides.
    let calculator = run_flick_scenario(FORWARD_DODGE_TORQUE, glam::Vec3::new(1350.0, 0.0, 520.0));
    let event = calculator.events().first().unwrap();
    assert_ne!(event.kind, "reverse");
}

#[test]
fn rejects_dodge_into_loose_ball_that_is_not_carried() {
    // A car driving fast into a loose ball that merely passes through the control
    // volume, then dodging, is not a flick — the ball never tracks the car. This
    // is otherwise identical to `counts_controlled_dodge_touch_with_large_ball_impulse`;
    // only the ball-vs-car relative velocity differs. Regression for the
    // false-positive flick at ~52.9s in problematic-private-duel-2026-03-20,
    // where a dodge-pop off a loose ball was labeled a flick.
    let player_id = boxcars::RemoteId::Steam(1);
    let mut calculator = FlickCalculator::new();
    let live_play = live_play();

    // Car and loose ball differ by ~600 uu/s horizontally — well above the carry
    // threshold, so no setup frame counts as a carry.
    let car_velocity = glam::Vec3::new(1400.0, 0.0, 0.0);
    let loose_ball_velocity = glam::Vec3::new(800.0, 0.0, 0.0);

    for (frame_number, time) in [(1, 0.1), (2, 0.2), (3, 0.3)] {
        calculator
            .update(
                &frame(frame_number, time),
                &ball(glam::Vec3::new(60.0, 0.0, 112.0), loose_ball_velocity),
                &moving_players(frame_number == 3, car_velocity),
                &touch_state(Vec::new()),
                &TouchCalculator::new(),
                &live_play,
            )
            .unwrap();
    }

    calculator
        .update(
            &frame(4, 0.4),
            &ball(
                glam::Vec3::new(180.0, 0.0, 160.0),
                glam::Vec3::new(1350.0, 0.0, 520.0),
            ),
            &moving_players(true, car_velocity),
            &touch_state(vec![TouchEvent {
                touch_id: None,
                time: 0.4,
                frame: 4,
                team_is_team_0: true,
                player: Some(player_id.clone()),
                player_position: None,
                closest_approach_distance: Some(0.0),
                contact_local_ball_position: None,
                contact_local_hitbox_point: None,
                contact_world_hitbox_point: None,
                dodge_contact: false,
            }]),
            &TouchCalculator::new(),
            &live_play,
        )
        .unwrap();

    assert!(calculator.player_stats().get(&player_id).is_none());
    assert!(calculator.events().is_empty());
}

#[test]
fn rejects_dodge_touch_without_controlled_setup() {
    let player_id = boxcars::RemoteId::Steam(1);
    let mut calculator = FlickCalculator::new();
    let live_play = live_play();

    calculator
        .update(
            &frame(1, 0.1),
            &ball(glam::Vec3::new(600.0, 0.0, 112.0), glam::Vec3::ZERO),
            &players(true),
            &TouchState::default(),
            &TouchCalculator::new(),
            &live_play,
        )
        .unwrap();
    calculator
        .update(
            &frame(2, 0.2),
            &ball(
                glam::Vec3::new(700.0, 0.0, 160.0),
                glam::Vec3::new(1350.0, 0.0, 520.0),
            ),
            &players(true),
            &TouchState {
                touch_events: vec![TouchEvent {
                    touch_id: None,
                    time: 0.2,
                    frame: 2,
                    team_is_team_0: true,
                    player: Some(player_id.clone()),
                    player_position: None,
                    closest_approach_distance: Some(0.0),
                    contact_local_ball_position: None,
                    contact_local_hitbox_point: None,
                    contact_world_hitbox_point: None,
                    dodge_contact: false,
                }],
                ..TouchState::default()
            },
            &TouchCalculator::new(),
            &live_play,
        )
        .unwrap();

    assert!(calculator.player_stats().get(&player_id).is_none());
    assert!(calculator.events().is_empty());
}

#[test]
fn setup_with_multiple_control_touches_can_count_after_minimum_duration() {
    let player_id = boxcars::RemoteId::Steam(1);
    let mut calculator = FlickCalculator::new();
    let live_play = live_play();

    for (frame_number, time) in [(1, 0.1), (2, 0.2), (3, 0.3)] {
        calculator
            .update(
                &frame(frame_number, time),
                &ball(glam::Vec3::new(60.0, 0.0, 112.0), glam::Vec3::ZERO),
                &players(frame_number == 3),
                &touch_state(vec![TouchEvent {
                    touch_id: None,
                    time,
                    frame: frame_number,
                    team_is_team_0: true,
                    player: Some(player_id.clone()),
                    player_position: None,
                    closest_approach_distance: Some(0.0),
                    contact_local_ball_position: None,
                    contact_local_hitbox_point: None,
                    contact_world_hitbox_point: None,
                    dodge_contact: false,
                }]),
                &TouchCalculator::new(),
                &live_play,
            )
            .unwrap();
    }

    calculator
        .update(
            &frame(4, 0.4),
            &ball(
                glam::Vec3::new(180.0, 0.0, 160.0),
                glam::Vec3::new(1350.0, 0.0, 520.0),
            ),
            &players(true),
            &touch_state(vec![TouchEvent {
                touch_id: None,
                time: 0.4,
                frame: 4,
                team_is_team_0: true,
                player: Some(player_id.clone()),
                player_position: None,
                closest_approach_distance: Some(0.0),
                contact_local_ball_position: None,
                contact_local_hitbox_point: None,
                contact_world_hitbox_point: None,
                dodge_contact: false,
            }]),
            &TouchCalculator::new(),
            &live_play,
        )
        .unwrap();

    let event = calculator.events().first().unwrap();
    assert_eq!(event.setup_touch_count, 3);
    assert_eq!(calculator.player_stats().get(&player_id).unwrap().count, 1);
}

#[test]
fn rejects_tiny_multi_touch_setup() {
    let player_id = boxcars::RemoteId::Steam(1);
    let mut calculator = FlickCalculator::new();
    let live_play = live_play();

    for (frame_number, time) in [(1, 0.02), (2, 0.04)] {
        calculator
            .update(
                &FrameInfo {
                    frame_number,
                    time,
                    dt: 0.02,
                    seconds_remaining: None,
                },
                &ball(glam::Vec3::new(60.0, 0.0, 112.0), glam::Vec3::ZERO),
                &players(frame_number == 2),
                &touch_state(vec![TouchEvent {
                    touch_id: None,
                    time,
                    frame: frame_number,
                    team_is_team_0: true,
                    player: Some(player_id.clone()),
                    player_position: None,
                    closest_approach_distance: Some(0.0),
                    contact_local_ball_position: None,
                    contact_local_hitbox_point: None,
                    contact_world_hitbox_point: None,
                    dodge_contact: false,
                }]),
                &TouchCalculator::new(),
                &live_play,
            )
            .unwrap();
    }

    calculator
        .update(
            &FrameInfo {
                frame_number: 3,
                time: 0.06,
                dt: 0.02,
                seconds_remaining: None,
            },
            &ball(
                glam::Vec3::new(180.0, 0.0, 160.0),
                glam::Vec3::new(1350.0, 0.0, 520.0),
            ),
            &players(true),
            &touch_state(vec![TouchEvent {
                touch_id: None,
                time: 0.06,
                frame: 3,
                team_is_team_0: true,
                player: Some(player_id.clone()),
                player_position: None,
                closest_approach_distance: Some(0.0),
                contact_local_ball_position: None,
                contact_local_hitbox_point: None,
                contact_world_hitbox_point: None,
                dodge_contact: false,
            }]),
            &TouchCalculator::new(),
            &live_play,
        )
        .unwrap();

    assert!(calculator.events().is_empty());
    assert!(calculator.player_stats().get(&player_id).is_none());
}

#[test]
fn rejects_dodge_after_ball_has_left_car() {
    let player_id = boxcars::RemoteId::Steam(1);
    let mut calculator = FlickCalculator::new();
    let live_play = live_play();

    for (frame_number, time) in [(1, 0.1), (2, 0.2), (3, 0.3)] {
        calculator
            .update(
                &frame(frame_number, time),
                &ball(glam::Vec3::new(60.0, 0.0, 112.0), glam::Vec3::ZERO),
                &players(false),
                &touch_state(Vec::new()),
                &TouchCalculator::new(),
                &live_play,
            )
            .unwrap();
    }

    calculator
        .update(
            &frame(4, 0.4),
            &ball(glam::Vec3::new(600.0, 0.0, 112.0), glam::Vec3::ZERO),
            &players(true),
            &touch_state(Vec::new()),
            &TouchCalculator::new(),
            &live_play,
        )
        .unwrap();
    calculator
        .update(
            &frame(5, 0.5),
            &ball(
                glam::Vec3::new(180.0, 0.0, 160.0),
                glam::Vec3::new(1350.0, 0.0, 520.0),
            ),
            &players(true),
            &touch_state(vec![TouchEvent {
                touch_id: None,
                time: 0.5,
                frame: 5,
                team_is_team_0: true,
                player: Some(player_id.clone()),
                player_position: None,
                closest_approach_distance: Some(0.0),
                contact_local_ball_position: None,
                contact_local_hitbox_point: None,
                contact_world_hitbox_point: None,
                dodge_contact: false,
            }]),
            &TouchCalculator::new(),
            &live_play,
        )
        .unwrap();

    assert!(calculator.events().is_empty());
    assert!(calculator.player_stats().get(&player_id).is_none());
}

#[test]
fn counts_flick_whose_ball_impulse_arrives_after_the_touch_frame() {
    // A carry / 180 flick drags the ball through the dodge: the touch is
    // detected before the ball has finished accelerating, so the single-frame
    // impulse at the touch frame is well below the flick threshold. The
    // windowed peak impulse must still recognize the flick a few frames later.
    let player_id = boxcars::RemoteId::Steam(1);
    let mut calculator = FlickCalculator::new();
    let live_play = live_play();

    let control_touch = |frame_number: usize, time: f32| TouchEvent {
        touch_id: None,
        time,
        frame: frame_number,
        team_is_team_0: true,
        player: Some(player_id.clone()),
        player_position: None,
        closest_approach_distance: Some(0.0),
        contact_local_ball_position: None,
        contact_local_hitbox_point: None,
        contact_world_hitbox_point: None,
        dodge_contact: false,
    };

    // Dribble setup with the dodge transition on the third frame.
    for (frame_number, time) in [(1, 0.1), (2, 0.2), (3, 0.3)] {
        calculator
            .update(
                &frame(frame_number, time),
                &ball(glam::Vec3::new(60.0, 0.0, 112.0), glam::Vec3::ZERO),
                &players(frame_number == 3),
                &touch_state(vec![control_touch(frame_number, time)]),
                &TouchCalculator::new(),
                &live_play,
            )
            .unwrap();
    }

    // Dodge touch: the ball has barely changed velocity yet, so the single-frame
    // impulse is far below `FLICK_MIN_BALL_SPEED_CHANGE`. No flick yet.
    calculator
        .update(
            &frame(4, 0.4),
            &ball(
                glam::Vec3::new(180.0, 0.0, 160.0),
                glam::Vec3::new(40.0, 0.0, 20.0),
            ),
            &players(true),
            &touch_state(vec![control_touch(4, 0.4)]),
            &TouchCalculator::new(),
            &live_play,
        )
        .unwrap();
    assert!(calculator.events().is_empty());

    // One frame later — still inside the impulse window — the flick's power has
    // fully landed. The peak impulse now clears the gate and the flick fires,
    // exactly once.
    calculator
        .update(
            &frame(5, 0.5),
            &ball(
                glam::Vec3::new(260.0, 0.0, 205.0),
                glam::Vec3::new(1350.0, 0.0, 560.0),
            ),
            &players(true),
            &TouchState::default(),
            &TouchCalculator::new(),
            &live_play,
        )
        .unwrap();

    assert_eq!(calculator.events().len(), 1);
    assert!(calculator.events()[0].ball_speed_change >= FLICK_MIN_BALL_SPEED_CHANGE);
    assert_eq!(calculator.player_stats().get(&player_id).unwrap().count, 1);
}

// Builds the control touch a dribbling team-zero player taps each frame.
fn carry_touch(frame_number: usize, time: f32) -> TouchEvent {
    TouchEvent {
        touch_id: None,
        time,
        frame: frame_number,
        team_is_team_0: true,
        player: Some(boxcars::RemoteId::Steam(1)),
        player_position: None,
        closest_approach_distance: Some(0.0),
        contact_local_ball_position: None,
        contact_local_hitbox_point: None,
        contact_world_hitbox_point: None,
        dodge_contact: false,
    }
}

#[test]
fn bridges_brief_control_gaps_into_one_setup() {
    // A real carry lets the ball wobble in and out of the tight control volume.
    // Here the ball leaves the volume every other frame, so without gap bridging
    // no continuous run reaches FLICK_MIN_SETUP_SECONDS (each isolated frame is
    // only one dt) and the flick is never recognized. With bridging the observed
    // frames accumulate into one qualifying setup.
    let player_id = boxcars::RemoteId::Steam(1);
    let mut calculator = FlickCalculator::new();
    let live_play = live_play();

    let in_volume = || ball(glam::Vec3::new(60.0, 0.0, 112.0), glam::Vec3::ZERO);
    let out_of_volume = || ball(glam::Vec3::new(260.0, 0.0, 112.0), glam::Vec3::ZERO);

    // Observe / drop / observe / drop: isolated single-frame carries.
    for (frame_number, time, observed) in [
        (1usize, 0.1f32, true),
        (2, 0.2, false),
        (3, 0.3, true),
        (4, 0.4, false),
    ] {
        calculator
            .update(
                &frame(frame_number, time),
                &if observed {
                    in_volume()
                } else {
                    out_of_volume()
                },
                &players(false),
                &touch_state(vec![carry_touch(frame_number, time)]),
                &TouchCalculator::new(),
                &live_play,
            )
            .unwrap();
    }

    // Dodge + flick touch on an observed frame, with the ball launched.
    calculator
        .update(
            &frame(5, 0.5),
            &ball(
                glam::Vec3::new(60.0, 0.0, 160.0),
                glam::Vec3::new(1350.0, 0.0, 520.0),
            ),
            &players(true),
            &touch_state(vec![carry_touch(5, 0.5)]),
            &TouchCalculator::new(),
            &live_play,
        )
        .unwrap();

    assert_eq!(calculator.events().len(), 1);
    assert!(calculator.events()[0].setup_duration >= FLICK_MIN_SETUP_SECONDS);
    assert_eq!(calculator.player_stats().get(&player_id).unwrap().count, 1);
}

#[test]
fn counts_flick_when_dodge_byte_lags_the_contact() {
    // The ball can start accelerating a frame or two before the dodge-active byte
    // flips, so the flick touch precedes the recorded dodge start (a negative
    // `time_since_dodge`). That must not be rejected as "touch before dodge".
    let player_id = boxcars::RemoteId::Steam(1);
    let mut calculator = FlickCalculator::new();
    let live_play = live_play();

    // Carry setup (no dodge yet) long enough to qualify.
    for (frame_number, time) in [(1, 0.1), (2, 0.2), (3, 0.3)] {
        calculator
            .update(
                &frame(frame_number, time),
                &ball(glam::Vec3::new(60.0, 0.0, 112.0), glam::Vec3::ZERO),
                &players(false),
                &touch_state(vec![carry_touch(frame_number, time)]),
                &TouchCalculator::new(),
                &live_play,
            )
            .unwrap();
    }

    // Contact frame: the ball is launched but the dodge byte has not flipped yet.
    calculator
        .update(
            &frame(4, 0.4),
            &ball(
                glam::Vec3::new(60.0, 0.0, 160.0),
                glam::Vec3::new(1350.0, 0.0, 520.0),
            ),
            &players(false),
            &touch_state(vec![carry_touch(4, 0.4)]),
            &TouchCalculator::new(),
            &live_play,
        )
        .unwrap();
    assert!(calculator.events().is_empty());

    // Dodge byte flips one frame later. No fresh touch this frame, so the flick
    // stays anchored to the earlier contact and resolves despite the negative
    // time-since-dodge.
    calculator
        .update(
            &frame(5, 0.5),
            &ball(
                glam::Vec3::new(60.0, 0.0, 200.0),
                glam::Vec3::new(1350.0, 0.0, 540.0),
            ),
            &players(true),
            &touch_state(Vec::new()),
            &TouchCalculator::new(),
            &live_play,
        )
        .unwrap();

    assert_eq!(calculator.events().len(), 1);
    assert!(calculator.events()[0].time_since_dodge < 0.0);
    assert_eq!(calculator.player_stats().get(&player_id).unwrap().count, 1);
}

fn posed_flick_players(
    dodge_active: bool,
    dodge_torque: Option<glam::Vec3>,
    position: glam::Vec3,
    rotation: glam::Quat,
    velocity: glam::Vec3,
) -> PlayerFrameState {
    PlayerFrameState {
        players: vec![PlayerSample {
            player_id: boxcars::RemoteId::Steam(1),
            is_team_0: true,
            hitbox: default_car_hitbox(),
            rigid_body: Some(boxcars::RigidBody {
                sleeping: false,
                location: glam_to_vec(&position),
                rotation: glam_to_quat(&rotation),
                linear_velocity: Some(glam_to_vec(&velocity)),
                angular_velocity: Some(glam_to_vec(&glam::Vec3::ZERO)),
            }),
            boost_amount: None,
            last_boost_amount: None,
            boost_active: false,
            dodge_active,
            dodge_torque,
            powerslide_active: false,
            match_goals: None,
            match_assists: None,
            match_saves: None,
            match_shots: None,
            match_score: None,
        }],
    }
}

#[test]
fn labels_ground_musty_flick_from_inverted_backflip() {
    let player_id = boxcars::RemoteId::Steam(1);
    let mut calculator = FlickCalculator::new();
    let live_play = live_play();
    let dt = 0.04;
    let step = |f: usize| FrameInfo {
        frame_number: f,
        time: f as f32 * dt,
        dt,
        seconds_remaining: None,
    };

    // Frames 1..=6: ground dribble carry.
    for f in 1..=6 {
        calculator
            .update(
                &step(f),
                &ball(glam::Vec3::new(60.0, 0.0, 112.0), FLICK_CARRY_VELOCITY),
                &posed_flick_players(
                    false,
                    None,
                    glam::Vec3::new(0.0, 0.0, 17.0),
                    glam::Quat::IDENTITY,
                    FLICK_CARRY_VELOCITY,
                ),
                &touch_state(if f == 1 {
                    vec![carry_touch(f, f as f32 * dt)]
                } else {
                    Vec::new()
                }),
                &TouchCalculator::new(),
                &live_play,
            )
            .unwrap();
    }

    // Frames 7..=14: jump and pitch nose-down past vertical (~135 deg) with no
    // tornado roll/yaw spin, arriving inverted facing backward behind the ball.
    for idx in 0..8usize {
        let f = 7 + idx;
        let pitch_rad = (17.0 * (idx as f32 + 1.0)).to_radians();
        let rot = glam::Quat::from_rotation_y(pitch_rad);
        calculator
            .update(
                &step(f),
                &ball(
                    glam::Vec3::new(90.0, 0.0, 180.0 + idx as f32 * 8.0),
                    FLICK_CARRY_VELOCITY + glam::Vec3::new(0.0, 0.0, 150.0),
                ),
                &posed_flick_players(
                    false,
                    None,
                    glam::Vec3::new(0.0, 0.0, 40.0 + idx as f32 * 10.0),
                    rot,
                    FLICK_CARRY_VELOCITY + glam::Vec3::new(0.0, 0.0, 150.0),
                ),
                &touch_state(Vec::new()),
                &TouchCalculator::new(),
                &live_play,
            )
            .unwrap();
    }

    // Frame 15: pure backflip dodge while inverted nose-down past vertical.
    let musty_pose = glam::Quat::from_rotation_y(136.0f32.to_radians());
    calculator
        .update(
            &step(15),
            &ball(
                glam::Vec3::new(100.0, 0.0, 240.0),
                FLICK_CARRY_VELOCITY + glam::Vec3::new(0.0, 0.0, 120.0),
            ),
            &posed_flick_players(
                true,
                Some(BACKFLIP_DODGE_TORQUE),
                glam::Vec3::new(0.0, 0.0, 120.0),
                musty_pose,
                FLICK_CARRY_VELOCITY,
            ),
            &touch_state(Vec::new()),
            &TouchCalculator::new(),
            &live_play,
        )
        .unwrap();

    // Frame 17 (+0.08s): scoop contact launches the ball strongly forward and up.
    calculator
        .update(
            &step(17),
            &ball(
                glam::Vec3::new(140.0, 0.0, 250.0),
                FLICK_CARRY_VELOCITY + glam::Vec3::new(950.0, 0.0, 520.0),
            ),
            &posed_flick_players(
                true,
                Some(BACKFLIP_DODGE_TORQUE),
                glam::Vec3::new(20.0, 0.0, 130.0),
                musty_pose,
                FLICK_CARRY_VELOCITY,
            ),
            &touch_state(vec![carry_touch(17, 17.0 * dt)]),
            &TouchCalculator::new(),
            &live_play,
        )
        .unwrap();

    let event = calculator.events().first().expect("expected musty flick");
    assert_eq!(event.kind, "musty");
    assert_eq!(event.direction, "center");
    let stats = calculator.player_stats().get(&player_id).unwrap();
    assert_eq!(
        stats.event_count_with_labels(&[StatLabel::new("kind", "musty")]),
        1
    );
}

#[test]
fn labels_breezi_flick_from_tornado_spin_backflip() {
    let player_id = boxcars::RemoteId::Steam(1);
    let mut calculator = FlickCalculator::new();
    let live_play = live_play();
    let dt = 0.04;
    let step = |f: usize| FrameInfo {
        frame_number: f,
        time: f as f32 * dt,
        dt,
        seconds_remaining: None,
    };

    // Frames 1..=6: ground dribble carry.
    for f in 1..=6 {
        calculator
            .update(
                &step(f),
                &ball(glam::Vec3::new(60.0, 0.0, 112.0), FLICK_CARRY_VELOCITY),
                &posed_flick_players(
                    false,
                    None,
                    glam::Vec3::new(0.0, 0.0, 17.0),
                    glam::Quat::IDENTITY,
                    FLICK_CARRY_VELOCITY,
                ),
                &touch_state(if f == 1 {
                    vec![carry_touch(f, f as f32 * dt)]
                } else {
                    Vec::new()
                }),
                &TouchCalculator::new(),
                &live_play,
            )
            .unwrap();
    }

    // Frames 7..=18: airborne tornado spin (simultaneous yaw + roll) arriving
    // pitched nose-down, facing backward, and rolled past 90 deg (`up.z < 0`).
    let mut rot = glam::Quat::IDENTITY;
    for idx in 0..12usize {
        let f = 7 + idx;
        if idx < 11 {
            rot *= glam::Quat::from_euler(
                glam::EulerRot::ZYX,
                20.0f32.to_radians(),
                3.0f32.to_radians(),
                13.0f32.to_radians(),
            );
        } else {
            // Final pre-dodge pose: backward facing, nose down -30 deg, rolled 98 deg
            // (`up.z = cos(30)*cos(98) ~= -0.12`, `|roll| = cos(30)*sin(98) ~= 0.86`).
            rot = glam::Quat::from_euler(
                glam::EulerRot::ZYX,
                std::f32::consts::PI,
                30.0f32.to_radians(),
                98.0f32.to_radians(),
            );
        }
        calculator
            .update(
                &step(f),
                &ball(
                    glam::Vec3::new(85.0, 0.0, 175.0 + idx as f32 * 5.0),
                    FLICK_CARRY_VELOCITY + glam::Vec3::new(0.0, 0.0, 130.0),
                ),
                &posed_flick_players(
                    false,
                    None,
                    glam::Vec3::new(0.0, 0.0, 42.0 + idx as f32 * 7.0),
                    rot,
                    FLICK_CARRY_VELOCITY + glam::Vec3::new(0.0, 0.0, 130.0),
                ),
                &touch_state(Vec::new()),
                &TouchCalculator::new(),
                &live_play,
            )
            .unwrap();
    }

    // Frame 19: backflip dodge out of the tornado spin.
    calculator
        .update(
            &step(19),
            &ball(
                glam::Vec3::new(95.0, 0.0, 235.0),
                FLICK_CARRY_VELOCITY + glam::Vec3::new(0.0, 0.0, 100.0),
            ),
            &posed_flick_players(
                true,
                Some(BACKFLIP_DODGE_TORQUE),
                glam::Vec3::new(0.0, 0.0, 125.0),
                rot,
                FLICK_CARRY_VELOCITY,
            ),
            &touch_state(Vec::new()),
            &TouchCalculator::new(),
            &live_play,
        )
        .unwrap();

    // Frame 21 (+0.08s): scoop contact launches the ball strongly forward.
    calculator
        .update(
            &step(21),
            &ball(
                glam::Vec3::new(145.0, 0.0, 245.0),
                FLICK_CARRY_VELOCITY + glam::Vec3::new(980.0, 0.0, 460.0),
            ),
            &posed_flick_players(
                true,
                Some(BACKFLIP_DODGE_TORQUE),
                glam::Vec3::new(20.0, 0.0, 130.0),
                rot,
                FLICK_CARRY_VELOCITY,
            ),
            &touch_state(vec![carry_touch(21, 21.0 * dt)]),
            &TouchCalculator::new(),
            &live_play,
        )
        .unwrap();

    let event = calculator.events().first().expect("expected breezi flick");
    assert_eq!(event.kind, "breezi");
    let stats = calculator.player_stats().get(&player_id).unwrap();
    assert_eq!(
        stats.event_count_with_labels(&[StatLabel::new("kind", "breezi")]),
        1
    );
}

#[test]
fn flat_180_reverse_flick_is_not_classified_as_musty_or_breezi() {
    // An upright 180-degree reverse flick stays right-side-up (`up.z > 0`) and
    // must remain classified as `reverse`, never `musty` or `breezi`.
    let calculator = run_flick_scenario_with_setup_pose(
        BACKFLIP_DODGE_TORQUE,
        FLAT_FORWARD_LAUNCH,
        REVERSE_180_YAW_RADIANS,
        REVERSE_FLICK_ROLL,
    );
    let event = calculator.events().first().expect("expected reverse flick");
    assert_eq!(event.kind, "reverse");
}

#[test]
fn airborne_non_musty_dodge_is_not_a_flick() {
    // High-altitude airborne escort setups exist only to support aerial/ceiling/
    // reset Musty & Breezi flicks. An ordinary forward dodge at altitude must
    // not emit a flick through that path.
    let mut calculator = FlickCalculator::new();
    let live_play = live_play();
    let dt = 0.04;
    let step = |f: usize| FrameInfo {
        frame_number: f,
        time: f as f32 * dt,
        dt,
        seconds_remaining: None,
    };

    for f in 1..=10 {
        calculator
            .update(
                &step(f),
                &ball(glam::Vec3::new(140.0, 0.0, 1100.0), FLICK_CARRY_VELOCITY),
                &posed_flick_players(
                    false,
                    None,
                    glam::Vec3::new(0.0, 0.0, 1000.0),
                    glam::Quat::IDENTITY,
                    FLICK_CARRY_VELOCITY,
                ),
                &touch_state(if f == 1 {
                    vec![carry_touch(f, f as f32 * dt)]
                } else {
                    Vec::new()
                }),
                &TouchCalculator::new(),
                &live_play,
            )
            .unwrap();
    }

    calculator
        .update(
            &step(11),
            &ball(
                glam::Vec3::new(160.0, 0.0, 1110.0),
                FLICK_CARRY_VELOCITY + glam::Vec3::new(900.0, 0.0, 200.0),
            ),
            &posed_flick_players(
                true,
                Some(FORWARD_DODGE_TORQUE),
                glam::Vec3::new(0.0, 0.0, 1000.0),
                glam::Quat::IDENTITY,
                FLICK_CARRY_VELOCITY,
            ),
            &touch_state(vec![carry_touch(11, 11.0 * dt)]),
            &TouchCalculator::new(),
            &live_play,
        )
        .unwrap();

    assert!(calculator.events().is_empty());
}
