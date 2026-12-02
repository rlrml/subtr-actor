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

type CapturedLiveFrame = (f32, [f32; 3], [f32; 3], [f32; 4], [f32; 3], bool);

fn run_captured_live_frames(frames: &[CapturedLiveFrame]) -> Vec<SpeedFlipEvent> {
    let mut pipeline = Pipeline::new();
    let mut prev_t = frames.first().map_or(0.0, |f| f.0);
    for (idx, &(t, pos, vel, rot, ang, dodge_active)) in frames.iter().enumerate() {
        let dt = (t - prev_t).max(0.0);
        prev_t = t;
        pipeline.step(
            idx,
            t,
            dt,
            player_with_ang_vel(
                glam::Vec3::from_array(pos),
                glam::Vec3::from_array(vel),
                boxcars::Quaternion {
                    x: rot[0],
                    y: rot[1],
                    z: rot[2],
                    w: rot[3],
                },
                glam::Vec3::from_array(ang),
                dodge_active,
                None,
            ),
        );
    }
    pipeline.events().to_vec()
}

// soak-1.saf Myrtle (onset=446.930s, 35 frames)
#[rustfmt::skip]
const SF_MYRTLE_SOAK1: &[CapturedLiveFrame] = &[
    (0.0000, [2649.1, 4904.2, 14.8], [182.5, -963.9, 0.0], [-0.00914, -0.00042, -0.65738, 0.75351], [-52.4, 84.2, -232.9], false),
    (0.0084, [2650.5, 4896.1, 14.9], [164.2, -970.0, 13.6], [-0.01104, 0.00071, -0.66464, 0.74708], [-17.7, 48.6, -232.7], false),
    (0.0585, [2655.3, 4846.7, 16.0], [46.1, -998.5, 19.5], [-0.00620, 0.00376, -0.70686, 0.70732], [20.9, -15.9, -232.1], false),
    (0.1087, [2654.1, 4796.4, 16.6], [-71.6, -1012.8, 9.1], [-0.00093, 0.00392, -0.74674, 0.66510], [9.2, -12.4, -233.0], false),
    (0.1589, [2647.1, 4745.7, 16.9], [-189.8, -1012.6, 3.4], [0.00184, 0.00347, -0.78434, 0.62032], [3.2, -6.5, -234.7], false),
    (0.2090, [2634.7, 4695.7, 29.1], [-276.4, -982.6, 313.7], [0.00351, 0.00300, -0.81771, 0.57561], [2.5, -6.0, -191.2], false),
    (0.2592, [2620.7, 4646.9, 44.8], [-279.5, -975.6, 302.3], [0.00518, 0.00250, -0.83900, 0.54411], [2.4, -5.4, -145.5], false),
    (0.3094, [2606.7, 4598.1, 58.9], [-279.5, -975.6, 269.8], [0.00654, 0.00214, -0.85722, 0.51490], [2.3, -4.2, -132.1], false),
    (0.3177, [2604.4, 4590.0, 61.1], [-279.5, -975.6, 264.3], [0.00677, 0.00212, -0.86000, 0.51025], [2.2, -4.0, -129.9], false),
    (0.3261, [2602.0, 4581.9, 63.3], [-279.5, -975.6, 258.9], [0.00695, 0.00207, -0.86270, 0.50567], [2.2, -3.8, -127.9], true),
    (0.3345, [2597.2, 4577.5, 65.4], [-587.7, -519.8, 253.5], [0.00853, -0.00459, -0.86533, 0.50112], [-118.9, -112.3, -128.2], true),
    (0.3428, [2591.5, 4574.4, 67.5], [-682.6, -379.1, 248.1], [0.01171, -0.01970, -0.86778, 0.49643], [-274.4, -248.3, -129.3], true),
    (0.3512, [2585.8, 4571.2, 69.5], [-682.3, -378.8, 242.7], [0.01640, -0.04297, -0.86970, 0.49144], [-381.8, -337.8, -117.9], true),
    (0.3596, [2580.1, 4568.1, 71.5], [-682.1, -378.3, 237.2], [0.02202, -0.07172, -0.87049, 0.48643], [-409.3, -355.3, -92.9], true),
    (0.3679, [2574.4, 4564.9, 73.4], [-681.8, -377.8, 231.8], [0.02768, -0.10168, -0.86989, 0.48186], [-415.1, -353.6, -70.8], true),
    (0.3763, [2568.7, 4561.8, 75.3], [-681.5, -377.4, 226.3], [0.03318, -0.13172, -0.86803, 0.47757], [-419.6, -351.3, -54.8], true),
    (0.3846, [2563.0, 4558.6, 77.1], [-681.2, -376.9, 220.9], [0.03846, -0.16168, -0.86499, 0.47346], [-423.0, -348.8, -43.4], true),
    (0.3930, [2557.4, 4555.5, 78.9], [-680.9, -376.4, 215.4], [0.04369, -0.19158, -0.86090, 0.46930], [-425.7, -346.4, -35.2], true),
    (0.4014, [2551.7, 4552.3, 80.7], [-680.5, -376.0, 209.9], [0.04870, -0.22135, -0.85581, 0.46500], [-427.8, -344.4, -29.4], true),
    (0.4097, [2546.0, 4549.2, 82.4], [-680.2, -375.5, 204.5], [0.05364, -0.25092, -0.84979, 0.46045], [-429.5, -342.6, -25.3], true),
    (0.4181, [2540.4, 4546.1, 84.0], [-679.9, -375.1, 199.0], [0.05846, -0.28027, -0.84286, 0.45565], [-430.8, -341.2, -22.4], true),
    (0.4306, [2533.1, 4542.1, 85.9], [-583.2, -322.1, 142.4], [0.07051, -0.32979, -0.83179, 0.44090], [-385.3, -385.3, -73.9], true),
    (0.4766, [2506.4, 4527.4, 91.6], [-583.0, -321.8, 112.5], [0.09879, -0.48096, -0.77577, 0.39635], [-431.3, -339.3, -37.4], true),
    (0.5226, [2479.6, 4512.6, 92.9], [-583.0, -321.8, -2.1], [0.11812, -0.61989, -0.69410, 0.34642], [-439.3, -329.1, -34.9], true),
    (0.5686, [2452.9, 4497.9, 92.3], [-584.3, -322.8, -13.9], [0.13282, -0.74116, -0.59196, 0.28744], [-440.6, -327.3, -35.2], true),
    (0.6188, [2425.9, 4482.8, 92.1], [-508.3, -283.5, 8.7], [0.09909, -0.84314, -0.47692, 0.22770], [-486.1, -145.5, -208.9], true),
    (0.6648, [2402.5, 4469.8, 91.9], [-511.0, -284.5, -12.0], [0.07611, -0.92115, -0.34383, 0.16574], [-484.7, -257.9, -32.3], true),
    (0.7108, [2379.1, 4456.7, 91.2], [-510.9, -284.5, -15.3], [0.07658, -0.97250, -0.19635, 0.09908], [-482.1, -264.6, 3.8], true),
    (0.7609, [2353.6, 4442.5, 90.4], [-507.6, -283.9, -15.6], [0.07944, -0.99613, -0.02868, 0.02413], [-482.5, -263.8, 10.3], true),
    (0.8153, [2326.6, 4427.3, 89.6], [-458.1, -270.3, -10.1], [-0.08451, 0.98256, -0.15348, 0.06230], [-437.8, -295.3, 72.6], true),
    (0.8654, [2314.2, 4416.6, 90.1], [-244.6, -210.9, -1.6], [-0.10129, 0.93382, -0.29350, 0.17771], [-434.5, -336.9, -2.6], true),
    (0.9114, [2304.2, 4407.3, 89.7], [-212.3, -201.5, -11.8], [-0.08301, 0.86362, -0.42818, 0.25283], [-447.2, -317.0, -45.2], true),
    (0.9577, [2294.5, 4398.1, 89.1], [-209.7, -200.3, -14.6], [-0.06428, 0.76807, -0.55477, 0.31331], [-456.4, -303.2, -47.8], true),
    (1.0078, [2285.9, 4388.4, 88.8], [-156.0, -189.8, -9.7], [-0.06336, 0.65485, -0.65883, 0.36484], [-445.8, -226.0, 54.6], false),
    (1.0413, [2281.0, 4382.1, 88.2], [-144.9, -186.2, -26.0], [-0.07617, 0.59536, -0.69917, 0.38846], [-395.0, -168.2, 85.4], false),
];

// soak-2.saf Caveman (onset=307.414s, 34 frames)
#[rustfmt::skip]
const SF_CAVEMAN_SOAK2: &[CapturedLiveFrame] = &[
    (0.0000, [2574.0, -2776.2, 18.8], [175.8, 1361.3, 0.2], [0.00159, -0.00179, 0.66528, 0.74659], [0.0, -0.0, 61.8], false),
    (0.0084, [2575.4, -2764.9, 18.8], [169.5, 1363.5, 0.2], [0.00160, -0.00179, 0.66725, 0.74483], [0.0, -0.0, 63.5], false),
    (0.0585, [2582.7, -2696.3, 18.8], [127.6, 1375.8, 0.2], [0.00163, -0.00176, 0.68000, 0.73321], [0.0, -0.1, 72.7], false),
    (0.1087, [2587.7, -2627.2, 18.8], [79.0, 1386.5, 0.2], [0.00166, -0.00173, 0.69407, 0.71990], [0.0, -0.1, 80.6], false),
    (0.1547, [2590.9, -2563.8, 30.0], [72.5, 1374.5, 309.8], [0.00171, -0.00168, 0.70012, 0.71402], [0.0, 0.4, -17.5], false),
    (0.2007, [2594.4, -2501.1, 44.4], [76.8, 1366.5, 304.0], [0.00180, -0.00160, 0.69259, 0.72133], [0.0, 0.5, -46.1], false),
    (0.2509, [2598.2, -2432.8, 58.6], [76.8, 1366.5, 271.5], [0.00185, -0.00155, 0.68470, 0.72882], [0.0, 0.4, -41.9], false),
    (0.2927, [2601.4, -2375.8, 69.3], [76.8, 1366.5, 244.4], [0.00187, -0.00153, 0.67860, 0.73451], [0.0, 0.3, -38.6], false),
    (0.3052, [2593.4, -2356.8, 72.2], [-664.3, 1528.3, 236.3], [-0.01239, -0.01061, 0.67675, 0.73603], [-79.5, -298.3, -39.1], true),
    (0.3136, [2587.8, -2344.1, 74.2], [-664.3, 1528.1, 230.8], [-0.03044, -0.02197, 0.67521, 0.73667], [-124.6, -462.9, -37.4], true),
    (0.3219, [2582.3, -2331.3, 76.0], [-664.4, 1527.6, 225.4], [-0.05423, -0.03693, 0.67311, 0.73663], [-144.2, -529.8, -31.2], true),
    (0.3303, [2576.8, -2318.6, 77.9], [-664.4, 1527.1, 220.0], [-0.08037, -0.05332, 0.67049, 0.73563], [-145.8, -529.8, -23.6], true),
    (0.3387, [2571.2, -2305.9, 79.7], [-664.5, 1526.5, 214.6], [-0.10648, -0.06956, 0.66744, 0.73372], [-147.3, -529.6, -18.1], true),
    (0.3512, [2562.9, -2286.8, 82.3], [-664.5, 1525.7, 206.5], [-0.14549, -0.09378, 0.66202, 0.72922], [-149.3, -529.2, -12.6], true),
    (0.3596, [2557.4, -2274.1, 83.9], [-664.6, 1525.1, 201.1], [-0.17136, -0.10976, 0.65771, 0.72526], [-150.3, -529.0, -10.3], true),
    (0.3679, [2551.8, -2261.4, 85.6], [-664.7, 1524.5, 195.7], [-0.19713, -0.12566, 0.65289, 0.72047], [-151.1, -528.8, -8.7], true),
    (0.3763, [2546.3, -2248.7, 87.1], [-664.7, 1524.0, 190.4], [-0.22264, -0.14135, 0.64748, 0.71500], [-151.8, -528.6, -7.5], true),
    (0.3846, [2542.8, -2237.6, 88.8], [-507.6, 1388.8, 200.8], [-0.23329, -0.14475, 0.63246, 0.72431], [-30.4, -283.8, -391.1], true),
    (0.3930, [2538.9, -2226.2, 90.5], [-500.3, 1382.1, 196.1], [-0.25016, -0.15210, 0.61584, 0.73146], [-75.4, -405.5, -358.6], true),
    (0.4014, [2534.7, -2214.7, 92.1], [-500.4, 1381.6, 190.8], [-0.27188, -0.16271, 0.59943, 0.73504], [-111.9, -461.1, -277.4], true),
    (0.4097, [2530.6, -2203.2, 93.6], [-500.5, 1381.0, 185.4], [-0.29540, -0.17456, 0.58465, 0.73516], [-140.4, -488.1, -210.4], true),
    (0.4557, [2507.6, -2139.9, 100.5], [-501.4, 1378.1, 82.5], [-0.42996, -0.24297, 0.51892, 0.69773], [-216.8, -502.1, -58.0], true),
    (0.5017, [2484.6, -2076.9, 101.1], [-502.5, 1375.3, -6.3], [-0.55594, -0.30429, 0.45381, 0.62641], [-236.3, -495.3, -35.9], true),
    (0.5519, [2459.4, -2008.2, 100.5], [-503.9, 1372.3, -14.6], [-0.67554, -0.36020, 0.37105, 0.52557], [-240.7, -493.4, -33.6], true),
    (0.6021, [2434.2, -1939.6, 99.7], [-505.5, 1369.4, -15.2], [-0.77205, -0.40339, 0.27599, 0.40626], [-241.4, -493.1, -33.5], true),
    (0.6480, [2411.0, -1876.9, 99.0], [-507.2, 1366.8, -15.3], [-0.83722, -0.43077, 0.18051, 0.28444], [-241.5, -493.0, -33.5], true),
    (0.6940, [2387.7, -1814.3, 98.3], [-508.9, 1364.3, -15.4], [-0.87817, -0.44565, 0.07978, 0.15441], [-241.5, -493.0, -33.5], true),
    (0.7400, [2364.3, -1751.9, 97.6], [-510.7, 1361.8, -15.5], [-0.89368, -0.44767, -0.02325, 0.01984], [-241.5, -493.0, -33.5], true),
    (0.7860, [2340.8, -1689.5, 96.9], [-512.5, 1359.3, -15.6], [0.88330, 0.43670, 0.12563, 0.11526], [-241.5, -493.0, -33.5], true),
    (0.8320, [2317.3, -1627.3, 96.2], [-514.2, 1356.8, -15.7], [0.84738, 0.41304, 0.22435, 0.24702], [-241.5, -493.0, -33.5], true),
    (0.8864, [2289.4, -1553.9, 95.3], [-516.1, 1353.9, -15.8], [0.77335, 0.36982, 0.33243, 0.39325], [-241.5, -493.0, -33.5], true),
    (0.9365, [2263.5, -1486.3, 94.5], [-517.7, 1351.0, -15.8], [0.67723, 0.31656, 0.42038, 0.51423], [-241.5, -493.0, -33.5], true),
    (0.9825, [2239.8, -1424.4, 93.5], [-519.0, 1348.3, -35.1], [0.59197, 0.27100, 0.47586, 0.59134], [-210.6, -429.2, -24.1], false),
    (1.0076, [2226.8, -1390.7, 92.3], [-519.6, 1346.8, -51.7], [0.55378, 0.25146, 0.49637, 0.61945], [-187.5, -380.4, -17.3], false),
];

// soak-3.saf Rainmaker (onset=235.162s, 35 frames)
#[rustfmt::skip]
const SF_RAINMAKER_SOAK3: &[CapturedLiveFrame] = &[
    (0.0000, [2594.6, 3741.1, 17.0], [1168.2, -617.7, 0.3], [0.00115, 0.00465, -0.24879, 0.96855], [0.0, -0.0, -114.0], false),
    (0.0083, [2604.3, 3735.9, 17.0], [1165.1, -626.9, 0.3], [0.00117, 0.00465, -0.25338, 0.96736], [0.1, -0.0, -114.1], false),
    (0.0583, [2661.9, 3702.9, 17.0], [1143.4, -684.0, 0.3], [0.00134, 0.00460, -0.27948, 0.96014], [0.1, -0.1, -102.2], false),
    (0.1083, [2718.4, 3667.0, 17.0], [1118.7, -740.0, 0.3], [0.00145, 0.00457, -0.30155, 0.95344], [0.0, -0.1, -85.7], false),
    (0.1583, [2773.7, 3628.5, 17.0], [1095.5, -789.4, 0.3], [0.00153, 0.00454, -0.31968, 0.94751], [0.0, -0.1, -66.1], false),
    (0.2083, [2828.3, 3588.8, 29.7], [1088.9, -783.0, 312.1], [0.00172, 0.00448, -0.32113, 0.94702], [0.9, -0.7, 53.9], false),
    (0.2583, [2882.6, 3549.9, 45.9], [1087.5, -777.3, 322.6], [0.00192, 0.00442, -0.30461, 0.95247], [0.9, -0.7, 66.9], false),
    (0.2833, [2909.8, 3530.5, 53.7], [1087.3, -776.5, 305.9], [0.00203, 0.00444, -0.29688, 0.95490], [0.9, 0.1, 64.6], false),
    (0.2916, [2918.8, 3524.3, 56.0], [1078.2, -733.4, 277.7], [0.00165, 0.00606, -0.29257, 0.95622], [3.7, 40.3, 108.4], false),
    (0.2999, [2927.7, 3518.1, 58.3], [1073.5, -746.2, 272.2], [0.00147, 0.00772, -0.28830, 0.95751], [7.7, 38.0, 106.6], true),
    (0.3083, [2934.6, 3506.3, 60.5], [826.9, -1417.7, 266.8], [0.01003, 0.00938, -0.28405, 0.95871], [209.3, -21.0, 104.7], true),
    (0.3166, [2941.7, 3494.8, 62.7], [846.3, -1379.5, 262.7], [0.01821, 0.01306, -0.27348, 0.96162], [214.7, 25.6, 261.1], true),
    (0.3249, [2948.7, 3483.3, 64.9], [846.3, -1379.4, 257.3], [0.03499, 0.01689, -0.26312, 0.96398], [412.5, -27.0, 250.9], true),
    (0.3333, [2955.8, 3471.8, 67.0], [846.1, -1379.3, 251.9], [0.05991, 0.02092, -0.25283, 0.96543], [507.9, -60.8, 201.9], true),
    (0.3416, [2962.8, 3460.3, 69.0], [845.7, -1379.1, 246.5], [0.08888, 0.02473, -0.24416, 0.96534], [525.4, -75.5, 144.0], true),
    (0.3499, [2969.9, 3448.8, 71.0], [845.2, -1378.8, 241.1], [0.11858, 0.02801, -0.23750, 0.96372], [534.4, -82.8, 100.1], true),
    (0.3582, [2976.9, 3437.4, 73.0], [844.7, -1378.6, 235.7], [0.14868, 0.03102, -0.23234, 0.96070], [539.1, -85.6, 67.4], true),
    (0.3666, [2983.9, 3425.9, 74.9], [844.2, -1378.3, 230.4], [0.17882, 0.03379, -0.22823, 0.95645], [541.5, -86.0, 43.3], true),
    (0.3749, [2991.0, 3414.4, 76.8], [843.7, -1378.1, 225.1], [0.20899, 0.03640, -0.22486, 0.95102], [542.8, -84.9, 25.8], true),
    (0.3832, [2998.0, 3402.9, 78.6], [843.2, -1377.9, 219.7], [0.23895, 0.03895, -0.22193, 0.94453], [543.5, -83.3, 13.1], true),
    (0.3916, [3005.0, 3391.4, 80.4], [842.7, -1377.6, 214.4], [0.26874, 0.04144, -0.21936, 0.93699], [543.9, -81.5, 3.9], true),
    (0.3999, [3012.0, 3379.9, 82.1], [842.2, -1377.4, 209.1], [0.29825, 0.04393, -0.21691, 0.92848], [544.2, -79.8, -2.6], true),
    (0.4082, [3019.0, 3368.5, 83.8], [841.7, -1377.2, 203.8], [0.32753, 0.04632, -0.21450, 0.91900], [544.4, -78.2, -7.3], true),
    (0.4582, [3061.0, 3299.6, 92.6], [838.6, -1376.1, 109.2], [0.49555, 0.06002, -0.19869, 0.84342], [544.9, -72.9, -17.2], true),
    (0.5124, [3106.4, 3225.1, 93.6], [835.3, -1375.2, -7.2], [0.65805, 0.07288, -0.17542, 0.72862], [545.0, -71.6, -18.3], true),
    (0.5624, [3148.1, 3156.4, 92.9], [833.6, -1375.0, -14.7], [0.78469, 0.08217, -0.14778, 0.59639], [545.0, -71.3, -18.3], true),
    (0.6124, [3189.8, 3087.6, 92.2], [833.6, -1375.0, -15.4], [0.88437, 0.08869, -0.11506, 0.44361], [545.0, -71.3, -18.3], true),
    (0.6623, [3231.5, 3018.8, 91.4], [832.3, -1375.1, -15.2], [0.95362, 0.09215, -0.07846, 0.27563], [545.0, -71.3, -18.3], true),
    (0.7123, [3273.0, 2950.1, 90.6], [829.0, -1375.6, -15.2], [0.99009, 0.09247, -0.03908, 0.09817], [545.1, -71.3, -18.3], true),
    (0.7623, [3314.3, 2881.3, 89.8], [825.7, -1376.2, -15.4], [-0.99254, -0.08957, -0.00157, 0.08268], [545.1, -71.3, -18.3], true),
    (0.8123, [3355.5, 2812.4, 89.0], [822.4, -1376.7, -15.6], [-0.96087, -0.08363, -0.04220, 0.26069], [545.1, -71.3, -18.3], true),
    (0.8623, [3396.6, 2743.6, 88.3], [819.1, -1377.0, -15.7], [-0.89616, -0.07481, -0.08135, 0.42974], [545.1, -71.3, -18.3], true),
    (0.9123, [3437.4, 2674.7, 87.5], [815.9, -1377.1, -15.8], [-0.80064, -0.06343, -0.11775, 0.58403], [545.1, -71.3, -18.3], true),
    (0.9623, [3478.1, 2605.9, 86.7], [813.1, -1376.8, -18.7], [-0.68105, -0.05011, -0.14936, 0.71509], [534.0, -69.8, -19.3], false),
    (0.9873, [3498.5, 2571.4, 85.9], [813.8, -1377.0, -34.7], [-0.63454, -0.04465, -0.15967, 0.75490], [474.7, -61.2, -24.2], false),
];

// final-2.saf Junker (onset=183.556s, 35 frames)
#[rustfmt::skip]
const SF_JUNKER_FINAL2: &[CapturedLiveFrame] = &[
    (0.0000, [-456.2, -3642.8, 17.0], [-1687.4, 104.5, 0.2], [-0.00474, 0.00019, 0.99918, 0.04026], [0.0, -0.1, -70.0], false),
    (0.0083, [-470.3, -3641.9, 17.0], [-1686.5, 114.1, 0.2], [-0.00474, 0.00021, 0.99905, 0.04323], [0.0, -0.1, -71.6], false),
    (0.0542, [-547.4, -3635.2, 17.0], [-1679.8, 169.8, 0.2], [-0.00474, 0.00029, 0.99814, 0.06084], [0.0, -0.1, -80.9], false),
    (0.1041, [-631.1, -3624.7, 19.6], [-1670.3, 243.1, 296.1], [-0.00478, 0.00040, 0.99651, 0.08331], [0.1, -0.1, -105.1], false),
    (0.1541, [-713.6, -3610.3, 35.1], [-1637.0, 309.5, 319.9], [-0.00478, 0.00042, 0.99311, 0.11713], [0.5, -0.2, -147.6], false),
    (0.2041, [-795.4, -3594.8, 50.1], [-1637.0, 309.5, 287.3], [-0.00477, 0.00049, 0.98842, 0.15166], [0.5, -0.2, -134.0], false),
    (0.2541, [-877.3, -3579.3, 63.6], [-1637.0, 309.5, 254.8], [-0.00479, 0.00045, 0.98312, 0.18289], [0.5, -0.2, -121.6], false),
    (0.2833, [-925.0, -3570.3, 70.6], [-1637.0, 309.5, 235.8], [-0.00475, 0.00048, 0.97985, 0.19969], [0.5, -0.2, -114.9], false),
    (0.2916, [-938.7, -3567.7, 72.6], [-1637.0, 309.5, 230.4], [-0.00475, 0.00045, 0.97890, 0.20429], [0.5, -0.2, -113.1], false),
    (0.2999, [-951.1, -3561.6, 74.4], [-1494.1, 728.6, 225.0], [-0.00435, 0.00534, 0.97792, 0.20886], [-112.2, 33.7, -112.4], true),
    (0.3083, [-962.6, -3552.6, 76.3], [-1375.0, 1077.9, 219.6], [-0.00321, 0.01900, 0.97679, 0.21334], [-314.2, 95.2, -112.6], true),
    (0.3166, [-974.0, -3543.7, 78.1], [-1375.0, 1077.9, 214.2], [-0.00131, 0.04104, 0.97516, 0.21768], [-465.8, 142.8, -104.9], true),
    (0.3249, [-985.5, -3534.7, 79.8], [-1375.0, 1077.9, 208.7], [0.00122, 0.06941, 0.97269, 0.22147], [-518.8, 161.2, -84.7], true),
    (0.3333, [-997.0, -3525.7, 81.5], [-1375.0, 1077.9, 203.3], [0.00394, 0.09994, 0.96939, 0.22425], [-520.9, 164.5, -63.3], true),
    (0.3416, [-1008.4, -3516.7, 83.1], [-1375.0, 1077.9, 197.9], [0.00675, 0.13043, 0.96535, 0.22594], [-521.6, 167.6, -47.9], true),
    (0.3499, [-1019.9, -3507.7, 84.7], [-1375.0, 1077.9, 192.5], [0.00966, 0.16091, 0.96052, 0.22677], [-521.6, 170.4, -36.7], true),
    (0.3582, [-1031.3, -3499.4, 86.2], [-1369.6, 995.5, 173.8], [0.00924, 0.18787, 0.95703, 0.22072], [-504.6, 127.1, 111.7], true),
    (0.3666, [-1042.7, -3491.7, 87.5], [-1365.1, 926.8, 157.3], [0.00677, 0.21431, 0.95389, 0.21003], [-501.7, 103.5, 197.2], true),
    (0.3749, [-1054.1, -3484.0, 88.8], [-1365.1, 926.8, 151.9], [0.00556, 0.24302, 0.94892, 0.20117], [-516.5, 122.3, 141.8], true),
    (0.3832, [-1065.4, -3476.3, 90.0], [-1365.1, 926.8, 146.5], [0.00535, 0.27227, 0.94242, 0.19413], [-524.1, 132.4, 99.6], true),
    (0.3916, [-1076.8, -3468.6, 91.2], [-1365.1, 926.8, 141.1], [0.00578, 0.30157, 0.93461, 0.18851], [-528.1, 137.1, 68.2], true),
    (0.3999, [-1088.2, -3460.8, 92.3], [-1365.1, 926.8, 135.7], [0.00671, 0.33076, 0.92562, 0.18382], [-530.2, 138.8, 45.2], true),
    (0.4082, [-1099.6, -3453.1, 93.4], [-1365.1, 926.8, 130.2], [0.00790, 0.35977, 0.91550, 0.17991], [-531.4, 138.8, 28.4], true),
    (0.4541, [-1154.1, -3441.9, 101.2], [-1386.4, -739.5, 163.1], [0.09965, 0.48323, 0.85258, 0.17225], [-374.1, 378.6, -137.3], true),
    (0.5040, [-1223.4, -3478.9, 103.0], [-1383.3, -740.8, -2.1], [0.14760, 0.62531, 0.75256, 0.14438], [-496.6, 230.4, 53.1], true),
    (0.5499, [-1286.7, -3512.9, 102.5], [-1380.5, -742.0, -14.3], [0.15865, 0.74535, 0.63892, 0.10520], [-499.2, 213.8, 87.3], true),
    (0.5999, [-1355.6, -3550.0, 101.7], [-1377.3, -743.1, -15.5], [0.16090, 0.85209, 0.49479, 0.05694], [-498.5, 212.7, 93.8], true),
    (0.6498, [-1424.4, -3587.2, 100.9], [-1374.1, -744.2, -15.6], [0.15692, 0.92948, 0.33378, 0.00624], [-498.2, 212.8, 94.7], true),
    (0.6998, [-1493.0, -3624.4, 100.1], [-1371.0, -745.1, -15.6], [0.14742, 0.97481, 0.16128, -0.04478], [-498.2, 212.9, 94.8], true),
    (0.7498, [-1561.5, -3661.7, 99.4], [-1367.8, -746.0, -15.7], [-0.13281, -0.98651, 0.01674, 0.09421], [-498.2, 212.9, 94.8], true),
    (0.7998, [-1629.8, -3699.0, 98.6], [-1364.6, -746.8, -15.8], [-0.11364, -0.96418, 0.19422, 0.14044], [-498.2, 212.9, 94.8], true),
    (0.8540, [-1703.6, -3739.5, 97.7], [-1361.2, -747.8, -15.9], [-0.08848, -0.90250, 0.37874, 0.18500], [-498.2, 212.9, 94.8], true),
    (0.8998, [-1765.9, -3773.8, 97.0], [-1358.4, -748.8, -15.9], [-0.06433, -0.82161, 0.52324, 0.21690], [-498.2, 212.9, 94.8], true),
    (0.9498, [-1833.7, -3811.3, 96.2], [-1355.5, -749.9, -15.9], [-0.03591, -0.70636, 0.66331, 0.24452], [-498.2, 212.9, 94.8], true),
    (0.9914, [-1890.2, -3842.5, 95.0], [-1353.0, -751.0, -41.3], [-0.01932, -0.62848, 0.73389, 0.25701], [-415.3, 176.9, 74.4], false),
];

// match-4.saf Dude side-flip with pre-dodge jump pitch (onset=284.0063s, 35 frames)
#[rustfmt::skip]
const SF_DUDE_MATCH4: &[CapturedLiveFrame] = &[
    (0.0000, [1202.1, 4213.4, 17.0], [1285.1, 96.7, 0.0], [-0.00067, 0.00831, 0.06931, 0.99756], [-0.4, -0.0, 145.4], false),
    (0.0502, [1267.8, 4220.6, 17.0], [1335.5, 174.9, 0.0], [-0.00096, 0.00834, 0.09133, 0.99578], [-0.2, -0.0, 48.2], false),
    (0.1045, [1341.9, 4231.6, 17.0], [1392.1, 216.9, 0.0], [-0.00095, 0.00834, 0.09067, 0.99585], [0.1, 0.0, -34.0], false),
    (0.1547, [1412.9, 4242.6, 17.0], [1442.2, 216.0, 0.0], [-0.00078, 0.00835, 0.07610, 0.99707], [0.2, 0.1, -70.8], false),
    (0.2007, [1480.2, 4252.0, 22.3], [1476.3, 203.7, 300.1], [-0.00055, 0.00837, 0.06031, 0.99814], [0.8, 0.1, -46.1], false),
    (0.2467, [1546.7, 4262.6, 36.1], [1418.4, 276.0, 283.2], [-0.00219, 0.01748, 0.07567, 0.99698], [-35.0, 132.3, 198.8], false),
    (0.2885, [1605.8, 4274.1, 47.4], [1418.5, 276.0, 260.8], [-0.00749, 0.04347, 0.11489, 0.99240], [-29.1, 117.6, 183.3], false),
    (0.2968, [1617.6, 4276.4, 49.6], [1418.5, 276.0, 255.4], [-0.00842, 0.04830, 0.12233, 0.99128], [-28.0, 114.8, 180.4], false),
    (0.3052, [1629.4, 4278.7, 51.7], [1418.5, 276.0, 250.0], [-0.00930, 0.05300, 0.12962, 0.99010], [-26.9, 112.2, 177.4], true),
    (0.3135, [1642.7, 4277.4, 53.7], [1593.1, -162.6, 244.5], [-0.00485, 0.05916, 0.13652, 0.98886], [94.6, 163.1, 159.9], true),
    (0.3219, [1656.9, 4273.7, 55.7], [1702.6, -437.6, 239.1], [0.00797, 0.06766, 0.14273, 0.98741], [285.9, 247.5, 132.7], true),
    (0.3303, [1671.1, 4270.1, 57.6], [1702.6, -437.6, 233.7], [0.02896, 0.07852, 0.14818, 0.98541], [414.9, 295.7, 95.4], true),
    (0.3386, [1685.3, 4266.4, 59.5], [1702.6, -437.6, 228.3], [0.05526, 0.09056, 0.15235, 0.98262], [459.3, 297.0, 53.2], true),
    (0.3470, [1699.4, 4262.8, 61.4], [1702.6, -437.6, 222.9], [0.08344, 0.10228, 0.15477, 0.97909], [469.4, 285.6, 18.1], true),
    (0.3554, [1713.6, 4259.1, 63.2], [1702.6, -437.6, 217.4], [0.11197, 0.11331, 0.15571, 0.97487], [474.4, 277.9, -8.2], true),
    (0.3637, [1727.8, 4255.5, 65.0], [1702.6, -437.6, 212.0], [0.14063, 0.12388, 0.15542, 0.96991], [476.6, 272.9, -27.7], true),
    (0.3721, [1742.0, 4251.8, 66.7], [1702.6, -437.6, 206.6], [0.16927, 0.13405, 0.15427, 0.96415], [477.3, 269.9, -42.0], true),
    (0.3804, [1756.2, 4248.2, 68.4], [1702.6, -437.6, 201.2], [0.19786, 0.14389, 0.15237, 0.95757], [477.3, 268.2, -52.5], true),
    (0.3888, [1770.4, 4244.5, 70.0], [1702.6, -437.6, 195.8], [0.22627, 0.15347, 0.14997, 0.95014], [476.9, 267.3, -60.2], true),
    (0.3972, [1784.6, 4240.9, 71.6], [1702.6, -437.6, 190.3], [0.25452, 0.16285, 0.14705, 0.94185], [476.4, 266.9, -65.8], true),
    (0.4055, [1798.8, 4237.2, 73.1], [1702.6, -437.6, 184.9], [0.28248, 0.17197, 0.14381, 0.93271], [475.8, 266.9, -69.8], true),
    (0.4139, [1813.0, 4233.6, 74.6], [1700.3, -433.4, 180.9], [0.30984, 0.18086, 0.14039, 0.92281], [475.4, 267.3, -71.0], true),
    (0.4223, [1827.1, 4230.0, 76.1], [1698.9, -430.8, 176.4], [0.33702, 0.18956, 0.13679, 0.91201], [475.0, 267.6, -72.5], true),
    (0.4682, [1905.0, 4210.3, 82.9], [1698.9, -430.8, 89.4], [0.48132, 0.23427, 0.11293, 0.83707], [473.4, 268.7, -78.7], true),
    (0.5142, [1982.5, 4191.7, 83.7], [1687.9, -394.5, -3.4], [0.60090, 0.27500, 0.08993, 0.74512], [468.7, 281.4, -60.1], true),
    (0.5644, [2067.0, 4171.9, 83.1], [1687.9, -394.5, -14.6], [0.72328, 0.31068, 0.05702, 0.61408], [468.1, 277.5, -79.5], true),
    (0.6104, [2144.4, 4153.8, 82.4], [1687.9, -394.5, -15.4], [0.81409, 0.33234, 0.02363, 0.47567], [467.5, 277.8, -82.2], true),
    (0.6564, [2221.7, 4135.7, 81.7], [1686.2, -395.8, -15.1], [0.88136, 0.34419, -0.01069, 0.32345], [467.3, 278.0, -82.6], true),
    (0.7024, [2298.9, 4117.5, 81.0], [1683.9, -397.6, -15.1], [0.92308, 0.34601, -0.04475, 0.16186], [467.3, 278.0, -82.6], true),
    (0.7525, [2383.0, 4097.6, 80.2], [1681.3, -399.7, -15.2], [-0.93801, -0.33658, 0.08038, 0.01958], [467.3, 278.0, -82.6], true),
    (0.8027, [2467.0, 4077.5, 79.4], [1678.7, -401.8, -15.3], [-0.92058, -0.31552, 0.11330, 0.20036], [467.3, 278.0, -82.6], true),
    (0.8487, [2543.9, 4059.1, 78.7], [1676.3, -403.7, -15.4], [-0.87667, -0.28662, 0.13999, 0.36014], [467.3, 278.0, -82.6], true),
    (0.8977, [2625.8, 4039.3, 78.0], [1673.7, -405.6, -15.4], [-0.80183, -0.24663, 0.16406, 0.51897], [467.3, 278.0, -82.6], true),
    (0.9479, [2709.5, 4018.9, 77.2], [1670.8, -407.4, -15.5], [-0.69793, -0.19738, 0.18302, 0.66366], [467.3, 278.0, -82.6], true),
    (0.9981, [2792.9, 3998.5, 76.0], [1667.9, -409.0, -34.4], [-0.59595, -0.15205, 0.19350, 0.76438], [405.1, 241.8, -76.0], false),
];

#[test]
fn rejects_captured_live_bot_false_positives_in_model_free_mode() {
    for (label, frames) in [
        (
            "soak-1 Myrtle backward diagonal with pre-dodge yaw",
            SF_MYRTLE_SOAK1,
        ),
        (
            "soak-2 Caveman near-side dodge with onset impact",
            SF_CAVEMAN_SOAK2,
        ),
        (
            "soak-3 Rainmaker uncancelled diagonal with pre-dodge yaw",
            SF_RAINMAKER_SOAK3,
        ),
        (
            "final-2 Junker near-side dodge with impact spikes",
            SF_JUNKER_FINAL2,
        ),
        (
            "match-4 Dude side flip with pre-dodge jump pitch",
            SF_DUDE_MATCH4,
        ),
    ] {
        let events = run_captured_live_frames(frames);
        assert!(
            events.is_empty(),
            "{label} should not be credited as a speed flip, got {events:#?}"
        );
    }
}
