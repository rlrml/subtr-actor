/// One bot in the pair 1 offline 3v3 capture: a powerslide that ends just
/// after it scores, then the goal replay re-rendering that powerslide
/// (frame, time, host phase code, powerslide, location).
#[allow(clippy::excessive_precision)]
const LIVE_GOAL_REPLAY_POWERSLIDE: &[(u64, f32, i32, bool, [f32; 3])] = &[
    (7720, 67.9453, 0, false, [-2880.57, 4024.26, 18.64]),
    (7721, 67.9578, 0, false, [-2907.59, 4034.38, 18.64]),
    (7722, 67.96613, 0, false, [-2925.60, 4041.13, 18.64]),
    (7723, 67.97446, 0, false, [-2943.61, 4047.88, 18.64]),
    (7724, 67.98696, 0, false, [-2970.62, 4058.01, 18.64]),
    (7725, 67.99529, 0, true, [-2988.61, 4064.74, 18.64]),
    (7726, 68.00362, 0, true, [-3006.57, 4071.43, 18.64]),
    (7727, 68.01612, 0, true, [-3033.55, 4081.35, 18.64]),
    (7728, 68.02445, 0, true, [-3051.57, 4087.86, 18.64]),
    (7729, 68.03695, 0, true, [-3078.64, 4097.46, 18.64]),
    (7730, 68.04528, 0, true, [-3096.71, 4103.75, 18.64]),
    (7731, 68.05361, 0, true, [-3114.81, 4109.94, 18.64]),
    (7732, 68.06194, 0, true, [-3132.94, 4116.03, 18.64]),
    (7733, 68.07027, 0, true, [-3151.10, 4122.00, 18.64]),
    (7734, 68.07861, 0, true, [-3169.29, 4127.86, 18.64]),
    (7735, 68.08694, 0, true, [-3187.50, 4133.60, 18.64]),
    (7736, 68.09527, 0, true, [-3205.74, 4139.20, 18.64]),
    (7737, 68.1036, 0, true, [-3224.01, 4144.67, 18.64]),
    (7738, 68.11193, 0, true, [-3242.31, 4150.00, 18.64]),
    (7739, 68.12026, 0, true, [-3260.62, 4155.19, 18.64]),
    (7740, 68.12859, 0, true, [-3278.96, 4160.25, 18.64]),
    (7741, 68.13693, 0, true, [-3297.32, 4165.17, 18.64]),
    (7742, 68.14943, 0, false, [-3324.87, 4172.31, 18.64]),
    (7743, 68.15776, 0, false, [-3343.26, 4176.91, 18.64]),
    (7744, 68.16609, 0, false, [-3361.64, 4181.38, 18.64]),
    (7745, 68.17442, 0, false, [-3380.01, 4185.71, 18.64]),
    (7746, 68.18275, 0, false, [-3398.38, 4189.87, 18.64]),
    (7747, 68.19109, 0, false, [-3416.73, 4193.86, 18.64]),
    (8736, 76.98683, 86, false, [-2933.79, 4044.20, 18.64]),
    (8737, 76.99516, 86, false, [-2951.83, 4050.96, 18.64]),
    (8738, 77.00349, 86, false, [-2969.88, 4057.73, 18.64]),
    (8739, 77.01183, 86, false, [-2987.93, 4064.49, 18.64]),
    (8740, 77.02016, 86, false, [-3005.97, 4071.26, 18.64]),
    (8741, 77.02849, 86, false, [-3024.01, 4078.02, 18.64]),
    (8742, 77.03682, 86, true, [-3042.05, 4084.78, 18.64]),
    (8743, 77.04515, 86, true, [-3060.14, 4091.36, 18.64]),
    (8744, 77.05348, 86, true, [-3078.28, 4097.75, 18.64]),
    (8745, 77.06181, 86, true, [-3096.45, 4104.05, 18.64]),
    (8746, 77.07014, 86, true, [-3114.63, 4110.25, 18.64]),
    (8747, 77.07848, 86, true, [-3132.85, 4116.33, 18.64]),
    (8748, 77.08681, 86, true, [-3151.09, 4122.29, 18.64]),
    (8749, 77.09514, 86, true, [-3169.36, 4128.12, 18.64]),
    (8750, 77.10347, 86, true, [-3187.67, 4133.80, 18.64]),
    (8751, 77.1118, 86, true, [-3205.99, 4139.37, 18.64]),
    (8752, 77.12013, 86, true, [-3224.34, 4144.79, 18.64]),
    (8753, 77.12846, 86, true, [-3242.72, 4150.05, 18.64]),
    (8754, 77.1368, 86, true, [-3261.12, 4155.14, 18.64]),
    (8755, 77.14513, 86, true, [-3279.52, 4160.12, 18.64]),
    (8756, 77.15346, 86, true, [-3297.94, 4164.97, 18.64]),
    (8757, 77.16179, 86, true, [-3316.37, 4169.64, 18.64]),
    (8758, 77.17012, 86, false, [-3334.82, 4174.14, 18.64]),
    (8759, 77.18262, 86, false, [-3362.51, 4180.82, 18.64]),
    (8760, 77.19095, 86, false, [-3380.99, 4185.11, 18.64]),
    (8761, 77.19928, 86, false, [-3399.47, 4189.22, 18.64]),
    (8762, 77.20761, 86, false, [-3417.95, 4193.14, 18.64]),
    (8763, 77.21594, 86, false, [-3436.31, 4196.93, 18.65]),
];

fn goal_replay_powerslide_times(stride: usize, client: bool) -> Vec<(f64, bool)> {
    let engine = subtr_actor_bakkesmod_engine_create();
    let mut previous_time = None;
    for (index, &(frame_number, time, phase, powerslide, location)) in LIVE_GOAL_REPLAY_POWERSLIDE
        .iter()
        .enumerate()
        .filter(|(index, _)| (index + 1) % stride == 0)
    {
        let [x, y, z] = location;
        let mut player = player_at_index(1, false, SaVec3 { x, y, z });
        player.powerslide_active = u8::from(powerslide);
        let players = [player];
        let mut frame = live_frame(frame_number, SaRigidBody::default(), &players);
        frame.time = time;
        frame.dt = previous_time.map_or(0.0, |previous| time - previous);
        if phase != 0 {
            frame.game_state = if client {
                subtr_actor::GAME_STATE_GOAL_SCORED_REPLAY
            } else {
                phase
            };
            frame.has_game_state = 1;
        }
        let status = unsafe {
            if client {
                subtr_actor_bakkesmod_process_client_frame(engine, &frame, 1)
            } else {
                subtr_actor_bakkesmod_process_frame(engine, &frame)
            }
        };
        assert_eq!(status, 0, "row {index}");
        previous_time = Some(time);
    }
    assert_eq!(unsafe { subtr_actor_bakkesmod_finish(engine) }, 0);
    let events = live_events_json_value(engine);
    unsafe { subtr_actor_bakkesmod_engine_destroy(engine) };
    events["events"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|event| event["meta"]["stream"] == "powerslide")
        .map(|event| {
            let payload = &event["payload"]["payload"];
            (
                payload["time"].as_f64().unwrap(),
                payload["active"].as_bool().unwrap(),
            )
        })
        .collect()
}

#[test]
fn goal_replay_playback_is_not_analyzed_but_the_celebration_is() {
    for client in [false, true] {
        for stride in [1, 4] {
            let events = goal_replay_powerslide_times(stride, client);
            let activity: Vec<_> = events.iter().map(|&(_, active)| active).collect();
            assert_eq!(activity, [true, false], "stride {stride}, client {client}");
            assert!(
                events.iter().all(|&(time, _)| time < 68.2),
                "stride {stride}, client {client}: {events:?}"
            );
        }
    }
}
