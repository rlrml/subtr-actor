use super::*;

fn rigid_body_with_rotation(
    position: glam::Vec3,
    velocity: glam::Vec3,
    rotation: glam::Quat,
) -> boxcars::RigidBody {
    boxcars::RigidBody {
        sleeping: false,
        location: glam_to_vec(&position),
        rotation: glam_to_quat(&rotation),
        linear_velocity: Some(glam_to_vec(&velocity)),
        angular_velocity: Some(glam_to_vec(&glam::Vec3::ZERO)),
    }
}

fn rigid_body(position: glam::Vec3, velocity: glam::Vec3) -> boxcars::RigidBody {
    rigid_body_with_rotation(position, velocity, glam::Quat::IDENTITY)
}

fn player(player_id: PlayerId, is_team_0: bool, position: glam::Vec3, boost: f32) -> PlayerSample {
    player_with_velocity_and_rotation(
        player_id,
        is_team_0,
        position,
        glam::Vec3::ZERO,
        glam::Quat::IDENTITY,
        boost,
    )
}

fn player_with_velocity_and_rotation(
    player_id: PlayerId,
    is_team_0: bool,
    position: glam::Vec3,
    velocity: glam::Vec3,
    rotation: glam::Quat,
    boost: f32,
) -> PlayerSample {
    PlayerSample {
        player_id,
        is_team_0,
        hitbox: default_car_hitbox(),
        rigid_body: Some(rigid_body_with_rotation(position, velocity, rotation)),
        boost_amount: Some(boost),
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

fn boost_pickup(
    player_id: PlayerId,
    is_team_0: bool,
    frame: usize,
    time: f32,
    collected_amount: f32,
) -> BoostPickupEvent {
    boost_pickup_at(
        player_id,
        is_team_0,
        frame,
        time,
        collected_amount,
        BoostPickupPadType::Big,
        None,
    )
}

fn boost_pickup_at(
    player_id: PlayerId,
    is_team_0: bool,
    frame: usize,
    time: f32,
    collected_amount: f32,
    pad_type: BoostPickupPadType,
    player_position: Option<[f32; 3]>,
) -> BoostPickupEvent {
    BoostPickupEvent {
        frame,
        time,
        player_id,
        player_position,
        is_team_0,
        pad_type,
        field_half: BoostPickupFieldHalf::Own,
        activity: BoostPickupActivity::Active,
        detection: BoostPickupDetection::Both,
        pad_zone: Some(BoostPickupPadZone::Defensive),
        is_steal: false,
        collected_amount,
        overfill_amount: 0.0,
        boost_before: None,
        boost_after: None,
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

fn ball(y: f32) -> BallFrameState {
    ball_with_velocity(y, glam::Vec3::ZERO)
}

fn ball_with_velocity(y: f32, velocity: glam::Vec3) -> BallFrameState {
    ball_at(glam::Vec3::new(0.0, y, 92.0), velocity)
}

fn ball_at(position: glam::Vec3, velocity: glam::Vec3) -> BallFrameState {
    BallFrameState::Present(BallSample {
        rigid_body: rigid_body(position, velocity),
    })
}

fn touch(player: PlayerId, team_is_team_0: bool, frame: usize, time: f32) -> TouchEvent {
    TouchEvent {
        touch_id: None,
        time,
        frame,
        team_is_team_0,
        player: Some(player),
        player_position: None,
        closest_approach_distance: Some(0.0),
        contact_local_ball_position: None,
        contact_local_hitbox_point: None,
        contact_world_hitbox_point: None,
        dodge_contact: false,
    }
}

fn goal(scoring_team_is_team_0: bool, frame: usize, time: f32) -> GoalEvent {
    GoalEvent {
        time,
        frame,
        scoring_team_is_team_0,
        player: None,
        player_position: None,
        team_zero_score: None,
        team_one_score: None,
    }
}

fn speed_flip_event(player: PlayerId, is_team_0: bool, time: f32, frame: usize) -> SpeedFlipEvent {
    SpeedFlipEvent {
        time,
        frame,
        resolved_time: time + 0.25,
        resolved_frame: frame + 3,
        player,
        is_team_0,
        time_since_kickoff_start: time,
        start_position: [0.0, 0.0, 0.0],
        end_position: [0.0, 0.0, 0.0],
        start_speed: 900.0,
        max_speed: 1700.0,
        forward_speed_gain: 600.0,
        min_travel_alignment: 0.95,
        max_forward_deviation_degrees: 25.0,
        roll_sweep_degrees: 160.0,
        dodge_side_component: 0.8,
        confidence: 0.9,
        quality: None,
    }
}

#[test]
fn kickoff_goal_does_not_override_immediate_outcome() {
    let blue_taker = PlayerId::Steam(40);
    let orange_taker = PlayerId::Steam(41);
    let mut calculator = KickoffCalculator::new();

    calculator
        .update(
            &frame(0, 0.0),
            &GameplayState {
                ball_has_been_hit: Some(false),
                ..GameplayState::default()
            },
            &ball(0.0),
            &PlayerFrameState {
                players: vec![
                    player(
                        blue_taker.clone(),
                        true,
                        glam::Vec3::new(-2048.0, -2560.0, 17.0),
                        33.0,
                    ),
                    player(
                        orange_taker.clone(),
                        false,
                        glam::Vec3::new(2048.0, 2560.0, 17.0),
                        33.0,
                    ),
                ],
            },
            &TouchState::default(),
            &FrameEventsState::default(),
        )
        .unwrap();

    calculator
        .update(
            &frame(10, 1.0),
            &GameplayState {
                ball_has_been_hit: Some(true),
                ..GameplayState::default()
            },
            &ball(0.0),
            &PlayerFrameState::default(),
            &TouchState {
                touch_events: vec![touch(blue_taker, true, 10, 1.0)],
                ..TouchState::default()
            },
            &FrameEventsState::default(),
        )
        .unwrap();

    calculator
        .update(
            &frame(12, 1.2),
            &GameplayState {
                ball_has_been_hit: Some(true),
                ..GameplayState::default()
            },
            &ball(360.0),
            &PlayerFrameState::default(),
            &TouchState::default(),
            &FrameEventsState {
                goal_events: vec![goal(false, 12, 1.2)],
                ..FrameEventsState::default()
            },
        )
        .unwrap();

    calculator.finish();
    let event = calculator.events().last().unwrap();
    assert_eq!(event.outcome, KickoffOutcome::TeamZeroWin);
    assert_eq!(event.winning_team_is_team_0, Some(true));
    assert!(event.kickoff_goal);
    assert_eq!(event.scoring_team_is_team_0, Some(false));
    assert_eq!(
        event.kickoff_possession_outcome,
        KickoffPossessionOutcome::TeamOnePossession
    );
    assert_eq!(event.kickoff_possession_team_is_team_0, Some(false));
}

fn kickoff_event_with_resolution_ball(resolution_ball: BallFrameState) -> KickoffEvent {
    let blue_taker = PlayerId::Steam(50);
    let orange_taker = PlayerId::Steam(51);
    let mut calculator = KickoffCalculator::new();

    calculator
        .update(
            &frame(0, 0.0),
            &GameplayState {
                ball_has_been_hit: Some(false),
                ..GameplayState::default()
            },
            &ball(0.0),
            &PlayerFrameState {
                players: vec![
                    player(
                        blue_taker.clone(),
                        true,
                        glam::Vec3::new(-2048.0, -2560.0, 17.0),
                        33.0,
                    ),
                    player(
                        orange_taker.clone(),
                        false,
                        glam::Vec3::new(2048.0, 2560.0, 17.0),
                        33.0,
                    ),
                ],
            },
            &TouchState::default(),
            &FrameEventsState::default(),
        )
        .unwrap();

    calculator
        .update(
            &frame(10, 1.0),
            &GameplayState {
                ball_has_been_hit: Some(true),
                ..GameplayState::default()
            },
            &ball(0.0),
            &PlayerFrameState::default(),
            &TouchState {
                touch_events: vec![touch(blue_taker, true, 10, 1.0)],
                ..TouchState::default()
            },
            &FrameEventsState::default(),
        )
        .unwrap();

    calculator
        .update(
            &frame(35, 3.1),
            &GameplayState {
                ball_has_been_hit: Some(true),
                ..GameplayState::default()
            },
            &resolution_ball,
            &PlayerFrameState::default(),
            &TouchState::default(),
            &FrameEventsState::default(),
        )
        .unwrap();

    calculator.finish();
    calculator.events().last().unwrap().clone()
}

#[test]
fn kickoff_win_direction_follows_projected_ball() {
    // Ball sits just inside the orange half but is flying back toward blue's
    // net: the projection (400 - 2000 * 0.5 = -600) must hand the win to
    // team one instead of crediting the side the ball currently sits in.
    let event = kickoff_event_with_resolution_ball(ball_with_velocity(
        400.0,
        glam::Vec3::new(0.0, -2000.0, 0.0),
    ));
    assert_eq!(event.outcome, KickoffOutcome::TeamOneWin);
    assert_eq!(event.winning_team_is_team_0, Some(false));
    assert_eq!(event.win_strength, Some(600.0 / 5120.0));
    assert_eq!(event.win_strength_band, KickoffWinStrengthBand::Narrow);
}

#[test]
fn kickoff_win_strength_bands_scale_with_projected_depth() {
    // Projected 2600uu deep (1600 + 2000 * 0.5) is past half of the half-field.
    let event = kickoff_event_with_resolution_ball(ball_with_velocity(
        1600.0,
        glam::Vec3::new(0.0, 2000.0, 0.0),
    ));
    assert_eq!(event.outcome, KickoffOutcome::TeamZeroWin);
    assert_eq!(event.win_strength, Some(2600.0 / 5120.0));
    assert_eq!(event.win_strength_band, KickoffWinStrengthBand::Strong);

    // A stationary ball just off center stays neutral under the projection gate.
    let event = kickoff_event_with_resolution_ball(ball(250.0));
    assert_eq!(event.outcome, KickoffOutcome::Neutral);
    assert_eq!(event.win_strength, None);
    assert_eq!(event.win_strength_band, KickoffWinStrengthBand::Unknown);
}

#[test]
fn kickoff_records_movement_start_after_countdown() {
    let blue_taker = PlayerId::Steam(42);
    let orange_taker = PlayerId::Steam(43);
    let mut calculator = KickoffCalculator::new();

    calculator
        .update(
            &frame(0, 0.0),
            &GameplayState {
                game_state: Some(GAME_STATE_KICKOFF_COUNTDOWN),
                ball_has_been_hit: Some(false),
                kickoff_countdown_time: Some(3),
                ..GameplayState::default()
            },
            &ball(0.0),
            &PlayerFrameState {
                players: vec![
                    player(
                        blue_taker.clone(),
                        true,
                        glam::Vec3::new(-2048.0, -2560.0, 17.0),
                        33.0,
                    ),
                    player(
                        orange_taker.clone(),
                        false,
                        glam::Vec3::new(-2048.0, 2560.0, 17.0),
                        33.0,
                    ),
                ],
            },
            &TouchState::default(),
            &FrameEventsState::default(),
        )
        .unwrap();

    calculator
        .update(
            &frame(30, 3.0),
            &GameplayState {
                ball_has_been_hit: Some(false),
                kickoff_countdown_time: Some(0),
                ..GameplayState::default()
            },
            &ball(0.0),
            &PlayerFrameState::default(),
            &TouchState::default(),
            &FrameEventsState::default(),
        )
        .unwrap();

    calculator
        .update(
            &frame(40, 4.0),
            &GameplayState {
                ball_has_been_hit: Some(true),
                ..GameplayState::default()
            },
            &ball(320.0),
            &PlayerFrameState::default(),
            &TouchState {
                touch_events: vec![touch(blue_taker, true, 40, 4.0)],
                ..TouchState::default()
            },
            &FrameEventsState::default(),
        )
        .unwrap();

    calculator
        .update(
            &frame(60, 6.0),
            &GameplayState {
                ball_has_been_hit: Some(true),
                ..GameplayState::default()
            },
            &ball(420.0),
            &PlayerFrameState::default(),
            &TouchState::default(),
            &FrameEventsState::default(),
        )
        .unwrap();

    calculator.finish();
    let event = calculator.events().last().unwrap();
    assert_eq!(event.start_time, 0.0);
    assert_eq!(event.start_frame, 0);
    assert_eq!(event.live_action_start_time, Some(3.0));
    assert_eq!(event.live_action_start_frame, Some(30));
    assert_eq!(event.movement_start_time, 3.0);
    assert_eq!(event.movement_start_frame, 30);
}

/// On the opening kickoff of a match the engine reports
/// `ball_has_been_hit == None` (not `Some(false)`) until the first touch, so
/// the post-countdown window never registers as an active kickoff phase.
/// Movement start must still be captured at the "GO" moment rather than
/// falling back to the countdown's start, which inflated `time_to_ball` by
/// the full countdown.
#[test]
fn first_kickoff_records_movement_start_when_ball_has_been_hit_is_unset() {
    let blue_taker = PlayerId::Steam(44);
    let orange_taker = PlayerId::Steam(45);
    let mut calculator = KickoffCalculator::new();

    calculator
        .update(
            &frame(0, 0.0),
            &GameplayState {
                game_state: Some(GAME_STATE_KICKOFF_COUNTDOWN),
                ball_has_been_hit: None,
                kickoff_countdown_time: Some(3),
                ..GameplayState::default()
            },
            &ball(0.0),
            &PlayerFrameState {
                players: vec![
                    player(
                        blue_taker.clone(),
                        true,
                        glam::Vec3::new(-2048.0, -2560.0, 17.0),
                        33.0,
                    ),
                    player(
                        orange_taker.clone(),
                        false,
                        glam::Vec3::new(-2048.0, 2560.0, 17.0),
                        33.0,
                    ),
                ],
            },
            &TouchState::default(),
            &FrameEventsState::default(),
        )
        .unwrap();

    // Countdown over, but the opening kickoff still reports
    // `ball_has_been_hit: None` until the first touch.
    calculator
        .update(
            &frame(30, 3.0),
            &GameplayState {
                ball_has_been_hit: None,
                kickoff_countdown_time: Some(0),
                ..GameplayState::default()
            },
            &ball(0.0),
            &PlayerFrameState::default(),
            &TouchState::default(),
            &FrameEventsState::default(),
        )
        .unwrap();

    calculator
        .update(
            &frame(50, 5.0),
            &GameplayState {
                ball_has_been_hit: Some(true),
                ..GameplayState::default()
            },
            &ball(320.0),
            &PlayerFrameState::default(),
            &TouchState {
                touch_events: vec![touch(blue_taker, true, 50, 5.0)],
                ..TouchState::default()
            },
            &FrameEventsState::default(),
        )
        .unwrap();

    calculator
        .update(
            &frame(80, 8.0),
            &GameplayState {
                ball_has_been_hit: Some(true),
                ..GameplayState::default()
            },
            &ball(420.0),
            &PlayerFrameState::default(),
            &TouchState::default(),
            &FrameEventsState::default(),
        )
        .unwrap();

    calculator.finish();
    let event = calculator.events().last().unwrap();
    assert_eq!(event.movement_start_time, 3.0);
    assert_eq!(event.movement_start_frame, 30);
    assert_eq!(event.live_action_start_time, Some(3.0));
    assert_eq!(event.live_action_start_frame, Some(30));
    let taker = event.team_zero_taker.as_ref().unwrap();
    // time_to_ball is measured from "GO" (t=3.0) to the touch (t=5.0), not
    // from the countdown's start (t=0.0).
    assert_eq!(taker.time_to_ball, Some(2.0));
}

#[test]
fn kickoff_classifies_fake_and_missed_expected_takers() {
    let blue_taker = PlayerId::Steam(1);
    let blue_support = PlayerId::Steam(2);
    let orange_taker = PlayerId::Steam(3);
    let mut calculator = KickoffCalculator::new();

    calculator
        .update(
            &frame(0, 0.0),
            &GameplayState {
                ball_has_been_hit: Some(false),
                ..GameplayState::default()
            },
            &ball(0.0),
            &PlayerFrameState {
                players: vec![
                    player(
                        blue_taker.clone(),
                        true,
                        glam::Vec3::new(-2048.0, -2560.0, 17.0),
                        33.0,
                    ),
                    player(
                        blue_support.clone(),
                        true,
                        glam::Vec3::new(0.0, -4608.0, 17.0),
                        33.0,
                    ),
                    player(
                        orange_taker.clone(),
                        false,
                        glam::Vec3::new(2048.0, 2560.0, 17.0),
                        33.0,
                    ),
                ],
            },
            &TouchState::default(),
            &FrameEventsState::default(),
        )
        .unwrap();

    calculator
        .update(
            &frame(10, 1.0),
            &GameplayState {
                ball_has_been_hit: Some(true),
                ..GameplayState::default()
            },
            &ball(0.0),
            &PlayerFrameState::default(),
            &TouchState {
                touch_events: vec![touch(blue_support.clone(), true, 10, 1.0)],
                ..TouchState::default()
            },
            &FrameEventsState::default(),
        )
        .unwrap();

    calculator
        .update(
            &frame(35, 3.1),
            &GameplayState {
                ball_has_been_hit: Some(true),
                ..GameplayState::default()
            },
            &ball(1600.0),
            &PlayerFrameState {
                players: vec![
                    player(blue_taker.clone(), true, glam::Vec3::ZERO, 21.0),
                    player(blue_support.clone(), true, glam::Vec3::ZERO, 12.0),
                    player(orange_taker.clone(), false, glam::Vec3::ZERO, 28.0),
                ],
            },
            &TouchState::default(),
            &FrameEventsState::default(),
        )
        .unwrap();

    calculator.finish();
    let event = calculator.events().last().unwrap();
    assert_eq!(event.outcome, KickoffOutcome::TeamZeroWin);
    assert_eq!(event.win_strength, Some(0.3125));
    assert_eq!(event.win_strength_band, KickoffWinStrengthBand::Clear);
    assert_eq!(
        event.team_zero_taker.as_ref().map(|player| &player.player),
        Some(&blue_taker)
    );
    assert_eq!(
        event.team_one_taker.as_ref().map(|player| &player.player),
        Some(&orange_taker)
    );
    assert_eq!(event.team_zero_non_takers.len(), 1);
    assert_eq!(&event.team_zero_non_takers[0].player, &blue_support);
    assert!(event.team_one_non_takers.is_empty());

    let blue_taker_event = event.team_zero_taker.as_ref().unwrap();
    assert_eq!(blue_taker_event.player, blue_taker);
    assert_eq!(blue_taker_event.outcome, KickoffTakerOutcome::Fake);
    assert_eq!(blue_taker_event.boost_after, Some(21.0));

    let blue_support_event = &event.team_zero_non_takers[0];
    assert_eq!(blue_support_event.player, blue_support);
    assert_eq!(blue_support_event.first_touch_time, Some(1.0));
    assert_eq!(blue_support_event.boost_after, Some(12.0));
    // Spawned at (0, -4608), so the horizontal distance from field center is
    // exactly its |y|.
    assert_eq!(blue_support_event.start_distance_from_center, 4608.0);

    let orange_taker_event = event.team_one_taker.as_ref().unwrap();
    assert_eq!(orange_taker_event.player, orange_taker);
    assert_eq!(orange_taker_event.outcome, KickoffTakerOutcome::Missed);
}

#[test]
fn kickoff_classifies_support_players_as_cheating_or_going_for_boost() {
    let blue_taker = PlayerId::Steam(50);
    let blue_cheat = PlayerId::Steam(51);
    let orange_taker = PlayerId::Steam(52);
    let orange_boost = PlayerId::Steam(53);
    let mut calculator = KickoffCalculator::new();

    calculator
        .update(
            &frame(0, 0.0),
            &GameplayState {
                ball_has_been_hit: Some(false),
                ..GameplayState::default()
            },
            &ball(0.0),
            &PlayerFrameState {
                players: vec![
                    player(
                        blue_taker.clone(),
                        true,
                        glam::Vec3::new(-2048.0, -2560.0, 17.0),
                        33.0,
                    ),
                    player(
                        blue_cheat.clone(),
                        true,
                        glam::Vec3::new(0.0, -4608.0, 17.0),
                        33.0,
                    ),
                    player(
                        orange_taker.clone(),
                        false,
                        glam::Vec3::new(2048.0, 2560.0, 17.0),
                        33.0,
                    ),
                    player(
                        orange_boost.clone(),
                        false,
                        glam::Vec3::new(0.0, 4608.0, 17.0),
                        33.0,
                    ),
                ],
            },
            &TouchState::default(),
            &FrameEventsState::default(),
        )
        .unwrap();

    calculator
        .update_with_speed_flips(KickoffUpdateContext {
            first_touch_credit: None,
            reported_contacts: &[],
            frame: &frame(5, 0.5),
            gameplay: &GameplayState {
                ball_has_been_hit: Some(false),
                ..GameplayState::default()
            },
            ball: &ball(0.0),
            players: &PlayerFrameState {
                players: vec![
                    player(
                        blue_cheat.clone(),
                        true,
                        glam::Vec3::new(0.0, -3900.0, 17.0),
                        31.0,
                    ),
                    player(
                        orange_boost.clone(),
                        false,
                        glam::Vec3::new(3072.0, 4096.0, 17.0),
                        100.0,
                    ),
                ],
            },
            touch_state: &TouchState::default(),
            events: &FrameEventsState::default(),
            speed_flip_events: &[],
            boost_pickups: &[boost_pickup_at(
                orange_boost.clone(),
                false,
                5,
                0.5,
                67.0,
                BoostPickupPadType::Big,
                Some([3072.0, 4096.0, 73.0]),
            )],
        })
        .unwrap();

    calculator
        .update(
            &frame(10, 1.0),
            &GameplayState {
                ball_has_been_hit: Some(true),
                ..GameplayState::default()
            },
            &ball(0.0),
            &PlayerFrameState::default(),
            &TouchState {
                touch_events: vec![touch(blue_taker.clone(), true, 10, 1.0)],
                ..TouchState::default()
            },
            &FrameEventsState::default(),
        )
        .unwrap();

    calculator
        .update(
            &frame(35, 3.1),
            &GameplayState {
                ball_has_been_hit: Some(true),
                ..GameplayState::default()
            },
            &ball(360.0),
            &PlayerFrameState {
                players: vec![
                    player(blue_taker.clone(), true, glam::Vec3::ZERO, 20.0),
                    player(
                        blue_cheat.clone(),
                        true,
                        glam::Vec3::new(0.0, -3600.0, 17.0),
                        30.0,
                    ),
                    player(orange_taker.clone(), false, glam::Vec3::ZERO, 25.0),
                    player(
                        orange_boost.clone(),
                        false,
                        glam::Vec3::new(3072.0, 4096.0, 17.0),
                        100.0,
                    ),
                ],
            },
            &TouchState::default(),
            &FrameEventsState::default(),
        )
        .unwrap();

    calculator.finish();
    let event = calculator.events().last().unwrap();
    let blue_taker_event = event.team_zero_taker.as_ref().unwrap();
    assert_eq!(blue_taker_event.player, blue_taker);

    let blue_cheat_event = event
        .team_zero_non_takers
        .iter()
        .find(|player| player.player == blue_cheat)
        .unwrap();
    assert_eq!(
        blue_cheat_event.support_behavior,
        KickoffSupportBehavior::Cheat
    );

    let orange_boost_event = event
        .team_one_non_takers
        .iter()
        .find(|player| player.player == orange_boost)
        .unwrap();
    assert_eq!(
        orange_boost_event.support_behavior,
        KickoffSupportBehavior::GoForBoost
    );

    let mut stats = KickoffStatsAccumulator::new();
    stats.apply_event(event);
    assert_eq!(
        stats
            .player_stats()
            .get(&blue_cheat)
            .unwrap()
            .support_cheats,
        1
    );
    assert_eq!(
        stats
            .player_stats()
            .get(&orange_boost)
            .unwrap()
            .support_go_for_boosts,
        1
    );
}

#[test]
fn kickoff_support_boost_gain_without_boost_route_is_other() {
    let support = KickoffPlayerSnapshot {
        player: PlayerId::Epic("calemacar".to_owned()),
        is_team_0: false,
        start_position: [2048.0, 2560.0, 17.0],
        spawn_position: KickoffSpawnPosition::DiagonalLeft,
        start_boost: Some(85.0),
        first_touch_boost: None,
        first_touch_time: None,
        first_touch_frame: None,
        first_touch_contact: None,
        first_reported_contact: None,
        next_reported_contact: None,
        approach_trace: KickoffApproachTrace {
            min_boost: Some(85.0),
            last_position: Some([2100.0, 2200.0, 17.0]),
            previous_boost: Some(145.0),
            ..KickoffApproachTrace::default()
        },
    };

    assert_eq!(
        KickoffCalculator::classify_support_behavior(&support, false),
        Some(KickoffSupportBehavior::Other)
    );
}

#[test]
fn kickoff_support_go_for_boost_requires_immediate_own_back_big() {
    let support_id = PlayerId::Epic("support".to_owned());
    let support = KickoffPlayerSnapshot {
        player: support_id.clone(),
        is_team_0: false,
        start_position: [2048.0, 2560.0, 17.0],
        spawn_position: KickoffSpawnPosition::DiagonalLeft,
        start_boost: Some(85.0),
        first_touch_boost: None,
        first_touch_time: None,
        first_touch_frame: None,
        first_touch_contact: None,
        first_reported_contact: None,
        next_reported_contact: None,
        approach_trace: KickoffApproachTrace::default(),
    };
    let movement_start_time = 10.0;

    let own_back_big = boost_pickup_at(
        support_id.clone(),
        false,
        20,
        12.0,
        170.0,
        BoostPickupPadType::Big,
        Some([3072.0, 4096.0, 73.0]),
    );
    assert!(KickoffCalculator::is_immediate_own_back_big_pickup(
        &ArenaGeometry::STANDARD_SOCCAR,
        &support,
        &own_back_big,
        movement_start_time,
    ));

    let small_pad = boost_pickup_at(
        support_id.clone(),
        false,
        20,
        12.0,
        30.6,
        BoostPickupPadType::Small,
        Some([3072.0, 4096.0, 73.0]),
    );
    assert!(!KickoffCalculator::is_immediate_own_back_big_pickup(
        &ArenaGeometry::STANDARD_SOCCAR,
        &support,
        &small_pad,
        movement_start_time,
    ));

    let midfield_big = boost_pickup_at(
        support_id.clone(),
        false,
        20,
        12.0,
        170.0,
        BoostPickupPadType::Big,
        Some([3584.0, 0.0, 73.0]),
    );
    assert!(!KickoffCalculator::is_immediate_own_back_big_pickup(
        &ArenaGeometry::STANDARD_SOCCAR,
        &support,
        &midfield_big,
        movement_start_time,
    ));

    let late_back_big = boost_pickup_at(
        support_id,
        false,
        20,
        movement_start_time + KICKOFF_SUPPORT_BACK_BIG_MAX_SECONDS_AFTER_GO + 0.1,
        170.0,
        BoostPickupPadType::Big,
        Some([3072.0, 4096.0, 73.0]),
    );
    assert!(!KickoffCalculator::is_immediate_own_back_big_pickup(
        &ArenaGeometry::STANDARD_SOCCAR,
        &support,
        &late_back_big,
        movement_start_time,
    ));
}

#[test]
fn kickoff_hit_time_requires_a_matching_report_within_the_sample() {
    let frame = FrameInfo {
        dt: 0.033335,
        ..frame(102, 4.375942)
    };
    let hound = touch(
        PlayerId::SplitScreen(1),
        false,
        frame.frame_number,
        frame.time,
    );
    let report = |time| TouchEvent {
        time,
        ..hound.clone()
    };
    let mut events = FrameEventsState {
        touch_events: vec![
            report(4.33),
            TouchEvent {
                player: Some(PlayerId::SplitScreen(2)),
                ..report(4.345)
            },
            TouchEvent {
                team_is_team_0: true,
                ..report(4.346)
            },
            TouchEvent {
                frame: 101,
                ..report(4.347)
            },
        ],
        ..FrameEventsState::default()
    };
    assert_eq!(events.reported_touch_time(&frame, &hound), frame.time);
    events.touch_events.push(report(4.35094));
    assert_eq!(events.reported_touch_time(&frame, &hound), 4.35094);
}

#[test]
fn kickoff_tracks_first_touch_taker_delay_exit_velocity_and_follow_up() {
    let blue_taker = PlayerId::Steam(20);
    let orange_taker = PlayerId::Steam(21);
    let mut calculator = KickoffCalculator::new();

    calculator
        .update(
            &frame(0, 0.0),
            &GameplayState {
                ball_has_been_hit: Some(false),
                ..GameplayState::default()
            },
            &ball(0.0),
            &PlayerFrameState {
                players: vec![
                    player(
                        blue_taker.clone(),
                        true,
                        glam::Vec3::new(-2048.0, -2560.0, 17.0),
                        33.0,
                    ),
                    player(
                        orange_taker.clone(),
                        false,
                        glam::Vec3::new(2048.0, 2560.0, 17.0),
                        33.0,
                    ),
                ],
            },
            &TouchState::default(),
            &FrameEventsState::default(),
        )
        .unwrap();

    calculator
        .update(
            &frame(10, 1.0),
            &GameplayState {
                ball_has_been_hit: Some(true),
                ..GameplayState::default()
            },
            &ball(0.0),
            &PlayerFrameState::default(),
            &TouchState {
                touch_events: vec![touch(blue_taker.clone(), true, 10, 1.0)],
                ..TouchState::default()
            },
            &FrameEventsState::default(),
        )
        .unwrap();

    calculator
        .update(
            &frame(12, 1.15),
            &GameplayState {
                ball_has_been_hit: Some(true),
                ..GameplayState::default()
            },
            &ball(0.0),
            &PlayerFrameState::default(),
            &TouchState {
                touch_events: vec![touch(orange_taker.clone(), false, 12, 1.15)],
                ..TouchState::default()
            },
            &FrameEventsState::default(),
        )
        .unwrap();

    calculator
        .update(
            &frame(14, 1.4),
            &GameplayState {
                ball_has_been_hit: Some(true),
                ..GameplayState::default()
            },
            &ball(0.0),
            &PlayerFrameState::default(),
            &TouchState {
                touch_events: vec![touch(blue_taker.clone(), true, 14, 1.4)],
                ..TouchState::default()
            },
            &FrameEventsState::default(),
        )
        .unwrap();

    calculator
        .update(
            &frame(35, 3.1),
            &GameplayState {
                ball_has_been_hit: Some(true),
                ..GameplayState::default()
            },
            &ball_with_velocity(360.0, glam::Vec3::new(0.0, 500.0, 0.0)),
            &PlayerFrameState::default(),
            &TouchState::default(),
            &FrameEventsState::default(),
        )
        .unwrap();

    calculator.finish();
    let event = calculator.events().last().unwrap();
    assert_eq!(event.first_touch_player, Some(blue_taker.clone()));
    assert_eq!(event.first_touch_team_is_team_0, Some(true));
    assert_eq!(event.team_zero_taker_touch_time, Some(1.0));
    assert_eq!(event.team_zero_taker_touch_frame, Some(10));
    assert_eq!(event.team_one_taker_touch_time, Some(1.15));
    assert_eq!(event.team_one_taker_touch_frame, Some(12));
    assert!((event.taker_touch_delay_seconds.unwrap() - 0.15).abs() < 0.0001);
    assert_eq!(event.exit_velocity, Some([0.0, 500.0, 0.0]));
    assert_eq!(event.exit_speed, Some(500.0));
    assert_eq!(event.exit_y_velocity, Some(500.0));
    assert_eq!(event.first_follow_up_touch_time, None);
    assert_eq!(event.first_follow_up_touch_frame, None);
    assert_eq!(event.first_follow_up_touch_team_is_team_0, None);
    assert_eq!(event.first_follow_up_touch_player, None);
    assert_eq!(
        event.kickoff_possession_outcome,
        KickoffPossessionOutcome::TeamZeroPossession
    );
    assert_eq!(event.kickoff_possession_team_is_team_0, Some(true));
}

#[test]
fn kickoff_ball_direction_is_taker_relative() {
    let right_side_ball = ball_at(
        glam::Vec3::new(240.0, 0.0, 92.0),
        glam::Vec3::new(-500.0, 0.0, 0.0),
    );
    assert_eq!(
        KickoffCalculator::ball_direction(&ArenaGeometry::STANDARD_SOCCAR, &right_side_ball, true),
        KickoffBallDirection::Right
    );
    assert_eq!(
        KickoffCalculator::ball_direction(&ArenaGeometry::STANDARD_SOCCAR, &right_side_ball, false),
        KickoffBallDirection::Left
    );

    let centered_ball_moving_left = ball_at(
        glam::Vec3::new(0.0, 0.0, 92.0),
        glam::Vec3::new(-500.0, 0.0, 0.0),
    );
    assert_eq!(
        KickoffCalculator::ball_direction(
            &ArenaGeometry::STANDARD_SOCCAR,
            &centered_ball_moving_left,
            true
        ),
        KickoffBallDirection::Left
    );
    assert_eq!(
        KickoffCalculator::ball_direction(
            &ArenaGeometry::STANDARD_SOCCAR,
            &centered_ball_moving_left,
            false
        ),
        KickoffBallDirection::Right
    );
    assert_eq!(
        KickoffCalculator::ball_direction(&ArenaGeometry::STANDARD_SOCCAR, &ball(0.0), true),
        KickoffBallDirection::Center
    );
}

#[test]
fn kickoff_taker_tracks_time_to_ball_and_approach_boost_totals() {
    let blue_taker = PlayerId::Steam(24);
    let orange_taker = PlayerId::Steam(25);
    let mut calculator = KickoffCalculator::new();

    calculator
        .update(
            &frame(0, 0.0),
            &GameplayState {
                game_state: Some(GAME_STATE_KICKOFF_COUNTDOWN),
                ball_has_been_hit: Some(false),
                kickoff_countdown_time: Some(3),
                ..GameplayState::default()
            },
            &ball(0.0),
            &PlayerFrameState {
                players: vec![
                    player(
                        blue_taker.clone(),
                        true,
                        glam::Vec3::new(-2048.0, -2560.0, 17.0),
                        33.0,
                    ),
                    player(
                        orange_taker.clone(),
                        false,
                        glam::Vec3::new(2048.0, 2560.0, 17.0),
                        33.0,
                    ),
                ],
            },
            &TouchState::default(),
            &FrameEventsState::default(),
        )
        .unwrap();

    calculator
        .update(
            &frame(30, 3.0),
            &GameplayState {
                ball_has_been_hit: Some(false),
                kickoff_countdown_time: Some(0),
                ..GameplayState::default()
            },
            &ball(0.0),
            &PlayerFrameState {
                players: vec![
                    player(
                        blue_taker.clone(),
                        true,
                        glam::Vec3::new(-1200.0, -1700.0, 17.0),
                        30.0,
                    ),
                    player(
                        orange_taker.clone(),
                        false,
                        glam::Vec3::new(1200.0, 1700.0, 17.0),
                        32.0,
                    ),
                ],
            },
            &TouchState::default(),
            &FrameEventsState::default(),
        )
        .unwrap();

    // Blue ends the approach at 45 boost after dipping to 30: the gain back up
    // is a real pad pickup, delivered as a deduplicated BoostPickupEvent rather
    // than inferred from the gross boost-amount jump. boost_used is then the
    // balance start(33) + collected(15) - first_touch(45) = 3.
    calculator
        .update_with_speed_flips(KickoffUpdateContext {
            first_touch_credit: None,
            reported_contacts: &[],
            frame: &frame(35, 3.5),
            gameplay: &GameplayState {
                ball_has_been_hit: Some(true),
                ..GameplayState::default()
            },
            ball: &ball(0.0),
            players: &PlayerFrameState {
                players: vec![
                    player(blue_taker.clone(), true, glam::Vec3::ZERO, 45.0),
                    player(orange_taker.clone(), false, glam::Vec3::ZERO, 28.0),
                ],
            },
            touch_state: &TouchState {
                touch_events: vec![touch(blue_taker.clone(), true, 35, 3.5)],
                ..TouchState::default()
            },
            events: &FrameEventsState::default(),
            speed_flip_events: &[],
            boost_pickups: &[boost_pickup(blue_taker.clone(), true, 35, 3.5, 15.0)],
        })
        .unwrap();

    calculator
        .update(
            &frame(55, 5.5),
            &GameplayState {
                ball_has_been_hit: Some(true),
                ..GameplayState::default()
            },
            &ball(360.0),
            &PlayerFrameState {
                players: vec![player(blue_taker.clone(), true, glam::Vec3::ZERO, 10.0)],
            },
            &TouchState::default(),
            &FrameEventsState::default(),
        )
        .unwrap();

    calculator.finish();
    let event = calculator.events().last().unwrap();
    let blue_taker_event = event.team_zero_taker.as_ref().unwrap();
    assert_eq!(blue_taker_event.player, blue_taker);
    assert_eq!(blue_taker_event.time_to_ball, Some(0.5));
    // Collection comes from the deduplicated BoostPickupEvent during the
    // approach, not from summing per-frame boost deltas.
    assert_eq!(blue_taker_event.boost_collected, 15.0);
    // boost_used = start + collected - boost-at-contact.
    assert_eq!(
        blue_taker_event.boost_used,
        (33.0_f32 + 15.0 - 45.0).max(0.0)
    );
    // `boost_after` is sampled at contact (45.0 at frame 35), not at the
    // end-of-kickoff resolution frame (10.0 at frame 50). This keeps the
    // accounting consistent: start (33) + collected == used + after (45).
    assert_eq!(blue_taker_event.boost_after, Some(45.0));
}

#[test]
fn kickoff_taker_touch_delay_is_non_negative_when_team_one_touches_first() {
    let blue_taker = PlayerId::Steam(26);
    let orange_taker = PlayerId::Steam(27);
    let mut calculator = KickoffCalculator::new();

    calculator
        .update(
            &frame(0, 0.0),
            &GameplayState {
                ball_has_been_hit: Some(false),
                ..GameplayState::default()
            },
            &ball(0.0),
            &PlayerFrameState {
                players: vec![
                    player(
                        blue_taker.clone(),
                        true,
                        glam::Vec3::new(-2048.0, -2560.0, 17.0),
                        33.0,
                    ),
                    player(
                        orange_taker.clone(),
                        false,
                        glam::Vec3::new(2048.0, 2560.0, 17.0),
                        33.0,
                    ),
                ],
            },
            &TouchState::default(),
            &FrameEventsState::default(),
        )
        .unwrap();

    calculator
        .update(
            &frame(10, 1.0),
            &GameplayState {
                ball_has_been_hit: Some(true),
                ..GameplayState::default()
            },
            &ball(0.0),
            &PlayerFrameState::default(),
            &TouchState {
                touch_events: vec![touch(orange_taker.clone(), false, 10, 1.0)],
                ..TouchState::default()
            },
            &FrameEventsState::default(),
        )
        .unwrap();

    calculator
        .update(
            &frame(12, 1.2),
            &GameplayState {
                ball_has_been_hit: Some(true),
                ..GameplayState::default()
            },
            &ball(0.0),
            &PlayerFrameState::default(),
            &TouchState {
                touch_events: vec![touch(blue_taker.clone(), true, 12, 1.2)],
                ..TouchState::default()
            },
            &FrameEventsState::default(),
        )
        .unwrap();

    calculator
        .update(
            &frame(35, 3.1),
            &GameplayState {
                ball_has_been_hit: Some(true),
                ..GameplayState::default()
            },
            &ball(-360.0),
            &PlayerFrameState::default(),
            &TouchState::default(),
            &FrameEventsState::default(),
        )
        .unwrap();

    calculator.finish();
    let event = calculator.events().last().unwrap();
    assert_eq!(event.team_zero_taker_touch_time, Some(1.2));
    assert_eq!(event.team_one_taker_touch_time, Some(1.0));
    assert!((event.taker_touch_delay_seconds.unwrap() - 0.2).abs() < 0.0001);
}

#[test]
fn kickoff_waits_past_resolution_to_capture_first_follow_up_touch() {
    let blue_taker = PlayerId::Steam(44);
    let blue_support = PlayerId::Steam(45);
    let orange_taker = PlayerId::Steam(46);
    let mut calculator = KickoffCalculator::new();

    calculator
        .update(
            &frame(0, 0.0),
            &GameplayState {
                ball_has_been_hit: Some(false),
                ..GameplayState::default()
            },
            &ball(0.0),
            &PlayerFrameState {
                players: vec![
                    player(
                        blue_taker.clone(),
                        true,
                        glam::Vec3::new(-256.0, -3840.0, 17.0),
                        33.0,
                    ),
                    player(
                        blue_support.clone(),
                        true,
                        glam::Vec3::new(0.0, -4608.0, 17.0),
                        33.0,
                    ),
                    player(
                        orange_taker.clone(),
                        false,
                        glam::Vec3::new(256.0, 3840.0, 17.0),
                        33.0,
                    ),
                ],
            },
            &TouchState::default(),
            &FrameEventsState::default(),
        )
        .unwrap();

    calculator
        .update(
            &frame(10, 1.0),
            &GameplayState {
                ball_has_been_hit: Some(true),
                ..GameplayState::default()
            },
            &ball(0.0),
            &PlayerFrameState::default(),
            &TouchState {
                touch_events: vec![touch(blue_taker, true, 10, 1.0)],
                ..TouchState::default()
            },
            &FrameEventsState::default(),
        )
        .unwrap();

    calculator
        .update(
            &frame(12, 1.15),
            &GameplayState {
                ball_has_been_hit: Some(true),
                ..GameplayState::default()
            },
            &ball(0.0),
            &PlayerFrameState::default(),
            &TouchState {
                touch_events: vec![touch(orange_taker, false, 12, 1.15)],
                ..TouchState::default()
            },
            &FrameEventsState::default(),
        )
        .unwrap();

    calculator
        .update(
            &frame(26, 2.3),
            &GameplayState {
                ball_has_been_hit: Some(true),
                ..GameplayState::default()
            },
            &ball_with_velocity(-360.0, glam::Vec3::new(0.0, -500.0, 0.0)),
            &PlayerFrameState::default(),
            &TouchState::default(),
            &FrameEventsState::default(),
        )
        .unwrap();

    assert!(calculator.events().is_empty());

    calculator
        .update(
            &frame(31, 2.6),
            &GameplayState {
                ball_has_been_hit: Some(true),
                ..GameplayState::default()
            },
            &ball_with_velocity(360.0, glam::Vec3::new(0.0, 900.0, 0.0)),
            &PlayerFrameState::default(),
            &TouchState {
                touch_events: vec![touch(blue_support.clone(), true, 31, 2.6)],
                ..TouchState::default()
            },
            &FrameEventsState::default(),
        )
        .unwrap();

    calculator.finish();
    let event = calculator.events().last().unwrap();
    assert_eq!(event.outcome, KickoffOutcome::TeamOneWin);
    assert_eq!(event.exit_velocity, Some([0.0, -500.0, 0.0]));
    assert_eq!(event.first_follow_up_touch_time, Some(2.6));
    assert_eq!(event.first_follow_up_touch_frame, Some(31));
    assert_eq!(event.first_follow_up_touch_team_is_team_0, Some(true));
    assert_eq!(event.first_follow_up_touch_player, Some(blue_support));
    assert_eq!(
        event.kickoff_possession_outcome,
        KickoffPossessionOutcome::TeamZeroPossession
    );
    assert_eq!(event.kickoff_possession_team_is_team_0, Some(true));
}

#[test]
fn kickoff_without_follow_up_remains_contested_when_ball_resolution_is_neutral() {
    let blue_taker = PlayerId::Steam(42);
    let orange_taker = PlayerId::Steam(43);
    let mut calculator = KickoffCalculator::new();

    calculator
        .update(
            &frame(0, 0.0),
            &GameplayState {
                ball_has_been_hit: Some(false),
                ..GameplayState::default()
            },
            &ball(0.0),
            &PlayerFrameState {
                players: vec![
                    player(
                        blue_taker.clone(),
                        true,
                        glam::Vec3::new(-2048.0, -2560.0, 17.0),
                        33.0,
                    ),
                    player(
                        orange_taker,
                        false,
                        glam::Vec3::new(2048.0, 2560.0, 17.0),
                        33.0,
                    ),
                ],
            },
            &TouchState::default(),
            &FrameEventsState::default(),
        )
        .unwrap();

    calculator
        .update(
            &frame(10, 1.0),
            &GameplayState {
                ball_has_been_hit: Some(true),
                ..GameplayState::default()
            },
            &ball(0.0),
            &PlayerFrameState::default(),
            &TouchState {
                touch_events: vec![touch(blue_taker, true, 10, 1.0)],
                ..TouchState::default()
            },
            &FrameEventsState::default(),
        )
        .unwrap();

    calculator
        .update(
            &frame(35, 3.1),
            &GameplayState {
                ball_has_been_hit: Some(true),
                ..GameplayState::default()
            },
            &ball(0.0),
            &PlayerFrameState::default(),
            &TouchState::default(),
            &FrameEventsState::default(),
        )
        .unwrap();

    calculator.finish();
    let event = calculator.events().last().unwrap();
    assert_eq!(event.first_follow_up_touch_time, None);
    assert_eq!(
        event.kickoff_possession_outcome,
        KickoffPossessionOutcome::Contested
    );
    assert_eq!(event.kickoff_possession_team_is_team_0, None);
}

#[test]
fn kickoff_follow_up_clean_possession_uses_unchallenged_touch_sequence() {
    let blue_taker = PlayerId::Steam(22);
    let orange_taker = PlayerId::Steam(23);
    let orange_support = PlayerId::Steam(230);
    let mut calculator = KickoffCalculator::new();

    calculator
        .update(
            &frame(0, 0.0),
            &GameplayState {
                ball_has_been_hit: Some(false),
                ..GameplayState::default()
            },
            &ball(0.0),
            &PlayerFrameState {
                players: vec![
                    player(
                        blue_taker.clone(),
                        true,
                        glam::Vec3::new(-2048.0, -2560.0, 17.0),
                        33.0,
                    ),
                    player(
                        orange_taker.clone(),
                        false,
                        glam::Vec3::new(2048.0, 2560.0, 17.0),
                        33.0,
                    ),
                    player(
                        orange_support.clone(),
                        false,
                        glam::Vec3::new(0.0, 4608.0, 17.0),
                        33.0,
                    ),
                ],
            },
            &TouchState::default(),
            &FrameEventsState::default(),
        )
        .unwrap();

    calculator
        .update(
            &frame(10, 1.0),
            &GameplayState {
                ball_has_been_hit: Some(true),
                ..GameplayState::default()
            },
            &ball(0.0),
            &PlayerFrameState::default(),
            &TouchState {
                touch_events: vec![touch(blue_taker.clone(), true, 10, 1.0)],
                ..TouchState::default()
            },
            &FrameEventsState::default(),
        )
        .unwrap();

    calculator
        .update(
            &frame(12, 1.15),
            &GameplayState {
                ball_has_been_hit: Some(true),
                ..GameplayState::default()
            },
            &ball(0.0),
            &PlayerFrameState::default(),
            &TouchState {
                touch_events: vec![touch(orange_taker.clone(), false, 12, 1.15)],
                ..TouchState::default()
            },
            &FrameEventsState::default(),
        )
        .unwrap();

    calculator
        .update(
            &frame(13, 1.2),
            &GameplayState {
                ball_has_been_hit: Some(true),
                ..GameplayState::default()
            },
            &ball(0.0),
            &PlayerFrameState::default(),
            &TouchState {
                touch_events: vec![touch(orange_support.clone(), false, 13, 1.2)],
                ..TouchState::default()
            },
            &FrameEventsState::default(),
        )
        .unwrap();

    calculator
        .update(
            &frame(14, 1.35),
            &GameplayState {
                ball_has_been_hit: Some(true),
                ..GameplayState::default()
            },
            &ball(0.0),
            &PlayerFrameState::default(),
            &TouchState {
                touch_events: vec![touch(orange_taker.clone(), false, 14, 1.35)],
                ..TouchState::default()
            },
            &FrameEventsState::default(),
        )
        .unwrap();

    calculator
        .update(
            &frame(18, 1.8),
            &GameplayState {
                ball_has_been_hit: Some(true),
                ..GameplayState::default()
            },
            &ball(0.0),
            &PlayerFrameState::default(),
            &TouchState {
                touch_events: vec![touch(orange_taker.clone(), false, 18, 1.8)],
                ..TouchState::default()
            },
            &FrameEventsState::default(),
        )
        .unwrap();

    calculator
        .update(
            &frame(35, 3.1),
            &GameplayState {
                ball_has_been_hit: Some(true),
                ..GameplayState::default()
            },
            &ball(360.0),
            &PlayerFrameState::default(),
            &TouchState::default(),
            &FrameEventsState::default(),
        )
        .unwrap();

    calculator.finish();
    let event = calculator.events().last().unwrap();
    assert_eq!(event.outcome, KickoffOutcome::TeamZeroWin);
    assert_eq!(event.first_follow_up_touch_time, Some(1.2));
    assert_eq!(event.first_follow_up_touch_frame, Some(13));
    assert_eq!(event.first_follow_up_touch_team_is_team_0, Some(false));
    assert_eq!(event.first_follow_up_touch_player, Some(orange_support));
    assert_eq!(
        event.kickoff_possession_outcome,
        KickoffPossessionOutcome::TeamOnePossession
    );
    assert_eq!(event.kickoff_possession_team_is_team_0, Some(false));
}

#[test]
fn kickoff_goal_preserves_actual_follow_up_contest() {
    let blue_taker = PlayerId::Steam(220);
    let orange_taker = PlayerId::Steam(221);
    let orange_support = PlayerId::Steam(222);
    let mut calculator = KickoffCalculator::new();

    calculator
        .update(
            &frame(0, 0.0),
            &GameplayState {
                ball_has_been_hit: Some(false),
                ..GameplayState::default()
            },
            &ball(0.0),
            &PlayerFrameState {
                players: vec![
                    player(
                        blue_taker.clone(),
                        true,
                        glam::Vec3::new(-2048.0, -2560.0, 17.0),
                        33.0,
                    ),
                    player(
                        orange_taker.clone(),
                        false,
                        glam::Vec3::new(2048.0, 2560.0, 17.0),
                        33.0,
                    ),
                    player(
                        orange_support.clone(),
                        false,
                        glam::Vec3::new(0.0, 4608.0, 17.0),
                        33.0,
                    ),
                ],
            },
            &TouchState::default(),
            &FrameEventsState::default(),
        )
        .unwrap();

    calculator
        .update(
            &frame(10, 1.0),
            &GameplayState {
                ball_has_been_hit: Some(true),
                ..GameplayState::default()
            },
            &ball(0.0),
            &PlayerFrameState::default(),
            &TouchState {
                touch_events: vec![touch(blue_taker.clone(), true, 10, 1.0)],
                ..TouchState::default()
            },
            &FrameEventsState::default(),
        )
        .unwrap();

    calculator
        .update(
            &frame(12, 1.15),
            &GameplayState {
                ball_has_been_hit: Some(true),
                ..GameplayState::default()
            },
            &ball(0.0),
            &PlayerFrameState::default(),
            &TouchState {
                touch_events: vec![touch(orange_taker.clone(), false, 12, 1.15)],
                ..TouchState::default()
            },
            &FrameEventsState::default(),
        )
        .unwrap();

    calculator
        .update(
            &frame(13, 1.2),
            &GameplayState {
                ball_has_been_hit: Some(true),
                ..GameplayState::default()
            },
            &ball(0.0),
            &PlayerFrameState::default(),
            &TouchState {
                touch_events: vec![touch(orange_support.clone(), false, 13, 1.2)],
                ..TouchState::default()
            },
            &FrameEventsState::default(),
        )
        .unwrap();

    calculator
        .update(
            &frame(15, 1.4),
            &GameplayState {
                ball_has_been_hit: Some(true),
                ..GameplayState::default()
            },
            &ball(0.0),
            &PlayerFrameState::default(),
            &TouchState {
                touch_events: vec![touch(blue_taker.clone(), true, 15, 1.4)],
                ..TouchState::default()
            },
            &FrameEventsState::default(),
        )
        .unwrap();

    calculator
        .update(
            &frame(16, 1.6),
            &GameplayState {
                ball_has_been_hit: Some(true),
                ..GameplayState::default()
            },
            &ball(360.0),
            &PlayerFrameState::default(),
            &TouchState::default(),
            &FrameEventsState {
                goal_events: vec![goal(false, 16, 1.6)],
                ..FrameEventsState::default()
            },
        )
        .unwrap();

    calculator.finish();
    let event = calculator.events().last().unwrap();
    assert!(event.kickoff_goal);
    assert_eq!(event.scoring_team_is_team_0, Some(false));
    assert_eq!(event.first_follow_up_touch_time, Some(1.2));
    assert_eq!(event.first_follow_up_touch_team_is_team_0, Some(false));
    assert_eq!(
        event.kickoff_possession_outcome,
        KickoffPossessionOutcome::Contested
    );
    assert_eq!(event.kickoff_possession_team_is_team_0, None);
}

#[test]
fn kickoff_possession_outcome_tracks_team_advantage_before_late_challenge() {
    let blue_taker = PlayerId::Steam(28);
    let orange_taker = PlayerId::Steam(29);
    let mut calculator = KickoffCalculator::new();

    calculator
        .update(
            &frame(0, 0.0),
            &GameplayState {
                ball_has_been_hit: Some(false),
                ..GameplayState::default()
            },
            &ball(0.0),
            &PlayerFrameState {
                players: vec![
                    player(
                        blue_taker.clone(),
                        true,
                        glam::Vec3::new(-2048.0, -2560.0, 17.0),
                        33.0,
                    ),
                    player(
                        orange_taker.clone(),
                        false,
                        glam::Vec3::new(2048.0, 2560.0, 17.0),
                        33.0,
                    ),
                ],
            },
            &TouchState::default(),
            &FrameEventsState::default(),
        )
        .unwrap();

    calculator
        .update(
            &frame(10, 1.0),
            &GameplayState {
                ball_has_been_hit: Some(true),
                ..GameplayState::default()
            },
            &ball(0.0),
            &PlayerFrameState::default(),
            &TouchState {
                touch_events: vec![touch(blue_taker.clone(), true, 10, 1.0)],
                ..TouchState::default()
            },
            &FrameEventsState::default(),
        )
        .unwrap();

    calculator
        .update(
            &frame(12, 1.15),
            &GameplayState {
                ball_has_been_hit: Some(true),
                ..GameplayState::default()
            },
            &ball(0.0),
            &PlayerFrameState::default(),
            &TouchState {
                touch_events: vec![touch(orange_taker.clone(), false, 12, 1.15)],
                ..TouchState::default()
            },
            &FrameEventsState::default(),
        )
        .unwrap();

    calculator
        .update(
            &frame(18, 1.6),
            &GameplayState {
                ball_has_been_hit: Some(true),
                ..GameplayState::default()
            },
            &ball(0.0),
            &PlayerFrameState::default(),
            &TouchState {
                touch_events: vec![touch(orange_taker.clone(), false, 18, 1.6)],
                ..TouchState::default()
            },
            &FrameEventsState::default(),
        )
        .unwrap();

    calculator
        .update(
            &frame(21, 2.05),
            &GameplayState {
                ball_has_been_hit: Some(true),
                ..GameplayState::default()
            },
            &ball(0.0),
            &PlayerFrameState::default(),
            &TouchState {
                touch_events: vec![touch(blue_taker.clone(), true, 21, 2.05)],
                ..TouchState::default()
            },
            &FrameEventsState::default(),
        )
        .unwrap();

    calculator
        .update(
            &frame(35, 3.1),
            &GameplayState {
                ball_has_been_hit: Some(true),
                ..GameplayState::default()
            },
            &ball(360.0),
            &PlayerFrameState::default(),
            &TouchState::default(),
            &FrameEventsState::default(),
        )
        .unwrap();

    calculator.finish();
    let event = calculator.events().last().unwrap();
    assert_eq!(event.first_follow_up_touch_time, Some(1.6));
    assert_eq!(event.first_follow_up_touch_frame, Some(18));
    assert_eq!(event.first_follow_up_touch_team_is_team_0, Some(false));
    assert_eq!(event.first_follow_up_touch_player, Some(orange_taker));
    assert_eq!(
        event.kickoff_possession_outcome,
        KickoffPossessionOutcome::TeamOneAdvantage
    );
    assert_eq!(event.kickoff_possession_team_is_team_0, Some(false));
}

#[test]
fn kickoff_uses_speed_flip_events_as_approach_source_of_truth() {
    let blue_taker = PlayerId::Steam(24);
    let orange_taker = PlayerId::Steam(25);
    let speed_flip = speed_flip_event(blue_taker.clone(), true, 0.4, 4);
    let mut calculator = KickoffCalculator::new();

    calculator
        .update_with_speed_flips(KickoffUpdateContext {
            first_touch_credit: None,
            reported_contacts: &[],
            frame: &frame(0, 0.0),
            gameplay: &GameplayState {
                ball_has_been_hit: Some(false),
                ..GameplayState::default()
            },
            ball: &ball(0.0),
            players: &PlayerFrameState {
                players: vec![
                    player(
                        blue_taker.clone(),
                        true,
                        glam::Vec3::new(-2048.0, -2560.0, 17.0),
                        33.0,
                    ),
                    player(
                        orange_taker.clone(),
                        false,
                        glam::Vec3::new(2048.0, 2560.0, 17.0),
                        33.0,
                    ),
                ],
            },
            touch_state: &TouchState::default(),
            events: &FrameEventsState::default(),
            speed_flip_events: std::slice::from_ref(&speed_flip),
            boost_pickups: &[],
        })
        .unwrap();

    calculator
        .update_with_speed_flips(KickoffUpdateContext {
            first_touch_credit: None,
            reported_contacts: &[],
            frame: &frame(10, 1.0),
            gameplay: &GameplayState {
                ball_has_been_hit: Some(true),
                ..GameplayState::default()
            },
            ball: &ball(0.0),
            players: &PlayerFrameState::default(),
            touch_state: &TouchState {
                touch_events: vec![touch(blue_taker.clone(), true, 10, 1.0)],
                ..TouchState::default()
            },
            events: &FrameEventsState::default(),
            speed_flip_events: std::slice::from_ref(&speed_flip),
            boost_pickups: &[],
        })
        .unwrap();

    calculator
        .update_with_speed_flips(KickoffUpdateContext {
            first_touch_credit: None,
            reported_contacts: &[],
            frame: &frame(35, 3.1),
            gameplay: &GameplayState {
                ball_has_been_hit: Some(true),
                ..GameplayState::default()
            },
            ball: &ball(360.0),
            players: &PlayerFrameState::default(),
            touch_state: &TouchState::default(),
            events: &FrameEventsState::default(),
            speed_flip_events: std::slice::from_ref(&speed_flip),
            boost_pickups: &[],
        })
        .unwrap();

    calculator.finish();
    let event = calculator.events().last().unwrap();
    let blue_taker_event = event.team_zero_taker.as_ref().unwrap();
    assert_eq!(blue_taker_event.player, blue_taker);
    assert_eq!(blue_taker_event.approach, KickoffApproach::SpeedFlip);
    assert_eq!(
        blue_taker_event.approach_flip_direction,
        KickoffFlipDirection::Right
    );
}

#[test]
fn kickoff_classifies_known_taker_approaches() {
    let speed_flip = KickoffPlayerSnapshot {
        player: PlayerId::Steam(30),
        is_team_0: true,
        start_position: [-2048.0, -2560.0, 17.0],
        spawn_position: KickoffSpawnPosition::DiagonalLeft,
        start_boost: Some(33.0),
        first_touch_boost: Some(20.0),
        first_touch_time: Some(1.0),
        first_touch_frame: Some(10),
        first_touch_contact: None,
        first_reported_contact: None,
        next_reported_contact: None,
        approach_trace: KickoffApproachTrace {
            boost_active_sample_count: 3,
            first_dodge_time: Some(0.35),
            first_dodge_frame: Some(4),
            first_dodge_forward_component: Some(0.55),
            first_dodge_side_component: Some(0.75),
            max_speed: 1700.0,
            min_boost: Some(20.0),
            ..KickoffApproachTrace::default()
        },
    };
    assert_eq!(
        KickoffCalculator::classify_approach(
            &speed_flip,
            KickoffTakerOutcome::Touched,
            Some(20.0),
            true,
        ),
        KickoffApproach::SpeedFlip
    );

    assert_eq!(
        KickoffCalculator::classify_approach(
            &speed_flip,
            KickoffTakerOutcome::Touched,
            Some(20.0),
            false,
        ),
        KickoffApproach::DiagonalFlip
    );
    assert_eq!(
        KickoffCalculator::approach_flip_direction(
            &speed_flip,
            KickoffApproach::DiagonalFlip,
            None,
        ),
        KickoffFlipDirection::Right
    );

    let front_flip = KickoffPlayerSnapshot {
        approach_trace: KickoffApproachTrace {
            first_dodge_time: Some(0.35),
            first_dodge_frame: Some(4),
            first_dodge_forward_component: Some(0.8),
            first_dodge_side_component: Some(0.1),
            max_speed: 1200.0,
            ..KickoffApproachTrace::default()
        },
        ..speed_flip.clone()
    };
    assert_eq!(
        KickoffCalculator::classify_approach(
            &front_flip,
            KickoffTakerOutcome::Touched,
            Some(28.0),
            false,
        ),
        KickoffApproach::FrontFlip
    );
    assert_eq!(
        KickoffCalculator::approach_flip_direction(&front_flip, KickoffApproach::FrontFlip, None),
        KickoffFlipDirection::NotApplicable
    );

    let left_diagonal_flip = KickoffPlayerSnapshot {
        approach_trace: KickoffApproachTrace {
            first_dodge_time: Some(0.35),
            first_dodge_frame: Some(4),
            first_dodge_forward_component: Some(0.55),
            first_dodge_side_component: Some(-0.75),
            max_speed: 1200.0,
            ..KickoffApproachTrace::default()
        },
        ..speed_flip.clone()
    };
    assert_eq!(
        KickoffCalculator::classify_approach(
            &left_diagonal_flip,
            KickoffTakerOutcome::Touched,
            Some(28.0),
            false,
        ),
        KickoffApproach::DiagonalFlip
    );
    assert_eq!(
        KickoffCalculator::approach_flip_direction(
            &left_diagonal_flip,
            KickoffApproach::DiagonalFlip,
            None,
        ),
        KickoffFlipDirection::Left
    );

    let contact_flip = KickoffPlayerSnapshot {
        approach_trace: KickoffApproachTrace {
            boost_active_sample_count: 4,
            first_dodge_time: Some(0.85),
            first_dodge_frame: Some(8),
            first_dodge_forward_component: Some(0.55),
            first_dodge_side_component: Some(0.75),
            min_boost: Some(18.0),
            ..KickoffApproachTrace::default()
        },
        ..speed_flip.clone()
    };
    assert_eq!(
        KickoffCalculator::classify_approach(
            &contact_flip,
            KickoffTakerOutcome::Touched,
            Some(18.0),
            false,
        ),
        KickoffApproach::BoostIntoBall
    );

    let boost_into_ball = KickoffPlayerSnapshot {
        first_touch_time: Some(0.95),
        first_touch_frame: Some(9),
        approach_trace: KickoffApproachTrace {
            boost_active_sample_count: 4,
            min_boost: Some(18.0),
            max_speed: 1100.0,
            ..KickoffApproachTrace::default()
        },
        ..speed_flip.clone()
    };
    assert_eq!(
        KickoffCalculator::classify_approach(
            &boost_into_ball,
            KickoffTakerOutcome::Touched,
            Some(18.0),
            false,
        ),
        KickoffApproach::BoostIntoBall
    );

    let missed_diagonal_flip = KickoffPlayerSnapshot {
        first_touch_time: None,
        first_touch_frame: None,
        approach_trace: KickoffApproachTrace {
            boost_active_sample_count: 3,
            first_dodge_time: Some(0.35),
            first_dodge_frame: Some(4),
            first_dodge_forward_component: Some(0.55),
            first_dodge_side_component: Some(0.75),
            min_boost: Some(20.0),
            last_position: Some([-800.0, -1000.0, 17.0]),
            ..KickoffApproachTrace::default()
        },
        ..speed_flip.clone()
    };
    assert_eq!(
        KickoffCalculator::classify_approach(
            &missed_diagonal_flip,
            KickoffTakerOutcome::Missed,
            Some(20.0),
            false,
        ),
        KickoffApproach::DiagonalFlip
    );

    let missed_boost_into_ball = KickoffPlayerSnapshot {
        first_touch_time: None,
        first_touch_frame: None,
        approach_trace: KickoffApproachTrace {
            boost_active_sample_count: 4,
            min_boost: Some(20.0),
            last_position: Some([-800.0, -1000.0, 17.0]),
            ..KickoffApproachTrace::default()
        },
        ..speed_flip.clone()
    };
    assert_eq!(
        KickoffCalculator::classify_approach(
            &missed_boost_into_ball,
            KickoffTakerOutcome::Missed,
            Some(116.0),
            false,
        ),
        KickoffApproach::BoostIntoBall
    );

    let fake_go_for_boost = KickoffPlayerSnapshot {
        first_touch_time: None,
        first_touch_frame: None,
        approach_trace: KickoffApproachTrace {
            boost_active_sample_count: 1,
            min_boost: Some(26.0),
            last_position: Some([-2560.0, -3584.0, 17.0]),
            ..KickoffApproachTrace::default()
        },
        ..speed_flip
    };
    assert_eq!(
        KickoffCalculator::classify_approach(
            &fake_go_for_boost,
            KickoffTakerOutcome::Fake,
            Some(26.0),
            false,
        ),
        KickoffApproach::FakeGoForBoost
    );
}

#[test]
fn kickoff_first_dodge_direction_is_not_overwritten_by_later_dodges() {
    let player_id = PlayerId::Steam(10);
    let mut trace = KickoffApproachTrace::default();

    let player_at = |velocity: glam::Vec3, dodge_active: bool| {
        let mut sample = player(player_id.clone(), true, glam::Vec3::ZERO, 33.0);
        sample.rigid_body = Some(rigid_body(glam::Vec3::ZERO, velocity));
        sample.dodge_active = dodge_active;
        sample
    };

    // Identity rotation: nose is +X, right is +Y. Establish previous velocity,
    // then dodge sideways (+Y delta), release, then dodge forward (+X delta)
    // as happens when the taker flips again into the ball at first touch.
    KickoffCalculator::observe_player_approach(
        &mut trace,
        &frame(1, 0.1),
        &player_at(glam::Vec3::new(500.0, 0.0, 0.0), false),
    );
    KickoffCalculator::observe_player_approach(
        &mut trace,
        &frame(2, 0.2),
        &player_at(glam::Vec3::new(500.0, 600.0, 0.0), true),
    );
    KickoffCalculator::observe_player_approach(
        &mut trace,
        &frame(3, 0.3),
        &player_at(glam::Vec3::new(500.0, 600.0, 0.0), false),
    );
    KickoffCalculator::observe_player_approach(
        &mut trace,
        &frame(4, 0.4),
        &player_at(glam::Vec3::new(1100.0, 600.0, 0.0), true),
    );

    assert_eq!(trace.first_dodge_time, Some(0.2));
    assert_eq!(trace.first_dodge_frame, Some(2));
    let forward = trace.first_dodge_forward_component.expect("forward set");
    let side = trace.first_dodge_side_component.expect("side set");
    assert!(
        forward.abs() < 0.01 && (side - 1.0).abs() < 0.01,
        "components should describe the first (sideways) dodge, got \
         forward={forward} side={side}"
    );
}

#[test]
fn kickoff_tie_breaks_expected_taker_by_actual_touch_then_left_goes() {
    let left_player = PlayerId::Steam(10);
    let right_player = PlayerId::Steam(11);
    let orange_player = PlayerId::Steam(12);
    let mut calculator = KickoffCalculator::new();

    calculator
        .update(
            &frame(0, 0.0),
            &GameplayState {
                ball_has_been_hit: Some(false),
                ..GameplayState::default()
            },
            &ball(0.0),
            &PlayerFrameState {
                players: vec![
                    player(
                        left_player.clone(),
                        true,
                        glam::Vec3::new(-2048.0, -2560.0, 17.0),
                        33.0,
                    ),
                    player(
                        right_player.clone(),
                        true,
                        glam::Vec3::new(2048.0, -2560.0, 17.0),
                        33.0,
                    ),
                    player(
                        orange_player.clone(),
                        false,
                        glam::Vec3::new(2048.0, 2560.0, 17.0),
                        33.0,
                    ),
                ],
            },
            &TouchState::default(),
            &FrameEventsState::default(),
        )
        .unwrap();

    calculator
        .update(
            &frame(10, 1.0),
            &GameplayState {
                ball_has_been_hit: Some(true),
                ..GameplayState::default()
            },
            &ball(0.0),
            &PlayerFrameState::default(),
            &TouchState {
                touch_events: vec![touch(right_player.clone(), true, 10, 1.0)],
                ..TouchState::default()
            },
            &FrameEventsState::default(),
        )
        .unwrap();

    calculator
        .update(
            &frame(35, 3.1),
            &GameplayState {
                ball_has_been_hit: Some(true),
                ..GameplayState::default()
            },
            &ball(360.0),
            &PlayerFrameState::default(),
            &TouchState::default(),
            &FrameEventsState::default(),
        )
        .unwrap();

    calculator.finish();
    let event = calculator.events().last().unwrap();
    assert_eq!(
        event.team_zero_taker.as_ref().map(|player| &player.player),
        Some(&right_player)
    );
    assert!(
        event
            .team_zero_non_takers
            .iter()
            .any(|player| player.player == left_player)
    );

    let left_goes_index = KickoffCalculator::expected_taker_by_team(
        &[
            KickoffPlayerSnapshot {
                player: left_player,
                is_team_0: true,
                start_position: [-2048.0, -2560.0, 17.0],
                spawn_position: KickoffSpawnPosition::DiagonalLeft,
                start_boost: Some(33.0),
                first_touch_boost: None,
                first_touch_time: None,
                first_touch_frame: None,
                first_touch_contact: None,
                first_reported_contact: None,
                next_reported_contact: None,
                approach_trace: KickoffApproachTrace::default(),
            },
            KickoffPlayerSnapshot {
                player: right_player,
                is_team_0: true,
                start_position: [2048.0, -2560.0, 17.0],
                spawn_position: KickoffSpawnPosition::DiagonalRight,
                start_boost: Some(33.0),
                first_touch_boost: None,
                first_touch_time: None,
                first_touch_frame: None,
                first_touch_contact: None,
                first_reported_contact: None,
                next_reported_contact: None,
                approach_trace: KickoffApproachTrace::default(),
            },
        ],
        true,
        None,
    );
    assert_eq!(left_goes_index, Some(0));
}

#[test]
fn equally_timed_confirmed_takers_use_the_team_relative_spawn_side() {
    let candidate = |id, x| {
        let mut snapshot = KickoffCalculator::kickoff_player_snapshot(
            &ArenaGeometry::STANDARD_SOCCAR,
            &player(
                PlayerId::Steam(id),
                false,
                glam::vec3(x, 2560.0, 17.0),
                85.0,
            ),
        )
        .unwrap();
        snapshot.first_touch_time = Some(2.0);
        snapshot.first_touch_frame = Some(60);
        snapshot.first_reported_contact = Some((2.03, 61));
        snapshot
    };
    let mut players = [candidate(1, -2048.0), candidate(2, 2048.0)];
    assert_eq!(
        KickoffCalculator::expected_taker_by_team(&players, false, None),
        Some(1)
    );
    players.swap(0, 1);
    assert_eq!(
        KickoffCalculator::expected_taker_by_team(&players, false, None),
        Some(0)
    );
}

#[test]
fn kickoff_taker_prefers_ball_committer_when_no_touch() {
    // Regression for a real 2v2 kickoff (a contested 50/50). The orange
    // challenger drove in and contacted the ball, but the replay only emitted
    // the opposing team's BallHitTeamNum marker, so subtr-actor recorded no
    // touch for either orange player. Both orange players spawn on mirrored
    // diagonals at equal distance from the ball, so the distance tie and the
    // first-touch tiebreak can't disambiguate. The legacy fallback then picked
    // the geometrically leftmost player (index 0) -- a back/cheat player that
    // stayed ~3400uu from the ball -- instead of the challenger who drove from
    // spawn into the ball and burned all boost (index 1). Selection must follow
    // the commitment signal (advance toward the ball, then boost burned), not
    // the static left-side tiebreak.
    let kept_boost_player = PlayerId::Epic("kept-boost".to_owned());
    let ball_committer = PlayerId::Epic("ball-committer".to_owned());

    let players = [
        KickoffPlayerSnapshot {
            player: kept_boost_player,
            is_team_0: false,
            start_position: [2048.0, 2560.0, 17.0],
            spawn_position: KickoffSpawnPosition::DiagonalLeft,
            start_boost: Some(85.0),
            first_touch_boost: None,
            first_touch_time: None,
            first_touch_frame: None,
            first_touch_contact: None,
            first_reported_contact: None,
            next_reported_contact: None,
            approach_trace: KickoffApproachTrace {
                min_boost: Some(85.0),
                last_position: Some([1900.0, 2400.0, 17.0]),
                ..KickoffApproachTrace::default()
            },
        },
        KickoffPlayerSnapshot {
            player: ball_committer,
            is_team_0: false,
            start_position: [-2048.0, 2560.0, 17.0],
            spawn_position: KickoffSpawnPosition::DiagonalRight,
            start_boost: Some(85.0),
            first_touch_boost: None,
            first_touch_time: None,
            first_touch_frame: None,
            first_touch_contact: None,
            first_reported_contact: None,
            next_reported_contact: None,
            approach_trace: KickoffApproachTrace {
                min_boost: Some(0.0),
                last_position: Some([-300.0, 700.0, 17.0]),
                ..KickoffApproachTrace::default()
            },
        },
    ];

    // Legacy `relative_left_value` tiebreak would have returned Some(0).
    assert_eq!(
        KickoffCalculator::expected_taker_by_team(&players, false, None),
        Some(1)
    );
}

/// A center kickoff team zero wins off a faked take and scores from.
fn faked_kickoff_goal_event(player_id: &PlayerId) -> KickoffEvent {
    KickoffEvent {
        start_time: 0.0,
        start_frame: 0,
        end_time: 1.5,
        end_frame: 15,
        live_action_start_time: Some(0.0),
        live_action_start_frame: Some(0),
        movement_start_time: 0.0,
        movement_start_frame: 0,
        kickoff_type: KickoffType::Center,
        kickoff_direction: KickoffDirection::Center,
        first_touch_time: Some(0.5),
        first_touch_frame: Some(5),
        first_touch_team_is_team_0: Some(true),
        first_touch_player: Some(player_id.clone()),
        first_touch_id: None,
        first_touch_ball_position: Some([0.0, 0.0, 92.0]),
        first_touch_ball_abs_x: Some(0.0),
        first_touch_ball_height: Some(92.0),
        first_touch_ball_velocity: Some([0.0, 300.0, 0.0]),
        team_zero_taker_touch_time: None,
        team_zero_taker_touch_frame: None,
        team_one_taker_touch_time: None,
        team_one_taker_touch_frame: None,
        taker_touch_delay_seconds: None,
        exit_velocity: Some([0.0, 300.0, 0.0]),
        exit_speed: Some(300.0),
        exit_y_velocity: Some(300.0),
        first_follow_up_touch_time: Some(0.75),
        first_follow_up_touch_frame: Some(8),
        first_follow_up_touch_team_is_team_0: Some(true),
        first_follow_up_touch_player: Some(player_id.clone()),
        outcome: KickoffOutcome::TeamZeroWin,
        winning_team_is_team_0: Some(true),
        win_strength: Some(1.5),
        win_strength_band: KickoffWinStrengthBand::Clear,
        kickoff_possession_outcome: KickoffPossessionOutcome::TeamZeroPossession,
        kickoff_possession_team_is_team_0: Some(true),
        kickoff_goal: true,
        scoring_team_is_team_0: Some(true),
        time_to_goal: Some(4.0),
        advantage: KickoffAdvantage::NoAdvantage,
        advantage_team_is_team_0: None,
        advantage_time: None,
        advantage_frame: None,
        advantage_seconds_after_first_touch: None,
        advantage_player: None,
        team_zero_taker: Some(KickoffTakerEvent {
            player: player_id.clone(),
            is_team_0: true,
            start_position: [0.0, -4608.0, 17.0],
            spawn_position: KickoffSpawnPosition::Center,
            start_boost: Some(33.0),
            boost_after: Some(11.0),
            time_to_ball: None,
            boost_collected: 0.0,
            boost_used: 22.0,
            ball_direction: KickoffBallDirection::Center,
            first_touch_time: None,
            first_touch_frame: None,
            contact_player_position: None,
            contact_player_velocity: None,
            contact_car_forward: None,
            contact_local_ball_position: None,
            contact_local_contact_point: None,
            contact_gap: None,
            contact_behind_ball_depth: None,
            contact_lateral_offset: None,
            contact_lateral_abs_offset: None,
            contact_velocity_attack_alignment: None,
            contact_velocity_ball_alignment: None,
            contact_nose_attack_alignment: None,
            contact_ball_exit_attack_alignment: None,
            outcome: KickoffTakerOutcome::Fake,
            approach: KickoffApproach::FakeGoForBoost,
            approach_flip_direction: KickoffFlipDirection::NotApplicable,
        }),
        team_one_taker: None,
        team_zero_non_takers: Vec::new(),
        team_one_non_takers: Vec::new(),
    }
}

#[test]
fn kickoff_stats_accumulate_boost_strength_fake_and_miss_counts() {
    let player_id = PlayerId::Steam(1);
    let event = faked_kickoff_goal_event(&player_id);
    let mut stats = KickoffStatsAccumulator::new();

    stats.apply_event(&event);

    assert_eq!(stats.stats().count, 1);
    assert_eq!(stats.stats().team_zero_wins, 1);
    assert_eq!(stats.stats().kickoff_goal_count, 1);
    assert_eq!(stats.stats().team_zero_kickoff_goals, 1);
    assert_eq!(stats.stats().team_one_kickoff_goals, 0);
    assert_eq!(stats.stats().team_zero_kickoff_possession_advantages, 0);
    assert_eq!(stats.stats().team_one_kickoff_possession_advantages, 0);
    assert_eq!(stats.stats().fake_count, 1);
    assert_eq!(stats.stats().missed_count, 0);
    assert_eq!(stats.stats().average_win_strength(), 1.5);
    assert_eq!(stats.stats().average_boost_after(), 11.0);
    let team_zero_stats = stats.stats().for_team(true);
    assert_eq!(team_zero_stats.kickoff_possession_advantages, 0);
    assert_eq!(team_zero_stats.opponent_kickoff_possession_advantages, 0);
    assert_eq!(team_zero_stats.kickoff_goals_for, 1);
    assert_eq!(team_zero_stats.kickoff_goals_against, 0);
    let team_one_stats = stats.stats().for_team(false);
    assert_eq!(team_one_stats.kickoff_goals_for, 0);
    assert_eq!(team_one_stats.kickoff_goals_against, 1);
    let player_stats = stats.player_stats().get(&player_id).unwrap();
    assert_eq!(player_stats.fakes, 1);
    assert_eq!(player_stats.support_cheats, 0);
    assert_eq!(player_stats.support_go_for_boosts, 0);
    assert_eq!(player_stats.kickoff_goal_count, 1);
    assert_eq!(player_stats.average_boost_after(), 11.0);
}

#[test]
fn kickoff_type_only_names_symmetric_taker_spawns() {
    assert_eq!(
        KickoffType::from_taker_spawns(
            Some(KickoffSpawnPosition::DiagonalLeft),
            Some(KickoffSpawnPosition::DiagonalLeft),
        ),
        KickoffType::Diagonal
    );
    assert_eq!(
        KickoffType::from_taker_spawns(
            Some(KickoffSpawnPosition::OffCenterRight),
            Some(KickoffSpawnPosition::OffCenterRight),
        ),
        KickoffType::CenterOffset
    );
    assert_eq!(
        KickoffType::from_taker_spawns(
            Some(KickoffSpawnPosition::OffCenterLeft),
            Some(KickoffSpawnPosition::OffCenterLeft),
        ),
        KickoffType::CenterOffset
    );
    assert_eq!(
        KickoffType::from_taker_spawns(
            Some(KickoffSpawnPosition::Center),
            Some(KickoffSpawnPosition::Center),
        ),
        KickoffType::Center
    );
    assert_eq!(
        KickoffType::from_taker_spawns(
            Some(KickoffSpawnPosition::DiagonalLeft),
            Some(KickoffSpawnPosition::DiagonalRight),
        ),
        KickoffType::Unknown
    );
}

#[test]
fn kickoff_captures_ball_contact_position_and_velocity_at_first_touch() {
    let blue_taker = PlayerId::Steam(60);
    let orange_taker = PlayerId::Steam(61);
    let mut calculator = KickoffCalculator::new();

    calculator
        .update(
            &frame(0, 0.0),
            &GameplayState {
                ball_has_been_hit: Some(false),
                ..GameplayState::default()
            },
            &ball(0.0),
            &PlayerFrameState {
                players: vec![
                    player(
                        blue_taker.clone(),
                        true,
                        glam::Vec3::new(-2048.0, -2560.0, 17.0),
                        33.0,
                    ),
                    player(
                        orange_taker.clone(),
                        false,
                        glam::Vec3::new(2048.0, 2560.0, 17.0),
                        33.0,
                    ),
                ],
            },
            &TouchState::default(),
            &FrameEventsState::default(),
        )
        .unwrap();

    calculator
        .update(
            &frame(10, 1.0),
            &GameplayState {
                ball_has_been_hit: Some(true),
                ..GameplayState::default()
            },
            &ball_at(
                glam::Vec3::new(-120.0, 30.0, 140.0),
                glam::Vec3::new(200.0, 600.0, 50.0),
            ),
            &PlayerFrameState::default(),
            &TouchState {
                touch_events: vec![touch(blue_taker.clone(), true, 10, 1.0)],
                ..TouchState::default()
            },
            &FrameEventsState::default(),
        )
        .unwrap();

    // A later touch must not overwrite the first-touch ball snapshot.
    calculator
        .update(
            &frame(14, 1.4),
            &GameplayState {
                ball_has_been_hit: Some(true),
                ..GameplayState::default()
            },
            &ball_at(
                glam::Vec3::new(400.0, 900.0, 300.0),
                glam::Vec3::new(-100.0, -200.0, 0.0),
            ),
            &PlayerFrameState::default(),
            &TouchState {
                touch_events: vec![touch(orange_taker.clone(), false, 14, 1.4)],
                ..TouchState::default()
            },
            &FrameEventsState::default(),
        )
        .unwrap();

    calculator
        .update(
            &frame(35, 3.1),
            &GameplayState {
                ball_has_been_hit: Some(true),
                ..GameplayState::default()
            },
            &ball(360.0),
            &PlayerFrameState::default(),
            &TouchState::default(),
            &FrameEventsState::default(),
        )
        .unwrap();

    calculator.finish();
    let event = calculator.events().last().unwrap();
    assert_eq!(event.first_touch_player, Some(blue_taker));
    assert_eq!(event.first_touch_ball_position, Some([-120.0, 30.0, 140.0]));
    assert_eq!(event.first_touch_ball_abs_x, Some(120.0));
    assert_eq!(event.first_touch_ball_height, Some(140.0));
    assert_eq!(event.first_touch_ball_velocity, Some([200.0, 600.0, 50.0]));
}

#[test]
fn kickoff_taker_captures_contact_geometry_and_velocity_alignment() {
    let blue_taker = PlayerId::Steam(64);
    let orange_taker = PlayerId::Steam(65);
    let mut calculator = KickoffCalculator::new();

    calculator
        .update(
            &frame(0, 0.0),
            &GameplayState {
                ball_has_been_hit: Some(false),
                ..GameplayState::default()
            },
            &ball(0.0),
            &PlayerFrameState {
                players: vec![
                    player(
                        blue_taker.clone(),
                        true,
                        glam::Vec3::new(-2048.0, -2560.0, 17.0),
                        33.0,
                    ),
                    player(
                        orange_taker.clone(),
                        false,
                        glam::Vec3::new(2048.0, 2560.0, 17.0),
                        33.0,
                    ),
                ],
            },
            &TouchState::default(),
            &FrameEventsState::default(),
        )
        .unwrap();

    calculator
        .update(
            &frame(10, 1.0),
            &GameplayState {
                ball_has_been_hit: Some(true),
                ..GameplayState::default()
            },
            &ball_at(
                glam::Vec3::new(0.0, 0.0, 92.0),
                glam::Vec3::new(0.0, 800.0, 0.0),
            ),
            &PlayerFrameState {
                players: vec![player_with_velocity_and_rotation(
                    blue_taker.clone(),
                    true,
                    glam::Vec3::new(0.0, -160.0, 17.0),
                    glam::Vec3::new(0.0, 1200.0, 0.0),
                    glam::Quat::from_rotation_z(std::f32::consts::FRAC_PI_2),
                    12.0,
                )],
            },
            &TouchState {
                touch_events: vec![touch(blue_taker.clone(), true, 10, 1.0)],
                ..TouchState::default()
            },
            &FrameEventsState::default(),
        )
        .unwrap();

    calculator
        .update(
            &frame(35, 3.1),
            &GameplayState {
                ball_has_been_hit: Some(true),
                ..GameplayState::default()
            },
            &ball(360.0),
            &PlayerFrameState::default(),
            &TouchState::default(),
            &FrameEventsState::default(),
        )
        .unwrap();

    calculator.finish();
    let event = calculator.events().last().unwrap();
    let taker = event.team_zero_taker.as_ref().unwrap();
    assert_eq!(taker.player, blue_taker);
    assert_eq!(taker.contact_player_position, Some([0.0, -160.0, 17.0]));
    assert_eq!(taker.contact_player_velocity, Some([0.0, 1200.0, 0.0]));
    assert_eq!(taker.contact_behind_ball_depth, Some(160.0));
    assert_eq!(taker.contact_lateral_offset, Some(0.0));
    assert_eq!(taker.contact_lateral_abs_offset, Some(0.0));
    assert!(taker.contact_local_ball_position.is_some());
    assert!(taker.contact_local_contact_point.is_some());
    assert!(taker.contact_gap.is_some());
    assert!(
        (taker.contact_velocity_attack_alignment.unwrap() - 1.0).abs() < 1e-4,
        "velocity should point toward the opponent goal"
    );
    assert!(
        (taker.contact_velocity_ball_alignment.unwrap() - 1.0).abs() < 1e-4,
        "velocity should point through the ball"
    );
    assert!(
        (taker.contact_nose_attack_alignment.unwrap() - 1.0).abs() < 1e-4,
        "car nose should point toward the opponent goal"
    );
    assert!(
        (taker.contact_ball_exit_attack_alignment.unwrap() - 1.0).abs() < 1e-4,
        "ball exit velocity should point toward the opponent goal"
    );
}

#[test]
fn kickoff_without_touch_has_no_first_touch_ball_contact() {
    let blue_taker = PlayerId::Steam(62);
    let orange_taker = PlayerId::Steam(63);
    let mut calculator = KickoffCalculator::new();

    calculator
        .update(
            &frame(0, 0.0),
            &GameplayState {
                ball_has_been_hit: Some(false),
                ..GameplayState::default()
            },
            &ball(0.0),
            &PlayerFrameState {
                players: vec![
                    player(
                        blue_taker.clone(),
                        true,
                        glam::Vec3::new(-2048.0, -2560.0, 17.0),
                        33.0,
                    ),
                    player(
                        orange_taker,
                        false,
                        glam::Vec3::new(2048.0, 2560.0, 17.0),
                        33.0,
                    ),
                ],
            },
            &TouchState::default(),
            &FrameEventsState::default(),
        )
        .unwrap();

    calculator
        .update(
            &frame(12, 1.2),
            &GameplayState {
                ball_has_been_hit: Some(true),
                ..GameplayState::default()
            },
            &ball(360.0),
            &PlayerFrameState::default(),
            &TouchState::default(),
            &FrameEventsState {
                goal_events: vec![goal(true, 12, 1.2)],
                ..FrameEventsState::default()
            },
        )
        .unwrap();

    calculator.finish();
    let event = calculator.events().last().unwrap();
    assert_eq!(event.first_touch_time, None);
    assert_eq!(event.first_touch_ball_position, None);
    assert_eq!(event.first_touch_ball_abs_x, None);
    assert_eq!(event.first_touch_ball_height, None);
    assert_eq!(event.first_touch_ball_velocity, None);
}

#[test]
fn kickoff_direction_tracks_symmetric_taker_spawn_side() {
    assert_eq!(
        KickoffDirection::from_taker_spawns(
            Some(KickoffSpawnPosition::DiagonalLeft),
            Some(KickoffSpawnPosition::DiagonalLeft),
        ),
        KickoffDirection::Left
    );
    assert_eq!(
        KickoffDirection::from_taker_spawns(
            Some(KickoffSpawnPosition::OffCenterRight),
            Some(KickoffSpawnPosition::OffCenterRight),
        ),
        KickoffDirection::Right
    );
    assert_eq!(
        KickoffDirection::from_taker_spawns(
            Some(KickoffSpawnPosition::Center),
            Some(KickoffSpawnPosition::Center),
        ),
        KickoffDirection::Center
    );
    assert_eq!(
        KickoffDirection::from_taker_spawns(
            Some(KickoffSpawnPosition::DiagonalLeft),
            Some(KickoffSpawnPosition::DiagonalRight),
        ),
        KickoffDirection::Unknown
    );
}

/// Drives a kickoff through countdown, a first touch at t=1.0, an opposing
/// contest touch, resolution capture, and a follow-up touch at t=2.6 that
/// closes the kickoff. Returns the calculator with the kickoff concluded but
/// not yet emitted (awaiting goal attribution).
fn concluded_kickoff_awaiting_attribution(
    blue_taker: &PlayerId,
    blue_support: &PlayerId,
    orange_taker: &PlayerId,
) -> KickoffCalculator {
    let mut calculator = KickoffCalculator::new();

    calculator
        .update(
            &frame(0, 0.0),
            &GameplayState {
                ball_has_been_hit: Some(false),
                ..GameplayState::default()
            },
            &ball(0.0),
            &PlayerFrameState {
                players: vec![
                    player(
                        blue_taker.clone(),
                        true,
                        glam::Vec3::new(-256.0, -3840.0, 17.0),
                        33.0,
                    ),
                    player(
                        blue_support.clone(),
                        true,
                        glam::Vec3::new(0.0, -4608.0, 17.0),
                        33.0,
                    ),
                    player(
                        orange_taker.clone(),
                        false,
                        glam::Vec3::new(256.0, 3840.0, 17.0),
                        33.0,
                    ),
                ],
            },
            &TouchState::default(),
            &FrameEventsState::default(),
        )
        .unwrap();

    calculator
        .update(
            &frame(10, 1.0),
            &GameplayState {
                ball_has_been_hit: Some(true),
                ..GameplayState::default()
            },
            &ball(0.0),
            &PlayerFrameState::default(),
            &TouchState {
                touch_events: vec![touch(blue_taker.clone(), true, 10, 1.0)],
                ..TouchState::default()
            },
            &FrameEventsState::default(),
        )
        .unwrap();

    calculator
        .update(
            &frame(26, 2.3),
            &GameplayState {
                ball_has_been_hit: Some(true),
                ..GameplayState::default()
            },
            &ball_with_velocity(360.0, glam::Vec3::new(0.0, 900.0, 0.0)),
            &PlayerFrameState::default(),
            &TouchState::default(),
            &FrameEventsState::default(),
        )
        .unwrap();

    calculator
        .update(
            &frame(31, 2.6),
            &GameplayState {
                ball_has_been_hit: Some(true),
                ..GameplayState::default()
            },
            &ball_with_velocity(360.0, glam::Vec3::new(0.0, 900.0, 0.0)),
            &PlayerFrameState::default(),
            &TouchState {
                touch_events: vec![touch(blue_support.clone(), true, 31, 2.6)],
                ..TouchState::default()
            },
            &FrameEventsState::default(),
        )
        .unwrap();

    // The kickoff has reached its logical close, but emission is deferred
    // while a goal could still be attributed to it.
    assert!(calculator.events().is_empty());
    calculator
}

#[test]
fn kickoff_goal_after_logical_close_is_attributed_within_window() {
    let blue_taker = PlayerId::Steam(60);
    let blue_support = PlayerId::Steam(61);
    let orange_taker = PlayerId::Steam(62);
    let mut calculator =
        concluded_kickoff_awaiting_attribution(&blue_taker, &blue_support, &orange_taker);

    calculator
        .update(
            &frame(40, 3.4),
            &GameplayState {
                ball_has_been_hit: Some(true),
                ..GameplayState::default()
            },
            &ball(5200.0),
            &PlayerFrameState::default(),
            &TouchState::default(),
            &FrameEventsState {
                goal_events: vec![goal(true, 40, 3.4)],
                ..FrameEventsState::default()
            },
        )
        .unwrap();

    assert_eq!(calculator.events().len(), 1);
    let event = calculator.events().last().unwrap();
    assert!(event.kickoff_goal);
    let time_to_goal = event.time_to_goal.unwrap();
    assert!((time_to_goal - 2.4).abs() < 1e-4);
    assert_eq!(event.scoring_team_is_team_0, Some(true));
    // Event content stays frozen at the logical close.
    assert_eq!(event.end_time, 2.6);
    assert_eq!(event.end_frame, 31);
    assert_eq!(event.first_follow_up_touch_time, Some(2.6));
}

#[test]
fn kickoff_goal_attribution_window_closes_after_max_seconds() {
    let blue_taker = PlayerId::Steam(63);
    let blue_support = PlayerId::Steam(64);
    let orange_taker = PlayerId::Steam(65);
    let mut calculator =
        concluded_kickoff_awaiting_attribution(&blue_taker, &blue_support, &orange_taker);

    calculator
        .update(
            &frame(140, 13.2),
            &GameplayState {
                ball_has_been_hit: Some(true),
                ..GameplayState::default()
            },
            &ball(0.0),
            &PlayerFrameState::default(),
            &TouchState::default(),
            &FrameEventsState::default(),
        )
        .unwrap();

    assert_eq!(calculator.events().len(), 1);
    let event = calculator.events().last().unwrap();
    assert!(!event.kickoff_goal);
    assert_eq!(event.time_to_goal, None);
    assert_eq!(event.end_time, 2.6);

    // A goal landing after the window stays unattributed.
    calculator
        .update(
            &frame(145, 13.6),
            &GameplayState {
                ball_has_been_hit: Some(true),
                ..GameplayState::default()
            },
            &ball(5200.0),
            &PlayerFrameState::default(),
            &TouchState::default(),
            &FrameEventsState {
                goal_events: vec![goal(true, 145, 13.6)],
                ..FrameEventsState::default()
            },
        )
        .unwrap();
    assert_eq!(calculator.events().len(), 1);
    assert!(!calculator.events().last().unwrap().kickoff_goal);
}

#[test]
fn kickoff_goal_rejected_when_conceding_team_settles_possession_before_close() {
    let blue_taker = PlayerId::Steam(70);
    let orange_taker = PlayerId::Steam(71);
    let mut calculator = KickoffCalculator::new();

    calculator
        .update(
            &frame(0, 0.0),
            &GameplayState {
                ball_has_been_hit: Some(false),
                ..GameplayState::default()
            },
            &ball(0.0),
            &PlayerFrameState {
                players: vec![
                    player(
                        blue_taker.clone(),
                        true,
                        glam::Vec3::new(-2048.0, -2560.0, 17.0),
                        33.0,
                    ),
                    player(
                        orange_taker.clone(),
                        false,
                        glam::Vec3::new(2048.0, 2560.0, 17.0),
                        33.0,
                    ),
                ],
            },
            &TouchState::default(),
            &FrameEventsState::default(),
        )
        .unwrap();

    calculator
        .update(
            &frame(10, 1.0),
            &GameplayState {
                ball_has_been_hit: Some(true),
                ..GameplayState::default()
            },
            &ball(0.0),
            &PlayerFrameState::default(),
            &TouchState {
                touch_events: vec![touch(blue_taker.clone(), true, 10, 1.0)],
                ..TouchState::default()
            },
            &FrameEventsState::default(),
        )
        .unwrap();

    // The conceding (orange) team settles the ball: two touches spaced past
    // the immediate-contest window with no blue touch between them.
    for (frame_number, time) in [(15usize, 1.5f32), (21, 2.1)] {
        calculator
            .update(
                &frame(frame_number, time),
                &GameplayState {
                    ball_has_been_hit: Some(true),
                    ..GameplayState::default()
                },
                &ball(0.0),
                &PlayerFrameState::default(),
                &TouchState {
                    touch_events: vec![touch(orange_taker.clone(), false, frame_number, time)],
                    ..TouchState::default()
                },
                &FrameEventsState::default(),
            )
            .unwrap();
    }

    // Kickoff reaches its logical close (2s past the first touch).
    calculator
        .update(
            &frame(31, 3.1),
            &GameplayState {
                ball_has_been_hit: Some(true),
                ..GameplayState::default()
            },
            &ball(0.0),
            &PlayerFrameState::default(),
            &TouchState::default(),
            &FrameEventsState::default(),
        )
        .unwrap();
    assert!(calculator.events().is_empty());

    // Blue wins the ball back and scores within the timing window, but the
    // chain was broken by orange's settled possession.
    calculator
        .update(
            &frame(50, 5.0),
            &GameplayState {
                ball_has_been_hit: Some(true),
                ..GameplayState::default()
            },
            &ball(5200.0),
            &PlayerFrameState::default(),
            &TouchState::default(),
            &FrameEventsState {
                goal_events: vec![goal(true, 50, 5.0)],
                ..FrameEventsState::default()
            },
        )
        .unwrap();

    assert_eq!(calculator.events().len(), 1);
    let event = calculator.events().last().unwrap();
    assert!(!event.kickoff_goal);
    assert_eq!(event.time_to_goal, None);
}

#[test]
fn kickoff_goal_rejected_when_conceding_team_settles_possession_after_close() {
    let blue_taker = PlayerId::Steam(72);
    let blue_support = PlayerId::Steam(73);
    let orange_taker = PlayerId::Steam(74);
    let mut calculator =
        concluded_kickoff_awaiting_attribution(&blue_taker, &blue_support, &orange_taker);

    // After the logical close, orange settles the ball (two spaced touches)
    // before blue regains it and scores.
    for (frame_number, time) in [(35usize, 3.0f32), (42, 3.6)] {
        calculator
            .update(
                &frame(frame_number, time),
                &GameplayState {
                    ball_has_been_hit: Some(true),
                    ..GameplayState::default()
                },
                &ball(0.0),
                &PlayerFrameState::default(),
                &TouchState {
                    touch_events: vec![touch(orange_taker.clone(), false, frame_number, time)],
                    ..TouchState::default()
                },
                &FrameEventsState::default(),
            )
            .unwrap();
    }

    calculator
        .update(
            &frame(55, 5.0),
            &GameplayState {
                ball_has_been_hit: Some(true),
                ..GameplayState::default()
            },
            &ball(5200.0),
            &PlayerFrameState::default(),
            &TouchState::default(),
            &FrameEventsState {
                goal_events: vec![goal(true, 55, 5.0)],
                ..FrameEventsState::default()
            },
        )
        .unwrap();

    assert_eq!(calculator.events().len(), 1);
    let event = calculator.events().last().unwrap();
    assert!(!event.kickoff_goal);
    assert_eq!(event.time_to_goal, None);
}

#[test]
fn kickoff_goal_rejected_when_ball_resets_into_scoring_half() {
    let blue_taker = PlayerId::Steam(75);
    let blue_support = PlayerId::Steam(76);
    let orange_taker = PlayerId::Steam(77);
    let mut calculator =
        concluded_kickoff_awaiting_attribution(&blue_taker, &blue_support, &orange_taker);

    // The ball is cleared deep into blue's defensive half: the play reset, so
    // a later blue goal is buildup rather than a kickoff goal.
    calculator
        .update(
            &frame(45, 4.0),
            &GameplayState {
                ball_has_been_hit: Some(true),
                ..GameplayState::default()
            },
            &ball(-2000.0),
            &PlayerFrameState::default(),
            &TouchState::default(),
            &FrameEventsState::default(),
        )
        .unwrap();

    calculator
        .update(
            &frame(55, 5.0),
            &GameplayState {
                ball_has_been_hit: Some(true),
                ..GameplayState::default()
            },
            &ball(5200.0),
            &PlayerFrameState::default(),
            &TouchState::default(),
            &FrameEventsState {
                goal_events: vec![goal(true, 55, 5.0)],
                ..FrameEventsState::default()
            },
        )
        .unwrap();

    assert_eq!(calculator.events().len(), 1);
    let event = calculator.events().last().unwrap();
    assert!(!event.kickoff_goal);
    assert_eq!(event.time_to_goal, None);
}

#[test]
fn kickoff_goal_allows_deep_ball_in_conceding_half() {
    let blue_taker = PlayerId::Steam(78);
    let blue_support = PlayerId::Steam(79);
    let orange_taker = PlayerId::Steam(80);
    let mut calculator =
        concluded_kickoff_awaiting_attribution(&blue_taker, &blue_support, &orange_taker);

    // The ball traveling deep into orange's half is the normal shape of a
    // blue kickoff goal and must not trip the field-position gate.
    calculator
        .update(
            &frame(45, 4.0),
            &GameplayState {
                ball_has_been_hit: Some(true),
                ..GameplayState::default()
            },
            &ball(4000.0),
            &PlayerFrameState::default(),
            &TouchState::default(),
            &FrameEventsState::default(),
        )
        .unwrap();

    calculator
        .update(
            &frame(55, 5.0),
            &GameplayState {
                ball_has_been_hit: Some(true),
                ..GameplayState::default()
            },
            &ball(5200.0),
            &PlayerFrameState::default(),
            &TouchState::default(),
            &FrameEventsState {
                goal_events: vec![goal(true, 55, 5.0)],
                ..FrameEventsState::default()
            },
        )
        .unwrap();

    assert_eq!(calculator.events().len(), 1);
    let event = calculator.events().last().unwrap();
    assert!(event.kickoff_goal);
    let time_to_goal = event.time_to_goal.unwrap();
    assert!((time_to_goal - 4.0).abs() < 1e-4);
}

#[test]
fn goal_replay_frames_do_not_arm_phantom_missed_kickoffs() {
    let blue_taker = PlayerId::Steam(64);
    let orange_taker = PlayerId::Steam(65);
    let players = PlayerFrameState {
        players: vec![
            player(
                blue_taker,
                true,
                glam::Vec3::new(-256.0, -3840.0, 17.0),
                85.0,
            ),
            player(
                orange_taker,
                false,
                glam::Vec3::new(256.0, 3840.0, 17.0),
                85.0,
            ),
        ],
    };
    let gameplay = GameplayState {
        game_state: Some(GAME_STATE_GOAL_SCORED_REPLAY),
        ball_has_been_hit: Some(false),
        ..GameplayState::default()
    };
    let mut calculator = KickoffCalculator::new();

    for frame_number in 0..20 {
        calculator
            .update(
                &frame(frame_number, frame_number as f32 * 0.04),
                &gameplay,
                &ball(0.0),
                &players,
                &TouchState::default(),
                &FrameEventsState::default(),
            )
            .unwrap();
    }

    calculator.finish();
    assert!(
        calculator.events().is_empty(),
        "goal replay frames with ball_has_been_hit=false must not produce missed kickoff events"
    );
}

#[test]
fn next_kickoff_phase_flushes_kickoff_awaiting_attribution() {
    let blue_taker = PlayerId::Steam(66);
    let blue_support = PlayerId::Steam(67);
    let orange_taker = PlayerId::Steam(68);
    let mut calculator =
        concluded_kickoff_awaiting_attribution(&blue_taker, &blue_support, &orange_taker);

    calculator
        .update(
            &frame(60, 5.0),
            &GameplayState {
                ball_has_been_hit: Some(false),
                ..GameplayState::default()
            },
            &ball(0.0),
            &PlayerFrameState::default(),
            &TouchState::default(),
            &FrameEventsState::default(),
        )
        .unwrap();

    assert_eq!(calculator.events().len(), 1);
    let event = calculator.events().last().unwrap();
    assert!(!event.kickoff_goal);
    assert_eq!(event.end_time, 2.6);
}

fn live_gameplay() -> GameplayState {
    GameplayState {
        ball_has_been_hit: Some(true),
        ..GameplayState::default()
    }
}

/// Arm a 1v2 kickoff (blue taker vs orange taker + orange back man) and apply
/// the blue taker's first touch at t=1.0 with the ball still at center field.
fn advantage_kickoff(
    blue_taker: &PlayerId,
    orange_taker: &PlayerId,
    orange_back: &PlayerId,
) -> KickoffCalculator {
    let mut calculator = KickoffCalculator::new();
    calculator
        .update(
            &frame(0, 0.0),
            &GameplayState {
                ball_has_been_hit: Some(false),
                ..GameplayState::default()
            },
            &ball(0.0),
            &PlayerFrameState {
                players: vec![
                    player(
                        blue_taker.clone(),
                        true,
                        glam::Vec3::new(-2048.0, -2560.0, 17.0),
                        33.0,
                    ),
                    player(
                        orange_taker.clone(),
                        false,
                        glam::Vec3::new(2048.0, 2560.0, 17.0),
                        33.0,
                    ),
                    player(
                        orange_back.clone(),
                        false,
                        glam::Vec3::new(0.0, 4608.0, 17.0),
                        33.0,
                    ),
                ],
            },
            &TouchState::default(),
            &FrameEventsState::default(),
        )
        .unwrap();
    calculator
        .update(
            &frame(10, 1.0),
            &live_gameplay(),
            &ball(0.0),
            &PlayerFrameState::default(),
            &TouchState {
                touch_events: vec![touch(blue_taker.clone(), true, 10, 1.0)],
                ..TouchState::default()
            },
            &FrameEventsState::default(),
        )
        .unwrap();
    calculator
}

fn drive_frame(
    calculator: &mut KickoffCalculator,
    frame_number: usize,
    time: f32,
    ball_state: &BallFrameState,
    touches: Vec<TouchEvent>,
) {
    calculator
        .update(
            &frame(frame_number, time),
            &live_gameplay(),
            ball_state,
            &PlayerFrameState::default(),
            &TouchState {
                touch_events: touches,
                ..TouchState::default()
            },
            &FrameEventsState::default(),
        )
        .unwrap();
}

#[test]
fn lost_kickoff_settles_for_collecting_team() {
    let blue_taker = PlayerId::Steam(90);
    let orange_taker = PlayerId::Steam(91);
    let orange_back = PlayerId::Steam(92);
    let mut calculator = advantage_kickoff(&blue_taker, &orange_taker, &orange_back);

    // Blue wins the opening touch and pokes the ball deep into orange's half,
    // but never touches it there: no anchor, so no pressure clock runs while
    // orange's back man calmly retrieves it.
    let mut frame_number = 11;
    let mut time = 1.1;
    while time < 3.0 - 1e-4 {
        drive_frame(&mut calculator, frame_number, time, &ball(4000.0), vec![]);
        frame_number += 1;
        time += 0.1;
    }
    // Orange's back man collects and strings touches together: a possession
    // run with no blue touch in between, spanning the minimum run length.
    for (frame_number, time) in [(30usize, 3.0f32), (34, 3.4), (38, 3.8), (43, 4.3)] {
        drive_frame(
            &mut calculator,
            frame_number,
            time,
            &ball(4000.0),
            vec![touch(orange_back.clone(), false, frame_number, time)],
        );
    }
    calculator.finish();

    assert_eq!(calculator.events().len(), 1);
    let event = calculator.events().last().unwrap();
    assert_eq!(event.advantage, KickoffAdvantage::TeamOnePossession);
    assert_eq!(event.advantage_team_is_team_0, Some(false));
    assert_eq!(event.advantage_player, Some(orange_back));
    assert_eq!(event.advantage_time, Some(4.3));
    assert_eq!(event.advantage_frame, Some(43));
    let seconds_after = event.advantage_seconds_after_first_touch.unwrap();
    assert!((seconds_after - 3.3).abs() < 1e-4);
    // The immediate exchange still reads as a blue win.
    assert_eq!(event.outcome, KickoffOutcome::TeamZeroWin);
}

#[test]
fn engaged_pressure_settles_for_attacking_team() {
    let blue_taker = PlayerId::Steam(93);
    let orange_taker = PlayerId::Steam(94);
    let orange_back = PlayerId::Steam(95);
    let mut calculator = advantage_kickoff(&blue_taker, &orange_taker, &orange_back);

    // Ball lands in orange's third; blue follows up with a touch there (the
    // anchor), and an orange panic touch neither resets the pressure clocks
    // nor builds a possession run.
    drive_frame(&mut calculator, 15, 1.5, &ball(3000.0), vec![]);
    drive_frame(
        &mut calculator,
        20,
        2.0,
        &ball(3000.0),
        vec![touch(blue_taker.clone(), true, 20, 2.0)],
    );
    drive_frame(
        &mut calculator,
        24,
        2.4,
        &ball(3000.0),
        vec![touch(orange_back.clone(), false, 24, 2.4)],
    );
    let mut frame_number = 25;
    let mut time = 2.5;
    while time < 3.5 - 1e-4 {
        drive_frame(&mut calculator, frame_number, time, &ball(3000.0), vec![]);
        frame_number += 1;
        time += 0.1;
    }
    calculator.finish();

    assert_eq!(calculator.events().len(), 1);
    let event = calculator.events().last().unwrap();
    assert_eq!(event.advantage, KickoffAdvantage::TeamZeroPressure);
    assert_eq!(event.advantage_team_is_team_0, Some(true));
    assert_eq!(event.advantage_player, None);
    let advantage_time = event.advantage_time.unwrap();
    assert!(
        (2.0..=3.0).contains(&advantage_time),
        "expected pressure to establish ~0.75s after the in-zone anchor, got {advantage_time}",
    );
}

#[test]
fn contested_kickoff_stays_unsettled() {
    let blue_taker = PlayerId::Steam(96);
    let orange_taker = PlayerId::Steam(97);
    let orange_back = PlayerId::Steam(98);
    let mut calculator = advantage_kickoff(&blue_taker, &orange_taker, &orange_back);

    // Alternating touches around midfield: no run ever spans the minimum and
    // the ball never sits in either offensive zone.
    let mut team_zero_turn = false;
    let mut frame_number = 15;
    let mut time = 1.5;
    while time < 5.0 - 1e-4 {
        let toucher = if team_zero_turn {
            blue_taker.clone()
        } else {
            orange_taker.clone()
        };
        drive_frame(
            &mut calculator,
            frame_number,
            time,
            &ball(0.0),
            vec![touch(toucher, team_zero_turn, frame_number, time)],
        );
        team_zero_turn = !team_zero_turn;
        frame_number += 5;
        time += 0.5;
    }
    calculator.finish();

    assert_eq!(calculator.events().len(), 1);
    let event = calculator.events().last().unwrap();
    assert_eq!(event.advantage, KickoffAdvantage::NoAdvantage);
    assert_eq!(event.advantage_team_is_team_0, None);
    assert_eq!(event.advantage_time, None);
    assert_eq!(event.advantage_player, None);
}

#[test]
fn qualifying_kickoff_goal_settles_for_scoring_team() {
    let blue_taker = PlayerId::Steam(99);
    let orange_taker = PlayerId::Steam(100);
    let orange_back = PlayerId::Steam(101);
    let mut calculator = advantage_kickoff(&blue_taker, &orange_taker, &orange_back);

    calculator
        .update(
            &frame(12, 1.2),
            &live_gameplay(),
            &ball(360.0),
            &PlayerFrameState::default(),
            &TouchState::default(),
            &FrameEventsState {
                goal_events: vec![goal(false, 12, 1.2)],
                ..FrameEventsState::default()
            },
        )
        .unwrap();
    calculator.finish();

    assert_eq!(calculator.events().len(), 1);
    let event = calculator.events().last().unwrap();
    assert!(event.kickoff_goal);
    assert_eq!(event.advantage, KickoffAdvantage::TeamOneGoal);
    assert_eq!(event.advantage_team_is_team_0, Some(false));
    assert_eq!(event.advantage_time, Some(1.2));
}

#[test]
fn kickoff_team_stats_split_taker_counts_by_team() {
    let team_zero_player = PlayerId::Steam(1);
    let team_one_player = PlayerId::Steam(2);
    let mut event = faked_kickoff_goal_event(&team_zero_player);
    let mut team_one_taker = event.team_zero_taker.clone().unwrap();
    team_one_taker.player = team_one_player;
    team_one_taker.is_team_0 = false;
    team_one_taker.boost_after = Some(40.0);
    team_one_taker.outcome = KickoffTakerOutcome::Missed;
    event.team_one_taker = Some(team_one_taker);
    let mut stats = KickoffStatsAccumulator::new();

    stats.apply_event(&event);

    let match_stats = stats.stats();
    assert_eq!(match_stats.fake_count, 1);
    assert_eq!(match_stats.missed_count, 1);
    assert_eq!(match_stats.boost_after_sample_count, 2);
    let team_zero = match_stats.for_team(true);
    assert_eq!(team_zero.fake_count, 1);
    assert_eq!(team_zero.missed_count, 0);
    assert_eq!(team_zero.boost_after_sample_count, 1);
    assert_eq!(team_zero.cumulative_boost_after, 11.0);
    assert_eq!(team_zero.win_strength_sample_count, 1);
    assert_eq!(team_zero.cumulative_win_strength, 1.5);
    let team_one = match_stats.for_team(false);
    assert_eq!(team_one.fake_count, 0);
    assert_eq!(team_one.missed_count, 1);
    assert_eq!(team_one.boost_after_sample_count, 1);
    assert_eq!(team_one.cumulative_boost_after, 40.0);
    assert_eq!(team_one.win_strength_sample_count, 0);
    assert_eq!(team_one.cumulative_win_strength, 0.0);
}

#[test]
fn kickoff_team_stats_only_sample_winner_strength() {
    let mut event = faked_kickoff_goal_event(&PlayerId::Steam(1));
    event.team_zero_taker = None;
    let mut stats = KickoffStatsAccumulator::new();
    for (outcome, strength) in [
        (KickoffOutcome::TeamZeroWin, Some(0.5)),
        (KickoffOutcome::TeamOneWin, Some(0.25)),
        (KickoffOutcome::TeamOneWin, Some(0.75)),
        (KickoffOutcome::Neutral, Some(0.125)),
        (KickoffOutcome::Unknown, Some(0.125)),
        (KickoffOutcome::TeamZeroWin, None),
        (KickoffOutcome::TeamOneWin, None),
    ] {
        event.outcome = outcome;
        event.win_strength = strength;
        stats.apply_event(&event);
    }
    let all = stats.stats();
    assert_eq!(all.win_strength_sample_count, 5);
    assert_eq!(all.cumulative_win_strength, 1.75);
    let zero = all.for_team(true);
    let one = all.for_team(false);
    assert_eq!(zero.win_strength_sample_count, 1);
    assert_eq!(zero.cumulative_win_strength, 0.5);
    assert_eq!(zero.average_win_strength(), 0.5);
    assert_eq!(one.win_strength_sample_count, 2);
    assert_eq!(one.cumulative_win_strength, 1.0);
    assert_eq!(one.average_win_strength(), 0.5);
    assert_eq!(zero.boost_after_sample_count, 0);
    assert_eq!(one.boost_after_sample_count, 0);
}

#[test]
fn kickoff_team_stats_preserve_serialization_and_default_legacy_fields() {
    let event = faked_kickoff_goal_event(&PlayerId::Steam(1));
    let mut accumulator = KickoffStatsAccumulator::new();
    accumulator.apply_event(&event);
    let stats = accumulator.stats();
    let mut value = serde_json::to_value(stats).unwrap();
    let restored: crate::stats::accumulators::KickoffStats =
        serde_json::from_value(value.clone()).unwrap();
    assert_eq!(&restored, stats);

    let object = value.as_object_mut().unwrap();
    for team in ["team_zero", "team_one"] {
        for field in [
            "win_strength_sample_count",
            "cumulative_win_strength",
            "boost_after_sample_count",
            "cumulative_boost_after",
            "fake_count",
            "missed_count",
        ] {
            assert!(object.remove(&format!("{team}_{field}")).is_some());
        }
    }
    let legacy: crate::stats::accumulators::KickoffStats = serde_json::from_value(value).unwrap();
    assert_eq!(legacy.fake_count, 1);
    assert_eq!(legacy.boost_after_sample_count, 1);
    assert_eq!(legacy.cumulative_boost_after, 11.0);
    assert_eq!(legacy.win_strength_sample_count, 1);
    for team in [legacy.for_team(true), legacy.for_team(false)] {
        assert_eq!(team.fake_count, 0);
        assert_eq!(team.missed_count, 0);
        assert_eq!(team.boost_after_sample_count, 0);
        assert_eq!(team.cumulative_boost_after, 0.0);
        assert_eq!(team.win_strength_sample_count, 0);
        assert_eq!(team.cumulative_win_strength, 0.0);
    }
}

/// Pair 1 offline 3v3 capture: the first sampled frames, while cars spawn
/// after the opening kickoff is armed (index, blue, location).
type RecordedSpawnFrame = (usize, f32, &'static [(u32, bool, [f32; 3])]);

#[allow(clippy::excessive_precision)]
const LIVE_OPENING_KICKOFF_SPAWNS: &[RecordedSpawnFrame] = &[
    (0, 0.4, &[]),
    (1, 0.4164797, &[(0, true, [256.00, -3840.00, 36.00])]),
    (
        2,
        0.5546111,
        &[
            (0, true, [256.00, -3840.00, 35.43]),
            (1, false, [2304.00, 4608.00, 36.00]),
        ],
    ),
    (
        3,
        0.5845204,
        &[
            (0, true, [256.00, -3840.00, 34.32]),
            (1, false, [2304.00, 4607.98, 38.53]),
        ],
    ),
    (
        4,
        0.5992578,
        &[
            (0, true, [256.00, -3840.00, 33.56]),
            (1, false, [2304.00, 4607.94, 38.17]),
        ],
    ),
    (
        5,
        0.6077166,
        &[
            (0, true, [256.00, -3840.00, 33.06]),
            (1, false, [2304.00, 4607.92, 37.90]),
        ],
    ),
    (
        6,
        0.6160503,
        &[
            (0, true, [256.00, -3840.00, 32.52]),
            (1, false, [2304.00, 4607.90, 37.58]),
        ],
    ),
    (
        7,
        0.6243845,
        &[
            (0, true, [256.00, -3840.00, 31.93]),
            (1, false, [2304.00, 4607.88, 37.23]),
        ],
    ),
    (
        8,
        0.6327183,
        &[
            (0, true, [256.00, -3840.00, 31.31]),
            (1, false, [2304.00, 4607.86, 36.82]),
        ],
    ),
    (
        9,
        0.6413158,
        &[
            (0, true, [256.00, -3840.00, 30.61]),
            (1, false, [2304.00, 4607.84, 36.36]),
        ],
    ),
    (
        10,
        0.6538168,
        &[
            (0, true, [256.00, -3840.00, 29.47]),
            (1, false, [2304.00, 4607.81, 35.59]),
        ],
    ),
    (
        11,
        0.6621556,
        &[
            (0, true, [256.00, -3840.00, 28.63]),
            (1, false, [2304.00, 4607.79, 35.03]),
            (2, true, [2688.00, -4608.00, 42.19]),
        ],
    ),
    (
        12,
        0.6704892,
        &[
            (0, true, [256.00, -3840.00, 27.71]),
            (1, false, [2304.00, 4607.77, 34.42]),
            (2, true, [2688.00, -4608.00, 42.12]),
        ],
    ),
    (
        13,
        0.6838758,
        &[
            (0, true, [256.00, -3840.00, 26.12]),
            (1, false, [2304.00, 4607.74, 33.35]),
            (2, true, [2688.00, -4608.00, 41.92]),
        ],
    ),
    (
        14,
        0.700513,
        &[
            (0, true, [256.00, -3840.00, 23.90]),
            (1, false, [2304.00, 4607.71, 31.86]),
            (2, true, [2688.00, -4608.00, 41.50]),
        ],
    ),
    (
        15,
        0.7135946,
        &[
            (0, true, [256.00, -3839.98, 22.14]),
            (1, false, [2304.00, 4607.71, 30.51]),
            (2, true, [2688.00, -4608.00, 41.05]),
        ],
    ),
    (
        16,
        0.7262951,
        &[
            (0, true, [256.00, -3839.95, 20.54]),
            (1, false, [2304.00, 4607.71, 29.05]),
            (2, true, [2688.00, -4608.00, 40.51]),
        ],
    ),
    (
        17,
        0.7390455,
        &[
            (0, true, [256.00, -3839.92, 19.16]),
            (1, false, [2304.00, 4607.71, 27.42]),
            (2, true, [2688.00, -4608.00, 39.85]),
        ],
    ),
    (
        18,
        0.7517182,
        &[
            (0, true, [256.00, -3839.89, 18.04]),
            (1, false, [2304.00, 4607.71, 25.67]),
            (2, true, [2688.00, -4608.00, 39.10]),
        ],
    ),
    (
        19,
        0.7639655,
        &[
            (0, true, [256.00, -3839.86, 17.21]),
            (1, false, [2304.00, 4607.69, 23.97]),
            (2, true, [2688.00, -4608.00, 38.27]),
            (3, false, [2688.00, 4608.00, 36.00]),
        ],
    ),
    (
        20,
        0.7764661,
        &[
            (0, true, [256.00, -3839.84, 16.59]),
            (1, false, [2304.00, 4607.68, 22.36]),
            (2, true, [2688.00, -4608.00, 37.33]),
            (3, false, [2688.00, 4608.00, 38.77]),
        ],
    ),
    (
        21,
        0.7847999,
        &[
            (0, true, [256.00, -3839.83, 16.31]),
            (1, false, [2304.00, 4607.67, 21.40]),
            (2, true, [2688.00, -4608.00, 36.64]),
            (3, false, [2688.00, 4608.00, 38.68]),
        ],
    ),
    (
        22,
        0.7931339,
        &[
            (0, true, [256.00, -3839.82, 16.21]),
            (1, false, [2304.00, 4607.65, 20.54]),
            (2, true, [2688.00, -4608.00, 35.91]),
            (3, false, [2688.00, 4608.00, 38.53]),
        ],
    ),
    (
        23,
        0.8014674,
        &[
            (0, true, [256.00, -3839.82, 16.20]),
            (1, false, [2303.99, 4607.57, 19.80]),
            (2, true, [2688.00, -4608.00, 35.14]),
            (3, false, [2688.00, 4608.00, 38.34]),
        ],
    ),
    (
        24,
        0.8139679,
        &[
            (0, true, [256.00, -3839.82, 16.25]),
            (1, false, [2303.93, 4607.28, 18.90]),
            (2, true, [2688.00, -4608.00, 33.89]),
            (3, false, [2688.00, 4608.00, 37.97]),
        ],
    ),
    (
        25,
        0.8223016,
        &[
            (0, true, [256.00, -3839.82, 16.31]),
            (1, false, [2303.86, 4606.96, 18.45]),
            (2, true, [2688.00, -4608.00, 33.00]),
            (3, false, [2688.00, 4608.00, 37.66]),
        ],
    ),
    (
        26,
        0.8306352,
        &[
            (0, true, [256.00, -3839.82, 16.37]),
            (1, false, [2303.76, 4606.55, 18.09]),
            (2, true, [2688.00, -4608.00, 32.07]),
            (3, false, [2688.00, 4608.00, 37.32]),
        ],
    ),
    (
        27,
        0.8389691,
        &[
            (0, true, [256.00, -3839.82, 16.43]),
            (1, false, [2303.62, 4606.03, 17.91]),
            (2, true, [2688.00, -4608.00, 31.09]),
            (3, false, [2688.00, 4608.00, 36.92]),
        ],
    ),
    (
        28,
        0.8473032,
        &[
            (0, true, [256.00, -3839.82, 16.49]),
            (1, false, [2303.47, 4605.41, 17.86]),
            (2, true, [2688.00, -4608.00, 30.07]),
            (3, false, [2688.00, 4608.00, 36.49]),
        ],
    ),
    (
        29,
        0.8598043,
        &[
            (0, true, [256.00, -3839.82, 16.58]),
            (1, false, [2303.19, 4604.30, 17.89]),
            (2, true, [2688.00, -4608.00, 28.42]),
            (3, false, [2688.00, 4608.00, 35.74]),
            (4, false, [-2304.00, 4608.00, 36.00]),
        ],
    ),
    (
        30,
        0.8723051,
        &[
            (0, true, [256.00, -3839.82, 16.66]),
            (1, false, [2302.86, 4602.97, 17.97]),
            (2, true, [2688.00, -4607.97, 26.62]),
            (3, false, [2688.00, 4608.00, 34.90]),
            (4, false, [-2304.00, 4608.00, 42.18]),
        ],
    ),
    (
        31,
        0.8806389,
        &[
            (0, true, [256.00, -3839.82, 16.71]),
            (1, false, [2302.60, 4601.97, 18.03]),
            (2, true, [2687.99, -4607.86, 25.35]),
            (3, false, [2688.00, 4608.00, 34.28]),
            (4, false, [-2304.00, 4608.00, 42.10]),
        ],
    ),
    (
        32,
        0.8889727,
        &[
            (0, true, [256.00, -3839.82, 16.76]),
            (1, false, [2302.31, 4600.86, 18.09]),
            (2, true, [2687.95, -4607.66, 24.06]),
            (3, false, [2688.00, 4608.00, 33.62]),
            (4, false, [-2304.00, 4608.00, 41.98]),
        ],
    ),
    (
        33,
        0.8973062,
        &[
            (0, true, [256.00, -3839.82, 16.80]),
            (1, false, [2301.99, 4599.67, 18.15]),
            (2, true, [2687.88, -4607.35, 22.79]),
            (3, false, [2688.00, 4608.00, 32.91]),
            (4, false, [-2304.00, 4608.00, 41.81]),
        ],
    ),
    (
        34,
        0.9098077,
        &[
            (0, true, [256.00, -3839.82, 16.85]),
            (1, false, [2301.47, 4597.70, 18.24]),
            (2, true, [2687.73, -4606.70, 21.02]),
            (3, false, [2688.00, 4608.00, 31.76]),
            (4, false, [-2304.00, 4608.00, 41.47]),
        ],
    ),
    (
        35,
        0.9223086,
        &[
            (0, true, [256.00, -3839.82, 16.88]),
            (1, false, [2300.88, 4595.52, 18.31]),
            (2, true, [2687.51, -4605.83, 19.49]),
            (3, false, [2688.00, 4608.00, 30.47]),
            (4, false, [-2304.00, 4608.00, 41.03]),
        ],
    ),
    (
        36,
        0.9306425,
        &[
            (0, true, [256.00, -3839.82, 16.90]),
            (1, false, [2300.45, 4593.96, 18.36]),
            (2, true, [2687.34, -4605.12, 18.62]),
            (3, false, [2688.00, 4608.00, 29.52]),
            (4, false, [-2304.00, 4608.00, 40.69]),
        ],
    ),
    (
        37,
        0.9389765,
        &[
            (0, true, [256.00, -3839.82, 16.92]),
            (1, false, [2299.99, 4592.31, 18.41]),
            (2, true, [2687.14, -4604.31, 17.88]),
            (3, false, [2688.00, 4608.00, 28.51]),
            (4, false, [-2304.00, 4608.00, 40.29]),
        ],
    ),
    (
        38,
        0.9514782,
        &[
            (0, true, [256.00, -3839.82, 16.95]),
            (1, false, [2299.22, 4589.67, 18.47]),
            (2, true, [2686.79, -4602.93, 16.99]),
            (3, false, [2688.00, 4608.00, 26.86]),
            (4, false, [-2304.00, 4608.00, 39.62]),
        ],
    ),
    (
        39,
        0.9598118,
        &[
            (0, true, [256.00, -3839.82, 16.96]),
            (1, false, [2298.66, 4587.80, 18.50]),
            (2, true, [2686.53, -4601.88, 16.56]),
            (3, false, [2688.00, 4608.00, 25.70]),
            (4, false, [-2304.00, 4608.00, 39.11]),
            (5, true, [-2304.00, -4608.00, 36.00]),
        ],
    ),
];

fn live_opening_kickoff(stride: usize) -> KickoffEvent {
    let id = |index: u32| PlayerId::SplitScreen(index);
    let mut calculator = KickoffCalculator::new();
    let mut previous_time = None;
    // Replays the submission pattern of `dump-capture --stride`.
    for &(frame_number, time, cars) in LIVE_OPENING_KICKOFF_SPAWNS
        .iter()
        .filter(|(frame_number, ..)| (frame_number + 1) % stride == 0)
    {
        let players = cars
            .iter()
            .map(|&(index, is_team_0, location)| {
                player(id(index), is_team_0, glam::Vec3::from_array(location), 0.0)
            })
            .collect();
        calculator
            .update(
                &FrameInfo {
                    frame_number,
                    time,
                    dt: previous_time.map_or(0.0, |previous| time - previous),
                    seconds_remaining: Some(300),
                },
                &GameplayState {
                    ball_has_been_hit: Some(false),
                    ..GameplayState::default()
                },
                &ball(0.0),
                &PlayerFrameState { players },
                &TouchState::default(),
                &FrameEventsState::default(),
            )
            .unwrap();
        previous_time = Some(time);
    }
    let hit = GameplayState {
        ball_has_been_hit: Some(true),
        ..GameplayState::default()
    };
    calculator
        .update(
            &frame(428, 4.384667),
            &hit,
            &ball(0.0),
            &PlayerFrameState::default(),
            &TouchState {
                touch_events: vec![touch(id(2), true, 428, 4.384667)],
                ..TouchState::default()
            },
            &FrameEventsState::default(),
        )
        .unwrap();
    calculator
        .update(
            &frame(669, 6.39),
            &hit,
            &ball(0.0),
            &PlayerFrameState::default(),
            &TouchState::default(),
            &FrameEventsState::default(),
        )
        .unwrap();
    calculator.finish();
    calculator.events().last().unwrap().clone()
}

#[test]
fn kickoff_includes_players_spawning_after_it_is_armed_at_any_sample_rate() {
    let participants = |event: &KickoffEvent| {
        let mut players: Vec<_> = event
            .team_zero_taker
            .iter()
            .chain(&event.team_one_taker)
            .map(|taker| (taker.player.clone(), taker.spawn_position))
            .chain(
                event
                    .team_zero_non_takers
                    .iter()
                    .chain(&event.team_one_non_takers)
                    .map(|support| (support.player.clone(), support.spawn_position)),
            )
            .collect();
        players.sort_by_key(|(player, _)| format!("{player:?}"));
        players
    };
    let full_rate = live_opening_kickoff(1);
    let quarter_rate = live_opening_kickoff(4);
    assert_eq!(participants(&full_rate).len(), 6);
    assert_eq!(participants(&full_rate), participants(&quarter_rate));
    let blue_taker = full_rate.team_zero_taker.as_ref().unwrap();
    assert_eq!(blue_taker.player, PlayerId::SplitScreen(0));
    assert_eq!(
        blue_taker.spawn_position,
        KickoffSpawnPosition::OffCenterRight
    );
    assert_eq!(
        quarter_rate.team_zero_taker.as_ref().unwrap().player,
        PlayerId::SplitScreen(0)
    );
}
