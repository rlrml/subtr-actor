use super::*;

fn rigid_body(position: glam::Vec3) -> boxcars::RigidBody {
    boxcars::RigidBody {
        sleeping: false,
        location: glam_to_vec(&position),
        rotation: boxcars::Quaternion {
            x: 0.0,
            y: 0.0,
            z: 0.0,
            w: 1.0,
        },
        linear_velocity: Some(glam_to_vec(&glam::Vec3::ZERO)),
        angular_velocity: Some(glam_to_vec(&glam::Vec3::ZERO)),
    }
}

fn ball(y: f32) -> BallFrameState {
    BallFrameState::Present(BallSample {
        rigid_body: rigid_body(glam::Vec3::new(0.0, y, BALL_RADIUS_Z)),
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

fn touch(
    frame_number: usize,
    time: f32,
    player_id: Option<PlayerId>,
    is_team_0: bool,
) -> TouchEvent {
    TouchEvent {
        touch_id: None,
        time,
        frame: frame_number,
        team_is_team_0: is_team_0,
        player: player_id,
        player_position: None,
        closest_approach_distance: Some(0.0),
        contact_local_ball_position: None,
        contact_local_hitbox_point: None,
        contact_world_hitbox_point: None,
        dodge_contact: false,
    }
}

fn touch_with_gap(
    frame_number: usize,
    time: f32,
    player_id: Option<PlayerId>,
    is_team_0: bool,
    contact_gap: f32,
) -> TouchEvent {
    TouchEvent {
        touch_id: None,
        closest_approach_distance: Some(contact_gap),
        contact_local_ball_position: None,
        contact_local_hitbox_point: None,
        contact_world_hitbox_point: None,
        ..touch(frame_number, time, player_id, is_team_0)
    }
}

fn update(
    calculator: &mut PassCalculator,
    frame: FrameInfo,
    ball: BallFrameState,
    touch_events: Vec<TouchEvent>,
) {
    update_with_context(
        calculator,
        frame,
        ball,
        touch_events,
        BackboardBounceState::default(),
        FiftyFiftyState::default(),
    );
}

fn update_with_context(
    calculator: &mut PassCalculator,
    frame: FrameInfo,
    ball: BallFrameState,
    touch_events: Vec<TouchEvent>,
    backboard_bounce_state: BackboardBounceState,
    fifty_fifty_state: FiftyFiftyState,
) {
    calculator
        .update(
            &frame,
            &ball,
            &PlayerFrameState::default(),
            &TouchState {
                touch_events,
                ..TouchState::default()
            },
            &backboard_bounce_state,
            &fifty_fifty_state,
            &LivePlayState::active_play(),
        )
        .unwrap();
}

fn backboard_bounce(
    frame_number: usize,
    time: f32,
    player: PlayerId,
    is_team_0: bool,
) -> BackboardBounceState {
    let event = BackboardBounceEvent {
        time,
        frame: frame_number,
        player,
        player_position: None,
        is_team_0,
    };
    BackboardBounceState {
        bounce_events: vec![event.clone()],
        last_bounce_event: Some(event),
    }
}

fn active_fifty_fifty(
    frame_number: usize,
    time: f32,
    team_zero_player: PlayerId,
    team_one_player: PlayerId,
) -> FiftyFiftyState {
    FiftyFiftyState {
        active_event: Some(ActiveFiftyFifty {
            start_time: time,
            start_frame: frame_number,
            last_touch_time: time,
            last_touch_frame: frame_number,
            is_kickoff: false,
            team_zero_player: Some(team_zero_player),
            team_one_player: Some(team_one_player),
            team_zero_touch_time: Some(time),
            team_zero_touch_frame: Some(frame_number),
            team_zero_dodge_contact: false,
            team_one_touch_time: Some(time),
            team_one_touch_frame: Some(frame_number),
            team_one_dodge_contact: false,
            team_zero_position: [0.0, 0.0, 0.0],
            team_one_position: [100.0, 0.0, 0.0],
            midpoint: [50.0, 0.0, 0.0],
            plane_normal: [1.0, 0.0, 0.0],
        }),
        resolved_events: Vec::new(),
        last_resolved_event: None,
    }
}

#[test]
fn counts_completed_teammate_pass_after_meaningful_ball_travel() {
    let passer = PlayerId::Steam(1);
    let receiver = PlayerId::Steam(2);
    let mut calculator = PassCalculator::new();

    update(
        &mut calculator,
        frame(10, 1.0),
        ball(0.0),
        vec![touch(10, 1.0, Some(passer.clone()), true)],
    );
    update(
        &mut calculator,
        frame(20, 2.0),
        ball(800.0),
        vec![touch(20, 2.0, Some(receiver.clone()), true)],
    );

    let passer_stats = calculator.player_stats().get(&passer).unwrap();
    let receiver_stats = calculator.player_stats().get(&receiver).unwrap();
    assert_eq!(passer_stats.completed_pass_count, 1);
    assert_eq!(receiver_stats.received_pass_count, 1);
    assert_eq!(calculator.team_zero_stats().completed_pass_count, 1);
    assert_eq!(calculator.events().len(), 1);
    assert_eq!(calculator.events()[0].ball_advance_distance, 800.0);
    assert_eq!(calculator.events()[0].pass_kind, PassKind::Direct);
}

#[test]
fn uses_latest_touch_as_pending_passer_when_aggregate_events_are_out_of_order() {
    let earlier_player = PlayerId::Steam(1);
    let latest_passer = PlayerId::Steam(2);
    let receiver = PlayerId::Steam(3);
    let mut calculator = PassCalculator::new();

    update(
        &mut calculator,
        frame(20, 2.0),
        ball(0.0),
        vec![
            touch(20, 2.0, Some(latest_passer.clone()), true),
            touch(10, 1.0, Some(earlier_player), true),
        ],
    );
    update(
        &mut calculator,
        frame(30, 3.0),
        ball(800.0),
        vec![touch(30, 3.0, Some(receiver.clone()), true)],
    );

    assert_eq!(calculator.events().len(), 1);
    let pass = &calculator.events()[0];
    assert_eq!(pass.passer, latest_passer);
    assert_eq!(pass.receiver, receiver);
    assert_eq!(pass.start_time, 2.0);
    assert_eq!(pass.time, 3.0);
}

#[test]
fn uses_best_contact_as_pending_passer_when_aggregate_events_have_same_timestamp() {
    let best_passer = PlayerId::Steam(1);
    let weaker_contact = PlayerId::Steam(2);
    let receiver = PlayerId::Steam(3);
    let mut calculator = PassCalculator::new();

    update(
        &mut calculator,
        frame(20, 2.0),
        ball(0.0),
        vec![
            touch_with_gap(20, 2.0, Some(best_passer.clone()), true, 0.0),
            touch_with_gap(20, 2.0, Some(weaker_contact), true, 20.0),
        ],
    );
    update(
        &mut calculator,
        frame(30, 3.0),
        ball(800.0),
        vec![touch(30, 3.0, Some(receiver.clone()), true)],
    );

    assert_eq!(calculator.events().len(), 1);
    let pass = &calculator.events()[0];
    assert_eq!(pass.passer, best_passer);
    assert_eq!(pass.receiver, receiver);
}

#[test]
fn ignores_short_teammate_touches() {
    let passer = PlayerId::Steam(1);
    let receiver = PlayerId::Steam(2);
    let mut calculator = PassCalculator::new();

    update(
        &mut calculator,
        frame(10, 1.0),
        ball(0.0),
        vec![touch(10, 1.0, Some(passer), true)],
    );
    update(
        &mut calculator,
        frame(11, 1.1),
        ball(120.0),
        vec![touch(11, 1.1, Some(receiver), true)],
    );

    assert!(calculator.events().is_empty());
    assert_eq!(calculator.team_zero_stats().completed_pass_count, 0);
}

#[test]
fn opponent_touch_breaks_pass_chain() {
    let passer = PlayerId::Steam(1);
    let receiver = PlayerId::Steam(2);
    let opponent = PlayerId::Steam(3);
    let mut calculator = PassCalculator::new();

    update(
        &mut calculator,
        frame(10, 1.0),
        ball(0.0),
        vec![touch(10, 1.0, Some(passer), true)],
    );
    update(
        &mut calculator,
        frame(15, 1.5),
        ball(500.0),
        vec![touch(15, 1.5, Some(opponent), false)],
    );
    update(
        &mut calculator,
        frame(20, 2.0),
        ball(1000.0),
        vec![touch(20, 2.0, Some(receiver), true)],
    );

    assert!(calculator.events().is_empty());
    assert_eq!(calculator.team_zero_stats().completed_pass_count, 0);
}

#[test]
fn ignores_passes_outside_duration_window() {
    let passer = PlayerId::Steam(1);
    let receiver = PlayerId::Steam(2);
    let mut calculator = PassCalculator::new();

    update(
        &mut calculator,
        frame(10, 1.0),
        ball(0.0),
        vec![touch(10, 1.0, Some(passer), true)],
    );
    update(
        &mut calculator,
        frame(60, 5.1),
        ball(1500.0),
        vec![touch(60, 5.1, Some(receiver), true)],
    );

    assert!(calculator.events().is_empty());
}

#[test]
fn counts_slow_layoff_within_extended_duration_window() {
    let passer = PlayerId::Steam(1);
    let receiver = PlayerId::Steam(2);
    let mut calculator = PassCalculator::new();

    update(
        &mut calculator,
        frame(10, 1.0),
        ball(0.0),
        vec![touch(10, 1.0, Some(passer), true)],
    );
    update(
        &mut calculator,
        frame(45, 4.49),
        ball(1500.0),
        vec![touch(45, 4.49, Some(receiver), true)],
    );

    assert_eq!(calculator.events().len(), 1);
}

#[test]
fn classifies_backboard_passes() {
    let passer = PlayerId::Steam(1);
    let receiver = PlayerId::Steam(2);
    let mut calculator = PassCalculator::new();

    update(
        &mut calculator,
        frame(10, 1.0),
        ball(0.0),
        vec![touch(10, 1.0, Some(passer.clone()), true)],
    );
    update_with_context(
        &mut calculator,
        frame(20, 2.0),
        ball(900.0),
        vec![touch(20, 2.0, Some(receiver), true)],
        backboard_bounce(15, 1.5, passer, true),
        FiftyFiftyState::default(),
    );

    assert_eq!(calculator.events().len(), 1);
    assert_eq!(calculator.events()[0].pass_kind, PassKind::Backboard);
}

#[test]
fn classifies_passes_from_fifty_fifty_touches() {
    let passer = PlayerId::Steam(1);
    let receiver = PlayerId::Steam(2);
    let opponent = PlayerId::Steam(3);
    let mut calculator = PassCalculator::new();

    update_with_context(
        &mut calculator,
        frame(10, 1.0),
        ball(0.0),
        vec![touch(10, 1.0, Some(passer.clone()), true)],
        BackboardBounceState::default(),
        active_fifty_fifty(10, 1.0, passer, opponent),
    );
    update(
        &mut calculator,
        frame(20, 2.0),
        ball(900.0),
        vec![touch(20, 2.0, Some(receiver), true)],
    );

    assert_eq!(calculator.events().len(), 1);
    assert_eq!(calculator.events()[0].pass_kind, PassKind::FiftyFifty);
}

#[test]
fn classifies_fifty_fifty_backboard_passes() {
    let passer = PlayerId::Steam(1);
    let receiver = PlayerId::Steam(2);
    let opponent = PlayerId::Steam(3);
    let mut calculator = PassCalculator::new();

    update_with_context(
        &mut calculator,
        frame(10, 1.0),
        ball(0.0),
        vec![touch(10, 1.0, Some(passer.clone()), true)],
        BackboardBounceState::default(),
        active_fifty_fifty(10, 1.0, passer.clone(), opponent),
    );
    update_with_context(
        &mut calculator,
        frame(20, 2.0),
        ball(900.0),
        vec![touch(20, 2.0, Some(receiver), true)],
        backboard_bounce(15, 1.5, passer, true),
        FiftyFiftyState::default(),
    );

    assert_eq!(calculator.events().len(), 1);
    assert_eq!(
        calculator.events()[0].pass_kind,
        PassKind::FiftyFiftyBackboard
    );
}

fn recorded_car(id: u64, position: [f32; 3], velocity: [f32; 3]) -> PlayerSample {
    PlayerSample {
        player_id: PlayerId::Steam(id),
        is_team_0: true,
        hitbox: default_car_hitbox(),
        rigid_body: Some(boxcars::RigidBody {
            linear_velocity: Some(glam_to_vec(&glam::Vec3::from_array(velocity))),
            ..rigid_body(glam::Vec3::from_array(position))
        }),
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

fn recorded_ball(position: [f32; 3], velocity: [f32; 3]) -> BallFrameState {
    BallFrameState::Present(BallSample {
        rigid_body: boxcars::RigidBody {
            linear_velocity: Some(glam_to_vec(&glam::Vec3::from_array(velocity))),
            ..rigid_body(glam::Vec3::from_array(position))
        },
    })
}

// Live capture final-2 at 120 Hz with the parked car 0. The ball rolls into the parked car
// at frame 24037 and then on toward teammate 5, who touches it at frame 24329.
/// Frame, time, ball position, ball velocity, car position, car velocity.
type RecordedFrame = (usize, f32, [f32; 3], [f32; 3], [f32; 3], [f32; 3]);

#[allow(clippy::excessive_precision)]
#[rustfmt::skip]
const IDLE_PASSER_FRAMES: &[RecordedFrame] = &[
    (23988, 208.4746, [-2891.02, -3908.37, 93.14], [322.86, 409.78, 0.00], [-3072.47, -4497.45, 16.99], [0.00, 0.00, 0.52]),
    (23989, 208.4829, [-2888.33, -3904.95, 93.14], [322.80, 409.70, 0.00], [-3072.47, -4497.45, 16.99], [0.00, 0.00, 0.52]),
    (23990, 208.4913, [-2885.64, -3901.55, 93.14], [322.74, 409.62, 0.00], [-3072.47, -4497.45, 16.99], [0.00, 0.00, 0.52]),
    (23991, 208.4996, [-2882.95, -3898.14, 93.14], [322.68, 409.54, 0.00], [-3072.47, -4497.45, 16.99], [0.00, 0.00, 0.52]),
    (23992, 208.5079, [-2880.26, -3894.72, 93.14], [322.62, 409.46, 0.00], [-3072.47, -4497.45, 16.99], [0.00, 0.00, 0.52]),
    (23993, 208.5163, [-2877.57, -3891.31, 93.14], [322.56, 409.38, 0.00], [-3072.47, -4497.45, 16.99], [0.00, 0.00, 0.52]),
    (23994, 208.5246, [-2883.26, -3898.10, 92.55], [-658.61, -1082.65, 28.97], [-3072.47, -4497.45, 16.99], [0.00, 0.00, 0.52]),
    (23995, 208.5329, [-2890.99, -3909.88, 92.46], [-832.70, -1347.37, 29.50], [-3072.47, -4497.45, 16.99], [0.00, 0.00, 0.52]),
    (23996, 208.5454, [-2901.53, -3926.88, 92.70], [-832.37, -1346.85, 21.35], [-3072.47, -4497.45, 16.99], [0.00, 0.00, 0.52]),
    (23997, 208.5538, [-2908.47, -3938.10, 92.83], [-832.15, -1346.50, 15.92], [-3072.47, -4497.45, 16.99], [0.00, 0.00, 0.52]),
    (23998, 208.5621, [-2915.40, -3949.32, 92.92], [-831.93, -1346.15, 10.50], [-3072.47, -4497.45, 16.99], [0.00, 0.00, 0.52]),
    (23999, 208.5704, [-2922.33, -3960.54, 92.96], [-831.71, -1345.80, 5.08], [-3072.47, -4497.45, 16.99], [0.00, 0.00, 0.52]),
    (24000, 208.5788, [-2929.26, -3971.74, 92.97], [-831.25, -1345.05, 1.01], [-3072.47, -4497.45, 16.99], [0.00, 0.00, 0.52]),
    (24001, 208.5871, [-2936.18, -3982.94, 92.97], [-830.24, -1343.38, 0.00], [-3072.47, -4497.45, 16.99], [0.00, 0.00, 0.52]),
    (24002, 208.5954, [-2943.08, -3994.12, 92.97], [-829.05, -1341.41, 0.00], [-3072.47, -4497.45, 16.99], [0.00, 0.00, 0.52]),
    (24003, 208.6037, [-2949.98, -4005.28, 92.97], [-827.86, -1339.44, 0.00], [-3072.47, -4497.45, 16.99], [0.00, 0.00, 0.52]),
    (24004, 208.6121, [-2956.87, -4016.42, 92.97], [-826.67, -1337.47, 0.00], [-3072.47, -4497.45, 16.99], [0.00, 0.00, 0.52]),
    (24005, 208.6204, [-2963.74, -4027.55, 92.97], [-825.48, -1335.50, 0.00], [-3072.47, -4497.45, 16.99], [0.00, 0.00, 0.52]),
    (24006, 208.6287, [-2970.61, -4038.66, 92.97], [-824.29, -1333.53, 0.00], [-3072.47, -4497.45, 16.99], [0.00, 0.00, 0.52]),
    (24007, 208.6371, [-2977.47, -4049.76, 92.97], [-823.10, -1331.56, 0.00], [-3072.47, -4497.45, 16.99], [0.00, 0.00, 0.52]),
    (24008, 208.6454, [-2984.31, -4060.84, 92.97], [-821.91, -1329.60, 0.00], [-3072.47, -4497.45, 16.99], [0.00, 0.00, 0.52]),
    (24009, 208.6537, [-2991.15, -4071.91, 92.97], [-820.72, -1327.63, 0.00], [-3072.47, -4497.45, 16.99], [0.00, 0.00, 0.52]),
    (24010, 208.6621, [-2997.98, -4082.95, 92.97], [-819.53, -1325.67, 0.00], [-3072.47, -4497.45, 16.99], [0.00, 0.00, 0.52]),
    (24011, 208.6704, [-3004.79, -4093.99, 92.97], [-818.34, -1323.71, 0.00], [-3072.47, -4497.45, 16.99], [0.00, 0.00, 0.52]),
    (24012, 208.6787, [-3011.60, -4105.01, 92.97], [-817.15, -1321.75, 0.00], [-3072.47, -4497.45, 16.99], [0.00, 0.00, 0.52]),
    (24013, 208.6871, [-3018.40, -4116.00, 92.97], [-815.96, -1319.79, 0.00], [-3072.47, -4497.45, 16.99], [0.00, 0.00, 0.52]),
    (24014, 208.6954, [-3025.19, -4126.99, 92.97], [-814.77, -1317.83, 0.00], [-3072.47, -4497.45, 16.99], [0.00, 0.00, 0.52]),
    (24015, 208.7037, [-3031.96, -4137.95, 92.97], [-813.58, -1315.87, 0.00], [-3072.47, -4497.45, 16.99], [0.00, 0.00, 0.52]),
    (24016, 208.7121, [-3038.73, -4148.90, 92.97], [-812.39, -1313.91, 0.00], [-3072.47, -4497.45, 16.99], [0.00, 0.00, 0.52]),
    (24017, 208.7204, [-3045.49, -4159.83, 92.97], [-811.20, -1311.95, 0.00], [-3072.47, -4497.45, 16.99], [0.00, 0.00, 0.52]),
    (24018, 208.7287, [-3052.24, -4170.75, 92.97], [-810.01, -1309.99, 0.00], [-3072.47, -4497.45, 16.99], [0.00, 0.00, 0.52]),
    (24019, 208.7370, [-3058.97, -4181.65, 92.97], [-808.82, -1308.03, 0.00], [-3072.47, -4497.45, 16.99], [0.00, 0.00, 0.52]),
    (24020, 208.7454, [-3065.70, -4192.53, 92.97], [-807.63, -1306.07, 0.00], [-3072.47, -4497.45, 16.99], [0.00, 0.00, 0.52]),
    (24021, 208.7537, [-3072.42, -4203.40, 92.97], [-806.44, -1304.11, 0.00], [-3072.47, -4497.45, 16.99], [0.00, 0.00, 0.52]),
    (24022, 208.7620, [-3079.12, -4214.26, 92.97], [-805.25, -1302.15, 0.00], [-3072.47, -4497.45, 16.99], [0.00, 0.00, 0.52]),
    (24023, 208.7704, [-3085.82, -4225.09, 92.97], [-804.06, -1300.19, 0.00], [-3072.47, -4497.45, 16.99], [0.00, 0.00, 0.52]),
    (24024, 208.7787, [-3092.51, -4235.91, 92.97], [-802.87, -1298.23, 0.00], [-3072.47, -4497.45, 16.99], [0.00, 0.00, 0.52]),
    (24025, 208.7870, [-3099.18, -4246.71, 92.97], [-801.68, -1296.27, 0.00], [-3072.47, -4497.45, 16.99], [0.00, 0.00, 0.52]),
    (24026, 208.7954, [-3105.85, -4257.50, 92.97], [-800.49, -1294.31, 0.00], [-3072.47, -4497.45, 16.99], [0.00, 0.00, 0.52]),
    (24027, 208.8037, [-3112.51, -4268.27, 92.97], [-799.30, -1292.35, 0.00], [-3072.47, -4497.45, 16.99], [0.00, 0.00, 0.52]),
    (24028, 208.8120, [-3119.15, -4279.02, 92.97], [-798.11, -1290.39, 0.00], [-3072.47, -4497.45, 16.99], [0.00, 0.00, 0.52]),
    (24029, 208.8204, [-3125.79, -4289.76, 92.97], [-796.92, -1288.43, 0.00], [-3072.47, -4497.45, 16.99], [0.00, 0.00, 0.52]),
    (24030, 208.8287, [-3132.42, -4300.49, 92.97], [-795.74, -1286.48, 0.00], [-3072.47, -4497.45, 16.99], [0.00, 0.00, 0.52]),
    (24031, 208.8370, [-3139.03, -4311.19, 92.97], [-794.56, -1284.54, 0.00], [-3072.47, -4497.45, 16.99], [0.00, 0.00, 0.52]),
    (24032, 208.8454, [-3145.64, -4321.88, 92.97], [-793.38, -1282.59, 0.00], [-3072.47, -4497.45, 16.99], [0.00, 0.00, 0.52]),
    (24033, 208.8537, [-3152.24, -4332.55, 92.97], [-792.20, -1280.63, 0.00], [-3072.47, -4497.45, 16.99], [0.00, 0.00, 0.52]),
    (24034, 208.8620, [-3158.83, -4343.21, 92.97], [-791.02, -1278.68, 0.00], [-3072.47, -4497.45, 16.99], [0.00, 0.00, 0.52]),
    (24035, 208.8703, [-3165.41, -4353.85, 92.97], [-789.84, -1276.73, 0.00], [-3072.47, -4497.45, 16.99], [0.00, 0.00, 0.52]),
    (24036, 208.8787, [-3171.99, -4364.47, 92.97], [-788.66, -1274.79, 0.00], [-3072.47, -4497.45, 16.99], [0.00, 0.00, 0.52]),
    (24037, 208.8870, [-3178.42, -4374.15, 93.12], [-770.72, -1160.46, 18.17], [-3072.49, -4497.60, 16.97], [-2.85, -18.82, -2.82]),
    (24038, 208.8953, [-3185.93, -4379.94, 94.16], [-1199.85, -220.43, 261.39], [-3072.57, -4498.04, 16.92], [-8.84, -52.41, -5.56]),
    (24039, 208.9037, [-3195.93, -4381.78, 96.29], [-1199.54, -220.37, 255.90], [-3072.67, -4498.43, 16.95], [-13.12, -47.55, 3.19]),
    (24040, 208.9120, [-3205.92, -4383.62, 98.38], [-1199.23, -220.31, 250.41], [-3072.84, -4498.76, 17.02], [-20.81, -39.60, 8.30]),
    (24041, 208.9203, [-3215.91, -4385.45, 100.42], [-1198.92, -220.25, 244.93], [-3073.05, -4499.05, 17.09], [-24.40, -34.38, 8.97]),
    (24042, 208.9287, [-3225.90, -4387.28, 102.41], [-1198.61, -220.19, 239.45], [-3073.24, -4499.32, 17.15], [-22.79, -33.03, 7.13]),
    (24043, 208.9370, [-3235.89, -4389.11, 104.37], [-1198.30, -220.13, 233.97], [-3073.42, -4499.59, 17.19], [-21.93, -31.48, 4.41]),
    (24044, 208.9453, [-3245.87, -4390.94, 106.27], [-1197.99, -220.07, 228.49], [-3073.60, -4499.85, 17.20], [-20.90, -30.25, 2.26]),
    (24045, 208.9537, [-3255.85, -4392.77, 108.12], [-1197.68, -220.01, 223.01], [-3073.77, -4500.09, 17.21], [-19.96, -29.07, 0.57]),
    (24046, 208.9620, [-3265.83, -4394.60, 109.94], [-1197.37, -219.95, 217.53], [-3073.92, -4500.32, 17.21], [-19.10, -27.90, -0.80]),
    (24047, 208.9703, [-3275.80, -4396.44, 111.70], [-1197.06, -219.89, 212.05], [-3074.07, -4500.55, 17.19], [-18.28, -26.77, -1.85]),
    (24048, 208.9787, [-3285.78, -4398.27, 113.43], [-1196.75, -219.83, 206.58], [-3074.22, -4500.76, 17.17], [-17.51, -25.68, -2.61]),
    (24049, 208.9870, [-3295.74, -4400.10, 115.10], [-1196.44, -219.77, 201.11], [-3074.36, -4500.97, 17.15], [-16.77, -24.63, -3.09]),
    (24050, 208.9953, [-3305.72, -4401.93, 116.73], [-1196.13, -219.71, 195.64], [-3074.50, -4501.17, 17.12], [-16.06, -23.63, -3.33]),
    (24051, 209.0036, [-3315.68, -4403.76, 118.32], [-1195.82, -219.65, 190.17], [-3074.62, -4501.35, 17.09], [-15.40, -22.66, -3.36]),
    (24052, 209.0120, [-3325.64, -4405.59, 119.86], [-1195.51, -219.59, 184.70], [-3074.74, -4501.53, 17.06], [-14.77, -21.74, -3.22]),
    (24053, 209.0203, [-3335.60, -4407.42, 121.36], [-1195.20, -219.53, 179.23], [-3074.86, -4501.71, 17.03], [-14.17, -20.86, -2.95]),
    (24054, 209.0286, [-3345.57, -4409.25, 122.80], [-1194.89, -219.47, 173.76], [-3074.97, -4501.88, 17.01], [-13.61, -20.03, -2.60]),
    (24055, 209.0370, [-3355.52, -4411.08, 124.20], [-1194.58, -219.41, 168.29], [-3075.08, -4502.04, 16.99], [-13.08, -19.23, -2.20]),
    (24056, 209.0453, [-3365.47, -4412.91, 125.56], [-1194.27, -219.35, 162.83], [-3075.18, -4502.19, 16.98], [-12.57, -18.48, -1.78]),
    (24057, 209.0536, [-3375.42, -4414.74, 126.87], [-1193.96, -219.29, 157.37], [-3075.28, -4502.34, 16.97], [-12.10, -17.77, -1.35]),
    (24058, 209.0620, [-3385.37, -4416.57, 128.14], [-1193.65, -219.23, 151.91], [-3075.38, -4502.48, 16.96], [-11.65, -17.10, -0.94]),
    (24059, 209.0703, [-3395.32, -4418.40, 129.36], [-1193.34, -219.17, 146.45], [-3075.47, -4502.62, 16.95], [-11.22, -16.47, -0.56]),
    (24060, 209.0786, [-3405.26, -4420.23, 130.54], [-1193.03, -219.11, 140.99], [-3075.56, -4502.75, 16.95], [-10.81, -15.86, -0.23]),
    (24061, 209.0870, [-3415.20, -4422.05, 131.67], [-1192.72, -219.05, 135.53], [-3075.65, -4502.87, 16.95], [-10.43, -15.28, 0.06]),
    (24062, 209.0953, [-3425.14, -4423.87, 132.75], [-1192.41, -218.99, 130.07], [-3075.73, -4502.99, 16.95], [-10.05, -14.73, 0.30]),
    (24063, 209.1036, [-3433.16, -4424.27, 135.65], [-972.87, -57.89, 332.04], [-3075.81, -4503.11, 16.95], [-9.70, -14.21, 0.49]),
    (24064, 209.1120, [-3437.78, -4422.15, 141.78], [-571.66, 236.66, 705.88], [-3075.89, -4503.22, 16.96], [-9.36, -13.71, 0.64]),
];

#[test]
fn ball_deflecting_off_a_parked_car_is_not_its_pass() {
    let parked = PlayerId::Steam(0);
    let receiver = PlayerId::Steam(5);
    let mut calculator = PassCalculator::new();
    let mut previous_time = None;
    for &(frame_number, time, ball_position, ball_velocity, car_position, car_velocity) in
        IDLE_PASSER_FRAMES
    {
        let touches = if frame_number == 24037 {
            vec![touch(frame_number, time, Some(parked.clone()), true)]
        } else {
            Vec::new()
        };
        calculator
            .update(
                &FrameInfo {
                    frame_number,
                    time,
                    dt: previous_time.map_or(0.0, |previous| time - previous),
                    seconds_remaining: None,
                },
                &recorded_ball(ball_position, ball_velocity),
                &PlayerFrameState {
                    players: vec![recorded_car(0, car_position, car_velocity)],
                },
                &TouchState {
                    touch_events: touches,
                    ..TouchState::default()
                },
                &BackboardBounceState::default(),
                &FiftyFiftyState::default(),
                &LivePlayState::active_play(),
            )
            .unwrap();
        previous_time = Some(time);
    }
    update(
        &mut calculator,
        frame(24329, 211.3781),
        recorded_ball([-3885.89, -3457.82, 101.34], [0.0; 3]),
        vec![touch(24329, 211.3781, Some(receiver), true)],
    );

    assert!(calculator.events().is_empty(), "{:?}", calculator.events());
}
