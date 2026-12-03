#[test]
fn live_activity_stats_keep_cars_and_ball_thirds_separate() {
    let mut engine = SaEngine::default();
    let car = SaVec3 { x: 0.0, y: -3200.0, z: 17.0 };
    let players = [player_at_index(7, true, car), player_at_index(9, false, car)];
    let ball = rigid_body(SaVec3 { x: 0.0, y: -3000.0, z: 93.0 }, SaVec3::default());
    let mut player = SaPlayerActivityStats::default();
    let mut team = SaTeamActivityStats::default();
    assert_eq!(unsafe { subtr_actor_bakkesmod_read_team_activity_stats(&engine, &mut team) }, 0);

    for number in 1..=8 {
        let mut frame = live_frame(number, ball, &players);
        frame.has_live_play = 1;
        let touch = air_dribble_touch(number, frame.time, 7, true);
        if number == 2 {
            frame.touches = &touch;
            frame.touch_count = 1;
        }
        assert_eq!(unsafe { subtr_actor_bakkesmod_process_frame(&mut engine, &frame) }, 0);
    }

    assert_eq!(unsafe { subtr_actor_bakkesmod_read_player_activity_stats(&engine, 7, &mut player) }, 1);
    assert_eq!(player.touches, 1);
    assert_eq!(player.ground_touches, 1);
    assert_eq!(player.possessions, 0);
    assert!(player.defensive_seconds > 0.0);
    assert_eq!(player.attacking_seconds, 0.0);

    assert_eq!(unsafe { subtr_actor_bakkesmod_read_player_activity_stats(&engine, 9, &mut player) }, 1);
    assert_eq!(player.touches, 0);
    assert!(player.attacking_seconds > 0.0);
    assert_eq!(player.defensive_seconds, 0.0);

    assert_eq!(unsafe { subtr_actor_bakkesmod_read_team_activity_stats(&engine, &mut team) }, 1);
    assert!(team.ball_third_seconds[0] > 0.0);
    assert_eq!(team.ball_third_seconds[1], 0.0);
    assert_eq!(team.ball_third_seconds[2], 0.0);
    assert_eq!(unsafe { subtr_actor_bakkesmod_finish(&mut engine) }, 0);
    assert_eq!(unsafe { subtr_actor_bakkesmod_read_team_activity_stats(&engine, &mut team) }, 1);
    assert!(team.possession_tracked_seconds > 0.0);
}

#[test]
#[ignore = "replay-backed fixture test is slow; run explicitly when changing replay stats"]
fn replay_stats_follow_playback_time() {
    let replay_path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../assets/ballchasing-d0a7cdd4-5c9d-42b2-81aa-24ef85da3f8a.replay");
    let replay_path = CString::new(replay_path.to_string_lossy().as_bytes())
        .expect("fixture path should not contain interior nulls");
    let stats = unsafe { subtr_actor_bakkesmod_replay_stats_create(replay_path.as_ptr()) };
    assert!(!stats.is_null());
    let (player_count, end_time) =
        unsafe { ((*stats).player_count, *(*stats).times.last().expect("frames")) };
    assert!(player_count > 0);

    let read_players = |time: f32| {
        (0..player_count as u32)
            .map(|index| {
                let mut activity = SaPlayerActivityStats::default();
                let mut boost = SaBoostStats::default();
                unsafe {
                    assert_eq!(
                        subtr_actor_bakkesmod_read_replay_player_activity_stats(
                            stats, time, index, &mut activity,
                        ),
                        1
                    );
                    assert_eq!(
                        subtr_actor_bakkesmod_read_replay_boost_stats(stats, time, index, &mut boost),
                        1
                    );
                }
                (activity, boost)
            })
            .collect::<Vec<_>>()
    };
    let read_team = |time: f32| {
        let mut team = SaTeamActivityStats::default();
        let read =
            unsafe { subtr_actor_bakkesmod_read_replay_team_activity_stats(stats, time, &mut team) };
        assert_eq!(read, 1);
        team
    };

    let (halfway, end) = (read_players(end_time * 0.5), read_players(end_time));
    let total_touches = |players: &[(SaPlayerActivityStats, SaBoostStats)]| -> u32 {
        players.iter().map(|(activity, _)| activity.touches).sum()
    };
    assert!(total_touches(&halfway) > 0);
    assert!(total_touches(&end) > total_touches(&halfway));
    assert!(end.iter().any(|(activity, _)| activity.possessions > 0));
    for ((early, early_boost), (late, late_boost)) in halfway.iter().zip(&end) {
        assert!(late.touches >= early.touches);
        assert!(late.positioning_seconds > early.positioning_seconds);
        assert!(late_boost.collected >= early_boost.collected);
        assert!(late_boost.tracked_seconds > early_boost.tracked_seconds);
    }
    let (halfway_team, end_team) = (read_team(end_time * 0.5), read_team(end_time));
    assert!(halfway_team.possession_tracked_seconds > 0.0);
    assert!(end_team.possession_tracked_seconds > halfway_team.possession_tracked_seconds);
    assert!(end_team.ball_tracked_seconds > halfway_team.ball_tracked_seconds);

    let mut activity = SaPlayerActivityStats::default();
    assert_eq!(
        unsafe {
            subtr_actor_bakkesmod_read_replay_player_activity_stats(
                stats,
                end_time,
                player_count as u32,
                &mut activity,
            )
        },
        0
    );
    unsafe { subtr_actor_bakkesmod_replay_stats_destroy(stats) };
}
