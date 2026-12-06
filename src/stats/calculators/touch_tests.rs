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

fn ball(x: f32, y: f32) -> BallFrameState {
    ball_with_velocity(x, y, glam::Vec3::ZERO)
}

fn ball_with_velocity(x: f32, y: f32, velocity: glam::Vec3) -> BallFrameState {
    ball_with_position_and_velocity(glam::Vec3::new(x, y, BALL_RADIUS_Z), velocity)
}

fn ball_with_position_and_velocity(position: glam::Vec3, velocity: glam::Vec3) -> BallFrameState {
    BallFrameState::Present(BallSample {
        rigid_body: rigid_body(position, velocity),
    })
}

fn frame(frame_number: usize) -> FrameInfo {
    FrameInfo {
        frame_number,
        time: frame_number as f32 * 0.1,
        dt: 0.1,
        seconds_remaining: None,
    }
}

fn possession(player_id: &PlayerId, is_team_0: bool) -> PossessionState {
    PossessionState {
        active_team_before_sample: Some(is_team_0),
        current_team_is_team_0: Some(is_team_0),
        active_player_before_sample: Some(player_id.clone()),
        current_player: Some(player_id.clone()),
        ..Default::default()
    }
}

fn touch_state(frame_number: usize, player_id: &PlayerId) -> TouchState {
    TouchState {
        touch_events: vec![TouchEvent {
            touch_id: None,
            time: frame_number as f32 * 0.1,
            frame: frame_number,
            team_is_team_0: true,
            player: Some(player_id.clone()),
            player_position: None,
            closest_approach_distance: None,
            contact_local_ball_position: None,
            contact_local_hitbox_point: None,
            contact_world_hitbox_point: None,
            dodge_contact: false,
        }],
        last_touch_player: Some(player_id.clone()),
        last_touch_team_is_team_0: Some(true),
        ..TouchState::default()
    }
}

fn dodge_contact_touch_state(frame_number: usize, player_id: &PlayerId) -> TouchState {
    TouchState {
        touch_events: vec![TouchEvent {
            touch_id: None,
            time: frame_number as f32 * 0.1,
            frame: frame_number,
            team_is_team_0: true,
            player: Some(player_id.clone()),
            player_position: None,
            closest_approach_distance: None,
            contact_local_ball_position: None,
            contact_local_hitbox_point: None,
            contact_world_hitbox_point: None,
            dodge_contact: true,
        }],
        last_touch_player: Some(player_id.clone()),
        last_touch_team_is_team_0: Some(true),
        ..TouchState::default()
    }
}

fn vertical_state(player_id: &PlayerId, height: f32) -> PlayerVerticalState {
    PlayerVerticalState {
        players: crate::util::hash::HashMap::from_iter([(
            player_id.clone(),
            PlayerVerticalSample::from_height(height),
        )]),
    }
}

fn player_frame_state(player_id: &PlayerId, position: glam::Vec3) -> PlayerFrameState {
    player_frame_state_with_dodge_active(player_id, position, false)
}

fn player_frame_state_with_dodge_active(
    player_id: &PlayerId,
    position: glam::Vec3,
    dodge_active: bool,
) -> PlayerFrameState {
    PlayerFrameState {
        players: vec![PlayerSample {
            player_id: player_id.clone(),
            is_team_0: true,
            hitbox: default_car_hitbox(),
            rigid_body: Some(rigid_body(position, glam::Vec3::ZERO)),
            boost_amount: None,
            last_boost_amount: None,
            boost_active: false,
            dodge_active,
            dodge_torque: None,
            powerslide_active: false,
            match_goals: None,
            match_assists: None,
            match_saves: None,
            match_shots: None,
            match_score: None,
        }],
    }
}

fn touch_stats_at_height(height: f32) -> TouchStats {
    let player_id = boxcars::RemoteId::Steam(1);
    let mut calculator = TouchCalculator::new();

    calculator
        .update(
            &frame(1),
            &ball(0.0, 0.0),
            &PlayerFrameState::default(),
            &vertical_state(&player_id, height),
            &RotationCalculator::default(),
            &touch_state(1, &player_id),
            &PossessionState::default(),
            &FiftyFiftyState::default(),
            &FrameEventsState::default(),
            &LivePlayState::active_play(),
        )
        .unwrap();

    calculator.player_stats().get(&player_id).unwrap().clone()
}

#[test]
fn below_aerial_minimum_touch_does_not_count_as_aerial_touch() {
    let stats = touch_stats_at_height(AERIAL_TOUCH_MIN_PLAYER_Z - 1.0);

    assert_eq!(stats.touch_count, 1);
    assert_eq!(stats.aerial_touch_count, 0);
    assert_eq!(stats.high_aerial_touch_count, 0);
    assert_eq!(
        stats.touch_count_with_labels(&[StatLabel::new("height_band", "ground")]),
        1
    );
}

#[test]
fn touch_at_aerial_minimum_counts_as_aerial_touch() {
    let stats = touch_stats_at_height(AERIAL_TOUCH_MIN_PLAYER_Z);

    assert_eq!(stats.touch_count, 1);
    assert_eq!(stats.aerial_touch_count, 1);
    assert_eq!(stats.high_aerial_touch_count, 0);
    assert_eq!(
        stats.touch_count_with_labels(&[StatLabel::new("height_band", "low_air")]),
        1
    );
}

#[test]
fn uncontrolled_ground_touch_with_medium_impulse_counts_as_medium_hit() {
    let player_id = boxcars::RemoteId::Steam(1);
    let mut calculator = TouchCalculator::new();

    calculator
        .update(
            &frame(0),
            &ball(0.0, 0.0),
            &PlayerFrameState::default(),
            &PlayerVerticalState::default(),
            &RotationCalculator::default(),
            &TouchState::default(),
            &PossessionState::default(),
            &FiftyFiftyState::default(),
            &FrameEventsState::default(),
            &LivePlayState::active_play(),
        )
        .unwrap();
    calculator
        .update(
            &frame(1),
            &ball_with_velocity(0.0, 0.0, glam::Vec3::new(0.0, 500.0, 0.0)),
            &PlayerFrameState::default(),
            &vertical_state(&player_id, 0.0),
            &RotationCalculator::default(),
            &touch_state(1, &player_id),
            &PossessionState::default(),
            &FiftyFiftyState::default(),
            &FrameEventsState::default(),
            &LivePlayState::active_play(),
        )
        .unwrap();

    let stats = calculator.player_stats().get(&player_id).unwrap();
    assert_eq!(stats.touch_count, 1);
    assert_eq!(stats.control_touch_count, 0);
    assert_eq!(stats.medium_hit_count, 1);
    assert_eq!(stats.dodge_hit_count(), 0);
}

#[test]
fn dodge_active_hit_counts_as_dodge_hit() {
    let player_id = boxcars::RemoteId::Steam(1);
    let mut calculator = TouchCalculator::new();

    calculator
        .update(
            &frame(0),
            &ball(0.0, 0.0),
            &PlayerFrameState::default(),
            &PlayerVerticalState::default(),
            &RotationCalculator::default(),
            &TouchState::default(),
            &PossessionState::default(),
            &FiftyFiftyState::default(),
            &FrameEventsState::default(),
            &LivePlayState::active_play(),
        )
        .unwrap();
    calculator
        .update(
            &frame(1),
            &ball_with_velocity(0.0, 0.0, glam::Vec3::new(0.0, 500.0, 0.0)),
            &player_frame_state_with_dodge_active(&player_id, glam::Vec3::ZERO, true),
            &vertical_state(&player_id, 0.0),
            &RotationCalculator::default(),
            &touch_state(1, &player_id),
            &PossessionState::default(),
            &FiftyFiftyState::default(),
            &FrameEventsState::default(),
            &LivePlayState::active_play(),
        )
        .unwrap();

    let stats = calculator.player_stats().get(&player_id).unwrap();
    assert_eq!(stats.touch_count, 1);
    assert_eq!(stats.medium_hit_count, 1);
    assert_eq!(stats.dodge_touch_count(), 1);
    assert_eq!(stats.dodge_hit_count(), 1);
    assert_eq!(
        stats.touch_count_with_labels(&[StatLabel::new("dodge_state", "dodge")]),
        1
    );
    assert_eq!(
        stats.touch_count_with_labels(&[
            StatLabel::new("kind", "medium_hit"),
            StatLabel::new("dodge_state", "dodge"),
        ]),
        1
    );
}

#[test]
fn touch_event_dodge_contact_flag_counts_as_dodge_hit() {
    let player_id = boxcars::RemoteId::Steam(1);
    let mut calculator = TouchCalculator::new();

    calculator
        .update(
            &frame(0),
            &ball(0.0, 0.0),
            &PlayerFrameState::default(),
            &PlayerVerticalState::default(),
            &RotationCalculator::default(),
            &TouchState::default(),
            &PossessionState::default(),
            &FiftyFiftyState::default(),
            &FrameEventsState::default(),
            &LivePlayState::active_play(),
        )
        .unwrap();
    calculator
        .update(
            &frame(1),
            &ball_with_velocity(0.0, 0.0, glam::Vec3::new(0.0, 500.0, 0.0)),
            &player_frame_state_with_dodge_active(&player_id, glam::Vec3::ZERO, false),
            &vertical_state(&player_id, 0.0),
            &RotationCalculator::default(),
            &dodge_contact_touch_state(1, &player_id),
            &PossessionState::default(),
            &FiftyFiftyState::default(),
            &FrameEventsState::default(),
            &LivePlayState::active_play(),
        )
        .unwrap();

    let stats = calculator.player_stats().get(&player_id).unwrap();
    assert_eq!(stats.dodge_touch_count(), 1);
    assert_eq!(stats.dodge_hit_count(), 1);
    assert_eq!(calculator.events()[0].tag("dodge_state"), Some("dodge"));
}

#[test]
fn dodge_byte_lagging_one_frame_upgrades_touch_to_dodge() {
    // Regression: the CarComponent_Dodge ReplicatedActive byte routinely
    // replicates a frame after the ball-hit it produced, so a flip-into-ball
    // contact is sampled on the one frame where the flag is not yet active. The
    // touch must still be recognized as a dodge contact once the byte flips on
    // within the lag-tolerance window.
    let player_id = boxcars::RemoteId::Steam(1);
    let mut calculator = TouchCalculator::new();

    calculator
        .update(
            &frame(0),
            &ball(0.0, 0.0),
            &PlayerFrameState::default(),
            &PlayerVerticalState::default(),
            &RotationCalculator::default(),
            &TouchState::default(),
            &PossessionState::default(),
            &FiftyFiftyState::default(),
            &FrameEventsState::default(),
            &LivePlayState::active_play(),
        )
        .unwrap();
    // The hit lands while the dodge byte still reads inactive.
    calculator
        .update(
            &frame(1),
            &ball_with_velocity(0.0, 0.0, glam::Vec3::new(0.0, 1500.0, 0.0)),
            &player_frame_state_with_dodge_active(&player_id, glam::Vec3::ZERO, false),
            &vertical_state(&player_id, 0.0),
            &RotationCalculator::default(),
            &touch_state(1, &player_id),
            &PossessionState::default(),
            &FiftyFiftyState::default(),
            &FrameEventsState::default(),
            &LivePlayState::active_play(),
        )
        .unwrap();
    assert_eq!(calculator.events()[0].tag("dodge_state"), Some("no_dodge"));
    // One frame later the dodge byte flips on (no new touch this frame).
    calculator
        .update(
            &frame(2),
            &ball_with_velocity(0.0, 0.0, glam::Vec3::new(0.0, 1500.0, 0.0)),
            &player_frame_state_with_dodge_active(&player_id, glam::Vec3::ZERO, true),
            &vertical_state(&player_id, 0.0),
            &RotationCalculator::default(),
            &TouchState::default(),
            &PossessionState::default(),
            &FiftyFiftyState::default(),
            &FrameEventsState::default(),
            &LivePlayState::active_play(),
        )
        .unwrap();

    assert_eq!(calculator.events()[0].tag("dodge_state"), Some("dodge"));
    let stats = calculator.player_stats().get(&player_id).unwrap();
    assert_eq!(stats.dodge_touch_count(), 1);
}

#[test]
fn dodge_byte_outside_tolerance_window_does_not_upgrade_touch() {
    // A dodge that activates well after the touch (beyond the lag tolerance) is
    // a separate maneuver and must not retroactively mark the touch a dodge.
    let player_id = boxcars::RemoteId::Steam(1);
    let mut calculator = TouchCalculator::new();

    calculator
        .update(
            &frame(0),
            &ball(0.0, 0.0),
            &PlayerFrameState::default(),
            &PlayerVerticalState::default(),
            &RotationCalculator::default(),
            &TouchState::default(),
            &PossessionState::default(),
            &FiftyFiftyState::default(),
            &FrameEventsState::default(),
            &LivePlayState::active_play(),
        )
        .unwrap();
    calculator
        .update(
            &frame(1),
            &ball_with_velocity(0.0, 0.0, glam::Vec3::new(0.0, 1500.0, 0.0)),
            &player_frame_state_with_dodge_active(&player_id, glam::Vec3::ZERO, false),
            &vertical_state(&player_id, 0.0),
            &RotationCalculator::default(),
            &touch_state(1, &player_id),
            &PossessionState::default(),
            &FiftyFiftyState::default(),
            &FrameEventsState::default(),
            &LivePlayState::active_play(),
        )
        .unwrap();
    // Dodge stays inactive until frame 5, by which point the touch (t=0.1) is
    // 0.4s old — comfortably past DODGE_LAG_TOLERANCE_SECONDS (0.25s), so the
    // dodge is a separate maneuver and the touch's pending upgrade has aged out.
    for (frame_number, dodge_active) in [
        (2usize, false),
        (3usize, false),
        (4usize, false),
        (5usize, true),
    ] {
        calculator
            .update(
                &frame(frame_number),
                &ball_with_velocity(0.0, 0.0, glam::Vec3::new(0.0, 1500.0, 0.0)),
                &player_frame_state_with_dodge_active(&player_id, glam::Vec3::ZERO, dodge_active),
                &vertical_state(&player_id, 0.0),
                &RotationCalculator::default(),
                &TouchState::default(),
                &PossessionState::default(),
                &FiftyFiftyState::default(),
                &FrameEventsState::default(),
                &LivePlayState::active_play(),
            )
            .unwrap();
    }

    assert_eq!(calculator.events()[0].tag("dodge_state"), Some("no_dodge"));
}

#[test]
fn controlled_ground_carry_touch_counts_as_control_despite_medium_impulse() {
    let player_id = boxcars::RemoteId::Steam(1);
    let mut calculator = TouchCalculator::new();

    calculator
        .update(
            &frame(0),
            &ball(0.0, 0.0),
            &PlayerFrameState::default(),
            &PlayerVerticalState::default(),
            &RotationCalculator::default(),
            &TouchState::default(),
            &PossessionState::default(),
            &FiftyFiftyState::default(),
            &FrameEventsState::default(),
            &LivePlayState::active_play(),
        )
        .unwrap();
    calculator
        .update(
            &frame(1),
            &ball_with_position_and_velocity(
                glam::Vec3::new(0.0, 0.0, ball_carry_min_ball_z(&BallShape::STANDARD)),
                glam::Vec3::new(0.0, 500.0, 0.0),
            ),
            &player_frame_state(&player_id, glam::Vec3::new(0.0, 0.0, 17.0)),
            &vertical_state(&player_id, 0.0),
            &RotationCalculator::default(),
            &touch_state(1, &player_id),
            &PossessionState::default(),
            &FiftyFiftyState::default(),
            &FrameEventsState::default(),
            &LivePlayState::active_play(),
        )
        .unwrap();

    let stats = calculator.player_stats().get(&player_id).unwrap();
    assert_eq!(stats.touch_count, 1);
    assert_eq!(stats.control_touch_count, 1);
    assert_eq!(stats.medium_hit_count, 0);
    assert_eq!(
        stats.touch_count_with_labels(&[StatLabel::new("kind", "control")]),
        1
    );
}

#[test]
fn touch_on_wall_gets_wall_surface_classification() {
    let player_id = boxcars::RemoteId::Steam(1);
    let mut calculator = TouchCalculator::new();
    let mut players = player_frame_state(&player_id, glam::Vec3::new(4079.0, 0.0, 360.0));
    players.players[0].rigid_body.as_mut().unwrap().rotation = glam_to_quat(
        &glam::Quat::from_rotation_arc(glam::Vec3::Z, -glam::Vec3::X),
    );

    calculator
        .update(
            &frame(1),
            &ball_with_position_and_velocity(glam::Vec3::new(3975.0, 0.0, 360.0), glam::Vec3::ZERO),
            &players,
            &vertical_state(&player_id, 360.0),
            &RotationCalculator::default(),
            &touch_state(1, &player_id),
            &PossessionState::default(),
            &FiftyFiftyState::default(),
            &FrameEventsState::default(),
            &LivePlayState::active_play(),
        )
        .unwrap();

    let stats = calculator.player_stats().get(&player_id).unwrap();
    assert_eq!(stats.touch_count, 1);
    assert_eq!(stats.wall_touch_count, 1);
    assert_eq!(
        stats.touch_count_with_labels(&[StatLabel::new("surface", "wall")]),
        1
    );
}

#[test]
fn credits_ball_travel_and_goal_advancement_to_possession_player() {
    let player_id = boxcars::RemoteId::Steam(1);
    let mut calculator = TouchCalculator::new();
    let initial_touch_state = touch_state(1, &player_id);
    let followup_touch_state = TouchState {
        last_touch_player: Some(player_id.clone()),
        last_touch_team_is_team_0: Some(true),
        ..TouchState::default()
    };

    calculator
        .update(
            &frame(1),
            &ball(0.0, 0.0),
            &PlayerFrameState::default(),
            &PlayerVerticalState::default(),
            &RotationCalculator::default(),
            &initial_touch_state,
            &possession(&player_id, true),
            &FiftyFiftyState::default(),
            &FrameEventsState::default(),
            &LivePlayState::active_play(),
        )
        .unwrap();
    calculator
        .update(
            &frame(2),
            &ball(0.0, 100.0),
            &PlayerFrameState::default(),
            &PlayerVerticalState::default(),
            &RotationCalculator::default(),
            &followup_touch_state,
            &possession(&player_id, true),
            &FiftyFiftyState::default(),
            &FrameEventsState::default(),
            &LivePlayState::active_play(),
        )
        .unwrap();
    calculator
        .update(
            &frame(3),
            &ball(40.0, 70.0),
            &PlayerFrameState::default(),
            &PlayerVerticalState::default(),
            &RotationCalculator::default(),
            &followup_touch_state,
            &possession(&player_id, true),
            &FiftyFiftyState::default(),
            &FrameEventsState::default(),
            &LivePlayState::active_play(),
        )
        .unwrap();

    let stats = calculator.player_stats().get(&player_id).unwrap();
    assert_eq!(stats.total_ball_travel_distance, 150.0);
    assert_eq!(stats.total_ball_advance_distance, 100.0);
    assert_eq!(stats.total_ball_retreat_distance, 30.0);
}

#[test]
fn skips_ball_movement_without_a_possession_player() {
    let player_id = boxcars::RemoteId::Steam(1);
    let mut calculator = TouchCalculator::new();
    let initial_touch_state = touch_state(1, &player_id);
    let followup_touch_state = TouchState {
        last_touch_player: Some(player_id.clone()),
        last_touch_team_is_team_0: Some(true),
        ..TouchState::default()
    };

    calculator
        .update(
            &frame(1),
            &ball(0.0, 0.0),
            &PlayerFrameState::default(),
            &PlayerVerticalState::default(),
            &RotationCalculator::default(),
            &initial_touch_state,
            &possession(&player_id, true),
            &FiftyFiftyState::default(),
            &FrameEventsState::default(),
            &LivePlayState::active_play(),
        )
        .unwrap();
    calculator
        .update(
            &frame(2),
            &ball(0.0, 100.0),
            &PlayerFrameState::default(),
            &PlayerVerticalState::default(),
            &RotationCalculator::default(),
            &followup_touch_state,
            &PossessionState::default(),
            &FiftyFiftyState::default(),
            &FrameEventsState::default(),
            &LivePlayState::active_play(),
        )
        .unwrap();
    calculator
        .update(
            &frame(3),
            &ball(0.0, 160.0),
            &PlayerFrameState::default(),
            &PlayerVerticalState::default(),
            &RotationCalculator::default(),
            &followup_touch_state,
            &possession(&player_id, true),
            &FiftyFiftyState::default(),
            &FrameEventsState::default(),
            &LivePlayState::active_play(),
        )
        .unwrap();

    let stats = calculator.player_stats().get(&player_id).unwrap();
    assert_eq!(stats.total_ball_travel_distance, 60.0);
    assert_eq!(stats.total_ball_advance_distance, 60.0);
}

#[test]
fn credits_fifty_fifty_direction_to_resolved_winner_not_last_touch() {
    let blue_player = boxcars::RemoteId::Steam(1);
    let orange_player = boxcars::RemoteId::Steam(2);
    let mut calculator = TouchCalculator::new();
    let initial_touch_state = TouchState {
        touch_events: vec![
            TouchEvent {
                touch_id: None,
                time: 0.1,
                frame: 1,
                team_is_team_0: true,
                player: Some(blue_player.clone()),
                player_position: None,
                closest_approach_distance: None,
                contact_local_ball_position: None,
                contact_local_hitbox_point: None,
                contact_world_hitbox_point: None,
                dodge_contact: false,
            },
            TouchEvent {
                touch_id: None,
                time: 0.1,
                frame: 1,
                team_is_team_0: false,
                player: Some(orange_player.clone()),
                player_position: None,
                closest_approach_distance: None,
                contact_local_ball_position: None,
                contact_local_hitbox_point: None,
                contact_world_hitbox_point: None,
                dodge_contact: false,
            },
        ],
        last_touch_player: Some(orange_player.clone()),
        last_touch_team_is_team_0: Some(false),
        ..TouchState::default()
    };
    let followup_touch_state = TouchState {
        last_touch_player: Some(orange_player.clone()),
        last_touch_team_is_team_0: Some(false),
        ..TouchState::default()
    };

    let active_fifty = ActiveFiftyFifty {
        start_time: 0.1,
        start_frame: 1,
        last_touch_time: 0.1,
        last_touch_frame: 1,
        is_kickoff: false,
        team_zero_player: Some(blue_player.clone()),
        team_one_player: Some(orange_player.clone()),
        team_zero_touch_time: Some(0.1),
        team_zero_touch_frame: Some(1),
        team_zero_dodge_contact: false,
        team_one_touch_time: Some(0.1),
        team_one_touch_frame: Some(1),
        team_one_dodge_contact: false,
        team_zero_position: [0.0, -100.0, 0.0],
        team_one_position: [0.0, 100.0, 0.0],
        midpoint: [0.0, 0.0, 0.0],
        plane_normal: [0.0, 1.0, 0.0],
    };
    let resolved_fifty = FiftyFiftyEvent {
        start_time: active_fifty.start_time,
        start_frame: active_fifty.start_frame,
        resolve_time: 0.3,
        resolve_frame: 3,
        is_kickoff: false,
        team_zero_player: active_fifty.team_zero_player.clone(),
        team_one_player: active_fifty.team_one_player.clone(),
        team_zero_touch_time: active_fifty.team_zero_touch_time,
        team_zero_touch_frame: active_fifty.team_zero_touch_frame,
        team_zero_dodge_contact: active_fifty.team_zero_dodge_contact,
        team_one_touch_time: active_fifty.team_one_touch_time,
        team_one_touch_frame: active_fifty.team_one_touch_frame,
        team_one_dodge_contact: active_fifty.team_one_dodge_contact,
        team_zero_position: active_fifty.team_zero_position,
        team_one_position: active_fifty.team_one_position,
        midpoint: active_fifty.midpoint,
        plane_normal: active_fifty.plane_normal,
        winning_team_is_team_0: Some(true),
        possession_team_is_team_0: None,
    };

    calculator
        .update(
            &frame(1),
            &ball(0.0, 0.0),
            &PlayerFrameState::default(),
            &PlayerVerticalState::default(),
            &RotationCalculator::default(),
            &initial_touch_state,
            &PossessionState::default(),
            &FiftyFiftyState {
                active_event: Some(active_fifty.clone()),
                ..FiftyFiftyState::default()
            },
            &FrameEventsState::default(),
            &LivePlayState::active_play(),
        )
        .unwrap();
    calculator
        .update(
            &frame(2),
            &ball(0.0, 100.0),
            &PlayerFrameState::default(),
            &PlayerVerticalState::default(),
            &RotationCalculator::default(),
            &followup_touch_state,
            &PossessionState::default(),
            &FiftyFiftyState {
                active_event: Some(active_fifty),
                ..FiftyFiftyState::default()
            },
            &FrameEventsState::default(),
            &LivePlayState::active_play(),
        )
        .unwrap();
    calculator
        .update(
            &frame(3),
            &ball(0.0, 170.0),
            &PlayerFrameState::default(),
            &PlayerVerticalState::default(),
            &RotationCalculator::default(),
            &followup_touch_state,
            &PossessionState::default(),
            &FiftyFiftyState {
                resolved_events: vec![resolved_fifty],
                ..FiftyFiftyState::default()
            },
            &FrameEventsState::default(),
            &LivePlayState::active_play(),
        )
        .unwrap();

    let blue_stats = calculator.player_stats().get(&blue_player).unwrap();
    assert_eq!(blue_stats.total_ball_travel_distance, 170.0);
    assert_eq!(blue_stats.total_ball_advance_distance, 170.0);
    assert_eq!(blue_stats.total_ball_retreat_distance, 0.0);
    let orange_stats = calculator.player_stats().get(&orange_player).unwrap();
    assert_eq!(orange_stats.total_ball_travel_distance, 0.0);
    assert_eq!(orange_stats.total_ball_advance_distance, 0.0);
    assert_eq!(orange_stats.total_ball_retreat_distance, 0.0);
}

fn rotation_player(player_id: PlayerId, is_team_0: bool, position: glam::Vec3) -> PlayerSample {
    PlayerSample {
        player_id,
        is_team_0,
        hitbox: default_car_hitbox(),
        rigid_body: Some(rigid_body(position, glam::Vec3::ZERO)),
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

#[test]
fn touch_events_capture_rotation_role_and_play_depth() {
    let toucher = boxcars::RemoteId::Steam(1);
    let teammate = boxcars::RemoteId::Steam(2);
    let mut rotation = RotationCalculator::with_config(RotationCalculatorConfig {
        first_man_debounce_seconds: 0.0,
        ..RotationCalculatorConfig::default()
    });
    let players = PlayerFrameState {
        players: vec![
            rotation_player(toucher.clone(), true, glam::Vec3::new(0.0, -2000.0, 17.0)),
            rotation_player(teammate.clone(), true, glam::Vec3::new(0.0, -300.0, 17.0)),
            rotation_player(
                boxcars::RemoteId::Steam(3),
                false,
                glam::Vec3::new(3000.0, 3000.0, 17.0),
            ),
            rotation_player(
                boxcars::RemoteId::Steam(4),
                false,
                glam::Vec3::new(-3000.0, 3000.0, 17.0),
            ),
        ],
    };
    let gameplay = GameplayState {
        ball_has_been_hit: Some(true),
        current_in_game_team_player_counts: [2, 2],
        ..GameplayState::default()
    };
    rotation
        .update(
            &frame(1),
            &gameplay,
            &ball(0.0, 0.0),
            &players,
            &FrameEventsState::default(),
            &LivePlayState::active_play(),
        )
        .unwrap();
    assert_eq!(
        rotation.current_role_and_depth(&toucher),
        (RoleState::SecondMan, PlayDepthState::BehindPlay)
    );

    let mut calculator = TouchCalculator::new();
    calculator
        .update(
            &frame(1),
            &ball(0.0, 0.0),
            &players,
            &vertical_state(&toucher, 0.0),
            &rotation,
            &touch_state(1, &toucher),
            &PossessionState::default(),
            &FiftyFiftyState::default(),
            &FrameEventsState::default(),
            &LivePlayState::active_play(),
        )
        .unwrap();

    let event = &calculator.events()[0];
    assert_eq!(event.role, RoleState::SecondMan);
    assert_eq!(event.play_depth, PlayDepthState::BehindPlay);

    let stats = calculator.player_stats().get(&toucher).unwrap();
    assert_eq!(stats.touches_as_second_man(), 1);
    assert_eq!(stats.touches_as_first_man(), 0);
    assert_eq!(stats.touches_as_third_man(), 0);
    assert_eq!(stats.touches_behind_play(), 1);
    assert_eq!(stats.touches_ahead_of_play(), 0);
}

#[test]
fn touch_with_default_rotation_state_records_unknown_role_and_depth() {
    let stats = touch_stats_at_height(0.0);

    assert_eq!(stats.touch_count, 1);
    assert_eq!(stats.touch_count_with_role(RoleState::Unknown), 1);
    assert_eq!(
        stats.touch_count_with_play_depth(PlayDepthState::Unknown),
        1
    );
    assert_eq!(stats.touches_as_first_man(), 0);
    assert_eq!(stats.touches_as_second_man(), 0);
    assert_eq!(stats.touches_as_third_man(), 0);
}

#[test]
fn touch_classification_events_follow_chronological_touch_event_order() {
    let player = boxcars::RemoteId::Steam(1);
    let early_touch = TouchEvent {
        touch_id: None,
        time: 0.1,
        frame: 1,
        team_is_team_0: true,
        player: Some(player.clone()),
        player_position: None,
        closest_approach_distance: Some(2.0),
        contact_local_ball_position: None,
        contact_local_hitbox_point: None,
        contact_world_hitbox_point: None,
        dodge_contact: false,
    };
    let late_touch = TouchEvent {
        touch_id: None,
        time: 0.4,
        frame: 4,
        team_is_team_0: true,
        player: Some(player.clone()),
        player_position: None,
        closest_approach_distance: Some(0.0),
        contact_local_ball_position: None,
        contact_local_hitbox_point: None,
        contact_world_hitbox_point: None,
        dodge_contact: false,
    };
    let touch_state = TouchState {
        touch_events: vec![early_touch, late_touch.clone()],
        last_touch: Some(late_touch),
        last_touch_player: Some(player.clone()),
        last_touch_team_is_team_0: Some(true),
    };
    let mut calculator = TouchCalculator::new();

    calculator
        .update(
            &frame(4),
            &ball(0.0, 0.0),
            &player_frame_state(&player, glam::Vec3::new(0.0, 0.0, BALL_RADIUS_Z)),
            &PlayerVerticalState::default(),
            &RotationCalculator::default(),
            &touch_state,
            &PossessionState::default(),
            &FiftyFiftyState::default(),
            &FrameEventsState::default(),
            &LivePlayState::active_play(),
        )
        .unwrap();

    let events = calculator.new_events();
    assert_eq!(events.len(), 2);
    assert_eq!(events[0].frame, 1);
    assert_eq!(events[1].frame, 4);
}

#[test]
fn soft_touch_followed_by_staying_with_ball_upgrades_intention_to_control() {
    let player_id = boxcars::RemoteId::Steam(1);
    let mut calculator = TouchCalculator::new();
    let followup_touch_state = TouchState {
        last_touch_player: Some(player_id.clone()),
        last_touch_team_is_team_0: Some(true),
        ..TouchState::default()
    };

    calculator
        .update(
            &frame(1),
            &ball(0.0, 0.0),
            &player_frame_state(&player_id, glam::Vec3::new(0.0, 0.0, 17.0)),
            &vertical_state(&player_id, 0.0),
            &RotationCalculator::default(),
            &touch_state(1, &player_id),
            &PossessionState::default(),
            &FiftyFiftyState::default(),
            &FrameEventsState::default(),
            &LivePlayState::active_play(),
        )
        .unwrap();

    assert_eq!(calculator.events()[0].tag("action"), None);
    assert_eq!(calculator.events()[0].tag("possession"), None);
    assert_eq!(calculator.events()[0].tag("reception"), Some("first_touch"));

    // Stay glued to the (stationary) ball until the control-follow window
    // ages out and resolves.
    for frame_number in 2..=15 {
        calculator
            .update(
                &frame(frame_number),
                &ball(0.0, 0.0),
                &player_frame_state(&player_id, glam::Vec3::new(0.0, 0.0, 17.0)),
                &vertical_state(&player_id, 0.0),
                &RotationCalculator::default(),
                &followup_touch_state,
                &PossessionState::default(),
                &FiftyFiftyState::default(),
                &FrameEventsState::default(),
                &LivePlayState::active_play(),
            )
            .unwrap();
    }

    assert_eq!(calculator.events()[0].tag("possession"), Some("control"));
    assert_eq!(calculator.events()[0].tag("action"), None);
    let stats = calculator.player_stats().get(&player_id).unwrap();
    assert_eq!(stats.possession_count("control"), 1);
    assert_eq!(stats.first_touch_possession_count("control"), 1);
    assert_eq!(stats.first_touch_count, 1);
}

#[test]
fn touch_where_ball_leaves_the_player_has_no_action_or_possession() {
    let player_id = boxcars::RemoteId::Steam(1);
    let mut calculator = TouchCalculator::new();
    let followup_touch_state = TouchState {
        last_touch_player: Some(player_id.clone()),
        last_touch_team_is_team_0: Some(true),
        ..TouchState::default()
    };

    calculator
        .update(
            &frame(1),
            &ball_with_velocity(0.0, 0.0, glam::Vec3::new(1000.0, 0.0, 0.0)),
            &player_frame_state(&player_id, glam::Vec3::new(0.0, -100.0, 17.0)),
            &vertical_state(&player_id, 0.0),
            &RotationCalculator::default(),
            &touch_state(1, &player_id),
            &PossessionState::default(),
            &FiftyFiftyState::default(),
            &FrameEventsState::default(),
            &LivePlayState::active_play(),
        )
        .unwrap();

    // The ball races away while the player stays put.
    for frame_number in 2..=15 {
        let time = frame_number as f32 * 0.1;
        calculator
            .update(
                &frame(frame_number),
                &ball_with_velocity(time * 1000.0, 0.0, glam::Vec3::new(1000.0, 0.0, 0.0)),
                &player_frame_state(&player_id, glam::Vec3::new(0.0, -100.0, 17.0)),
                &vertical_state(&player_id, 0.0),
                &RotationCalculator::default(),
                &followup_touch_state,
                &PossessionState::default(),
                &FiftyFiftyState::default(),
                &FrameEventsState::default(),
                &LivePlayState::active_play(),
            )
            .unwrap();
    }

    // No recognized action and no possession outcome: the touch carries neither
    // an action nor a possession tag (no "neutral" catch-all), so it contributes
    // no intention count at all.
    assert_eq!(calculator.events()[0].tag("action"), None);
    assert_eq!(calculator.events()[0].tag("possession"), None);
    let stats = calculator.player_stats().get(&player_id).unwrap();
    assert_eq!(stats.possession_count("control"), 0);
    assert_eq!(stats.touch_count, 1);
}

/// Drives one live-play frame through the calculator with the given ball,
/// touch, and frame-events state, holding the toucher parked away from the ball.
#[allow(clippy::too_many_arguments)]
fn update_frame(
    calculator: &mut TouchCalculator,
    player_id: &PlayerId,
    frame_number: usize,
    ball: &BallFrameState,
    touch_state: &TouchState,
    events_state: &FrameEventsState,
) {
    calculator
        .update(
            &frame(frame_number),
            ball,
            &player_frame_state(player_id, glam::Vec3::new(0.0, -2000.0, 17.0)),
            &vertical_state(player_id, 17.0),
            &RotationCalculator::default(),
            touch_state,
            &possession(player_id, true),
            &FiftyFiftyState::default(),
            events_state,
            &LivePlayState::active_play(),
        )
        .unwrap();
}

fn goal_events_state(player_id: &PlayerId, time: f32, frame_number: usize) -> FrameEventsState {
    FrameEventsState {
        goal_events: vec![GoalEvent {
            time,
            frame: frame_number,
            scoring_team_is_team_0: true,
            player: Some(player_id.clone()),
            player_position: None,
            team_zero_score: None,
            team_one_score: None,
        }],
        ..FrameEventsState::default()
    }
}

fn stat_events_state(
    player_id: &PlayerId,
    time: f32,
    frame_number: usize,
    kind: PlayerStatEventKind,
) -> FrameEventsState {
    FrameEventsState {
        player_stat_events: vec![PlayerStatEvent {
            time,
            frame: frame_number,
            player: player_id.clone(),
            player_position: None,
            is_team_0: true,
            kind,
            shot: None,
        }],
        ..FrameEventsState::default()
    }
}

#[test]
fn settled_free_flight_trajectory_upgrades_touch_to_shot() {
    let player_id = boxcars::RemoteId::Steam(1);
    let mut calculator = TouchCalculator::new();

    // Touch frame: ball not yet moving goalward, so it reads as a non-shot.
    update_frame(
        &mut calculator,
        &player_id,
        1,
        &ball(0.0, 0.0),
        &touch_state(1, &player_id),
        &FrameEventsState::default(),
    );
    assert_eq!(calculator.events()[0].tag("action"), None);

    // Free flight: the settled trajectory is screaming into the opponent mouth.
    let goalward = ball_with_position_and_velocity(
        glam::Vec3::new(0.0, 4000.0, BALL_RADIUS_Z),
        glam::Vec3::new(0.0, 2500.0, 0.0),
    );
    for frame_number in 2..=4 {
        update_frame(
            &mut calculator,
            &player_id,
            frame_number,
            &goalward,
            &TouchState::default(),
            &FrameEventsState::default(),
        );
    }
    calculator.finish();

    assert_eq!(calculator.events()[0].tag("action"), Some("shot"));
}

#[test]
fn scored_goal_upgrades_scorers_last_touch_to_shot() {
    let player_id = boxcars::RemoteId::Steam(1);
    let mut calculator = TouchCalculator::new();

    // A soft non-shot touch that nonetheless ends up in the net.
    update_frame(
        &mut calculator,
        &player_id,
        1,
        &ball(0.0, 0.0),
        &touch_state(1, &player_id),
        &FrameEventsState::default(),
    );
    assert_eq!(calculator.events()[0].tag("action"), None);

    update_frame(
        &mut calculator,
        &player_id,
        5,
        &ball(0.0, 0.0),
        &TouchState::default(),
        &goal_events_state(&player_id, 0.5, 5),
    );

    assert_eq!(calculator.events()[0].tag("action"), Some("shot"));
}

#[test]
fn replay_shot_stat_after_touch_upgrades_touch_to_shot() {
    let player_id = boxcars::RemoteId::Steam(1);
    let mut calculator = TouchCalculator::new();

    update_frame(
        &mut calculator,
        &player_id,
        1,
        &ball(0.0, 0.0),
        &touch_state(1, &player_id),
        &FrameEventsState::default(),
    );
    assert_eq!(calculator.events()[0].tag("action"), None);

    // The replay shot counter increments a few frames after the touch.
    update_frame(
        &mut calculator,
        &player_id,
        5,
        &ball(0.0, 0.0),
        &TouchState::default(),
        &stat_events_state(&player_id, 0.5, 5, PlayerStatEventKind::Shot),
    );

    assert_eq!(calculator.events()[0].tag("action"), Some("shot"));
}

#[test]
fn off_target_free_flight_leaves_touch_unchanged() {
    let player_id = boxcars::RemoteId::Steam(1);
    let mut calculator = TouchCalculator::new();

    update_frame(
        &mut calculator,
        &player_id,
        1,
        &ball(0.0, 0.0),
        &touch_state(1, &player_id),
        &FrameEventsState::default(),
    );

    // Fast and settled, but flying away from the opponent goal.
    let away = ball_with_position_and_velocity(
        glam::Vec3::new(0.0, 0.0, BALL_RADIUS_Z),
        glam::Vec3::new(0.0, -2500.0, 0.0),
    );
    for frame_number in 2..=4 {
        update_frame(
            &mut calculator,
            &player_id,
            frame_number,
            &away,
            &TouchState::default(),
            &FrameEventsState::default(),
        );
    }
    calculator.finish();

    assert_ne!(calculator.events()[0].tag("action"), Some("shot"));
}

type RecordedTouchFrame = (
    usize,
    f32,
    [f32; 3],
    [f32; 3],
    [f32; 3],
    [f32; 4],
    [f32; 3],
    bool,
);

// Live capture final-3 at 120 Hz: car 2 hits the ball on frame 46497 during a
// jump; the ball has its full impulse a frame later and the dodge begins on
// frame 46501, 34 ms after the touch.
#[allow(clippy::excessive_precision)]
const LIVE_JUMP_TOUCH_THEN_DODGE: &[RecordedTouchFrame] = &[
    (
        46496,
        395.073100,
        [-2255.131, -1054.398, 92.670],
        [563.035, -1168.891, 0.000],
        [-2330.928, -898.055, 40.886],
        [0.002, 0.004, -0.565, 0.825],
        [865.761, -2090.151, 304.210],
        false,
    ),
    (
        46497,
        395.081400,
        [-2249.483, -1066.716, 92.924],
        [665.554, -1447.167, 25.467],
        [-2323.868, -915.044, 43.333],
        [-0.000, 0.001, -0.566, 0.824],
        [848.562, -2043.540, 294.207],
        false,
    ),
    (
        46498,
        395.089800,
        [-2241.372, -1084.868, 93.868],
        [1139.483, -2462.986, 168.714],
        [-2317.066, -931.342, 45.662],
        [-0.008, -0.007, -0.565, 0.825],
        [819.641, -1965.161, 281.079],
        false,
    ),
    (
        46499,
        395.098100,
        [-2231.850, -1105.465, 95.236],
        [1139.193, -2462.356, 163.254],
        [-2310.242, -947.710, 47.957],
        [-0.015, -0.015, -0.564, 0.825],
        [819.641, -1965.161, 275.659],
        false,
    ),
    (
        46500,
        395.106500,
        [-2222.359, -1125.983, 96.551],
        [1138.903, -2461.726, 157.794],
        [-2303.412, -964.092, 50.208],
        [-0.022, -0.022, -0.563, 0.826],
        [819.641, -1965.161, 270.239],
        false,
    ),
    (
        46501,
        395.114900,
        [-2212.868, -1146.494, 97.823],
        [1138.613, -2461.096, 152.333],
        [-2296.055, -980.779, 52.305],
        [-0.027, -0.027, -0.562, 0.826],
        [882.767, -2001.885, 251.907],
        true,
    ),
    (
        46502,
        395.123200,
        [-2203.382, -1167.000, 99.048],
        [1138.323, -2460.466, 146.873],
        [-2287.815, -997.979, 54.180],
        [-0.030, -0.025, -0.561, 0.827],
        [988.831, -2063.649, 224.806],
        true,
    ),
];

// Live capture soak-3 at 120 Hz: car 5 touches on frame 27550 and its dodge is
// active two frames later with the car still against the ball.
#[allow(clippy::excessive_precision)]
const LIVE_TOUCH_WITH_DODGE_TWO_TICKS_LATER: &[RecordedTouchFrame] = &[
    (
        27549,
        235.136800,
        [2898.128, 3372.940, 102.075],
        [967.236, -387.879, -92.590],
        [2900.737, 3536.930, 51.187],
        [0.002, 0.004, -0.299, 0.954],
        [1087.501, -777.321, 311.791],
        false,
    ),
    (
        27550,
        235.145100,
        [2906.198, 3369.670, 101.275],
        [968.020, -392.652, -95.397],
        [2909.796, 3530.457, 53.733],
        [0.002, 0.004, -0.297, 0.955],
        [1087.329, -776.509, 305.940],
        false,
    ),
    (
        27551,
        235.153400,
        [2914.707, 3364.183, 101.581],
        [949.606, -1012.256, 79.050],
        [2918.777, 3524.346, 56.042],
        [0.002, 0.006, -0.293, 0.956],
        [1078.181, -733.411, 277.660],
        false,
    ),
    (
        27552,
        235.161800,
        [2922.617, 3355.753, 102.191],
        [949.356, -1011.996, 73.610],
        [2927.718, 3518.129, 58.311],
        [0.001, 0.008, -0.288, 0.958],
        [1073.486, -746.190, 272.240],
        true,
    ),
];

fn recorded_touch_dodge_state(
    frames: &[RecordedTouchFrame],
    touch_frame: usize,
    dodge_active_lags_contact: bool,
    locally_simulated: Option<PlayerId>,
) -> Option<String> {
    let player_id = boxcars::RemoteId::Steam(1);
    let mut calculator = TouchCalculator::new();
    calculator.set_dodge_active_lags_contact(dodge_active_lags_contact);
    calculator.locally_simulated_dodge_player = locally_simulated;
    let mut previous_time = None;
    for &(frame_number, time, ball_position, ball_velocity, position, rotation, velocity, dodge) in
        frames
    {
        let mut players = player_frame_state_with_dodge_active(
            &player_id,
            glam::Vec3::from_array(position),
            dodge,
        );
        let body = players.players[0].rigid_body.as_mut().unwrap();
        body.rotation = boxcars::Quaternion {
            x: rotation[0],
            y: rotation[1],
            z: rotation[2],
            w: rotation[3],
        };
        body.linear_velocity = Some(glam_to_vec(&glam::Vec3::from_array(velocity)));
        let touches = if frame_number == touch_frame {
            let mut state = touch_state(frame_number, &player_id);
            state.touch_events[0].time = time;
            state
        } else {
            TouchState::default()
        };
        calculator
            .update(
                &FrameInfo {
                    frame_number,
                    time,
                    dt: previous_time.map_or(0.0, |previous| time - previous),
                    seconds_remaining: None,
                },
                &ball_with_position_and_velocity(
                    glam::Vec3::from_array(ball_position),
                    glam::Vec3::from_array(ball_velocity),
                ),
                &players,
                &vertical_state(&player_id, position[2]),
                &RotationCalculator::default(),
                &touches,
                &PossessionState::default(),
                &FiftyFiftyState::default(),
                &FrameEventsState::default(),
                &LivePlayState::active_play(),
            )
            .unwrap();
        previous_time = Some(time);
    }
    calculator.events()[0].tag("dodge_state").map(str::to_owned)
}

#[test]
fn lag_free_input_does_not_upgrade_a_touch_whose_dodge_starts_later() {
    assert_eq!(
        recorded_touch_dodge_state(LIVE_JUMP_TOUCH_THEN_DODGE, 46497, false, None).as_deref(),
        Some("no_dodge")
    );
}

#[test]
fn lagged_input_still_upgrades_a_touch_whose_dodge_byte_arrives_later() {
    assert_eq!(
        recorded_touch_dodge_state(LIVE_JUMP_TOUCH_THEN_DODGE, 46497, true, None).as_deref(),
        Some("dodge")
    );
}

#[test]
fn lag_free_input_upgrades_a_dodge_within_two_ticks_while_in_contact() {
    assert_eq!(
        recorded_touch_dodge_state(LIVE_TOUCH_WITH_DODGE_TWO_TICKS_LATER, 27550, false, None)
            .as_deref(),
        Some("dodge")
    );
}

#[test]
fn only_the_local_car_uses_immediate_dodge_timing_on_a_client() {
    for (local, expected) in [(1, "no_dodge"), (2, "dodge")] {
        let state = recorded_touch_dodge_state(
            LIVE_JUMP_TOUCH_THEN_DODGE,
            46497,
            true,
            Some(boxcars::RemoteId::Steam(local)),
        );
        assert_eq!(state.as_deref(), Some(expected));
    }
}
