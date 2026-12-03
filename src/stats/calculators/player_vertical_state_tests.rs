use super::*;

fn player_at(x: f32, y: f32, z: f32) -> PlayerFrameState {
    PlayerFrameState {
        players: vec![PlayerSample {
            player_id: boxcars::RemoteId::Steam(1),
            is_team_0: true,
            hitbox: default_car_hitbox(),
            rigid_body: Some(boxcars::RigidBody {
                sleeping: false,
                location: boxcars::Vector3f { x, y, z },
                rotation: boxcars::Quaternion {
                    x: 0.0,
                    y: 0.0,
                    z: 0.0,
                    w: 1.0,
                },
                linear_velocity: None,
                angular_velocity: None,
            }),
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
        }],
    }
}

#[test]
fn badlands_banked_floor_counts_as_ground() {
    let mut calc = PlayerVerticalStateCalculator::new();
    calc.set_arena_geometry(ArenaGeometry::BADLANDS);

    let player_id = boxcars::RemoteId::Steam(1);
    let floor_z = ArenaGeometry::BADLANDS.floor_z_at(3800.0, 0.0);
    let state = calc.update(&player_at(3800.0, 0.0, floor_z + 17.0));
    let sample = state.sample(&player_id).unwrap();
    assert_eq!(sample.band, PlayerVerticalBand::Ground);
    assert!((sample.height - 17.0).abs() < 1e-3);

    // Jumping well above the banked floor becomes airborne.
    let airborne = calc.update(&player_at(3800.0, 0.0, floor_z + 200.0));
    assert_eq!(
        airborne.band_for_player(&player_id),
        Some(PlayerVerticalBand::LowAir)
    );
}

#[test]
fn tokyo_underpass_raised_shelf_counts_as_ground() {
    let mut calc = PlayerVerticalStateCalculator::new();
    calc.set_arena_geometry(ArenaGeometry::TOKYO_UNDERPASS);

    let player_id = boxcars::RemoteId::Steam(1);
    let shelf_z = ArenaGeometry::TOKYO_UNDERPASS.floor_z_at(3500.0, 500.0);
    assert!(shelf_z > 300.0);
    let state = calc.update(&player_at(3500.0, 500.0, shelf_z + 17.0));
    let sample = state.sample(&player_id).unwrap();
    assert_eq!(sample.band, PlayerVerticalBand::Ground);
    assert!((sample.height - 17.0).abs() < 1e-3);

    // Jumping off the raised shelf becomes airborne.
    let airborne = calc.update(&player_at(3500.0, 500.0, shelf_z + 180.0));
    assert_eq!(
        airborne.band_for_player(&player_id),
        Some(PlayerVerticalBand::LowAir)
    );
}
