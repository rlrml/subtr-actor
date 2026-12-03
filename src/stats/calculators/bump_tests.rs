use super::*;

fn rigid_body(position: glam::Vec3, velocity: glam::Vec3) -> boxcars::RigidBody {
    boxcars::RigidBody {
        sleeping: false,
        location: glam_to_vec(&position),
        rotation: boxcars::Quaternion {
            x: 0.0,
            y: 0.0,
            z: 0.0,
            w: 1.0,
        },
        linear_velocity: Some(glam_to_vec(&velocity)),
        angular_velocity: Some(glam_to_vec(&glam::Vec3::ZERO)),
    }
}

fn player(id: u64, is_team_0: bool, position: glam::Vec3, velocity: glam::Vec3) -> PlayerSample {
    PlayerSample {
        player_id: boxcars::RemoteId::Steam(id),
        is_team_0,
        hitbox: default_car_hitbox(),
        rigid_body: Some(rigid_body(position, velocity)),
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

fn frame(frame_number: usize, time: f32) -> FrameInfo {
    FrameInfo {
        frame_number,
        time,
        dt: 0.1,
        seconds_remaining: None,
    }
}

fn active_fifty_fifty(team_zero_player: PlayerId, team_one_player: PlayerId) -> FiftyFiftyState {
    FiftyFiftyState {
        active_event: Some(ActiveFiftyFifty {
            start_time: 0.0,
            start_frame: 0,
            last_touch_time: 0.1,
            last_touch_frame: 1,
            is_kickoff: false,
            team_zero_player: Some(team_zero_player),
            team_one_player: Some(team_one_player),
            team_zero_touch_time: Some(0.0),
            team_zero_touch_frame: Some(0),
            team_zero_dodge_contact: false,
            team_one_touch_time: Some(0.0),
            team_one_touch_frame: Some(0),
            team_one_dodge_contact: false,
            team_zero_position: [100.0, 0.0, 17.0],
            team_one_position: [280.0, 0.0, 17.0],
            midpoint: [190.0, 0.0, 17.0],
            plane_normal: [1.0, 0.0, 0.0],
        }),
        ..FiftyFiftyState::default()
    }
}

fn players(players: Vec<PlayerSample>) -> PlayerFrameState {
    PlayerFrameState { players }
}

#[test]
fn bump_detector_credits_player_with_clear_directional_impulse() {
    let mut calculator = BumpCalculator::new();
    let initiator_id = boxcars::RemoteId::Steam(1);
    let victim_id = boxcars::RemoteId::Steam(2);

    calculator
        .update(
            &frame(0, 0.0),
            &players(vec![
                player(
                    1,
                    true,
                    glam::Vec3::new(0.0, 0.0, 17.0),
                    glam::Vec3::new(1200.0, 0.0, 0.0),
                ),
                player(
                    2,
                    false,
                    glam::Vec3::new(260.0, 0.0, 17.0),
                    glam::Vec3::ZERO,
                ),
            ]),
            &FrameEventsState::default(),
            &LivePlayState::active_play(),
        )
        .unwrap();

    calculator
        .update(
            &frame(1, 0.1),
            &players(vec![
                player(
                    1,
                    true,
                    glam::Vec3::new(120.0, 0.0, 17.0),
                    glam::Vec3::new(650.0, 0.0, 0.0),
                ),
                player(
                    2,
                    false,
                    glam::Vec3::new(245.0, 0.0, 17.0),
                    glam::Vec3::new(700.0, 0.0, 0.0),
                ),
            ]),
            &FrameEventsState::default(),
            &LivePlayState::active_play(),
        )
        .unwrap();
    calculator.finish();

    assert_eq!(calculator.events().len(), 1);
    let event = &calculator.events()[0];
    assert_eq!(event.initiator, initiator_id);
    assert_eq!(event.victim, victim_id);
    assert!(!event.is_team_bump);
    assert!(event.confidence > 0.4);

    assert_eq!(
        calculator
            .player_stats()
            .get(&boxcars::RemoteId::Steam(1))
            .unwrap()
            .bumps_inflicted,
        1
    );
    assert_eq!(
        calculator
            .player_stats()
            .get(&boxcars::RemoteId::Steam(2))
            .unwrap()
            .bumps_taken,
        1
    );
    assert_eq!(calculator.team_zero_stats().bumps_inflicted, 1);
}

#[test]
fn bump_detector_requires_clear_victim_impulse() {
    let mut calculator = BumpCalculator::new();

    calculator
        .update(
            &frame(0, 0.0),
            &players(vec![
                player(
                    1,
                    true,
                    glam::Vec3::new(0.0, 0.0, 17.0),
                    glam::Vec3::new(1000.0, 0.0, 0.0),
                ),
                player(
                    2,
                    false,
                    glam::Vec3::new(260.0, 0.0, 17.0),
                    glam::Vec3::ZERO,
                ),
            ]),
            &FrameEventsState::default(),
            &LivePlayState::active_play(),
        )
        .unwrap();

    calculator
        .update(
            &frame(1, 0.1),
            &players(vec![
                player(
                    1,
                    true,
                    glam::Vec3::new(100.0, 0.0, 17.0),
                    glam::Vec3::new(800.0, 0.0, 0.0),
                ),
                player(
                    2,
                    false,
                    glam::Vec3::new(235.0, 0.0, 17.0),
                    glam::Vec3::new(150.0, 0.0, 0.0),
                ),
            ]),
            &FrameEventsState::default(),
            &LivePlayState::active_play(),
        )
        .unwrap();

    assert!(calculator.events().is_empty());
    assert!(calculator.player_stats().is_empty());
}

#[test]
fn bump_detector_credits_clear_victim_impulse_without_sampled_initiator_slowdown() {
    let mut calculator = BumpCalculator::new();
    let initiator_id = boxcars::RemoteId::Steam(1);
    let victim_id = boxcars::RemoteId::Steam(2);

    calculator
        .update(
            &frame(0, 0.0),
            &players(vec![
                player(
                    1,
                    true,
                    glam::Vec3::new(0.0, 0.0, 17.0),
                    glam::Vec3::new(1200.0, 0.0, 0.0),
                ),
                player(
                    2,
                    false,
                    glam::Vec3::new(260.0, 0.0, 17.0),
                    glam::Vec3::ZERO,
                ),
            ]),
            &FrameEventsState::default(),
            &LivePlayState::active_play(),
        )
        .unwrap();

    calculator
        .update(
            &frame(1, 0.1),
            &players(vec![
                player(
                    1,
                    true,
                    glam::Vec3::new(120.0, 0.0, 17.0),
                    glam::Vec3::new(1200.0, 0.0, 0.0),
                ),
                player(
                    2,
                    false,
                    glam::Vec3::new(245.0, 0.0, 17.0),
                    glam::Vec3::new(700.0, 0.0, 0.0),
                ),
            ]),
            &FrameEventsState::default(),
            &LivePlayState::active_play(),
        )
        .unwrap();
    calculator.finish();

    assert_eq!(calculator.events().len(), 1);
    let event = &calculator.events()[0];
    assert_eq!(event.initiator, initiator_id);
    assert_eq!(event.victim, victim_id);
    assert!(event.victim_impulse >= BUMP_ONE_SIDED_MIN_VICTIM_PUSH);
    assert!(event.closing_speed >= BUMP_ONE_SIDED_MIN_CLOSING_SPEED);
}

#[test]
fn bump_detector_rejects_center_near_cars_with_separated_hitboxes() {
    let mut calculator = BumpCalculator::new();

    calculator
        .update(
            &frame(0, 0.0),
            &players(vec![
                player(
                    1,
                    true,
                    glam::Vec3::new(0.0, 0.0, 17.0),
                    glam::Vec3::new(1200.0, 0.0, 0.0),
                ),
                player(
                    2,
                    false,
                    glam::Vec3::new(260.0, 0.0, 17.0),
                    glam::Vec3::ZERO,
                ),
            ]),
            &FrameEventsState::default(),
            &LivePlayState::active_play(),
        )
        .unwrap();

    calculator
        .update(
            &frame(1, 0.1),
            &players(vec![
                player(
                    1,
                    true,
                    glam::Vec3::new(120.0, 0.0, 17.0),
                    glam::Vec3::new(650.0, 0.0, 0.0),
                ),
                player(
                    2,
                    false,
                    glam::Vec3::new(300.0, 0.0, 17.0),
                    glam::Vec3::new(700.0, 0.0, 0.0),
                ),
            ]),
            &FrameEventsState::default(),
            &LivePlayState::active_play(),
        )
        .unwrap();

    assert!(calculator.events().is_empty());
    assert!(calculator.player_stats().is_empty());
}

#[test]
fn bump_detector_suppresses_active_fifty_fifty_pair() {
    let mut calculator = BumpCalculator::new();
    let initiator_id = boxcars::RemoteId::Steam(1);
    let victim_id = boxcars::RemoteId::Steam(2);

    calculator
        .update_with_fifty_fifty_state(
            &frame(0, 0.0),
            &players(vec![
                player(
                    1,
                    true,
                    glam::Vec3::new(0.0, 0.0, 17.0),
                    glam::Vec3::new(1200.0, 0.0, 0.0),
                ),
                player(
                    2,
                    false,
                    glam::Vec3::new(260.0, 0.0, 17.0),
                    glam::Vec3::ZERO,
                ),
            ]),
            &FrameEventsState::default(),
            &active_fifty_fifty(initiator_id.clone(), victim_id.clone()),
            &LivePlayState::active_play(),
        )
        .unwrap();

    calculator
        .update_with_fifty_fifty_state(
            &frame(1, 0.1),
            &players(vec![
                player(
                    1,
                    true,
                    glam::Vec3::new(120.0, 0.0, 17.0),
                    glam::Vec3::new(650.0, 0.0, 0.0),
                ),
                player(
                    2,
                    false,
                    glam::Vec3::new(245.0, 0.0, 17.0),
                    glam::Vec3::new(700.0, 0.0, 0.0),
                ),
            ]),
            &FrameEventsState::default(),
            &active_fifty_fifty(initiator_id, victim_id),
            &LivePlayState::active_play(),
        )
        .unwrap();

    assert!(calculator.events().is_empty());
    assert!(calculator.player_stats().is_empty());
}

#[test]
fn bump_detector_ignores_ambiguous_or_weak_contacts() {
    let mut calculator = BumpCalculator::new();

    calculator
        .update(
            &frame(0, 0.0),
            &players(vec![
                player(
                    1,
                    true,
                    glam::Vec3::new(0.0, 0.0, 17.0),
                    glam::Vec3::new(200.0, 0.0, 0.0),
                ),
                player(
                    2,
                    false,
                    glam::Vec3::new(240.0, 0.0, 17.0),
                    glam::Vec3::new(-200.0, 0.0, 0.0),
                ),
            ]),
            &FrameEventsState::default(),
            &LivePlayState::active_play(),
        )
        .unwrap();

    calculator
        .update(
            &frame(1, 0.1),
            &players(vec![
                player(
                    1,
                    true,
                    glam::Vec3::new(20.0, 0.0, 17.0),
                    glam::Vec3::new(120.0, 0.0, 0.0),
                ),
                player(
                    2,
                    false,
                    glam::Vec3::new(220.0, 0.0, 17.0),
                    glam::Vec3::new(-120.0, 0.0, 0.0),
                ),
            ]),
            &FrameEventsState::default(),
            &LivePlayState::active_play(),
        )
        .unwrap();

    assert!(calculator.events().is_empty());
    assert!(calculator.player_stats().is_empty());
}

#[test]
fn bump_detector_suppresses_same_pair_repeats() {
    let samples = [
        (0.0, 1200.0, 260.0, 0.0),
        (120.0, 650.0, 245.0, 700.0),
        (185.0, 650.0, 345.0, 1000.0),
        (250.0, 650.0, 435.0, 900.0),
        (325.0, 1500.0, 495.0, 100.0),
        (470.0, 950.0, 595.0, 800.0),
        (565.0, 950.0, 700.0, 850.0),
        (660.0, 950.0, 795.0, 950.0),
    ];

    let run = |start_frame| {
        let mut calculator = BumpCalculator::new();
        for (frame_number, (initiator_x, initiator_vx, victim_x, victim_vx)) in
            samples.into_iter().enumerate().skip(start_frame)
        {
            calculator
                .update(
                    &frame(frame_number, frame_number as f32 * 0.1),
                    &players(vec![
                        player(
                            1,
                            true,
                            glam::Vec3::new(initiator_x, 0.0, 17.0),
                            glam::Vec3::X * initiator_vx,
                        ),
                        player(
                            2,
                            false,
                            glam::Vec3::new(victim_x, 0.0, 17.0),
                            glam::Vec3::X * victim_vx,
                        ),
                    ]),
                    &FrameEventsState::default(),
                    &LivePlayState::active_play(),
                )
                .unwrap();
        }
        calculator
    };

    let calculator = run(0);
    assert_eq!(calculator.events().len(), 1);
    assert_eq!(calculator.events()[0].resolved_frame, 3);
    let repeat_only = run(4);
    assert_eq!(repeat_only.events().len(), 1);
    assert_eq!(repeat_only.events()[0].resolved_frame, 7);
}

#[test]
fn bump_stats_accumulator_derives_summaries_from_events() {
    let events = vec![
        BumpEvent {
            time: 1.0,
            frame: 10,
            resolved_time: 1.0,
            resolved_frame: 10,
            initiator: boxcars::RemoteId::Steam(1),
            victim: boxcars::RemoteId::Steam(2),
            initiator_is_team_0: true,
            victim_is_team_0: false,
            is_team_bump: false,
            strength: 800.0,
            confidence: 0.75,
            contact_distance: 120.0,
            closing_speed: 900.0,
            victim_impulse: 500.0,
            initiator_position: [0.0, 0.0, 17.0],
            victim_position: [150.0, 0.0, 17.0],
        },
        BumpEvent {
            time: 2.0,
            frame: 20,
            resolved_time: 2.0,
            resolved_frame: 20,
            initiator: boxcars::RemoteId::Steam(1),
            victim: boxcars::RemoteId::Steam(3),
            initiator_is_team_0: true,
            victim_is_team_0: true,
            is_team_bump: true,
            strength: 1000.0,
            confidence: 0.8,
            contact_distance: 110.0,
            closing_speed: 950.0,
            victim_impulse: 600.0,
            initiator_position: [0.0, 0.0, 17.0],
            victim_position: [150.0, 0.0, 17.0],
        },
    ];

    let stats = BumpStatsAccumulator::from_events(&events);
    let initiator_stats = stats
        .player_stats()
        .get(&boxcars::RemoteId::Steam(1))
        .expect("initiator should have derived stats");
    assert_eq!(initiator_stats.bumps_inflicted, 2);
    assert_eq!(initiator_stats.team_bumps_inflicted, 1);
    assert_eq!(initiator_stats.last_bump_time, Some(2.0));
    assert_eq!(initiator_stats.last_bump_frame, Some(20));
    assert_eq!(initiator_stats.last_bump_strength, Some(1000.0));
    assert_eq!(initiator_stats.max_bump_strength, 1000.0);
    assert_eq!(initiator_stats.cumulative_bump_strength, 1800.0);
    assert_eq!(initiator_stats.average_bump_strength(), 900.0);

    assert_eq!(
        stats
            .player_stats()
            .get(&boxcars::RemoteId::Steam(2))
            .expect("first victim should have derived stats")
            .bumps_taken,
        1
    );
    assert_eq!(
        stats
            .player_stats()
            .get(&boxcars::RemoteId::Steam(3))
            .expect("team-bump victim should have derived stats")
            .team_bumps_taken,
        1
    );
    assert_eq!(stats.team_zero_stats().bumps_inflicted, 2);
    assert_eq!(stats.team_zero_stats().team_bumps_inflicted, 1);
    assert_eq!(stats.team_one_stats().bumps_inflicted, 0);
}

fn frame_dt(frame_number: usize, time: f32, dt: f32) -> FrameInfo {
    FrameInfo {
        frame_number,
        time,
        dt,
        seconds_remaining: None,
    }
}

fn player_with_flags(
    id: u64,
    is_team_0: bool,
    position: glam::Vec3,
    velocity: glam::Vec3,
    dodge_active: bool,
) -> PlayerSample {
    let mut sample = player(id, is_team_0, position, velocity);
    sample.dodge_active = dodge_active;
    sample
}

#[test]
fn bump_detector_handles_staggered_replication_without_reverse_duplicate() {
    let mut calculator = BumpCalculator::new();
    let p1 = boxcars::RemoteId::Steam(1);
    let p2 = boxcars::RemoteId::Steam(2);

    // 30 Hz frames: attacker updates on frame 1 (slowing down), victim updates
    // one frame later on frame 2 (launched forward + popped up). Must emit ONE
    // bump with p1 -> p2, never a reversed p2 -> p1 duplicate.
    let timeline = [
        (
            glam::Vec3::new(0.0, 0.0, 17.0),
            glam::Vec3::new(1800.0, 0.0, 0.0),
            glam::Vec3::new(190.0, 0.0, 17.0),
            glam::Vec3::new(200.0, 0.0, 0.0),
        ),
        (
            glam::Vec3::new(60.0, 0.0, 17.0),
            glam::Vec3::new(1200.0, 0.0, 0.0),
            glam::Vec3::new(195.0, 0.0, 17.0),
            glam::Vec3::new(200.0, 0.0, 0.0),
        ),
        (
            glam::Vec3::new(105.0, 0.0, 17.0),
            glam::Vec3::new(1200.0, 0.0, 0.0),
            glam::Vec3::new(245.0, 0.0, 28.0),
            glam::Vec3::new(1600.0, 0.0, 340.0),
        ),
        (
            glam::Vec3::new(150.0, 0.0, 17.0),
            glam::Vec3::new(1180.0, 0.0, 0.0),
            glam::Vec3::new(305.0, 0.0, 40.0),
            glam::Vec3::new(1590.0, 0.0, 315.0),
        ),
        (
            glam::Vec3::new(195.0, 0.0, 17.0),
            glam::Vec3::new(1170.0, 0.0, 0.0),
            glam::Vec3::new(365.0, 0.0, 51.0),
            glam::Vec3::new(1580.0, 0.0, 290.0),
        ),
    ];

    for (idx, (pos1, vel1, pos2, vel2)) in timeline.into_iter().enumerate() {
        calculator
            .update(
                &frame_dt(idx, idx as f32 * 0.035, 0.035),
                &players(vec![
                    player(1, true, pos1, vel1),
                    player(2, false, pos2, vel2),
                ]),
                &FrameEventsState::default(),
                &LivePlayState::active_play(),
            )
            .unwrap();
    }

    assert_eq!(calculator.events().len(), 1);
    let event = &calculator.events()[0];
    assert_eq!(event.initiator, p1);
    assert_eq!(event.victim, p2);
}

#[test]
fn bump_detector_suppresses_demo_replicated_one_frame_after_contact() {
    let mut calculator = BumpCalculator::new();
    let p1 = boxcars::RemoteId::Steam(1);
    let p2 = boxcars::RemoteId::Steam(2);

    // Frame 0: approaching supersonic
    calculator
        .update(
            &frame_dt(0, 0.0, 0.034),
            &players(vec![
                player(
                    1,
                    true,
                    glam::Vec3::new(0.0, 0.0, 17.0),
                    glam::Vec3::new(2250.0, 0.0, 0.0),
                ),
                player(
                    2,
                    false,
                    glam::Vec3::new(180.0, 0.0, 17.0),
                    glam::Vec3::new(100.0, 0.0, 0.0),
                ),
            ]),
            &FrameEventsState::default(),
            &LivePlayState::active_play(),
        )
        .unwrap();

    // Frame 1: contact + attacker recoil shows up BEFORE demo attribute replicates
    calculator
        .update(
            &frame_dt(1, 0.034, 0.034),
            &players(vec![
                player(
                    1,
                    true,
                    glam::Vec3::new(75.0, 0.0, 17.0),
                    glam::Vec3::new(1000.0, 200.0, 300.0),
                ),
                player(
                    2,
                    false,
                    glam::Vec3::new(185.0, 0.0, 17.0),
                    glam::Vec3::new(100.0, 0.0, 0.0),
                ),
            ]),
            &FrameEventsState::default(),
            &LivePlayState::active_play(),
        )
        .unwrap();

    // Frame 2: demo event arrives
    let demo_events = FrameEventsState {
        active_demos: vec![DemoEventSample {
            attacker: p1,
            victim: p2,
        }],
        ..FrameEventsState::default()
    };
    for idx in 2..=6 {
        calculator
            .update(
                &frame_dt(idx, idx as f32 * 0.034, 0.034),
                &players(vec![player(
                    1,
                    true,
                    glam::Vec3::new(75.0 + (idx - 1) as f32 * 34.0, 0.0, 25.0),
                    glam::Vec3::new(1000.0, 200.0, 260.0),
                )]),
                &demo_events,
                &LivePlayState::active_play(),
            )
            .unwrap();
    }

    assert!(calculator.events().is_empty());
}

#[test]
fn bump_detector_detects_3d_aerial_and_head_on_collisions() {
    let mut calculator = BumpCalculator::new();
    let diver = boxcars::RemoteId::Steam(1);
    let target = boxcars::RemoteId::Steam(2);

    // Mid-air collision at z ~ 1000: fast diver slams straight down into slower
    // hovering car below.
    let timeline = [
        (
            glam::Vec3::new(0.0, 0.0, 1080.0),
            glam::Vec3::new(400.0, 0.0, -1800.0),
            glam::Vec3::new(10.0, 0.0, 960.0),
            glam::Vec3::new(100.0, 0.0, 300.0),
        ),
        (
            glam::Vec3::new(14.0, 0.0, 1010.0),
            glam::Vec3::new(400.0, 0.0, -50.0),
            glam::Vec3::new(14.0, 0.0, 970.0),
            glam::Vec3::new(500.0, 0.0, -1600.0),
        ),
        (
            glam::Vec3::new(28.0, 0.0, 1008.0),
            glam::Vec3::new(400.0, 0.0, -72.0),
            glam::Vec3::new(32.0, 0.0, 914.0),
            glam::Vec3::new(500.0, 0.0, -1622.0),
        ),
        (
            glam::Vec3::new(42.0, 0.0, 1005.0),
            glam::Vec3::new(400.0, 0.0, -95.0),
            glam::Vec3::new(50.0, 0.0, 858.0),
            glam::Vec3::new(500.0, 0.0, -1645.0),
        ),
        (
            glam::Vec3::new(56.0, 0.0, 1002.0),
            glam::Vec3::new(400.0, 0.0, -118.0),
            glam::Vec3::new(68.0, 0.0, 800.0),
            glam::Vec3::new(500.0, 0.0, -1668.0),
        ),
    ];

    for (idx, (pos1, vel1, pos2, vel2)) in timeline.into_iter().enumerate() {
        calculator
            .update(
                &frame_dt(idx, idx as f32 * 0.035, 0.035),
                &players(vec![
                    player(1, true, pos1, vel1),
                    player(2, false, pos2, vel2),
                ]),
                &FrameEventsState::default(),
                &LivePlayState::active_play(),
            )
            .unwrap();
    }

    assert_eq!(calculator.events().len(), 1);
    assert_eq!(calculator.events()[0].initiator, diver);
    assert_eq!(calculator.events()[0].victim, target);
}

#[test]
fn bump_detector_rejects_victim_dodge_pass_by_with_unperturbed_other_car() {
    let mut calculator = BumpCalculator::new();

    // Car 1 moves at constant velocity (zero collision force); Car 2 starts a
    // dodge right next to Car 1 and jumps 550 uu/s away.
    let timeline = [
        (
            glam::Vec3::new(0.0, 0.0, 100.0),
            glam::Vec3::new(500.0, 0.0, 0.0),
            false,
            glam::Vec3::new(150.0, 60.0, 60.0),
            glam::Vec3::new(-1500.0, 0.0, 0.0),
            false,
        ),
        (
            glam::Vec3::new(18.0, 0.0, 99.0),
            glam::Vec3::new(500.0, 0.0, -23.0),
            false,
            glam::Vec3::new(100.0, 75.0, 60.0),
            glam::Vec3::new(-1200.0, 500.0, 0.0),
            true,
        ),
        (
            glam::Vec3::new(36.0, 0.0, 97.0),
            glam::Vec3::new(500.0, 0.0, -46.0),
            false,
            glam::Vec3::new(55.0, 95.0, 60.0),
            glam::Vec3::new(-1200.0, 500.0, -23.0),
            true,
        ),
        (
            glam::Vec3::new(54.0, 0.0, 94.0),
            glam::Vec3::new(500.0, 0.0, -69.0),
            false,
            glam::Vec3::new(10.0, 115.0, 58.0),
            glam::Vec3::new(-1200.0, 500.0, -46.0),
            true,
        ),
        (
            glam::Vec3::new(72.0, 0.0, 90.0),
            glam::Vec3::new(500.0, 0.0, -92.0),
            false,
            glam::Vec3::new(-35.0, 135.0, 55.0),
            glam::Vec3::new(-1200.0, 500.0, -69.0),
            true,
        ),
    ];

    for (idx, (p1, v1, d1, p2, v2, d2)) in timeline.into_iter().enumerate() {
        calculator
            .update(
                &frame_dt(idx, idx as f32 * 0.035, 0.035),
                &players(vec![
                    player_with_flags(1, true, p1, v1, d1),
                    player_with_flags(2, false, p2, v2, d2),
                ]),
                &FrameEventsState::default(),
                &LivePlayState::active_play(),
            )
            .unwrap();
    }

    assert!(calculator.events().is_empty());
}

#[test]
fn bump_detector_rejects_wall_bounce_and_floor_landing_false_positives() {
    // Case 1: Car 2 slams into the back wall (y = -5120) and rebounds along +Y
    // while Car 1 drives parallel along the wall.
    let mut wall_calc = BumpCalculator::new();
    let wall_timeline = [
        (
            glam::Vec3::new(1500.0, -5100.0, 350.0),
            glam::Vec3::new(-1800.0, 0.0, 0.0),
            glam::Vec3::new(1490.0, -5040.0, 440.0),
            glam::Vec3::new(-1500.0, -1600.0, 0.0),
        ),
        (
            glam::Vec3::new(1437.0, -5100.0, 350.0),
            glam::Vec3::new(-1800.0, 0.0, 0.0),
            glam::Vec3::new(1435.0, -5100.0, 440.0),
            glam::Vec3::new(-1500.0, 450.0, 0.0),
        ),
        (
            glam::Vec3::new(1374.0, -5100.0, 350.0),
            glam::Vec3::new(-1800.0, 0.0, 0.0),
            glam::Vec3::new(1380.0, -5084.0, 440.0),
            glam::Vec3::new(-1500.0, 450.0, 0.0),
        ),
        (
            glam::Vec3::new(1311.0, -5100.0, 350.0),
            glam::Vec3::new(-1800.0, 0.0, 0.0),
            glam::Vec3::new(1325.0, -5068.0, 440.0),
            glam::Vec3::new(-1500.0, 450.0, 0.0),
        ),
    ];
    for (idx, (p1, v1, p2, v2)) in wall_timeline.into_iter().enumerate() {
        wall_calc
            .update(
                &frame_dt(idx, idx as f32 * 0.035, 0.035),
                &players(vec![player(1, true, p1, v1), player(2, false, p2, v2)]),
                &FrameEventsState::default(),
                &LivePlayState::active_play(),
            )
            .unwrap();
    }
    assert!(wall_calc.events().is_empty());

    // Case 2: Car 2 lands hard on the floor from high downward speed and skids
    // while Car 1 passes nearby untouched.
    let mut floor_calc = BumpCalculator::new();
    let floor_timeline = [
        (
            glam::Vec3::new(0.0, 0.0, 80.0),
            glam::Vec3::new(0.0, -2000.0, 0.0),
            glam::Vec3::new(90.0, 10.0, 55.0),
            glam::Vec3::new(1000.0, 1400.0, -1100.0),
        ),
        (
            glam::Vec3::new(0.0, -70.0, 78.0),
            glam::Vec3::new(0.0, -2000.0, -23.0),
            glam::Vec3::new(125.0, 55.0, 16.0),
            glam::Vec3::new(1100.0, 600.0, 40.0),
        ),
        (
            glam::Vec3::new(0.0, -140.0, 75.0),
            glam::Vec3::new(0.0, -2000.0, -46.0),
            glam::Vec3::new(165.0, 75.0, 17.0),
            glam::Vec3::new(1100.0, 600.0, 10.0),
        ),
        (
            glam::Vec3::new(0.0, -210.0, 71.0),
            glam::Vec3::new(0.0, -2000.0, -69.0),
            glam::Vec3::new(205.0, 95.0, 17.0),
            glam::Vec3::new(1100.0, 600.0, 0.0),
        ),
    ];
    for (idx, (p1, v1, p2, v2)) in floor_timeline.into_iter().enumerate() {
        floor_calc
            .update(
                &frame_dt(idx, idx as f32 * 0.035, 0.035),
                &players(vec![player(1, true, p1, v1), player(2, false, p2, v2)]),
                &FrameEventsState::default(),
                &LivePlayState::active_play(),
            )
            .unwrap();
    }
    assert!(floor_calc.events().is_empty());
}

#[test]
fn bump_detector_works_at_120hz_live_sampling_without_double_counting() {
    let mut calculator = BumpCalculator::new();
    let p1 = boxcars::RemoteId::Steam(1);
    let p2 = boxcars::RemoteId::Steam(2);
    let dt = 1.0 / 120.0;

    let mut pos1 = glam::Vec3::new(0.0, 0.0, 17.0);
    let mut vel1 = glam::Vec3::new(1800.0, 0.0, 0.0);
    let mut pos2 = glam::Vec3::new(145.0, 0.0, 17.0);
    let mut vel2 = glam::Vec3::new(200.0, 0.0, 0.0);

    for step in 0..30 {
        let time = step as f32 * dt;
        // Multi-tick collision impulse ramps over ticks 3..=5.
        if step == 3 {
            vel1.x = 1550.0;
            vel2 = glam::Vec3::new(700.0, 0.0, 120.0);
        } else if step == 4 {
            vel1.x = 1250.0;
            vel2 = glam::Vec3::new(1350.0, 0.0, 260.0);
        } else if step == 5 {
            vel1.x = 1100.0;
            vel2 = glam::Vec3::new(1650.0, 0.0, 340.0);
        } else if step > 5 {
            vel2.z += CAR_GRAVITY_Z * dt;
        }
        if step > 0 {
            pos1 += vel1 * dt;
            pos2 += vel2 * dt;
        }
        calculator
            .update(
                &frame_dt(step, time, dt),
                &players(vec![
                    player(1, true, pos1, vel1),
                    player(2, false, pos2, vel2),
                ]),
                &FrameEventsState::default(),
                &LivePlayState::active_play(),
            )
            .unwrap();
    }

    assert_eq!(calculator.events().len(), 1);
    assert_eq!(calculator.events()[0].initiator, p1);
    assert_eq!(calculator.events()[0].victim, p2);
}

#[test]
fn bump_detector_flushes_pending_bump_when_goal_ends_live_play() {
    let mut calculator = BumpCalculator::new();
    let p1 = boxcars::RemoteId::Steam(1);
    let p2 = boxcars::RemoteId::Steam(2);

    calculator
        .update(
            &frame_dt(0, 0.0, 0.035),
            &players(vec![
                player(
                    1,
                    true,
                    glam::Vec3::new(0.0, 0.0, 17.0),
                    glam::Vec3::new(1600.0, 0.0, 0.0),
                ),
                player(
                    2,
                    false,
                    glam::Vec3::new(160.0, 0.0, 17.0),
                    glam::Vec3::ZERO,
                ),
            ]),
            &FrameEventsState::default(),
            &LivePlayState::active_play(),
        )
        .unwrap();

    calculator
        .update(
            &frame_dt(1, 0.035, 0.035),
            &players(vec![
                player(
                    1,
                    true,
                    glam::Vec3::new(56.0, 0.0, 17.0),
                    glam::Vec3::new(900.0, 0.0, 0.0),
                ),
                player(
                    2,
                    false,
                    glam::Vec3::new(165.0, 0.0, 26.0),
                    glam::Vec3::new(1200.0, 0.0, 320.0),
                ),
            ]),
            &FrameEventsState::default(),
            &LivePlayState::active_play(),
        )
        .unwrap();

    // Goal scored immediately on the next frame (before the 0.085s window elapsed).
    calculator
        .update(
            &frame_dt(2, 0.070, 0.035),
            &players(vec![
                player(
                    1,
                    true,
                    glam::Vec3::new(88.0, 0.0, 17.0),
                    glam::Vec3::new(900.0, 0.0, 0.0),
                ),
                player(
                    2,
                    false,
                    glam::Vec3::new(207.0, 0.0, 37.0),
                    glam::Vec3::new(1200.0, 0.0, 300.0),
                ),
            ]),
            &FrameEventsState::default(),
            &LivePlayState::default(),
        )
        .unwrap();

    assert_eq!(calculator.events().len(), 1);
    assert_eq!(calculator.events()[0].initiator, p1);
    assert_eq!(calculator.events()[0].victim, p2);
}

#[test]
fn bump_detector_judges_pending_bump_at_a_sampling_gap() {
    let mut calculator = BumpCalculator::new();
    let p1 = boxcars::RemoteId::Steam(1);
    let p2 = boxcars::RemoteId::Steam(2);

    calculator
        .update(
            &frame_dt(0, 0.0, 0.035),
            &players(vec![
                player(
                    1,
                    true,
                    glam::Vec3::new(0.0, 0.0, 17.0),
                    glam::Vec3::new(1600.0, 0.0, 0.0),
                ),
                player(
                    2,
                    false,
                    glam::Vec3::new(160.0, 0.0, 17.0),
                    glam::Vec3::ZERO,
                ),
            ]),
            &FrameEventsState::default(),
            &LivePlayState::active_play(),
        )
        .unwrap();

    calculator
        .update(
            &frame_dt(1, 0.035, 0.035),
            &players(vec![
                player(
                    1,
                    true,
                    glam::Vec3::new(56.0, 0.0, 17.0),
                    glam::Vec3::new(900.0, 0.0, 0.0),
                ),
                player(
                    2,
                    false,
                    glam::Vec3::new(165.0, 0.0, 26.0),
                    glam::Vec3::new(1200.0, 0.0, 320.0),
                ),
            ]),
            &FrameEventsState::default(),
            &LivePlayState::active_play(),
        )
        .unwrap();

    // Play continues, but the next sample arrives after a 0.4 s gap.
    calculator
        .update(
            &frame_dt(2, 0.470, 0.4),
            &players(vec![
                player(
                    1,
                    true,
                    glam::Vec3::new(416.0, 0.0, 17.0),
                    glam::Vec3::new(900.0, 0.0, 0.0),
                ),
                player(
                    2,
                    false,
                    glam::Vec3::new(645.0, 0.0, 57.0),
                    glam::Vec3::new(1200.0, 0.0, 300.0),
                ),
            ]),
            &FrameEventsState::default(),
            &LivePlayState::active_play(),
        )
        .unwrap();

    assert_eq!(calculator.events().len(), 1);
    assert_eq!(calculator.events()[0].initiator, p1);
    assert_eq!(calculator.events()[0].victim, p2);
}

#[test]
fn bump_detector_suppresses_third_party_bystander_in_multi_car_crash() {
    let mut calculator = BumpCalculator::new();
    let attacker = boxcars::RemoteId::Steam(1);
    let victim = boxcars::RemoteId::Steam(2);

    // Car 1 smashes Car 2 violently mid-air while bystander Car 3 flies nearby
    // with minimal velocity change. Only Car 1 -> Car 2 should be emitted.
    let timeline = [
        (
            glam::Vec3::new(0.0, 180.0, 500.0),
            glam::Vec3::new(0.0, -2100.0, 0.0),
            glam::Vec3::new(0.0, 0.0, 500.0),
            glam::Vec3::new(0.0, 200.0, 0.0),
            glam::Vec3::new(120.0, -30.0, 500.0),
            glam::Vec3::new(-100.0, 200.0, 0.0),
        ),
        (
            glam::Vec3::new(0.0, 100.0, 500.0),
            glam::Vec3::new(0.0, -900.0, 0.0),
            glam::Vec3::new(0.0, -5.0, 500.0),
            glam::Vec3::new(0.0, -1800.0, 0.0),
            glam::Vec3::new(112.0, -23.0, 500.0),
            glam::Vec3::new(-40.0, 180.0, 0.0),
        ),
        (
            glam::Vec3::new(0.0, 68.0, 498.0),
            glam::Vec3::new(0.0, -900.0, -23.0),
            glam::Vec3::new(0.0, -68.0, 498.0),
            glam::Vec3::new(0.0, -1800.0, -23.0),
            glam::Vec3::new(110.0, -16.0, 498.0),
            glam::Vec3::new(-40.0, 180.0, -23.0),
        ),
        (
            glam::Vec3::new(0.0, 36.0, 495.0),
            glam::Vec3::new(0.0, -900.0, -46.0),
            glam::Vec3::new(0.0, -131.0, 495.0),
            glam::Vec3::new(0.0, -1800.0, -46.0),
            glam::Vec3::new(108.0, -9.0, 495.0),
            glam::Vec3::new(-40.0, 180.0, -46.0),
        ),
        (
            glam::Vec3::new(0.0, 4.0, 491.0),
            glam::Vec3::new(0.0, -900.0, -69.0),
            glam::Vec3::new(0.0, -194.0, 491.0),
            glam::Vec3::new(0.0, -1800.0, -69.0),
            glam::Vec3::new(106.0, -2.0, 491.0),
            glam::Vec3::new(-40.0, 180.0, -69.0),
        ),
        (
            glam::Vec3::new(0.0, -28.0, 486.0),
            glam::Vec3::new(0.0, -900.0, -92.0),
            glam::Vec3::new(0.0, -257.0, 486.0),
            glam::Vec3::new(0.0, -1800.0, -92.0),
            glam::Vec3::new(104.0, 5.0, 486.0),
            glam::Vec3::new(-40.0, 180.0, -92.0),
        ),
    ];

    for (idx, (p1, v1, p2, v2, p3, v3)) in timeline.into_iter().enumerate() {
        calculator
            .update(
                &frame_dt(idx, idx as f32 * 0.035, 0.035),
                &players(vec![
                    player(1, true, p1, v1),
                    player(2, false, p2, v2),
                    player(3, false, p3, v3),
                ]),
                &FrameEventsState::default(),
                &LivePlayState::active_play(),
            )
            .unwrap();
    }

    assert_eq!(calculator.events().len(), 1);
    assert_eq!(calculator.events()[0].initiator, attacker);
    assert_eq!(calculator.events()[0].victim, victim);
}

#[test]
fn bump_detector_does_not_credit_stationary_car_when_approaching_car_decelerates() {
    let mut calculator = BumpCalculator::new();

    // Car 1 drives toward stationary Car 2 and decelerates from 1200 -> 500 while
    // Car 2 remains completely stationary. Car 2 must never be credited with bumping Car 1.
    calculator
        .update(
            &frame_dt(0, 0.0, 0.035),
            &players(vec![
                player(
                    1,
                    true,
                    glam::Vec3::new(0.0, 0.0, 17.0),
                    glam::Vec3::new(1200.0, 0.0, 0.0),
                ),
                player(
                    2,
                    false,
                    glam::Vec3::new(170.0, 0.0, 17.0),
                    glam::Vec3::ZERO,
                ),
            ]),
            &FrameEventsState::default(),
            &LivePlayState::active_play(),
        )
        .unwrap();

    for idx in 1..=5 {
        let x1 = 42.0 + (idx - 1) as f32 * 17.5;
        calculator
            .update(
                &frame_dt(idx, idx as f32 * 0.035, 0.035),
                &players(vec![
                    player(
                        1,
                        true,
                        glam::Vec3::new(x1, 0.0, 17.0),
                        glam::Vec3::new(500.0, 0.0, 0.0),
                    ),
                    player(
                        2,
                        false,
                        glam::Vec3::new(170.0, 0.0, 17.0),
                        glam::Vec3::ZERO,
                    ),
                ]),
                &FrameEventsState::default(),
                &LivePlayState::active_play(),
            )
            .unwrap();
    }
    calculator.finish();

    assert!(
        calculator.events().is_empty(),
        "stationary car must not be credited as initiator: {:?}",
        calculator.events()
    );
}

#[test]
fn bump_detector_suppresses_one_frame_late_demo_at_10hz() {
    let mut calculator = BumpCalculator::new();
    let p1 = boxcars::RemoteId::Steam(1);
    let p2 = boxcars::RemoteId::Steam(2);

    // 10 Hz (dt = 0.1s): contact occurs on frame 1 and the demo replicates on
    // frame 2. The detector must wait for frame 2 rather than immediately
    // finalizing on frame 1.
    calculator
        .update(
            &frame_dt(0, 0.0, 0.1),
            &players(vec![
                player(
                    1,
                    true,
                    glam::Vec3::new(0.0, 0.0, 17.0),
                    glam::Vec3::new(2250.0, 0.0, 0.0),
                ),
                player(
                    2,
                    false,
                    glam::Vec3::new(260.0, 0.0, 17.0),
                    glam::Vec3::new(100.0, 0.0, 0.0),
                ),
            ]),
            &FrameEventsState::default(),
            &LivePlayState::active_play(),
        )
        .unwrap();

    calculator
        .update(
            &frame_dt(1, 0.1, 0.1),
            &players(vec![
                player(
                    1,
                    true,
                    glam::Vec3::new(140.0, 0.0, 17.0),
                    glam::Vec3::new(1000.0, 200.0, 300.0),
                ),
                player(
                    2,
                    false,
                    glam::Vec3::new(265.0, 0.0, 17.0),
                    glam::Vec3::new(100.0, 0.0, 0.0),
                ),
            ]),
            &FrameEventsState::default(),
            &LivePlayState::active_play(),
        )
        .unwrap();

    assert!(
        calculator.events().is_empty(),
        "must not commit before next 10 Hz sample can report a demolition"
    );

    let demo_events = FrameEventsState {
        active_demos: vec![DemoEventSample {
            attacker: p1,
            victim: p2,
        }],
        ..FrameEventsState::default()
    };
    calculator
        .update(
            &frame_dt(2, 0.2, 0.1),
            &players(vec![player(
                1,
                true,
                glam::Vec3::new(240.0, 0.0, 40.0),
                glam::Vec3::new(1000.0, 200.0, 235.0),
            )]),
            &demo_events,
            &LivePlayState::active_play(),
        )
        .unwrap();
    calculator.finish();

    assert!(calculator.events().is_empty());
}

#[test]
fn bump_detector_finish_matches_non_live_play_flush_at_end_of_stream() {
    let mut eof_calc = BumpCalculator::new();
    let mut goal_calc = BumpCalculator::new();

    let f0_players = players(vec![
        player(
            1,
            true,
            glam::Vec3::new(0.0, 0.0, 17.0),
            glam::Vec3::new(1600.0, 0.0, 0.0),
        ),
        player(
            2,
            false,
            glam::Vec3::new(160.0, 0.0, 17.0),
            glam::Vec3::ZERO,
        ),
    ]);
    let f1_players = players(vec![
        player(
            1,
            true,
            glam::Vec3::new(56.0, 0.0, 17.0),
            glam::Vec3::new(900.0, 0.0, 0.0),
        ),
        player(
            2,
            false,
            glam::Vec3::new(165.0, 0.0, 26.0),
            glam::Vec3::new(1200.0, 0.0, 320.0),
        ),
    ]);

    for calc in [&mut eof_calc, &mut goal_calc] {
        calc.update(
            &frame_dt(0, 0.0, 0.035),
            &f0_players,
            &FrameEventsState::default(),
            &LivePlayState::active_play(),
        )
        .unwrap();
        calc.update(
            &frame_dt(1, 0.035, 0.035),
            &f1_players,
            &FrameEventsState::default(),
            &LivePlayState::active_play(),
        )
        .unwrap();
    }

    // Stream 1 ends at EOF on frame 1; Stream 2 exits live play on frame 2.
    eof_calc.finish();
    goal_calc
        .update(
            &frame_dt(2, 0.070, 0.035),
            &f1_players,
            &FrameEventsState::default(),
            &LivePlayState::default(),
        )
        .unwrap();

    assert_eq!(eof_calc.events().len(), 1);
    assert_eq!(goal_calc.events().len(), 1);
    let eof_event = &eof_calc.events()[0];
    let goal_event = &goal_calc.events()[0];
    assert_eq!(eof_event.initiator, goal_event.initiator);
    assert_eq!(eof_event.victim, goal_event.victim);
    assert_eq!(eof_event.frame, 1);
    assert_eq!(goal_event.frame, 1);
    assert_eq!(eof_event.resolved_frame, 1);
    assert_eq!(goal_event.resolved_frame, 2);
}

#[test]
fn bump_detector_preserves_contact_time_and_matches_goal_when_confirmed_after_goal() {
    let mut calculator = BumpCalculator::new();
    let p1 = boxcars::RemoteId::Steam(1);
    let p2 = boxcars::RemoteId::Steam(2);

    // Contact occurs on frame 10 (t = 10.035), goal is scored on frame 11 (t = 10.070),
    // and live play ends / confirmation flushes on frame 12 (t = 10.105).
    calculator
        .update(
            &frame_dt(9, 10.0, 0.035),
            &players(vec![
                player(
                    1,
                    true,
                    glam::Vec3::new(0.0, 0.0, 17.0),
                    glam::Vec3::new(1600.0, 0.0, 0.0),
                ),
                player(
                    2,
                    false,
                    glam::Vec3::new(160.0, 0.0, 17.0),
                    glam::Vec3::ZERO,
                ),
            ]),
            &FrameEventsState::default(),
            &LivePlayState::active_play(),
        )
        .unwrap();

    calculator
        .update(
            &frame_dt(10, 10.035, 0.035),
            &players(vec![
                player(
                    1,
                    true,
                    glam::Vec3::new(56.0, 0.0, 17.0),
                    glam::Vec3::new(900.0, 0.0, 0.0),
                ),
                player(
                    2,
                    false,
                    glam::Vec3::new(165.0, 0.0, 26.0),
                    glam::Vec3::new(1200.0, 0.0, 320.0),
                ),
            ]),
            &FrameEventsState::default(),
            &LivePlayState::active_play(),
        )
        .unwrap();

    calculator
        .update(
            &frame_dt(11, 10.070, 0.035),
            &players(vec![
                player(
                    1,
                    true,
                    glam::Vec3::new(88.0, 0.0, 17.0),
                    glam::Vec3::new(900.0, 0.0, 0.0),
                ),
                player(
                    2,
                    false,
                    glam::Vec3::new(207.0, 0.0, 37.0),
                    glam::Vec3::new(1200.0, 0.0, 300.0),
                ),
            ]),
            &FrameEventsState::default(),
            &LivePlayState::active_play(),
        )
        .unwrap();

    // Non-live frame 12 flushes confirmation AFTER goal frame 11.
    calculator
        .update(
            &frame_dt(12, 10.105, 0.035),
            &players(vec![
                player(
                    1,
                    true,
                    glam::Vec3::new(120.0, 0.0, 17.0),
                    glam::Vec3::new(900.0, 0.0, 0.0),
                ),
                player(
                    2,
                    false,
                    glam::Vec3::new(249.0, 0.0, 46.0),
                    glam::Vec3::new(1200.0, 0.0, 280.0),
                ),
            ]),
            &FrameEventsState::default(),
            &LivePlayState::default(),
        )
        .unwrap();

    assert_eq!(calculator.events().len(), 1);
    let event = &calculator.events()[0];
    assert_eq!(event.initiator, p1);
    assert_eq!(event.victim, p2);
    assert_eq!(event.frame, 10);
    assert!(event.time <= 10.035 + 1e-4);
    assert_eq!(event.resolved_frame, 12);
    assert!((event.resolved_time - 10.105).abs() < 1e-4);

    let goal = GoalContextEvent {
        time: 10.070,
        frame: 11,
        scoring_team_is_team_0: true,
        scorer: Some(p1.clone()),
        scoring_team_most_back_player: None,
        defending_team_most_back_player: None,
        ball_position: None,
        ball_speed_at_goal: None,
        ball_air_time_before_goal: None,
        pressure_duration_before_goal: None,
        time_after_kickoff: None,
        goal_buildup: GoalBuildupKind::Other,
        scorer_last_touch: Some(GoalTouchContext {
            touch_id: None,
            time: 10.052,
            frame: 10,
            player: p1,
            is_team_0: true,
            ball_position: None,
            ball_speed_after_touch: None,
            player_position: None,
            players: Vec::new(),
        }),
        players: Vec::new(),
        tags: Vec::new(),
    };
    assert!(
        crate::stats::calculators::goal_tags::bump_event_matches_goal(
            &ArenaGeometry::STANDARD_SOCCAR,
            event,
            &goal
        ),
        "pre-goal bump confirmed after goal must still match goal tagging"
    );
}

#[test]
fn bump_detector_is_deterministic_under_permuted_player_order_in_symmetric_3_car_crash() {
    let run = |order: [usize; 3]| -> Vec<BumpEvent> {
        let mut calculator = BumpCalculator::new();
        let make_frame_players = |positions: [glam::Vec3; 3], velocities: [glam::Vec3; 3]| {
            let base = [
                player(10, true, positions[0], velocities[0]),
                player(20, false, positions[1], velocities[1]),
                player(30, true, positions[2], velocities[2]),
            ];
            players(order.into_iter().map(|i| base[i].clone()).collect())
        };

        // Perfectly symmetric head-on crash between car 10 and car 20 (with car 30
        // nearby as a third car) so tie-breaking and batch ordering are exercised.
        let mut rot_20 = rigid_body(glam::Vec3::ZERO, glam::Vec3::ZERO);
        rot_20.rotation = glam_to_quat(&glam::Quat::from_rotation_z(std::f32::consts::PI));
        let timeline = [
            (
                [
                    glam::Vec3::new(-90.0, 0.0, 17.0),
                    glam::Vec3::new(90.0, 0.0, 17.0),
                    glam::Vec3::new(0.0, 115.0, 17.0),
                ],
                [
                    glam::Vec3::new(1200.0, 0.0, 0.0),
                    glam::Vec3::new(-1200.0, 0.0, 0.0),
                    glam::Vec3::new(0.0, -50.0, 0.0),
                ],
            ),
            (
                [
                    glam::Vec3::new(-60.0, 0.0, 17.0),
                    glam::Vec3::new(60.0, 0.0, 17.0),
                    glam::Vec3::new(0.0, 113.0, 17.0),
                ],
                [
                    glam::Vec3::new(-400.0, 0.0, 0.0),
                    glam::Vec3::new(400.0, 0.0, 0.0),
                    glam::Vec3::new(0.0, -50.0, 0.0),
                ],
            ),
            (
                [
                    glam::Vec3::new(-74.0, 0.0, 17.0),
                    glam::Vec3::new(74.0, 0.0, 17.0),
                    glam::Vec3::new(0.0, 111.0, 17.0),
                ],
                [
                    glam::Vec3::new(-400.0, 0.0, 0.0),
                    glam::Vec3::new(400.0, 0.0, 0.0),
                    glam::Vec3::new(0.0, -50.0, 0.0),
                ],
            ),
            (
                [
                    glam::Vec3::new(-88.0, 0.0, 17.0),
                    glam::Vec3::new(88.0, 0.0, 17.0),
                    glam::Vec3::new(0.0, 109.0, 17.0),
                ],
                [
                    glam::Vec3::new(-400.0, 0.0, 0.0),
                    glam::Vec3::new(400.0, 0.0, 0.0),
                    glam::Vec3::new(0.0, -50.0, 0.0),
                ],
            ),
            (
                [
                    glam::Vec3::new(-102.0, 0.0, 17.0),
                    glam::Vec3::new(102.0, 0.0, 17.0),
                    glam::Vec3::new(0.0, 107.0, 17.0),
                ],
                [
                    glam::Vec3::new(-400.0, 0.0, 0.0),
                    glam::Vec3::new(400.0, 0.0, 0.0),
                    glam::Vec3::new(0.0, -50.0, 0.0),
                ],
            ),
        ];

        for (idx, (pos, vel)) in timeline.into_iter().enumerate() {
            let mut p = make_frame_players(pos, vel);
            for sample in &mut p.players {
                if sample.player_id == boxcars::RemoteId::Steam(20)
                    && let Some(rb) = sample.rigid_body.as_mut()
                {
                    rb.rotation = rot_20.rotation;
                }
            }
            calculator
                .update(
                    &frame_dt(idx, idx as f32 * 0.035, 0.035),
                    &p,
                    &FrameEventsState::default(),
                    &LivePlayState::active_play(),
                )
                .unwrap();
        }
        calculator.finish();
        calculator.events().to_vec()
    };

    let baseline = run([0, 1, 2]);
    assert_eq!(baseline.len(), 1);
    // Symmetric zero-margin crash must not claim near-1.0 directional confidence.
    assert!(
        baseline[0].confidence < 0.7,
        "zero-margin symmetric crash confidence should be bounded: {}",
        baseline[0].confidence
    );
    for perm in [[0, 2, 1], [1, 0, 2], [1, 2, 0], [2, 0, 1], [2, 1, 0]] {
        assert_eq!(
            run(perm),
            baseline,
            "output varied for permutation {perm:?}"
        );
    }
}

#[test]
fn bump_detector_does_not_merge_unrelated_staggered_kicks_into_mutual_bump() {
    let mut calculator = BumpCalculator::new();

    // Frame 1: Car 1 decelerates briefly while Car 2 is untouched.
    // Frame 2: Car 1 recovers its original velocity, while Car 2 separately
    // accelerates away (e.g., boost/dodge after separating). Because no single
    // synchronized interval shows both cars reacting together, must emit 0 bumps.
    let timeline = [
        (
            glam::Vec3::new(0.0, 0.0, 17.0),
            glam::Vec3::new(600.0, 0.0, 0.0),
            glam::Vec3::new(150.0, 0.0, 17.0),
            glam::Vec3::new(200.0, 0.0, 0.0),
        ),
        (
            glam::Vec3::new(15.0, 0.0, 17.0),
            glam::Vec3::new(350.0, 0.0, 0.0),
            glam::Vec3::new(157.0, 0.0, 17.0),
            glam::Vec3::new(200.0, 0.0, 0.0),
        ),
        (
            glam::Vec3::new(36.0, 0.0, 17.0),
            glam::Vec3::new(600.0, 0.0, 0.0),
            glam::Vec3::new(175.0, 0.0, 17.0),
            glam::Vec3::new(450.0, 0.0, 0.0),
        ),
        (
            glam::Vec3::new(57.0, 0.0, 17.0),
            glam::Vec3::new(600.0, 0.0, 0.0),
            glam::Vec3::new(191.0, 0.0, 17.0),
            glam::Vec3::new(450.0, 0.0, 0.0),
        ),
        (
            glam::Vec3::new(78.0, 0.0, 17.0),
            glam::Vec3::new(600.0, 0.0, 0.0),
            glam::Vec3::new(207.0, 0.0, 17.0),
            glam::Vec3::new(450.0, 0.0, 0.0),
        ),
    ];

    for (idx, (p1, v1, p2, v2)) in timeline.into_iter().enumerate() {
        calculator
            .update(
                &frame_dt(idx, idx as f32 * 0.035, 0.035),
                &players(vec![player(1, true, p1, v1), player(2, false, p2, v2)]),
                &FrameEventsState::default(),
                &LivePlayState::active_play(),
            )
            .unwrap();
    }
    calculator.finish();

    assert!(
        calculator.events().is_empty(),
        "unrelated staggered velocity changes must not merge into a mutual bump: {:?}",
        calculator.events()
    );
}

#[test]
fn bump_detector_preserves_real_bump_150_uu_from_wall() {
    let mut calculator = BumpCalculator::new();
    let p1 = boxcars::RemoteId::Steam(1);
    let p2 = boxcars::RemoteId::Steam(2);

    // Car 2 is 150 uu from the right side wall (x = 3946 vs wall at 4096) moving
    // toward the wall at +900 uu/s. Car 1 rams Car 2 inward (-X) before Car 2
    // reaches the wall. Surface-contact-gated wall compensation must NOT subtract
    // this mid-field collision impulse.
    let timeline = [
        (
            glam::Vec3::new(4050.0, 0.0, 17.0),
            glam::Vec3::new(-900.0, 0.0, 0.0),
            glam::Vec3::new(3946.0, 0.0, 17.0),
            glam::Vec3::new(900.0, 0.0, 0.0),
        ),
        (
            glam::Vec3::new(4020.0, 0.0, 17.0),
            glam::Vec3::new(-450.0, 0.0, 0.0),
            glam::Vec3::new(3935.0, 0.0, 26.0),
            glam::Vec3::new(-300.0, 0.0, 260.0),
        ),
        (
            glam::Vec3::new(4004.0, 0.0, 17.0),
            glam::Vec3::new(-450.0, 0.0, 0.0),
            glam::Vec3::new(3924.0, 0.0, 35.0),
            glam::Vec3::new(-300.0, 0.0, 237.0),
        ),
        (
            glam::Vec3::new(3988.0, 0.0, 17.0),
            glam::Vec3::new(-450.0, 0.0, 0.0),
            glam::Vec3::new(3913.0, 0.0, 42.0),
            glam::Vec3::new(-300.0, 0.0, 214.0),
        ),
        (
            glam::Vec3::new(3972.0, 0.0, 17.0),
            glam::Vec3::new(-450.0, 0.0, 0.0),
            glam::Vec3::new(3902.0, 0.0, 48.0),
            glam::Vec3::new(-300.0, 0.0, 191.0),
        ),
    ];

    for (idx, (pos1, vel1, pos2, vel2)) in timeline.into_iter().enumerate() {
        let mut s1 = player(1, true, pos1, vel1);
        if let Some(rb) = s1.rigid_body.as_mut() {
            rb.rotation = glam_to_quat(&glam::Quat::from_rotation_z(std::f32::consts::PI));
        }
        calculator
            .update(
                &frame_dt(idx, idx as f32 * 0.035, 0.035),
                &players(vec![s1, player(2, false, pos2, vel2)]),
                &FrameEventsState::default(),
                &LivePlayState::active_play(),
            )
            .unwrap();
    }
    calculator.finish();

    assert_eq!(calculator.events().len(), 1);
    assert_eq!(calculator.events()[0].initiator, p1);
    assert_eq!(calculator.events()[0].victim, p2);
}

type RecordedCar = (u64, [f32; 3], [f32; 4], [f32; 3], [f32; 3]);

// Live capture soak-1 at 120 Hz: car 3 (orange, ~1950 uu/s along the contact
// normal) and car 2 (blue, ~1360 uu/s) drive into each other. The collision
// qualified in one direction on frame 11324 and in the other on 11325.
#[allow(clippy::excessive_precision)]
const LIVE_HEAD_ON_COLLISION: &[(usize, f32, [RecordedCar; 2])] = &[
    (
        11320,
        96.787050,
        [
            (
                2,
                [3859.449, 3064.690, 44.077],
                [-0.068, -0.018, 0.907, 0.415],
                [-618.652, 1268.454, -29.948],
                [-54.400, 35.541, 211.828],
            ),
            (
                3,
                [3786.632, 3312.367, 84.311],
                [0.273, -0.133, -0.467, 0.830],
                [773.962, -1845.498, 193.852],
                [304.837, -457.455, -17.300],
            ),
        ],
    ),
    (
        11321,
        96.795380,
        [
            (
                2,
                [3854.276, 3075.260, 43.882],
                [-0.067, -0.016, 0.911, 0.407],
                [-620.323, 1268.740, -23.328],
                [-52.929, 34.248, 208.542],
            ),
            (
                3,
                [3793.082, 3296.989, 85.879],
                [0.300, -0.146, -0.463, 0.821],
                [773.662, -1845.018, 188.452],
                [303.786, -458.222, -15.438],
            ),
        ],
    ),
    (
        11322,
        96.803710,
        [
            (
                2,
                [3849.093, 3085.834, 43.740],
                [-0.067, -0.014, 0.914, 0.400],
                [-621.964, 1269.046, -16.705],
                [-51.491, 33.016, 205.307],
            ),
            (
                3,
                [3799.530, 3281.618, 87.404],
                [0.325, -0.160, -0.458, 0.812],
                [773.362, -1844.538, 183.051],
                [302.949, -458.820, -14.149],
            ),
        ],
    ),
    (
        11323,
        96.812040,
        [
            (
                2,
                [3843.897, 3096.414, 43.655],
                [-0.066, -0.012, 0.918, 0.392],
                [-623.575, 1269.375, -10.074],
                [-50.090, 31.844, 202.119],
            ),
            (
                3,
                [3805.970, 3266.250, 88.882],
                [0.351, -0.173, -0.453, 0.801],
                [773.062, -1844.061, 177.651],
                [302.287, -459.284, -13.261],
            ),
        ],
    ),
    (
        11324,
        96.820370,
        [
            (
                2,
                [3838.382, 3106.563, 43.065],
                [-0.070, -0.005, 0.922, 0.380],
                [-642.773, 1241.124, -37.855],
                [-156.717, -3.912, 246.590],
            ),
            (
                3,
                [3812.712, 3251.321, 90.875],
                [0.373, -0.188, -0.443, 0.794],
                [606.135, -1440.529, 205.063],
                [212.083, -474.099, 53.648],
            ),
        ],
    ),
    (
        11325,
        96.828700,
        [
            (
                2,
                [3834.061, 3111.744, 41.709],
                [-0.083, 0.013, 0.929, 0.361],
                [11.335, -488.853, 44.624],
                [-406.473, -86.080, 354.983],
            ),
            (
                3,
                [3818.447, 3240.352, 94.020],
                [0.387, -0.207, -0.422, 0.793],
                [213.758, -491.651, 276.864],
                [27.746, -511.093, 195.687],
            ),
        ],
    ),
    (
        11326,
        96.837040,
        [
            (
                2,
                [3834.174, 3107.598, 41.659],
                [-0.092, 0.027, 0.933, 0.346],
                [9.575, -487.839, 51.189],
                [-395.110, -85.665, 350.096],
            ),
            (
                3,
                [3820.198, 3236.340, 96.757],
                [0.404, -0.224, -0.406, 0.789],
                [213.446, -491.184, 271.441],
                [111.169, -515.702, 151.630],
            ),
        ],
    ),
    (
        11327,
        96.845370,
        [
            (
                2,
                [3834.181, 3103.454, 41.972],
                [-0.101, 0.039, 0.937, 0.331],
                [8.169, -482.790, 57.406],
                [-382.541, -85.746, 337.578],
            ),
            (
                3,
                [3822.038, 3232.369, 98.908],
                [0.424, -0.239, -0.391, 0.781],
                [213.125, -490.724, 238.056],
                [172.386, -507.701, 119.894],
            ),
        ],
    ),
];

fn recorded_player(
    (id, location, rotation, velocity, angular_velocity): RecordedCar,
) -> PlayerSample {
    let vec = |[x, y, z]: [f32; 3]| boxcars::Vector3f { x, y, z };
    let [x, y, z, w] = rotation;
    PlayerSample {
        rigid_body: Some(boxcars::RigidBody {
            sleeping: false,
            location: vec(location),
            rotation: boxcars::Quaternion { x, y, z, w },
            linear_velocity: Some(vec(velocity)),
            angular_velocity: Some(vec(angular_velocity)),
        }),
        ..player(id, id == 2, glam::Vec3::ZERO, glam::Vec3::ZERO)
    }
}

// Live capture final-1 at 120 Hz: car 4 drives into car 3 at about 2280 uu/s
// while car 3 drifts away from it, so car 4 decelerates and car 3 barely moves.
#[allow(clippy::excessive_precision)]
const LIVE_REAR_END_COLLISION: &[(usize, f32, [RecordedCar; 2])] = &[
    (
        3842,
        33.209180,
        [
            (
                3,
                [-34.592, 153.392, 80.801],
                [0.363, 0.096, -0.518, 0.769],
                [482.126, -2234.709, 190.091],
                [518.506, -183.387, -3.720],
            ),
            (
                4,
                [-19.475, 429.519, 57.353],
                [0.019, 0.024, -0.699, 0.714],
                [116.591, -2284.691, 229.477],
                [348.674, 58.574, 10.457],
            ),
        ],
    ),
    (
        3843,
        33.217510,
        [
            (
                3,
                [-31.831, 148.165, 80.986],
                [0.384, 0.169, -0.455, 0.786],
                [347.318, -1057.754, 174.931],
                [295.712, 88.405, 421.897],
            ),
            (
                4,
                [-18.505, 410.477, 59.217],
                [0.032, 0.042, -0.698, 0.714],
                [116.591, -2284.711, 224.056],
                [524.720, 87.754, 10.691],
            ),
        ],
    ),
    (
        3844,
        33.225850,
        [
            (
                3,
                [-29.127, 141.122, 81.957],
                [0.397, 0.193, -0.434, 0.786],
                [325.649, -939.609, 168.055],
                [410.911, 69.433, 354.567],
            ),
            (
                4,
                [-17.535, 391.436, 61.041],
                [0.049, 0.065, -0.697, 0.713],
                [116.582, -2284.529, 218.654],
                [542.264, 90.292, 8.503],
            ),
        ],
    ),
    (
        3845,
        33.234180,
        [
            (
                3,
                [-26.390, 134.485, 83.337],
                [0.408, 0.219, -0.406, 0.788],
                [327.996, -821.905, 184.678],
                [345.999, 56.652, 422.368],
            ),
            (
                4,
                [-16.565, 372.395, 62.815],
                [0.067, 0.090, -0.694, 0.711],
                [116.572, -2284.319, 213.262],
                [542.517, 90.136, 6.612],
            ),
        ],
    ),
    (
        3846,
        33.242510,
        [
            (
                3,
                [-23.293, 129.064, 85.249],
                [0.404, 0.245, -0.368, 0.801],
                [372.317, -669.687, 243.470],
                [114.314, 37.616, 531.209],
            ),
            (
                4,
                [-15.595, 353.363, 64.549],
                [0.085, 0.114, -0.691, 0.708],
                [116.562, -2284.109, 207.890],
                [542.539, 90.085, 5.192],
            ),
        ],
    ),
    (
        3847,
        33.250840,
        [
            (
                3,
                [-20.592, 125.123, 86.278],
                [0.412, 0.267, -0.343, 0.801],
                [327.635, -504.877, 144.788],
                [327.781, 76.032, 427.329],
            ),
            (
                4,
                [-14.625, 334.330, 66.233],
                [0.102, 0.138, -0.688, 0.705],
                [116.552, -2283.698, 202.593],
                [542.550, 90.108, 4.131],
            ),
        ],
    ),
    (
        3848,
        33.263340,
        [
            (
                3,
                [-16.669, 119.836, 87.131],
                [0.426, 0.294, -0.315, 0.795],
                [315.711, -424.533, 78.259],
                [377.237, 88.538, 374.396],
            ),
            (
                4,
                [-13.169, 305.786, 68.681],
                [0.128, 0.174, -0.682, 0.699],
                [116.537, -2282.920, 194.754],
                [542.537, 90.228, 3.036],
            ),
        ],
    ),
    (
        3849,
        33.271670,
        [
            (
                3,
                [-14.257, 117.587, 87.793],
                [0.425, 0.310, -0.296, 0.797],
                [293.041, -287.757, 89.189],
                [189.143, 84.892, 495.609],
            ),
            (
                4,
                [-12.199, 286.765, 70.260],
                [0.146, 0.197, -0.677, 0.694],
                [116.527, -2282.414, 189.566],
                [542.523, 90.322, 2.528],
            ),
        ],
    ),
    (
        3850,
        33.280000,
        [
            (
                3,
                [-12.025, 116.320, 88.426],
                [0.417, 0.324, -0.276, 0.803],
                [273.443, -172.197, 86.030],
                [31.814, 77.108, 542.130],
            ),
            (
                4,
                [-11.229, 267.748, 71.794],
                [0.163, 0.221, -0.671, 0.689],
                [116.517, -2281.923, 184.408],
                [542.507, 90.418, 2.153],
            ),
        ],
    ),
    (
        3851,
        33.288330,
        [
            (
                3,
                [-9.811, 115.658, 88.673],
                [0.409, 0.341, -0.257, 0.807],
                [271.422, -95.524, 38.105],
                [71.887, 125.274, 519.593],
            ),
            (
                4,
                [-10.259, 248.737, 73.287],
                [0.180, 0.244, -0.665, 0.682],
                [116.511, -2281.447, 179.280],
                [542.497, 90.504, 1.880],
            ),
        ],
    ),
    (
        3852,
        33.296660,
        [
            (
                3,
                [-7.544, 115.163, 88.930],
                [0.403, 0.357, -0.240, 0.808],
                [272.719, -60.647, 31.945],
                [105.859, 164.321, 503.033],
            ),
            (
                4,
                [-9.289, 229.726, 74.741],
                [0.197, 0.267, -0.658, 0.676],
                [116.511, -2280.985, 174.178],
                [542.483, 90.580, 1.685],
            ),
        ],
    ),
    (
        3853,
        33.304990,
        [
            (
                3,
                [-5.258, 115.069, 89.204],
                [0.394, 0.374, -0.224, 0.809],
                [274.402, -11.284, 32.906],
                [68.341, 204.754, 495.784],
            ),
            (
                4,
                [-8.319, 210.719, 76.150],
                [0.213, 0.290, -0.651, 0.668],
                [116.499, -2280.469, 169.013],
                [542.413, 90.972, 1.827],
            ),
        ],
    ),
    (
        3854,
        33.313320,
        [
            (
                3,
                [-2.978, 114.969, 89.364],
                [0.393, 0.393, -0.209, 0.804],
                [273.747, -11.745, 19.145],
                [229.162, 259.381, 419.452],
            ),
            (
                4,
                [-7.349, 191.718, 77.514],
                [0.230, 0.313, -0.643, 0.660],
                [116.369, -2279.950, 163.851],
                [542.356, 91.330, 1.636],
            ),
        ],
    ),
    (
        3855,
        33.321660,
        [
            (
                3,
                [-0.338, 114.166, 89.725],
                [0.391, 0.400, -0.203, 0.804],
                [312.841, -89.545, 40.515],
                [35.278, 70.300, 177.084],
            ),
            (
                4,
                [-6.743, 173.407, 78.581],
                [0.245, 0.354, -0.628, 0.649],
                [76.776, -2203.740, 131.300],
                [509.453, 162.128, 57.926],
            ),
        ],
    ),
    (
        3856,
        33.329990,
        [
            (
                3,
                [2.758, 112.424, 90.378],
                [0.385, 0.390, -0.208, 0.810],
                [365.931, -199.341, 73.872],
                [-275.351, -191.945, -101.186],
            ),
            (
                4,
                [-6.698, 156.345, 79.042],
                [0.256, 0.414, -0.603, 0.632],
                [11.313, -2056.842, 59.974],
                [472.019, 248.114, 132.845],
            ),
        ],
    ),
    (
        3857,
        33.338320,
        [
            (
                3,
                [5.758, 110.760, 90.966],
                [0.384, 0.383, -0.213, 0.813],
                [360.142, -199.821, 70.363],
                [-99.372, -105.293, -141.193],
            ),
            (
                4,
                [-7.090, 141.442, 79.237],
                [0.266, 0.440, -0.584, 0.628],
                [-47.092, -1788.081, 23.776],
                [344.834, -9.145, 162.578],
            ),
        ],
    ),
    (
        3858,
        33.346650,
        [
            (
                3,
                [8.976, 108.531, 91.788],
                [0.389, 0.375, -0.220, 0.812],
                [370.248, -239.186, 83.657],
                [-16.868, -100.996, -245.165],
            ),
            (
                4,
                [-8.759, 131.368, 78.997],
                [0.278, 0.438, -0.568, 0.639],
                [-184.380, -1236.889, -14.012],
                [201.182, -377.423, 214.017],
            ),
        ],
    ),
    (
        3859,
        33.354980,
        [
            (
                3,
                [12.455, 105.594, 92.910],
                [0.395, 0.363, -0.230, 0.812],
                [385.546, -294.996, 104.394],
                [-46.648, -165.678, -360.052],
            ),
            (
                4,
                [-11.625, 125.184, 77.898],
                [0.295, 0.434, -0.549, 0.650],
                [-312.221, -799.363, -101.781],
                [270.928, -444.697, 167.629],
            ),
        ],
    ),
    (
        3860,
        33.363310,
        [
            (
                3,
                [15.710, 102.885, 93.876],
                [0.400, 0.350, -0.241, 0.812],
                [376.400, -297.194, 101.098],
                [-45.031, -167.049, -360.463],
            ),
            (
                4,
                [-14.739, 120.205, 76.630],
                [0.311, 0.429, -0.534, 0.659],
                [-359.539, -625.102, -137.422],
                [262.194, -466.026, 126.361],
            ),
        ],
    ),
    (
        3861,
        33.371640,
        [
            (
                3,
                [18.789, 100.356, 94.711],
                [0.406, 0.338, -0.251, 0.811],
                [367.391, -299.250, 97.761],
                [-43.621, -168.291, -360.637],
            ),
            (
                4,
                [-17.992, 115.947, 75.448],
                [0.326, 0.425, -0.518, 0.667],
                [-388.166, -515.265, -139.162],
                [274.945, -439.667, 173.260],
            ),
        ],
    ),
    (
        3862,
        33.379980,
        [
            (
                3,
                [21.786, 97.851, 95.495],
                [0.411, 0.326, -0.261, 0.811],
                [359.457, -300.842, 93.907],
                [-40.138, -171.290, -359.564],
            ),
            (
                4,
                [-21.325, 112.492, 75.260],
                [0.332, 0.426, -0.504, 0.673],
                [-399.824, -414.241, -23.020],
                [210.382, -241.905, 240.593],
            ),
        ],
    ),
    (
        3863,
        33.392480,
        [
            (
                3,
                [26.208, 94.076, 96.598],
                [0.419, 0.307, -0.275, 0.809],
                [352.751, -302.155, 86.898],
                [-36.216, -174.717, -357.828],
            ),
            (
                4,
                [-26.379, 108.536, 76.489],
                [0.331, 0.440, -0.487, 0.678],
                [-406.962, -305.018, 77.775],
                [217.393, 48.718, 303.436],
            ),
        ],
    ),
    (
        3864,
        33.400810,
        [
            (
                3,
                [29.121, 91.556, 97.282],
                [0.425, 0.295, -0.284, 0.808],
                [349.674, -302.925, 82.120],
                [-36.248, -174.685, -357.134],
            ),
            (
                4,
                [-29.742, 106.226, 77.079],
                [0.328, 0.454, -0.473, 0.680],
                [-404.002, -277.317, 70.927],
                [275.505, 136.951, 398.953],
            ),
        ],
    ),
    (
        3865,
        33.409140,
        [
            (
                3,
                [32.013, 89.026, 97.925],
                [0.430, 0.282, -0.294, 0.806],
                [346.723, -303.704, 77.322],
                [-36.388, -174.407, -355.855],
            ),
            (
                4,
                [-33.057, 104.018, 77.651],
                [0.324, 0.474, -0.455, 0.680],
                [-398.119, -264.523, 68.763],
                [297.729, 192.594, 416.362],
            ),
        ],
    ),
    (
        3866,
        33.417470,
        [
            (
                3,
                [34.875, 86.487, 98.529],
                [0.435, 0.269, -0.303, 0.804],
                [343.956, -304.503, 72.503],
                [-36.648, -173.860, -353.967],
            ),
            (
                4,
                [-36.340, 101.827, 78.276],
                [0.322, 0.496, -0.437, 0.677],
                [-394.226, -263.148, 74.634],
                [342.601, 219.722, 369.333],
            ),
        ],
    ),
    (
        3867,
        33.425800,
        [
            (
                3,
                [37.717, 83.947, 99.092],
                [0.440, 0.257, -0.312, 0.802],
                [341.425, -305.303, 67.655],
                [-37.019, -173.061, -351.579],
            ),
            (
                4,
                [-39.601, 99.637, 78.915],
                [0.322, 0.518, -0.420, 0.672],
                [-391.725, -263.084, 77.094],
                [380.653, 238.293, 316.957],
            ),
        ],
    ),
    (
        3868,
        33.434140,
        [
            (
                3,
                [40.539, 81.398, 99.616],
                [0.444, 0.244, -0.321, 0.800],
                [339.162, -306.084, 62.769],
                [-37.472, -172.067, -348.828],
            ),
            (
                4,
                [-42.825, 97.429, 79.656],
                [0.326, 0.539, -0.404, 0.664],
                [-386.966, -265.084, 88.649],
                [442.110, 213.838, 245.998],
            ),
        ],
    ),
    (
        3869,
        33.442470,
        [
            (
                3,
                [43.350, 78.838, 100.099],
                [0.449, 0.231, -0.329, 0.798],
                [337.178, -306.828, 57.823],
                [-37.968, -170.957, -345.902],
            ),
            (
                4,
                [-46.045, 95.219, 80.360],
                [0.331, 0.560, -0.387, 0.654],
                [-386.605, -265.143, 84.205],
                [458.701, 226.110, 201.969],
            ),
        ],
    ),
    (
        3870,
        33.450800,
        [
            (
                3,
                [46.142, 76.278, 100.543],
                [0.453, 0.219, -0.338, 0.796],
                [335.511, -307.504, 52.818],
                [-38.477, -169.782, -342.980],
            ),
            (
                4,
                [-49.265, 93.009, 81.015],
                [0.337, 0.581, -0.371, 0.641],
                [-386.693, -264.976, 78.194],
                [464.973, 239.161, 170.315],
            ),
        ],
    ),
    (
        3871,
        33.459130,
        [
            (
                3,
                [48.932, 73.718, 100.937],
                [0.457, 0.206, -0.346, 0.793],
                [335.371, -307.561, 47.433],
                [-38.521, -169.681, -342.731],
            ),
            (
                4,
                [-52.486, 90.798, 81.619],
                [0.344, 0.602, -0.355, 0.627],
                [-386.674, -264.998, 72.220],
                [467.766, 249.627, 146.011],
            ),
        ],
    ),
    (
        3872,
        33.467460,
        [
            (
                3,
                [51.722, 71.158, 101.290],
                [0.461, 0.194, -0.354, 0.790],
                [335.023, -307.369, 42.342],
                [-40.195, -164.448, -332.897],
            ),
            (
                4,
                [-55.706, 88.588, 82.173],
                [0.350, 0.622, -0.340, 0.612],
                [-386.653, -265.010, 66.240],
                [468.447, 258.012, 128.265],
            ),
        ],
    ),
    (
        3873,
        33.475790,
        [
            (
                3,
                [54.513, 68.598, 101.604],
                [0.465, 0.182, -0.362, 0.787],
                [334.643, -307.150, 37.273],
                [-41.879, -158.838, -322.512],
            ),
            (
                4,
                [-58.770, 86.332, 83.226],
                [0.349, 0.640, -0.327, 0.602],
                [-367.777, -271.205, 126.480],
                [376.810, 290.366, 270.896],
            ),
        ],
    ),
    (
        3874,
        33.484120,
        [
            (
                3,
                [57.303, 66.038, 101.868],
                [0.468, 0.170, -0.370, 0.785],
                [334.263, -306.921, 32.193],
                [-43.403, -153.347, -312.518],
            ),
            (
                4,
                [-61.821, 84.072, 84.281],
                [-0.348, -0.660, 0.311, -0.588],
                [-366.039, -271.744, 126.659],
                [396.050, 298.471, 237.208],
            ),
        ],
    ),
    (
        3875,
        33.492450,
        [
            (
                3,
                [60.084, 63.477, 102.091],
                [0.471, 0.158, -0.377, 0.782],
                [333.883, -306.681, 27.112],
                [-44.766, -147.985, -302.895],
            ),
            (
                4,
                [-64.871, 81.812, 85.285],
                [-0.349, -0.680, 0.295, -0.573],
                [-366.068, -271.686, 120.688],
                [415.276, 302.492, 195.917],
            ),
        ],
    ),
    (
        3876,
        33.500790,
        [
            (
                3,
                [62.864, 60.926, 102.275],
                [0.473, 0.147, -0.384, 0.779],
                [333.512, -306.432, 22.023],
                [-45.988, -142.745, -293.625],
            ),
            (
                4,
                [-67.921, 79.552, 86.239],
                [-0.351, -0.700, 0.280, -0.556],
                [-366.117, -271.608, 114.718],
                [426.631, 305.603, 164.342],
            ),
        ],
    ),
    (
        3877,
        33.509120,
        [
            (
                3,
                [65.644, 58.376, 102.418],
                [0.476, 0.136, -0.391, 0.776],
                [333.142, -306.173, 16.933],
                [-47.070, -137.634, -284.687],
            ),
            (
                4,
                [-70.971, 77.292, 87.144],
                [0.354, 0.718, -0.265, 0.537],
                [-366.185, -271.500, 108.757],
                [433.197, 308.240, 140.618],
            ),
        ],
    ),
];

fn run_recorded_collision(samples: &[(usize, f32, [RecordedCar; 2])]) -> Vec<BumpEvent> {
    let mut calculator = BumpCalculator::new();
    let mut previous_time = None;
    for &(frame_number, time, cars) in samples {
        calculator
            .update(
                &FrameInfo {
                    frame_number,
                    time,
                    dt: previous_time.map_or(0.0, |previous| time - previous),
                    seconds_remaining: None,
                },
                &players(cars.into_iter().map(recorded_player).collect()),
                &FrameEventsState::default(),
                &LivePlayState::active_play(),
            )
            .unwrap();
        previous_time = Some(time);
    }
    calculator.finish();
    calculator.events().to_vec()
}

#[test]
fn live_collision_counts_once_when_it_qualifies_in_both_directions() {
    let events = run_recorded_collision(LIVE_HEAD_ON_COLLISION);
    assert_eq!(events.len(), 1, "{events:?}");
}

#[test]
fn bump_initiator_is_the_car_driving_into_the_other() {
    for (samples, initiator, victim) in [
        (LIVE_HEAD_ON_COLLISION, 3, 2),
        (LIVE_REAR_END_COLLISION, 4, 3),
    ] {
        let events = run_recorded_collision(samples);
        assert_eq!(events.len(), 1, "{events:?}");
        assert_eq!(events[0].initiator, boxcars::RemoteId::Steam(initiator));
        assert_eq!(events[0].victim, boxcars::RemoteId::Steam(victim));
    }
}

#[test]
fn bump_detector_detects_oblique_corner_clip_along_converging_approach_axis() {
    let mut calculator = BumpCalculator::new();
    let p1 = boxcars::RemoteId::Steam(1);
    let p2 = boxcars::RemoteId::Steam(2);

    // Two cars converge head-on along Y while offset laterally in X, clipping
    // corners at tight gap (`<= 10 uu`). The OBB closest-point normal is nearly
    // lateral (+X), while the mutual impulse arrests their +Y/-Y approach.
    let timeline = [
        (
            glam::Vec3::new(-2558.0, -1147.0, 51.0),
            glam::Vec3::new(743.0, 1624.0, -224.0),
            glam::Vec3::new(-2416.0, -1069.0, 17.0),
            glam::Vec3::new(230.0, -1106.0, 0.0),
        ),
        (
            glam::Vec3::new(-2531.0, -1090.0, 42.0),
            glam::Vec3::new(743.0, 1624.0, -224.0),
            glam::Vec3::new(-2395.0, -1085.0, 20.0),
            glam::Vec3::new(230.0, -1106.0, 0.0),
        ),
        (
            glam::Vec3::new(-2495.0, -1013.0, 31.0),
            glam::Vec3::new(819.0, 1560.0, -231.0),
            glam::Vec3::new(-2367.0, -1107.0, 24.0),
            glam::Vec3::new(677.0, -131.0, 123.0),
        ),
        (
            glam::Vec3::new(-2381.0, -921.0, 18.0),
            glam::Vec3::new(1543.0, 1193.0, -100.0),
            glam::Vec3::new(-2323.0, -1127.0, 30.0),
            glam::Vec3::new(542.0, -356.0, 49.0),
        ),
        (
            glam::Vec3::new(-2355.0, -902.0, 17.0),
            glam::Vec3::new(1561.0, 1169.0, -55.0),
            glam::Vec3::new(-2314.0, -1134.0, 31.0),
            glam::Vec3::new(528.0, -390.0, 33.0),
        ),
    ];

    for (idx, (pos1, vel1, pos2, vel2)) in timeline.into_iter().enumerate() {
        let mut s1 = player(1, true, pos1, vel1);
        let mut s2 = player(2, false, pos2, vel2);
        if let Some(rb) = s1.rigid_body.as_mut() {
            rb.rotation = glam_to_quat(&glam::Quat::from_rotation_z(1.14));
        }
        if let Some(rb) = s2.rigid_body.as_mut() {
            rb.rotation = glam_to_quat(&glam::Quat::from_rotation_z(-1.37));
        }
        calculator
            .update(
                &frame_dt(idx, idx as f32 * 0.049, 0.049),
                &players(vec![s1, s2]),
                &FrameEventsState::default(),
                &LivePlayState::active_play(),
            )
            .unwrap();
    }
    calculator.finish();

    assert_eq!(calculator.events().len(), 1, "{:?}", calculator.events());
    assert_eq!(calculator.events()[0].initiator, p1);
    assert_eq!(calculator.events()[0].victim, p2);
}

#[test]
fn bump_detector_rejects_loose_gap_overhead_ball_hit_despite_converging_approach() {
    let mut calculator = BumpCalculator::new();

    // Car 2 flies 100+ uu above Car 1 (`gap > 15 uu`) and decelerates from
    // hitting the ball while Car 1 turns underneath. Loose-gap contacts must not
    // use the converging approach axis to turn an overhead ball hit into a bump.
    let timeline = [
        (
            glam::Vec3::new(-3531.0, 4344.0, 53.0),
            glam::Vec3::new(1754.0, 1251.0, -221.0),
            glam::Vec3::new(-3296.0, 4521.0, 142.0),
            glam::Vec3::new(-1420.0, -682.0, 273.0),
            glam::Vec3::new(-3240.0, 4660.0, 160.0),
        ),
        (
            glam::Vec3::new(-3420.0, 4408.0, 39.0),
            glam::Vec3::new(1754.0, 1251.0, -221.0),
            glam::Vec3::new(-3366.0, 4480.0, 145.0),
            glam::Vec3::new(-1034.0, -600.0, 3.0),
            glam::Vec3::new(-3300.0, 4680.0, 200.0),
        ),
        (
            glam::Vec3::new(-3347.0, 4452.0, 29.0),
            glam::Vec3::new(1914.0, 918.0, -223.0),
            glam::Vec3::new(-3397.0, 4462.0, 144.0),
            glam::Vec3::new(-1034.0, -600.0, 3.0),
            glam::Vec3::new(-3360.0, 4740.0, 240.0),
        ),
        (
            glam::Vec3::new(-3245.0, 4489.0, 21.0),
            glam::Vec3::new(1914.0, 918.0, -223.0),
            glam::Vec3::new(-3444.0, 4435.0, 144.0),
            glam::Vec3::new(-1034.0, -600.0, -15.0),
            glam::Vec3::new(-3440.0, 4810.0, 280.0),
        ),
    ];

    for (idx, (pos1, vel1, pos2, vel2, ball_pos)) in timeline.into_iter().enumerate() {
        let ball = BallFrameState::Present(BallSample {
            rigid_body: rigid_body(ball_pos, glam::Vec3::ZERO),
        });
        calculator
            .update_with_context(
                &frame_dt(idx, idx as f32 * 0.049, 0.049),
                &ball,
                &players(vec![
                    player(1, true, pos1, vel1),
                    player(2, false, pos2, vel2),
                ]),
                &FrameEventsState::default(),
                &FiftyFiftyState::default(),
                &LivePlayState::active_play(),
            )
            .unwrap();
    }
    calculator.finish();

    assert!(
        calculator.events().is_empty(),
        "loose-gap overhead ball hit must not emit a bump: {:?}",
        calculator.events()
    );
}

#[test]
fn throwbacks_end_wall_behind_its_goal_explains_a_rebound() {
    // Behind Throwback's goal, 60uu from the end wall and in line with the
    // mouth: the wall is still there.
    let pre_pos = glam::Vec3::new(0.0, 6820.0, 300.0);
    let post_pos = glam::Vec3::new(0.0, 6850.0, 300.0);
    let pre_vel = glam::Vec3::new(0.0, 900.0, 0.0);
    let dv = glam::Vec3::new(0.0, -1500.0, 0.0);
    let remaining = super::physics::subtract_arena_surface_bounce(
        &ArenaGeometry::THROWBACK_STADIUM,
        &rigid_body(pre_pos, pre_vel),
        &rigid_body(post_pos, pre_vel + dv),
        default_car_hitbox(),
        pre_pos,
        pre_vel,
        post_pos,
        1.0 / 30.0,
        dv,
    );
    assert!(remaining.y > -300.0, "{remaining}");
}
