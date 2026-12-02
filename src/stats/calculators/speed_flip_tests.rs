use super::*;

fn quat_to_boxcars(q: glam::Quat) -> boxcars::Quaternion {
    boxcars::Quaternion {
        x: q.x,
        y: q.y,
        z: q.z,
        w: q.w,
    }
}

fn quat_from_axis_angle(axis: glam::Vec3, degrees: f32) -> boxcars::Quaternion {
    quat_to_boxcars(glam::Quat::from_axis_angle(
        axis.normalize(),
        degrees.to_radians(),
    ))
}

fn rigid_body_with_ang_vel(
    position: glam::Vec3,
    velocity: glam::Vec3,
    rotation: boxcars::Quaternion,
    angular_velocity: glam::Vec3,
) -> boxcars::RigidBody {
    boxcars::RigidBody {
        sleeping: false,
        location: glam_to_vec(&position),
        rotation,
        linear_velocity: Some(glam_to_vec(&velocity)),
        angular_velocity: Some(glam_to_vec(&angular_velocity)),
    }
}

fn player_with_ang_vel(
    position: glam::Vec3,
    velocity: glam::Vec3,
    rotation: boxcars::Quaternion,
    angular_velocity: glam::Vec3,
    dodge_active: bool,
    dodge_torque: Option<glam::Vec3>,
) -> PlayerSample {
    PlayerSample {
        player_id: boxcars::RemoteId::Steam(1),
        is_team_0: true,
        hitbox: default_car_hitbox(),
        rigid_body: Some(rigid_body_with_ang_vel(
            position,
            velocity,
            rotation,
            angular_velocity,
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

fn player(
    position: glam::Vec3,
    velocity: glam::Vec3,
    rotation: boxcars::Quaternion,
    dodge_active: bool,
) -> PlayerSample {
    player_with_ang_vel(
        position,
        velocity,
        rotation,
        glam::Vec3::ZERO,
        dodge_active,
        None,
    )
}

fn frame(frame_number: usize, time: f32, dt: f32) -> FrameInfo {
    FrameInfo {
        frame_number,
        time,
        dt,
        seconds_remaining: None,
    }
}

fn live() -> LivePlayState {
    LivePlayState::active_play()
}

struct Pipeline {
    dodges: FlipImpulseCalculator,
    speed_flips: SpeedFlipCalculator,
}

impl Pipeline {
    fn new() -> Self {
        Self {
            dodges: FlipImpulseCalculator::new(),
            speed_flips: SpeedFlipCalculator::new(),
        }
    }

    fn step(&mut self, frame_number: usize, time: f32, dt: f32, sample: PlayerSample) {
        let info = frame(frame_number, time, dt);
        let players = PlayerFrameState {
            players: vec![sample],
        };
        let state = live();
        self.dodges.update_parts(&info, &players, &state).unwrap();
        self.speed_flips
            .update_from_dodges(
                &info,
                &GameplayState::default(),
                &players,
                &state,
                self.dodges.new_events(),
            )
            .unwrap();
    }

    fn events(&self) -> &[SpeedFlipEvent] {
        self.speed_flips.events()
    }
}

const GROUND_Z: f32 = 17.0;
const FAST: f32 = 2000.0;

fn rotation_from_forward_up(forward: glam::Vec3, up: glam::Vec3) -> boxcars::Quaternion {
    let f = forward.normalize();
    let u = up.normalize();
    let right = u.cross(f).normalize();
    let up = f.cross(right).normalize();
    let mat = glam::Mat3::from_cols(f, right, up);
    quat_to_boxcars(glam::Quat::from_mat3(&mat))
}

/// Drive a player forward on the ground, jump-dodge into the air, play a
/// maneuver described by `forward` / `up` orientations over 0.05s steps, then
/// land back on the ground.
fn run_maneuver_with_torque(
    orientations: &[(glam::Vec3, glam::Vec3)],
    velocity: glam::Vec3,
    dodge_torque: Option<glam::Vec3>,
) -> Vec<SpeedFlipEvent> {
    let mut pipeline = Pipeline::new();
    let identity = quat_from_axis_angle(glam::Vec3::Z, 0.0);
    let ground = glam::Vec3::new(0.0, 0.0, GROUND_Z);
    let air = glam::Vec3::new(0.0, 0.0, 80.0);

    pipeline.step(0, 0.0, 0.05, player(ground, velocity, identity, false));
    pipeline.step(1, 0.05, 0.05, player(ground, velocity, identity, false));

    let mut dodge_sample = player(air, velocity, identity, true);
    dodge_sample.dodge_torque = dodge_torque;
    pipeline.step(2, 0.10, 0.05, dodge_sample);

    let mut t = 0.15;
    let mut n = 3;
    for (forward, up) in orientations {
        let rotation = rotation_from_forward_up(*forward, *up);
        let dodge_active = t - 0.10 <= 0.65;
        pipeline.step(n, t, 0.05, player(air, velocity, rotation, dodge_active));
        t += 0.05;
        n += 1;
    }

    // Ensure the 0.62s dodge physics window closes before landing.
    while t - 0.10 < 0.70 {
        pipeline.step(n, t, 0.05, player(air, velocity, identity, false));
        t += 0.05;
        n += 1;
    }
    pipeline.step(n, t, 0.05, player(ground, velocity, identity, false));
    pipeline.events().to_vec()
}

fn run_maneuver(
    orientations: &[(glam::Vec3, glam::Vec3)],
    velocity: glam::Vec3,
) -> Vec<SpeedFlipEvent> {
    run_maneuver_with_torque(orientations, velocity, None)
}

/// Simulate a physically accurate 30 Hz dodge using Rocket League's 120 Hz
/// dodge-torque physics with a caller-supplied `cancel_at(elapsed)` curve.
fn run_simulated_dodge_with_torque_visibility(
    torque: glam::Vec3,
    velocity: glam::Vec3,
    replicate_torque: bool,
    cancel_at: impl Fn(f32) -> f32,
) -> (Vec<DodgeEvent>, Vec<SpeedFlipEvent>) {
    let mut pipeline = Pipeline::new();
    let dt = 1.0 / 30.0;
    let ground = glam::Vec3::new(0.0, 0.0, GROUND_Z);
    let air = glam::Vec3::new(0.0, 0.0, 70.0);

    // Grounded warm-up frames.
    pipeline.step(
        0,
        0.0,
        dt,
        player(
            ground,
            velocity,
            quat_to_boxcars(glam::Quat::IDENTITY),
            false,
        ),
    );
    pipeline.step(
        1,
        dt,
        dt,
        player(
            ground,
            velocity,
            quat_to_boxcars(glam::Quat::IDENTITY),
            false,
        ),
    );

    let t0 = 2.0 * dt;
    let mut q = glam::Quat::IDENTITY;
    let mut w_body = step_dodge_angular_velocity(glam::Vec3::ZERO, torque, 0.0, dt);
    pipeline.step(
        2,
        t0,
        dt,
        player_with_ang_vel(
            air,
            velocity,
            quat_to_boxcars(q),
            (q * w_body) * 100.0,
            true,
            replicate_torque.then_some(torque),
        ),
    );

    for step_idx in 1..=25 {
        let elapsed = (step_idx as f32) * dt;
        let t = t0 + elapsed;
        let dodge_active = elapsed <= 0.65;
        if dodge_active {
            let cancel = cancel_at(elapsed);
            let (next_q, next_w) = step_dodge_state(q, w_body, torque, cancel, dt);
            q = next_q;
            w_body = next_w;
        }
        pipeline.step(
            2 + step_idx,
            t,
            dt,
            player_with_ang_vel(
                air,
                velocity,
                quat_to_boxcars(q),
                (q * w_body) * 100.0,
                dodge_active,
                replicate_torque.then_some(torque),
            ),
        );
    }

    (
        pipeline.dodges.events().to_vec(),
        pipeline.events().to_vec(),
    )
}

fn run_simulated_dodge(
    torque: glam::Vec3,
    velocity: glam::Vec3,
    cancel_at: impl Fn(f32) -> f32,
) -> Vec<SpeedFlipEvent> {
    run_simulated_dodge_with_torque_visibility(torque, velocity, true, cancel_at).1
}

#[test]
fn model_free_fallback_accepts_speed_flip_and_rejects_side_and_uncancelled_flips() {
    // Model-free path (no replicated dodge_torque, e.g. BakkesMod live path):
    // detects diagonal-to-pure-roll angular-axis convergence.
    let (dodges, events) = run_simulated_dodge_with_torque_visibility(
        glam::Vec3::new(1.50, 1.83, 0.0),
        glam::Vec3::new(FAST, 0.0, 0.0),
        false,
        |elapsed| if elapsed >= 0.08 { 1.0 } else { 0.0 },
    );
    assert_eq!(events.len(), 1, "expected one speed flip, got {events:#?}");
    assert_eq!(
        dodges[0]
            .dodge_physics
            .as_ref()
            .expect("dodge_physics")
            .mechanic_kind,
        DodgeMechanicKind::SpeedFlip
    );

    // Pure side flip (zero onset pitch) must be rejected without dodge_torque.
    let (_, side_events) = run_simulated_dodge_with_torque_visibility(
        glam::Vec3::new(2.60, 0.0, 0.0),
        glam::Vec3::new(FAST, 0.0, 0.0),
        false,
        |_| 0.0,
    );
    assert!(
        side_events.is_empty(),
        "pure side flip should be rejected in model-free mode, got {side_events:#?}"
    );

    // Uncancelled 25-degree diagonal flip must also be rejected without dodge_torque.
    let (_, diag_events) = run_simulated_dodge_with_torque_visibility(
        glam::Vec3::new(2.26, 1.10, 0.0),
        glam::Vec3::new(FAST, 0.0, 0.0),
        false,
        |_| 0.0,
    );
    assert!(
        diag_events.is_empty(),
        "uncancelled diagonal flip should be rejected in model-free mode, got {diag_events:#?}"
    );
}

#[test]
fn replicated_dodge_torque_requires_a_forward_diagonal_input() {
    let diagonal = run_simulated_dodge(
        glam::Vec3::new(1.50, 1.83, 0.0),
        glam::Vec3::new(FAST, 0.0, 0.0),
        |elapsed| if elapsed >= 0.08 { 1.0 } else { 0.0 },
    );
    assert_eq!(diagonal.len(), 1, "expected speed flip, got {diagonal:#?}");
    assert_eq!(diagonal[0].dodge_side_component, 1.50);

    for torque in [
        glam::Vec3::new(0.0, 2.24, 0.0),
        glam::Vec3::new(2.60, 0.0, 0.0),
        glam::Vec3::new(1.84, -1.84, 0.0),
    ] {
        let events = run_simulated_dodge(torque, glam::Vec3::new(FAST, 0.0, 0.0), |elapsed| {
            if elapsed >= 0.08 { 1.0 } else { 0.0 }
        });
        assert!(
            events.is_empty(),
            "non-forward-diagonal torque should be rejected: {torque:?}"
        );
    }
}

#[test]
fn rejects_uncancelled_diagonal_flip_even_with_small_nose_sweep() {
    // An uncancelled 25-degree diagonal flip naturally sweeps the nose by only
    // 2 * 25 = 50 degrees (well below a naive 70-degree nose-sweep gate), yet
    // has zero pitch cancel and matches the uncancelled rigid-body twin.
    let events = run_simulated_dodge(
        glam::Vec3::new(2.26, 1.10, 0.0),
        glam::Vec3::new(FAST, 0.0, 0.0),
        |_| 0.0,
    );
    assert!(
        events.is_empty(),
        "uncancelled diagonal flip should be rejected, got {events:#?}"
    );
}

#[test]
fn rejects_early_released_cancel_that_uncancels_mid_flip() {
    // Player cancels for ~0.22s and then releases before the dodge torque ends,
    // letting pitch rotation snap back on — an aborted cancel, not a clean
    // speed flip.
    let events = run_simulated_dodge(
        glam::Vec3::new(1.87, 1.56, 0.0),
        glam::Vec3::new(FAST, 0.0, 0.0),
        |elapsed| {
            if (0.08..=0.30).contains(&elapsed) {
                1.0
            } else {
                0.0
            }
        },
    );
    assert!(
        events.is_empty(),
        "early-released cancel should be rejected, got {events:#?}"
    );
}

#[test]
fn accepts_low_speed_boostless_speed_flip_with_clean_rotation() {
    // Detection focuses on the rotational physics rather than requiring high
    // speed or boost gain (e.g. a boostless pro speed flip from low speed).
    let events = run_simulated_dodge(
        glam::Vec3::new(1.33, 1.92, 0.0),
        glam::Vec3::new(700.0, 0.0, 0.0),
        |elapsed| if elapsed >= 0.08 { 1.0 } else { 0.0 },
    );
    assert_eq!(
        events.len(),
        1,
        "low-speed clean speed flip rotation should be accepted, got {events:#?}"
    );
    assert!(events[0].confidence > 0.75);
}

#[test]
fn opening_kickoff_window_stays_open_until_the_first_ball_hit() {
    let mut calculator = SpeedFlipCalculator::default();

    assert!(calculator.update_kickoff_window(&GameplayState {
        kickoff_countdown_time: Some(3),
        ..Default::default()
    }));
    assert!(calculator.update_kickoff_window(&GameplayState::default()));
    assert!(!calculator.update_kickoff_window(&GameplayState {
        ball_has_been_hit: Some(true),
        ..Default::default()
    }));
}

#[test]
fn rejects_front_flip_that_goes_end_over_end() {
    let orientations: Vec<(glam::Vec3, glam::Vec3)> = (1..=12)
        .map(|i| {
            let pitch = (i as f32) * 18.0_f32.to_radians();
            let rot = glam::Quat::from_axis_angle(glam::Vec3::Y, pitch);
            (rot * glam::Vec3::X, rot * glam::Vec3::Z)
        })
        .collect();

    let events = run_maneuver(&orientations, glam::Vec3::new(FAST, 0.0, 0.0));
    assert!(
        events.is_empty(),
        "front flip should be rejected, got {events:#?}"
    );
}

#[test]
fn rejects_flat_wavedash_without_roll() {
    let orientations: Vec<(glam::Vec3, glam::Vec3)> = (1..=12)
        .map(|i| {
            let roll = (i as f32) * 3.0_f32.to_radians();
            let up = glam::Quat::from_axis_angle(glam::Vec3::X, roll) * glam::Vec3::Z;
            (glam::Vec3::X, up)
        })
        .collect();

    let events = run_maneuver(&orientations, glam::Vec3::new(FAST, 0.0, 0.0));
    assert!(
        events.is_empty(),
        "wavedash should be rejected, got {events:#?}"
    );
}

#[test]
fn rejects_early_landing_wavedash_even_with_diagonal_torque() {
    let mut pipeline = Pipeline::new();
    let dt = 1.0 / 30.0;
    let velocity = glam::Vec3::new(FAST, 0.0, 0.0);
    let ground = glam::Vec3::new(0.0, 0.0, GROUND_Z);
    let low_air = glam::Vec3::new(0.0, 0.0, 35.0);
    let torque = glam::Vec3::new(1.50, 1.83, 0.0);

    pipeline.step(
        0,
        0.0,
        dt,
        player(
            ground,
            velocity,
            quat_to_boxcars(glam::Quat::IDENTITY),
            false,
        ),
    );
    pipeline.step(
        1,
        dt,
        dt,
        player(
            ground,
            velocity,
            quat_to_boxcars(glam::Quat::IDENTITY),
            false,
        ),
    );

    let t0 = 2.0 * dt;
    let mut q = glam::Quat::IDENTITY;
    let mut w_body = step_dodge_angular_velocity(glam::Vec3::ZERO, torque, 0.0, dt);
    pipeline.step(
        2,
        t0,
        dt,
        player_with_ang_vel(
            low_air,
            velocity,
            quat_to_boxcars(q),
            (q * w_body) * 100.0,
            true,
            Some(torque),
        ),
    );

    // Land back on the floor 0.10s after dodging (wavedash).
    for step_idx in 1..=24 {
        let elapsed = (step_idx as f32) * dt;
        let pos = if elapsed >= 0.10 { ground } else { low_air };
        let (next_q, next_w) = step_dodge_state(q, w_body, torque, 1.0, dt);
        q = next_q;
        w_body = next_w;
        pipeline.step(
            2 + step_idx,
            t0 + elapsed,
            dt,
            player_with_ang_vel(
                pos,
                velocity,
                quat_to_boxcars(q),
                (q * w_body) * 100.0,
                elapsed <= 0.10,
                Some(torque),
            ),
        );
    }

    assert!(
        pipeline.events().is_empty(),
        "early-landing wavedash should be rejected, got {:#?}",
        pipeline.events()
    );
}

#[test]
fn rejects_when_nose_drifts_off_travel_direction() {
    let orientations: Vec<(glam::Vec3, glam::Vec3)> = (1..=12)
        .map(|i| {
            let yaw = (i as f32) * 8.0_f32.to_radians();
            let roll = (i as f32) * 20.0_f32.to_radians();
            let forward = glam::Quat::from_axis_angle(glam::Vec3::Z, yaw) * glam::Vec3::X;
            let up = glam::Quat::from_axis_angle(forward, roll) * glam::Vec3::Z;
            (forward, up)
        })
        .collect();

    let events = run_maneuver(&orientations, glam::Vec3::new(FAST, 0.0, 0.0));
    assert!(
        events.is_empty(),
        "nose drifting off travel should be rejected, got {events:#?}"
    );
}

#[test]
fn rejects_ground_dodge_that_climbs_into_an_aerial() {
    let mut pipeline = Pipeline::new();
    let identity = quat_from_axis_angle(glam::Vec3::Z, 0.0);
    let ground = glam::Vec3::new(0.0, 0.0, GROUND_Z);
    let high_air = glam::Vec3::new(0.0, 0.0, 300.0);
    let velocity = glam::Vec3::new(FAST, 0.0, 0.0);

    pipeline.step(0, 0.0, 0.05, player(ground, velocity, identity, false));
    pipeline.step(1, 0.05, 0.05, player(ground, velocity, identity, false));
    pipeline.step(
        2,
        0.10,
        0.05,
        player(glam::Vec3::new(0.0, 0.0, 80.0), velocity, identity, true),
    );

    for i in 1..=15 {
        let roll = (i as f32) * 18.0_f32.to_radians();
        let up = glam::Quat::from_axis_angle(glam::Vec3::X, roll) * glam::Vec3::Z;
        let rotation = rotation_from_forward_up(glam::Vec3::X, up);
        pipeline.step(
            2 + i,
            0.10 + (i as f32) * 0.05,
            0.05,
            player(high_air, velocity, rotation, i <= 12),
        );
    }

    assert!(
        pipeline.events().is_empty(),
        "a dodge that climbs into an aerial should be rejected, got {:#?}",
        pipeline.events()
    );
}

#[test]
fn rejects_aerial_dodge_not_started_from_ground() {
    let mut pipeline = Pipeline::new();
    let identity = quat_from_axis_angle(glam::Vec3::Z, 0.0);
    let airborne = glam::Vec3::new(0.0, 0.0, 500.0);
    let velocity = glam::Vec3::new(FAST, 0.0, 0.0);

    pipeline.step(0, 0.0, 0.05, player(airborne, velocity, identity, false));
    pipeline.step(1, 0.05, 0.05, player(airborne, velocity, identity, true));
    for i in 1..=15 {
        let roll = (i as f32) * 18.0_f32.to_radians();
        let up = glam::Quat::from_axis_angle(glam::Vec3::X, roll) * glam::Vec3::Z;
        let rotation = rotation_from_forward_up(glam::Vec3::X, up);
        pipeline.step(
            1 + i,
            0.05 + (i as f32) * 0.05,
            0.05,
            player(airborne, velocity, rotation, i <= 12),
        );
    }

    assert!(
        pipeline.events().is_empty(),
        "aerial dodge should not be a speed flip, got {:#?}",
        pipeline.events()
    );
}

#[test]
fn quality_assessment_grades_clean_execution_above_late_or_wide_flips() {
    // Clean fast-cancelled ~34-degree speed flip.
    let clean_events = run_simulated_dodge(
        glam::Vec3::new(1.45, 1.86, 0.0),
        glam::Vec3::new(FAST, 0.0, 0.0),
        |elapsed| if elapsed >= 0.04 { 1.0 } else { 0.0 },
    );
    assert_eq!(clean_events.len(), 1);
    let clean = clean_events[0].quality.as_ref().expect("quality present");
    assert_eq!(clean.primary_flaw, SpeedFlipFlaw::Clean);
    assert_eq!(clean.boost_mode, SpeedFlipBoostMode::Boostless);
    assert!(
        clean.overall_score >= 0.85,
        "expected clean speed flip to score >= 0.85, got {clean:#?}"
    );
    assert!(clean.cancel_onset_ms.expect("cancel onset") < 60.0);

    // Late-cancelled speed flip should score lower and diagnose LateCancel.
    let late_events = run_simulated_dodge(
        glam::Vec3::new(1.45, 1.86, 0.0),
        glam::Vec3::new(FAST, 0.0, 0.0),
        |elapsed| if elapsed >= 0.17 { 1.0 } else { 0.0 },
    );
    assert_eq!(late_events.len(), 1);
    let late = late_events[0].quality.as_ref().expect("quality present");
    assert!(
        late.overall_score < clean.overall_score - 0.15,
        "late cancel ({:.2}) should score well below clean ({:.2})",
        late.overall_score,
        clean.overall_score
    );
    assert_eq!(late.primary_flaw, SpeedFlipFlaw::LateCancel);

    // Wide side-biased (~64° stick angle) speed flip should diagnose WideDodgeAngle.
    let wide_events = run_simulated_dodge(
        glam::Vec3::new(2.34, 0.98, 0.0),
        glam::Vec3::new(FAST, 0.0, 0.0),
        |elapsed| if elapsed >= 0.04 { 1.0 } else { 0.0 },
    );
    assert_eq!(wide_events.len(), 1);
    let wide = wide_events[0].quality.as_ref().expect("quality present");
    assert!(wide.dodge_angle_off_forward_degrees.expect("angle") > 60.0);
    assert_eq!(wide.primary_flaw, SpeedFlipFlaw::WideDodgeAngle);
}

#[test]
fn speed_flip_stats_accumulator_tracks_quality_and_boost_modes() {
    let clean_events = run_simulated_dodge(
        glam::Vec3::new(1.45, 1.86, 0.0),
        glam::Vec3::new(FAST, 0.0, 0.0),
        |elapsed| if elapsed >= 0.04 { 1.0 } else { 0.0 },
    );
    let late_events = run_simulated_dodge(
        glam::Vec3::new(1.45, 1.86, 0.0),
        glam::Vec3::new(FAST, 0.0, 0.0),
        |elapsed| if elapsed >= 0.17 { 1.0 } else { 0.0 },
    );
    let mut accumulator = SpeedFlipStatsAccumulator::new();
    accumulator.apply_event(&clean_events[0]);
    accumulator.apply_event(&late_events[0]);

    let stats = accumulator
        .player_stats()
        .get(&boxcars::RemoteId::Steam(1))
        .expect("player stats");
    let clean_q = clean_events[0].quality.as_ref().expect("clean quality");
    let late_q = late_events[0].quality.as_ref().expect("late quality");
    assert_eq!(stats.count, 2);
    assert_eq!(stats.clean_count, 1);
    assert_eq!(stats.elite_quality_count, 1);
    assert_eq!(stats.solid_quality_count + stats.rough_quality_count, 1);
    assert_eq!(stats.boostless_count, 2);
    assert_eq!(stats.boosted_count, 0);
    assert_eq!(stats.quality_sample_count, 2);
    assert_eq!(stats.flaw_count(SpeedFlipFlaw::Clean), 1);
    assert_eq!(stats.flaw_count(SpeedFlipFlaw::LateCancel), 1);
    assert_eq!(stats.last_primary_flaw, Some(SpeedFlipFlaw::LateCancel));
    assert_eq!(stats.last_quality, Some(late_q.overall_score));
    assert_eq!(stats.best_quality, clean_q.overall_score);
    assert_eq!(stats.best_cancel_onset_ms, clean_q.cancel_onset_ms);
    assert!(stats.average_cancel_onset_ms().is_some());
    assert!(stats.average_dodge_angle_degrees().is_some());
    assert!(stats.average_cancel_timing_score().is_some());
    assert!(stats.average_cancel_hold_score().is_some());
    assert!(stats.average_dodge_angle_score().is_some());
    assert!(stats.average_jump_crispness_score().is_some());
    assert!(stats.average_recovery_score().is_some());
}
