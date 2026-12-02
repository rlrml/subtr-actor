use super::*;

fn frame(frame_number: usize, time: f32) -> FrameInfo {
    FrameInfo {
        frame_number,
        time,
        dt: 0.1,
        seconds_remaining: None,
    }
}

fn touch(frame: usize, time: f32, player: PlayerId, team_is_team_0: bool) -> TouchEvent {
    TouchEvent {
        touch_id: None,
        time,
        frame,
        team_is_team_0,
        player: Some(player),
        player_position: None,
        closest_approach_distance: Some(0.0),
        contact_local_ball_position: None,
        contact_local_hitbox_point: None,
        contact_world_hitbox_point: None,
        dodge_contact: false,
    }
}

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

fn player(player_id: PlayerId, is_team_0: bool, position: glam::Vec3) -> PlayerSample {
    PlayerSample {
        player_id,
        is_team_0,
        hitbox: default_car_hitbox(),
        rigid_body: Some(rigid_body(position)),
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

fn two_player_state(team_zero_player: &PlayerId, team_one_player: &PlayerId) -> PlayerFrameState {
    PlayerFrameState {
        players: vec![
            player(
                team_zero_player.clone(),
                true,
                glam::Vec3::new(0.0, -100.0, 0.0),
            ),
            player(
                team_one_player.clone(),
                false,
                glam::Vec3::new(0.0, 100.0, 0.0),
            ),
        ],
    }
}

fn active_event(team_zero_player: PlayerId) -> ActiveFiftyFifty {
    ActiveFiftyFifty {
        start_time: 1.0,
        start_frame: 100,
        last_touch_time: 1.0,
        last_touch_frame: 100,
        is_kickoff: false,
        team_zero_player: Some(team_zero_player),
        team_one_player: None,
        team_zero_touch_time: Some(1.0),
        team_zero_touch_frame: Some(100),
        team_zero_dodge_contact: false,
        team_one_touch_time: None,
        team_one_touch_frame: None,
        team_one_dodge_contact: false,
        team_zero_position: [0.0, 0.0, 0.0],
        team_one_position: [100.0, 0.0, 0.0],
        midpoint: [50.0, 0.0, 0.0],
        plane_normal: [1.0, 0.0, 0.0],
    }
}

#[test]
fn sequential_opposing_touches_start_fifty_fifty_within_short_window() {
    let team_zero_player = PlayerId::Steam(1);
    let team_one_player = PlayerId::Steam(2);
    let players = two_player_state(&team_zero_player, &team_one_player);
    let mut calculator = FiftyFiftyStateCalculator::new();

    let first_state = calculator.update(
        &frame(100, 1.0),
        &GameplayState::default(),
        &BallFrameState::default(),
        &players,
        &TouchState {
            touch_events: vec![touch(100, 1.0, team_zero_player.clone(), true)],
            ..TouchState::default()
        },
        &PossessionState::default(),
        &LivePlayState::active_play(),
    );
    assert!(first_state.active_event.is_none());

    let second_state = calculator.update(
        &frame(103, 1.08),
        &GameplayState::default(),
        &BallFrameState::default(),
        &players,
        &TouchState {
            touch_events: vec![touch(103, 1.08, team_one_player.clone(), false)],
            ..TouchState::default()
        },
        &PossessionState::default(),
        &LivePlayState::active_play(),
    );

    let active = second_state
        .active_event
        .expect("expected sequential opposing touches to start a 50/50");
    assert_eq!(active.start_frame, 100);
    assert_eq!(active.start_time, 1.0);
    assert_eq!(active.team_zero_player, Some(team_zero_player));
    assert_eq!(active.team_one_player, Some(team_one_player));
    assert_eq!(active.team_zero_touch_frame, Some(100));
    assert_eq!(active.team_one_touch_frame, Some(103));
}

#[test]
fn sequential_kickoff_touches_keep_kickoff_phase_from_first_touch() {
    let team_zero_player = PlayerId::Steam(1);
    let team_one_player = PlayerId::Steam(2);
    let players = two_player_state(&team_zero_player, &team_one_player);
    let mut calculator = FiftyFiftyStateCalculator::new();
    let kickoff_gameplay = GameplayState {
        ball_has_been_hit: Some(false),
        ..GameplayState::default()
    };

    calculator.update(
        &frame(100, 1.0),
        &kickoff_gameplay,
        &BallFrameState::default(),
        &players,
        &TouchState {
            touch_events: vec![touch(100, 1.0, team_zero_player, true)],
            ..TouchState::default()
        },
        &PossessionState::default(),
        &LivePlayState {
            gameplay_phase: GameplayPhase::KickoffWaitingForTouch,
            is_live_play: false,
        },
    );
    let state = calculator.update(
        &frame(103, 1.08),
        &GameplayState::default(),
        &BallFrameState::default(),
        &players,
        &TouchState {
            touch_events: vec![touch(103, 1.08, team_one_player, false)],
            ..TouchState::default()
        },
        &PossessionState::default(),
        &LivePlayState::active_play(),
    );

    assert!(
        state
            .active_event
            .expect("expected delayed kickoff contact to start a 50/50")
            .is_kickoff
    );
}

#[test]
fn continuation_touch_updates_last_touch_from_latest_touch_event_not_sample_frame() {
    let player = PlayerId::Steam(1);
    let mut calculator = FiftyFiftyStateCalculator {
        active_event: Some(active_event(player.clone())),
        last_resolved_event: None,
        pending_initial_touch: None,
        kickoff_touch_window_open: false,
        ..FiftyFiftyStateCalculator::default()
    };

    let state = calculator.update(
        &frame(110, 1.1),
        &GameplayState::default(),
        &BallFrameState::default(),
        &PlayerFrameState::default(),
        &TouchState {
            touch_events: vec![
                touch(105, 1.05, player.clone(), true),
                touch(102, 1.02, player, true),
            ],
            ..TouchState::default()
        },
        &PossessionState::default(),
        &LivePlayState::active_play(),
    );

    let active = state
        .active_event
        .expect("expected the fifty-fifty to remain active");
    assert_eq!(active.last_touch_time, 1.05);
    assert_eq!(active.last_touch_frame, 105);
}

type RecordedSample = (usize, f32, [f32; 3], [(u64, [f32; 3], [f32; 4]); 2]);

// Live capture final-2 at 120 Hz (every second frame). Car 4 (orange) dodges
// into the ball at 52891 while car 0 (blue, idle and airborne after a bump)
// is beside it but never comes within about 70 uu of the ball; touch ranking
// still credited car 0 with a touch on that frame.
#[allow(clippy::excessive_precision)]
const LIVE_PHANTOM_PARTICIPANT: &[RecordedSample] = &[
    (
        52877,
        454.3257,
        [-3568.272, -2710.727, 93.030],
        [
            (
                0,
                [-3404.923, -2402.075, 161.547],
                [0.100, 0.128, -0.985, 0.062],
            ),
            (
                4,
                [-3153.985, -2363.921, 60.726],
                [0.009, 0.005, -0.998, 0.068],
            ),
        ],
    ),
    (
        52879,
        454.3425,
        [-3556.223, -2686.718, 93.030],
        [
            (
                0,
                [-3434.204, -2398.735, 160.462],
                [0.100, 0.127, -0.984, 0.073],
            ),
            (
                4,
                [-3190.146, -2374.182, 64.961],
                [0.032, 0.033, -0.996, 0.077],
            ),
        ],
    ),
    (
        52881,
        454.3592,
        [-3544.227, -2662.768, 93.030],
        [
            (
                0,
                [-3463.486, -2395.395, 159.196],
                [0.101, 0.126, -0.983, 0.084],
            ),
            (
                4,
                [-3226.302, -2384.442, 69.016],
                [0.069, 0.078, -0.991, 0.084],
            ),
        ],
    ),
    (
        52883,
        454.3759,
        [-3532.270, -2638.878, 93.030],
        [
            (
                0,
                [-3492.768, -2392.054, 157.741],
                [0.101, 0.126, -0.982, 0.094],
            ),
            (
                4,
                [-3262.437, -2394.703, 72.892],
                [0.107, 0.125, -0.982, 0.087],
            ),
        ],
    ),
    (
        52885,
        454.3926,
        [-3520.372, -2615.049, 93.030],
        [
            (
                0,
                [-3522.049, -2388.714, 156.106],
                [0.102, 0.125, -0.981, 0.104],
            ),
            (
                4,
                [-3298.551, -2404.946, 76.587],
                [0.145, 0.171, -0.970, 0.089],
            ),
        ],
    ),
    (
        52887,
        454.4094,
        [-3508.514, -2591.276, 93.030],
        [
            (
                0,
                [-3551.334, -2385.374, 154.291],
                [0.102, 0.124, -0.980, 0.114],
            ),
            (
                4,
                [-3334.657, -2415.188, 80.110],
                [0.182, 0.217, -0.955, 0.089],
            ),
        ],
    ),
    (
        52889,
        454.4261,
        [-3496.705, -2567.560, 93.030],
        [
            (
                0,
                [-3580.616, -2382.034, 152.296],
                [0.102, 0.123, -0.979, 0.123],
            ),
            (
                4,
                [-3370.742, -2425.428, 83.455],
                [0.219, 0.262, -0.936, 0.088],
            ),
        ],
    ),
    (
        52891,
        454.4470,
        [-3497.693, -2556.223, 99.593],
        [
            (
                0,
                [-3617.220, -2377.858, 149.549],
                [0.103, 0.122, -0.978, 0.134],
            ),
            (
                4,
                [-3413.433, -2435.585, 86.356],
                [-0.290, -0.355, 0.884, -0.090],
            ),
        ],
    ),
    (
        52893,
        454.4637,
        [-3518.150, -2572.251, 108.518],
        [
            (
                0,
                [-3646.504, -2374.518, 147.149],
                [0.103, 0.121, -0.977, 0.143],
            ),
            (
                4,
                [-3446.158, -2442.708, 88.291],
                [-0.323, -0.398, 0.854, -0.090],
            ),
        ],
    ),
    (
        52895,
        454.4846,
        [-3542.829, -2590.653, 118.255],
        [
            (
                0,
                [-3683.109, -2370.342, 143.894],
                [0.104, 0.120, -0.975, 0.153],
            ),
            (
                4,
                [-3487.182, -2451.884, 89.913],
                [-0.362, -0.448, 0.813, -0.088],
            ),
        ],
    ),
    (
        52897,
        454.5055,
        [-3567.484, -2609.032, 127.699],
        [
            (
                0,
                [-3719.712, -2366.167, 140.359],
                [0.104, 0.119, -0.974, 0.163],
            ),
            (
                4,
                [-3528.183, -2461.083, 90.272],
                [-0.399, -0.496, 0.766, -0.085],
            ),
        ],
    ),
    (
        52899,
        454.5222,
        [-3575.052, -2616.015, 135.463],
        [
            (
                0,
                [-3748.994, -2362.826, 137.329],
                [0.105, 0.118, -0.973, 0.171],
            ),
            (
                4,
                [-3560.965, -2468.443, 90.224],
                [-0.427, -0.533, 0.726, -0.081],
            ),
        ],
    ),
    (
        52901,
        454.5390,
        [-3566.489, -2621.881, 142.620],
        [
            (
                0,
                [-3778.276, -2359.486, 134.119],
                [0.105, 0.118, -0.971, 0.178],
            ),
            (
                4,
                [-3592.041, -2474.883, 90.404],
                [-0.437, -0.579, 0.682, -0.095],
            ),
        ],
    ),
    (
        52903,
        454.5557,
        [-3565.049, -2650.944, 148.451],
        [
            (
                0,
                [-3807.558, -2356.146, 130.728],
                [0.105, 0.117, -0.970, 0.185],
            ),
            (
                4,
                [-3619.404, -2478.160, 91.535],
                [-0.486, -0.583, 0.650, -0.047],
            ),
        ],
    ),
    (
        52905,
        454.5724,
        [-3563.609, -2679.994, 154.101],
        [
            (
                0,
                [-3836.840, -2352.806, 127.158],
                [0.106, 0.116, -0.969, 0.192],
            ),
            (
                4,
                [-3639.763, -2471.710, 94.076],
                [-0.530, -0.521, 0.667, 0.045],
            ),
        ],
    ),
    (
        52907,
        454.5891,
        [-3562.168, -2709.034, 159.569],
        [
            (
                0,
                [-3866.123, -2349.465, 123.407],
                [0.106, 0.115, -0.967, 0.199],
            ),
            (
                4,
                [-3657.361, -2446.811, 96.329],
                [-0.553, -0.506, 0.657, 0.074],
            ),
        ],
    ),
    (
        52909,
        454.6059,
        [-3560.728, -2738.054, 164.849],
        [
            (
                0,
                [-3895.405, -2346.125, 119.477],
                [0.106, 0.115, -0.966, 0.205],
            ),
            (
                4,
                [-3675.562, -2422.469, 98.311],
                [-0.588, -0.506, 0.624, 0.098],
            ),
        ],
    ),
    (
        52911,
        454.6268,
        [-3558.928, -2774.307, 171.194],
        [
            (
                0,
                [-3932.008, -2341.950, 114.311],
                [0.107, 0.114, -0.965, 0.213],
            ),
            (
                4,
                [-3697.959, -2391.884, 100.649],
                [-0.630, -0.520, 0.567, 0.109],
            ),
        ],
    ),
    (
        52913,
        454.6435,
        [-3557.488, -2803.291, 176.069],
        [
            (
                0,
                [-3961.290, -2338.610, 109.976],
                [0.107, 0.113, -0.963, 0.219],
            ),
            (
                4,
                [-3715.777, -2367.399, 102.354],
                [-0.660, -0.536, 0.516, 0.110],
            ),
        ],
    ),
    (
        52915,
        454.6644,
        [-3555.688, -2839.508, 181.898],
        [
            (
                0,
                [-3972.884, -2335.618, 111.204],
                [-0.018, 0.186, -0.957, 0.221],
            ),
            (
                4,
                [-3738.054, -2336.819, 104.245],
                [-0.692, -0.554, 0.450, 0.106],
            ),
        ],
    ),
    (
        52917,
        454.6811,
        [-3554.248, -2868.457, 186.358],
        [
            (
                0,
                [-3978.940, -2333.424, 112.028],
                [-0.060, 0.209, -0.951, 0.219],
            ),
            (
                4,
                [-3755.875, -2312.369, 105.567],
                [-0.715, -0.568, 0.395, 0.100],
            ),
        ],
    ),
    (
        52919,
        454.6978,
        [-3552.808, -2897.396, 190.628],
        [
            (
                0,
                [-3984.888, -2331.379, 112.538],
                [-0.098, 0.230, -0.943, 0.219],
            ),
            (
                4,
                [-3773.697, -2287.940, 106.717],
                [-0.735, -0.580, 0.339, 0.094],
            ),
        ],
    ),
    (
        52921,
        454.7146,
        [-3551.368, -2926.318, 194.718],
        [
            (
                0,
                [-3990.670, -2329.463, 112.793],
                [-0.137, 0.248, -0.933, 0.223],
            ),
            (
                4,
                [-3791.518, -2263.521, 107.697],
                [-0.752, -0.589, 0.281, 0.087],
            ),
        ],
    ),
    (
        52923,
        454.7313,
        [-3549.927, -2955.227, 198.628],
        [
            (
                0,
                [-3996.251, -2327.652, 112.858],
                [-0.177, 0.262, -0.920, 0.230],
            ),
            (
                4,
                [-3809.341, -2239.122, 108.497],
                [-0.767, -0.597, 0.223, 0.079],
            ),
        ],
    ),
    (
        52925,
        454.7522,
        [-3548.127, -2991.339, 203.263],
        [
            (
                0,
                [-4002.712, -2325.493, 112.902],
                [-0.231, 0.271, -0.902, 0.245],
            ),
            (
                4,
                [-3831.643, -2208.651, 109.249],
                [-0.781, -0.603, 0.149, 0.068],
            ),
        ],
    ),
    (
        52927,
        454.7689,
        [-3546.687, -3020.214, 206.761],
        [
            (
                0,
                [-4007.503, -2323.817, 112.915],
                [-0.274, 0.271, -0.886, 0.260],
            ),
            (
                4,
                [-3849.484, -2184.289, 109.653],
                [-0.789, -0.605, 0.089, 0.059],
            ),
        ],
    ),
    (
        52929,
        454.7898,
        [-3544.887, -3056.289, 210.877],
        [
            (
                0,
                [-4013.308, -2321.767, 112.717],
                [-0.326, 0.265, -0.864, 0.279],
            ),
            (
                4,
                [-3871.786, -2153.862, 109.907],
                [-0.794, -0.605, 0.014, 0.048],
            ),
        ],
    ),
    (
        52931,
        454.8065,
        [-3543.447, -3085.131, 213.967],
        [
            (
                0,
                [-4017.693, -2320.159, 112.534],
                [-0.361, 0.256, -0.847, 0.295],
            ),
            (
                4,
                [-3889.629, -2129.542, 109.906],
                [-0.796, -0.603, -0.047, 0.039],
            ),
        ],
    ),
    (
        52933,
        454.8233,
        [-3542.007, -3113.960, 216.875],
        [
            (
                0,
                [-4021.740, -2318.571, 112.438],
                [-0.389, 0.242, -0.832, 0.313],
            ),
            (
                4,
                [-3907.490, -2105.243, 109.757],
                [0.794, 0.598, 0.107, -0.030],
            ),
        ],
    ),
    (
        52935,
        454.8400,
        [-3540.567, -3142.770, 219.594],
        [
            (
                0,
                [-4025.251, -2317.006, 112.592],
                [-0.408, 0.227, -0.820, 0.332],
            ),
            (
                4,
                [-3925.352, -2080.964, 109.543],
                [0.789, 0.591, 0.167, -0.020],
            ),
        ],
    ),
    (
        52937,
        454.8567,
        [-3539.127, -3171.569, 222.134],
        [
            (
                0,
                [-4027.726, -2315.452, 113.445],
                [-0.414, 0.213, -0.812, 0.351],
            ),
            (
                4,
                [-3943.212, -2056.703, 109.301],
                [0.781, 0.582, 0.226, -0.011],
            ),
        ],
    ),
    (
        52939,
        454.8734,
        [-3537.687, -3200.351, 224.494],
        [
            (
                0,
                [-4029.296, -2313.770, 114.613],
                [-0.416, 0.200, -0.807, 0.368],
            ),
            (
                4,
                [-3957.394, -2034.038, 112.993],
                [0.751, 0.591, 0.288, 0.062],
            ),
        ],
    ),
    (
        52941,
        454.8902,
        [-3536.257, -3229.121, 226.674],
        [
            (
                0,
                [-4030.357, -2312.104, 115.883],
                [-0.418, 0.190, -0.802, 0.381],
            ),
            (
                4,
                [-3969.255, -2012.398, 119.041],
                [0.729, 0.592, 0.329, 0.096],
            ),
        ],
    ),
    (
        52943,
        454.9069,
        [-3534.829, -3257.881, 228.673],
        [
            (
                0,
                [-4031.135, -2310.498, 117.114],
                [-0.420, 0.182, -0.799, 0.390],
            ),
            (
                4,
                [-3981.116, -1990.779, 124.901],
                [0.706, 0.586, 0.378, 0.119],
            ),
        ],
    ),
    (
        52945,
        454.9236,
        [-3533.409, -3286.621, 230.483],
        [
            (
                0,
                [-4031.741, -2309.036, 118.277],
                [-0.422, 0.176, -0.797, 0.395],
            ),
            (
                4,
                [-3992.977, -1969.177, 130.571],
                [0.682, 0.576, 0.431, 0.134],
            ),
        ],
    ),
];

const LIVE_PHANTOM_PARTICIPANT_TOUCHES: &[(usize, f32, u64, bool)] = &[
    (52891, 454.447, 4, false),
    (52891, 454.447, 0, true),
    (52895, 454.4846, 3, true),
    (52899, 454.5222, 1, false),
];

#[test]
fn fifty_fifty_requires_each_participant_to_reach_the_ball() {
    let vec = |[x, y, z]: [f32; 3]| boxcars::Vector3f { x, y, z };
    let mut calculator = FiftyFiftyStateCalculator::new();
    let mut resolved = Vec::new();
    let mut previous_time = None;
    let mut delivered = 0;
    for &(frame_number, time, ball_location, cars) in LIVE_PHANTOM_PARTICIPANT {
        let players = PlayerFrameState {
            players: cars
                .iter()
                .map(|&(id, location, [x, y, z, w])| PlayerSample {
                    rigid_body: Some(boxcars::RigidBody {
                        location: vec(location),
                        rotation: boxcars::Quaternion { x, y, z, w },
                        ..rigid_body(glam::Vec3::ZERO)
                    }),
                    ..player(PlayerId::SplitScreen(id as u32), id == 0, glam::Vec3::ZERO)
                })
                .collect(),
        };
        let touch_events: Vec<_> = LIVE_PHANTOM_PARTICIPANT_TOUCHES[delivered..]
            .iter()
            .take_while(|(touch_frame, ..)| *touch_frame <= frame_number)
            .map(|&(touch_frame, touch_time, id, team_is_team_0)| {
                touch(
                    touch_frame,
                    touch_time,
                    PlayerId::SplitScreen(id as u32),
                    team_is_team_0,
                )
            })
            .collect();
        delivered += touch_events.len();
        let state = calculator.update(
            &FrameInfo {
                frame_number,
                time,
                dt: previous_time.map_or(0.0, |previous| time - previous),
                seconds_remaining: None,
            },
            &GameplayState::default(),
            &BallFrameState::Present(BallSample {
                rigid_body: boxcars::RigidBody {
                    location: vec(ball_location),
                    ..rigid_body(glam::Vec3::ZERO)
                },
            }),
            &players,
            &TouchState {
                touch_events,
                ..TouchState::default()
            },
            &PossessionState::default(),
            &LivePlayState::active_play(),
        );
        resolved.extend(state.resolved_events);
        previous_time = Some(time);
    }

    let idle_player = PlayerId::SplitScreen(0);
    assert!(
        resolved
            .iter()
            .all(|event| event.team_zero_player.as_ref() != Some(&idle_player)),
        "{resolved:?}"
    );
}

#[test]
fn a_batched_contact_counter_cannot_order_two_teammates() {
    let original = PlayerId::Steam(1);
    let teammate = PlayerId::Steam(2);
    let contenders = TiedParticipants {
        players: PlayerFrameState::default(),
        candidates: [
            vec![
                touch(10, 1.0, original.clone(), true),
                touch(10, 1.0, teammate.clone(), true),
            ],
            Vec::new(),
        ],
        deadline: 1.1,
    };
    let reports = VecDeque::from([(teammate.clone(), 1.02), (original.clone(), 1.02)]);
    for reports in [reports.clone(), reports.into_iter().rev().collect()] {
        let selected = contenders
            .select(0, &Some(original.clone()), &reports)
            .unwrap();
        assert_eq!(selected.player.as_ref(), Some(&original));
    }
}
