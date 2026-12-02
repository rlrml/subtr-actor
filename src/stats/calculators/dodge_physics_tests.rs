use super::*;

#[test]
fn uncancelled_dodge_infers_zero_pitch_cancel() {
    let torque = glam::Vec3::new(1.84, 1.56, 0.0);
    let mut w = glam::Vec3::ZERO;
    for _ in 0..10 {
        let next = step_dodge_angular_velocity(w, torque, 0.0, 1.0 / 30.0);
        let c_hat = infer_pitch_cancel(w, next, torque, 1.0 / 30.0);
        assert!(
            c_hat < 0.05,
            "uncancelled step should infer ~0 cancel, got {c_hat}"
        );
        w = next;
    }
}

#[test]
fn full_pitch_cancel_infers_near_one_and_drives_pitch_to_zero() {
    let torque = glam::Vec3::new(1.50, 1.83, 0.0);
    // Start saturated in the uncancelled diagonal direction, then engage full cancel.
    let mut w = step_dodge_angular_velocity(glam::Vec3::ZERO, torque, 0.0, 0.06);
    assert!(w.y > 3.0);

    for _ in 0..10 {
        let next = step_dodge_angular_velocity(w, torque, 1.0, 1.0 / 30.0);
        let c_hat = infer_pitch_cancel(w, next, torque, 1.0 / 30.0);
        assert!(
            c_hat > 0.95,
            "full cancel step should infer ~1.0 cancel, got {c_hat}"
        );
        w = next;
    }

    assert!(
        w.y.abs() < 0.05,
        "sustained full cancel should crush pitch rate to ~0, got {}",
        w.y
    );
    assert!(
        (w.x - 5.5).abs() < 0.05,
        "un-cancellable roll should saturate at 5.5 rad/s, got {}",
        w.x
    );
}

#[test]
fn partial_pitch_cancel_recovers_analog_stick_fraction() {
    let torque = glam::Vec3::new(1.70, 1.70, 0.0);
    let w_start = step_dodge_angular_velocity(glam::Vec3::ZERO, torque, 0.0, 0.06);
    for expected in [0.25_f32, 0.50, 0.75] {
        let w_next = step_dodge_angular_velocity(w_start, torque, expected, 1.0 / 30.0);
        let inferred = infer_pitch_cancel(w_start, w_next, torque, 1.0 / 30.0);
        assert!(
            (inferred - expected).abs() < 0.02,
            "expected cancel {expected}, inferred {inferred}"
        );
    }
}

#[test]
fn body_angular_velocity_auto_scales_replay_and_falls_back_to_quaternion_log() {
    let q0 = glam::Quat::IDENTITY;
    let dt = 0.05_f32;
    let roll_rate_rad = 4.0_f32;
    let q1 = glam::Quat::from_axis_angle(glam::Vec3::X, roll_rate_rad * dt);

    // Replay centi-rad/s scaling
    let replay_raw = boxcars::Vector3f {
        x: 400.0,
        y: 0.0,
        z: 0.0,
    };
    let w_replay = body_angular_velocity_rad(Some(q0), q1, Some(&replay_raw), dt);
    assert!((w_replay.x - 4.0).abs() < 1e-3);

    // Live rad/s scaling
    let live_raw = boxcars::Vector3f {
        x: 4.0,
        y: 0.0,
        z: 0.0,
    };
    let w_live = body_angular_velocity_rad(Some(q0), q1, Some(&live_raw), dt);
    assert!((w_live.x - 4.0).abs() < 1e-3);

    // Zero/missing angular velocity falls back to exact quaternion log
    let w_quat = body_angular_velocity_rad(Some(q0), q1, None, dt);
    assert!((w_quat.x - roll_rate_rad).abs() < 1e-3);
}

fn simulate_tracker(
    torque: glam::Vec3,
    replicate_torque: bool,
    ground_launch: bool,
    early_landing_at: Option<f32>,
    cancel_at: impl Fn(f32) -> f32,
) -> DodgePhysics {
    let dt = 1.0 / 30.0;
    let start_pos = if ground_launch {
        glam::Vec3::new(0.0, 0.0, 70.0)
    } else {
        glam::Vec3::new(0.0, 0.0, 450.0)
    };
    let velocity = glam::Vec3::new(1500.0, 0.0, 0.0);
    let mut q = glam::Quat::IDENTITY;
    let mut w_body = step_dodge_angular_velocity(glam::Vec3::ZERO, torque, 0.0, dt);
    let raw_w0 = glam_to_vec(&((q * w_body) * 100.0));
    let frame0 = FrameInfo {
        frame_number: 0,
        time: 0.0,
        dt,
        seconds_remaining: None,
    };
    let mut tracker = DodgePhysicsTracker::new(
        &frame0,
        start_pos,
        velocity,
        q,
        Some(&raw_w0),
        replicate_torque.then_some(torque),
        ground_launch,
        ground_launch.then_some(0.08),
        0.0,
    );

    for step_idx in 1..=19 {
        let elapsed = (step_idx as f32) * dt;
        if elapsed <= DODGE_PHYSICS_WINDOW_SECONDS {
            let (next_q, next_w) = step_dodge_state(q, w_body, torque, cancel_at(elapsed), dt);
            q = next_q;
            w_body = next_w;
        }
        let pos = if early_landing_at.is_some_and(|land| elapsed >= land) {
            glam::Vec3::new(0.0, 0.0, 17.0)
        } else {
            start_pos
        };
        let sample = PlayerSample {
            player_id: boxcars::RemoteId::Steam(1),
            is_team_0: true,
            hitbox: default_car_hitbox(),
            rigid_body: Some(boxcars::RigidBody {
                sleeping: false,
                location: glam_to_vec(&pos),
                rotation: boxcars::Quaternion {
                    x: q.x,
                    y: q.y,
                    z: q.z,
                    w: q.w,
                },
                linear_velocity: Some(glam_to_vec(&velocity)),
                angular_velocity: Some(glam_to_vec(&((q * w_body) * 100.0))),
            }),
            boost_amount: None,
            last_boost_amount: None,
            boost_active: false,
            dodge_active: elapsed <= 0.65,
            dodge_torque: replicate_torque.then_some(torque),
            powerslide_active: false,
            match_goals: None,
            match_assists: None,
            match_saves: None,
            match_shots: None,
            match_score: None,
        };
        let frame = FrameInfo {
            frame_number: step_idx,
            time: elapsed,
            dt,
            seconds_remaining: None,
        };
        tracker.update(&frame, &sample);
    }

    tracker.finish(None)
}

#[test]
fn two_sided_twin_prefers_cancelled_twin_for_speed_flip_and_uncancelled_for_diagonal() {
    let torque = glam::Vec3::new(1.50, 1.83, 0.0);
    let cancelled = simulate_tracker(
        torque,
        true,
        true,
        None,
        |t| if t >= 0.08 { 1.0 } else { 0.0 },
    );
    assert!(
        cancelled.twin_cancel_preference > 0.65,
        "cancelled speed flip should strongly prefer cancelled twin, got {cancelled:#?}"
    );
    assert!(cancelled.cancelled_twin_forward_error_degrees < 10.0);
    assert!(cancelled.uncancelled_twin_forward_error_degrees > 35.0);
    assert_eq!(cancelled.mechanic_kind, DodgeMechanicKind::SpeedFlip);

    let uncancelled = simulate_tracker(torque, true, true, None, |_| 0.0);
    assert!(
        uncancelled.twin_cancel_preference < -0.5,
        "uncancelled diagonal flip should prefer uncancelled twin, got {uncancelled:#?}"
    );
    assert_eq!(uncancelled.mechanic_kind, DodgeMechanicKind::DiagonalFlip);
}

#[test]
fn model_free_angular_axis_convergence_separates_speed_flips_from_confounders() {
    let speed_flip = simulate_tracker(glam::Vec3::new(1.50, 1.83, 0.0), false, true, None, |t| {
        if t >= 0.08 { 1.0 } else { 0.0 }
    });
    assert!(speed_flip.onset_pitch_axis_angle_degrees > 40.0);
    assert!(speed_flip.mid_pitch_axis_angle_degrees < 5.0);
    assert!(speed_flip.roll_axis_convergence_degrees > 35.0);
    assert_eq!(speed_flip.mechanic_kind, DodgeMechanicKind::SpeedFlip);

    let uncancelled_diag =
        simulate_tracker(glam::Vec3::new(2.26, 1.10, 0.0), false, true, None, |_| 0.0);
    assert!(
        uncancelled_diag.roll_axis_convergence_degrees.abs() < 5.0,
        "uncancelled diagonal flip should not converge to pure roll: {uncancelled_diag:#?}"
    );
    assert_ne!(uncancelled_diag.mechanic_kind, DodgeMechanicKind::SpeedFlip);

    let pure_side = simulate_tracker(glam::Vec3::new(2.60, 0.0, 0.0), false, true, None, |_| 0.0);
    assert!(pure_side.onset_pitch_axis_angle_degrees.abs() < 5.0);
    assert!(pure_side.roll_axis_convergence_degrees.abs() < 5.0);
    assert_ne!(pure_side.mechanic_kind, DodgeMechanicKind::SpeedFlip);
}

#[test]
fn unified_dodge_mechanic_taxonomy_classifies_common_dodges() {
    let wavedash = simulate_tracker(
        glam::Vec3::new(1.50, 1.83, 0.0),
        true,
        true,
        Some(0.10),
        |t| if t >= 0.08 { 1.0 } else { 0.0 },
    );
    assert_eq!(wavedash.mechanic_kind, DodgeMechanicKind::Wavedash);

    let aerial_cancel =
        simulate_tracker(glam::Vec3::new(1.50, 1.83, 0.0), true, false, None, |t| {
            if t >= 0.08 { 1.0 } else { 0.0 }
        });
    assert_eq!(
        aerial_cancel.mechanic_kind,
        DodgeMechanicKind::AerialFlipCancel
    );

    let front_flip = simulate_tracker(glam::Vec3::new(0.0, 2.24, 0.0), true, true, None, |_| 0.0);
    assert_eq!(front_flip.mechanic_kind, DodgeMechanicKind::FrontFlip);

    let back_flip = simulate_tracker(glam::Vec3::new(0.0, -2.24, 0.0), true, true, None, |_| 0.0);
    assert_eq!(back_flip.mechanic_kind, DodgeMechanicKind::BackFlip);

    let side_flip = simulate_tracker(glam::Vec3::new(2.60, 0.0, 0.0), true, true, None, |_| 0.0);
    assert_eq!(side_flip.mechanic_kind, DodgeMechanicKind::SideFlip);

    let stall = simulate_tracker(glam::Vec3::ZERO, true, false, None, |_| 0.0);
    assert_eq!(stall.mechanic_kind, DodgeMechanicKind::Stall);
}

#[test]
fn stick_angle_off_forward_normalizes_rocket_league_torque_ellipse() {
    // 45-degree stick input produces (2.60 * cos45, 2.24 * sin45) ≈ (1.84, 1.58).
    let diag_45 = glam::Vec3::new(2.60 * 0.707_106_77, 2.24 * 0.707_106_77, 0.0);
    assert!((dodge_stick_angle_off_forward_degrees(diag_45) - 45.0).abs() < 0.1);

    // 30-degree off-forward controller speedflip stick input.
    let diag_30 = glam::Vec3::new(2.60 * 0.5, 2.24 * 0.866_025_4, 0.0);
    assert!((dodge_stick_angle_off_forward_degrees(diag_30) - 30.0).abs() < 0.1);

    // Pure front flip, pure side flip, and pure backflip.
    assert!(dodge_stick_angle_off_forward_degrees(glam::Vec3::new(0.0, 2.24, 0.0)).abs() < 0.1);
    assert!(
        (dodge_stick_angle_off_forward_degrees(glam::Vec3::new(2.60, 0.0, 0.0)) - 90.0).abs() < 0.1
    );
    assert!(
        (dodge_stick_angle_off_forward_degrees(glam::Vec3::new(0.0, -2.24, 0.0)) - 180.0).abs()
            < 0.1
    );
}

#[test]
fn subframe_cancel_onset_recovers_fast_early_cancel_latency() {
    let fast = simulate_tracker(glam::Vec3::new(1.50, 1.83, 0.0), true, true, None, |t| {
        if t >= 0.03 { 1.0 } else { 0.0 }
    });
    let slow = simulate_tracker(glam::Vec3::new(1.50, 1.83, 0.0), true, true, None, |t| {
        if t >= 0.16 { 1.0 } else { 0.0 }
    });
    let fast_ms = fast.subframe_cancel_onset_seconds.expect("fast onset") * 1000.0;
    let slow_ms = slow.subframe_cancel_onset_seconds.expect("slow onset") * 1000.0;
    assert!(
        fast_ms < 60.0,
        "fast cancel should register under 60ms, got {fast_ms:.1}ms"
    );
    assert!(
        slow_ms > 120.0,
        "late cancel should register over 120ms, got {slow_ms:.1}ms"
    );
}
