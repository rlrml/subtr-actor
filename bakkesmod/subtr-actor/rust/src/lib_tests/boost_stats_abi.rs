#[test]
fn live_boost_stats_use_hud_units_and_survive_match_finish() {
    let mut engine = SaEngine::default();
    let mut empty = player_at_index(7, true, SaVec3::default());
    empty.boost_amount = 0.0;
    empty.last_boost_amount = 0.0;
    let mut full = player_at_index(9, false, SaVec3::default());
    full.boost_amount = 255.0;
    full.last_boost_amount = 255.0;
    let players = [empty, full];
    let ball = rigid_body(SaVec3::default(), SaVec3::default());
    let mut stats = SaBoostStats::default();
    assert_eq!(
        unsafe { subtr_actor_bakkesmod_read_boost_stats(&engine, 7, &mut stats) },
        0
    );

    for number in 1..=5 {
        let mut frame = live_frame(number, ball, &players);
        frame.has_live_play = 1;
        assert_eq!(unsafe { subtr_actor_bakkesmod_process_frame(&mut engine, &frame) }, 0);
    }

    assert_eq!(
        unsafe { subtr_actor_bakkesmod_read_boost_stats(&engine, 7, &mut stats) },
        1
    );
    assert_eq!(stats.average_boost, 0.0);
    assert!(stats.tracked_seconds > 0.0);
    assert_eq!(stats.empty_seconds, stats.tracked_seconds);
    assert_eq!(stats.full_seconds, 0.0);

    assert_eq!(unsafe { subtr_actor_bakkesmod_finish(&mut engine) }, 0);
    assert_eq!(
        unsafe { subtr_actor_bakkesmod_read_boost_stats(&engine, 9, &mut stats) },
        1
    );
    assert!((stats.average_boost - 100.0).abs() < 0.001);
    assert_eq!(stats.full_seconds, stats.tracked_seconds);
    assert_eq!(
        unsafe { subtr_actor_bakkesmod_read_boost_stats(&engine, 99, &mut stats) },
        0
    );
    assert!((stats.average_boost - 100.0).abs() < 0.001);
}
