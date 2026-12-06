use super::*;

fn player_id(id: u64) -> PlayerId {
    boxcars::RemoteId::Steam(id)
}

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

fn ball(position: glam::Vec3, velocity: glam::Vec3) -> BallFrameState {
    BallFrameState::Present(BallSample {
        rigid_body: rigid_body(position, velocity),
    })
}

fn player(
    id: u64,
    is_team_0: bool,
    position: glam::Vec3,
    boost_amount: Option<f32>,
) -> PlayerSample {
    PlayerSample {
        player_id: player_id(id),
        is_team_0,
        hitbox: default_car_hitbox(),
        rigid_body: Some(rigid_body(position, glam::Vec3::ZERO)),
        boost_amount,
        last_boost_amount: boost_amount,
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

fn live_play() -> LivePlayState {
    LivePlayState::active_play()
}

fn stoppage() -> LivePlayState {
    LivePlayState::new(GameplayPhase::PostGoal)
}

fn touch(frame_number: usize, time: f32, id: u64, is_team_0: bool) -> TouchEvent {
    TouchEvent {
        touch_id: None,
        time,
        frame: frame_number,
        team_is_team_0: is_team_0,
        player: Some(player_id(id)),
        player_position: None,
        closest_approach_distance: None,
        contact_local_ball_position: None,
        contact_local_hitbox_point: None,
        contact_world_hitbox_point: None,
        dodge_contact: false,
    }
}

fn touch_with_id(
    frame_number: usize,
    time: f32,
    id: u64,
    is_team_0: bool,
    touch_id: Option<u64>,
) -> TouchEvent {
    TouchEvent {
        touch_id,
        ..touch(frame_number, time, id, is_team_0)
    }
}

fn touch_state(touches: Vec<TouchEvent>) -> TouchState {
    TouchState {
        touch_events: touches,
        ..TouchState::default()
    }
}

fn goal_event(frame_number: usize, time: f32, scoring_team_is_team_0: bool) -> GoalEvent {
    GoalEvent {
        time,
        frame: frame_number,
        scoring_team_is_team_0,
        player: None,
        player_position: None,
        team_zero_score: None,
        team_one_score: None,
    }
}

fn no_demoed() -> HashSet<PlayerId> {
    HashSet::default()
}

/// Ball rolling toward an open attacking net.
fn dangerous_state() -> (BallFrameState, PlayerFrameState) {
    (
        ball(
            glam::Vec3::new(0.0, 4300.0, 93.0),
            glam::Vec3::new(0.0, 1400.0, 250.0),
        ),
        PlayerFrameState {
            players: vec![
                player(1, true, glam::Vec3::new(0.0, 4000.0, 17.0), Some(100.0)),
                player(5, true, glam::Vec3::new(-900.0, 2600.0, 17.0), Some(25.0)),
                player(2, false, glam::Vec3::new(2500.0, 1000.0, 17.0), Some(50.0)),
                player(6, false, glam::Vec3::new(-2500.0, 800.0, 17.0), Some(75.0)),
            ],
        },
    )
}

/// Slow midfield ball with the defense set; rated well under the threshold.
fn neutral_state() -> (BallFrameState, PlayerFrameState) {
    (
        ball(glam::Vec3::new(0.0, 0.0, 93.0), glam::Vec3::ZERO),
        PlayerFrameState {
            players: vec![
                player(1, true, glam::Vec3::new(0.0, -1000.0, 17.0), Some(100.0)),
                player(5, true, glam::Vec3::new(-1500.0, -2200.0, 17.0), Some(25.0)),
                player(2, false, glam::Vec3::new(0.0, 2000.0, 17.0), Some(50.0)),
                player(6, false, glam::Vec3::new(1200.0, 3200.0, 17.0), Some(75.0)),
            ],
        },
    )
}

#[allow(clippy::too_many_arguments)]
fn update(
    calculator: &mut ExpectedGoalsCalculator,
    frame_number: usize,
    time: f32,
    ball: &BallFrameState,
    players: &PlayerFrameState,
    events: FrameEventsState,
    touches: Vec<TouchEvent>,
    live: LivePlayState,
) {
    let gameplay = GameplayState::default();
    let mut threat_features = ThreatFeaturesState::default();
    threat_features.update(time, ball, players, &events, &HashMap::default(), &live);
    calculator
        .update_parts(
            &frame(frame_number, time),
            &gameplay,
            &events,
            &touch_state(touches),
            &threat_features,
        )
        .unwrap();
}

#[test]
fn feature_names_and_array_agree() {
    assert_eq!(ThreatFeatures::FEATURE_NAMES.len(), THREAT_FEATURE_COUNT);
    let (ball, players) = dangerous_state();
    let features = compute_threat_features(
        ball.position().unwrap(),
        ball.velocity().unwrap(),
        &players,
        &no_demoed(),
        &HashMap::default(),
        true,
    )
    .unwrap();
    assert_eq!(
        features.to_array().len(),
        ThreatFeatures::FEATURE_NAMES.len()
    );
    let mut names: Vec<_> = ThreatFeatures::FEATURE_NAMES.to_vec();
    names.sort_unstable();
    names.dedup();
    assert_eq!(
        names.len(),
        THREAT_FEATURE_COUNT,
        "feature names must be unique"
    );
}

#[test]
fn temporal_model_features_append_selected_causal_deltas_and_availability() {
    let base = ThreatFeatures {
        ball_state: [0.0; 6],
        ball_forward_y: 0.0,
        ball_dist_to_goal: 0.46,
        ball_height: 0.05,
        ball_speed: 0.0,
        ball_speed_toward_goal: 0.0,
        goal_open_angle: 0.11,
        on_target: 0.0,
        time_to_goal_line: 0.0,
        own_team: TeamThreatFeatures::default(),
        opponent_team: TeamThreatFeatures::default(),
    };
    let previous = ThreatFeatures {
        ball_speed: 0.2,
        own_team: TeamThreatFeatures {
            mean: PlayerThreatFeatures {
                boost: 0.25,
                ..PlayerThreatFeatures::default()
            },
            ..TeamThreatFeatures::default()
        },
        ..base
    };
    let current = ThreatFeatures {
        ball_speed: 0.5,
        own_team: TeamThreatFeatures {
            mean: PlayerThreatFeatures {
                boost: 0.75,
                ..PlayerThreatFeatures::default()
            },
            ..TeamThreatFeatures::default()
        },
        ..base
    };
    let model = ThreatModelFeatures::new(current, [Some(previous), None]);
    let values = model.to_array();
    let names = ThreatModelFeatures::feature_names();

    assert_eq!(names.len(), THREAT_MODEL_FEATURE_COUNT);
    assert_eq!(&values[..THREAT_FEATURE_COUNT], &current.to_array());
    assert_eq!(
        values[names
            .iter()
            .position(|name| *name == "delta_0.5s_ball_speed")
            .unwrap()],
        0.3
    );
    assert_eq!(
        values[names
            .iter()
            .position(|name| *name == "delta_0.5s_own_team_mean_boost")
            .unwrap()],
        0.5
    );
    assert_eq!(
        values[names
            .iter()
            .position(|name| *name == "history_0.5s_available")
            .unwrap()],
        1.0
    );
    let second_lag_start = THREAT_FEATURE_COUNT + THREAT_HISTORY_FEATURE_COUNT + 1;
    assert!(
        values[second_lag_start..THREAT_MODEL_FEATURE_COUNT - 1]
            .iter()
            .all(|value| *value == 0.0)
    );
    assert_eq!(values[THREAT_MODEL_FEATURE_COUNT - 1], 0.0);

    let mut unique_names = names.to_vec();
    unique_names.sort_unstable();
    unique_names.dedup();
    assert_eq!(unique_names.len(), THREAT_MODEL_FEATURE_COUNT);
}

#[test]
fn temporal_history_is_causal_and_resets_across_stoppages() {
    let (ball, players) = dangerous_state();
    let events = FrameEventsState::default();
    let mut state = ThreatFeaturesState::default();
    let availability_index = ThreatModelFeatures::feature_names()
        .iter()
        .position(|name| *name == "history_0.5s_available")
        .unwrap();

    state.update(
        0.0,
        &ball,
        &players,
        &events,
        &HashMap::default(),
        &live_play(),
    );
    assert_eq!(
        state.current_model().unwrap()[0].to_array()[availability_index],
        0.0
    );
    state.update(
        0.5,
        &ball,
        &players,
        &events,
        &HashMap::default(),
        &live_play(),
    );
    assert_eq!(
        state.current_model().unwrap()[0].to_array()[availability_index],
        1.0
    );

    state.update(
        0.6,
        &ball,
        &players,
        &events,
        &HashMap::default(),
        &stoppage(),
    );
    assert!(state.current_model().is_none());
    state.update(
        1.0,
        &ball,
        &players,
        &events,
        &HashMap::default(),
        &live_play(),
    );
    assert_eq!(
        state.current_model().unwrap()[0].to_array()[availability_index],
        0.0,
        "history from before the stoppage must not be reused"
    );
}

#[test]
fn features_are_bounded() {
    let (ball, players) = dangerous_state();
    let features = compute_threat_features(
        ball.position().unwrap(),
        ball.velocity().unwrap(),
        &players,
        &no_demoed(),
        &HashMap::default(),
        true,
    )
    .unwrap();
    for (name, value) in ThreatFeatures::FEATURE_NAMES
        .iter()
        .zip(features.to_array())
    {
        let bounds = if name.contains("_spread_") {
            0.0..=2.0
        } else {
            -1.0..=1.0
        };
        assert!(
            bounds.contains(&value),
            "feature {name} out of bounds: {value}"
        );
    }
}

/// A team-one attack that is the exact 180-degree rotation of a team-zero
/// attack must produce identical features: the attacking-frame normalization
/// is what makes one model serve both teams.
#[test]
fn mirrored_state_yields_identical_features_for_the_other_team() {
    let ball_position = glam::Vec3::new(800.0, 3900.0, 250.0);
    let ball_velocity = glam::Vec3::new(-300.0, 1200.0, 150.0);
    let mirror = |v: glam::Vec3| glam::Vec3::new(-v.x, -v.y, v.z);

    let players_team_zero_attacking = PlayerFrameState {
        players: vec![
            player(1, true, glam::Vec3::new(500.0, 3400.0, 17.0), Some(80.0)),
            player(2, true, glam::Vec3::new(-1200.0, 1500.0, 17.0), Some(20.0)),
            player(3, false, glam::Vec3::new(100.0, 4700.0, 17.0), Some(140.0)),
            player(4, false, glam::Vec3::new(900.0, 2500.0, 400.0), None),
        ],
    };
    let players_mirrored = PlayerFrameState {
        players: players_team_zero_attacking
            .players
            .iter()
            .map(|sample| {
                let mut mirrored = player(
                    match sample.player_id {
                        boxcars::RemoteId::Steam(id) => id,
                        _ => unreachable!(),
                    },
                    !sample.is_team_0,
                    mirror(sample.position().unwrap()),
                    sample.boost_amount,
                );
                mirrored.rigid_body.as_mut().unwrap().rotation = boxcars::Quaternion {
                    x: 0.0,
                    y: 0.0,
                    z: 1.0,
                    w: 0.0,
                };
                mirrored
            })
            .collect(),
    };

    let features_team_zero = compute_threat_features(
        ball_position,
        ball_velocity,
        &players_team_zero_attacking,
        &no_demoed(),
        &HashMap::default(),
        true,
    )
    .unwrap();
    let features_team_one = compute_threat_features(
        mirror(ball_position),
        mirror(ball_velocity),
        &players_mirrored,
        &no_demoed(),
        &HashMap::default(),
        false,
    )
    .unwrap();

    assert_eq!(features_team_zero.to_array(), features_team_one.to_array());
}

#[test]
fn ballistic_on_target_hand_computed_fixture() {
    // 820 uu from the goal line at 1400 uu/s: crosses at t = 0.5857s with
    // z = 100 + 250 t + 0.5 * (-650) t^2 = 100 + 146.4 - 111.5 = 134.9 -- in
    // the mouth, dead center.
    let position = glam::Vec3::new(0.0, 4300.0, 100.0);
    let velocity = glam::Vec3::new(0.0, 1400.0, 250.0);
    assert!(ballistic_on_target(
        &ArenaGeometry::STANDARD_GOAL_MOUTH,
        position,
        velocity
    ));
    let expected_time = (STANDARD_GOAL_LINE_Y - 4300.0) / 1400.0;
    assert!(
        (seconds_to_goal_plane(&ArenaGeometry::STANDARD_GOAL_MOUTH, position, velocity).unwrap()
            - expected_time)
            .abs()
            < 1e-6
    );

    // Same shot hit much higher: z at the line = 100 + 1200 * 0.5857 - 111.5
    // = 691.4 -- over the 642.775 crossbar.
    assert!(!ballistic_on_target(
        &ArenaGeometry::STANDARD_GOAL_MOUTH,
        glam::Vec3::new(0.0, 4300.0, 100.0),
        glam::Vec3::new(0.0, 1400.0, 1200.0),
    ));

    // Crossing x = 2000: wide of the 892.755 post.
    assert!(!ballistic_on_target(
        &ArenaGeometry::STANDARD_GOAL_MOUTH,
        glam::Vec3::new(2000.0, 4300.0, 100.0),
        glam::Vec3::new(0.0, 1400.0, 250.0),
    ));

    // Moving away from the goal: no crossing, no time-to-goal-line.
    assert!(
        seconds_to_goal_plane(
            &ArenaGeometry::STANDARD_GOAL_MOUTH,
            glam::Vec3::new(0.0, 4300.0, 100.0),
            glam::Vec3::new(0.0, -1400.0, 250.0),
        )
        .is_none()
    );
}

#[test]
fn touch_delta_event_carries_before_and_after_values() {
    let mut calculator = ExpectedGoalsCalculator::new();
    let (neutral_ball, neutral_players) = neutral_state();
    let (danger_ball, danger_players) = dangerous_state();

    update(
        &mut calculator,
        1,
        1.0,
        &neutral_ball,
        &neutral_players,
        FrameEventsState::default(),
        vec![],
        live_play(),
    );
    assert!(calculator.touch_events().is_empty());
    let neutral_value = calculator.current_values().unwrap()[0];

    update(
        &mut calculator,
        2,
        1.1,
        &danger_ball,
        &danger_players,
        FrameEventsState::default(),
        vec![touch(2, 1.1, 1, true)],
        live_play(),
    );

    let events = calculator.touch_events();
    assert_eq!(events.len(), 1);
    let event = &events[0];
    assert_eq!(event.player, Some(player_id(1)));
    assert!(event.team_is_team_0);
    assert!((event.value_before - neutral_value).abs() < 1e-6);
    assert_eq!(event.value_after, calculator.current_values().unwrap()[0]);
    assert!(
        event.delta() > 0.0,
        "turning a neutral ball into an on-target chance must be a positive delta"
    );
}

/// Two same-team touches on one frame share a single previous-frame ->
/// current-frame V transition; only the team's primary (latest,
/// best-evidence) touch may be credited or the accumulator double-counts it.
#[test]
fn simultaneous_same_team_touches_credit_one_event_for_the_frame_transition() {
    let mut calculator = ExpectedGoalsCalculator::new();
    let (neutral_ball, neutral_players) = neutral_state();
    let (danger_ball, danger_players) = dangerous_state();

    update(
        &mut calculator,
        1,
        1.0,
        &neutral_ball,
        &neutral_players,
        FrameEventsState::default(),
        vec![],
        live_play(),
    );
    let neutral_value = calculator.current_values().unwrap()[0];

    // Player 5's contact is backdated a frame; player 1's is the latest
    // contact and therefore the team's primary touch.
    update(
        &mut calculator,
        2,
        1.1,
        &danger_ball,
        &danger_players,
        FrameEventsState::default(),
        vec![touch(1, 1.05, 5, true), touch(2, 1.1, 1, true)],
        live_play(),
    );

    let events = calculator.touch_events();
    assert_eq!(
        events.len(),
        1,
        "one frame transition must be credited exactly once per team"
    );
    let event = &events[0];
    assert_eq!(event.player, Some(player_id(1)));
    assert!((event.value_before - neutral_value).abs() < 1e-6);
    assert_eq!(event.value_after, calculator.current_values().unwrap()[0]);
}

/// A cache-recovered touch is backdated: contact fields keep the touch's own
/// frame/time/id while the detection fields (which the ΔV brackets) carry the
/// processing frame.
#[test]
fn backdated_touch_keeps_contact_fields_and_detection_fields_separate() {
    let mut calculator = ExpectedGoalsCalculator::new();
    let (neutral_ball, neutral_players) = neutral_state();
    let (danger_ball, danger_players) = dangerous_state();

    update(
        &mut calculator,
        2,
        1.1,
        &neutral_ball,
        &neutral_players,
        FrameEventsState::default(),
        vec![],
        live_play(),
    );
    let neutral_value = calculator.current_values().unwrap()[0];

    update(
        &mut calculator,
        3,
        1.2,
        &danger_ball,
        &danger_players,
        FrameEventsState::default(),
        vec![touch_with_id(1, 0.95, 1, true, Some(42))],
        live_play(),
    );

    let events = calculator.touch_events();
    assert_eq!(events.len(), 1);
    let event = &events[0];
    assert_eq!(event.frame, 1, "contact frame comes from the touch");
    assert!(
        (event.time - 0.95).abs() < 1e-6,
        "contact time comes from the touch"
    );
    assert_eq!(event.touch_id, Some(42));
    assert_eq!(
        event.detection_frame, 3,
        "detection frame is the processing frame"
    );
    assert!((event.detection_time - 1.2).abs() < 1e-6);
    assert!(
        (event.value_before - neutral_value).abs() < 1e-6,
        "value_before brackets the detection frame, not the contact frame"
    );
    assert_eq!(event.value_after, calculator.current_values().unwrap()[0]);
}

#[test]
fn player_features_are_permutation_invariant_within_each_team() {
    let players = PlayerFrameState {
        players: vec![
            player(1, true, glam::Vec3::new(0.0, 2800.0, 17.0), Some(25.5)),
            player(2, true, glam::Vec3::new(500.0, 500.0, 17.0), Some(51.0)),
            player(3, false, glam::Vec3::new(0.0, 3600.0, 17.0), Some(76.5)),
            player(4, false, glam::Vec3::new(500.0, 4800.0, 17.0), Some(102.0)),
        ],
    };
    let dodge_available = HashMap::from_iter([
        (player_id(1), true),
        (player_id(2), false),
        (player_id(3), true),
        (player_id(4), false),
    ]);
    let features = compute_threat_features(
        glam::Vec3::new(0.0, 3000.0, 93.0),
        glam::Vec3::ZERO,
        &players,
        &no_demoed(),
        &dodge_available,
        true,
    )
    .unwrap();
    assert_eq!(features.own_team.mean.boost, 0.15);
    assert!((features.own_team.spread.boost - 0.1).abs() < 1e-6);
    assert!((features.opponent_team.mean.boost - 0.35).abs() < 1e-6);
    assert!((features.opponent_team.spread.boost - 0.1).abs() < 1e-6);
    assert_eq!(features.own_team.mean.dodge_available, 0.5);
    assert_eq!(features.own_team.spread.dodge_available, 1.0);
    assert_eq!(features.opponent_team.mean.dodge_available, 0.5);
    assert_eq!(features.opponent_team.spread.dodge_available, 1.0);

    let reordered_players = PlayerFrameState {
        players: players.players.iter().rev().cloned().collect(),
    };
    let reordered = compute_threat_features(
        glam::Vec3::new(0.0, 3000.0, 93.0),
        glam::Vec3::ZERO,
        &reordered_players,
        &no_demoed(),
        &dodge_available,
        true,
    )
    .unwrap();
    assert_eq!(features.to_array(), reordered.to_array());

    // The same frame with the defender demoed: no eligible defenders, and the
    // zero-roster guard keeps the feature finite.
    let demoed: HashSet<PlayerId> = [player_id(3)].into_iter().collect();
    let features_demoed = compute_threat_features(
        glam::Vec3::new(0.0, 3000.0, 93.0),
        glam::Vec3::ZERO,
        &players,
        &demoed,
        &dodge_available,
        true,
    )
    .unwrap();
    assert_eq!(features_demoed.opponent_team.mean.demoed, 0.5);
    assert_eq!(features_demoed.opponent_team.spread.demoed, 1.0);
}

/// A same-team goal arriving after the pending episode's goal grace has
/// passed must NOT upgrade the stale episode: it closes as the stoppage it
/// already was.
#[test]
fn goal_after_pending_grace_expiry_does_not_upgrade_episode() {
    let mut calculator = ExpectedGoalsCalculator::new();
    let (danger_ball, danger_players) = dangerous_state();

    update(
        &mut calculator,
        1,
        1.0,
        &danger_ball,
        &danger_players,
        FrameEventsState::default(),
        vec![],
        live_play(),
    );
    update(
        &mut calculator,
        2,
        1.1,
        &danger_ball,
        &danger_players,
        FrameEventsState::default(),
        vec![],
        stoppage(),
    );
    assert!(calculator.episode_events().is_empty());

    // Goal detection runs before stale-pending expiry within a frame, so
    // this goal (well past closed_at + grace) sees the pending episode.
    update(
        &mut calculator,
        3,
        20.0,
        &danger_ball,
        &danger_players,
        FrameEventsState {
            goal_events: vec![goal_event(3, 20.0, true)],
            ..FrameEventsState::default()
        },
        vec![],
        stoppage(),
    );

    let episodes = calculator.episode_events();
    assert_eq!(episodes.len(), 1);
    assert!(!episodes[0].ended_in_goal);
    assert_eq!(episodes[0].end_reason, ThreatEpisodeEndReason::Stoppage);
    assert_eq!(calculator.goal_records().len(), 1);
}

#[test]
fn episode_opens_above_threshold_and_closes_on_value_drop() {
    let mut calculator = ExpectedGoalsCalculator::new();
    let (neutral_ball, neutral_players) = neutral_state();
    let (danger_ball, danger_players) = dangerous_state();

    update(
        &mut calculator,
        1,
        1.0,
        &neutral_ball,
        &neutral_players,
        FrameEventsState::default(),
        vec![],
        live_play(),
    );
    assert!(calculator.episode_events().is_empty());

    // The touch that creates the chance opens the episode on the same frame.
    update(
        &mut calculator,
        2,
        1.1,
        &danger_ball,
        &danger_players,
        FrameEventsState::default(),
        vec![touch(2, 1.1, 1, true)],
        live_play(),
    );
    update(
        &mut calculator,
        3,
        1.2,
        &danger_ball,
        &danger_players,
        FrameEventsState::default(),
        vec![],
        live_play(),
    );
    assert!(calculator.episode_events().is_empty());
    let peak = calculator.current_values().unwrap()[0];
    assert!(peak > THREAT_EPISODE_THRESHOLD);

    update(
        &mut calculator,
        4,
        1.3,
        &neutral_ball,
        &neutral_players,
        FrameEventsState::default(),
        vec![],
        live_play(),
    );
    let neutral_value = calculator.current_values().unwrap()[0];

    let episodes = calculator.episode_events();
    assert_eq!(episodes.len(), 1);
    let episode = &episodes[0];
    assert!(episode.team_is_team_0);
    assert_eq!(episode.start_frame, 2);
    assert_eq!(episode.end_frame, 4);
    assert_eq!(episode.end_reason, ThreatEpisodeEndReason::ValueDropped);
    assert!(!episode.ended_in_goal);
    assert!((episode.peak_value - peak).abs() < 1e-6);
    // Threat is integrated over the episode's evaluated frames: the two
    // danger frames plus the sub-threshold frame that closed it, each
    // contributing V * dt / tau with dt = 0.1.
    let expected_integral =
        (2.0 * peak + neutral_value) * 0.1 / expected_goals_model::THREAT_HORIZON_SECONDS;
    assert!((episode.threat_integral - expected_integral).abs() < 1e-6);
    assert!(episode.threat_integral < episode.peak_value);
    assert_eq!(episode.credited_player, Some(player_id(1)));
}

#[test]
fn episode_hysteresis_keeps_small_threat_dips_in_one_incident() {
    let mut calculator = ExpectedGoalsCalculator::new();

    calculator.update_episodes(&frame(1, 1.0), [0.30, 0.0]);
    calculator.update_episodes(
        &frame(2, 1.1),
        [
            (THREAT_EPISODE_THRESHOLD + THREAT_EPISODE_END_THRESHOLD) * 0.5,
            0.0,
        ],
    );
    assert!(
        calculator.episode_events().is_empty(),
        "a dip inside the hysteresis band must not split the incident"
    );

    calculator.update_episodes(&frame(3, 1.2), [THREAT_EPISODE_END_THRESHOLD, 0.0]);
    let episodes = calculator.episode_events();
    assert_eq!(episodes.len(), 1);
    assert_eq!(episodes[0].start_frame, 1);
    assert_eq!(episodes[0].end_frame, 3);
}

#[test]
fn later_lower_value_touch_does_not_steal_episode_credit_from_peak_toucher() {
    let mut calculator = ExpectedGoalsCalculator::new();
    calculator.team_states[0].last_toucher = Some(player_id(1));

    calculator.update_episodes(&frame(1, 1.0), [0.5, 0.0]);
    calculator.emit_touch_events(
        &frame(2, 1.1),
        &touch_state(vec![touch(2, 1.1, 2, true)]),
        [0.3, 0.0],
        &ThreatFeaturesState::default(),
    );
    calculator.update_episodes(&frame(2, 1.1), [0.3, 0.0]);
    calculator.update_episodes(&frame(3, 1.2), [0.0, 0.0]);

    let episodes = calculator.episode_events();
    assert_eq!(episodes.len(), 1);
    assert_eq!(episodes[0].peak_value, 0.5);
    assert_eq!(episodes[0].credited_player, Some(player_id(1)));
}

#[test]
fn goal_closes_episode_with_goal_outcome() {
    let mut calculator = ExpectedGoalsCalculator::new();
    let (danger_ball, danger_players) = dangerous_state();

    update(
        &mut calculator,
        1,
        1.0,
        &danger_ball,
        &danger_players,
        FrameEventsState::default(),
        vec![touch(1, 1.0, 1, true)],
        live_play(),
    );
    assert!(calculator.episode_events().is_empty());

    // The goal frame: live play already over, goal event attributed.
    update(
        &mut calculator,
        2,
        1.1,
        &danger_ball,
        &danger_players,
        FrameEventsState {
            goal_events: vec![goal_event(2, 1.1, true)],
            ..FrameEventsState::default()
        },
        vec![],
        stoppage(),
    );

    let episodes = calculator.episode_events();
    assert_eq!(episodes.len(), 1);
    let episode = &episodes[0];
    assert!(episode.ended_in_goal);
    assert_eq!(episode.end_reason, ThreatEpisodeEndReason::Goal);
    assert_eq!(episode.credited_player, Some(player_id(1)));
    assert_eq!(calculator.goal_records().len(), 1);
}

/// A goal attributed a few frames *after* the stoppage that closed the
/// episode still upgrades it: stoppage-closed episodes wait pending for the
/// goal attribution.
#[test]
fn late_goal_attribution_resolves_pending_stoppage_episode_as_goal() {
    let mut calculator = ExpectedGoalsCalculator::new();
    let (danger_ball, danger_players) = dangerous_state();

    update(
        &mut calculator,
        1,
        1.0,
        &danger_ball,
        &danger_players,
        FrameEventsState::default(),
        vec![touch(1, 1.0, 1, true)],
        live_play(),
    );
    update(
        &mut calculator,
        2,
        1.1,
        &danger_ball,
        &danger_players,
        FrameEventsState::default(),
        vec![],
        stoppage(),
    );
    assert!(
        calculator.episode_events().is_empty(),
        "stoppage-closed episode must stay pending until the goal resolves"
    );

    update(
        &mut calculator,
        3,
        1.5,
        &danger_ball,
        &danger_players,
        FrameEventsState {
            goal_events: vec![goal_event(3, 1.5, true)],
            ..FrameEventsState::default()
        },
        vec![],
        stoppage(),
    );

    let episodes = calculator.episode_events();
    assert_eq!(episodes.len(), 1);
    assert!(episodes[0].ended_in_goal);
    assert_eq!(episodes[0].end_reason, ThreatEpisodeEndReason::Goal);
}

/// A stoppage with no following goal emits the episode as a plain stoppage
/// once the goal grace expires.
#[test]
fn pending_stoppage_episode_without_goal_resolves_as_stoppage() {
    let mut calculator = ExpectedGoalsCalculator::new();
    let (danger_ball, danger_players) = dangerous_state();

    update(
        &mut calculator,
        1,
        1.0,
        &danger_ball,
        &danger_players,
        FrameEventsState::default(),
        vec![],
        live_play(),
    );
    update(
        &mut calculator,
        2,
        1.1,
        &danger_ball,
        &danger_players,
        FrameEventsState::default(),
        vec![],
        stoppage(),
    );
    update(
        &mut calculator,
        3,
        20.0,
        &danger_ball,
        &danger_players,
        FrameEventsState::default(),
        vec![],
        stoppage(),
    );

    let episodes = calculator.episode_events();
    assert_eq!(episodes.len(), 1);
    assert!(!episodes[0].ended_in_goal);
    assert_eq!(episodes[0].end_reason, ThreatEpisodeEndReason::Stoppage);
}

#[test]
fn finish_closes_active_episode_as_replay_end() {
    let mut calculator = ExpectedGoalsCalculator::new();
    let (danger_ball, danger_players) = dangerous_state();

    update(
        &mut calculator,
        1,
        1.0,
        &danger_ball,
        &danger_players,
        FrameEventsState::default(),
        vec![],
        live_play(),
    );
    calculator.finish_calculation().unwrap();

    let episodes = calculator.episode_events();
    assert_eq!(episodes.len(), 1);
    assert_eq!(episodes[0].end_reason, ThreatEpisodeEndReason::ReplayEnd);
}

/// Constant V over N evaluated frames of known dt integrates to exactly
/// N * V * dt / tau (replay-end close: no extra closing-frame contribution).
#[test]
fn episode_threat_is_the_time_integral_of_v() {
    let mut calculator = ExpectedGoalsCalculator::new();
    let (danger_ball, danger_players) = dangerous_state();

    let frame_count = 3usize;
    for step in 0..frame_count {
        update(
            &mut calculator,
            step + 1,
            1.0 + step as f32 * 0.1,
            &danger_ball,
            &danger_players,
            FrameEventsState::default(),
            vec![],
            live_play(),
        );
    }
    let value = calculator.current_values().unwrap()[0];
    calculator.finish_calculation().unwrap();

    let episodes = calculator.episode_events();
    assert_eq!(episodes.len(), 1);
    let episode = &episodes[0];
    let expected = frame_count as f32 * value * 0.1 / expected_goals_model::THREAT_HORIZON_SECONDS;
    assert!(
        (episode.threat_integral - expected).abs() < 1e-6,
        "episode threat integral {} != N * V * dt / tau = {}",
        episode.threat_integral,
        expected
    );
    assert!((episode.peak_value - value).abs() < 1e-6);
}

/// The team's full-match integral accumulates on every evaluated live frame,
/// including sub-threshold ones where no episode ever opens.
#[test]
fn team_threat_integral_accumulates_sub_threshold_frames_without_episodes() {
    let mut calculator = ExpectedGoalsCalculator::new();
    let (neutral_ball, neutral_players) = neutral_state();

    let frame_count = 4usize;
    for step in 0..frame_count {
        update(
            &mut calculator,
            step + 1,
            1.0 + step as f32 * 0.1,
            &neutral_ball,
            &neutral_players,
            FrameEventsState::default(),
            vec![],
            live_play(),
        );
    }
    let value = calculator.current_values().unwrap()[0];
    assert!(value < THREAT_EPISODE_THRESHOLD);
    calculator.finish_calculation().unwrap();

    assert!(calculator.episode_events().is_empty());
    let integrals = calculator.team_threat_integrals();
    let expected =
        f64::from(frame_count as f32 * value * 0.1 / expected_goals_model::THREAT_HORIZON_SECONDS);
    assert!(integrals[0] > 0.0);
    assert!((integrals[0] - expected).abs() < 1e-6);
    assert!(integrals[1] > 0.0);

    // The accumulator's threat integral is fed from this state.
    let mut accumulator = ExpectedGoalsStatsAccumulator::new();
    accumulator.set_team_threat_integrals(integrals);
    accumulator.set_current_values(calculator.current_values());
    assert!((f64::from(accumulator.team_stats(true).threat_integral) - integrals[0]).abs() < 1e-6);
    assert!((f64::from(accumulator.team_stats(false).threat_integral) - integrals[1]).abs() < 1e-6);
    assert_eq!(accumulator.team_stats(true).current_threat, Some(value));
}

#[test]
fn accumulator_separates_touch_xg_deltas_and_episode_threat() {
    let mut accumulator = ExpectedGoalsStatsAccumulator::new();

    accumulator.apply_touch_event(&ThreatTouchEvent {
        xg: Some(0.15),
        pre_touch_features: None,
        time: 1.0,
        frame: 1,
        touch_id: None,
        detection_frame: 1,
        detection_time: 1.0,
        team_is_team_0: true,
        player: Some(player_id(1)),
        value_before: 0.05,
        value_after: 0.30,
    });
    // Signed change retains harmful as well as helpful touches.
    accumulator.apply_touch_event(&ThreatTouchEvent {
        xg: Some(0.15),
        pre_touch_features: None,
        time: 2.0,
        frame: 2,
        touch_id: None,
        detection_frame: 2,
        detection_time: 2.0,
        team_is_team_0: true,
        player: Some(player_id(1)),
        value_before: 0.30,
        value_after: 0.10,
    });
    accumulator.apply_episode_event(&ThreatEpisodeEvent {
        start_time: 1.0,
        start_frame: 1,
        end_time: 2.0,
        end_frame: 2,
        team_is_team_0: true,
        threat_integral: 0.4,
        peak_value: 0.6,
        peak_frame: 2,
        peak_time: 2.0,
        credited_player: Some(player_id(1)),
        ended_in_goal: true,
        end_reason: ThreatEpisodeEndReason::Goal,
    });
    accumulator.apply_touch_event(&ThreatTouchEvent {
        xg: None,
        pre_touch_features: None,
        time: 2.5,
        frame: 3,
        touch_id: None,
        detection_frame: 3,
        detection_time: 2.5,
        team_is_team_0: true,
        player: Some(player_id(1)),
        value_before: 0.1,
        value_after: 0.1,
    });
    // Team-only credit still advances the team's episode counters.
    accumulator.apply_episode_event(&ThreatEpisodeEvent {
        start_time: 3.0,
        start_frame: 3,
        end_time: 4.0,
        end_frame: 4,
        team_is_team_0: true,
        threat_integral: 0.2,
        peak_value: 0.3,
        peak_frame: 3,
        peak_time: 3.0,
        credited_player: None,
        ended_in_goal: false,
        end_reason: ThreatEpisodeEndReason::ValueDropped,
    });
    // Episode closure and integral refresh must not modify pre-touch xG.
    accumulator.set_team_threat_integrals([1.0, 0.25]);
    accumulator.set_current_values(Some([0.4, 0.1]));

    let player_stats = accumulator.player_stats().get(&player_id(1)).unwrap();
    assert!((player_stats.threat_added - 0.05).abs() < 1e-6);
    assert!((player_stats.xg - 0.3).abs() < 1e-6);
    assert_eq!(player_stats.credited_episode_count, 1);
    assert_eq!(player_stats.credited_goal_episode_count, 1);

    let team = accumulator.team_stats(true);
    assert!((team.xg - 0.3).abs() < 1e-6);
    assert_eq!(team.evaluated_touch_count, 2);
    assert_eq!(team.unavailable_touch_count, 1);
    assert!((team.threat_integral - 1.0).abs() < 1e-6);
    assert!((player_stats.threat_integral - 0.4).abs() < 1e-6);
    assert_eq!(team.current_threat, Some(0.4));
    assert_eq!(team.episode_count, 2);
    assert_eq!(team.goal_episode_count, 1);
    let other_team = accumulator.team_stats(false);
    assert_eq!(other_team.current_threat, Some(0.1));
    assert_eq!(other_team.episode_count, 0);
    assert!((other_team.threat_integral - 0.25).abs() < 1e-6);

    accumulator.set_current_values(None);
    assert_eq!(accumulator.team_stats(true).current_threat, None);
    assert_eq!(accumulator.team_stats(false).current_threat, None);
}

#[test]
fn pre_contact_features_exclude_contact_frame_and_do_not_cross_stoppages() {
    let (before, players) = neutral_state();
    let (after, _) = dangerous_state();
    let events = FrameEventsState::default();
    let mut state = ThreatFeaturesState::default();
    state.update(
        0.8,
        &before,
        &players,
        &events,
        &HashMap::default(),
        &live_play(),
    );
    let expected = state.current_model().unwrap()[0];
    state.update(
        0.9,
        &before,
        &players,
        &events,
        &HashMap::default(),
        &live_play(),
    );
    state.update(
        1.0,
        &after,
        &players,
        &events,
        &HashMap::default(),
        &live_play(),
    );
    assert_eq!(
        state
            .before_touch(1.0, true)
            .unwrap()
            .model_features()
            .current
            .ball_state,
        expected.current.ball_state
    );
    assert_ne!(
        state
            .before_touch(1.0, true)
            .unwrap()
            .model_features()
            .current
            .ball_state,
        state.current_model().unwrap()[0].current.ball_state
    );
    state.update(
        1.1,
        &after,
        &players,
        &events,
        &HashMap::default(),
        &stoppage(),
    );
    assert!(state.before_touch(1.0, true).is_some());
    state.update(
        1.2,
        &after,
        &players,
        &events,
        &HashMap::default(),
        &live_play(),
    );
    assert!(state.before_touch(1.2, true).is_none());
}

#[test]
fn live_segments_resolve_stoppages_but_censor_an_open_final_stretch() {
    let (ball, players) = neutral_state();
    let mut calculator = ExpectedGoalsCalculator::new();
    update(
        &mut calculator,
        1,
        1.0,
        &ball,
        &players,
        FrameEventsState::default(),
        vec![],
        live_play(),
    );
    update(
        &mut calculator,
        2,
        1.1,
        &ball,
        &players,
        FrameEventsState::default(),
        vec![],
        stoppage(),
    );
    update(
        &mut calculator,
        3,
        2.0,
        &ball,
        &players,
        FrameEventsState::default(),
        vec![],
        live_play(),
    );
    calculator.finish_calculation().unwrap();
    let segments = calculator.live_segments();
    assert_eq!(segments.len(), 2);
    assert!(segments[0].resolved);
    assert!(!segments[1].resolved);
    assert_eq!(segments[0].end_time, 1.1);
}

#[test]
fn goal_resolution_does_not_change_episode_threat_measurements() {
    let mut calculator = ExpectedGoalsCalculator::new();
    calculator.update_episodes(&frame(1, 1.0), [0.3, 0.0]);
    calculator.update_episodes(&frame(2, 1.1), [0.8, 0.0]);
    let mut scored = calculator.clone();
    scored.close_episode_as_goal(&frame(3, 1.2), 1.2, true);
    calculator.finish_calculation().unwrap();
    let success = &scored.episode_events()[0];
    let unresolved = &calculator.episode_events()[0];
    assert_eq!(success.peak_value, unresolved.peak_value);
    assert_eq!(success.threat_integral, unresolved.threat_integral);
}

#[test]
fn delayed_contact_after_stoppage_retains_pre_contact_features() {
    let (ball, players) = neutral_state();
    let mut features = ThreatFeaturesState::default();
    let mut calculator = ExpectedGoalsCalculator::new();
    let events = FrameEventsState::default();
    for (number, time, live, touches) in [
        (0, 0.8, live_play(), vec![]),
        (1, 0.9, live_play(), vec![]),
        (2, 1.0, stoppage(), vec![]),
        (3, 1.1, stoppage(), vec![touch(2, 1.0, 1, true)]),
    ] {
        features.update(time, &ball, &players, &events, &HashMap::default(), &live);
        calculator
            .update_parts(
                &frame(number, time),
                &GameplayState::default(),
                &events,
                &touch_state(touches),
                &features,
            )
            .unwrap();
    }
    let event = calculator.touch_events().last().unwrap();
    assert_eq!(event.time, 1.0);
    assert_eq!(event.detection_time, 1.1);
    assert!(event.pre_touch_features.is_some());
    assert_eq!(event.delta(), 0.0);
}

#[test]
fn missing_roster_during_live_play_censors_the_segment() {
    let (ball, players) = neutral_state();
    let mut features = ThreatFeaturesState::default();
    let mut calculator = ExpectedGoalsCalculator::new();
    let events = FrameEventsState::default();
    for (number, state) in [players, PlayerFrameState::default()].iter().enumerate() {
        let time = number as f32;
        features.update(
            time,
            &ball,
            state,
            &events,
            &HashMap::default(),
            &live_play(),
        );
        calculator
            .update_parts(
                &frame(number, time),
                &GameplayState::default(),
                &events,
                &TouchState::default(),
                &features,
            )
            .unwrap();
    }
    assert!(!calculator.live_segments()[0].resolved);
}

#[test]
fn post_goal_contact_cannot_create_another_opportunity() {
    let mut calculator = ExpectedGoalsCalculator::new();
    calculator.live_segments.push(ThreatLiveSegment {
        start_time: 0.0,
        end_time: 1.1,
        resolved: true,
        scoring_team_is_team_0: Some(true),
        goal_time: Some(1.0),
    });
    calculator.emit_touch_events(
        &frame(2, 1.1),
        &touch_state(vec![touch(2, 1.1, 1, true)]),
        [0.0; 2],
        &ThreatFeaturesState::default(),
    );
    assert!(calculator.touch_events().is_empty());
    calculator.emit_touch_events(
        &frame(3, 1.2),
        &touch_state(vec![touch(1, 1.0, 1, true)]),
        [0.0; 2],
        &ThreatFeaturesState::default(),
    );
    assert_eq!(calculator.touch_events().len(), 1);
}

#[test]
fn touch_xg_uses_pre_contact_state_instead_of_the_resulting_ball_flight() {
    let (ball, players) = neutral_state();
    let mut history = ThreatFeaturesState::default();
    let events = FrameEventsState::default();
    for time in [0.8, 0.9] {
        history.update(
            time,
            &ball,
            &players,
            &events,
            &HashMap::default(),
            &live_play(),
        );
    }
    let (danger_ball, danger_players) = dangerous_state();
    let mut probabilities = Vec::new();
    for (resulting_ball, resulting_players) in [(ball, players), (danger_ball, danger_players)] {
        let mut features = history.clone();
        features.update(
            1.0,
            &resulting_ball,
            &resulting_players,
            &events,
            &HashMap::default(),
            &live_play(),
        );
        let mut calculator = ExpectedGoalsCalculator::new();
        calculator
            .update_parts(
                &frame(3, 1.0),
                &GameplayState::default(),
                &events,
                &touch_state(vec![touch(3, 1.0, 1, true)]),
                &features,
            )
            .unwrap();
        let event = calculator.touch_events().last().unwrap();
        let probability = event.xg.expect("pre-contact history is available");
        assert!(probability > 0.0 && probability < 1.0);
        probabilities.push(probability);
    }
    assert_eq!(probabilities[0], probabilities[1]);
}

#[test]
fn goal_after_an_unknown_feature_gap_is_not_assigned_to_the_previous_segment() {
    let mut calculator = ExpectedGoalsCalculator::new();
    calculator.live_segments.push(ThreatLiveSegment {
        start_time: 0.0,
        end_time: 1.0,
        resolved: false,
        scoring_team_is_team_0: None,
        goal_time: None,
    });
    calculator.record_goal(&frame(3, 1.2), 1.2, true);
    assert_eq!(calculator.goal_records().len(), 1);
    assert_eq!(calculator.live_segments()[0].goal_time, None);
    assert!(!calculator.live_segments()[0].resolved);
}

#[test]
fn model_reflection_vectors_match_mirrored_world_features() {
    let mirror = |v: glam::Vec3| glam::Vec3::new(-v.x, v.y, v.z);
    for attacking_team in [true, false] {
        let mut original = Vec::new();
        let mut mirrored = Vec::new();
        for step in 0..3 {
            let mut players = neutral_state().1;
            for (index, sample) in players.players.iter_mut().enumerate() {
                let body = sample.rigid_body.as_mut().unwrap();
                body.location.x += 57.0 * step as f32;
                body.linear_velocity = Some(glam_to_vec(&glam::Vec3::new(
                    90.0 * (index + 1) as f32,
                    70.0,
                    30.0,
                )));
                let yaw = 0.3 + index as f32 * 0.5;
                body.rotation = boxcars::Quaternion {
                    x: 0.0,
                    y: 0.0,
                    z: (yaw * 0.5).sin(),
                    w: (yaw * 0.5).cos(),
                };
            }
            let mut reflected_players = players.clone();
            for sample in &mut reflected_players.players {
                let body = sample.rigid_body.as_mut().unwrap();
                body.location.x *= -1.0;
                body.linear_velocity.as_mut().unwrap().x *= -1.0;
                std::mem::swap(&mut body.rotation.z, &mut body.rotation.w);
            }
            let position = glam::Vec3::new(800.0 + step as f32 * 45.0, 2800.0, 200.0);
            let velocity = glam::Vec3::new(-350.0 + step as f32 * 10.0, 900.0, 50.0);
            original.push(
                compute_threat_features(
                    position,
                    velocity,
                    &players,
                    &no_demoed(),
                    &HashMap::default(),
                    attacking_team,
                )
                .unwrap(),
            );
            mirrored.push(
                compute_threat_features(
                    mirror(position),
                    mirror(velocity),
                    &reflected_players,
                    &no_demoed(),
                    &HashMap::default(),
                    attacking_team,
                )
                .unwrap(),
            );
        }
        let values = ThreatModelFeatures::new(original[2], [Some(original[1]), Some(original[0])])
            .to_entity_array();
        let reflected =
            ThreatModelFeatures::new(mirrored[2], [Some(mirrored[1]), Some(mirrored[0])])
                .to_entity_array();
        for signs in expected_goals_entity_model::entity_model_reflections() {
            for (index, name) in ThreatModelFeatures::entity_feature_names()
                .iter()
                .enumerate()
            {
                assert!(
                    (values[index] * signs[index] - reflected[index]).abs() < 2e-6,
                    "wrong reflection for {name}"
                );
            }
        }
    }
}

#[test]
fn threat_features_follow_the_arenas_goal_mouth_and_are_absent_without_one() {
    let (ball_state, players) = dangerous_state();
    let ball_sample = ball_state.sample().unwrap();
    let features_in = |arena: &ArenaGeometry| {
        compute_arena_threat_features(
            arena,
            ball_sample.position(),
            ball_sample.velocity(),
            &players,
            &no_demoed(),
            &HashMap::default(),
            true,
        )
    };

    assert!(features_in(&ArenaGeometry::HOOPS).is_none());
    assert!(features_in(&ArenaGeometry::DROPSHOT).is_none());

    // Throwback's goal line is 212 uu nearer: the same ball is closer to
    // scoring, and the shot that is on target there reaches it sooner.
    let standard = features_in(&ArenaGeometry::STANDARD_SOCCAR).unwrap();
    let throwback = features_in(&ArenaGeometry::THROWBACK_STADIUM).unwrap();
    assert!(throwback.ball_dist_to_goal < standard.ball_dist_to_goal);
    assert!(throwback.ball_forward_y > standard.ball_forward_y);
    assert!(throwback.time_to_goal_line > standard.time_to_goal_line);
    assert_eq!(throwback.on_target, 1.0);
}
