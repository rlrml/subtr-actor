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

fn frame(frame_number: usize, time: f32) -> FrameInfo {
    FrameInfo {
        frame_number,
        time,
        dt: 0.2,
        seconds_remaining: None,
    }
}

fn ball(position: glam::Vec3, velocity: glam::Vec3) -> BallFrameState {
    BallFrameState::Present(BallSample {
        rigid_body: rigid_body(position, velocity),
    })
}

fn player_at(position: glam::Vec3) -> PlayerSample {
    PlayerSample {
        player_id: boxcars::RemoteId::Steam(1),
        is_team_0: true,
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

fn players(position: glam::Vec3) -> PlayerFrameState {
    PlayerFrameState {
        players: vec![player_at(position)],
    }
}

fn wall_rigid_body(position: glam::Vec3, up: glam::Vec3) -> boxcars::RigidBody {
    boxcars::RigidBody {
        rotation: glam_to_quat(&glam::Quat::from_rotation_arc(
            glam::Vec3::Z,
            up.normalize(),
        )),
        ..rigid_body(position, glam::Vec3::ZERO)
    }
}

/// A player riding the wall at `position`: roof pointed at the field along the
/// inward wall normal, as wheels-on-wall contact implies.
fn player_on_wall_at(position: glam::Vec3) -> PlayerSample {
    let (outward, _) = wall_outward_normal_and_distance(position);
    PlayerSample {
        rigid_body: Some(wall_rigid_body(position, -outward)),
        ..player_at(position)
    }
}

fn players_on_wall(position: glam::Vec3) -> PlayerFrameState {
    PlayerFrameState {
        players: vec![player_on_wall_at(position)],
    }
}

fn controlled_touch_state() -> TouchState {
    TouchState {
        last_touch_player: Some(boxcars::RemoteId::Steam(1)),
        last_touch_team_is_team_0: Some(true),
        ..TouchState::default()
    }
}

fn touch_state_with_touch(frame: usize, time: f32) -> TouchState {
    let player = boxcars::RemoteId::Steam(1);
    TouchState {
        touch_events: vec![TouchEvent {
            touch_id: None,
            time,
            frame,
            team_is_team_0: true,
            player: Some(player.clone()),
            player_position: None,
            closest_approach_distance: Some(0.0),
            contact_local_ball_position: None,
            contact_local_hitbox_point: None,
            contact_world_hitbox_point: None,
            dodge_contact: false,
        }],
        last_touch: Some(TouchEvent {
            touch_id: None,
            time,
            frame,
            team_is_team_0: true,
            player: Some(player.clone()),
            player_position: None,
            closest_approach_distance: Some(0.0),
            contact_local_ball_position: None,
            contact_local_hitbox_point: None,
            contact_world_hitbox_point: None,
            dodge_contact: false,
        }),
        last_touch_player: Some(player),
        last_touch_team_is_team_0: Some(true),
    }
}

#[test]
fn records_controlled_wall_aerial_play_after_wall_carry_setup() {
    let player = boxcars::RemoteId::Steam(1);
    let mut calculator = WallAerialCalculator::new();

    calculator
        .update(
            &frame(1, 0.0),
            &ball(
                glam::Vec3::new(3520.0, 0.0, 330.0),
                glam::Vec3::new(0.0, 0.0, 0.0),
            ),
            &players_on_wall(glam::Vec3::new(4080.0, 0.0, 250.0)),
            &controlled_touch_state(),
            &LivePlayState::active_play(),
        )
        .unwrap();
    calculator
        .update(
            &frame(2, 0.4),
            &ball(
                glam::Vec3::new(3500.0, 0.0, 340.0),
                glam::Vec3::new(0.0, 0.0, 0.0),
            ),
            &players_on_wall(glam::Vec3::new(4080.0, 0.0, 270.0)),
            &controlled_touch_state(),
            &LivePlayState::active_play(),
        )
        .unwrap();
    calculator
        .update(
            &frame(3, 0.6),
            &ball(
                glam::Vec3::new(3400.0, 0.0, 390.0),
                glam::Vec3::new(0.0, 0.0, 0.0),
            ),
            &players(glam::Vec3::new(3350.0, 0.0, 320.0)),
            &controlled_touch_state(),
            &LivePlayState::active_play(),
        )
        .unwrap();
    calculator
        .update(
            &frame(4, 0.8),
            &ball(
                glam::Vec3::new(3300.0, 0.0, 430.0),
                glam::Vec3::new(0.0, 700.0, 80.0),
            ),
            &players(glam::Vec3::new(3250.0, 0.0, 350.0)),
            &touch_state_with_touch(4, 0.8),
            &LivePlayState::active_play(),
        )
        .unwrap();

    let event = calculator.events().first().expect("wall aerial event");
    assert_eq!(event.player, player.clone());
    assert_eq!(event.wall, WallAerialWall::Left);
    assert!(event.setup_duration >= WALL_AERIAL_MIN_WALL_CONTACT_DURATION);

    let stats = calculator.player_stats().get(&player).unwrap();
    assert_eq!(stats.count, 1);
}

#[test]
fn records_soft_controlled_wall_aerial_continuation_after_wall_setup() {
    let player = boxcars::RemoteId::Steam(1);
    let mut calculator = WallAerialCalculator::new();

    calculator
        .update(
            &frame(1, 0.0),
            &ball(
                glam::Vec3::new(3520.0, 0.0, 330.0),
                glam::Vec3::new(0.0, 0.0, 0.0),
            ),
            &players_on_wall(glam::Vec3::new(4080.0, 0.0, 250.0)),
            &controlled_touch_state(),
            &LivePlayState::active_play(),
        )
        .unwrap();
    calculator
        .update(
            &frame(2, 0.4),
            &ball(
                glam::Vec3::new(3500.0, 0.0, 340.0),
                glam::Vec3::new(0.0, 0.0, 0.0),
            ),
            &players_on_wall(glam::Vec3::new(4080.0, 0.0, 270.0)),
            &controlled_touch_state(),
            &LivePlayState::active_play(),
        )
        .unwrap();
    calculator
        .update(
            &frame(3, 0.6),
            &ball(
                glam::Vec3::new(3400.0, 0.0, 390.0),
                glam::Vec3::new(0.0, 0.0, 0.0),
            ),
            &players(glam::Vec3::new(3350.0, 0.0, 320.0)),
            &controlled_touch_state(),
            &LivePlayState::active_play(),
        )
        .unwrap();
    calculator
        .update(
            &frame(4, 0.8),
            &ball(
                glam::Vec3::new(3300.0, 0.0, 430.0),
                glam::Vec3::new(0.0, 0.0, -130.0),
            ),
            &players(glam::Vec3::new(3250.0, 0.0, 350.0)),
            &touch_state_with_touch(4, 0.8),
            &LivePlayState::active_play(),
        )
        .unwrap();

    let event = calculator
        .events()
        .first()
        .expect("soft wall aerial continuation event");
    assert_eq!(event.player, player.clone());
    assert_eq!(event.wall, WallAerialWall::Left);
    assert_eq!(event.ball_speed_change, 0.0);

    let stats = calculator.player_stats().get(&player).unwrap();
    assert_eq!(stats.count, 1);
}

#[test]
fn rejects_low_wall_setup_touch_that_never_becomes_aerial_continuation() {
    let player = boxcars::RemoteId::Steam(1);
    let mut calculator = WallAerialCalculator::new();

    calculator
        .update(
            &frame(1, 0.0),
            &ball(
                glam::Vec3::new(3520.0, 0.0, 250.0),
                glam::Vec3::new(0.0, 0.0, 0.0),
            ),
            &players_on_wall(glam::Vec3::new(4080.0, 0.0, 220.0)),
            &controlled_touch_state(),
            &LivePlayState::active_play(),
        )
        .unwrap();
    calculator
        .update(
            &frame(2, 0.4),
            &ball(
                glam::Vec3::new(3500.0, 0.0, 260.0),
                glam::Vec3::new(0.0, 0.0, 0.0),
            ),
            &players_on_wall(glam::Vec3::new(4080.0, 0.0, 240.0)),
            &controlled_touch_state(),
            &LivePlayState::active_play(),
        )
        .unwrap();
    calculator
        .update(
            &frame(3, 0.6),
            &ball(
                glam::Vec3::new(3400.0, 0.0, 270.0),
                glam::Vec3::new(0.0, 0.0, 0.0),
            ),
            &players(glam::Vec3::new(3350.0, 0.0, 260.0)),
            &controlled_touch_state(),
            &LivePlayState::active_play(),
        )
        .unwrap();
    calculator
        .update(
            &frame(4, 0.8),
            &ball(
                glam::Vec3::new(3300.0, 0.0, 290.0),
                glam::Vec3::new(0.0, 700.0, 80.0),
            ),
            &players(glam::Vec3::new(3250.0, 0.0, 280.0)),
            &touch_state_with_touch(4, 0.8),
            &LivePlayState::active_play(),
        )
        .unwrap();

    assert!(calculator.player_stats().get(&player).is_none());
    assert!(calculator.events().is_empty());
}

#[test]
fn consumes_wall_setup_after_first_aerial_attempt() {
    let player = boxcars::RemoteId::Steam(1);
    let mut calculator = WallAerialCalculator::new();

    calculator
        .update(
            &frame(1, 0.0),
            &ball(
                glam::Vec3::new(3520.0, 0.0, 330.0),
                glam::Vec3::new(0.0, 0.0, 0.0),
            ),
            &players_on_wall(glam::Vec3::new(4080.0, 0.0, 250.0)),
            &controlled_touch_state(),
            &LivePlayState::active_play(),
        )
        .unwrap();
    calculator
        .update(
            &frame(2, 0.4),
            &ball(
                glam::Vec3::new(3500.0, 0.0, 340.0),
                glam::Vec3::new(0.0, 0.0, 0.0),
            ),
            &players_on_wall(glam::Vec3::new(4080.0, 0.0, 270.0)),
            &controlled_touch_state(),
            &LivePlayState::active_play(),
        )
        .unwrap();
    calculator
        .update(
            &frame(3, 0.6),
            &ball(
                glam::Vec3::new(3400.0, 0.0, 390.0),
                glam::Vec3::new(0.0, 0.0, 0.0),
            ),
            &players(glam::Vec3::new(3350.0, 0.0, 320.0)),
            &controlled_touch_state(),
            &LivePlayState::active_play(),
        )
        .unwrap();
    calculator
        .update(
            &frame(4, 0.8),
            &ball(
                glam::Vec3::new(3300.0, 0.0, 430.0),
                glam::Vec3::new(0.0, 700.0, 80.0),
            ),
            &players(glam::Vec3::new(3250.0, 0.0, 350.0)),
            &touch_state_with_touch(4, 0.8),
            &LivePlayState::active_play(),
        )
        .unwrap();
    calculator
        .update(
            &frame(5, 2.6),
            &ball(
                glam::Vec3::new(3200.0, 0.0, 620.0),
                glam::Vec3::new(0.0, 700.0, 80.0),
            ),
            &players(glam::Vec3::new(3150.0, 0.0, 520.0)),
            &TouchState::default(),
            &LivePlayState::active_play(),
        )
        .unwrap();
    calculator
        .update(
            &frame(6, 2.8),
            &ball(
                glam::Vec3::new(3100.0, 0.0, 700.0),
                glam::Vec3::new(0.0, 1000.0, 80.0),
            ),
            &players(glam::Vec3::new(3050.0, 0.0, 580.0)),
            &touch_state_with_touch(6, 2.8),
            &LivePlayState::active_play(),
        )
        .unwrap();

    let stats = calculator.player_stats().get(&player).unwrap();
    assert_eq!(stats.count, 1);
    assert_eq!(calculator.events().len(), 1);
}

#[test]
fn preserves_completed_wall_setup_while_sliding_off_wall() {
    let player = boxcars::RemoteId::Steam(1);
    let mut calculator = WallAerialCalculator::new();

    calculator
        .update(
            &frame(1, 0.0),
            &ball(
                glam::Vec3::new(3980.0, 0.0, 420.0),
                glam::Vec3::new(0.0, 0.0, 0.0),
            ),
            &players_on_wall(glam::Vec3::new(4080.0, 0.0, 300.0)),
            &controlled_touch_state(),
            &LivePlayState::active_play(),
        )
        .unwrap();
    calculator
        .update(
            &frame(2, 0.4),
            &ball(
                glam::Vec3::new(3920.0, 0.0, 560.0),
                glam::Vec3::new(0.0, 0.0, 0.0),
            ),
            &players_on_wall(glam::Vec3::new(4080.0, 0.0, 480.0)),
            &controlled_touch_state(),
            &LivePlayState::active_play(),
        )
        .unwrap();
    calculator
        .update(
            &frame(3, 0.6),
            &ball(
                glam::Vec3::new(3500.0, 0.0, 850.0),
                glam::Vec3::new(0.0, 0.0, 0.0),
            ),
            &players(glam::Vec3::new(3850.0, 0.0, 760.0)),
            &controlled_touch_state(),
            &LivePlayState::active_play(),
        )
        .unwrap();
    calculator
        .update(
            &frame(4, 0.8),
            &ball(
                glam::Vec3::new(3300.0, 0.0, 900.0),
                glam::Vec3::new(0.0, 0.0, 0.0),
            ),
            &players(glam::Vec3::new(3500.0, 0.0, 860.0)),
            &controlled_touch_state(),
            &LivePlayState::active_play(),
        )
        .unwrap();
    calculator
        .update(
            &frame(5, 1.2),
            &ball(
                glam::Vec3::new(3000.0, 0.0, 900.0),
                glam::Vec3::new(0.0, 700.0, 80.0),
            ),
            &players(glam::Vec3::new(2800.0, 0.0, 760.0)),
            &touch_state_with_touch(5, 1.2),
            &LivePlayState::active_play(),
        )
        .unwrap();

    let event = calculator
        .events()
        .first()
        .expect("wall aerial event after wall slide");
    assert_eq!(event.player, player.clone());
    assert!(event.setup_duration >= WALL_AERIAL_MIN_WALL_CONTACT_DURATION);
}

#[test]
fn records_wall_aerial_when_first_continuation_touch_is_delayed() {
    let player = boxcars::RemoteId::Steam(1);
    let mut calculator = WallAerialCalculator::new();

    calculator
        .update(
            &frame(1, 0.0),
            &ball(
                glam::Vec3::new(3980.0, 0.0, 420.0),
                glam::Vec3::new(0.0, 0.0, 0.0),
            ),
            &players_on_wall(glam::Vec3::new(4080.0, 0.0, 300.0)),
            &controlled_touch_state(),
            &LivePlayState::active_play(),
        )
        .unwrap();
    calculator
        .update(
            &frame(2, 0.4),
            &ball(
                glam::Vec3::new(3920.0, 0.0, 560.0),
                glam::Vec3::new(0.0, 0.0, 0.0),
            ),
            &players_on_wall(glam::Vec3::new(4080.0, 0.0, 480.0)),
            &controlled_touch_state(),
            &LivePlayState::active_play(),
        )
        .unwrap();
    calculator
        .update(
            &frame(3, 0.6),
            &ball(
                glam::Vec3::new(3800.0, 0.0, 720.0),
                glam::Vec3::new(0.0, 0.0, 0.0),
            ),
            &players(glam::Vec3::new(3500.0, 0.0, 720.0)),
            &controlled_touch_state(),
            &LivePlayState::active_play(),
        )
        .unwrap();
    calculator
        .update(
            &frame(4, 2.4),
            &ball(
                glam::Vec3::new(2600.0, 0.0, 900.0),
                glam::Vec3::new(0.0, 700.0, 80.0),
            ),
            &players(glam::Vec3::new(2500.0, 0.0, 780.0)),
            &touch_state_with_touch(4, 2.4),
            &LivePlayState::active_play(),
        )
        .unwrap();

    let event = calculator
        .events()
        .first()
        .expect("delayed wall aerial continuation event");
    assert_eq!(event.player, player.clone());
    assert!(event.time_since_takeoff > 1.6);
}

#[test]
fn rejects_stale_wall_contact_that_arms_much_later() {
    let player = boxcars::RemoteId::Steam(1);
    let mut calculator = WallAerialCalculator::new();

    calculator
        .update(
            &frame(1, 0.0),
            &ball(
                glam::Vec3::new(3980.0, 0.0, 420.0),
                glam::Vec3::new(0.0, 0.0, 0.0),
            ),
            &players_on_wall(glam::Vec3::new(4080.0, 0.0, 300.0)),
            &controlled_touch_state(),
            &LivePlayState::active_play(),
        )
        .unwrap();
    calculator
        .update(
            &frame(2, 0.4),
            &ball(
                glam::Vec3::new(3920.0, 0.0, 560.0),
                glam::Vec3::new(0.0, 0.0, 0.0),
            ),
            &players_on_wall(glam::Vec3::new(4080.0, 0.0, 480.0)),
            &controlled_touch_state(),
            &LivePlayState::active_play(),
        )
        .unwrap();
    calculator
        .update(
            &frame(3, 2.0),
            &ball(
                glam::Vec3::new(3000.0, 0.0, 900.0),
                glam::Vec3::new(0.0, 0.0, 0.0),
            ),
            &players(glam::Vec3::new(2800.0, 0.0, 760.0)),
            &controlled_touch_state(),
            &LivePlayState::active_play(),
        )
        .unwrap();
    calculator
        .update(
            &frame(4, 2.2),
            &ball(
                glam::Vec3::new(2900.0, 0.0, 920.0),
                glam::Vec3::new(0.0, 700.0, 80.0),
            ),
            &players(glam::Vec3::new(2700.0, 0.0, 760.0)),
            &touch_state_with_touch(4, 2.2),
            &LivePlayState::active_play(),
        )
        .unwrap();

    assert!(calculator.player_stats().get(&player).is_none());
    assert!(calculator.events().is_empty());
}

#[test]
fn rejects_wall_aerial_play_without_wall_control_setup() {
    let player = boxcars::RemoteId::Steam(1);
    let mut calculator = WallAerialCalculator::new();

    calculator
        .update(
            &frame(1, 0.0),
            &ball(
                glam::Vec3::new(3500.0, 0.0, 330.0),
                glam::Vec3::new(0.0, 0.0, 0.0),
            ),
            &players(glam::Vec3::new(3650.0, 0.0, 260.0)),
            &TouchState::default(),
            &LivePlayState::active_play(),
        )
        .unwrap();
    calculator
        .update(
            &frame(2, 0.2),
            &ball(
                glam::Vec3::new(3350.0, 0.0, 420.0),
                glam::Vec3::new(0.0, 700.0, 0.0),
            ),
            &players(glam::Vec3::new(3250.0, 0.0, 350.0)),
            &touch_state_with_touch(2, 0.2),
            &LivePlayState::active_play(),
        )
        .unwrap();

    assert!(calculator.player_stats().get(&player).is_none());
    assert!(calculator.events().is_empty());
}

#[test]
fn rejects_aerial_that_starts_near_wall_but_never_on_it() {
    // A normal aerial that launches from the floor *near* the side wall: the car
    // climbs past the wall without ever touching its surface, then aerials up
    // and away to the ball. It must not be detected as a wall aerial.
    let player = boxcars::RemoteId::Steam(1);
    let mut calculator = WallAerialCalculator::new();

    calculator
        .update(
            &frame(1, 0.0),
            &ball(
                glam::Vec3::new(3380.0, 0.0, 330.0),
                glam::Vec3::new(0.0, 0.0, 0.0),
            ),
            &players(glam::Vec3::new(3490.0, 0.0, 250.0)),
            &controlled_touch_state(),
            &LivePlayState::active_play(),
        )
        .unwrap();
    calculator
        .update(
            &frame(2, 0.4),
            &ball(
                glam::Vec3::new(3360.0, 0.0, 340.0),
                glam::Vec3::new(0.0, 0.0, 0.0),
            ),
            &players(glam::Vec3::new(3470.0, 0.0, 270.0)),
            &controlled_touch_state(),
            &LivePlayState::active_play(),
        )
        .unwrap();
    calculator
        .update(
            &frame(3, 0.6),
            &ball(
                glam::Vec3::new(3300.0, 0.0, 430.0),
                glam::Vec3::new(0.0, 0.0, 0.0),
            ),
            &players(glam::Vec3::new(3350.0, 0.0, 320.0)),
            &controlled_touch_state(),
            &LivePlayState::active_play(),
        )
        .unwrap();
    calculator
        .update(
            &frame(4, 0.8),
            &ball(
                glam::Vec3::new(3200.0, 0.0, 480.0),
                glam::Vec3::new(0.0, 700.0, 80.0),
            ),
            &players(glam::Vec3::new(3250.0, 0.0, 350.0)),
            &touch_state_with_touch(4, 0.8),
            &LivePlayState::active_play(),
        )
        .unwrap();

    assert!(calculator.player_stats().get(&player).is_none());
    assert!(calculator.events().is_empty());
}

#[test]
fn rejects_ground_jump_aerial_that_climbs_through_the_near_wall_band() {
    // Regression for a real replay: the player rode the left wall, came back to
    // the ground, then jumped into an aerial from the floor near the wall. The
    // climb spends >0.3s several hundred uu from the wall surface with the roof
    // pointing straight up — it must not read as a wall ride, so leaving the
    // area must not arm a wall-aerial takeoff.
    let player = boxcars::RemoteId::Steam(1);
    let mut calculator = WallAerialCalculator::new();

    for (index, (x, z)) in [(3665.0, 130.0), (3655.0, 200.0), (3640.0, 270.0)]
        .iter()
        .enumerate()
    {
        calculator
            .update(
                &frame(index + 1, index as f32 * 0.2),
                &ball(
                    glam::Vec3::new(3400.0, -600.0, 600.0),
                    glam::Vec3::new(0.0, 0.0, 0.0),
                ),
                &players(glam::Vec3::new(*x, 0.0, *z)),
                &controlled_touch_state(),
                &LivePlayState::active_play(),
            )
            .unwrap();
    }
    calculator
        .update(
            &frame(4, 0.6),
            &ball(
                glam::Vec3::new(3450.0, -500.0, 700.0),
                glam::Vec3::new(0.0, -700.0, 80.0),
            ),
            &players(glam::Vec3::new(3520.0, -400.0, 560.0)),
            &touch_state_with_touch(4, 0.6),
            &LivePlayState::active_play(),
        )
        .unwrap();

    assert!(calculator.player_stats().get(&player).is_none());
    assert!(calculator.events().is_empty());
}

// Riding the wall requires actual surface contact: proximity to the wall plane
// (or corner wall) plus the car roof leaning into the field.

#[test]
fn surface_contact_requires_wall_proximity() {
    let inward_up = glam::Vec3::new(-1.0, 0.0, 0.0);
    // Pinned to the side wall (car pivot ~17uu off the surface).
    assert_eq!(
        wall_aerial_surface_contact(&wall_rigid_body(
            glam::Vec3::new(4079.0, 0.0, 600.0),
            inward_up,
        )),
        Some(WallSurface::Side),
    );
    // Airborne inside the old near-wall band: hundreds of uu from the surface.
    assert_eq!(
        wall_aerial_surface_contact(&wall_rigid_body(
            glam::Vec3::new(3650.0, 0.0, 600.0),
            inward_up,
        )),
        None,
    );
}

#[test]
fn surface_contact_requires_roof_toward_field() {
    // At the wall but flying past it with the roof up: not riding.
    assert_eq!(
        wall_aerial_surface_contact(&wall_rigid_body(
            glam::Vec3::new(4079.0, 0.0, 600.0),
            glam::Vec3::Z,
        )),
        None,
    );
    // Roof pointing out of the field is just as wrong.
    assert_eq!(
        wall_aerial_surface_contact(&wall_rigid_body(
            glam::Vec3::new(4079.0, 0.0, 600.0),
            glam::Vec3::X,
        )),
        None,
    );
}

#[test]
fn surface_contact_follows_each_walls_own_normal() {
    // End wall: the inward normal is -y.
    assert_eq!(
        wall_aerial_surface_contact(&wall_rigid_body(
            glam::Vec3::new(2000.0, 5103.0, 600.0),
            glam::Vec3::new(0.0, -1.0, 0.0),
        )),
        Some(WallSurface::Back),
    );
    // A side-wall orientation on the end wall does not count.
    assert_eq!(
        wall_aerial_surface_contact(&wall_rigid_body(
            glam::Vec3::new(2000.0, 5103.0, 600.0),
            glam::Vec3::new(-1.0, 0.0, 0.0),
        )),
        None,
    );
    // Corner wall (pivot ~17uu off the |x| + |y| = 8064 plane): the inward
    // normal is the 45° diagonal (the coarse surface tie-breaks to Side).
    assert_eq!(
        wall_aerial_surface_contact(&wall_rigid_body(
            glam::Vec3::new(3378.0, 4662.0, 417.0),
            glam::Vec3::new(-1.0, -1.0, 0.0),
        )),
        Some(WallSurface::Side),
    );
    // On the fillet blending the corner into the end wall, past its midpoint.
    assert_eq!(
        wall_aerial_surface_contact(&wall_rigid_body(
            glam::Vec3::new(2724.0, 5090.0, 600.0),
            glam::Vec3::new(-0.17, -0.98, 0.0),
        )),
        Some(WallSurface::Back),
    );
    // The goal mouth is an opening, not a wall surface.
    assert_eq!(
        wall_aerial_surface_contact(&wall_rigid_body(
            glam::Vec3::new(0.0, 5103.0, 600.0),
            glam::Vec3::new(0.0, -1.0, 0.0),
        )),
        None,
    );
}

// Which wall a position is on follows from the position alone: the outward
// normal of the nearest wall surface.

#[test]
fn classifies_side_walls_relative_to_attack_direction() {
    let plus_x_wall = glam::Vec3::new(4096.0, 0.0, 600.0);
    let minus_x_wall = glam::Vec3::new(-4096.0, 0.0, 600.0);
    // Team 0 attacks toward +y, so the +x wall is their left.
    assert_eq!(
        wall_aerial_wall_classification(&ArenaGeometry::STANDARD_SOCCAR, true, plus_x_wall),
        WallAerialWall::Left,
    );
    assert_eq!(
        wall_aerial_wall_classification(&ArenaGeometry::STANDARD_SOCCAR, true, minus_x_wall),
        WallAerialWall::Right,
    );
    // Team 1 attacks toward -y, so the same +x wall is on their right.
    assert_eq!(
        wall_aerial_wall_classification(&ArenaGeometry::STANDARD_SOCCAR, false, plus_x_wall),
        WallAerialWall::Right,
    );
}

#[test]
fn classifies_end_walls_as_front_or_back() {
    let plus_y_wall = glam::Vec3::new(1500.0, 5120.0, 600.0);
    let minus_y_wall = glam::Vec3::new(1500.0, -5120.0, 600.0);
    // For team 0 the +y end wall is the opponent's (front) end.
    assert_eq!(
        wall_aerial_wall_classification(&ArenaGeometry::STANDARD_SOCCAR, true, plus_y_wall),
        WallAerialWall::Front,
    );
    assert_eq!(
        wall_aerial_wall_classification(&ArenaGeometry::STANDARD_SOCCAR, true, minus_y_wall),
        WallAerialWall::Back,
    );
    // Team 1's attack direction is flipped, so the same walls swap roles.
    assert_eq!(
        wall_aerial_wall_classification(&ArenaGeometry::STANDARD_SOCCAR, false, plus_y_wall),
        WallAerialWall::Back,
    );
}

#[test]
fn classifies_corner_wall_positions_as_corners() {
    // On the +x/+y corner wall: the outward normal is a 45° diagonal.
    let mid_corner = glam::Vec3::new(3520.0, 4520.0, 600.0);
    assert_eq!(
        wall_aerial_wall_classification(&ArenaGeometry::STANDARD_SOCCAR, true, mid_corner),
        WallAerialWall::FrontLeft,
    );
    assert_eq!(
        wall_aerial_wall_classification(&ArenaGeometry::STANDARD_SOCCAR, false, mid_corner),
        WallAerialWall::BackRight,
    );
}

#[test]
fn side_wall_positions_near_a_corner_stay_side_walls() {
    // On the flat side wall just short of the fillet into the corner.
    assert_eq!(
        wall_aerial_wall_classification(
            &ArenaGeometry::STANDARD_SOCCAR,
            true,
            glam::Vec3::new(4079.0, 3550.0, 600.0)
        ),
        WallAerialWall::Left,
    );
    // On the fillet, still facing mostly sideways.
    assert_eq!(
        wall_aerial_wall_classification(
            &ArenaGeometry::STANDARD_SOCCAR,
            true,
            glam::Vec3::new(4000.0, 3900.0, 600.0)
        ),
        WallAerialWall::Left,
    );
    // Further round the fillet, facing the corner.
    assert_eq!(
        wall_aerial_wall_classification(
            &ArenaGeometry::STANDARD_SOCCAR,
            true,
            glam::Vec3::new(3961.0, 4036.0, 600.0)
        ),
        WallAerialWall::FrontLeft,
    );
}

/// A car climbing the +x/+y corner wall and riding round onto the side wall
/// (epic-BA38F257…, every third replay frame from 12053): (position,
/// rotation quaternion x, y, z, w).
#[allow(clippy::excessive_precision)]
const RECORDED_CORNER_TO_SIDE_WALL_RIDE: &[([f32; 3], [f32; 4])] = &[
    (
        [3437.32, 4596.25, 228.38],
        [0.4205, -0.4938, 0.0371, 0.7602],
    ),
    (
        [3523.10, 4519.77, 366.41],
        [0.4594, -0.5486, 0.0666, 0.6954],
    ),
    (
        [3587.00, 4453.40, 489.59],
        [0.4688, -0.5297, 0.0476, 0.7053],
    ),
    (
        [3659.21, 4380.79, 609.53],
        [0.4914, -0.5059, 0.0148, 0.7088],
    ),
    (
        [3766.95, 4272.96, 759.70],
        [0.5177, -0.4785, -0.0228, 0.7089],
    ),
    (
        [3823.75, 4215.20, 825.48],
        [0.5258, -0.4717, -0.0509, 0.7060],
    ),
    (
        [3919.72, 4101.27, 928.19],
        [0.5275, -0.4713, -0.1498, 0.6908],
    ),
    (
        [3978.57, 4006.73, 984.95],
        [0.5259, -0.4762, -0.2403, 0.6625],
    ),
    (
        [4042.60, 3850.51, 1046.82],
        [0.4954, -0.5038, -0.3376, 0.6219],
    ),
    (
        [4069.50, 3714.50, 1083.58],
        [0.4720, -0.5266, -0.4000, 0.5830],
    ),
    (
        [4078.95, 3591.92, 1110.88],
        [0.4511, -0.5463, -0.4326, 0.5576],
    ),
    (
        [4079.62, 3463.14, 1139.10],
        [0.4329, -0.5579, -0.4311, 0.5617],
    ),
];

#[test]
fn recorded_corner_wall_ride_stays_in_surface_contact() {
    for (index, (position, [x, y, z, w])) in RECORDED_CORNER_TO_SIDE_WALL_RIDE.iter().enumerate() {
        let body = boxcars::RigidBody {
            rotation: boxcars::Quaternion {
                x: *x,
                y: *y,
                z: *z,
                w: *w,
            },
            ..rigid_body(glam::Vec3::from_array(*position), glam::Vec3::ZERO)
        };
        assert_eq!(
            wall_aerial_surface_contact(&body),
            Some(WallSurface::Side),
            "sample {index} at {position:?} left the wall"
        );
    }
}

#[test]
fn recorded_corner_positions_are_corner_walls() {
    // epic-6A2946F6… frame 7927: a car still riding the corner when it touched
    // the ball, credited as a wall aerial while the corner was modelled as an arc.
    assert!(ArenaGeometry::STANDARD_SOCCAR.is_on_wall(glam::Vec3::new(3377.71, -4662.20, 416.68)));
    assert_eq!(
        wall_aerial_wall_classification(
            &ArenaGeometry::STANDARD_SOCCAR,
            true,
            glam::Vec3::new(3377.71, -4662.20, 416.68)
        ),
        WallAerialWall::BackLeft,
    );
    // epic-38EEDB44… a ball rebounding off the corner (both vx and vy reverse),
    // which counted as a backboard bounce.
    assert_eq!(
        ArenaGeometry::STANDARD_SOCCAR
            .nearest_wall(glam::Vec3::new(-3092.0, -4807.0, 802.0))
            .0,
        ArenaWall::Corner
    );
}
