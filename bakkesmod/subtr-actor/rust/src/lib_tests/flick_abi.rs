#[test]
fn live_flick_detail_and_stats_surface_kind_direction_and_impulse() {
    let mut engine = SaEngine::default();
    let mut detail = SaFlickDetail::default();
    let mut stats = SaFlickStats::default();
    assert_eq!(
        unsafe { subtr_actor_bakkesmod_read_flick_detail(&engine, 1, 7, &mut detail) },
        0
    );
    assert_eq!(
        unsafe { subtr_actor_bakkesmod_read_flick_stats(&engine, 7, &mut stats) },
        0
    );
    assert_eq!(
        unsafe { subtr_actor_bakkesmod_read_flick_detail(ptr::null(), 1, 7, &mut detail) },
        0
    );
    assert_eq!(
        unsafe { subtr_actor_bakkesmod_read_flick_stats(ptr::null(), 7, &mut stats) },
        0
    );

    let carry_velocity = SaVec3 {
        x: 1000.0,
        y: 0.0,
        z: 0.0,
    };
    let setup_quat = glam::Quat::from_euler(
        glam::EulerRot::ZYX,
        50.0_f32.to_radians(),
        0.0,
        0.5,
    );
    let sa_quat = |q: glam::Quat| SaQuat {
        x: q.x,
        y: q.y,
        z: q.z,
        w: q.w,
    };
    let make_player = |dodging: bool, quat: glam::Quat| {
        let mut player = player_at_index(7, true, SaVec3 { x: 0.0, y: 0.0, z: 17.0 });
        player.has_match_stats = 0;
        player.rigid_body.rotation = sa_quat(quat);
        player.rigid_body.linear_velocity = carry_velocity;
        player.dodge_active = u8::from(dodging);
        player
    };

    // Frames 1..=3: carry setup with pre-dodge reverse-45 setup pose on frame 3.
    for number in 1..=3 {
        let quat = if number == 3 {
            setup_quat
        } else {
            glam::Quat::IDENTITY
        };
        let players = [make_player(false, quat)];
        let ball = rigid_body(SaVec3 { x: 60.0, y: 0.0, z: 112.0 }, carry_velocity);
        let mut frame = live_frame(number, ball, &players);
        frame.has_live_play = 1;
        let touch = air_dribble_touch(number, frame.time, 7, true);
        if number == 1 {
            frame.touches = &touch;
            frame.touch_count = 1;
        }
        assert_eq!(
            unsafe {
                subtr_actor_bakkesmod_process_torque_contact_frame(
                    &mut engine,
                    &frame,
                    ptr::null(),
                    0,
                )
            },
            0
        );
    }

    // Frame 4: back-left diagonal dodge starts with dodge torque (game units, 100x replay).
    let dodge_torque = [SaPlayerDodgeTorque {
        player_index: 7,
        torque: SaVec3 {
            x: 184.0,
            y: -184.0,
            z: 0.0,
        },
    }];
    {
        let players = [make_player(true, setup_quat)];
        let ball = rigid_body(SaVec3 { x: 60.0, y: 0.0, z: 112.0 }, carry_velocity);
        let mut frame = live_frame(4, ball, &players);
        frame.has_live_play = 1;
        assert_eq!(
            unsafe {
                subtr_actor_bakkesmod_process_torque_contact_frame(
                    &mut engine,
                    &frame,
                    dodge_torque.as_ptr(),
                    dodge_torque.len(),
                )
            },
            0
        );
    }

    // Frame 5: launch touch accelerates the ball forward and flat.
    {
        let players = [make_player(true, setup_quat)];
        let ball = rigid_body(
            SaVec3 {
                x: 180.0,
                y: 0.0,
                z: 160.0,
            },
            SaVec3 {
                x: 2350.0,
                y: 0.0,
                z: 520.0,
            },
        );
        let mut frame = live_frame(5, ball, &players);
        frame.has_live_play = 1;
        let touch = air_dribble_touch(5, frame.time, 7, true);
        frame.touches = &touch;
        frame.touch_count = 1;
        assert_eq!(
            unsafe {
                subtr_actor_bakkesmod_process_torque_contact_frame(
                    &mut engine,
                    &frame,
                    dodge_torque.as_ptr(),
                    dodge_torque.len(),
                )
            },
            0
        );
    }

    assert_eq!(unsafe { subtr_actor_bakkesmod_finish(&mut engine) }, 0);

    let mut annotations = [SaReplayAnnotation {
        kind: SaMechanicKind::Flick,
        player_index: 0,
        is_team_0: 0,
        start_frame: 0,
        end_frame: 0,
        start_time: 0.0,
        end_time: 0.0,
        confidence: 0.0,
    }; 32];
    let drained = unsafe {
        subtr_actor_bakkesmod_drain_annotations(
            &mut engine,
            annotations.as_mut_ptr(),
            annotations.len(),
        )
    };
    let flick_annotation = annotations[..drained]
        .iter()
        .find(|annotation| annotation.kind == SaMechanicKind::Flick)
        .expect("flick annotation should drain");

    // Lookup succeeds by both launch frame (end_frame) and setup start frame (start_frame).
    assert_eq!(
        unsafe {
            subtr_actor_bakkesmod_read_flick_detail(
                &engine,
                flick_annotation.end_frame,
                flick_annotation.player_index,
                &mut detail,
            )
        },
        1
    );
    assert_eq!(detail.frame_number, flick_annotation.end_frame);
    assert_eq!(detail.player_index, 7);
    assert_eq!(detail.kind, SaFlickKind::Reverse);
    assert_eq!(detail.direction, SaFlickDirection::Left);
    assert!(detail.ball_speed_change > 1000.0);
    assert!(detail.setup_duration >= 0.2);
    assert!(detail.confidence >= 0.55);

    let mut detail_from_start = SaFlickDetail::default();
    assert_eq!(
        unsafe {
            subtr_actor_bakkesmod_read_flick_detail(
                &engine,
                flick_annotation.start_frame,
                flick_annotation.player_index,
                &mut detail_from_start,
            )
        },
        1
    );
    assert_eq!(detail_from_start.kind, detail.kind);
    assert_eq!(detail_from_start.direction, detail.direction);

    // Wrong player returns 0.
    assert_eq!(
        unsafe {
            subtr_actor_bakkesmod_read_flick_detail(
                &engine,
                flick_annotation.end_frame,
                99,
                &mut detail,
            )
        },
        0
    );

    // Cumulative live flick stats stay readable after finish.
    assert_eq!(
        unsafe { subtr_actor_bakkesmod_read_flick_stats(&engine, 7, &mut stats) },
        1
    );
    assert_eq!(stats.count, 1);
    assert_eq!(stats.reverse_count, 1);
    assert_eq!(stats.forward_count, 0);
    assert_eq!(stats.side_count, 0);
    assert_eq!(stats.left_count, 1);
    assert_eq!(stats.right_count, 0);
    assert!((stats.average_ball_speed_change - detail.ball_speed_change).abs() < 1e-2);
    assert!((stats.best_ball_speed_change - detail.ball_speed_change).abs() < 1e-2);
    assert!((stats.average_setup_duration - detail.setup_duration).abs() < 1e-3);
}

#[test]
fn replay_flick_detail_and_stats_match_classified_clip_flicks() {
    let replay_path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../assets/calemacar-dribble-flick-sequence-2026-06-22.replay");
    let replay_bytes = std::fs::read(&replay_path).expect("flick sequence replay should read");
    let replay = parse_replay_bytes(&replay_bytes).expect("replay should parse");
    let clip = subtr_actor::clip_replay_around(&replay, 4470, 4760, 150, 150)
        .expect("clip should build");
    let clipped_replay = clip.to_replay();

    let timeline = StatsTimelineEventCollector::new()
        .get_replay_stats_timeline_scaffold(&clipped_replay)
        .expect("scaffold should build");
    let annotations_vec =
        replay_annotations_from_timeline(&timeline.replay_meta, &timeline.events);
    let flick_details =
        replay_flick_details_from_timeline(&timeline.replay_meta, &timeline.events);
    let events = replay_annotation_mechanic_events(&annotations_vec);
    let (player_names, players) = replay_annotation_players(&timeline.replay_meta);
    let annotations = SaReplayAnnotations {
        events,
        annotations: annotations_vec,
        flick_details,
        replay_bytes: Vec::new(),
        frames: std::sync::OnceLock::new(),
        players,
        _player_names: player_names,
        cursor: 0,
        last_poll_time: 0.0,
        initialized: false,
    };

    let flick_annotations: Vec<_> = annotations
        .annotations
        .iter()
        .filter(|annotation| annotation.kind == SaMechanicKind::Flick)
        .collect();
    assert_eq!(flick_annotations.len(), 3);

    let mut kinds = Vec::new();
    let mut directions = Vec::new();
    for annotation in &flick_annotations {
        let mut detail = SaFlickDetail::default();
        assert_eq!(
            unsafe {
                subtr_actor_bakkesmod_read_replay_flick_detail(
                    &annotations,
                    annotation.end_frame,
                    annotation.player_index,
                    &mut detail,
                )
            },
            1
        );
        assert!(detail.ball_speed_change >= 325.0);
        assert!(detail.setup_duration >= 0.2);
        kinds.push(detail.kind);
        directions.push(detail.direction);
    }
    assert_eq!(
        kinds,
        vec![SaFlickKind::Side, SaFlickKind::Reverse, SaFlickKind::Side]
    );
    assert_eq!(
        directions,
        vec![
            SaFlickDirection::Right,
            SaFlickDirection::Left,
            SaFlickDirection::Left,
        ]
    );

    // Build replay stats over the same clip and check playback-time parity.
    let replay_stats =
        build_replay_stats_from_replay(&clipped_replay).expect("replay stats should build");
    let player_index = flick_annotations[0].player_index;
    let before_first = flick_annotations[0].start_time - 1.0;
    let after_all = *replay_stats.times.last().expect("replay frames");

    let mut early_stats = SaFlickStats::default();
    assert_eq!(
        unsafe {
            subtr_actor_bakkesmod_read_replay_flick_stats(
                &replay_stats,
                before_first,
                player_index,
                &mut early_stats,
            )
        },
        1
    );
    assert_eq!(early_stats.count, 0);

    let mut full_stats = SaFlickStats::default();
    assert_eq!(
        unsafe {
            subtr_actor_bakkesmod_read_replay_flick_stats(
                &replay_stats,
                after_all,
                player_index,
                &mut full_stats,
            )
        },
        1
    );
    assert_eq!(full_stats.count, 3);
    assert_eq!(full_stats.side_count, 2);
    assert_eq!(full_stats.reverse_count, 1);
    assert_eq!(full_stats.forward_count, 0);
    assert_eq!(full_stats.musty_count, 0);
    assert_eq!(full_stats.breezi_count, 0);
    assert_eq!(full_stats.left_count, 2);
    assert_eq!(full_stats.right_count, 1);
    assert!(full_stats.average_ball_speed_change > 325.0);
    assert!(full_stats.best_ball_speed_change >= full_stats.average_ball_speed_change);
    assert!(full_stats.average_setup_duration >= 0.2);
}

#[test]
fn replay_flick_detail_and_stats_expose_musty_and_breezi_kinds() {
    let cases = [
        (
            "../../../assets/ranked-standard-state-name-index-collision-2024-08-25.replay",
            5670usize,
            5745usize,
            SaFlickKind::Musty,
        ),
        (
            "../../../assets/recent-ranked-standard-2026-03-10-a.replay",
            5005usize,
            5080usize,
            SaFlickKind::Breezi,
        ),
    ];

    for (rel_path, start_frame, end_frame, expected_kind) in cases {
        let replay_path = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(rel_path);
        let replay_bytes = std::fs::read(&replay_path).expect("replay asset should read");
        let replay = parse_replay_bytes(&replay_bytes).expect("replay should parse");
        let clip = subtr_actor::clip_replay_around(&replay, start_frame, end_frame, 120, 120)
            .expect("clip should build");
        let clipped_replay = clip.to_replay();

        let timeline = StatsTimelineEventCollector::new()
            .get_replay_stats_timeline_scaffold(&clipped_replay)
            .expect("scaffold should build");
        let annotations_vec =
            replay_annotations_from_timeline(&timeline.replay_meta, &timeline.events);
        let flick_details =
            replay_flick_details_from_timeline(&timeline.replay_meta, &timeline.events);
        let events = replay_annotation_mechanic_events(&annotations_vec);
        let (player_names, players) = replay_annotation_players(&timeline.replay_meta);
        let annotations = SaReplayAnnotations {
            events,
            annotations: annotations_vec,
            flick_details,
            replay_bytes: Vec::new(),
            frames: std::sync::OnceLock::new(),
            players,
            _player_names: player_names,
            cursor: 0,
            last_poll_time: 0.0,
            initialized: false,
        };

        let matching_annotation = annotations
            .annotations
            .iter()
            .filter(|annotation| annotation.kind == SaMechanicKind::Flick)
            .find(|annotation| {
                let mut detail = SaFlickDetail::default();
                let ok = unsafe {
                    subtr_actor_bakkesmod_read_replay_flick_detail(
                        &annotations,
                        annotation.end_frame,
                        annotation.player_index,
                        &mut detail,
                    )
                };
                ok == 1 && detail.kind == expected_kind
            })
            .unwrap_or_else(|| {
                panic!("expected {expected_kind:?} flick annotation in {rel_path}")
            });

        let replay_stats =
            build_replay_stats_from_replay(&clipped_replay).expect("replay stats should build");
        let after_all = *replay_stats.times.last().expect("replay frames");
        let mut stats = SaFlickStats::default();
        assert_eq!(
            unsafe {
                subtr_actor_bakkesmod_read_replay_flick_stats(
                    &replay_stats,
                    after_all,
                    matching_annotation.player_index,
                    &mut stats,
                )
            },
            1
        );
        match expected_kind {
            SaFlickKind::Musty => assert_eq!(stats.musty_count, 1),
            SaFlickKind::Breezi => assert_eq!(stats.breezi_count, 1),
            _ => unreachable!(),
        }
    }
}
