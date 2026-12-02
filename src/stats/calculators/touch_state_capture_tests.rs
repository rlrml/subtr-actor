//! Live-capture frames sampled at the game's 120 Hz and at the 30 Hz of a
//! replay (every fourth frame, with the skipped frames' touch hooks merged in).
//! The same contact must be credited at both rates, on the first sample at or
//! after the game's own hit.
use super::*;

struct RecordedBody {
    location: [f32; 3],
    rotation: [f32; 4],
    velocity: [f32; 3],
    angular_velocity: [f32; 3],
}

struct RecordedCar {
    index: u32,
    body_id: u32,
    is_team_0: bool,
    body: RecordedBody,
    dodge_active: bool,
}

struct RecordedTouchFrame {
    frame: usize,
    time: f32,
    ball: RecordedBody,
    cars: &'static [RecordedCar],
    /// The game's touch hook: (frame, time, player index).
    hooks: &'static [(usize, f32, u32)],
}

fn rigid_body(body: &RecordedBody) -> boxcars::RigidBody {
    let vector = |[x, y, z]: [f32; 3]| boxcars::Vector3f { x, y, z };
    let [x, y, z, w] = body.rotation;
    boxcars::RigidBody {
        sleeping: false,
        location: vector(body.location),
        rotation: boxcars::Quaternion { x, y, z, w },
        linear_velocity: Some(vector(body.velocity)),
        angular_velocity: Some(vector(body.angular_velocity)),
    }
}

fn player_id(index: u32) -> PlayerId {
    boxcars::RemoteId::SplitScreen(index)
}

/// Credited touches as (player index, frame, time).
fn credited_touches(frames: &[RecordedTouchFrame]) -> Vec<(u32, usize, f32)> {
    let mut calculator = TouchStateCalculator::new();
    let mut previous_time = None;
    let mut touches = Vec::new();
    for recorded in frames {
        let frame = FrameInfo {
            frame_number: recorded.frame,
            time: recorded.time,
            dt: previous_time.map_or(0.0, |previous| recorded.time - previous),
            seconds_remaining: None,
        };
        previous_time = Some(recorded.time);
        let ball = BallFrameState::Present(BallSample {
            rigid_body: rigid_body(&recorded.ball),
        });
        let players = PlayerFrameState {
            players: recorded
                .cars
                .iter()
                .map(|car| PlayerSample {
                    player_id: player_id(car.index),
                    is_team_0: car.is_team_0,
                    hitbox: car_hitbox_for_body_id(car.body_id).expect("known car body"),
                    rigid_body: Some(rigid_body(&car.body)),
                    boost_amount: None,
                    last_boost_amount: None,
                    boost_active: false,
                    dodge_active: car.dodge_active,
                    dodge_torque: None,
                    powerslide_active: false,
                    match_goals: None,
                    match_assists: None,
                    match_saves: None,
                    match_shots: None,
                    match_score: None,
                })
                .collect(),
        };
        let events = FrameEventsState {
            touch_events: recorded
                .hooks
                .iter()
                .map(|&(frame, time, index)| TouchEvent {
                    touch_id: None,
                    time,
                    frame,
                    team_is_team_0: recorded
                        .cars
                        .iter()
                        .find(|car| car.index == index)
                        .is_some_and(|car| car.is_team_0),
                    player: Some(player_id(index)),
                    player_position: None,
                    closest_approach_distance: None,
                    contact_local_ball_position: None,
                    contact_local_hitbox_point: None,
                    contact_world_hitbox_point: None,
                    dodge_contact: false,
                })
                .collect(),
            ..FrameEventsState::default()
        };
        let state = calculator.update(
            &frame,
            &ball,
            &players,
            &events,
            &LivePlayState::active_play(),
        );
        touches.extend(state.touch_events.iter().map(|touch| {
            let Some(boxcars::RemoteId::SplitScreen(index)) = touch.player else {
                panic!("unexpected toucher {:?}", touch.player);
            };
            (index, touch.frame, touch.time)
        }));
    }
    touches
}

fn assert_credited_on_hit_sample(
    frames: &[RecordedTouchFrame],
    player: u32,
    hit_time: f32,
    expected_frame: usize,
) {
    let touches = credited_touches(frames);
    let player_touches = touches
        .iter()
        .filter(|(index, _, _)| *index == player)
        .collect::<Vec<_>>();
    assert_eq!(player_touches.len(), 1, "{touches:?}");
    let &(_, frame, time) = player_touches[0];
    assert_eq!(frame, expected_frame, "{touches:?}");
    assert!(time >= hit_time - 1e-4, "{touches:?}");
}

#[test]
fn frozen_kickoff_ball_is_credited_at_the_hit_at_both_sample_rates() {
    assert_credited_on_hit_sample(KICKOFF_120HZ, 5, 82.37424, 9329);
    assert_credited_on_hit_sample(KICKOFF_30HZ, 5, 82.37424, 2332);
}

#[test]
fn rolling_ball_is_credited_at_the_hit_at_both_sample_rates() {
    assert_credited_on_hit_sample(ROLLING_120HZ, 3, 215.711, 19230);
    assert_credited_on_hit_sample(ROLLING_30HZ, 3, 215.711, 4807);
}

#[allow(clippy::excessive_precision)]
const KICKOFF_120HZ: &[RecordedTouchFrame] = &[
    RecordedTouchFrame {
        frame: 9324,
        time: 82.3326,
        ball: RecordedBody {
            location: [0.0000, 0.0000, 93.1400],
            rotation: [0.0000, 0.0000, 0.0000, 1.0000],
            velocity: [0.0000, 0.0000, 0.0000],
            angular_velocity: [0.0000, 0.0000, 0.0000],
        },
        cars: &[
            RecordedCar {
                index: 4,
                body_id: 29,
                is_team_0: false,
                body: RecordedBody {
                    location: [-142.0442, 516.0043, 38.1567],
                    rotation: [0.0047, 0.0070, -0.5426, 0.8399],
                    velocity: [860.4310, -1752.9310, 313.8356],
                    angular_velocity: [0.3570, -0.3950, -36.8509],
                },
                dodge_active: false,
            },
            RecordedCar {
                index: 5,
                body_id: 22,
                is_team_0: true,
                body: RecordedBody {
                    location: [109.7437, -207.1737, 73.5904],
                    rotation: [-0.1589, 0.2177, 0.8598, 0.4337],
                    velocity: [-1088.8810, 2011.3210, 208.8456],
                    angular_velocity: [-543.4590, -84.4410, -4.0489],
                },
                dodge_active: true,
            },
        ],
        hooks: &[],
    },
    RecordedTouchFrame {
        frame: 9325,
        time: 82.3409,
        ball: RecordedBody {
            location: [0.0000, 0.0000, 93.1400],
            rotation: [0.0000, 0.0000, 0.0000, 1.0000],
            velocity: [0.0000, 0.0000, 0.0000],
            angular_velocity: [0.0000, 0.0000, 0.0000],
        },
        cars: &[
            RecordedCar {
                index: 4,
                body_id: 29,
                is_team_0: false,
                body: RecordedBody {
                    location: [-134.8728, 501.3915, 40.7271],
                    rotation: [0.0047, 0.0070, -0.5439, 0.8391],
                    velocity: [860.4310, -1752.9310, 308.4146],
                    angular_velocity: [0.3370, -0.3650, -36.2527],
                },
                dodge_active: false,
            },
            RecordedCar {
                index: 5,
                body_id: 22,
                is_team_0: true,
                body: RecordedBody {
                    location: [100.6720, -190.4105, 75.2827],
                    rotation: [-0.1758, 0.2413, 0.8521, 0.4299],
                    velocity: [-1088.8810, 2011.3210, 203.4246],
                    angular_velocity: [-543.4510, -84.4850, -3.7549],
                },
                dodge_active: true,
            },
        ],
        hooks: &[],
    },
    RecordedTouchFrame {
        frame: 9326,
        time: 82.3492,
        ball: RecordedBody {
            location: [0.0000, 0.0000, 93.1400],
            rotation: [0.0000, 0.0000, 0.0000, 1.0000],
            velocity: [0.0000, 0.0000, 0.0000],
            angular_velocity: [0.0000, 0.0000, 0.0000],
        },
        cars: &[
            RecordedCar {
                index: 4,
                body_id: 29,
                is_team_0: false,
                body: RecordedBody {
                    location: [-127.7017, 486.7793, 43.2495],
                    rotation: [0.0048, 0.0070, -0.5451, 0.8383],
                    velocity: [860.4310, -1752.9310, 302.9938],
                    angular_velocity: [0.3170, -0.3350, -35.6647],
                },
                dodge_active: false,
            },
            RecordedCar {
                index: 5,
                body_id: 22,
                is_team_0: true,
                body: RecordedBody {
                    location: [91.6006, -173.6480, 76.9330],
                    rotation: [-0.1924, 0.2648, 0.8436, 0.4257],
                    velocity: [-1088.8810, 2011.3210, 198.0038],
                    angular_velocity: [-543.4510, -84.5030, -3.5369],
                },
                dodge_active: true,
            },
        ],
        hooks: &[],
    },
    RecordedTouchFrame {
        frame: 9327,
        time: 82.3576,
        ball: RecordedBody {
            location: [0.0000, 0.0000, 93.1400],
            rotation: [0.0000, 0.0000, 0.0000, 1.0000],
            velocity: [0.0000, 0.0000, 0.0000],
            angular_velocity: [0.0000, 0.0000, 0.0000],
        },
        cars: &[
            RecordedCar {
                index: 4,
                body_id: 29,
                is_team_0: false,
                body: RecordedBody {
                    location: [-120.5310, 472.1678, 45.7297],
                    rotation: [0.0048, 0.0070, -0.5464, 0.8375],
                    velocity: [860.4310, -1752.9310, 297.5732],
                    angular_velocity: [0.2970, -0.3050, -35.0866],
                },
                dodge_active: false,
            },
            RecordedCar {
                index: 5,
                body_id: 22,
                is_team_0: true,
                body: RecordedBody {
                    location: [82.5297, -156.8863, 78.5351],
                    rotation: [-0.2090, 0.2880, 0.8343, 0.4212],
                    velocity: [-1088.8670, 2011.3070, 192.5973],
                    angular_velocity: [-543.4510, -84.5090, -3.3769],
                },
                dodge_active: true,
            },
        ],
        hooks: &[],
    },
    RecordedTouchFrame {
        frame: 9328,
        time: 82.3659,
        ball: RecordedBody {
            location: [0.0000, 0.0000, 93.1400],
            rotation: [0.0000, 0.0000, 0.0000, 1.0000],
            velocity: [0.0000, 0.0000, 0.0000],
            angular_velocity: [0.0000, 0.0000, 0.0000],
        },
        cars: &[
            RecordedCar {
                index: 4,
                body_id: 29,
                is_team_0: false,
                body: RecordedBody {
                    location: [-113.3601, 457.5559, 48.1620],
                    rotation: [0.0048, 0.0070, -0.5476, 0.8367],
                    velocity: [860.4310, -1752.9310, 292.1525],
                    angular_velocity: [0.2770, -0.2750, -34.5185],
                },
                dodge_active: false,
            },
            RecordedCar {
                index: 5,
                body_id: 22,
                is_team_0: true,
                body: RecordedBody {
                    location: [73.4585, -140.1241, 80.0973],
                    rotation: [-0.2253, 0.3109, 0.8243, 0.4162],
                    velocity: [-1088.7710, 2011.2110, 187.2767],
                    angular_velocity: [-543.4530, -84.4990, -3.2629],
                },
                dodge_active: true,
            },
        ],
        hooks: &[],
    },
    RecordedTouchFrame {
        frame: 9329,
        time: 82.3784,
        ball: RecordedBody {
            location: [-3.1892, 8.1167, 95.8035],
            rotation: [0.0290, 0.0152, -0.0114, 0.9994],
            velocity: [-646.3507, 1465.8430, 320.1127],
            angular_velocity: [352.1099, 184.1685, -137.7042],
        },
        cars: &[
            RecordedCar {
                index: 4,
                body_id: 29,
                is_team_0: false,
                body: RecordedBody {
                    location: [-102.6044, 435.6395, 51.7272],
                    rotation: [0.0048, 0.0069, -0.5493, 0.8356],
                    velocity: [860.4310, -1752.9310, 284.0220],
                    angular_velocity: [0.2470, -0.2300, -33.6855],
                },
                dodge_active: false,
            },
            RecordedCar {
                index: 5,
                body_id: 22,
                is_team_0: true,
                body: RecordedBody {
                    location: [60.3853, -116.3353, 81.9088],
                    rotation: [-0.2638, 0.3501, 0.8042, 0.4014],
                    velocity: [-1037.9620, 1898.4690, 158.2382],
                    angular_velocity: [-522.1108, -143.0111, 72.9237],
                },
                dodge_active: true,
            },
        ],
        hooks: &[(9329, 82.37424, 5)],
    },
    RecordedTouchFrame {
        frame: 9330,
        time: 82.3867,
        ball: RecordedBody {
            location: [-10.1578, 24.6460, 100.1434],
            rotation: [0.0562, 0.0294, -0.0220, 0.9977],
            velocity: [-921.9727, 2090.9290, 452.8176],
            angular_velocity: [502.3510, 262.7510, -196.4610],
        },
        cars: &[
            RecordedCar {
                index: 4,
                body_id: 29,
                is_team_0: false,
                body: RecordedBody {
                    location: [-95.4341, 421.0289, 54.0492],
                    rotation: [0.0048, 0.0069, -0.5504, 0.8348],
                    velocity: [860.4590, -1753.0010, 278.6017],
                    angular_velocity: [0.2270, -0.2000, -33.1425],
                },
                dodge_active: false,
            },
            RecordedCar {
                index: 5,
                body_id: 22,
                is_team_0: true,
                body: RecordedBody {
                    location: [51.9978, -101.2313, 82.8960],
                    rotation: [-0.2884, 0.3719, 0.7911, 0.3907],
                    velocity: [-1016.2250, 1850.3260, 143.9830],
                    angular_velocity: [-520.8027, -154.9220, 83.4046],
                },
                dodge_active: true,
            },
        ],
        hooks: &[],
    },
    RecordedTouchFrame {
        frame: 9331,
        time: 82.3961,
        ball: RecordedBody {
            location: [-18.8506, 44.5112, 104.5536],
            rotation: [0.0796, 0.0416, -0.0311, 0.9955],
            velocity: [-921.7040, 2090.3360, 446.6161],
            angular_velocity: [502.3510, 262.7510, -196.4610],
        },
        cars: &[
            RecordedCar {
                index: 4,
                body_id: 29,
                is_team_0: false,
                body: RecordedBody {
                    location: [-87.4078, 404.6741, 56.5941],
                    rotation: [0.0049, 0.0069, -0.5517, 0.8340],
                    velocity: [860.5858, -1753.3020, 272.5263],
                    angular_velocity: [0.2046, -0.1746, -32.5462],
                },
                dodge_active: false,
            },
            RecordedCar {
                index: 5,
                body_id: 22,
                is_team_0: true,
                body: RecordedBody {
                    location: [42.5313, -84.0296, 84.1452],
                    rotation: [-0.3092, 0.3931, 0.7774, 0.3815],
                    velocity: [-1016.1300, 1850.2560, 138.0337],
                    angular_velocity: [-529.2420, -139.0633, 54.2989],
                },
                dodge_active: true,
            },
        ],
        hooks: &[],
    },
];
#[allow(clippy::excessive_precision)]
const KICKOFF_30HZ: &[RecordedTouchFrame] = &[
    RecordedTouchFrame {
        frame: 2330,
        time: 82.3243,
        ball: RecordedBody {
            location: [0.0000, 0.0000, 93.1400],
            rotation: [0.0000, 0.0000, 0.0000, 1.0000],
            velocity: [0.0000, 0.0000, 0.0000],
            angular_velocity: [0.0000, 0.0000, 0.0000],
        },
        cars: &[
            RecordedCar {
                index: 4,
                body_id: 29,
                is_team_0: false,
                body: RecordedBody {
                    location: [-149.2147, 530.6154, 35.5445],
                    rotation: [0.0047, 0.0070, -0.5413, 0.8408],
                    velocity: [860.4310, -1752.9310, 319.2560],
                    angular_velocity: [0.3770, -0.4330, -37.4509],
                },
                dodge_active: false,
            },
            RecordedCar {
                index: 5,
                body_id: 22,
                is_team_0: true,
                body: RecordedBody {
                    location: [118.8144, -223.9350, 71.8503],
                    rotation: [-0.1419, 0.1938, 0.8668, 0.4370],
                    velocity: [-1088.8810, 2011.3210, 214.2660],
                    angular_velocity: [-543.4690, -84.3510, -4.4389],
                },
                dodge_active: true,
            },
        ],
        hooks: &[],
    },
    RecordedTouchFrame {
        frame: 2331,
        time: 82.3576,
        ball: RecordedBody {
            location: [0.0000, 0.0000, 93.1400],
            rotation: [0.0000, 0.0000, 0.0000, 1.0000],
            velocity: [0.0000, 0.0000, 0.0000],
            angular_velocity: [0.0000, 0.0000, 0.0000],
        },
        cars: &[
            RecordedCar {
                index: 4,
                body_id: 29,
                is_team_0: false,
                body: RecordedBody {
                    location: [-120.5310, 472.1678, 45.7297],
                    rotation: [0.0048, 0.0070, -0.5464, 0.8375],
                    velocity: [860.4310, -1752.9310, 297.5732],
                    angular_velocity: [0.2970, -0.3050, -35.0866],
                },
                dodge_active: false,
            },
            RecordedCar {
                index: 5,
                body_id: 22,
                is_team_0: true,
                body: RecordedBody {
                    location: [82.5297, -156.8863, 78.5351],
                    rotation: [-0.2090, 0.2880, 0.8343, 0.4212],
                    velocity: [-1088.8670, 2011.3070, 192.5973],
                    angular_velocity: [-543.4510, -84.5090, -3.3769],
                },
                dodge_active: true,
            },
        ],
        hooks: &[],
    },
    RecordedTouchFrame {
        frame: 2332,
        time: 82.3961,
        ball: RecordedBody {
            location: [-18.8506, 44.5112, 104.5536],
            rotation: [0.0796, 0.0416, -0.0311, 0.9955],
            velocity: [-921.7040, 2090.3360, 446.6161],
            angular_velocity: [502.3510, 262.7510, -196.4610],
        },
        cars: &[
            RecordedCar {
                index: 4,
                body_id: 29,
                is_team_0: false,
                body: RecordedBody {
                    location: [-87.4078, 404.6741, 56.5941],
                    rotation: [0.0049, 0.0069, -0.5517, 0.8340],
                    velocity: [860.5858, -1753.3020, 272.5263],
                    angular_velocity: [0.2046, -0.1746, -32.5462],
                },
                dodge_active: false,
            },
            RecordedCar {
                index: 5,
                body_id: 22,
                is_team_0: true,
                body: RecordedBody {
                    location: [42.5313, -84.0296, 84.1452],
                    rotation: [-0.3092, 0.3931, 0.7774, 0.3815],
                    velocity: [-1016.1300, 1850.2560, 138.0337],
                    angular_velocity: [-529.2420, -139.0633, 54.2989],
                },
                dodge_active: true,
            },
        ],
        hooks: &[(2332, 82.37424, 5)],
    },
    RecordedTouchFrame {
        frame: 2333,
        time: 82.4354,
        ball: RecordedBody {
            location: [-55.0800, 126.6846, 121.5029],
            rotation: [0.1771, 0.0927, -0.0693, 0.9774],
            velocity: [-920.5711, 2087.8340, 420.5089],
            angular_velocity: [502.3510, 262.7510, -196.4610],
        },
        cars: &[
            RecordedCar {
                index: 4,
                body_id: 29,
                is_team_0: false,
                body: RecordedBody {
                    location: [-53.5251, 335.6442, 66.7038],
                    rotation: [0.0050, 0.0069, -0.5568, 0.8306],
                    velocity: [861.5105, -1755.5420, 246.8930],
                    angular_velocity: [0.1456, -0.0802, -30.1459],
                },
                dodge_active: false,
            },
            RecordedCar {
                index: 5,
                body_id: 22,
                is_team_0: true,
                body: RecordedBody {
                    location: [3.3573, -12.4143, 89.3885],
                    rotation: [-0.3923, 0.4727, 0.7059, 0.3526],
                    velocity: [-973.8533, 1788.7420, 156.6346],
                    angular_velocity: [-505.3875, -216.6230, -4.6225],
                },
                dodge_active: true,
            },
        ],
        hooks: &[],
    },
];
#[allow(clippy::excessive_precision)]
const ROLLING_120HZ: &[RecordedTouchFrame] = &[
    RecordedTouchFrame {
        frame: 19225,
        time: 215.6648,
        ball: RecordedBody {
            location: [-482.0358, 1116.9860, 93.1500],
            rotation: [0.0427, 0.8731, 0.4810, -0.0665],
            velocity: [887.2856, -754.3903, 0.0000],
            angular_velocity: [407.5428, 439.7799, 22.2955],
        },
        cars: &[RecordedCar {
            index: 3,
            body_id: 29,
            is_team_0: false,
            body: RecordedBody {
                location: [-475.4970, 1350.9880, 42.3780],
                rotation: [0.0054, 0.0065, -0.6031, 0.7976],
                velocity: [457.9610, -2213.7510, 302.0840],
                angular_velocity: [0.3310, -1.0710, 122.8460],
            },
            dodge_active: false,
        }],
        hooks: &[],
    },
    RecordedTouchFrame {
        frame: 19226,
        time: 215.6775,
        ball: RecordedBody {
            location: [-470.7975, 1107.4340, 93.1500],
            rotation: [-0.0532, -0.8581, -0.5022, 0.0929],
            velocity: [884.6645, -752.3025, 0.0000],
            angular_velocity: [407.0856, 440.2174, 22.0052],
        },
        cars: &[RecordedCar {
            index: 3,
            body_id: 29,
            is_team_0: false,
            body: RecordedBody {
                location: [-469.6755, 1322.8710, 46.1225],
                rotation: [0.0054, 0.0065, -0.5970, 0.8022],
                velocity: [457.9610, -2213.7510, 293.8242],
                angular_velocity: [0.3310, -1.0710, 119.8597],
            },
            dodge_active: false,
        }],
        hooks: &[],
    },
    RecordedTouchFrame {
        frame: 19227,
        time: 215.6859,
        ball: RecordedBody {
            location: [-463.3670, 1101.1150, 93.1500],
            rotation: [-0.0602, -0.8475, -0.5157, 0.1103],
            velocity: [882.9269, -750.9185, 0.0000],
            angular_velocity: [406.7871, 440.5002, 21.8133],
        },
        cars: &[RecordedCar {
            index: 3,
            body_id: 29,
            is_team_0: false,
            body: RecordedBody {
                location: [-465.8166, 1304.2330, 48.5487],
                rotation: [0.0054, 0.0065, -0.5930, 0.8051],
                velocity: [457.9610, -2213.7510, 288.3490],
                angular_velocity: [0.3310, -1.0710, 117.9239],
            },
            dodge_active: false,
        }],
        hooks: &[],
    },
    RecordedTouchFrame {
        frame: 19228,
        time: 215.6943,
        ball: RecordedBody {
            location: [-455.9732, 1094.8280, 93.1500],
            rotation: [-0.0671, -0.8364, -0.5289, 0.1275],
            velocity: [881.1956, -749.5395, 0.0000],
            angular_velocity: [406.4952, 440.7774, 21.6220],
        },
        cars: &[RecordedCar {
            index: 3,
            body_id: 29,
            is_team_0: false,
            body: RecordedBody {
                location: [-461.9714, 1285.6610, 50.9210],
                rotation: [0.0054, 0.0065, -0.5891, 0.8080],
                velocity: [457.9610, -2213.7510, 282.8932],
                angular_velocity: [0.3310, -1.0710, 116.0254],
            },
            dodge_active: false,
        }],
        hooks: &[],
    },
    RecordedTouchFrame {
        frame: 19229,
        time: 215.7027,
        ball: RecordedBody {
            location: [-448.6225, 1088.5760, 93.1500],
            rotation: [-0.0740, -0.8247, -0.5417, 0.1446],
            velocity: [879.4756, -748.1658, 0.0000],
            angular_velocity: [406.2091, 441.0482, 21.4315],
        },
        cars: &[RecordedCar {
            index: 3,
            body_id: 29,
            is_team_0: false,
            body: RecordedBody {
                location: [-455.6589, 1267.9610, 53.1019],
                rotation: [0.0041, 0.0103, -0.5852, 0.8108],
                velocity: [756.2769, -2117.6170, 261.2241],
                angular_velocity: [29.2861, 90.9665, 115.5444],
            },
            dodge_active: true,
        }],
        hooks: &[],
    },
    RecordedTouchFrame {
        frame: 19230,
        time: 215.7152,
        ball: RecordedBody {
            location: [-435.6162, 1070.9480, 93.7719],
            rotation: [-0.0851, -0.8079, -0.5582, 0.1686],
            velocity: [1041.1130, -2496.7300, 171.0160],
            angular_velocity: [343.4171, 423.7591, -5.6058],
        },
        cars: &[RecordedCar {
            index: 3,
            body_id: 29,
            is_team_0: false,
            body: RecordedBody {
                location: [-442.3478, 1244.2040, 55.9479],
                rotation: [-0.0078, 0.0203, -0.5891, 0.8078],
                velocity: [1051.0660, -1844.2320, 221.6009],
                angular_velocity: [-123.8394, 264.7003, -171.0403],
            },
            dodge_active: true,
        }],
        hooks: &[(19230, 215.71100, 3)],
    },
    RecordedTouchFrame {
        frame: 19231,
        time: 215.7235,
        ball: RecordedBody {
            location: [-426.8854, 1049.8980, 95.1700],
            rotation: [-0.0927, -0.7968, -0.5680, 0.1838],
            velocity: [1045.5890, -2547.0890, 170.6851],
            angular_velocity: [341.5910, 423.2510, -6.3910],
        },
        cars: &[RecordedCar {
            index: 3,
            body_id: 29,
            is_team_0: false,
            body: RecordedBody {
                location: [-433.5965, 1228.8720, 57.7493],
                rotation: [-0.0207, 0.0337, -0.5948, 0.8029],
                velocity: [1049.8910, -1839.4110, 215.7937],
                angular_velocity: [-64.1094, 445.8686, -177.2730],
            },
            dodge_active: true,
        }],
        hooks: &[],
    },
];
#[allow(clippy::excessive_precision)]
const ROLLING_30HZ: &[RecordedTouchFrame] = &[
    RecordedTouchFrame {
        frame: 4804,
        time: 215.6095,
        ball: RecordedBody {
            location: [-531.3321, 1158.8870, 93.1500],
            rotation: [-0.0034, 0.9233, 0.3810, 0.0486],
            velocity: [898.7080, -763.4577, 0.0000],
            angular_velocity: [409.6431, 437.7559, 23.6287],
        },
        cars: &[RecordedCar {
            index: 3,
            body_id: 29,
            is_team_0: false,
            body: RecordedBody {
                location: [-500.5455, 1473.4810, 25.2461],
                rotation: [0.0054, 0.0065, -0.6301, 0.7765],
                velocity: [421.3810, -2234.5710, 303.0259],
                angular_velocity: [0.1618, -0.6984, 104.5684],
            },
            dodge_active: false,
        }],
        hooks: &[],
    },
    RecordedTouchFrame {
        frame: 4805,
        time: 215.6479,
        ball: RecordedBody {
            location: [-497.0480, 1129.7560, 93.1500],
            rotation: [0.0286, 0.8911, 0.4518, -0.0313],
            velocity: [890.7744, -757.1691, 0.0000],
            angular_velocity: [408.1622, 439.1808, 22.7012],
        },
        cars: &[RecordedCar {
            index: 3,
            body_id: 29,
            is_team_0: false,
            body: RecordedBody {
                location: [-483.2451, 1388.4100, 37.2279],
                rotation: [0.0054, 0.0065, -0.6114, 0.7913],
                velocity: [457.9610, -2213.7510, 313.0774],
                angular_velocity: [0.3310, -1.0710, 126.9387],
            },
            dodge_active: false,
        }],
        hooks: &[],
    },
    RecordedTouchFrame {
        frame: 4806,
        time: 215.6859,
        ball: RecordedBody {
            location: [-463.3670, 1101.1150, 93.1500],
            rotation: [-0.0602, -0.8475, -0.5157, 0.1103],
            velocity: [882.9269, -750.9185, 0.0000],
            angular_velocity: [406.7871, 440.5002, 21.8133],
        },
        cars: &[RecordedCar {
            index: 3,
            body_id: 29,
            is_team_0: false,
            body: RecordedBody {
                location: [-465.8166, 1304.2330, 48.5487],
                rotation: [0.0054, 0.0065, -0.5930, 0.8051],
                velocity: [457.9610, -2213.7510, 288.3490],
                angular_velocity: [0.3310, -1.0710, 117.9239],
            },
            dodge_active: false,
        }],
        hooks: &[],
    },
    RecordedTouchFrame {
        frame: 4807,
        time: 215.7235,
        ball: RecordedBody {
            location: [-426.8854, 1049.8980, 95.1700],
            rotation: [-0.0927, -0.7968, -0.5680, 0.1838],
            velocity: [1045.5890, -2547.0890, 170.6851],
            angular_velocity: [341.5910, 423.2510, -6.3910],
        },
        cars: &[RecordedCar {
            index: 3,
            body_id: 29,
            is_team_0: false,
            body: RecordedBody {
                location: [-433.5965, 1228.8720, 57.7493],
                rotation: [-0.0207, 0.0337, -0.5948, 0.8029],
                velocity: [1049.8910, -1839.4110, 215.7937],
                angular_velocity: [-64.1094, 445.8686, -177.2730],
            },
            dodge_active: true,
        }],
        hooks: &[(4807, 215.71100, 3)],
    },
];
