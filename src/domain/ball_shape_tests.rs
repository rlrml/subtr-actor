use super::*;

#[test]
fn standard_ball_keeps_the_standard_contact_and_resting_heights() {
    assert_eq!(BallShape::STANDARD.contact_radius(), 92.75);
    assert_eq!(BallShape::STANDARD.resting_height(), 92.75);
    let offset = glam::Vec3::new(30.0, -40.0, 120.0);
    assert_eq!(
        BallShape::STANDARD.surface_gap(offset),
        offset.length() - 92.75
    );
}

#[test]
fn balls_are_identified_by_archetype_then_game_mode() {
    assert_eq!(
        BallShape::for_ball_archetype("Ball_BasketBall_Mutator"),
        Some(BallShape::HOOPS)
    );
    assert_eq!(
        BallShape::for_ball_archetype("Ball_Breakout"),
        Some(BallShape::DROPSHOT)
    );
    assert_eq!(
        BallShape::for_ball_archetype("Ball_Puck"),
        Some(BallShape::PUCK)
    );
    assert_eq!(BallShape::for_ball_archetype("Ball_WorldCup"), None);

    let mut meta = ReplayMeta {
        team_zero: Vec::new(),
        team_one: Vec::new(),
        game_type: Default::default(),
        season: None,
        all_headers: Vec::new(),
    };
    assert_eq!(BallShape::from_replay_meta(&meta), BallShape::STANDARD);
    meta.game_type.game_mode = ReplayGameMode::SnowDay;
    assert_eq!(BallShape::from_replay_meta(&meta), BallShape::PUCK);
    meta.game_type.ball_archetype = Some("Ball_Breakout".to_owned());
    assert_eq!(BallShape::from_replay_meta(&meta), BallShape::DROPSHOT);
}

#[test]
fn the_puck_reaches_further_sideways_than_up() {
    let puck = BallShape::PUCK;
    let beside = glam::Vec3::new(puck.contact_radius() - 1.0, 0.0, 0.0);
    let above = glam::Vec3::new(0.0, 0.0, puck.contact_radius() - 1.0);
    assert!(puck.surface_gap(beside) < 0.0);
    assert!(puck.surface_gap(above) > 0.0);
    assert!(BallShape::STANDARD.surface_gap(beside) > 0.0);
}
