use super::*;

fn test_player(
    player_id: PlayerId,
    boost_amount: f32,
    last_boost_amount: f32,
    position: glam::Vec3,
) -> PlayerSample {
    PlayerSample {
        player_id,
        is_team_0: true,
        hitbox: default_car_hitbox(),
        rigid_body: Some(boxcars::RigidBody {
            sleeping: false,
            location: glam_to_vec(&position),
            rotation: boxcars::Quaternion {
                x: 0.0,
                y: 0.0,
                z: 0.0,
                w: 1.0,
            },
            linear_velocity: None,
            angular_velocity: None,
        }),
        boost_amount: Some(boost_amount),
        last_boost_amount: Some(last_boost_amount),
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

#[test]
fn pad_zone_classifies_big_pads_by_three_zones_and_small_pads_by_half() {
    assert_eq!(
        BoostCalculator::pad_zone_from_position(
            true,
            BoostPadSize::Big,
            Some(glam::Vec3::new(3072.0, 4096.0, 73.0)),
        ),
        Some(BoostPickupPadZone::Offensive)
    );
    assert_eq!(
        BoostCalculator::pad_zone_from_position(
            true,
            BoostPadSize::Big,
            Some(glam::Vec3::new(3584.0, 0.0, 73.0)),
        ),
        Some(BoostPickupPadZone::Neutral)
    );
    assert_eq!(
        BoostCalculator::pad_zone_from_position(
            true,
            BoostPadSize::Big,
            Some(glam::Vec3::new(3072.0, -4096.0, 73.0)),
        ),
        Some(BoostPickupPadZone::Defensive)
    );
    assert_eq!(
        BoostCalculator::pad_zone_from_position(
            true,
            BoostPadSize::Small,
            Some(glam::Vec3::new(2048.0, 1036.0, 70.0)),
        ),
        Some(BoostPickupPadZone::Offensive)
    );
    assert_eq!(
        BoostCalculator::pad_zone_from_position(
            true,
            BoostPadSize::Small,
            Some(glam::Vec3::new(2048.0, -1036.0, 70.0)),
        ),
        Some(BoostPickupPadZone::Defensive)
    );
}

#[test]
fn records_inactive_pickup_without_active_collection() {
    let mut calculator = BoostCalculator::new();
    let player_id = PlayerId::Steam(1);
    let (pad_position, _) = standard_soccar_boost_pad_layout()
        .iter()
        .find(|(_, size)| *size == BoostPadSize::Small)
        .copied()
        .expect("standard layout should include small pads");
    let player = test_player(
        player_id.clone(),
        BOOST_KICKOFF_START_AMOUNT + SMALL_PAD_AMOUNT_RAW,
        0.0,
        pad_position,
    );

    calculator
        .update_parts(
            &FrameInfo {
                frame_number: 1,
                time: 1.0,
                dt: 1.0 / 30.0,
                seconds_remaining: None,
            },
            &GameplayState {
                game_state: Some(GAME_STATE_GOAL_SCORED_REPLAY),
                ball_has_been_hit: Some(true),
                ..GameplayState::default()
            },
            &PlayerFrameState {
                players: vec![player],
            },
            &FrameEventsState {
                boost_pad_events: vec![BoostPadEvent {
                    time: 1.0,
                    frame: 1,
                    pad_id: "inactive-small-pad".to_string(),
                    player: Some(player_id.clone()),
                    player_position: None,
                    kind: BoostPadEventKind::PickedUp { sequence: 1 },
                }],
                ..FrameEventsState::default()
            },
            &PlayerVerticalState::default(),
            &LivePlayState::default(),
        )
        .expect("inactive boost update should succeed");

    let player_stats = calculator
        .player_stats()
        .get(&player_id)
        .expect("player stats should be recorded");
    assert_eq!(player_stats.amount_collected, 0.0);
    assert_eq!(player_stats.small_pads_collected, 0);
    assert_eq!(player_stats.amount_collected_inactive, SMALL_PAD_AMOUNT_RAW);
    assert_eq!(player_stats.small_pads_collected_inactive, 1);
    assert_eq!(calculator.team_zero_stats().amount_collected, 0.0);
    assert_eq!(
        calculator.team_zero_stats().amount_collected_inactive,
        SMALL_PAD_AMOUNT_RAW
    );
    assert_eq!(
        calculator.team_zero_stats().small_pads_collected_inactive,
        1
    );
}

#[test]
fn boost_ledger_replays_respawn_collection_and_use_totals() {
    let mut calculator = BoostCalculator::new();
    let player_id = PlayerId::Steam(1);
    let (pad_position, _) = standard_soccar_boost_pad_layout()
        .iter()
        .find(|(_, size)| *size == BoostPadSize::Small)
        .copied()
        .expect("standard layout should include small pads");
    let active_gameplay = GameplayState {
        ball_has_been_hit: Some(true),
        ..GameplayState::default()
    };

    calculator
        .update_parts(
            &FrameInfo {
                frame_number: 1,
                time: 1.0,
                dt: 1.0 / 30.0,
                seconds_remaining: None,
            },
            &active_gameplay,
            &PlayerFrameState {
                players: vec![test_player(
                    player_id.clone(),
                    BOOST_KICKOFF_START_AMOUNT,
                    BOOST_KICKOFF_START_AMOUNT,
                    pad_position,
                )],
            },
            &FrameEventsState::default(),
            &PlayerVerticalState::default(),
            &LivePlayState::active_play(),
        )
        .expect("initial boost update should succeed");

    calculator
        .update_parts(
            &FrameInfo {
                frame_number: 2,
                time: 1.1,
                dt: 1.0 / 30.0,
                seconds_remaining: None,
            },
            &active_gameplay,
            &PlayerFrameState {
                players: vec![test_player(player_id.clone(), 54.0, 85.0, pad_position)],
            },
            &FrameEventsState::default(),
            &PlayerVerticalState::default(),
            &LivePlayState::active_play(),
        )
        .expect("boost use update should succeed");

    calculator
        .update_parts(
            &FrameInfo {
                frame_number: 3,
                time: 1.2,
                dt: 1.0 / 30.0,
                seconds_remaining: None,
            },
            &active_gameplay,
            &PlayerFrameState {
                players: vec![test_player(
                    player_id.clone(),
                    54.0 + SMALL_PAD_AMOUNT_RAW,
                    54.0,
                    pad_position,
                )],
            },
            &FrameEventsState {
                boost_pad_events: vec![BoostPadEvent {
                    time: 1.2,
                    frame: 3,
                    pad_id: "ledger-small-pad".to_string(),
                    player: Some(player_id.clone()),
                    player_position: None,
                    kind: BoostPadEventKind::PickedUp { sequence: 1 },
                }],
                ..FrameEventsState::default()
            },
            &PlayerVerticalState::default(),
            &LivePlayState::active_play(),
        )
        .expect("boost collection update should succeed");

    let player_stats = calculator
        .player_stats()
        .get(&player_id)
        .expect("player stats should be recorded");

    assert_eq!(player_stats.amount_respawned, BOOST_KICKOFF_START_AMOUNT);
    assert!(
        (player_stats.amount_collected - SMALL_PAD_AMOUNT_RAW).abs() < 0.001,
        "the small pad pickup should be credited"
    );
    assert!(
        player_stats.amount_used > 0.0,
        "the boost drain should be inferred as used"
    );

    assert!(
        calculator
            .respawn_events()
            .iter()
            .any(|event| event.player_id == player_id),
        "a respawn event should be emitted"
    );
    assert!(
        calculator
            .pickup_events()
            .iter()
            .any(|event| event.player_id == player_id && event.collected_amount > 0.0),
        "a collected pickup event should be emitted"
    );
}

#[test]
fn boost_amount_track_records_change_points() {
    let mut calculator = BoostCalculator::new();
    let player_id = PlayerId::Steam(1);
    let position = glam::Vec3::new(0.0, 0.0, 17.0);
    let active_gameplay = GameplayState {
        ball_has_been_hit: Some(true),
        ..GameplayState::default()
    };

    for (frame_number, time, boost_amount) in [(1, 1.0, 20.0), (2, 1.1, 30.0), (3, 1.2, 70.0)] {
        calculator
            .update_parts(
                &FrameInfo {
                    frame_number,
                    time,
                    dt: 0.1,
                    seconds_remaining: None,
                },
                &active_gameplay,
                &PlayerFrameState {
                    players: vec![test_player(
                        player_id.clone(),
                        boost_amount,
                        boost_amount,
                        position,
                    )],
                },
                &FrameEventsState::default(),
                &PlayerVerticalState::default(),
                &LivePlayState::active_play(),
            )
            .expect("boost update should succeed");
    }

    let tracks = calculator.accumulation_tracks();
    let boost_amount_track = tracks
        .iter()
        .find(|track| {
            track.player_id == player_id && track.quantity == AccumulationQuantity::BoostAmount
        })
        .expect("a boost amount track should be recorded");
    // 20 -> 30 -> 70 produces three distinct change-points.
    assert_eq!(boost_amount_track.points.len(), 3);
    assert!((boost_amount_track.points[0].value - 20.0).abs() < 0.001);
    assert_eq!(boost_amount_track.points[0].frame, 1);
    assert!((boost_amount_track.points[2].value - 70.0).abs() < 0.001);
    assert_eq!(boost_amount_track.points[2].frame, 3);
}

#[test]
fn reported_small_pickup_while_boosting_infers_same_sample_use() {
    let mut calculator = BoostCalculator::new();
    let player_id = PlayerId::Steam(1);
    let (pad_position, _) = standard_soccar_boost_pad_layout()
        .iter()
        .find(|(_, size)| *size == BoostPadSize::Small)
        .copied()
        .expect("standard layout should include small pads");
    let active_gameplay = GameplayState {
        ball_has_been_hit: Some(true),
        ..GameplayState::default()
    };

    calculator
        .update_parts(
            &FrameInfo {
                frame_number: 1,
                time: 1.0,
                dt: 1.0 / 30.0,
                seconds_remaining: None,
            },
            &active_gameplay,
            &PlayerFrameState {
                players: vec![test_player(player_id.clone(), 20.0, 20.0, pad_position)],
            },
            &FrameEventsState::default(),
            &PlayerVerticalState::default(),
            &LivePlayState::active_play(),
        )
        .expect("initial boost update should succeed");

    calculator
        .update_parts(
            &FrameInfo {
                frame_number: 2,
                time: 1.1,
                dt: 1.0 / 30.0,
                seconds_remaining: None,
            },
            &active_gameplay,
            &PlayerFrameState {
                players: vec![test_player(
                    player_id.clone(),
                    20.0 + SMALL_PAD_AMOUNT_RAW - 4.0,
                    20.0,
                    pad_position,
                )],
            },
            &FrameEventsState {
                boost_pad_events: vec![BoostPadEvent {
                    time: 1.1,
                    frame: 2,
                    pad_id: "boosting-small-pad".to_string(),
                    player: Some(player_id.clone()),
                    player_position: None,
                    kind: BoostPadEventKind::PickedUp { sequence: 1 },
                }],
                ..FrameEventsState::default()
            },
            &PlayerVerticalState::default(),
            &LivePlayState::active_play(),
        )
        .expect("small pad pickup update should succeed");

    let player_stats = calculator
        .player_stats()
        .get(&player_id)
        .expect("player stats should be recorded");
    assert!(
        (player_stats.amount_collected_small - SMALL_PAD_AMOUNT_RAW).abs() < 0.001,
        "reported small pad should be fully credited even though net gain is smaller"
    );
    assert!(
        (player_stats.amount_used - (BOOST_KICKOFF_START_AMOUNT - 20.0 + 4.0)).abs() < 0.001,
        "same-sample boost use should be inferred from credited pickup and observed current boost"
    );
}

#[test]
fn demo_reset_does_not_count_removed_boost_as_used() {
    let mut calculator = BoostCalculator::new();
    let player_id = PlayerId::Steam(1);
    let attacker_id = PlayerId::Steam(2);
    let player_position = glam::Vec3::new(0.0, 0.0, 17.0);
    let active_gameplay = GameplayState {
        ball_has_been_hit: Some(true),
        ..GameplayState::default()
    };
    let update = |calculator: &mut BoostCalculator,
                  frame_number,
                  time,
                  boost_amount,
                  last_boost_amount,
                  events: FrameEventsState| {
        calculator
            .update_parts(
                &FrameInfo {
                    frame_number,
                    time,
                    dt: 1.0 / 30.0,
                    seconds_remaining: None,
                },
                &active_gameplay,
                &PlayerFrameState {
                    players: vec![test_player(
                        player_id.clone(),
                        boost_amount,
                        last_boost_amount,
                        player_position,
                    )],
                },
                &events,
                &PlayerVerticalState::default(),
                &LivePlayState::active_play(),
            )
            .expect("boost update should succeed");
    };

    update(
        &mut calculator,
        1,
        1.0,
        120.0,
        120.0,
        FrameEventsState::default(),
    );
    update(
        &mut calculator,
        2,
        1.1,
        0.0,
        120.0,
        FrameEventsState {
            demo_events: vec![DemolishInfo {
                time: 1.1,
                seconds_remaining: 299,
                frame: 2,
                attacker: attacker_id,
                victim: player_id.clone(),
                attacker_velocity: glam_to_vec(&glam::Vec3::ZERO),
                victim_velocity: glam_to_vec(&glam::Vec3::ZERO),
                attacker_location: None,
                victim_location: glam_to_vec(&player_position),
            }],
            ..FrameEventsState::default()
        },
    );
    update(
        &mut calculator,
        3,
        2.0,
        0.0,
        0.0,
        FrameEventsState::default(),
    );
    update(
        &mut calculator,
        4,
        4.4,
        BOOST_KICKOFF_START_AMOUNT,
        0.0,
        FrameEventsState::default(),
    );

    let player_stats = calculator
        .player_stats()
        .get(&player_id)
        .expect("player stats should be recorded");
    assert_eq!(player_stats.amount_used, 0.0);
    assert_eq!(player_stats.amount_used_while_grounded, 0.0);
    assert_eq!(calculator.team_zero_stats().amount_used, 0.0);
}

#[test]
fn counts_reused_pickup_sequence_after_pad_respawn() {
    let mut calculator = BoostCalculator::new();
    let player_id = PlayerId::Steam(1);
    let (pad_position, _) = standard_soccar_boost_pad_layout()
        .iter()
        .find(|(_, size)| *size == BoostPadSize::Big)
        .copied()
        .expect("standard layout should include big pads");
    let pad_id = "reused-sequence-big-pad".to_string();
    let active_gameplay = GameplayState {
        ball_has_been_hit: Some(true),
        ..GameplayState::default()
    };

    calculator
        .update_parts(
            &FrameInfo {
                frame_number: 1,
                time: 1.0,
                dt: 1.0 / 30.0,
                seconds_remaining: None,
            },
            &active_gameplay,
            &PlayerFrameState {
                players: vec![test_player(player_id.clone(), 100.0, 0.0, pad_position)],
            },
            &FrameEventsState {
                boost_pad_events: vec![BoostPadEvent {
                    time: 1.0,
                    frame: 1,
                    pad_id: pad_id.clone(),
                    player: Some(player_id.clone()),
                    player_position: None,
                    kind: BoostPadEventKind::PickedUp { sequence: 7 },
                }],
                ..FrameEventsState::default()
            },
            &PlayerVerticalState::default(),
            &LivePlayState::active_play(),
        )
        .expect("first boost update should succeed");

    calculator
        .update_parts(
            &FrameInfo {
                frame_number: 2,
                time: 11.1,
                dt: 1.0 / 30.0,
                seconds_remaining: None,
            },
            &active_gameplay,
            &PlayerFrameState {
                players: vec![test_player(player_id.clone(), 100.0, 100.0, pad_position)],
            },
            &FrameEventsState {
                boost_pad_events: vec![BoostPadEvent {
                    time: 11.1,
                    frame: 2,
                    pad_id: pad_id.clone(),
                    player: None,
                    player_position: None,
                    kind: BoostPadEventKind::Available,
                }],
                ..FrameEventsState::default()
            },
            &PlayerVerticalState::default(),
            &LivePlayState::active_play(),
        )
        .expect("pad availability update should succeed");

    calculator
        .update_parts(
            &FrameInfo {
                frame_number: 3,
                time: 11.2,
                dt: 1.0 / 30.0,
                seconds_remaining: None,
            },
            &active_gameplay,
            &PlayerFrameState {
                players: vec![test_player(player_id.clone(), 200.0, 100.0, pad_position)],
            },
            &FrameEventsState {
                boost_pad_events: vec![BoostPadEvent {
                    time: 11.2,
                    frame: 3,
                    pad_id,
                    player: Some(player_id.clone()),
                    player_position: None,
                    kind: BoostPadEventKind::PickedUp { sequence: 7 },
                }],
                ..FrameEventsState::default()
            },
            &PlayerVerticalState::default(),
            &LivePlayState::active_play(),
        )
        .expect("second boost update should succeed");

    let player_stats = calculator
        .player_stats()
        .get(&player_id)
        .expect("player stats should be recorded");
    assert_eq!(player_stats.big_pads_collected, 2);
    assert_eq!(calculator.team_zero_stats().big_pads_collected, 2);
}

#[test]
fn counts_pickup_after_respawn_without_available_event() {
    let mut calculator = BoostCalculator::new();
    let player_id = PlayerId::Steam(1);
    let (pad_position, _) = standard_soccar_boost_pad_layout()
        .iter()
        .find(|(_, size)| *size == BoostPadSize::Big)
        .copied()
        .expect("standard layout should include big pads");
    let pad_id = "missing-available-big-pad".to_string();
    let active_gameplay = GameplayState {
        ball_has_been_hit: Some(true),
        ..GameplayState::default()
    };

    for (frame_number, time, sequence, previous_boost, boost_amount) in
        [(1, 1.0, 7, 0.0, 100.0), (2, 11.2, 9, 100.0, 200.0)]
    {
        calculator
            .update_parts(
                &FrameInfo {
                    frame_number,
                    time,
                    dt: 1.0 / 30.0,
                    seconds_remaining: None,
                },
                &active_gameplay,
                &PlayerFrameState {
                    players: vec![test_player(
                        player_id.clone(),
                        boost_amount,
                        previous_boost,
                        pad_position,
                    )],
                },
                &FrameEventsState {
                    boost_pad_events: vec![BoostPadEvent {
                        time,
                        frame: frame_number,
                        pad_id: pad_id.clone(),
                        player: Some(player_id.clone()),
                        player_position: None,
                        kind: BoostPadEventKind::PickedUp { sequence },
                    }],
                    ..FrameEventsState::default()
                },
                &PlayerVerticalState::default(),
                &LivePlayState::active_play(),
            )
            .expect("boost update should succeed");
    }

    let player_stats = calculator
        .player_stats()
        .get(&player_id)
        .expect("player stats should be recorded");
    assert_eq!(player_stats.big_pads_collected, 2);
    assert_eq!(calculator.team_zero_stats().big_pads_collected, 2);
}

#[test]
fn skips_inactive_pickup_without_observed_boost_gain() {
    let mut calculator = BoostCalculator::new();
    let player_id = PlayerId::Steam(1);
    let (pad_position, _) = standard_soccar_boost_pad_layout()
        .iter()
        .find(|(_, size)| *size == BoostPadSize::Big)
        .copied()
        .expect("standard layout should include big pads");

    calculator
        .update_parts(
            &FrameInfo {
                frame_number: 1,
                time: 1.0,
                dt: 1.0 / 30.0,
                seconds_remaining: None,
            },
            &GameplayState::default(),
            &PlayerFrameState {
                players: vec![test_player(player_id.clone(), 100.0, 100.0, pad_position)],
            },
            &FrameEventsState {
                boost_pad_events: vec![BoostPadEvent {
                    time: 1.0,
                    frame: 1,
                    pad_id: "inactive-no-gain-big-pad".to_string(),
                    player: Some(player_id.clone()),
                    player_position: None,
                    kind: BoostPadEventKind::PickedUp { sequence: 7 },
                }],
                ..FrameEventsState::default()
            },
            &PlayerVerticalState::default(),
            &LivePlayState::default(),
        )
        .expect("boost update should succeed");

    let player_stats = calculator
        .player_stats()
        .get(&player_id)
        .expect("player stats should be recorded");
    assert_eq!(player_stats.big_pads_collected_inactive, 0);
    assert_eq!(player_stats.amount_collected_inactive, 0.0);
}

#[test]
fn stale_unreported_boost_increase_is_counted_as_inferred_only_pickup() {
    let mut calculator = BoostCalculator::new();
    let player_id = PlayerId::Steam(1);
    let (pad_position, _) = standard_soccar_boost_pad_layout()
        .iter()
        .find(|(_, size)| *size == BoostPadSize::Big)
        .copied()
        .expect("standard layout should include big pads");
    let active_gameplay = GameplayState {
        ball_has_been_hit: Some(true),
        ..GameplayState::default()
    };
    let initial_boost = 23.0;
    let boost_after_pickup = BOOST_MAX_AMOUNT - 3.0;

    for (frame_number, boost_amount, last_boost_amount) in [
        (1, initial_boost, initial_boost),
        (2, boost_after_pickup, initial_boost),
        (3, boost_after_pickup, boost_after_pickup),
        (4, boost_after_pickup, boost_after_pickup),
        (5, boost_after_pickup, boost_after_pickup),
        (6, boost_after_pickup, boost_after_pickup),
    ] {
        calculator
            .update_parts(
                &FrameInfo {
                    frame_number,
                    time: frame_number as f32 / 10.0,
                    dt: 1.0 / 30.0,
                    seconds_remaining: None,
                },
                &active_gameplay,
                &PlayerFrameState {
                    players: vec![test_player(
                        player_id.clone(),
                        boost_amount,
                        last_boost_amount,
                        pad_position,
                    )],
                },
                &FrameEventsState::default(),
                &PlayerVerticalState::default(),
                &LivePlayState::active_play(),
            )
            .expect("boost update should succeed");
    }

    let player_stats = calculator
        .player_stats()
        .get(&player_id)
        .expect("player stats should be recorded");
    assert_eq!(player_stats.big_pads_collected, 1);
    assert!((player_stats.amount_collected_big - (BOOST_MAX_AMOUNT - initial_boost)).abs() < 0.001);
    assert!((player_stats.overfill_total - initial_boost).abs() < 0.001);
    assert!(
        (player_stats.amount_used - (BOOST_KICKOFF_START_AMOUNT - initial_boost + 3.0)).abs()
            < 0.001
    );

    let events = calculator.pickup_events();
    assert_eq!(events.len(), 1);
    assert_eq!(events[0].detection, BoostPickupDetection::InferredOnly);
    assert_eq!(events[0].pad_type, BoostPickupPadType::Big);
    assert_eq!(events[0].frame, 2);
}

#[test]
fn non_live_boost_increase_is_not_counted_as_inferred_only_pickup() {
    let mut calculator = BoostCalculator::new();
    let player_id = PlayerId::Steam(1);
    let (pad_position, _) = standard_soccar_boost_pad_layout()
        .iter()
        .find(|(_, size)| *size == BoostPadSize::Big)
        .copied()
        .expect("standard layout should include big pads");
    let post_goal_gameplay = GameplayState {
        game_state: Some(GAME_STATE_GOAL_SCORED_REPLAY),
        ball_has_been_hit: Some(true),
        ..GameplayState::default()
    };

    for (frame_number, boost_amount, last_boost_amount) in [
        (1, 8.0, 8.0),
        (2, 42.0, 8.0),
        (3, 42.0, 42.0),
        (4, 42.0, 42.0),
        (5, 42.0, 42.0),
        (6, 42.0, 42.0),
    ] {
        calculator
            .update_parts(
                &FrameInfo {
                    frame_number,
                    time: frame_number as f32 / 10.0,
                    dt: 1.0 / 30.0,
                    seconds_remaining: None,
                },
                &post_goal_gameplay,
                &PlayerFrameState {
                    players: vec![test_player(
                        player_id.clone(),
                        boost_amount,
                        last_boost_amount,
                        pad_position,
                    )],
                },
                &FrameEventsState::default(),
                &PlayerVerticalState::default(),
                &LivePlayState::default(),
            )
            .expect("boost update should succeed");
    }

    let player_stats = calculator
        .player_stats()
        .get(&player_id)
        .expect("initial respawn stats should be recorded");
    assert_eq!(player_stats.big_pads_collected, 0);
    assert_eq!(player_stats.amount_collected, 0.0);
    assert!(calculator.pickup_events().is_empty());
}

#[test]
fn reported_pickup_without_observed_boost_increase_is_emitted_as_counted_pickup() {
    let mut calculator = BoostCalculator::new();
    let player_id = PlayerId::Steam(1);
    let (pad_position, _) = standard_soccar_boost_pad_layout()
        .iter()
        .find(|(_, size)| *size == BoostPadSize::Small)
        .copied()
        .expect("standard layout should include small pads");
    let active_gameplay = GameplayState {
        ball_has_been_hit: Some(true),
        ..GameplayState::default()
    };

    calculator
        .update_parts(
            &FrameInfo {
                frame_number: 1,
                time: 1.0,
                dt: 1.0 / 30.0,
                seconds_remaining: None,
            },
            &active_gameplay,
            &PlayerFrameState {
                players: vec![test_player(
                    player_id.clone(),
                    BOOST_MAX_AMOUNT,
                    BOOST_MAX_AMOUNT,
                    pad_position,
                )],
            },
            &FrameEventsState::default(),
            &PlayerVerticalState::default(),
            &LivePlayState::active_play(),
        )
        .expect("first boost update should succeed");

    calculator
        .update_parts(
            &FrameInfo {
                frame_number: 2,
                time: 1.1,
                dt: 1.0 / 30.0,
                seconds_remaining: None,
            },
            &active_gameplay,
            &PlayerFrameState {
                players: vec![test_player(
                    player_id.clone(),
                    BOOST_MAX_AMOUNT,
                    BOOST_MAX_AMOUNT,
                    pad_position,
                )],
            },
            &FrameEventsState {
                boost_pad_events: vec![BoostPadEvent {
                    time: 1.1,
                    frame: 2,
                    pad_id: "full-boost-small-pad".to_string(),
                    player: Some(player_id.clone()),
                    player_position: None,
                    kind: BoostPadEventKind::PickedUp { sequence: 1 },
                }],
                ..FrameEventsState::default()
            },
            &PlayerVerticalState::default(),
            &LivePlayState::active_play(),
        )
        .expect("second boost update should succeed");

    calculator
        .finish_calculation()
        .expect("pickup comparisons should finish");

    let player_stats = calculator
        .player_stats()
        .get(&player_id)
        .expect("player stats should exist");
    assert_eq!(player_stats.small_pads_collected, 1);
    assert_eq!(player_stats.amount_collected_small, 0.0);
    assert_eq!(player_stats.overfill_total, SMALL_PAD_AMOUNT_RAW);

    let events = calculator.pickup_events();
    assert_eq!(events.len(), 1);
    assert_eq!(events[0].detection, BoostPickupDetection::ReportedOnly);
    assert_eq!(events[0].pad_type, BoostPickupPadType::Small);
    assert_eq!(events[0].frame, 2);
}

#[test]
fn matches_two_small_pickups_from_one_observed_boost_increase() {
    let mut calculator = BoostCalculator::new();
    let player_id = PlayerId::Steam(1);
    let (pad_position, _) = standard_soccar_boost_pad_layout()
        .iter()
        .find(|(_, size)| *size == BoostPadSize::Small)
        .copied()
        .expect("standard layout should include small pads");
    let active_gameplay = GameplayState {
        ball_has_been_hit: Some(true),
        ..GameplayState::default()
    };

    calculator
        .update_parts(
            &FrameInfo {
                frame_number: 1,
                time: 1.0,
                dt: 1.0 / 30.0,
                seconds_remaining: None,
            },
            &active_gameplay,
            &PlayerFrameState {
                players: vec![test_player(
                    player_id.clone(),
                    BOOST_KICKOFF_START_AMOUNT,
                    BOOST_KICKOFF_START_AMOUNT,
                    pad_position,
                )],
            },
            &FrameEventsState::default(),
            &PlayerVerticalState::default(),
            &LivePlayState::active_play(),
        )
        .expect("first boost update should succeed");

    calculator
        .update_parts(
            &FrameInfo {
                frame_number: 2,
                time: 1.1,
                dt: 1.0 / 30.0,
                seconds_remaining: None,
            },
            &active_gameplay,
            &PlayerFrameState {
                players: vec![test_player(
                    player_id.clone(),
                    BOOST_KICKOFF_START_AMOUNT + 2.0 * SMALL_PAD_AMOUNT_RAW,
                    BOOST_KICKOFF_START_AMOUNT,
                    pad_position,
                )],
            },
            &FrameEventsState {
                boost_pad_events: vec![
                    BoostPadEvent {
                        time: 1.1,
                        frame: 2,
                        pad_id: "small-pad-one".to_string(),
                        player: Some(player_id.clone()),
                        player_position: None,
                        kind: BoostPadEventKind::PickedUp { sequence: 1 },
                    },
                    BoostPadEvent {
                        time: 1.1,
                        frame: 2,
                        pad_id: "small-pad-two".to_string(),
                        player: Some(player_id.clone()),
                        player_position: None,
                        kind: BoostPadEventKind::PickedUp { sequence: 1 },
                    },
                ],
                ..FrameEventsState::default()
            },
            &PlayerVerticalState::default(),
            &LivePlayState::active_play(),
        )
        .expect("second boost update should succeed");

    calculator
        .finish_calculation()
        .expect("pickup comparisons should flush");

    let events = calculator.pickup_events();
    assert_eq!(events.len(), 2);
    assert!(
        events
            .iter()
            .all(|event| event.pad_type == BoostPickupPadType::Small)
    );
    // At least one of the two reported pickups is corroborated by the observed boost jump.
    assert!(
        events
            .iter()
            .any(|event| event.detection == BoostPickupDetection::Both)
    );
}

#[test]
fn nonfinite_positions_do_not_guess_boost_pad_identity_or_size() {
    let calculator = BoostCalculator::new();
    for invalid in [f32::NAN, f32::from_bits(0xffc0_0000), f32::INFINITY] {
        let position = glam::Vec3::splat(invalid);
        assert_eq!(
            calculator.infer_pad_index("unknown", BoostPadSize::Small, position),
            None
        );
        assert_eq!(
            calculator.infer_pad_details_from_position("unknown", position),
            None
        );
        assert_eq!(
            calculator.guess_pad_size_from_position("unknown", position),
            None
        );
    }
}

#[test]
fn expired_deferred_reported_pickup_preserves_original_frame_and_time() {
    let mut calculator = BoostCalculator::new();
    let player_id = PlayerId::Steam(77);
    let active_gameplay = GameplayState {
        ball_has_been_hit: Some(true),
        ..GameplayState::default()
    };
    let pickup_position = standard_soccar_boost_pad_layout()[0].0;
    let later_position = glam::Vec3::new(0.0, 0.0, 17.0);

    // Frame 1: establish player at 100 boost (no visible boost jump will occur on pickup).
    calculator
        .update_parts(
            &FrameInfo {
                frame_number: 1,
                time: 1.0,
                dt: 1.0 / 30.0,
                seconds_remaining: None,
            },
            &active_gameplay,
            &PlayerFrameState {
                players: vec![test_player(
                    player_id.clone(),
                    BOOST_MAX_AMOUNT,
                    BOOST_MAX_AMOUNT,
                    pickup_position,
                )],
            },
            &FrameEventsState::default(),
            &PlayerVerticalState::default(),
            &LivePlayState::active_play(),
        )
        .unwrap();

    // Frame 2: reported pickup occurs while player is at 100 boost, so it is deferred.
    calculator
        .update_parts(
            &FrameInfo {
                frame_number: 2,
                time: 1.1,
                dt: 1.0 / 30.0,
                seconds_remaining: None,
            },
            &active_gameplay,
            &PlayerFrameState {
                players: vec![test_player(
                    player_id.clone(),
                    BOOST_MAX_AMOUNT,
                    BOOST_MAX_AMOUNT,
                    pickup_position,
                )],
            },
            &FrameEventsState {
                boost_pad_events: vec![BoostPadEvent {
                    time: 1.1,
                    frame: 2,
                    pad_id: "big-pad-0".to_string(),
                    player: Some(player_id.clone()),
                    player_position: Some(glam_to_vec(&pickup_position)),
                    kind: BoostPadEventKind::PickedUp { sequence: 1 },
                }],
                ..FrameEventsState::default()
            },
            &PlayerVerticalState::default(),
            &LivePlayState::active_play(),
        )
        .unwrap();
    assert!(calculator.pickup_events().is_empty());

    // Frame 2 + PICKUP_MATCH_FRAME_WINDOW + 1: deferred pickup expires with no visible gain.
    let expiry_frame = 2 + BoostCalculator::PICKUP_MATCH_FRAME_WINDOW + 1;
    let expiry_time = 2.5;
    calculator
        .update_parts(
            &FrameInfo {
                frame_number: expiry_frame,
                time: expiry_time,
                dt: 1.0 / 30.0,
                seconds_remaining: None,
            },
            &active_gameplay,
            &PlayerFrameState {
                players: vec![test_player(
                    player_id.clone(),
                    BOOST_MAX_AMOUNT,
                    BOOST_MAX_AMOUNT,
                    later_position,
                )],
            },
            &FrameEventsState::default(),
            &PlayerVerticalState::default(),
            &LivePlayState::active_play(),
        )
        .unwrap();

    assert_eq!(calculator.pickup_events().len(), 1);
    let pickup = &calculator.pickup_events()[0];
    assert_eq!(pickup.frame, 2);
    assert!((pickup.time - 1.1).abs() < 1e-6);
    assert_eq!(pickup.player_position, Some(pickup_position.to_array()));
}

#[test]
fn first_seen_player_with_demo_respawn_does_not_double_award_kickoff_boost() {
    let mut calculator = BoostCalculator::new();
    let player_id = PlayerId::Steam(88);
    let active_gameplay = GameplayState {
        ball_has_been_hit: Some(true),
        ..GameplayState::default()
    };

    // Frame 1: demo event recorded for player before they ever had a boost_amount sample.
    calculator
        .update_parts(
            &FrameInfo {
                frame_number: 1,
                time: 1.0,
                dt: 1.0 / 30.0,
                seconds_remaining: None,
            },
            &active_gameplay,
            &PlayerFrameState::default(),
            &FrameEventsState {
                demo_events: vec![DemolishInfo {
                    time: 1.0,
                    seconds_remaining: 299,
                    frame: 1,
                    attacker: PlayerId::Steam(99),
                    victim: player_id.clone(),
                    attacker_velocity: boxcars::Vector3f {
                        x: 0.0,
                        y: 0.0,
                        z: 0.0,
                    },
                    victim_velocity: boxcars::Vector3f {
                        x: 0.0,
                        y: 0.0,
                        z: 0.0,
                    },
                    attacker_location: None,
                    victim_location: boxcars::Vector3f {
                        x: 0.0,
                        y: 0.0,
                        z: 17.0,
                    },
                }],
                ..FrameEventsState::default()
            },
            &PlayerVerticalState::default(),
            &LivePlayState::active_play(),
        )
        .unwrap();

    // Frame 2 (after DEMO_RESPAWN_WINDOW_SECONDS): player appears for the very first time
    // with boost_amount and demo_respawn_ready simultaneously true.
    calculator
        .update_parts(
            &FrameInfo {
                frame_number: 100,
                time: 5.0,
                dt: 1.0 / 30.0,
                seconds_remaining: None,
            },
            &active_gameplay,
            &PlayerFrameState {
                players: vec![test_player(
                    player_id.clone(),
                    BOOST_KICKOFF_START_AMOUNT,
                    BOOST_KICKOFF_START_AMOUNT,
                    glam::Vec3::new(0.0, -3000.0, 17.0),
                )],
            },
            &FrameEventsState::default(),
            &PlayerVerticalState::default(),
            &LivePlayState::active_play(),
        )
        .unwrap();

    let stats = calculator.boost_stats().player_stats_for(&player_id);
    assert!(
        (stats.amount_respawned - BOOST_KICKOFF_START_AMOUNT).abs() < 1e-4,
        "expected single respawn grant {}, got {}",
        BOOST_KICKOFF_START_AMOUNT,
        stats.amount_respawned
    );
    assert_eq!(calculator.respawn_events().len(), 1);
    assert_eq!(calculator.respawn_events()[0].kind, RespawnKind::Demo);
    assert_eq!(
        calculator.respawn_events()[0].boost_granted,
        Some(BOOST_KICKOFF_START_AMOUNT)
    );
}

fn kickoff_respawn_sample(
    calculator: &mut BoostCalculator,
    frame_number: usize,
    kickoff: bool,
    player: PlayerSample,
) {
    let time = frame_number as f32 / 30.0;
    calculator
        .update_parts(
            &FrameInfo {
                frame_number,
                time,
                dt: 1.0 / 30.0,
                seconds_remaining: None,
            },
            &GameplayState {
                ball_has_been_hit: Some(!kickoff),
                ..GameplayState::default()
            },
            &PlayerFrameState {
                players: vec![player],
            },
            &FrameEventsState::default(),
            &PlayerVerticalState::default(),
            &LivePlayState::active_play(),
        )
        .unwrap();
}

fn unread_meter(mut player: PlayerSample) -> PlayerSample {
    player.boost_amount = None;
    player.last_boost_amount = None;
    player
}

#[test]
fn meter_read_during_kickoff_keeps_the_measured_respawn_grant() {
    let mut calculator = BoostCalculator::new();
    let player_id = PlayerId::Steam(7);
    let player = test_player(
        player_id.clone(),
        BOOST_KICKOFF_START_AMOUNT,
        BOOST_KICKOFF_START_AMOUNT,
        glam::Vec3::new(0.0, -4608.0, 17.0),
    );
    kickoff_respawn_sample(&mut calculator, 1, true, unread_meter(player.clone()));
    kickoff_respawn_sample(&mut calculator, 2, true, player.clone());
    kickoff_respawn_sample(&mut calculator, 3, false, player);
    calculator.finish_calculation().unwrap();

    let respawns = calculator.respawn_events();
    assert_eq!(respawns.len(), 1);
    assert_eq!(respawns[0].frame, 2);
    assert_eq!(respawns[0].boost_granted, Some(BOOST_KICKOFF_START_AMOUNT));
}

#[test]
fn unread_meter_reports_the_kickoff_respawn_once_without_a_grant() {
    let mut calculator = BoostCalculator::new();
    let player_id = PlayerId::Steam(8);
    let player = test_player(
        player_id.clone(),
        BOOST_KICKOFF_START_AMOUNT,
        BOOST_KICKOFF_START_AMOUNT,
        glam::Vec3::new(0.0, 4608.0, 17.0),
    );
    kickoff_respawn_sample(&mut calculator, 1, true, unread_meter(player.clone()));
    kickoff_respawn_sample(&mut calculator, 2, false, unread_meter(player.clone()));
    assert_eq!(calculator.respawn_events().len(), 1);
    assert_eq!(calculator.respawn_events()[0].frame, 1);
    assert_eq!(calculator.respawn_events()[0].kind, RespawnKind::Kickoff);
    assert_eq!(calculator.respawn_events()[0].boost_granted, None);
    assert_eq!(
        calculator
            .boost_stats()
            .player_stats_for(&player_id)
            .amount_respawned,
        0.0
    );

    // A meter that becomes readable later grants the spawn's boost without a second respawn.
    kickoff_respawn_sample(&mut calculator, 3, false, player);
    calculator.finish_calculation().unwrap();
    assert_eq!(calculator.respawn_events().len(), 1);
    assert_eq!(
        calculator
            .boost_stats()
            .player_stats_for(&player_id)
            .amount_respawned,
        BOOST_KICKOFF_START_AMOUNT
    );
}

#[test]
fn throwback_behind_goal_big_pad_resolves_against_throwback_layout() {
    let mut calculator = BoostCalculator::new();
    calculator.set_arena_geometry(ArenaGeometry::THROWBACK_STADIUM);
    let player_id = PlayerId::Steam(101);
    let active_gameplay = GameplayState {
        ball_has_been_hit: Some(true),
        ..GameplayState::default()
    };
    let behind_goal_pos = glam::Vec3::new(-40.0, 6510.0, 17.0);

    // Start near full boost so the observed gain (< 12 raw) cannot trigger the
    // big-pad delta fallback; classification must come from Throwback's layout.
    let initial_boost = BOOST_MAX_AMOUNT - 5.0;
    calculator
        .update_parts(
            &FrameInfo {
                frame_number: 1,
                time: 1.0,
                dt: 1.0 / 30.0,
                seconds_remaining: None,
            },
            &active_gameplay,
            &PlayerFrameState {
                players: vec![test_player(
                    player_id.clone(),
                    initial_boost,
                    initial_boost,
                    behind_goal_pos,
                )],
            },
            &FrameEventsState::default(),
            &PlayerVerticalState::default(),
            &LivePlayState::active_play(),
        )
        .unwrap();

    calculator
        .update_parts(
            &FrameInfo {
                frame_number: 2,
                time: 1.1,
                dt: 1.0 / 30.0,
                seconds_remaining: None,
            },
            &active_gameplay,
            &PlayerFrameState {
                players: vec![test_player(
                    player_id.clone(),
                    BOOST_MAX_AMOUNT,
                    initial_boost,
                    behind_goal_pos,
                )],
            },
            &FrameEventsState {
                boost_pad_events: vec![BoostPadEvent {
                    time: 1.1,
                    frame: 2,
                    pad_id: "throwback-behind-goal-big".to_string(),
                    player: Some(player_id.clone()),
                    player_position: Some(glam_to_vec(&behind_goal_pos)),
                    kind: BoostPadEventKind::PickedUp { sequence: 1 },
                }],
                ..FrameEventsState::default()
            },
            &PlayerVerticalState::default(),
            &LivePlayState::active_play(),
        )
        .unwrap();

    let stats = calculator.player_boost_stats_for(&player_id);
    assert_eq!(stats.big_pads_collected, 1);
    assert_eq!(stats.small_pads_collected, 0);

    let resolved = calculator.resolved_boost_pads();
    assert_eq!(resolved.len(), 44);
    let pad = resolved
        .iter()
        .find(|pad| pad.pad_id.as_deref() == Some("throwback-behind-goal-big"))
        .expect("behind-goal pickup should resolve onto Throwback's layout");
    assert_eq!(pad.size, BoostPadSize::Big);
    assert_eq!((pad.position.x, pad.position.y), (0.0, 6528.0));
}

#[test]
fn hoops_corner_big_pad_resolves_against_hoops_layout() {
    let mut calculator = BoostCalculator::new();
    calculator.set_arena_geometry(ArenaGeometry::HOOPS);
    let player_id = PlayerId::Steam(102);
    let active_gameplay = GameplayState {
        ball_has_been_hit: Some(true),
        ..GameplayState::default()
    };
    // Closest standard Soccar pad to (2150, 2900) is a small pad, whereas Hoops has a big corner pad at (2176, 2944).
    let hoops_corner_pos = glam::Vec3::new(2150.0, 2900.0, 17.0);
    let initial_boost = BOOST_MAX_AMOUNT - 5.0;

    calculator
        .update_parts(
            &FrameInfo {
                frame_number: 1,
                time: 1.0,
                dt: 1.0 / 30.0,
                seconds_remaining: None,
            },
            &active_gameplay,
            &PlayerFrameState {
                players: vec![test_player(
                    player_id.clone(),
                    initial_boost,
                    initial_boost,
                    hoops_corner_pos,
                )],
            },
            &FrameEventsState::default(),
            &PlayerVerticalState::default(),
            &LivePlayState::active_play(),
        )
        .unwrap();

    calculator
        .update_parts(
            &FrameInfo {
                frame_number: 2,
                time: 1.1,
                dt: 1.0 / 30.0,
                seconds_remaining: None,
            },
            &active_gameplay,
            &PlayerFrameState {
                players: vec![test_player(
                    player_id.clone(),
                    BOOST_MAX_AMOUNT,
                    initial_boost,
                    hoops_corner_pos,
                )],
            },
            &FrameEventsState {
                boost_pad_events: vec![BoostPadEvent {
                    time: 1.1,
                    frame: 2,
                    pad_id: "hoops-corner-big".to_string(),
                    player: Some(player_id.clone()),
                    player_position: Some(glam_to_vec(&hoops_corner_pos)),
                    kind: BoostPadEventKind::PickedUp { sequence: 1 },
                }],
                ..FrameEventsState::default()
            },
            &PlayerVerticalState::default(),
            &LivePlayState::active_play(),
        )
        .unwrap();

    let stats = calculator.player_boost_stats_for(&player_id);
    assert_eq!(stats.big_pads_collected, 1);
    assert_eq!(stats.small_pads_collected, 0);

    let resolved = calculator.resolved_boost_pads();
    assert_eq!(resolved.len(), 20);
    let pad = resolved
        .iter()
        .find(|pad| pad.pad_id.as_deref() == Some("hoops-corner-big"))
        .expect("corner pickup should resolve onto Hoops' layout");
    assert_eq!(pad.size, BoostPadSize::Big);
    assert_eq!((pad.position.x, pad.position.y), (2176.0, 2944.0));
}

#[test]
fn dropshot_arena_does_not_attribute_pickups_to_standard_pads() {
    let mut calculator = BoostCalculator::new();
    calculator.set_arena_geometry(ArenaGeometry::DROPSHOT);
    let player_id = PlayerId::Steam(103);
    let active_gameplay = GameplayState {
        ball_has_been_hit: Some(true),
        ..GameplayState::default()
    };
    let standard_corner = glam::Vec3::new(3072.0, 4096.0, 17.0);

    calculator
        .update_parts(
            &FrameInfo {
                frame_number: 1,
                time: 1.0,
                dt: 1.0 / 30.0,
                seconds_remaining: None,
            },
            &active_gameplay,
            &PlayerFrameState {
                players: vec![test_player(
                    player_id.clone(),
                    220.0,
                    220.0,
                    standard_corner,
                )],
            },
            &FrameEventsState::default(),
            &PlayerVerticalState::default(),
            &LivePlayState::active_play(),
        )
        .unwrap();

    // Boost reaches full via Dropshot regen (and even with a stray pad event at a standard pad location).
    calculator
        .update_parts(
            &FrameInfo {
                frame_number: 2,
                time: 1.1,
                dt: 1.0 / 30.0,
                seconds_remaining: None,
            },
            &active_gameplay,
            &PlayerFrameState {
                players: vec![test_player(
                    player_id.clone(),
                    BOOST_MAX_AMOUNT,
                    220.0,
                    standard_corner,
                )],
            },
            &FrameEventsState {
                boost_pad_events: vec![BoostPadEvent {
                    time: 1.1,
                    frame: 2,
                    pad_id: "stray-pad".to_string(),
                    player: Some(player_id.clone()),
                    player_position: Some(glam_to_vec(&standard_corner)),
                    kind: BoostPadEventKind::PickedUp { sequence: 1 },
                }],
                ..FrameEventsState::default()
            },
            &PlayerVerticalState::default(),
            &LivePlayState::active_play(),
        )
        .unwrap();

    // Advance past the inferred-pickup flush window.
    calculator
        .update_parts(
            &FrameInfo {
                frame_number: 10,
                time: 1.5,
                dt: 1.0 / 30.0,
                seconds_remaining: None,
            },
            &active_gameplay,
            &PlayerFrameState {
                players: vec![test_player(
                    player_id.clone(),
                    BOOST_MAX_AMOUNT,
                    BOOST_MAX_AMOUNT,
                    standard_corner,
                )],
            },
            &FrameEventsState::default(),
            &PlayerVerticalState::default(),
            &LivePlayState::active_play(),
        )
        .unwrap();
    calculator.finish_calculation().unwrap();

    assert!(calculator.resolved_boost_pads().is_empty());
    assert!(calculator.pickup_events().is_empty());
    let stats = calculator.player_boost_stats_for(&player_id);
    assert_eq!(stats.big_pads_collected, 0);
    assert_eq!(stats.small_pads_collected, 0);
    assert_eq!(stats.amount_collected, 0.0);
    assert!(stats.tracked_time > 0.0);
}

fn demo_info(attacker: PlayerId, victim: PlayerId, frame: usize, time: f32) -> DemolishInfo {
    DemolishInfo {
        time,
        seconds_remaining: 250,
        frame,
        attacker,
        victim,
        attacker_velocity: boxcars::Vector3f {
            x: 0.0,
            y: 0.0,
            z: 0.0,
        },
        victim_velocity: boxcars::Vector3f {
            x: 0.0,
            y: 0.0,
            z: 0.0,
        },
        attacker_location: None,
        victim_location: boxcars::Vector3f {
            x: 0.0,
            y: 0.0,
            z: 17.0,
        },
    }
}

fn missing_car(mut player: PlayerSample) -> PlayerSample {
    player.rigid_body = None;
    player
}

#[test]
fn demo_before_goal_does_not_double_count_kickoff_respawn() {
    let mut calculator = BoostCalculator::new();
    let victim = PlayerId::Steam(201);
    let attacker = PlayerId::Steam(202);
    let pos = glam::Vec3::new(0.0, -2000.0, 17.0);
    let active_gameplay = GameplayState {
        ball_has_been_hit: Some(true),
        ..GameplayState::default()
    };
    let post_goal_gameplay = GameplayState {
        game_state: Some(GAME_STATE_GOAL_SCORED_REPLAY),
        ball_has_been_hit: Some(true),
        ..GameplayState::default()
    };
    let kickoff_spawn_gameplay = GameplayState {
        game_state: Some(GAME_STATE_KICKOFF_COUNTDOWN),
        ball_has_been_hit: Some(true),
        kickoff_countdown_time: Some(0),
        ..GameplayState::default()
    };
    let kickoff_live_gameplay = GameplayState {
        ball_has_been_hit: Some(false),
        kickoff_countdown_time: Some(0),
        ..GameplayState::default()
    };

    // Frame 1: active play (grants initial respawn).
    calculator
        .update_parts(
            &FrameInfo {
                frame_number: 1,
                time: 10.0,
                dt: 1.0 / 30.0,
                seconds_remaining: Some(290),
            },
            &active_gameplay,
            &PlayerFrameState {
                players: vec![test_player(victim.clone(), 120.0, 120.0, pos)],
            },
            &FrameEventsState::default(),
            &PlayerVerticalState::default(),
            &LivePlayState::active_play(),
        )
        .unwrap();

    // Frame 2: demolished during live play.
    calculator
        .update_parts(
            &FrameInfo {
                frame_number: 2,
                time: 10.1,
                dt: 1.0 / 30.0,
                seconds_remaining: Some(290),
            },
            &active_gameplay,
            &PlayerFrameState {
                players: vec![missing_car(test_player(victim.clone(), 120.0, 120.0, pos))],
            },
            &FrameEventsState {
                active_demos: vec![DemoEventSample {
                    attacker: attacker.clone(),
                    victim: victim.clone(),
                }],
                demo_events: vec![demo_info(attacker, victim.clone(), 2, 10.1)],
                ..FrameEventsState::default()
            },
            &PlayerVerticalState::default(),
            &LivePlayState::active_play(),
        )
        .unwrap();

    // Frame 3: goal scored 1.2s later, before the 3s demo respawn arrives.
    calculator
        .update_parts(
            &FrameInfo {
                frame_number: 40,
                time: 11.3,
                dt: 1.0 / 30.0,
                seconds_remaining: Some(289),
            },
            &post_goal_gameplay,
            &PlayerFrameState {
                players: vec![missing_car(test_player(victim.clone(), 120.0, 120.0, pos))],
            },
            &FrameEventsState {
                goal_events: vec![GoalEvent {
                    time: 11.3,
                    frame: 40,
                    scoring_team_is_team_0: false,
                    player: None,
                    player_position: None,
                    team_zero_score: Some(0),
                    team_one_score: Some(1),
                }],
                ..FrameEventsState::default()
            },
            &PlayerVerticalState::default(),
            &LivePlayState::new(GameplayPhase::PostGoal),
        )
        .unwrap();

    // Frame 4: car is recreated for the next kickoff while still not in live play.
    calculator
        .update_parts(
            &FrameInfo {
                frame_number: 100,
                time: 23.0,
                dt: 1.0 / 30.0,
                seconds_remaining: Some(289),
            },
            &kickoff_spawn_gameplay,
            &PlayerFrameState {
                players: vec![test_player(
                    victim.clone(),
                    BOOST_KICKOFF_START_AMOUNT,
                    BOOST_KICKOFF_START_AMOUNT,
                    pos,
                )],
            },
            &FrameEventsState::default(),
            &PlayerVerticalState::default(),
            &LivePlayState::new(GameplayPhase::PostGoal),
        )
        .unwrap();

    // Frame 5: kickoff countdown finishes and live play resumes.
    calculator
        .update_parts(
            &FrameInfo {
                frame_number: 120,
                time: 27.0,
                dt: 1.0 / 30.0,
                seconds_remaining: Some(289),
            },
            &kickoff_live_gameplay,
            &PlayerFrameState {
                players: vec![test_player(
                    victim.clone(),
                    BOOST_KICKOFF_START_AMOUNT,
                    BOOST_KICKOFF_START_AMOUNT,
                    pos,
                )],
            },
            &FrameEventsState::default(),
            &PlayerVerticalState::default(),
            &LivePlayState::new(GameplayPhase::KickoffWaitingForTouch),
        )
        .unwrap();

    let respawns: Vec<_> = calculator
        .respawn_events()
        .iter()
        .filter(|event| event.player_id == victim)
        .collect();
    assert_eq!(
        respawns.len(),
        2,
        "expected initial + single kickoff respawn, got {respawns:?}"
    );
    assert!(
        respawns
            .iter()
            .all(|event| event.kind == RespawnKind::Kickoff),
        "goal before respawn should cancel pending demo respawn: {respawns:?}"
    );
    let stats = calculator.player_boost_stats_for(&victim);
    assert!(
        (stats.amount_respawned - 2.0 * BOOST_KICKOFF_START_AMOUNT).abs() < 1e-4,
        "expected {}, got {}",
        2.0 * BOOST_KICKOFF_START_AMOUNT,
        stats.amount_respawned
    );
}

#[test]
fn post_goal_demo_does_not_award_extra_demo_respawn_at_next_kickoff() {
    let mut calculator = BoostCalculator::new();
    let victim = PlayerId::Steam(203);
    let attacker = PlayerId::Steam(204);
    let pos = glam::Vec3::new(0.0, -2000.0, 17.0);
    let active_gameplay = GameplayState {
        ball_has_been_hit: Some(true),
        ..GameplayState::default()
    };
    let post_goal_gameplay = GameplayState {
        game_state: Some(GAME_STATE_GOAL_SCORED_REPLAY),
        ball_has_been_hit: Some(true),
        ..GameplayState::default()
    };
    let kickoff_spawn_gameplay = GameplayState {
        game_state: Some(GAME_STATE_KICKOFF_COUNTDOWN),
        ball_has_been_hit: Some(true),
        kickoff_countdown_time: Some(0),
        ..GameplayState::default()
    };
    let kickoff_live_gameplay = GameplayState {
        ball_has_been_hit: Some(false),
        kickoff_countdown_time: Some(0),
        ..GameplayState::default()
    };

    // Initial active play sample.
    calculator
        .update_parts(
            &FrameInfo {
                frame_number: 1,
                time: 10.0,
                dt: 1.0 / 30.0,
                seconds_remaining: Some(290),
            },
            &active_gameplay,
            &PlayerFrameState {
                players: vec![test_player(victim.clone(), 200.0, 200.0, pos)],
            },
            &FrameEventsState::default(),
            &PlayerVerticalState::default(),
            &LivePlayState::active_play(),
        )
        .unwrap();

    // Goal is scored.
    calculator
        .update_parts(
            &FrameInfo {
                frame_number: 10,
                time: 10.3,
                dt: 1.0 / 30.0,
                seconds_remaining: Some(290),
            },
            &post_goal_gameplay,
            &PlayerFrameState {
                players: vec![test_player(victim.clone(), 200.0, 200.0, pos)],
            },
            &FrameEventsState {
                goal_events: vec![GoalEvent {
                    time: 10.3,
                    frame: 10,
                    scoring_team_is_team_0: true,
                    player: None,
                    player_position: None,
                    team_zero_score: Some(1),
                    team_one_score: Some(0),
                }],
                ..FrameEventsState::default()
            },
            &PlayerVerticalState::default(),
            &LivePlayState::new(GameplayPhase::PostGoal),
        )
        .unwrap();

    // Post-goal demolition during celebration.
    calculator
        .update_parts(
            &FrameInfo {
                frame_number: 40,
                time: 11.7,
                dt: 1.0 / 30.0,
                seconds_remaining: Some(290),
            },
            &post_goal_gameplay,
            &PlayerFrameState {
                players: vec![missing_car(test_player(victim.clone(), 200.0, 200.0, pos))],
            },
            &FrameEventsState {
                active_demos: vec![DemoEventSample {
                    attacker: attacker.clone(),
                    victim: victim.clone(),
                }],
                demo_events: vec![demo_info(attacker, victim.clone(), 40, 11.7)],
                ..FrameEventsState::default()
            },
            &PlayerVerticalState::default(),
            &LivePlayState::new(GameplayPhase::PostGoal),
        )
        .unwrap();

    // Car recreated for kickoff before countdown finishes.
    calculator
        .update_parts(
            &FrameInfo {
                frame_number: 100,
                time: 22.0,
                dt: 1.0 / 30.0,
                seconds_remaining: Some(290),
            },
            &kickoff_spawn_gameplay,
            &PlayerFrameState {
                players: vec![test_player(
                    victim.clone(),
                    BOOST_KICKOFF_START_AMOUNT,
                    BOOST_KICKOFF_START_AMOUNT,
                    pos,
                )],
            },
            &FrameEventsState::default(),
            &PlayerVerticalState::default(),
            &LivePlayState::new(GameplayPhase::PostGoal),
        )
        .unwrap();

    // Kickoff goes live.
    calculator
        .update_parts(
            &FrameInfo {
                frame_number: 120,
                time: 26.0,
                dt: 1.0 / 30.0,
                seconds_remaining: Some(290),
            },
            &kickoff_live_gameplay,
            &PlayerFrameState {
                players: vec![test_player(
                    victim.clone(),
                    BOOST_KICKOFF_START_AMOUNT,
                    BOOST_KICKOFF_START_AMOUNT,
                    pos,
                )],
            },
            &FrameEventsState::default(),
            &PlayerVerticalState::default(),
            &LivePlayState::new(GameplayPhase::KickoffWaitingForTouch),
        )
        .unwrap();

    let respawns: Vec<_> = calculator
        .respawn_events()
        .iter()
        .filter(|event| event.player_id == victim)
        .collect();
    assert_eq!(
        respawns.len(),
        2,
        "expected initial + single kickoff respawn, got {respawns:?}"
    );
    assert!(
        respawns
            .iter()
            .all(|event| event.kind == RespawnKind::Kickoff),
        "post-goal demo should not award a demo respawn: {respawns:?}"
    );
}

#[test]
fn demo_respawn_lands_when_car_returns_at_three_seconds_even_with_high_pre_demo_boost() {
    let mut calculator = BoostCalculator::new();
    let victim = PlayerId::Steam(205);
    let attacker = PlayerId::Steam(206);
    let pos = glam::Vec3::new(0.0, -2000.0, 17.0);
    let active_gameplay = GameplayState {
        ball_has_been_hit: Some(true),
        ..GameplayState::default()
    };

    // Active play with pre-demo boost above 85 so respawn cannot be inferred from a boost increase.
    calculator
        .update_parts(
            &FrameInfo {
                frame_number: 1,
                time: 10.0,
                dt: 1.0 / 30.0,
                seconds_remaining: Some(290),
            },
            &active_gameplay,
            &PlayerFrameState {
                players: vec![test_player(victim.clone(), 160.0, 160.0, pos)],
            },
            &FrameEventsState::default(),
            &PlayerVerticalState::default(),
            &LivePlayState::active_play(),
        )
        .unwrap();

    // Demolished at t = 10.10: car disappears and active_demos marks victim demolished.
    calculator
        .update_parts(
            &FrameInfo {
                frame_number: 4,
                time: 10.10,
                dt: 1.0 / 30.0,
                seconds_remaining: Some(290),
            },
            &active_gameplay,
            &PlayerFrameState {
                players: vec![missing_car(test_player(victim.clone(), 160.0, 160.0, pos))],
            },
            &FrameEventsState {
                active_demos: vec![DemoEventSample {
                    attacker: attacker.clone(),
                    victim: victim.clone(),
                }],
                demo_events: vec![demo_info(attacker.clone(), victim.clone(), 4, 10.10)],
                ..FrameEventsState::default()
            },
            &PlayerVerticalState::default(),
            &LivePlayState::active_play(),
        )
        .unwrap();

    // Still demolished at t = 13.05 (2.95s elapsed).
    calculator
        .update_parts(
            &FrameInfo {
                frame_number: 92,
                time: 13.05,
                dt: 1.0 / 30.0,
                seconds_remaining: Some(287),
            },
            &active_gameplay,
            &PlayerFrameState {
                players: vec![missing_car(test_player(victim.clone(), 0.0, 160.0, pos))],
            },
            &FrameEventsState {
                active_demos: vec![DemoEventSample {
                    attacker,
                    victim: victim.clone(),
                }],
                ..FrameEventsState::default()
            },
            &PlayerVerticalState::default(),
            &LivePlayState::active_play(),
        )
        .unwrap();

    // Car respawns at t = 13.10 (3.00s after demo, before the 3.2s fallback window).
    calculator
        .update_parts(
            &FrameInfo {
                frame_number: 94,
                time: 13.10,
                dt: 1.0 / 30.0,
                seconds_remaining: Some(287),
            },
            &active_gameplay,
            &PlayerFrameState {
                players: vec![test_player(
                    victim.clone(),
                    BOOST_KICKOFF_START_AMOUNT,
                    BOOST_KICKOFF_START_AMOUNT,
                    pos,
                )],
            },
            &FrameEventsState::default(),
            &PlayerVerticalState::default(),
            &LivePlayState::active_play(),
        )
        .unwrap();

    let demo_respawns: Vec<_> = calculator
        .respawn_events()
        .iter()
        .filter(|event| event.player_id == victim && event.kind == RespawnKind::Demo)
        .collect();
    assert_eq!(
        demo_respawns.len(),
        1,
        "expected demo respawn on the exact frame the car returned, got {:?}",
        calculator.respawn_events()
    );
    assert_eq!(demo_respawns[0].frame, 94);
    assert!((demo_respawns[0].time - 13.10).abs() < 1e-5);
    let stats = calculator.player_boost_stats_for(&victim);
    assert!((stats.amount_respawned - 2.0 * BOOST_KICKOFF_START_AMOUNT).abs() < 1e-4);
}

#[test]
fn boost_drain_overshoot_snapback_to_kickoff_amount_is_not_a_demo_respawn() {
    let mut calculator = BoostCalculator::new();
    let player_id = PlayerId::Steam(207);
    let pos = glam::Vec3::new(0.0, -1000.0, 17.0);
    let active_gameplay = GameplayState {
        ball_has_been_hit: Some(true),
        ..GameplayState::default()
    };

    for (frame, time, boost, last_boost) in [
        (1, 1.0, 120.0, 120.0),
        (2, 1.05, 82.5, 120.0),
        (
            3,
            1.10,
            BOOST_KICKOFF_START_AMOUNT,
            BOOST_KICKOFF_START_AMOUNT,
        ),
    ] {
        calculator
            .update_parts(
                &FrameInfo {
                    frame_number: frame,
                    time,
                    dt: 0.05,
                    seconds_remaining: Some(299),
                },
                &active_gameplay,
                &PlayerFrameState {
                    players: vec![test_player(player_id.clone(), boost, last_boost, pos)],
                },
                &FrameEventsState::default(),
                &PlayerVerticalState::default(),
                &LivePlayState::active_play(),
            )
            .unwrap();
    }

    let demo_respawns: Vec<_> = calculator
        .respawn_events()
        .iter()
        .filter(|event| event.kind == RespawnKind::Demo)
        .collect();
    assert!(
        demo_respawns.is_empty(),
        "boost interpolation snap-back to 85 should not fabricate a demo respawn: {demo_respawns:?}"
    );
}
