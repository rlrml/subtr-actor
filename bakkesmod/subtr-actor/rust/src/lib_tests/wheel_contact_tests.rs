#[test]
fn wheel_contact_source_rejects_a_captured_ground_ball_challenge() {
    // Two consecutive samples of the orange car rising past a ball rolling on the turf.
    let samples = [
        (
            45_272,
            422.949_34,
            0.024_719,
            [32.865, -59.7085, 92.28],
            [171.574, -458.734, 0.0],
            [130.746_93, 78.344_765, 127.172_98],
            [-0.208_019, -0.075_901, -0.924_923, 0.309_004],
            [72.593, -208.091, 163.378],
            [-167.600, 191.689, -40.659],
        ),
        (
            45_273,
            422.974,
            0.024_658,
            [37.0024, -70.9893, 92.28],
            [166.187, -456.425, 0.0],
            [132.555_66, 73.224_02, 130.925_55],
            [-0.235_192, -0.086_152, -0.919_817, 0.301_993],
            [73.764, -207.199, 146.585],
            [-156.306, 178.122, -38.683],
        ),
    ];
    let vec3 = |[x, y, z]: [f32; 3]| SaVec3 { x, y, z };
    for (process, expected_count) in [
        (
            subtr_actor_bakkesmod_process_frame as unsafe extern "C" fn(_, _) -> _,
            1,
        ),
        (subtr_actor_bakkesmod_process_wheel_contact_frame, 0),
    ] {
        let engine = subtr_actor_bakkesmod_engine_create();
        for (number, time, dt, ball_pos, ball_vel, car_pos, [x, y, z, w], car_vel, car_spin) in
            samples
        {
            let mut player = player_at_index(5, false, vec3(car_pos));
            player.rigid_body = rigid_body(vec3(car_pos), vec3(car_vel));
            player.rigid_body.rotation = SaQuat { x, y, z, w };
            player.rigid_body.angular_velocity = vec3(car_spin);
            player.jump_active = 1;
            player.has_car_body_id = 1;
            player.car_body_id = 30;
            let players = [player];
            let mut frame =
                live_frame(number, rigid_body(vec3(ball_pos), vec3(ball_vel)), &players);
            frame.has_kickoff_countdown_time = 1;
            frame.time = time;
            frame.dt = dt;
            frame.has_possession_team = 1;
            frame.seconds_remaining = 12;
            assert_eq!(unsafe { process(engine, &frame) }, 0);
        }
        assert_eq!(unsafe { subtr_actor_bakkesmod_finish(engine) }, 0);
        let result = live_analysis_node_json_value(engine, "dodge_reset");
        let events = result["events"].as_array().unwrap();
        assert_eq!(events.len(), expected_count);
        if let Some(event) = events.first() {
            assert_eq!(event["frame"], 45_273);
            assert_eq!(event["counter_value"], 0);
            assert_eq!(event["on_ball"], true);
        }
        unsafe { subtr_actor_bakkesmod_engine_destroy(engine) };
    }
}

#[test]
fn verified_wheels_credit_a_reset_below_the_estimated_height_cutoff() {
    let engine = subtr_actor_bakkesmod_engine_create();
    let car = player_at_index(
        3,
        false,
        SaVec3 {
            x: 107.20,
            y: 108.15,
            z: 93.84,
        },
    );
    let players = [car];
    let ball = rigid_body(
        SaVec3 {
            x: 128.83,
            y: 14.79,
            z: 99.71,
        },
        SaVec3::default(),
    );
    let mut frame = live_frame(22_331, ball, &players);
    frame.time = 190.73;
    let refresh = SaDodgeRefreshedEvent {
        player_index: 3,
        counter_value: 1,
        ..Default::default()
    };
    frame.dodge_refreshes = &refresh;
    frame.dodge_refresh_count = 1;
    assert_eq!(
        unsafe { subtr_actor_bakkesmod_process_wheel_contact_frame(engine, &frame) },
        0
    );
    assert_eq!(unsafe { subtr_actor_bakkesmod_finish(engine) }, 0);
    let result = live_analysis_node_json_value(engine, "dodge_reset");
    assert_eq!(result["events"][0]["on_ball"], true);
    unsafe { subtr_actor_bakkesmod_engine_destroy(engine) };
}

#[test]
fn wheel_contact_and_subsequent_dodge_need_a_separate_conversion_touch() {
    let engine = subtr_actor_bakkesmod_engine_create();
    let mut player = player_at_index(
        0,
        true,
        SaVec3 {
            x: 0.0,
            y: 32.0,
            z: 795.0,
        },
    );
    let mut ball = rigid_body(
        SaVec3 {
            x: 0.0,
            y: 32.0,
            z: 900.0,
        },
        SaVec3::default(),
    );
    let refresh = SaDodgeRefreshedEvent {
        is_team_0: 1,
        counter_value: 1,
        ..Default::default()
    };
    let touch = SaTouchEvent {
        has_player: 1,
        is_team_0: 1,
        ..Default::default()
    };
    for (frame_number, time) in [(215, 2.364), (239, 2.564), (253, 2.685)] {
        player.dodge_active = u8::from(frame_number >= 239);
        ball.location.y = if frame_number == 239 { 600.0 } else { 32.0 };
        let players = [player];
        let mut frame = live_frame(frame_number, ball, &players);
        frame.time = time;
        if frame_number == 215 {
            frame.dodge_refreshes = &refresh;
            frame.dodge_refresh_count = 1;
        } else if frame_number == 253 {
            frame.touches = &touch;
            frame.touch_count = 1;
        }
        assert_eq!(
            unsafe { subtr_actor_bakkesmod_process_wheel_contact_frame(engine, &frame) },
            0
        );
        let result = live_analysis_node_json_value(engine, "dodge_reset");
        assert_eq!(result["events"][0]["used"], frame_number == 253);
    }
    let result = live_analysis_node_json_value(engine, "dodge_reset");
    let latency = result["events"][0]["time_to_use"].as_f64().unwrap();
    assert!((latency - 0.321).abs() < 0.001);
    unsafe { subtr_actor_bakkesmod_engine_destroy(engine) };
}
