use super::*;

fn quaternion_from_yaw(yaw: f32) -> boxcars::Quaternion {
    let rotation = glam::Quat::from_rotation_z(yaw);
    boxcars::Quaternion {
        x: rotation.x,
        y: rotation.y,
        z: rotation.z,
        w: rotation.w,
    }
}

fn rigid_body(
    position: glam::Vec3,
    velocity: glam::Vec3,
    yaw: f32,
    nose_up_pitch: f32,
) -> boxcars::RigidBody {
    // Positive nose-up pitch is a negative rotation about +Y in right-handed
    // X-forward / Z-up coordinates (matching Rocket League's rigid-body convention).
    let rotation = glam::Quat::from_rotation_z(yaw) * glam::Quat::from_rotation_y(-nose_up_pitch);
    boxcars::RigidBody {
        sleeping: false,
        location: glam_to_vec(&position),
        rotation: boxcars::Quaternion {
            x: rotation.x,
            y: rotation.y,
            z: rotation.z,
            w: rotation.w,
        },
        linear_velocity: Some(glam_to_vec(&velocity)),
        angular_velocity: Some(glam_to_vec(&glam::Vec3::ZERO)),
    }
}

fn player(
    id: u64,
    velocity: glam::Vec3,
    yaw: f32,
    forward_pitch: f32,
    dodge_active: bool,
) -> PlayerSample {
    player_at_z(id, 20.0, velocity, yaw, forward_pitch, dodge_active)
}

fn player_at_z(
    id: u64,
    z: f32,
    velocity: glam::Vec3,
    yaw: f32,
    forward_pitch: f32,
    dodge_active: bool,
) -> PlayerSample {
    PlayerSample {
        player_id: boxcars::RemoteId::Steam(id),
        is_team_0: true,
        hitbox: default_car_hitbox(),
        rigid_body: Some(rigid_body(
            glam::Vec3::new(0.0, 0.0, z),
            velocity,
            yaw,
            forward_pitch,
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

fn player_with_spin(
    id: u64,
    z: f32,
    velocity: glam::Vec3,
    yaw: f32,
    forward_pitch: f32,
    angular_velocity: glam::Vec3,
    dodge_active: bool,
) -> PlayerSample {
    let mut sample = player_at_z(id, z, velocity, yaw, forward_pitch, dodge_active);
    if let Some(rigid_body) = sample.rigid_body.as_mut() {
        rigid_body.angular_velocity = Some(glam_to_vec(&angular_velocity));
    }
    sample
}

fn frame(frame_number: usize, time: f32) -> FrameInfo {
    FrameInfo {
        frame_number,
        time,
        dt: 0.05,
        seconds_remaining: None,
    }
}

fn players(player: PlayerSample) -> PlayerFrameState {
    PlayerFrameState {
        players: vec![player],
    }
}

#[test]
fn counts_backward_dodge_that_reorients_forward() {
    let player_id = boxcars::RemoteId::Steam(1);
    let mut calculator = HalfFlipCalculator::new();

    calculator
        .update(
            &frame(1, 1.00),
            &players(player(1, glam::Vec3::new(-600.0, 0.0, 0.0), 0.0, 0.0, true)),
            &LivePlayState::active_play(),
        )
        .unwrap();
    calculator
        .update(
            &frame(8, 1.35),
            &players(player(
                1,
                glam::Vec3::new(-900.0, 0.0, 0.0),
                0.0,
                std::f32::consts::FRAC_PI_2,
                true,
            )),
            &LivePlayState::active_play(),
        )
        .unwrap();
    calculator
        .update(
            &frame(15, 1.70),
            &players(player(
                1,
                glam::Vec3::new(-1300.0, 0.0, 0.0),
                std::f32::consts::PI,
                0.0,
                true,
            )),
            &LivePlayState::active_play(),
        )
        .unwrap();

    let stats = calculator.player_stats().get(&player_id).unwrap();
    assert_eq!(stats.count, 1);
    assert!(stats.last_quality.unwrap() >= HALF_FLIP_MIN_CONFIDENCE);
    assert_eq!(calculator.events().len(), 1);
    assert_eq!(calculator.events()[0].frame, 15);
    assert!(calculator.events()[0].start_backward_alignment >= 0.99);
    assert!(calculator.events()[0].best_reorientation_alignment >= 0.99);
}

#[test]
fn counts_low_jump_half_flip_start() {
    let mut calculator = HalfFlipCalculator::new();

    calculator
        .update(
            &frame(1, 1.00),
            &players(player_at_z(
                1,
                82.0,
                glam::Vec3::new(-520.0, 0.0, 0.0),
                0.0,
                0.0,
                true,
            )),
            &LivePlayState::active_play(),
        )
        .unwrap();
    calculator
        .update(
            &frame(8, 1.35),
            &players(player_at_z(
                1,
                70.0,
                glam::Vec3::new(-520.0, 0.0, 0.0),
                0.0,
                std::f32::consts::FRAC_PI_2,
                true,
            )),
            &LivePlayState::active_play(),
        )
        .unwrap();
    calculator
        .update(
            &frame(15, 1.70),
            &players(player_at_z(
                1,
                55.0,
                glam::Vec3::new(-520.0, 0.0, 0.0),
                std::f32::consts::PI,
                0.0,
                true,
            )),
            &LivePlayState::active_play(),
        )
        .unwrap();

    assert_eq!(calculator.events().len(), 1);
}

#[test]
fn counts_slow_orientation_clear_half_flip() {
    let mut calculator = HalfFlipCalculator::new();

    calculator
        .update(
            &frame(1, 1.00),
            &players(player_at_z(
                1,
                74.0,
                glam::Vec3::new(-120.0, 0.0, 0.0),
                0.0,
                0.0,
                true,
            )),
            &LivePlayState::active_play(),
        )
        .unwrap();
    calculator
        .update(
            &frame(8, 1.35),
            &players(player_at_z(
                1,
                62.0,
                glam::Vec3::new(-120.0, 0.0, 0.0),
                0.0,
                std::f32::consts::FRAC_PI_2,
                true,
            )),
            &LivePlayState::active_play(),
        )
        .unwrap();
    calculator
        .update(
            &frame(15, 1.70),
            &players(player_at_z(
                1,
                42.0,
                glam::Vec3::new(-120.0, 0.0, 0.0),
                std::f32::consts::PI,
                0.0,
                true,
            )),
            &LivePlayState::active_play(),
        )
        .unwrap();

    assert_eq!(calculator.events().len(), 1);
}

#[test]
fn counts_forward_travel_when_facing_reverses() {
    let mut calculator = HalfFlipCalculator::new();

    calculator
        .update(
            &frame(1, 1.00),
            &players(player_at_z(
                1,
                74.0,
                glam::Vec3::new(600.0, 0.0, 0.0),
                0.0,
                0.0,
                true,
            )),
            &LivePlayState::active_play(),
        )
        .unwrap();
    calculator
        .update(
            &frame(8, 1.35),
            &players(player_at_z(
                1,
                62.0,
                glam::Vec3::new(600.0, 0.0, 0.0),
                0.0,
                std::f32::consts::FRAC_PI_2,
                true,
            )),
            &LivePlayState::active_play(),
        )
        .unwrap();
    calculator
        .update(
            &frame(15, 1.70),
            &players(player_at_z(
                1,
                42.0,
                glam::Vec3::new(600.0, 0.0, 0.0),
                std::f32::consts::PI,
                0.0,
                true,
            )),
            &LivePlayState::active_play(),
        )
        .unwrap();

    assert_eq!(calculator.events().len(), 1);
    assert!(calculator.events()[0].start_backward_alignment < 0.0);
}

#[test]
fn counts_backward_dodge_without_start_height_filter() {
    let player_id = boxcars::RemoteId::Steam(1);
    let mut calculator = HalfFlipCalculator::new();

    calculator
        .update(
            &frame(1, 1.00),
            &players(player(
                1,
                glam::Vec3::new(-450.0, 0.0, 0.0),
                0.0,
                0.0,
                false,
            )),
            &LivePlayState::active_play(),
        )
        .unwrap();
    calculator
        .update(
            &frame(2, 1.05),
            &players(player_at_z(
                1,
                PLAYER_GROUND_Z_THRESHOLD + 250.0,
                glam::Vec3::new(-450.0, 0.0, 0.0),
                0.0,
                0.0,
                true,
            )),
            &LivePlayState::active_play(),
        )
        .unwrap();
    calculator
        .update(
            &frame(9, 1.40),
            &players(player_at_z(
                1,
                PLAYER_GROUND_Z_THRESHOLD + 320.0,
                glam::Vec3::new(-450.0, 0.0, 0.0),
                0.0,
                std::f32::consts::FRAC_PI_2,
                true,
            )),
            &LivePlayState::active_play(),
        )
        .unwrap();
    calculator
        .update(
            &frame(16, 1.75),
            &players(player_at_z(
                1,
                PLAYER_GROUND_Z_THRESHOLD + 280.0,
                glam::Vec3::new(-450.0, 0.0, 0.0),
                std::f32::consts::PI,
                0.0,
                true,
            )),
            &LivePlayState::active_play(),
        )
        .unwrap();

    let stats = calculator.player_stats().get(&player_id).unwrap();
    assert_eq!(stats.count, 1);
    assert_eq!(calculator.events().len(), 1);
    assert_eq!(calculator.events()[0].frame, 16);
    assert!(calculator.events()[0].confidence >= HALF_FLIP_MIN_CONFIDENCE);
}

#[test]
fn rejects_dodge_without_facing_reversal() {
    let player_id = boxcars::RemoteId::Steam(1);
    let mut calculator = HalfFlipCalculator::new();

    calculator
        .update(
            &frame(1, 1.00),
            &players(player(1, glam::Vec3::new(900.0, 0.0, 0.0), 0.0, 0.0, true)),
            &LivePlayState::active_play(),
        )
        .unwrap();
    calculator
        .update(
            &frame(15, 1.70),
            &players(player(1, glam::Vec3::new(1300.0, 0.0, 0.0), 0.0, 0.0, true)),
            &LivePlayState::active_play(),
        )
        .unwrap();

    assert!(calculator.player_stats().get(&player_id).is_none());
    assert!(calculator.events().is_empty());
}

#[test]
fn rejects_flip_that_has_not_cancelled_back_to_horizontal_facing() {
    let player_id = boxcars::RemoteId::Steam(1);
    let mut calculator = HalfFlipCalculator::new();

    calculator
        .update(
            &frame(1, 1.00),
            &players(player_at_z(
                1,
                74.0,
                glam::Vec3::new(-600.0, 0.0, 0.0),
                0.0,
                0.0,
                true,
            )),
            &LivePlayState::active_play(),
        )
        .unwrap();
    calculator
        .update(
            &frame(15, 1.70),
            &players(player_at_z(
                1,
                62.0,
                glam::Vec3::new(-600.0, 0.0, 0.0),
                std::f32::consts::PI,
                std::f32::consts::FRAC_PI_2,
                true,
            )),
            &LivePlayState::active_play(),
        )
        .unwrap();

    assert!(calculator.player_stats().get(&player_id).is_none());
    assert!(calculator.events().is_empty());
}

#[test]
fn rejects_end_over_end_flip_that_rotates_away_after_reaching_opposite() {
    let player_id = boxcars::RemoteId::Steam(1);
    let mut calculator = HalfFlipCalculator::new();

    calculator
        .update(
            &frame(1, 1.00),
            &players(player_at_z(
                1,
                74.0,
                glam::Vec3::new(-600.0, 0.0, 0.0),
                0.0,
                0.0,
                true,
            )),
            &LivePlayState::active_play(),
        )
        .unwrap();
    calculator
        .update(
            &frame(5, 1.20),
            &players(player_at_z(
                1,
                72.0,
                glam::Vec3::new(-600.0, 0.0, 0.0),
                0.0,
                std::f32::consts::FRAC_PI_2,
                true,
            )),
            &LivePlayState::active_play(),
        )
        .unwrap();
    calculator
        .update(
            &frame(8, 1.35),
            &players(player_at_z(
                1,
                66.0,
                glam::Vec3::new(-600.0, 0.0, 0.0),
                std::f32::consts::PI,
                0.0,
                true,
            )),
            &LivePlayState::active_play(),
        )
        .unwrap();
    calculator
        .update(
            &frame(11, 1.50),
            &players(player_at_z(
                1,
                58.0,
                glam::Vec3::new(-600.0, 0.0, 0.0),
                0.0,
                0.0,
                true,
            )),
            &LivePlayState::active_play(),
        )
        .unwrap();
    calculator
        .update(
            &frame(15, 1.70),
            &players(player_at_z(
                1,
                42.0,
                glam::Vec3::new(-600.0, 0.0, 0.0),
                std::f32::consts::PI,
                0.0,
                true,
            )),
            &LivePlayState::active_play(),
        )
        .unwrap();

    assert!(calculator.player_stats().get(&player_id).is_none());
    assert!(calculator.events().is_empty());
}

#[test]
fn rejects_air_hit_tumble_dodge_where_spin_precedes_the_dodge() {
    // Failed wave dash after getting bumped in the air: the car is already
    // tumbling hard (and traveling forward into the spin) *before* the dodge
    // byte fires, then somersaults through vertical and lands facing the other
    // way. The facing reversal was not produced by the dodge, so it must not be
    // counted as a half-flip.
    let player_id = boxcars::RemoteId::Steam(1);
    let mut calculator = HalfFlipCalculator::new();

    // Pre-dodge frame: spinning fast, nose flat, moving forward (facing +X).
    calculator
        .update(
            &frame(1, 1.00),
            &players(player_with_spin(
                1,
                90.0,
                glam::Vec3::new(600.0, 0.0, 0.0),
                0.0,
                0.0,
                glam::Vec3::new(0.0, 0.0, 500.0),
                false,
            )),
            &LivePlayState::active_play(),
        )
        .unwrap();
    // Dodge byte fires while still traveling forward into the spin.
    calculator
        .update(
            &frame(2, 1.05),
            &players(player_with_spin(
                1,
                95.0,
                glam::Vec3::new(600.0, 0.0, 0.0),
                0.0,
                0.0,
                glam::Vec3::new(0.0, 0.0, 500.0),
                true,
            )),
            &LivePlayState::active_play(),
        )
        .unwrap();
    calculator
        .update(
            &frame(8, 1.35),
            &players(player_with_spin(
                1,
                95.0,
                glam::Vec3::new(600.0, 0.0, 0.0),
                0.0,
                std::f32::consts::FRAC_PI_2,
                glam::Vec3::new(0.0, 0.0, 500.0),
                true,
            )),
            &LivePlayState::active_play(),
        )
        .unwrap();
    calculator
        .update(
            &frame(15, 1.70),
            &players(player_with_spin(
                1,
                80.0,
                glam::Vec3::new(600.0, 0.0, 0.0),
                std::f32::consts::PI,
                0.0,
                glam::Vec3::new(0.0, 0.0, 500.0),
                true,
            )),
            &LivePlayState::active_play(),
        )
        .unwrap();

    assert!(calculator.player_stats().get(&player_id).is_none());
    assert!(calculator.events().is_empty());
}

#[test]
fn counts_deliberate_backward_half_flip_despite_elevated_pre_dodge_spin() {
    // A real backward half-flip entry (velocity opposes facing) must still count
    // even with elevated pre-dodge spin: the air-hit guard only rejects
    // forward-entry tumbles, not deliberate reversals.
    let player_id = boxcars::RemoteId::Steam(1);
    let mut calculator = HalfFlipCalculator::new();

    // Pre-dodge frame: spinning, but driving backward (facing +X, moving -X).
    calculator
        .update(
            &frame(1, 1.00),
            &players(player_with_spin(
                1,
                74.0,
                glam::Vec3::new(-600.0, 0.0, 0.0),
                0.0,
                0.0,
                glam::Vec3::new(0.0, 0.0, 500.0),
                false,
            )),
            &LivePlayState::active_play(),
        )
        .unwrap();
    calculator
        .update(
            &frame(2, 1.05),
            &players(player_with_spin(
                1,
                72.0,
                glam::Vec3::new(-600.0, 0.0, 0.0),
                0.0,
                0.0,
                glam::Vec3::new(0.0, 0.0, 500.0),
                true,
            )),
            &LivePlayState::active_play(),
        )
        .unwrap();
    calculator
        .update(
            &frame(8, 1.35),
            &players(player_with_spin(
                1,
                62.0,
                glam::Vec3::new(-600.0, 0.0, 0.0),
                0.0,
                std::f32::consts::FRAC_PI_2,
                glam::Vec3::new(0.0, 0.0, 500.0),
                true,
            )),
            &LivePlayState::active_play(),
        )
        .unwrap();
    calculator
        .update(
            &frame(15, 1.70),
            &players(player_with_spin(
                1,
                42.0,
                glam::Vec3::new(-600.0, 0.0, 0.0),
                std::f32::consts::PI,
                0.0,
                glam::Vec3::new(0.0, 0.0, 500.0),
                true,
            )),
            &LivePlayState::active_play(),
        )
        .unwrap();

    let stats = calculator.player_stats().get(&player_id).unwrap();
    assert_eq!(stats.count, 1);
    assert_eq!(calculator.events().len(), 1);
    assert!(calculator.events()[0].start_backward_alignment >= 0.0);
}

#[test]
fn rejects_backward_dodge_without_reorientation() {
    let player_id = boxcars::RemoteId::Steam(1);
    let mut calculator = HalfFlipCalculator::new();

    calculator
        .update(
            &frame(1, 1.00),
            &players(player(1, glam::Vec3::new(-600.0, 0.0, 0.0), 0.0, 0.0, true)),
            &LivePlayState::active_play(),
        )
        .unwrap();
    calculator
        .update(
            &frame(15, 1.70),
            &players(PlayerSample {
                rigid_body: Some(boxcars::RigidBody {
                    rotation: quaternion_from_yaw(0.0),
                    ..rigid_body(
                        glam::Vec3::new(0.0, 0.0, 20.0),
                        glam::Vec3::new(-900.0, 0.0, 0.0),
                        0.0,
                        0.0,
                    )
                }),
                ..player(1, glam::Vec3::new(-900.0, 0.0, 0.0), 0.0, 0.0, true)
            }),
            &LivePlayState::active_play(),
        )
        .unwrap();

    assert!(calculator.player_stats().get(&player_id).is_none());
    assert!(calculator.events().is_empty());
}

#[test]
fn clears_previous_dodge_active_on_non_live_stoppage() {
    let mut calculator = HalfFlipCalculator::new();

    // End live play with dodge_active = true.
    calculator
        .update(
            &frame(1, 1.00),
            &players(player(1, glam::Vec3::new(-520.0, 0.0, 0.0), 0.0, 0.0, true)),
            &LivePlayState::active_play(),
        )
        .unwrap();
    // Stoppage clears previous_dodge_active.
    calculator
        .update(
            &frame(2, 1.05),
            &players(player(1, glam::Vec3::new(-520.0, 0.0, 0.0), 0.0, 0.0, true)),
            &LivePlayState {
                gameplay_phase: GameplayPhase::PostGoal,
                is_live_play: false,
            },
        )
        .unwrap();
    // Fresh half-flip starting on the first live frame with dodge_active = true.
    calculator
        .update(
            &frame(10, 5.00),
            &players(player_at_z(
                1,
                82.0,
                glam::Vec3::new(-520.0, 0.0, 0.0),
                0.0,
                0.0,
                true,
            )),
            &LivePlayState::active_play(),
        )
        .unwrap();
    calculator
        .update(
            &frame(17, 5.35),
            &players(player_at_z(
                1,
                70.0,
                glam::Vec3::new(-520.0, 0.0, 0.0),
                0.0,
                std::f32::consts::FRAC_PI_2,
                true,
            )),
            &LivePlayState::active_play(),
        )
        .unwrap();
    calculator
        .update(
            &frame(24, 5.70),
            &players(player_at_z(
                1,
                55.0,
                glam::Vec3::new(-520.0, 0.0, 0.0),
                std::f32::consts::PI,
                0.0,
                true,
            )),
            &LivePlayState::active_play(),
        )
        .unwrap();

    assert_eq!(calculator.events().len(), 1);
    assert_eq!(calculator.events()[0].frame, 24);
}

type CapturedLiveFrame = (f32, [f32; 3], [f32; 3], [f32; 4], [f32; 3], bool);

fn run_captured_live_frames(frames: &[CapturedLiveFrame]) -> Vec<HalfFlipEvent> {
    let mut calculator = HalfFlipCalculator::new();
    let mut prev_t = frames.first().map_or(0.0, |f| f.0);
    for (idx, &(t, pos, vel, rot, ang, dodge_active)) in frames.iter().enumerate() {
        let dt = (t - prev_t).max(0.0);
        prev_t = t;
        let sample = PlayerSample {
            player_id: boxcars::RemoteId::Steam(1),
            is_team_0: true,
            hitbox: default_car_hitbox(),
            rigid_body: Some(boxcars::RigidBody {
                sleeping: false,
                location: glam_to_vec(&glam::Vec3::from_array(pos)),
                rotation: boxcars::Quaternion {
                    x: rot[0],
                    y: rot[1],
                    z: rot[2],
                    w: rot[3],
                },
                linear_velocity: Some(glam_to_vec(&glam::Vec3::from_array(vel))),
                angular_velocity: Some(glam_to_vec(&glam::Vec3::from_array(ang))),
            }),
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
        };
        calculator
            .update(
                &FrameInfo {
                    frame_number: idx,
                    time: t,
                    dt,
                    seconds_remaining: None,
                },
                &players(sample),
                &LivePlayState::active_play(),
            )
            .unwrap();
    }
    calculator.events().to_vec()
}

// soak-2.saf Raja (onset=52.937s, 46 frames)
#[rustfmt::skip]
const HF_RAJA_SOAK2: &[CapturedLiveFrame] = &[
    (0.0000, [-3282.2, 4257.0, 17.0], [-1275.6, -600.8, 0.3], [0.00463, 0.00104, -0.97566, 0.21924], [0.0, -0.0, 10.7], false),
    (0.0083, [-3292.8, 4252.0, 17.0], [-1275.1, -601.9, 0.3], [0.00463, 0.00104, -0.97556, 0.21966], [0.0, -0.0, 11.0], false),
    (0.0583, [-3356.5, 4221.7, 17.0], [-1271.9, -608.6, 0.3], [0.00467, 0.00107, -0.97490, 0.22261], [0.0, -0.0, 12.1], false),
    (0.1083, [-3420.1, 4191.3, 17.0], [-1274.8, -599.7, 0.3], [0.00467, 0.00107, -0.97485, 0.22279], [0.3, 0.1, -31.4], false),
    (0.1583, [-3484.0, 4162.1, 28.8], [-1269.6, -586.1, 310.7], [0.00467, 0.00109, -0.97811, 0.20805], [0.1, -0.1, -29.5], false),
    (0.2083, [-3547.0, 4132.5, 44.4], [-1260.1, -590.7, 300.2], [0.00474, 0.00101, -0.97802, 0.20847], [-0.2, -0.4, 2.9], false),
    (0.2166, [-3557.5, 4127.6, 46.8], [-1260.1, -590.7, 294.8], [0.00478, 0.00102, -0.97799, 0.20861], [-0.2, -0.4, 2.9], false),
    (0.2249, [-3568.0, 4122.7, 49.2], [-1260.1, -590.7, 289.3], [0.00478, 0.00102, -0.97797, 0.20870], [-0.2, -0.3, 2.8], false),
    (0.2333, [-3578.5, 4117.8, 51.6], [-1260.1, -590.7, 283.9], [0.00479, 0.00097, -0.97794, 0.20884], [-0.2, -0.3, 2.8], true),
    (0.2416, [-3591.8, 4112.4, 53.9], [-1592.5, -647.4, 278.5], [0.00996, 0.00110, -0.97788, 0.20892], [28.0, -121.3, 2.5], true),
    (0.2499, [-3606.5, 4106.7, 56.2], [-1762.2, -676.4, 273.1], [0.02286, 0.00131, -0.97765, 0.20900], [70.2, -301.0, 2.1], true),
    (0.2624, [-3628.5, 4098.3, 59.5], [-1762.8, -676.6, 264.9], [0.05582, 0.00203, -0.97635, 0.20884], [126.2, -534.8, 1.6], true),
    (0.2708, [-3643.2, 4092.6, 61.7], [-1763.3, -676.9, 259.4], [0.08590, 0.00272, -0.97424, 0.20847], [127.2, -535.1, 1.1], true),
    (0.2791, [-3657.9, 4087.0, 63.8], [-1763.8, -677.1, 253.9], [0.11591, 0.00343, -0.97125, 0.20790], [127.8, -534.9, 0.7], true),
    (0.2874, [-3672.4, 4081.4, 65.9], [-1734.1, -666.9, 248.6], [0.14411, 0.00536, -0.96718, 0.20922], [143.4, -512.9, 50.1], true),
    (0.2958, [-3685.5, 4076.3, 67.9], [-1579.4, -613.7, 244.2], [0.16445, 0.01311, -0.96124, 0.22092], [219.3, -408.3, 294.4], true),
    (0.3041, [-3698.7, 4071.2, 69.9], [-1579.4, -613.7, 238.7], [0.18986, 0.02015, -0.95408, 0.23081], [205.2, -457.2, 225.3], true),
    (0.3124, [-3711.9, 4066.1, 71.8], [-1579.4, -613.7, 233.3], [0.21696, 0.02586, -0.94641, 0.23785], [195.3, -485.5, 168.0], true),
    (0.3208, [-3725.0, 4061.0, 73.7], [-1579.4, -613.7, 227.9], [0.24486, 0.03049, -0.93824, 0.24253], [189.3, -501.4, 122.8], true),
    (0.3291, [-3737.9, 4055.8, 75.9], [-1552.7, -618.5, 257.7], [0.26806, 0.03788, -0.93049, 0.24676], [220.7, -401.8, 134.8], true),
    (0.3416, [-3755.6, 4047.8, 81.4], [-1415.8, -643.1, 430.3], [0.26902, 0.07187, -0.92440, 0.26067], [427.4, 27.9, 333.1], true),
    (0.3916, [-3818.5, 4013.6, 108.2], [-1102.8, -715.9, 538.9], [0.31153, 0.20879, -0.87225, 0.31391], [425.6, -72.7, 334.8], true),
    (0.4374, [-3857.8, 3979.1, 121.5], [-713.4, -772.7, 197.1], [0.31823, 0.34029, -0.81084, 0.35423], [449.1, 60.6, 311.0], true),
    (0.4874, [-3882.0, 3939.6, 133.1], [-392.4, -796.0, 270.4], [0.35643, 0.46753, -0.73098, 0.34648], [534.9, -123.8, -15.6], true),
    (0.5332, [-3898.8, 3903.0, 145.5], [-365.2, -798.6, 258.1], [-0.46353, -0.52762, 0.65788, -0.27194], [450.1, -159.8, -272.5], true),
    (0.5836, [-3914.2, 3862.6, 159.1], [-269.0, -804.7, 277.1], [-0.58183, -0.55469, 0.56977, -0.17077], [432.6, -170.8, -293.5], true),
    (0.6335, [-3927.6, 3822.3, 172.1], [-268.7, -805.9, 246.1], [-0.67990, -0.55869, 0.47179, -0.05484], [430.8, -136.0, -313.6], true),
    (0.6879, [-3942.2, 3778.4, 184.4], [-268.8, -808.7, 212.9], [-0.75978, -0.54165, 0.35124, 0.07726], [432.0, -129.7, -314.6], true),
    (0.7337, [-3954.6, 3741.3, 193.4], [-269.5, -811.4, 184.2], [-0.80412, -0.51103, 0.23933, 0.18700], [432.4, -129.0, -314.5], true),
    (0.7796, [-3967.0, 3704.0, 201.0], [-270.8, -814.2, 154.6], [-0.82629, -0.46641, 0.12089, 0.29170], [432.5, -128.9, -314.4], true),
    (0.8254, [-3979.4, 3666.6, 207.3], [-272.6, -816.5, 124.3], [-0.82577, -0.40898, -0.00094, 0.38838], [432.5, -128.9, -314.4], true),
    (0.8754, [-3993.1, 3625.7, 212.5], [-274.9, -818.4, 90.3], [-0.79935, -0.33357, -0.13363, 0.48158], [432.5, -128.9, -314.4], true),
    (0.9254, [-4006.9, 3584.8, 216.0], [-277.4, -819.3, 55.8], [-0.75819, -0.26301, -0.24002, 0.54623], [390.9, -119.0, -290.5], false),
    (0.9753, [-4020.9, 3543.8, 217.8], [-279.8, -819.4, 21.1], [-0.71573, -0.20388, -0.31937, 0.58665], [332.7, -103.2, -255.9], false),
    (1.0253, [-4031.4, 3503.9, 218.2], [-127.0, -772.5, 0.9], [-0.69527, -0.11910, -0.40606, 0.58098], [74.7, -26.1, -532.1], false),
    (1.0753, [-4037.8, 3465.3, 217.2], [-128.9, -771.3, -33.9], [-0.68995, -0.03161, -0.47972, 0.54115], [80.2, -32.2, -441.8], false),
    (1.1253, [-4045.3, 3427.6, 214.2], [-172.8, -739.0, -79.1], [-0.67632, 0.06363, -0.55160, 0.48402], [48.3, -14.7, -547.7], false),
    (1.1753, [-4055.5, 3391.9, 209.0], [-220.2, -687.4, -121.9], [-0.65316, 0.16322, -0.61602, 0.40898], [64.1, -39.8, -544.6], false),
    (1.2211, [-4065.4, 3362.8, 202.8], [-198.2, -590.2, -140.5], [-0.59589, 0.24452, -0.67587, 0.35822], [157.9, -181.2, -481.5], false),
    (1.2711, [-4068.9, 3338.8, 196.8], [19.8, -397.4, -109.1], [-0.54370, 0.29239, -0.70902, 0.34087], [100.2, -31.1, -106.2], false),
    (1.3211, [-4066.0, 3324.4, 190.8], [67.5, -215.7, -130.7], [-0.52966, 0.30471, -0.71164, 0.34667], [38.3, -52.3, -4.0], false),
    (1.3711, [-4063.6, 3313.4, 185.9], [32.3, -231.2, -70.4], [-0.51917, 0.30462, -0.71393, 0.35773], [41.3, -42.6, 29.1], false),
    (1.4211, [-4063.0, 3301.0, 184.2], [-1.5, -261.0, -9.7], [-0.51199, 0.30633, -0.70895, 0.37605], [74.2, -21.6, 60.9], false),
    (1.4711, [-4063.8, 3286.9, 185.2], [-24.4, -298.0, 36.8], [-0.50610, 0.31152, -0.69537, 0.40408], [114.3, -14.1, 97.7], false),
    (1.5211, [-4065.3, 3270.6, 187.8], [-31.7, -346.4, 60.9], [-0.49807, 0.32097, -0.67452, 0.44037], [156.1, -3.6, 102.3], false),
    (1.5461, [-4066.1, 3261.5, 189.4], [-31.3, -374.1, 61.8], [-0.49266, 0.32948, -0.66223, 0.45846], [174.7, 7.1, 88.4], false),
];

// final-2.saf Hollywood (onset=387.859s, 46 frames)
#[rustfmt::skip]
#[allow(clippy::approx_constant)]
const HF_HOLLYWOOD_FINAL2: &[CapturedLiveFrame] = &[
    (0.0000, [-589.3, 683.1, 18.3], [1210.3, -1568.6, 0.5], [0.00374, 0.00761, -0.44110, 0.89742], [0.0, 0.0, 0.0], false),
    (0.0084, [-579.2, 670.0, 18.3], [1210.3, -1568.6, 0.5], [0.00374, 0.00761, -0.44110, 0.89742], [0.0, 0.0, 0.0], false),
    (0.0544, [-523.7, 598.2, 18.3], [1210.3, -1568.6, 0.5], [0.00374, 0.00761, -0.44110, 0.89742], [0.0, 0.0, 0.0], false),
    (0.1003, [-468.2, 526.3, 18.3], [1210.3, -1568.6, 0.5], [0.00374, 0.00761, -0.44110, 0.89742], [0.0, 0.0, 0.0], false),
    (0.1463, [-412.7, 454.3, 21.5], [1213.5, -1572.8, 297.2], [0.00374, 0.00761, -0.44110, 0.89742], [0.0, 0.0, 0.0], false),
    (0.1923, [-357.3, 382.6, 35.7], [1203.5, -1559.8, 319.3], [0.00376, 0.00766, -0.44110, 0.89742], [0.2, 0.1, 0.0], false),
    (0.2383, [-302.2, 311.1, 49.6], [1203.5, -1559.8, 291.7], [0.00379, 0.00770, -0.44110, 0.89742], [0.1, 0.1, 0.0], false),
    (0.2467, [-292.1, 298.1, 52.0], [1203.5, -1559.8, 286.3], [0.00379, 0.00770, -0.44110, 0.89742], [0.1, 0.1, 0.0], false),
    (0.2550, [-281.2, 284.9, 54.3], [1305.8, -1582.4, 275.5], [0.00401, 0.00978, -0.44108, 0.89740], [26.7, 43.1, 0.3], true),
    (0.2634, [-268.0, 271.2, 56.4], [1586.7, -1644.3, 255.3], [0.00499, 0.01971, -0.44099, 0.89728], [126.1, 203.1, 1.4], true),
    (0.2718, [-254.8, 257.5, 58.5], [1586.9, -1644.5, 249.8], [0.00677, 0.03721, -0.44072, 0.89685], [223.1, 357.4, 2.5], true),
    (0.2801, [-241.6, 243.8, 60.5], [1587.2, -1644.9, 244.4], [0.00934, 0.06204, -0.44008, 0.89576], [292.3, 465.9, 3.1], true),
    (0.2885, [-228.3, 230.1, 62.5], [1587.5, -1645.4, 238.9], [0.01251, 0.09199, -0.43896, 0.89370], [293.4, 465.2, 3.0], true),
    (0.3010, [-208.5, 209.5, 65.4], [1587.9, -1645.9, 230.6], [0.01734, 0.13680, -0.43656, 0.88905], [294.5, 464.5, 2.7], true),
    (0.3094, [-195.3, 195.8, 67.3], [1588.0, -1646.0, 225.2], [0.02058, 0.16646, -0.43448, 0.88493], [295.0, 464.2, 2.6], true),
    (0.3177, [-182.0, 182.1, 69.1], [1588.0, -1646.0, 219.7], [0.02385, 0.19603, -0.43198, 0.88000], [295.3, 464.0, 2.4], true),
    (0.3303, [-162.2, 161.5, 71.8], [1588.0, -1646.0, 211.6], [0.02867, 0.24001, -0.42746, 0.87112], [295.7, 463.8, 2.2], true),
    (0.3387, [-148.9, 147.7, 73.5], [1588.0, -1646.0, 206.2], [0.03194, 0.26903, -0.42402, 0.86418], [295.8, 463.7, 2.1], true),
    (0.3470, [-135.7, 134.0, 75.2], [1588.0, -1646.0, 200.8], [0.03510, 0.29780, -0.42016, 0.85647], [295.9, 463.6, 2.1], true),
    (0.3554, [-122.5, 120.3, 76.8], [1588.0, -1646.0, 195.3], [0.03827, 0.32637, -0.41589, 0.84797], [296.0, 463.6, 2.0], true),
    (0.3637, [-109.6, 106.9, 78.3], [1550.0, -1608.9, 181.7], [0.04280, 0.35984, -0.41044, 0.83679], [302.2, 459.3, -1.6], true),
    (0.4139, [-37.3, 31.6, 84.8], [1446.1, -1507.5, 72.3], [0.06813, 0.53362, -0.37095, 0.75697], [302.9, 459.1, 3.5], true),
    (0.4659, [21.9, -31.3, 89.2], [840.7, -964.7, 39.9], [0.14391, 0.65038, -0.33483, 0.66647], [285.7, 247.3, -174.6], true),
    (0.5161, [36.6, -48.3, 92.4], [233.0, -267.7, 95.8], [-0.34621, -0.72270, 0.33973, -0.49237], [500.8, 212.6, 80.0], true),
    (0.5621, [42.6, -52.5, 98.6], [72.0, 14.6, 150.2], [-0.34801, -0.76859, 0.27743, -0.45955], [150.5, -90.7, 370.1], true),
    (0.6122, [45.0, -50.0, 105.5], [64.6, 22.9, 103.1], [0.29641, 0.80992, -0.16457, 0.47863], [233.7, -86.8, 409.6], true),
    (0.6624, [47.0, -49.8, 108.7], [35.1, -21.8, 29.2], [0.24253, 0.84271, -0.08241, 0.47353], [157.1, 181.6, 325.2], true),
    (0.7126, [46.9, -51.2, 110.2], [-29.0, -26.1, 39.4], [0.19847, 0.90094, -0.03797, 0.38402], [121.0, 413.0, 212.2], true),
    (0.7628, [46.7, -52.1, 109.6], [23.1, -18.1, -48.1], [0.17644, 0.95051, -0.03291, 0.25361], [91.3, 539.1, 59.4], true),
    (0.8129, [50.0, -54.1, 105.8], [87.3, -58.0, -74.7], [-0.17593, -0.97517, 0.07820, -0.10947], [-148.1, 525.0, -70.2], true),
    (0.8631, [54.9, -57.9, 103.3], [101.0, -77.8, -25.3], [-0.18226, -0.97722, 0.09601, 0.05095], [223.9, 493.5, -93.6], true),
    (0.9133, [60.1, -61.8, 102.4], [104.0, -79.0, -16.6], [-0.19628, -0.95681, 0.02156, 0.21335], [330.1, 421.1, -127.5], true),
    (0.9634, [65.3, -65.8, 100.6], [106.6, -80.3, -50.7], [-0.20394, -0.92451, -0.03635, 0.31995], [275.0, 369.0, -103.6], false),
    (1.0136, [70.7, -69.8, 97.0], [108.6, -81.3, -85.2], [-0.20702, -0.88498, -0.08341, 0.40865], [231.0, 322.4, -82.4], false),
    (1.0596, [75.7, -73.6, 92.3], [107.7, -80.8, -113.5], [0.20688, 0.84630, 0.11832, -0.47643], [198.2, 284.2, -65.9], false),
    (1.1098, [81.0, -77.6, 85.8], [106.3, -80.1, -143.1], [0.20460, 0.80403, 0.14938, -0.53792], [168.7, 247.0, -51.1], false),
    (1.1599, [86.3, -81.6, 77.8], [105.3, -79.6, -172.4], [0.20070, 0.76352, 0.17424, -0.58856], [144.4, 214.2, -39.3], false),
    (1.2101, [91.6, -85.5, 68.3], [104.7, -79.3, -201.6], [0.19593, 0.72570, 0.19427, -0.63027], [124.2, 185.4, -30.0], false),
    (1.2603, [96.8, -89.5, 57.8], [108.5, -83.1, -174.6], [-0.19190, -0.68858, -0.20661, 0.66810], [53.0, 280.5, 18.8], false),
    (1.3105, [103.4, -93.7, 56.8], [140.1, -80.1, 36.2], [-0.17021, -0.60875, -0.20374, 0.74762], [325.5, 414.3, 157.1], false),
    (1.3606, [110.4, -97.7, 57.7], [140.9, -80.5, 5.4], [-0.10312, -0.52099, -0.19908, 0.82359], [284.5, 363.6, 159.5], false),
    (1.4108, [117.5, -101.7, 57.2], [142.4, -81.3, -24.3], [-0.04811, -0.43938, -0.19439, 0.87570], [240.6, 317.5, 125.3], false),
    (1.4651, [125.2, -106.1, 54.7], [141.4, -80.8, -60.4], [0.00099, -0.35787, -0.18952, 0.91434], [199.3, 274.7, 97.8], false),
    (1.5153, [132.1, -110.1, 50.7], [129.2, -75.6, -98.1], [0.03595, -0.28758, -0.18718, 0.93860], [159.0, 293.2, 48.9], false),
    (1.5613, [138.4, -113.6, 44.9], [141.7, -75.7, -146.5], [0.05957, -0.20658, -0.18758, 0.95843], [160.4, 363.3, 60.8], false),
    (1.5948, [143.1, -116.0, 39.2], [142.7, -71.1, -181.4], [0.07448, -0.13894, -0.18747, 0.96954], [155.6, 398.3, 51.2], false),
];

// final-2.saf Junker (onset=387.959s, 44 frames)
#[rustfmt::skip]
const HF_JUNKER_FINAL2: &[CapturedLiveFrame] = &[
    (0.0000, [541.5, -714.4, 17.0], [-1250.4, 1539.8, 0.5], [-0.00428, 0.00204, 0.90287, 0.42989], [-0.0, -0.0, 0.0], false),
    (0.0084, [531.1, -701.6, 17.0], [-1250.4, 1539.8, 0.5], [-0.00428, 0.00204, 0.90287, 0.42989], [-0.0, -0.0, 0.0], false),
    (0.0544, [473.7, -631.0, 17.0], [-1250.1, 1540.0, 0.5], [-0.00428, 0.00204, 0.90283, 0.42998], [-0.0, -0.0, -0.7], false),
    (0.1003, [416.4, -560.4, 17.0], [-1249.8, 1540.2, 0.5], [-0.00428, 0.00204, 0.90277, 0.43011], [-0.0, -0.0, -0.5], false),
    (0.1463, [359.1, -489.8, 20.1], [-1251.4, 1542.6, 297.2], [-0.00428, 0.00204, 0.90273, 0.43019], [-0.0, -0.0, -0.2], false),
    (0.2007, [291.7, -406.7, 37.0], [-1240.6, 1529.6, 316.1], [-0.00433, 0.00206, 0.90270, 0.43023], [-0.1, -0.1, -0.1], false),
    (0.2383, [245.2, -349.3, 48.3], [-1240.6, 1529.6, 291.7], [-0.00433, 0.00206, 0.90270, 0.43023], [-0.0, -0.0, -0.1], false),
    (0.2467, [234.9, -336.6, 50.7], [-1240.6, 1529.6, 286.3], [-0.00433, 0.00206, 0.90270, 0.43023], [-0.0, -0.0, -0.1], false),
    (0.2550, [224.3, -323.1, 53.0], [-1263.7, 1618.1, 275.3], [-0.00602, 0.00330, 0.90269, 0.43023], [-44.7, -23.3, -0.2], true),
    (0.2634, [213.3, -307.6, 55.1], [-1327.1, 1860.3, 254.7], [-0.01392, 0.00923, 0.90259, 0.43017], [-210.2, -109.7, -0.5], true),
    (0.2718, [202.2, -292.1, 57.2], [-1327.2, 1860.5, 249.2], [-0.02788, 0.01970, 0.90217, 0.43004], [-371.3, -194.5, -0.8], true),
    (0.2801, [191.1, -276.6, 59.2], [-1327.4, 1860.7, 243.8], [-0.04778, 0.03461, 0.90112, 0.42953], [-486.8, -255.9, -1.0], true),
    (0.2885, [180.1, -261.0, 61.2], [-1327.7, 1861.1, 238.3], [-0.07189, 0.05259, 0.89909, 0.42860], [-486.5, -256.6, -0.9], true),
    (0.2968, [169.0, -245.5, 63.1], [-1328.0, 1861.5, 232.8], [-0.09601, 0.07053, 0.89624, 0.42727], [-486.2, -257.1, -0.8], true),
    (0.3052, [157.9, -230.0, 65.0], [-1328.2, 1861.6, 227.3], [-0.12002, 0.08836, 0.89258, 0.42555], [-486.0, -257.4, -0.7], true),
    (0.3136, [147.7, -215.5, 66.5], [-1247.4, 1762.6, 199.7], [-0.14075, 0.11749, 0.88284, 0.43241], [-469.9, -172.4, -92.3], true),
    (0.3261, [135.4, -197.6, 67.6], [-1026.7, 1492.0, 131.1], [-0.15693, 0.17902, 0.85516, 0.46046], [-468.9, 2.7, -282.8], true),
    (0.3345, [126.8, -185.2, 68.6], [-1026.5, 1491.7, 125.9], [-0.16955, 0.20186, 0.84461, 0.46598], [-503.9, -55.2, -209.7], true),
    (0.3428, [118.3, -172.8, 69.6], [-1026.2, 1491.3, 120.8], [-0.18508, 0.22411, 0.83416, 0.46872], [-520.8, -94.0, -146.9], true),
    (0.3572, [103.5, -151.4, 71.3], [-1025.7, 1490.6, 111.9], [-0.21597, 0.26092, 0.81628, 0.46793], [-529.8, -130.0, -67.0], true),
    (0.4074, [94.6, -115.0, 81.1], [14.1, 512.9, 167.6], [-0.38034, 0.32012, 0.78098, 0.37806], [-471.6, -253.0, 125.8], true),
    (0.4534, [98.6, -97.0, 81.4], [170.4, 245.0, -43.9], [-0.48171, 0.32134, 0.75453, 0.30883], [107.1, -46.6, 289.9], true),
    (0.5035, [110.2, -89.7, 80.9], [251.2, 115.3, 16.3], [-0.55393, 0.24751, 0.76016, 0.23251], [-56.1, -264.8, 478.8], true),
    (0.5537, [125.4, -86.4, 82.2], [344.2, 41.2, 23.3], [0.65629, -0.18737, -0.71451, -0.15376], [-144.8, -403.8, 344.2], true),
    (0.6039, [143.6, -84.8, 84.8], [383.7, 21.6, 73.6], [-0.75344, 0.12731, 0.63597, 0.10802], [-8.1, -524.5, 164.0], true),
    (0.6541, [163.8, -84.6, 90.1], [415.1, -1.4, 81.0], [0.84574, -0.12636, -0.51295, -0.07512], [-157.2, -525.6, -39.5], true),
    (0.7042, [184.5, -84.7, 93.1], [414.2, -1.2, 49.2], [-0.92113, 0.15289, 0.35064, 0.07206], [-115.1, -531.9, -79.9], true),
    (0.7544, [205.2, -84.8, 94.7], [411.6, -0.3, 18.5], [-0.96570, 0.17515, 0.17677, 0.07416], [-106.4, -533.3, -82.6], true),
    (0.8046, [225.7, -84.7, 94.8], [408.5, 0.8, -9.9], [-0.97861, 0.19153, -0.00293, 0.07505], [-105.0, -533.5, -82.4], true),
    (0.8547, [246.0, -84.7, 94.1], [405.5, 2.1, -15.3], [-0.95951, 0.20157, -0.18248, 0.07360], [-104.9, -533.6, -82.3], true),
    (0.9049, [266.2, -84.5, 93.3], [402.8, 3.5, -16.2], [-0.90901, 0.20497, -0.35610, 0.06983], [-104.8, -533.6, -82.3], true),
    (0.9509, [284.6, -84.3, 91.9], [401.0, 4.8, -42.4], [-0.85596, 0.20373, -0.47075, 0.06497], [-97.8, -475.7, -78.6], false),
    (1.0011, [304.6, -84.0, 88.8], [399.7, 6.1, -77.6], [-0.79700, 0.20077, -0.56666, 0.05820], [-87.3, -408.3, -73.8], false),
    (1.0512, [324.6, -83.7, 83.9], [399.4, 6.3, -110.8], [-0.73793, 0.19698, -0.64351, 0.05048], [-76.6, -350.9, -68.8], false),
    (1.1014, [344.6, -83.5, 77.5], [399.5, 5.2, -140.2], [-0.68130, 0.19294, -0.70484, 0.04258], [-66.3, -301.8, -63.6], false),
    (1.1516, [364.5, -83.2, 69.6], [399.0, 4.1, -169.5], [-0.62851, 0.18911, -0.75366, 0.03482], [-56.9, -259.9, -58.1], false),
    (1.2018, [384.3, -83.0, 61.0], [373.8, 4.7, -117.7], [-0.58098, 0.18312, -0.79270, 0.02358], [-151.0, -195.4, -90.0], false),
    (1.2519, [401.7, -82.7, 58.3], [348.0, 5.5, -66.9], [-0.52663, 0.13677, -0.83874, -0.02154], [-275.6, -254.2, -70.3], false),
    (1.3021, [419.1, -82.5, 54.1], [346.4, 5.3, -96.5], [0.47219, -0.09315, 0.87437, 0.06199], [-242.4, -217.2, -71.1], false),
    (1.3523, [436.3, -82.2, 48.4], [344.5, 5.5, -126.4], [0.42224, -0.05529, 0.89934, 0.09923], [-212.7, -186.5, -70.7], false),
    (1.3983, [451.3, -81.8, 41.8], [299.4, 10.9, -154.4], [0.38099, -0.02791, 0.91463, 0.13233], [-158.7, -182.8, -115.4], false),
    (1.4442, [462.7, -81.5, 35.1], [213.2, 4.6, -128.0], [0.32010, -0.03640, 0.92908, 0.18171], [-47.0, -335.1, -270.6], false),
    (1.4944, [470.7, -81.0, 29.9], [123.4, 17.9, -95.4], [0.21692, -0.06401, 0.94012, 0.25499], [-139.3, -416.5, -317.0], false),
    (1.5446, [474.6, -78.9, 24.6], [48.3, 62.6, -120.6], [0.10453, -0.05032, 0.93761, 0.32775], [-267.8, -368.7, -287.8], false),
];

#[test]
fn rejects_captured_live_bot_wall_and_collision_front_flips() {
    for (label, frames) in [
        ("soak-2 Raja wall-collision front flip", HF_RAJA_SOAK2),
        (
            "final-2 Hollywood 50/50 collision front flip",
            HF_HOLLYWOOD_FINAL2,
        ),
        (
            "final-2 Junker 50/50 collision front flip",
            HF_JUNKER_FINAL2,
        ),
    ] {
        let events = run_captured_live_frames(frames);
        assert!(
            events.is_empty(),
            "{label} should not be credited as a half-flip, got {events:#?}"
        );
    }
}

#[test]
fn rejects_uncancelled_front_flip_caught_upside_down_mid_flip() {
    let mut calculator = HalfFlipCalculator::new();
    // Forward dodge pitching nose down through 180 deg (upside down) at 0.65s.
    let steps = [
        (0, 1.00_f32, 0.0_f32, false),
        (1, 1.05, 0.0, true),
        (7, 1.35, std::f32::consts::FRAC_PI_2, true),
        (14, 1.70, std::f32::consts::PI, true),
        (20, 2.00, 1.5 * std::f32::consts::PI, false),
        (25, 2.25, std::f32::consts::TAU, false),
    ];
    for (fnum, t, pitch, dodge_active) in steps {
        let rot = glam::Quat::from_rotation_y(pitch);
        let sample = PlayerSample {
            player_id: boxcars::RemoteId::Steam(1),
            is_team_0: true,
            hitbox: default_car_hitbox(),
            rigid_body: Some(boxcars::RigidBody {
                sleeping: false,
                location: glam_to_vec(&glam::Vec3::new(0.0, 0.0, 75.0)),
                rotation: boxcars::Quaternion {
                    x: rot.x,
                    y: rot.y,
                    z: rot.z,
                    w: rot.w,
                },
                linear_velocity: Some(glam_to_vec(&glam::Vec3::new(1500.0, 0.0, 0.0))),
                angular_velocity: Some(glam_to_vec(&glam::Vec3::new(0.0, 550.0, 0.0))),
            }),
            boost_amount: None,
            last_boost_amount: None,
            boost_active: false,
            dodge_active,
            dodge_torque: Some(glam::Vec3::new(0.0, 2.24, 0.0)),
            powerslide_active: false,
            match_goals: None,
            match_assists: None,
            match_saves: None,
            match_shots: None,
            match_score: None,
        };
        calculator
            .update(
                &frame(fnum, t),
                &players(sample),
                &LivePlayState::active_play(),
            )
            .unwrap();
    }
    assert!(
        calculator.events().is_empty(),
        "uncancelled front flip must not be credited as a half-flip, got {:#?}",
        calculator.events()
    );
}

#[test]
fn rejects_dodge_started_upside_down() {
    let mut calculator = HalfFlipCalculator::new();
    // Car already inverted (roll = PI) when dodge begins, then flips upright.
    let start_rot = glam::Quat::from_rotation_x(std::f32::consts::PI);
    let mid_rot = glam::Quat::from_rotation_y(-std::f32::consts::FRAC_PI_2);
    let end_rot = glam::Quat::from_rotation_z(std::f32::consts::PI);
    for (fnum, t, rot, dodge_active) in [
        (1, 1.00_f32, start_rot, true),
        (8, 1.35, mid_rot, true),
        (15, 1.70, end_rot, true),
    ] {
        let sample = PlayerSample {
            player_id: boxcars::RemoteId::Steam(1),
            is_team_0: true,
            hitbox: default_car_hitbox(),
            rigid_body: Some(boxcars::RigidBody {
                sleeping: false,
                location: glam_to_vec(&glam::Vec3::new(0.0, 0.0, 150.0)),
                rotation: boxcars::Quaternion {
                    x: rot.x,
                    y: rot.y,
                    z: rot.z,
                    w: rot.w,
                },
                linear_velocity: Some(glam_to_vec(&glam::Vec3::new(-1000.0, 0.0, -300.0))),
                angular_velocity: Some(glam_to_vec(&glam::Vec3::ZERO)),
            }),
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
        };
        calculator
            .update(
                &frame(fnum, t),
                &players(sample),
                &LivePlayState::active_play(),
            )
            .unwrap();
    }
    assert!(
        calculator.events().is_empty(),
        "upside-down dodge recovery must not be credited as a half-flip, got {:#?}",
        calculator.events()
    );
}

#[test]
fn counts_half_flip_during_kickoff_waiting_for_touch() {
    let player_id = boxcars::RemoteId::Steam(1);
    let mut calculator = HalfFlipCalculator::new();
    let kickoff_waiting = LivePlayState::new(GameplayPhase::KickoffWaitingForTouch);

    calculator
        .update(
            &frame(1, 1.00),
            &players(player(1, glam::Vec3::new(-600.0, 0.0, 0.0), 0.0, 0.0, true)),
            &kickoff_waiting,
        )
        .unwrap();
    calculator
        .update(
            &frame(8, 1.35),
            &players(player(
                1,
                glam::Vec3::new(-900.0, 0.0, 0.0),
                0.0,
                std::f32::consts::FRAC_PI_2,
                true,
            )),
            &kickoff_waiting,
        )
        .unwrap();
    calculator
        .update(
            &frame(15, 1.70),
            &players(player(
                1,
                glam::Vec3::new(-1300.0, 0.0, 0.0),
                std::f32::consts::PI,
                0.0,
                false,
            )),
            &kickoff_waiting,
        )
        .unwrap();

    let stats = calculator.player_stats().get(&player_id).unwrap();
    assert_eq!(stats.count, 1);
    assert_eq!(calculator.events().len(), 1);
    assert_eq!(calculator.events()[0].frame, 15);
}

#[test]
fn counts_half_flip_spanning_kickoff_waiting_into_active_play() {
    let mut calculator = HalfFlipCalculator::new();
    let kickoff_waiting = LivePlayState::new(GameplayPhase::KickoffWaitingForTouch);

    calculator
        .update(
            &frame(1, 1.00),
            &players(player(1, glam::Vec3::new(-600.0, 0.0, 0.0), 0.0, 0.0, true)),
            &kickoff_waiting,
        )
        .unwrap();
    calculator
        .update(
            &frame(8, 1.35),
            &players(player(
                1,
                glam::Vec3::new(-900.0, 0.0, 0.0),
                0.0,
                std::f32::consts::FRAC_PI_2,
                true,
            )),
            &kickoff_waiting,
        )
        .unwrap();
    calculator
        .update(
            &frame(15, 1.70),
            &players(player(
                1,
                glam::Vec3::new(-1300.0, 0.0, 0.0),
                std::f32::consts::PI,
                0.0,
                false,
            )),
            &LivePlayState::active_play(),
        )
        .unwrap();

    assert_eq!(calculator.events().len(), 1);
    assert_eq!(calculator.events()[0].frame, 15);
}

#[test]
fn clears_candidates_during_kickoff_countdown() {
    let mut calculator = HalfFlipCalculator::new();
    let countdown = LivePlayState::new(GameplayPhase::KickoffCountdown);

    calculator
        .update(
            &frame(1, 1.00),
            &players(player(1, glam::Vec3::new(-600.0, 0.0, 0.0), 0.0, 0.0, true)),
            &countdown,
        )
        .unwrap();
    calculator
        .update(
            &frame(8, 1.35),
            &players(player(
                1,
                glam::Vec3::new(-900.0, 0.0, 0.0),
                0.0,
                std::f32::consts::FRAC_PI_2,
                true,
            )),
            &countdown,
        )
        .unwrap();
    calculator
        .update(
            &frame(15, 1.70),
            &players(player(
                1,
                glam::Vec3::new(-1300.0, 0.0, 0.0),
                std::f32::consts::PI,
                0.0,
                false,
            )),
            &countdown,
        )
        .unwrap();

    assert!(calculator.events().is_empty());
}
