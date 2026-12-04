#[test]
fn exposes_full_stats_timeline_json_after_processing_frames() {
    let engine = subtr_actor_bakkesmod_engine_create();
    let blue_name = std::ffi::CString::new("Blue Live").unwrap();
    let mut players = [player_at_index(
        0,
        true,
        SaVec3 {
            x: -100.0,
            y: -200.0,
            z: 92.75,
        },
    )];
    players[0].player_name = blue_name.as_ptr();

    for (frame_number, time) in [(9, 1.75), (10, 1.766)] {
        let frame = SaLiveFrame {
            frame_number,
            time,
            dt: 0.016,
            seconds_remaining: 298,
            has_seconds_remaining: 1,
            ball_has_been_hit: 1,
            has_ball_has_been_hit: 1,
            live_play: 1,
            players: players.as_ptr(),
            player_count: players.len(),
            ..SaLiveFrame::default()
        };
        assert_eq!(
            unsafe { subtr_actor_bakkesmod_process_frame(engine, &frame) },
            0
        );
    }

    let json_len = unsafe { subtr_actor_bakkesmod_timeline_json_len(engine) };
    assert!(json_len > 0);
    let mut bytes = vec![0; json_len];
    let written = unsafe {
        subtr_actor_bakkesmod_write_timeline_json(engine, bytes.as_mut_ptr(), bytes.len())
    };
    assert_eq!(written, json_len);

    let value: serde_json::Value =
        serde_json::from_slice(&bytes).expect("timeline json should be valid");
    assert!(value.get("config").is_some());
    assert!(value.get("events").is_some());
    assert_eq!(value["replay_meta"]["team_zero"][0]["name"], "Blue Live");
    let frames = value["frames"].as_array().expect("frames array");
    assert_eq!(frames.len(), 2);
    assert_eq!(frames[0]["frame_number"], 9);
    assert_eq!(frames[1]["frame_number"], 10);
    assert_eq!(
        unsafe { subtr_actor_bakkesmod_write_timeline_json(engine, ptr::null_mut(), 10) },
        0
    );
    unsafe { subtr_actor_bakkesmod_engine_destroy(engine) };
}

#[test]
fn exposes_stats_collector_module_json_after_processing_frame() {
    let engine = subtr_actor_bakkesmod_engine_create();
    let blue_name = std::ffi::CString::new("Blue Live").unwrap();
    let mut players = [player_at_index(
        0,
        true,
        SaVec3 {
            x: -100.0,
            y: -200.0,
            z: 92.75,
        },
    )];
    players[0].player_name = blue_name.as_ptr();
    let frame = SaLiveFrame {
        frame_number: 9,
        time: 1.75,
        dt: 0.016,
        seconds_remaining: 298,
        has_seconds_remaining: 1,
        ball_has_been_hit: 1,
        has_ball_has_been_hit: 1,
        live_play: 1,
        players: players.as_ptr(),
        player_count: players.len(),
        ..SaLiveFrame::default()
    };

    assert_eq!(
        unsafe { subtr_actor_bakkesmod_process_frame(engine, &frame) },
        0
    );
    let json_len = unsafe { subtr_actor_bakkesmod_stats_json_len(engine) };
    assert!(json_len > 0);
    let mut bytes = vec![0; json_len];
    let written =
        unsafe { subtr_actor_bakkesmod_write_stats_json(engine, bytes.as_mut_ptr(), bytes.len()) };
    assert_eq!(written, json_len);

    let value: serde_json::Value =
        serde_json::from_slice(&bytes).expect("stats json should be valid");
    let module_names = value["module_names"]
        .as_array()
        .expect("module names should be an array");
    assert_eq!(module_names.len(), default_stats_module_names().len());
    for module_name in default_stats_module_names() {
        assert!(
            module_names.iter().any(|name| name == module_name),
            "stats json should expose stats module {module_name}"
        );
        assert!(
            value["modules"].get(module_name).is_some(),
            "stats json should include module payload for {module_name}"
        );
    }
    assert!(value["config"].get("positioning").is_some());
    assert!(value["modules"].get("core").is_some());
    assert!(value["modules"].get("boost").is_some());
    assert!(value["modules"].get("demo").is_some());
    assert_eq!(value["frame"]["frame_number"], 9);
    assert_eq!(
        value["frame"]["modules"]["core"]["player_stats"]
            .as_array()
            .expect("core frame player stats should be an array")
            .len(),
        1
    );
    let frame_modules = value["frame"]["modules"]
        .as_object()
        .expect("frame modules should be an object");
    for module_name in default_stats_module_names() {
        assert!(
            frame_modules.contains_key(*module_name),
            "stats frame should include module payload for {module_name}"
        );
    }
    assert_eq!(
        unsafe { subtr_actor_bakkesmod_write_stats_json(engine, ptr::null_mut(), 10) },
        0
    );
    unsafe { subtr_actor_bakkesmod_engine_destroy(engine) };
}

#[test]
fn exposes_current_timeline_frame_json_after_processing_frame() {
    let engine = subtr_actor_bakkesmod_engine_create();
    let blue_name = std::ffi::CString::new("Blue Live").unwrap();
    let orange_name = std::ffi::CString::new("Orange Live").unwrap();
    let mut players = [
        player_at_index(
            0,
            true,
            SaVec3 {
                x: -100.0,
                y: -200.0,
                z: 92.75,
            },
        ),
        player_at_index(
            1,
            false,
            SaVec3 {
                x: 100.0,
                y: 200.0,
                z: 92.75,
            },
        ),
    ];
    players[0].player_name = blue_name.as_ptr();
    players[1].player_name = orange_name.as_ptr();
    let frame = SaLiveFrame {
        frame_number: 9,
        time: 1.75,
        dt: 0.016,
        seconds_remaining: 298,
        has_seconds_remaining: 1,
        ball_has_been_hit: 1,
        has_ball_has_been_hit: 1,
        live_play: 1,
        players: players.as_ptr(),
        player_count: players.len(),
        ..SaLiveFrame::default()
    };

    assert_eq!(
        unsafe { subtr_actor_bakkesmod_process_frame(engine, &frame) },
        0
    );
    let json_len = unsafe { subtr_actor_bakkesmod_frame_json_len(engine) };
    assert!(json_len > 0);
    let mut bytes = vec![0; json_len];
    let written =
        unsafe { subtr_actor_bakkesmod_write_frame_json(engine, bytes.as_mut_ptr(), bytes.len()) };
    assert_eq!(written, json_len);

    let value: serde_json::Value =
        serde_json::from_slice(&bytes).expect("frame json should be valid");
    assert_eq!(value["frame_number"], 9);
    assert_eq!(value["seconds_remaining"], 298);
    assert_eq!(value["gameplay_phase"], "active_play");
    assert_eq!(value["players"].as_array().expect("players array").len(), 2);
    assert_eq!(value["players"][0]["name"], "Blue Live");
    assert_eq!(value["players"][0]["is_team_0"], true);
    assert_eq!(value["players"][1]["name"], "Orange Live");
    assert_eq!(value["players"][1]["is_team_0"], false);
    assert!(value.get("team_zero").is_some());
    assert!(value.get("team_one").is_some());
    let team_module_names = [
        "fifty_fifty",
        "possession",
        "ball_half",
        "ball_third",
        "rotation",
        "rush",
        "core",
        "backboard",
        "double_tap",
        "one_timer",
        "pass",
        "ball_carry",
        "air_dribble",
        "boost",
        "bump",
        "half_volley",
        "pinch",
        "movement",
        "powerslide",
        "demo",
    ];
    let player_module_names = [
        "core",
        "backboard",
        "ceiling_shot",
        "wall_aerial",
        "wall_aerial_shot",
        "double_tap",
        "one_timer",
        "pass",
        "fifty_fifty",
        "speed_flip",
        "half_flip",
        "half_volley",
        "pinch",
        "wavedash",
        "touch",
        "whiff",
        "flick",
        "dodge_reset",
        "ball_carry",
        "air_dribble",
        "boost",
        "bump",
        "movement",
        "positioning",
        "rotation",
        "powerslide",
        "demo",
    ];
    for module_name in team_module_names {
        assert!(
            value["team_zero"].get(module_name).is_some(),
            "typed stats frame should include team_zero.{module_name}"
        );
        assert!(
            value["team_one"].get(module_name).is_some(),
            "typed stats frame should include team_one.{module_name}"
        );
    }
    for module_name in player_module_names {
        assert!(
            value["players"][0].get(module_name).is_some(),
            "typed stats frame should include player module {module_name}"
        );
    }
    assert_eq!(
        unsafe { subtr_actor_bakkesmod_write_frame_json(engine, ptr::null_mut(), 10) },
        0
    );
    unsafe { subtr_actor_bakkesmod_engine_destroy(engine) };
}

#[test]
fn process_frame_generates_live_touch_events_for_graph_input() {
    let engine = subtr_actor_bakkesmod_engine_create();
    let players = [player_at(SaVec3 {
        x: 0.0,
        y: 0.0,
        z: 92.75,
    })];
    let first = live_frame(
        1,
        rigid_body(
            SaVec3 {
                x: 0.0,
                y: 0.0,
                z: 92.75,
            },
            SaVec3::default(),
        ),
        &players,
    );
    let second = live_frame(
        2,
        rigid_body(
            SaVec3 {
                x: 0.0,
                y: 0.0,
                z: 92.75,
            },
            SaVec3 {
                x: 300.0,
                y: 0.0,
                z: 0.0,
            },
        ),
        &players,
    );

    assert_eq!(
        unsafe { subtr_actor_bakkesmod_process_frame(engine, &first) },
        0
    );
    assert_eq!(
        unsafe { subtr_actor_bakkesmod_process_frame(engine, &second) },
        0
    );

    let engine_ref = unsafe { engine.as_ref().expect("engine should be valid") };
    let frame_events = engine_ref
        .graph
        .state::<FrameEventsState>()
        .expect("full analysis graph should expose frame events state");
    assert_eq!(frame_events.touch_events.len(), 1);
    assert_eq!(frame_events.touch_events[0].frame, 2);
    assert_eq!(
        frame_events.touch_events[0].player,
        Some(RemoteId::SplitScreen(0))
    );
    unsafe { subtr_actor_bakkesmod_engine_destroy(engine) };
}

#[test]
fn process_frame_does_not_infer_live_dodge_refreshed_events_from_touch_geometry() {
    let engine = subtr_actor_bakkesmod_engine_create();
    let players = [player_at(SaVec3 {
        x: 0.0,
        y: 0.0,
        z: 180.0,
    })];
    let first = live_frame(
        1,
        rigid_body(
            SaVec3 {
                x: 0.0,
                y: 0.0,
                z: 180.0,
            },
            SaVec3::default(),
        ),
        &players,
    );
    let second = live_frame(
        2,
        rigid_body(
            SaVec3 {
                x: 0.0,
                y: 0.0,
                z: 180.0,
            },
            SaVec3 {
                x: 300.0,
                y: 0.0,
                z: 0.0,
            },
        ),
        &players,
    );

    assert_eq!(
        unsafe { subtr_actor_bakkesmod_process_frame(engine, &first) },
        0
    );
    assert_eq!(
        unsafe { subtr_actor_bakkesmod_process_frame(engine, &second) },
        0
    );

    let engine_ref = unsafe { engine.as_ref().expect("engine should be valid") };
    let frame_events = engine_ref
        .graph
        .state::<FrameEventsState>()
        .expect("full analysis graph should expose frame events state");
    assert!(frame_events.dodge_refreshed_events.is_empty());
    unsafe { subtr_actor_bakkesmod_engine_destroy(engine) };
}

#[test]
fn explicit_dodge_refreshed_events_suppress_inferred_duplicates() {
    let engine = subtr_actor_bakkesmod_engine_create();
    let players = [player_at(SaVec3 {
        x: 0.0,
        y: 0.0,
        z: 180.0,
    })];
    let touches = [SaTouchEvent {
        timing: SaEventTiming::default(),
        player_index: 0,
        has_player: 1,
        is_team_0: 1,
        closest_approach_distance: 10.0,
        has_closest_approach_distance: 1,
    }];
    let dodge_refreshes = [SaDodgeRefreshedEvent {
        timing: SaEventTiming::default(),
        player_index: 0,
        is_team_0: 1,
        counter_value: 7,
        ..Default::default()
    }];
    let mut frame = live_frame(
        1,
        rigid_body(
            SaVec3 {
                x: 0.0,
                y: 0.0,
                z: 180.0,
            },
            SaVec3 {
                x: 300.0,
                y: 0.0,
                z: 0.0,
            },
        ),
        &players,
    );
    frame.touches = touches.as_ptr();
    frame.touch_count = touches.len();
    frame.dodge_refreshes = dodge_refreshes.as_ptr();
    frame.dodge_refresh_count = dodge_refreshes.len();

    assert_eq!(
        unsafe { subtr_actor_bakkesmod_process_frame(engine, &frame) },
        0
    );

    let engine_ref = unsafe { engine.as_ref().expect("engine should be valid") };
    let frame_events = engine_ref
        .graph
        .state::<FrameEventsState>()
        .expect("full analysis graph should expose frame events state");
    assert_eq!(frame_events.dodge_refreshed_events.len(), 1);
    assert_eq!(frame_events.dodge_refreshed_events[0].counter_value, 7);
    assert_eq!(
        frame_events.dodge_refreshed_events[0].player,
        RemoteId::SplitScreen(0)
    );
    unsafe { subtr_actor_bakkesmod_engine_destroy(engine) };
}

#[test]
fn duplicate_explicit_live_dodge_refresh_counters_are_suppressed_for_graph_input() {
    let engine = subtr_actor_bakkesmod_engine_create();
    let players = [player_at(SaVec3 {
        x: 0.0,
        y: 0.0,
        z: 180.0,
    })];
    let dodge_refreshes = [
        SaDodgeRefreshedEvent {
            timing: SaEventTiming::default(),
            player_index: 0,
            is_team_0: 1,
            counter_value: 7,
            ..Default::default()
        },
        SaDodgeRefreshedEvent {
            timing: SaEventTiming::default(),
            player_index: 0,
            is_team_0: 1,
            counter_value: 7,
            ..Default::default()
        },
    ];
    let mut frame = live_frame(
        1,
        rigid_body(
            SaVec3 {
                x: 0.0,
                y: 0.0,
                z: 180.0,
            },
            SaVec3::default(),
        ),
        &players,
    );
    frame.dodge_refreshes = dodge_refreshes.as_ptr();
    frame.dodge_refresh_count = dodge_refreshes.len();

    assert_eq!(
        unsafe { subtr_actor_bakkesmod_process_frame(engine, &frame) },
        0
    );

    let engine_ref = unsafe { engine.as_ref().expect("engine should be valid") };
    let frame_events = engine_ref
        .graph
        .state::<FrameEventsState>()
        .expect("full analysis graph should expose frame events state");
    assert_eq!(frame_events.dodge_refreshed_events.len(), 1);
    assert_eq!(frame_events.dodge_refreshed_events[0].counter_value, 7);
    assert_eq!(
        frame_events.dodge_refreshed_events[0].player,
        RemoteId::SplitScreen(0)
    );
    unsafe { subtr_actor_bakkesmod_engine_destroy(engine) };
}

#[test]
fn explicit_live_dodge_refresh_counters_are_monotonic_for_graph_input() {
    let engine = subtr_actor_bakkesmod_engine_create();
    let players = [player_at(SaVec3 {
        x: 0.0,
        y: 0.0,
        z: 180.0,
    })];
    let first_dodge_refreshes = [SaDodgeRefreshedEvent {
        timing: SaEventTiming::default(),
        player_index: 0,
        is_team_0: 1,
        counter_value: 7,
        ..Default::default()
    }];
    let second_dodge_refreshes = [
        SaDodgeRefreshedEvent {
            timing: SaEventTiming::default(),
            player_index: 0,
            is_team_0: 1,
            counter_value: 7,
            ..Default::default()
        },
        SaDodgeRefreshedEvent {
            timing: SaEventTiming::default(),
            player_index: 0,
            is_team_0: 1,
            counter_value: 8,
            ..Default::default()
        },
    ];
    let mut first = live_frame(
        1,
        rigid_body(
            SaVec3 {
                x: 0.0,
                y: 0.0,
                z: 180.0,
            },
            SaVec3::default(),
        ),
        &players,
    );
    let mut second = live_frame(
        2,
        rigid_body(
            SaVec3 {
                x: 0.0,
                y: 0.0,
                z: 180.0,
            },
            SaVec3::default(),
        ),
        &players,
    );
    first.dodge_refreshes = first_dodge_refreshes.as_ptr();
    first.dodge_refresh_count = first_dodge_refreshes.len();
    second.dodge_refreshes = second_dodge_refreshes.as_ptr();
    second.dodge_refresh_count = second_dodge_refreshes.len();

    assert_eq!(
        unsafe { subtr_actor_bakkesmod_process_frame(engine, &first) },
        0
    );
    assert_eq!(
        unsafe { subtr_actor_bakkesmod_process_frame(engine, &second) },
        0
    );

    let engine_ref = unsafe { engine.as_ref().expect("engine should be valid") };
    let frame_events = engine_ref
        .graph
        .state::<FrameEventsState>()
        .expect("full analysis graph should expose frame events state");
    assert_eq!(frame_events.dodge_refreshed_events.len(), 1);
    assert_eq!(frame_events.dodge_refreshed_events[0].counter_value, 8);
    assert_eq!(frame_events.dodge_refreshed_events[0].frame, 2);
    unsafe { subtr_actor_bakkesmod_engine_destroy(engine) };
}

#[test]
fn stale_explicit_live_dodge_refresh_suppresses_inferred_duplicate() {
    let engine = subtr_actor_bakkesmod_engine_create();
    let players = [player_at(SaVec3 {
        x: 0.0,
        y: 0.0,
        z: 180.0,
    })];
    let first_dodge_refreshes = [SaDodgeRefreshedEvent {
        timing: SaEventTiming::default(),
        player_index: 0,
        is_team_0: 1,
        counter_value: 7,
        ..Default::default()
    }];
    let stale_dodge_refreshes = [SaDodgeRefreshedEvent {
        timing: SaEventTiming::default(),
        player_index: 0,
        is_team_0: 1,
        counter_value: 7,
        ..Default::default()
    }];
    let touches = [SaTouchEvent {
        timing: SaEventTiming::default(),
        player_index: 0,
        has_player: 1,
        is_team_0: 1,
        closest_approach_distance: 10.0,
        has_closest_approach_distance: 1,
    }];
    let mut first = live_frame(
        1,
        rigid_body(
            SaVec3 {
                x: 0.0,
                y: 0.0,
                z: 180.0,
            },
            SaVec3::default(),
        ),
        &players,
    );
    let mut second = live_frame(
        2,
        rigid_body(
            SaVec3 {
                x: 0.0,
                y: 0.0,
                z: 180.0,
            },
            SaVec3 {
                x: 300.0,
                y: 0.0,
                z: 0.0,
            },
        ),
        &players,
    );
    first.dodge_refreshes = first_dodge_refreshes.as_ptr();
    first.dodge_refresh_count = first_dodge_refreshes.len();
    second.touches = touches.as_ptr();
    second.touch_count = touches.len();
    second.dodge_refreshes = stale_dodge_refreshes.as_ptr();
    second.dodge_refresh_count = stale_dodge_refreshes.len();

    assert_eq!(
        unsafe { subtr_actor_bakkesmod_process_frame(engine, &first) },
        0
    );
    assert_eq!(
        unsafe { subtr_actor_bakkesmod_process_frame(engine, &second) },
        0
    );

    let engine_ref = unsafe { engine.as_ref().expect("engine should be valid") };
    let frame_events = engine_ref
        .graph
        .state::<FrameEventsState>()
        .expect("full analysis graph should expose frame events state");
    assert_eq!(frame_events.touch_events.len(), 1);
    assert!(frame_events.dodge_refreshed_events.is_empty());
    unsafe { subtr_actor_bakkesmod_engine_destroy(engine) };
}

#[test]
fn explicit_dodge_refreshed_events_feed_live_touch_state() {
    let engine = subtr_actor_bakkesmod_engine_create();
    let players = [player_at(SaVec3 {
        x: 0.0,
        y: 0.0,
        z: 180.0,
    })];
    let dodge_refreshes = [SaDodgeRefreshedEvent {
        timing: SaEventTiming::default(),
        player_index: 0,
        is_team_0: 1,
        counter_value: 7,
        ..Default::default()
    }];
    let mut frame = live_frame(
        1,
        rigid_body(
            SaVec3 {
                x: 0.0,
                y: 0.0,
                z: 180.0,
            },
            SaVec3::default(),
        ),
        &players,
    );
    frame.dodge_refreshes = dodge_refreshes.as_ptr();
    frame.dodge_refresh_count = dodge_refreshes.len();

    assert_eq!(
        unsafe { subtr_actor_bakkesmod_process_frame(engine, &frame) },
        0
    );

    let engine_ref = unsafe { engine.as_ref().expect("engine should be valid") };
    let frame_events = engine_ref
        .graph
        .state::<FrameEventsState>()
        .expect("full analysis graph should expose frame events state");
    assert_eq!(frame_events.touch_events.len(), 1);
    assert_eq!(
        frame_events.touch_events[0].player,
        Some(RemoteId::SplitScreen(0))
    );
    assert_eq!(frame_events.dodge_refreshed_events.len(), 1);

    let touch_state = engine_ref
        .graph
        .state::<TouchState>()
        .expect("full analysis graph should expose touch state");
    assert_eq!(touch_state.touch_events.len(), 1);
    assert_eq!(
        touch_state.touch_events[0].player,
        Some(RemoteId::SplitScreen(0))
    );
    unsafe { subtr_actor_bakkesmod_engine_destroy(engine) };
}

#[test]
fn drains_live_events_before_finish_during_gameplay() {
    let engine = subtr_actor_bakkesmod_engine_create();
    let players = [player_at_index(
        0,
        true,
        SaVec3 {
            x: 0.0,
            y: 0.0,
            z: 20.0,
        },
    )];

    let shot_events = [SaPlayerStatEvent {
        timing: SaEventTiming {
            frame_number: 1,
            time: 1.0,
            seconds_remaining: 299,
            has_timing: 1,
            has_seconds_remaining: 1,
        },
        player_index: 0,
        is_team_0: 1,
        kind: SaPlayerStatEventKind::Shot as u32,
        ..SaPlayerStatEvent::default()
    }];
    let mut first = live_frame(
        1,
        rigid_body(
            SaVec3 {
                x: 0.0,
                y: 200.0,
                z: 92.75,
            },
            SaVec3::default(),
        ),
        &players,
    );
    first.time = 1.0;
    first.has_live_play = 1;
    first.player_stat_events = shot_events.as_ptr();
    first.player_stat_event_count = shot_events.len();

    assert_eq!(
        unsafe { subtr_actor_bakkesmod_process_frame(engine, &first) },
        0
    );

    let mut drained = [SaMechanicEvent {
        kind: SaMechanicKind::SpeedFlip,
        player_index: 0,
        is_team_0: 0,
        frame_number: 0,
        time: 0.0,
        confidence: 0.0,
    }; 16];
    let first_count = unsafe {
        subtr_actor_bakkesmod_drain_events(engine, drained.as_mut_ptr(), drained.len())
    };
    assert!(
        drained[..first_count]
            .iter()
            .any(|event| event.kind == SaMechanicKind::Shot && event.player_index == 0),
        "drain_events should surface live events on the first frame before finish()"
    );
    let live_events_json = live_events_json_value(engine);
    assert!(
        !live_events_json["events"]
            .as_array()
            .expect("events array")
            .is_empty(),
        "events_json should contain projected events before finish()"
    );

    // Emit a Save inside the 1s throttle window, then advance game time past
    // the 1s projection cadence and confirm it drains without finish().
    let save_events = [SaPlayerStatEvent {
        timing: SaEventTiming {
            frame_number: 2,
            time: 1.1,
            seconds_remaining: 299,
            has_timing: 1,
            has_seconds_remaining: 1,
        },
        player_index: 0,
        is_team_0: 1,
        kind: SaPlayerStatEventKind::Save as u32,
        ..SaPlayerStatEvent::default()
    }];
    let mut second = live_frame(
        2,
        rigid_body(
            SaVec3 {
                x: 0.0,
                y: 220.0,
                z: 92.75,
            },
            SaVec3::default(),
        ),
        &players,
    );
    second.time = 1.1;
    second.has_live_play = 1;
    second.player_stat_events = save_events.as_ptr();
    second.player_stat_event_count = save_events.len();
    assert_eq!(
        unsafe { subtr_actor_bakkesmod_process_frame(engine, &second) },
        0
    );

    let mut third = live_frame(
        3,
        rigid_body(
            SaVec3 {
                x: 0.0,
                y: 240.0,
                z: 92.75,
            },
            SaVec3::default(),
        ),
        &players,
    );
    third.time = 2.2;
    third.has_live_play = 1;
    assert_eq!(
        unsafe { subtr_actor_bakkesmod_process_frame(engine, &third) },
        0
    );

    let second_count = unsafe {
        subtr_actor_bakkesmod_drain_events(engine, drained.as_mut_ptr(), drained.len())
    };
    assert!(
        drained[..second_count]
            .iter()
            .any(|event| event.kind == SaMechanicKind::Save && event.player_index == 0),
        "drain_events should surface later live events once the projection interval elapses"
    );
    assert!(
        drained[..second_count]
            .iter()
            .all(|event| event.kind != SaMechanicKind::Shot),
        "already-drained live events should not be duplicated on subsequent projections"
    );

    unsafe { subtr_actor_bakkesmod_engine_destroy(engine) };
}

#[test]
fn process_frame_rejects_invalid_event_kind_discriminants() {
    let engine = subtr_actor_bakkesmod_engine_create();
    let players = [player_at_index(0, true, SaVec3::default())];

    for invalid_kind in [0u32, 3, 99] {
        let boost_events = [SaBoostPadEvent {
            kind: invalid_kind,
            ..SaBoostPadEvent::default()
        }];
        let mut frame = live_frame(1, rigid_body(SaVec3::default(), SaVec3::default()), &players);
        frame.boost_pad_events = boost_events.as_ptr();
        frame.boost_pad_event_count = boost_events.len();
        assert_eq!(
            unsafe { subtr_actor_bakkesmod_process_frame(engine, &frame) },
            -1
        );
    }

    for invalid_kind in [0u32, 4, 99] {
        let stat_events = [SaPlayerStatEvent {
            kind: invalid_kind,
            ..SaPlayerStatEvent::default()
        }];
        let mut frame = live_frame(1, rigid_body(SaVec3::default(), SaVec3::default()), &players);
        frame.player_stat_events = stat_events.as_ptr();
        frame.player_stat_event_count = stat_events.len();
        assert_eq!(
            unsafe { subtr_actor_bakkesmod_process_frame(engine, &frame) },
            -1
        );
    }

    unsafe { subtr_actor_bakkesmod_engine_destroy(engine) };
}

#[test]
fn inflate_stats_player_config_rejects_oversized_payloads() {
    let oversized_len = MAX_STATS_PLAYER_CONFIG_DECOMPRESSED_BYTES + 128;
    let mut payload = String::with_capacity(oversized_len + 16);
    payload.push_str("{\"pad\":\"");
    payload.extend(std::iter::repeat_n('a', oversized_len));
    payload.push_str("\"}");

    let mut deflate_encoder = DeflateEncoder::new(Vec::new(), Compression::best());
    deflate_encoder
        .write_all(payload.as_bytes())
        .expect("deflate write should succeed");
    let raw_deflate = deflate_encoder
        .finish()
        .expect("deflate finish should succeed");
    assert!(
        inflate_stats_player_config_bytes(&raw_deflate).is_none(),
        "oversized raw deflate payload must be rejected"
    );

    let mut zlib_encoder = flate2::write::ZlibEncoder::new(Vec::new(), Compression::best());
    zlib_encoder
        .write_all(payload.as_bytes())
        .expect("zlib write should succeed");
    let zlib_bytes = zlib_encoder.finish().expect("zlib finish should succeed");
    assert!(
        inflate_stats_player_config_bytes(&zlib_bytes).is_none(),
        "oversized zlib payload must be rejected"
    );
}
