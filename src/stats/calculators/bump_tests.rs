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

fn player(id: u64, is_team_0: bool, position: glam::Vec3, velocity: glam::Vec3) -> PlayerSample {
    PlayerSample {
        player_id: boxcars::RemoteId::Steam(id),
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

fn frame(frame_number: usize, time: f32) -> FrameInfo {
    FrameInfo {
        frame_number,
        time,
        dt: 0.1,
        seconds_remaining: None,
    }
}

fn active_fifty_fifty(team_zero_player: PlayerId, team_one_player: PlayerId) -> FiftyFiftyState {
    FiftyFiftyState {
        active_event: Some(ActiveFiftyFifty {
            start_time: 0.0,
            start_frame: 0,
            last_touch_time: 0.1,
            last_touch_frame: 1,
            is_kickoff: false,
            team_zero_player: Some(team_zero_player),
            team_one_player: Some(team_one_player),
            team_zero_touch_time: Some(0.0),
            team_zero_touch_frame: Some(0),
            team_zero_dodge_contact: false,
            team_one_touch_time: Some(0.0),
            team_one_touch_frame: Some(0),
            team_one_dodge_contact: false,
            team_zero_position: [100.0, 0.0, 17.0],
            team_one_position: [280.0, 0.0, 17.0],
            midpoint: [190.0, 0.0, 17.0],
            plane_normal: [1.0, 0.0, 0.0],
        }),
        ..FiftyFiftyState::default()
    }
}

fn players(players: Vec<PlayerSample>) -> PlayerFrameState {
    PlayerFrameState { players }
}

#[test]
fn bump_detector_credits_player_with_clear_directional_impulse() {
    let mut calculator = BumpCalculator::new();
    let initiator_id = boxcars::RemoteId::Steam(1);
    let victim_id = boxcars::RemoteId::Steam(2);

    calculator
        .update(
            &frame(0, 0.0),
            &players(vec![
                player(
                    1,
                    true,
                    glam::Vec3::new(0.0, 0.0, 17.0),
                    glam::Vec3::new(1200.0, 0.0, 0.0),
                ),
                player(
                    2,
                    false,
                    glam::Vec3::new(260.0, 0.0, 17.0),
                    glam::Vec3::ZERO,
                ),
            ]),
            &FrameEventsState::default(),
            &LivePlayState::active_play(),
        )
        .unwrap();

    calculator
        .update(
            &frame(1, 0.1),
            &players(vec![
                player(
                    1,
                    true,
                    glam::Vec3::new(120.0, 0.0, 17.0),
                    glam::Vec3::new(650.0, 0.0, 0.0),
                ),
                player(
                    2,
                    false,
                    glam::Vec3::new(245.0, 0.0, 17.0),
                    glam::Vec3::new(700.0, 0.0, 0.0),
                ),
            ]),
            &FrameEventsState::default(),
            &LivePlayState::active_play(),
        )
        .unwrap();

    assert_eq!(calculator.events().len(), 1);
    let event = &calculator.events()[0];
    assert_eq!(event.initiator, initiator_id);
    assert_eq!(event.victim, victim_id);
    assert!(!event.is_team_bump);
    assert!(event.confidence > 0.4);

    assert_eq!(
        calculator
            .player_stats()
            .get(&boxcars::RemoteId::Steam(1))
            .unwrap()
            .bumps_inflicted,
        1
    );
    assert_eq!(
        calculator
            .player_stats()
            .get(&boxcars::RemoteId::Steam(2))
            .unwrap()
            .bumps_taken,
        1
    );
    assert_eq!(calculator.team_zero_stats().bumps_inflicted, 1);
}

#[test]
fn bump_detector_requires_clear_victim_impulse() {
    let mut calculator = BumpCalculator::new();

    calculator
        .update(
            &frame(0, 0.0),
            &players(vec![
                player(
                    1,
                    true,
                    glam::Vec3::new(0.0, 0.0, 17.0),
                    glam::Vec3::new(1000.0, 0.0, 0.0),
                ),
                player(
                    2,
                    false,
                    glam::Vec3::new(260.0, 0.0, 17.0),
                    glam::Vec3::ZERO,
                ),
            ]),
            &FrameEventsState::default(),
            &LivePlayState::active_play(),
        )
        .unwrap();

    calculator
        .update(
            &frame(1, 0.1),
            &players(vec![
                player(
                    1,
                    true,
                    glam::Vec3::new(100.0, 0.0, 17.0),
                    glam::Vec3::new(800.0, 0.0, 0.0),
                ),
                player(
                    2,
                    false,
                    glam::Vec3::new(235.0, 0.0, 17.0),
                    glam::Vec3::new(150.0, 0.0, 0.0),
                ),
            ]),
            &FrameEventsState::default(),
            &LivePlayState::active_play(),
        )
        .unwrap();

    assert!(calculator.events().is_empty());
    assert!(calculator.player_stats().is_empty());
}

#[test]
fn bump_detector_credits_clear_victim_impulse_without_sampled_initiator_slowdown() {
    let mut calculator = BumpCalculator::new();
    let initiator_id = boxcars::RemoteId::Steam(1);
    let victim_id = boxcars::RemoteId::Steam(2);

    calculator
        .update(
            &frame(0, 0.0),
            &players(vec![
                player(
                    1,
                    true,
                    glam::Vec3::new(0.0, 0.0, 17.0),
                    glam::Vec3::new(1200.0, 0.0, 0.0),
                ),
                player(
                    2,
                    false,
                    glam::Vec3::new(260.0, 0.0, 17.0),
                    glam::Vec3::ZERO,
                ),
            ]),
            &FrameEventsState::default(),
            &LivePlayState::active_play(),
        )
        .unwrap();

    calculator
        .update(
            &frame(1, 0.1),
            &players(vec![
                player(
                    1,
                    true,
                    glam::Vec3::new(120.0, 0.0, 17.0),
                    glam::Vec3::new(1200.0, 0.0, 0.0),
                ),
                player(
                    2,
                    false,
                    glam::Vec3::new(245.0, 0.0, 17.0),
                    glam::Vec3::new(700.0, 0.0, 0.0),
                ),
            ]),
            &FrameEventsState::default(),
            &LivePlayState::active_play(),
        )
        .unwrap();

    assert_eq!(calculator.events().len(), 1);
    let event = &calculator.events()[0];
    assert_eq!(event.initiator, initiator_id);
    assert_eq!(event.victim, victim_id);
    assert!(event.victim_impulse >= BUMP_MIN_VICTIM_IMPULSE);
    assert!(event.closing_speed >= BUMP_MIN_CLOSING_SPEED);
}

#[test]
fn bump_detector_rejects_center_near_cars_with_separated_hitboxes() {
    let mut calculator = BumpCalculator::new();

    calculator
        .update(
            &frame(0, 0.0),
            &players(vec![
                player(
                    1,
                    true,
                    glam::Vec3::new(0.0, 0.0, 17.0),
                    glam::Vec3::new(1200.0, 0.0, 0.0),
                ),
                player(
                    2,
                    false,
                    glam::Vec3::new(260.0, 0.0, 17.0),
                    glam::Vec3::ZERO,
                ),
            ]),
            &FrameEventsState::default(),
            &LivePlayState::active_play(),
        )
        .unwrap();

    calculator
        .update(
            &frame(1, 0.1),
            &players(vec![
                player(
                    1,
                    true,
                    glam::Vec3::new(120.0, 0.0, 17.0),
                    glam::Vec3::new(650.0, 0.0, 0.0),
                ),
                player(
                    2,
                    false,
                    glam::Vec3::new(300.0, 0.0, 17.0),
                    glam::Vec3::new(700.0, 0.0, 0.0),
                ),
            ]),
            &FrameEventsState::default(),
            &LivePlayState::active_play(),
        )
        .unwrap();

    assert!(calculator.events().is_empty());
    assert!(calculator.player_stats().is_empty());
}

#[test]
fn bump_detector_suppresses_active_fifty_fifty_pair() {
    let mut calculator = BumpCalculator::new();
    let initiator_id = boxcars::RemoteId::Steam(1);
    let victim_id = boxcars::RemoteId::Steam(2);

    calculator
        .update_with_fifty_fifty_state(
            &frame(0, 0.0),
            &players(vec![
                player(
                    1,
                    true,
                    glam::Vec3::new(0.0, 0.0, 17.0),
                    glam::Vec3::new(1200.0, 0.0, 0.0),
                ),
                player(
                    2,
                    false,
                    glam::Vec3::new(260.0, 0.0, 17.0),
                    glam::Vec3::ZERO,
                ),
            ]),
            &FrameEventsState::default(),
            &active_fifty_fifty(initiator_id.clone(), victim_id.clone()),
            &LivePlayState::active_play(),
        )
        .unwrap();

    calculator
        .update_with_fifty_fifty_state(
            &frame(1, 0.1),
            &players(vec![
                player(
                    1,
                    true,
                    glam::Vec3::new(120.0, 0.0, 17.0),
                    glam::Vec3::new(650.0, 0.0, 0.0),
                ),
                player(
                    2,
                    false,
                    glam::Vec3::new(245.0, 0.0, 17.0),
                    glam::Vec3::new(700.0, 0.0, 0.0),
                ),
            ]),
            &FrameEventsState::default(),
            &active_fifty_fifty(initiator_id, victim_id),
            &LivePlayState::active_play(),
        )
        .unwrap();

    assert!(calculator.events().is_empty());
    assert!(calculator.player_stats().is_empty());
}

#[test]
fn bump_detector_ignores_ambiguous_or_weak_contacts() {
    let mut calculator = BumpCalculator::new();

    calculator
        .update(
            &frame(0, 0.0),
            &players(vec![
                player(
                    1,
                    true,
                    glam::Vec3::new(0.0, 0.0, 17.0),
                    glam::Vec3::new(200.0, 0.0, 0.0),
                ),
                player(
                    2,
                    false,
                    glam::Vec3::new(240.0, 0.0, 17.0),
                    glam::Vec3::new(-200.0, 0.0, 0.0),
                ),
            ]),
            &FrameEventsState::default(),
            &LivePlayState::active_play(),
        )
        .unwrap();

    calculator
        .update(
            &frame(1, 0.1),
            &players(vec![
                player(
                    1,
                    true,
                    glam::Vec3::new(20.0, 0.0, 17.0),
                    glam::Vec3::new(120.0, 0.0, 0.0),
                ),
                player(
                    2,
                    false,
                    glam::Vec3::new(220.0, 0.0, 17.0),
                    glam::Vec3::new(-120.0, 0.0, 0.0),
                ),
            ]),
            &FrameEventsState::default(),
            &LivePlayState::active_play(),
        )
        .unwrap();

    assert!(calculator.events().is_empty());
    assert!(calculator.player_stats().is_empty());
}

#[test]
fn bump_detector_suppresses_same_pair_repeats() {
    let mut calculator = BumpCalculator::new();

    let samples = [
        (
            glam::Vec3::new(0.0, 0.0, 17.0),
            glam::Vec3::new(1200.0, 0.0, 0.0),
            glam::Vec3::new(260.0, 0.0, 17.0),
            glam::Vec3::ZERO,
        ),
        (
            glam::Vec3::new(120.0, 0.0, 17.0),
            glam::Vec3::new(1200.0, 0.0, 0.0),
            glam::Vec3::new(245.0, 0.0, 17.0),
            glam::Vec3::new(700.0, 0.0, 0.0),
        ),
        (
            glam::Vec3::new(240.0, 0.0, 17.0),
            glam::Vec3::new(650.0, 0.0, 0.0),
            glam::Vec3::new(365.0, 0.0, 17.0),
            glam::Vec3::new(1400.0, 0.0, 0.0),
        ),
    ];

    for (
        frame_number,
        (initiator_position, initiator_velocity, victim_position, victim_velocity),
    ) in samples.into_iter().enumerate()
    {
        calculator
            .update(
                &frame(frame_number, frame_number as f32 * 0.1),
                &players(vec![
                    player(1, true, initiator_position, initiator_velocity),
                    player(2, false, victim_position, victim_velocity),
                ]),
                &FrameEventsState::default(),
                &LivePlayState::active_play(),
            )
            .unwrap();
    }

    assert_eq!(calculator.events().len(), 1);
}

#[test]
fn bump_stats_accumulator_derives_summaries_from_events() {
    let events = vec![
        BumpEvent {
            time: 1.0,
            frame: 10,
            initiator: boxcars::RemoteId::Steam(1),
            victim: boxcars::RemoteId::Steam(2),
            initiator_is_team_0: true,
            victim_is_team_0: false,
            is_team_bump: false,
            strength: 800.0,
            confidence: 0.75,
            contact_distance: 120.0,
            closing_speed: 900.0,
            victim_impulse: 500.0,
            initiator_position: [0.0, 0.0, 17.0],
            victim_position: [150.0, 0.0, 17.0],
        },
        BumpEvent {
            time: 2.0,
            frame: 20,
            initiator: boxcars::RemoteId::Steam(1),
            victim: boxcars::RemoteId::Steam(3),
            initiator_is_team_0: true,
            victim_is_team_0: true,
            is_team_bump: true,
            strength: 1000.0,
            confidence: 0.8,
            contact_distance: 110.0,
            closing_speed: 950.0,
            victim_impulse: 600.0,
            initiator_position: [0.0, 0.0, 17.0],
            victim_position: [150.0, 0.0, 17.0],
        },
    ];

    let stats = BumpStatsAccumulator::from_events(&events);
    let initiator_stats = stats
        .player_stats()
        .get(&boxcars::RemoteId::Steam(1))
        .expect("initiator should have derived stats");
    assert_eq!(initiator_stats.bumps_inflicted, 2);
    assert_eq!(initiator_stats.team_bumps_inflicted, 1);
    assert_eq!(initiator_stats.last_bump_time, Some(2.0));
    assert_eq!(initiator_stats.last_bump_frame, Some(20));
    assert_eq!(initiator_stats.last_bump_strength, Some(1000.0));
    assert_eq!(initiator_stats.max_bump_strength, 1000.0);
    assert_eq!(initiator_stats.cumulative_bump_strength, 1800.0);
    assert_eq!(initiator_stats.average_bump_strength(), 900.0);

    assert_eq!(
        stats
            .player_stats()
            .get(&boxcars::RemoteId::Steam(2))
            .expect("first victim should have derived stats")
            .bumps_taken,
        1
    );
    assert_eq!(
        stats
            .player_stats()
            .get(&boxcars::RemoteId::Steam(3))
            .expect("team-bump victim should have derived stats")
            .team_bumps_taken,
        1
    );
    assert_eq!(stats.team_zero_stats().bumps_inflicted, 2);
    assert_eq!(stats.team_zero_stats().team_bumps_inflicted, 1);
    assert_eq!(stats.team_one_stats().bumps_inflicted, 0);
}

type RecordedCar = (u64, [f32; 3], [f32; 4], [f32; 3], [f32; 3]);

// Live capture soak-1 at 120 Hz: car 3 (orange) drives into car 2 (blue). The
// collision qualified in one direction on frame 11324 and in the other on 11325.
#[allow(clippy::excessive_precision)]
const LIVE_HEAD_ON_COLLISION: &[(usize, f32, [RecordedCar; 2])] = &[
    (
        11320,
        96.787050,
        [
            (
                2,
                [3859.449, 3064.690, 44.077],
                [-0.068, -0.018, 0.907, 0.415],
                [-618.652, 1268.454, -29.948],
                [-54.400, 35.541, 211.828],
            ),
            (
                3,
                [3786.632, 3312.367, 84.311],
                [0.273, -0.133, -0.467, 0.830],
                [773.962, -1845.498, 193.852],
                [304.837, -457.455, -17.300],
            ),
        ],
    ),
    (
        11321,
        96.795380,
        [
            (
                2,
                [3854.276, 3075.260, 43.882],
                [-0.067, -0.016, 0.911, 0.407],
                [-620.323, 1268.740, -23.328],
                [-52.929, 34.248, 208.542],
            ),
            (
                3,
                [3793.082, 3296.989, 85.879],
                [0.300, -0.146, -0.463, 0.821],
                [773.662, -1845.018, 188.452],
                [303.786, -458.222, -15.438],
            ),
        ],
    ),
    (
        11322,
        96.803710,
        [
            (
                2,
                [3849.093, 3085.834, 43.740],
                [-0.067, -0.014, 0.914, 0.400],
                [-621.964, 1269.046, -16.705],
                [-51.491, 33.016, 205.307],
            ),
            (
                3,
                [3799.530, 3281.618, 87.404],
                [0.325, -0.160, -0.458, 0.812],
                [773.362, -1844.538, 183.051],
                [302.949, -458.820, -14.149],
            ),
        ],
    ),
    (
        11323,
        96.812040,
        [
            (
                2,
                [3843.897, 3096.414, 43.655],
                [-0.066, -0.012, 0.918, 0.392],
                [-623.575, 1269.375, -10.074],
                [-50.090, 31.844, 202.119],
            ),
            (
                3,
                [3805.970, 3266.250, 88.882],
                [0.351, -0.173, -0.453, 0.801],
                [773.062, -1844.061, 177.651],
                [302.287, -459.284, -13.261],
            ),
        ],
    ),
    (
        11324,
        96.820370,
        [
            (
                2,
                [3838.382, 3106.563, 43.065],
                [-0.070, -0.005, 0.922, 0.380],
                [-642.773, 1241.124, -37.855],
                [-156.717, -3.912, 246.590],
            ),
            (
                3,
                [3812.712, 3251.321, 90.875],
                [0.373, -0.188, -0.443, 0.794],
                [606.135, -1440.529, 205.063],
                [212.083, -474.099, 53.648],
            ),
        ],
    ),
    (
        11325,
        96.828700,
        [
            (
                2,
                [3834.061, 3111.744, 41.709],
                [-0.083, 0.013, 0.929, 0.361],
                [11.335, -488.853, 44.624],
                [-406.473, -86.080, 354.983],
            ),
            (
                3,
                [3818.447, 3240.352, 94.020],
                [0.387, -0.207, -0.422, 0.793],
                [213.758, -491.651, 276.864],
                [27.746, -511.093, 195.687],
            ),
        ],
    ),
    (
        11326,
        96.837040,
        [
            (
                2,
                [3834.174, 3107.598, 41.659],
                [-0.092, 0.027, 0.933, 0.346],
                [9.575, -487.839, 51.189],
                [-395.110, -85.665, 350.096],
            ),
            (
                3,
                [3820.198, 3236.340, 96.757],
                [0.404, -0.224, -0.406, 0.789],
                [213.446, -491.184, 271.441],
                [111.169, -515.702, 151.630],
            ),
        ],
    ),
    (
        11327,
        96.845370,
        [
            (
                2,
                [3834.181, 3103.454, 41.972],
                [-0.101, 0.039, 0.937, 0.331],
                [8.169, -482.790, 57.406],
                [-382.541, -85.746, 337.578],
            ),
            (
                3,
                [3822.038, 3232.369, 98.908],
                [0.424, -0.239, -0.391, 0.781],
                [213.125, -490.724, 238.056],
                [172.386, -507.701, 119.894],
            ),
        ],
    ),
];

fn recorded_player(
    (id, location, rotation, velocity, angular_velocity): RecordedCar,
) -> PlayerSample {
    let vec = |[x, y, z]: [f32; 3]| boxcars::Vector3f { x, y, z };
    let [x, y, z, w] = rotation;
    PlayerSample {
        rigid_body: Some(boxcars::RigidBody {
            sleeping: false,
            location: vec(location),
            rotation: boxcars::Quaternion { x, y, z, w },
            linear_velocity: Some(vec(velocity)),
            angular_velocity: Some(vec(angular_velocity)),
        }),
        ..player(id, id == 2, glam::Vec3::ZERO, glam::Vec3::ZERO)
    }
}

#[test]
fn live_collision_counts_once_when_it_qualifies_in_both_directions() {
    let mut calculator = BumpCalculator::new();
    let mut previous_time = None;
    for &(frame_number, time, cars) in LIVE_HEAD_ON_COLLISION {
        calculator
            .update(
                &FrameInfo {
                    frame_number,
                    time,
                    dt: previous_time.map_or(0.0, |previous| time - previous),
                    seconds_remaining: None,
                },
                &players(cars.into_iter().map(recorded_player).collect()),
                &FrameEventsState::default(),
                &LivePlayState::active_play(),
            )
            .unwrap();
        previous_time = Some(time);
    }

    assert_eq!(calculator.events().len(), 1, "{:?}", calculator.events());
}
