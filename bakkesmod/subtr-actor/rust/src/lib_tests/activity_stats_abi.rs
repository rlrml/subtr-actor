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
