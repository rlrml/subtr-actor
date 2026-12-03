#[allow(clippy::too_many_arguments)]
fn air_dribble_frame(
    frame_number: u64,
    time: f32,
    player_index: u32,
    is_team_0: bool,
    player_loc: SaVec3,
    ball_loc: SaVec3,
    touches: &[SaTouchEvent],
    stat_events: &[SaPlayerStatEvent],
) -> (Vec<SaPlayerFrame>, SaLiveFrame) {
    let players = vec![player_at_index(player_index, is_team_0, player_loc)];
    let mut frame = live_frame(
        frame_number,
        rigid_body(ball_loc, SaVec3::default()),
        &players,
    );
    frame.time = time;
    frame.dt = 0.05;
    frame.has_live_play = 1;
    frame.live_play = 1;
    frame.touches = touches.as_ptr();
    frame.touch_count = touches.len();
    frame.player_stat_events = stat_events.as_ptr();
    frame.player_stat_event_count = stat_events.len();
    (players, frame)
}

fn air_dribble_touch(
    frame_number: u64,
    time: f32,
    player_index: u32,
    is_team_0: bool,
) -> SaTouchEvent {
    SaTouchEvent {
        timing: SaEventTiming {
            frame_number,
            time,
            seconds_remaining: 299,
            has_timing: 1,
            has_seconds_remaining: 1,
        },
        player_index,
        has_player: 1,
        is_team_0: is_team_0 as u8,
        closest_approach_distance: 5.0,
        has_closest_approach_distance: 1,
    }
}

#[allow(clippy::too_many_arguments)]
fn process_air_dribble_step(
    engine: *mut SaEngine,
    frame_number: u64,
    time: f32,
    player_index: u32,
    is_team_0: bool,
    player_loc: SaVec3,
    ball_loc: SaVec3,
    touched: bool,
    stat_events: &[SaPlayerStatEvent],
) {
    let touches: Vec<SaTouchEvent> = if touched {
        vec![air_dribble_touch(frame_number, time, player_index, is_team_0)]
    } else {
        Vec::new()
    };
    let (players, mut frame) = air_dribble_frame(
        frame_number,
        time,
        player_index,
        is_team_0,
        player_loc,
        ball_loc,
        &touches,
        stat_events,
    );
    frame.players = players.as_ptr();
    frame.player_count = players.len();
    assert_eq!(
        unsafe { subtr_actor_bakkesmod_process_frame(engine, &frame) },
        0
    );
}

fn drain_all_mechanic_events(engine: *mut SaEngine) -> Vec<SaMechanicEvent> {
    let mut events = vec![
        SaMechanicEvent {
            kind: SaMechanicKind::SpeedFlip,
            player_index: 0,
            is_team_0: 0,
            frame_number: 0,
            time: 0.0,
            confidence: 0.0,
        };
        64
    ];
    let count =
        unsafe { subtr_actor_bakkesmod_drain_events(engine, events.as_mut_ptr(), events.len()) };
    events.truncate(count);
    events
}

fn drain_all_annotations(engine: *mut SaEngine) -> Vec<SaReplayAnnotation> {
    let mut annotations = vec![
        SaReplayAnnotation {
            kind: SaMechanicKind::SpeedFlip,
            player_index: 0,
            is_team_0: 0,
            start_frame: 0,
            end_frame: 0,
            start_time: 0.0,
            end_time: 0.0,
            confidence: 0.0,
        };
        64
    ];
    let count = unsafe {
        subtr_actor_bakkesmod_drain_annotations(
            engine,
            annotations.as_mut_ptr(),
            annotations.len(),
        )
    };
    annotations.truncate(count);
    annotations
}

#[test]
fn air_dribble_snapshot_rejects_null_fresh_poisoned_and_non_finite_states() {
    let sentinel = SaAirDribbleSnapshot {
        start_frame: 0xDEAD_BEEF,
        player_index: 77,
        touch_count: 9,
        duration: 42.0,
        ball_advance: -123.0,
        ball_distance: 456.0,
        is_team_0: 1,
        qualified: 1,
    };

    let mut out = sentinel;
    assert_eq!(
        unsafe { subtr_actor_bakkesmod_read_active_air_dribble(ptr::null(), &mut out) },
        0
    );
    assert_eq!(
        unsafe { subtr_actor_bakkesmod_read_completed_air_dribble(ptr::null(), 10, &mut out) },
        0
    );
    assert_eq!(out.start_frame, sentinel.start_frame);

    let engine = subtr_actor_bakkesmod_engine_create();
    assert_eq!(
        unsafe { subtr_actor_bakkesmod_read_active_air_dribble(engine, ptr::null_mut()) },
        0
    );
    assert_eq!(
        unsafe { subtr_actor_bakkesmod_read_completed_air_dribble(engine, 10, ptr::null_mut()) },
        0
    );
    assert_eq!(
        unsafe { subtr_actor_bakkesmod_read_active_air_dribble(engine, &mut out) },
        0
    );
    assert_eq!(
        unsafe { subtr_actor_bakkesmod_read_completed_air_dribble(engine, 10, &mut out) },
        0
    );
    assert_eq!(out.start_frame, sentinel.start_frame);

    // Build a completed air dribble, then poison the engine and confirm both readers refuse it.
    process_air_dribble_step(
        engine,
        10,
        1.0,
        2,
        true,
        SaVec3 {
            x: 0.0,
            y: -1000.0,
            z: 420.0,
        },
        SaVec3 {
            x: 0.0,
            y: -1000.0,
            z: 450.0,
        },
        true,
        &[],
    );
    process_air_dribble_step(
        engine,
        14,
        1.4,
        2,
        true,
        SaVec3 {
            x: 0.0,
            y: -500.0,
            z: 460.0,
        },
        SaVec3 {
            x: 0.0,
            y: -500.0,
            z: 490.0,
        },
        true,
        &[],
    );
    process_air_dribble_step(
        engine,
        18,
        1.8,
        2,
        true,
        SaVec3 {
            x: 0.0,
            y: 0.0,
            z: 480.0,
        },
        SaVec3 {
            x: 0.0,
            y: 0.0,
            z: 510.0,
        },
        true,
        &[],
    );
    // Landing completes the dribble at frame 10.
    process_air_dribble_step(
        engine,
        19,
        1.85,
        2,
        true,
        SaVec3 {
            x: 0.0,
            y: 100.0,
            z: 20.0,
        },
        SaVec3 {
            x: 0.0,
            y: 100.0,
            z: 520.0,
        },
        false,
        &[],
    );
    assert_eq!(
        unsafe { subtr_actor_bakkesmod_read_completed_air_dribble(engine, 10, &mut out) },
        1
    );

    let status = engine_guard(unsafe { &mut *engine }, "poison", |_| {
        panic!("simulated panic");
    });
    assert_eq!(status, SA_PROCESS_FRAME_ENGINE_UNUSABLE);

    out = sentinel;
    assert_eq!(
        unsafe { subtr_actor_bakkesmod_read_active_air_dribble(engine, &mut out) },
        0
    );
    assert_eq!(
        unsafe { subtr_actor_bakkesmod_read_completed_air_dribble(engine, 10, &mut out) },
        0
    );
    assert_eq!(out.start_frame, sentinel.start_frame);

    // After reset, non-finite last_frame_time yields 0.
    unsafe { subtr_actor_bakkesmod_engine_reset(engine) };
    unsafe { &mut *engine }.last_frame_time = Some(f32::NAN);
    assert_eq!(
        unsafe { subtr_actor_bakkesmod_read_active_air_dribble(engine, &mut out) },
        0
    );
    unsafe { subtr_actor_bakkesmod_engine_destroy(engine) };
}

#[test]
fn air_dribble_active_preview_hands_off_immediately_on_completion_while_preserving_other_cadence() {
    let engine = subtr_actor_bakkesmod_engine_create();
    let mut snap = SaAirDribbleSnapshot::default();

    // Touch 1 (setup air touch): only 1 air touch so active preview is still hidden.
    process_air_dribble_step(
        engine,
        10,
        1.00,
        2,
        true,
        SaVec3 {
            x: 0.0,
            y: -1000.0,
            z: 420.0,
        },
        SaVec3 {
            x: 0.0,
            y: -1000.0,
            z: 450.0,
        },
        true,
        &[],
    );
    assert_eq!(
        unsafe { subtr_actor_bakkesmod_read_active_air_dribble(engine, &mut snap) },
        0
    );

    // Touch 2 (second qualifying air touch): preview appears unqualified (2 touches, 0.30s).
    process_air_dribble_step(
        engine,
        12,
        1.30,
        2,
        true,
        SaVec3 {
            x: 100.0,
            y: -700.0,
            z: 460.0,
        },
        SaVec3 {
            x: 100.0,
            y: -700.0,
            z: 490.0,
        },
        true,
        &[],
    );
    assert_eq!(
        unsafe { subtr_actor_bakkesmod_read_active_air_dribble(engine, &mut snap) },
        1
    );
    assert_eq!(snap.start_frame, 10);
    assert_eq!(snap.player_index, 2);
    assert_eq!(snap.touch_count, 2);
    assert_eq!(snap.is_team_0, 1);
    assert_eq!(snap.qualified, 0);
    assert!((snap.duration - 0.30).abs() < 1e-4, "duration={}", snap.duration);
    assert!((snap.ball_advance - 300.0).abs() < 1e-3);
    assert!((snap.ball_distance - 100.0_f32.hypot(300.0)).abs() < 1e-2);

    // Between touches (t=1.45): live duration and ball travel both advance smoothly.
    process_air_dribble_step(
        engine,
        13,
        1.45,
        2,
        true,
        SaVec3 {
            x: 280.0,
            y: -420.0,
            z: 490.0,
        },
        SaVec3 {
            x: 300.0,
            y: -400.0,
            z: 520.0,
        },
        false,
        &[],
    );
    assert_eq!(
        unsafe { subtr_actor_bakkesmod_read_active_air_dribble(engine, &mut snap) },
        1
    );
    assert_eq!(snap.touch_count, 2);
    assert_eq!(snap.qualified, 0);
    assert!((snap.duration - 0.45).abs() < 1e-4, "duration={}", snap.duration);
    assert!((snap.ball_advance - 600.0).abs() < 1e-3);
    assert!((snap.ball_distance - 300.0_f32.hypot(600.0)).abs() < 1e-2);

    // Touch 3 at t=1.80 (also triggers normal 0.25s projection cadence, resetting the timer).
    process_air_dribble_step(
        engine,
        18,
        1.80,
        2,
        true,
        SaVec3 {
            x: 380.0,
            y: -20.0,
            z: 500.0,
        },
        SaVec3 {
            x: 400.0,
            y: 0.0,
            z: 530.0,
        },
        true,
        &[],
    );
    assert_eq!(
        unsafe { subtr_actor_bakkesmod_read_active_air_dribble(engine, &mut snap) },
        1
    );
    assert_eq!(snap.touch_count, 3);
    assert_eq!(snap.qualified, 1);
    assert!((snap.duration - 0.80).abs() < 1e-4, "duration={}", snap.duration);
    assert!((snap.ball_advance - 1000.0).abs() < 1e-3);
    assert!((snap.ball_distance - 400.0_f32.hypot(1000.0)).abs() < 1e-2);
    assert_eq!(
        unsafe { subtr_actor_bakkesmod_read_completed_air_dribble(engine, 10, &mut snap) },
        0
    );
    // Drain anything queued up to t=1.80.
    let _ = drain_all_mechanic_events(engine);
    let _ = drain_all_annotations(engine);

    // Frame 19 at t=1.85 is strictly inside the 0.25s projection throttle window!
    // The player lands on the floor (ending the air dribble) while a Save also occurs.
    let save_events = [SaPlayerStatEvent {
        timing: SaEventTiming {
            frame_number: 19,
            time: 1.85,
            seconds_remaining: 298,
            has_timing: 1,
            has_seconds_remaining: 1,
        },
        player_index: 2,
        is_team_0: 1,
        kind: SaPlayerStatEventKind::Save as u32,
        ..SaPlayerStatEvent::default()
    }];
    process_air_dribble_step(
        engine,
        19,
        1.85,
        2,
        true,
        SaVec3 {
            x: 500.0,
            y: 400.0,
            z: 20.0,
        },
        SaVec3 {
            x: 600.0,
            y: 500.0,
            z: 560.0,
        },
        false,
        &save_events,
    );

    // Active preview is immediately gone on frame 19.
    assert_eq!(
        unsafe { subtr_actor_bakkesmod_read_active_air_dribble(engine, &mut snap) },
        0
    );

    // AirDribble event & annotation drain IMMEDIATELY on frame 19, while Save waits for cadence!
    let drained_events = drain_all_mechanic_events(engine);
    assert!(
        drained_events.iter().any(|e| {
            e.kind == SaMechanicKind::AirDribble && e.player_index == 2 && e.frame_number == 10
        }),
        "expected immediate AirDribble event on completion frame: {drained_events:?}"
    );
    assert!(
        drained_events.iter().all(|e| e.kind != SaMechanicKind::Save),
        "other streams should preserve normal cadence: {drained_events:?}"
    );

    let drained_annotations = drain_all_annotations(engine);
    let ad = drained_annotations
        .iter()
        .find(|a| a.kind == SaMechanicKind::AirDribble)
        .expect("AirDribble annotation should drain immediately");
    assert_eq!(ad.start_frame, 10);
    assert_eq!(ad.end_frame, 18);
    assert_eq!(ad.player_index, 2);
    assert_eq!(ad.is_team_0, 1);

    // Completed snapshot matches the frozen last-touch values (frame 18, NOT frame 19).
    let mut completed = SaAirDribbleSnapshot::default();
    assert_eq!(
        unsafe { subtr_actor_bakkesmod_read_completed_air_dribble(engine, 10, &mut completed) },
        1
    );
    assert_eq!(completed.start_frame, 10);
    assert_eq!(completed.player_index, 2);
    assert_eq!(completed.touch_count, 3);
    assert_eq!(completed.is_team_0, 1);
    assert_eq!(completed.qualified, 1);
    assert!(
        (completed.duration - 0.80).abs() < 1e-4,
        "completed duration should freeze at last touch: {}",
        completed.duration
    );
    assert!((completed.ball_advance - 1000.0).abs() < 1e-3);
    assert!((completed.ball_distance - 400.0_f32.hypot(1000.0)).abs() < 1e-2);

    // Non-existent start_frame returns 0.
    assert_eq!(
        unsafe { subtr_actor_bakkesmod_read_completed_air_dribble(engine, 999, &mut completed) },
        0
    );

    // Advancing past the 0.25s cadence (t=2.10) drains the queued Save without duplicating AirDribble.
    process_air_dribble_step(
        engine,
        20,
        2.10,
        2,
        true,
        SaVec3 {
            x: 500.0,
            y: 400.0,
            z: 20.0,
        },
        SaVec3 {
            x: 600.0,
            y: 500.0,
            z: 200.0,
        },
        false,
        &[],
    );
    let later_events = drain_all_mechanic_events(engine);
    assert!(
        later_events
            .iter()
            .any(|e| e.kind == SaMechanicKind::Save && e.player_index == 2),
        "Save should drain once normal cadence elapses: {later_events:?}"
    );
    assert!(
        later_events
            .iter()
            .all(|e| e.kind != SaMechanicKind::AirDribble),
        "already-drained AirDribble must not duplicate on next cadence projection: {later_events:?}"
    );

    unsafe { subtr_actor_bakkesmod_engine_destroy(engine) };
}

#[test]
fn air_dribble_orange_team_advance_is_signed_toward_blue_goal() {
    let engine = subtr_actor_bakkesmod_engine_create();
    let mut snap = SaAirDribbleSnapshot::default();

    // Orange player (is_team_0 = false) carries ball from y=+500 to y=-300 (toward Blue goal) and x=0 to x=600.
    process_air_dribble_step(
        engine,
        10,
        1.0,
        5,
        false,
        SaVec3 {
            x: 0.0,
            y: 500.0,
            z: 420.0,
        },
        SaVec3 {
            x: 0.0,
            y: 500.0,
            z: 450.0,
        },
        true,
        &[],
    );
    process_air_dribble_step(
        engine,
        12,
        1.3,
        5,
        false,
        SaVec3 {
            x: 600.0,
            y: -300.0,
            z: 460.0,
        },
        SaVec3 {
            x: 600.0,
            y: -300.0,
            z: 490.0,
        },
        true,
        &[],
    );
    assert_eq!(
        unsafe { subtr_actor_bakkesmod_read_active_air_dribble(engine, &mut snap) },
        1
    );
    assert_eq!(snap.player_index, 5);
    assert_eq!(snap.is_team_0, 0);
    assert!((snap.ball_advance - 800.0).abs() < 1e-3);
    assert!((snap.ball_distance - 1000.0).abs() < 1e-2);

    // Moving back toward Orange's own goal (y=+900) produces negative advance (-400) with positive distance.
    process_air_dribble_step(
        engine,
        14,
        1.4,
        5,
        false,
        SaVec3 {
            x: 300.0,
            y: 900.0,
            z: 460.0,
        },
        SaVec3 {
            x: 300.0,
            y: 900.0,
            z: 490.0,
        },
        false,
        &[],
    );
    assert_eq!(
        unsafe { subtr_actor_bakkesmod_read_active_air_dribble(engine, &mut snap) },
        1
    );
    assert!((snap.ball_advance - (-400.0)).abs() < 1e-3);
    assert!((snap.ball_distance - 500.0).abs() < 1e-2);

    unsafe { subtr_actor_bakkesmod_engine_destroy(engine) };
}

#[test]
fn air_dribble_handles_unqualified_abandon_stale_rewind_rejected_frame_and_finish() {
    let engine = subtr_actor_bakkesmod_engine_create();
    let mut snap = SaAirDribbleSnapshot::default();

    // 1. Unqualified attempt (2 touches) disappears on landing with no completion.
    process_air_dribble_step(
        engine,
        10,
        1.0,
        0,
        true,
        SaVec3 {
            x: 0.0,
            y: 0.0,
            z: 420.0,
        },
        SaVec3 {
            x: 0.0,
            y: 0.0,
            z: 450.0,
        },
        true,
        &[],
    );
    process_air_dribble_step(
        engine,
        12,
        1.3,
        0,
        true,
        SaVec3 {
            x: 0.0,
            y: 200.0,
            z: 460.0,
        },
        SaVec3 {
            x: 0.0,
            y: 200.0,
            z: 490.0,
        },
        true,
        &[],
    );
    assert_eq!(
        unsafe { subtr_actor_bakkesmod_read_active_air_dribble(engine, &mut snap) },
        1
    );
    assert_eq!(snap.qualified, 0);
    process_air_dribble_step(
        engine,
        13,
        1.35,
        0,
        true,
        SaVec3 {
            x: 0.0,
            y: 250.0,
            z: 20.0,
        },
        SaVec3 {
            x: 0.0,
            y: 250.0,
            z: 490.0,
        },
        false,
        &[],
    );
    assert_eq!(
        unsafe { subtr_actor_bakkesmod_read_active_air_dribble(engine, &mut snap) },
        0
    );
    assert_eq!(
        unsafe { subtr_actor_bakkesmod_read_completed_air_dribble(engine, 10, &mut snap) },
        0
    );
    assert!(
        drain_all_mechanic_events(engine)
            .iter()
            .all(|e| e.kind != SaMechanicKind::AirDribble)
    );

    // 2. Rejected invalid frame does not clobber active preview; rewound/stale frame abandons it.
    process_air_dribble_step(
        engine,
        20,
        2.0,
        0,
        true,
        SaVec3 {
            x: 0.0,
            y: 0.0,
            z: 420.0,
        },
        SaVec3 {
            x: 0.0,
            y: 0.0,
            z: 450.0,
        },
        true,
        &[],
    );
    process_air_dribble_step(
        engine,
        24,
        2.4,
        0,
        true,
        SaVec3 {
            x: 0.0,
            y: 300.0,
            z: 460.0,
        },
        SaVec3 {
            x: 0.0,
            y: 300.0,
            z: 490.0,
        },
        true,
        &[],
    );
    process_air_dribble_step(
        engine,
        28,
        2.8,
        0,
        true,
        SaVec3 {
            x: 0.0,
            y: 600.0,
            z: 480.0,
        },
        SaVec3 {
            x: 0.0,
            y: 600.0,
            z: 510.0,
        },
        true,
        &[],
    );
    assert_eq!(
        unsafe { subtr_actor_bakkesmod_read_active_air_dribble(engine, &mut snap) },
        1
    );
    assert_eq!(snap.qualified, 1);

    // Feed an invalid frame (duplicate player_index) with huge future time: must be rejected and preserve active preview.
    let dup_players = [
        player_at_index(0, true, SaVec3::default()),
        player_at_index(0, false, SaVec3::default()),
    ];
    let mut bad_frame = live_frame(29, SaRigidBody::default(), &dup_players);
    bad_frame.time = 100.0;
    assert_eq!(
        unsafe { subtr_actor_bakkesmod_process_frame(engine, &bad_frame) },
        -1
    );
    assert_eq!(
        unsafe { subtr_actor_bakkesmod_read_active_air_dribble(engine, &mut snap) },
        1
    );
    assert!((snap.duration - 0.80).abs() < 1e-4);

    // Feed a rewound/stale frame (time < previous frame): abandons active preview without crediting completion.
    process_air_dribble_step(
        engine,
        29,
        1.5,
        0,
        true,
        SaVec3 {
            x: 0.0,
            y: 700.0,
            z: 480.0,
        },
        SaVec3 {
            x: 0.0,
            y: 700.0,
            z: 510.0,
        },
        false,
        &[],
    );
    assert_eq!(
        unsafe { subtr_actor_bakkesmod_read_active_air_dribble(engine, &mut snap) },
        0
    );
    assert_eq!(
        unsafe { subtr_actor_bakkesmod_read_completed_air_dribble(engine, 20, &mut snap) },
        0
    );

    // 3. Engine finish finalizes an active qualified air dribble, hides active preview, and keeps completed readable.
    unsafe { subtr_actor_bakkesmod_engine_reset(engine) };
    process_air_dribble_step(
        engine,
        30,
        3.0,
        1,
        true,
        SaVec3 {
            x: 0.0,
            y: -500.0,
            z: 420.0,
        },
        SaVec3 {
            x: 0.0,
            y: -500.0,
            z: 450.0,
        },
        true,
        &[],
    );
    process_air_dribble_step(
        engine,
        34,
        3.4,
        1,
        true,
        SaVec3 {
            x: 0.0,
            y: -100.0,
            z: 460.0,
        },
        SaVec3 {
            x: 0.0,
            y: -100.0,
            z: 490.0,
        },
        true,
        &[],
    );
    process_air_dribble_step(
        engine,
        38,
        3.8,
        1,
        true,
        SaVec3 {
            x: 0.0,
            y: 300.0,
            z: 480.0,
        },
        SaVec3 {
            x: 0.0,
            y: 300.0,
            z: 510.0,
        },
        true,
        &[],
    );
    assert_eq!(
        unsafe { subtr_actor_bakkesmod_read_active_air_dribble(engine, &mut snap) },
        1
    );
    assert_eq!(
        unsafe { subtr_actor_bakkesmod_read_completed_air_dribble(engine, 30, &mut snap) },
        0
    );

    assert_eq!(unsafe { subtr_actor_bakkesmod_finish(engine) }, 0);
    assert_eq!(
        unsafe { subtr_actor_bakkesmod_read_active_air_dribble(engine, &mut snap) },
        0
    );
    assert_eq!(
        unsafe { subtr_actor_bakkesmod_read_completed_air_dribble(engine, 30, &mut snap) },
        1
    );
    assert_eq!(snap.start_frame, 30);
    assert_eq!(snap.player_index, 1);
    assert_eq!(snap.touch_count, 3);
    assert_eq!(snap.qualified, 1);
    assert!((snap.duration - 0.80).abs() < 1e-4);
    assert!((snap.ball_advance - 800.0).abs() < 1e-3);
    assert!(
        drain_all_mechanic_events(engine)
            .iter()
            .any(|e| e.kind == SaMechanicKind::AirDribble && e.frame_number == 30)
    );

    // Reset clears both active and completed snapshots.
    unsafe { subtr_actor_bakkesmod_engine_reset(engine) };
    assert_eq!(
        unsafe { subtr_actor_bakkesmod_read_completed_air_dribble(engine, 30, &mut snap) },
        0
    );
    unsafe { subtr_actor_bakkesmod_engine_destroy(engine) };
}

#[test]
fn air_dribble_immediate_projection_preserves_projection_backoff_for_other_streams() {
    let engine = subtr_actor_bakkesmod_engine_create();
    process_air_dribble_step(
        engine,
        10,
        1.0,
        0,
        true,
        SaVec3 {
            x: 0.0,
            y: -500.0,
            z: 420.0,
        },
        SaVec3 {
            x: 0.0,
            y: -500.0,
            z: 450.0,
        },
        true,
        &[],
    );
    process_air_dribble_step(
        engine,
        14,
        1.4,
        0,
        true,
        SaVec3 {
            x: 0.0,
            y: -100.0,
            z: 460.0,
        },
        SaVec3 {
            x: 0.0,
            y: -100.0,
            z: 490.0,
        },
        true,
        &[],
    );
    process_air_dribble_step(
        engine,
        18,
        1.8,
        0,
        true,
        SaVec3 {
            x: 0.0,
            y: 300.0,
            z: 480.0,
        },
        SaVec3 {
            x: 0.0,
            y: 300.0,
            z: 510.0,
        },
        true,
        &[],
    );
    let _ = drain_all_mechanic_events(engine);

    // Put the general projection schedule into failure backoff (0.50s wait from t=1.80 -> due at 2.30).
    let engine_mut = unsafe { &mut *engine };
    engine_mut.projection.failed(1.55);
    engine_mut.projection.failed(1.80);
    assert!(!engine_mut.projection.due(1.90));
    assert!(!engine_mut.projection.due(2.25));
    assert!(engine_mut.projection.due(2.30));

    // Complete the air dribble at t=1.90 while the general schedule is backed off.
    process_air_dribble_step(
        engine,
        19,
        1.90,
        0,
        true,
        SaVec3 {
            x: 0.0,
            y: 350.0,
            z: 20.0,
        },
        SaVec3 {
            x: 0.0,
            y: 350.0,
            z: 510.0,
        },
        false,
        &[],
    );

    let drained = drain_all_mechanic_events(engine);
    assert!(
        drained
            .iter()
            .any(|e| e.kind == SaMechanicKind::AirDribble && e.frame_number == 10),
        "completed air dribble must drain immediately even during backoff: {drained:?}"
    );
    // General projection schedule backoff must remain intact.
    let engine_ref = unsafe { &*engine };
    assert!(!engine_ref.projection.due(2.25));
    assert!(engine_ref.projection.due(2.30));

    unsafe { subtr_actor_bakkesmod_engine_destroy(engine) };
}
