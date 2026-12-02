use super::*;

fn frame(frame_number: usize, time: f32) -> FrameInfo {
    FrameInfo {
        frame_number,
        time,
        dt: 1.0 / 30.0,
        seconds_remaining: Some(300),
    }
}

fn flick_event(player: PlayerId, frame_number: usize, time: f32) -> FlickEvent {
    FlickEvent {
        time,
        frame: frame_number,
        sample_time: time,
        sample_frame: frame_number,
        player,
        player_position: None,
        is_team_0: true,
        dodge_time: time,
        dodge_frame: frame_number,
        time_since_dodge: 0.0,
        setup_start_time: time - 0.3,
        setup_start_frame: frame_number.saturating_sub(9),
        setup_duration: 0.3,
        setup_touch_count: 3,
        average_horizontal_gap: 40.0,
        average_vertical_gap: 100.0,
        ball_speed_change: 500.0,
        ball_impulse: [0.0, 500.0, 200.0],
        impulse_away_alignment: 0.9,
        vertical_impulse: 200.0,
        kind: "forward".to_owned(),
        direction: "center".to_owned(),
        local_ball_position: [0.0, 0.0, 100.0],
        local_ball_impulse: [0.0, 500.0, 200.0],
        dodge_forward_back: 1.0,
        dodge_side: 0.0,
        dodge_torque: None,
        travel_offset_radians: 0.0,
        launch_forward_alignment: 0.9,
        launch_vertical_fraction: 0.3,
        underside_rotation: 0.0,
        confidence: 0.85,
    }
}

fn ceiling_shot_event(player: PlayerId, frame_number: usize, time: f32) -> CeilingShotEvent {
    CeilingShotEvent {
        time,
        frame: frame_number,
        player,
        player_position: None,
        is_team_0: true,
        ceiling_contact_time: time - 0.5,
        ceiling_contact_frame: frame_number.saturating_sub(15),
        time_since_ceiling_contact: 0.5,
        ceiling_contact_position: [0.0, 0.0, 2000.0],
        touch_position: [0.0, 0.0, 1500.0],
        local_ball_position: [0.0, 100.0, 0.0],
        separation_from_ceiling: 500.0,
        roof_alignment: 0.95,
        forward_alignment: 0.9,
        forward_approach_speed: 800.0,
        ball_speed_change: 500.0,
        confidence: 0.85,
    }
}

fn whiff_event(
    player: PlayerId,
    kind: WhiffEventKind,
    frame_number: usize,
    time: f32,
) -> WhiffEvent {
    WhiffEvent {
        kind,
        start_time: time - 0.2,
        start_frame: frame_number.saturating_sub(6),
        time,
        frame: frame_number,
        resolved_time: time,
        resolved_frame: frame_number,
        resolution_reason: WhiffResolutionReason::AttemptClassified,
        player,
        player_position: None,
        is_team_0: true,
        closest_approach_distance: 180.0,
        forward_alignment: 0.9,
        approach_speed: 900.0,
        closing_speed_at_closest: Some(900.0),
        velocity_alignment_at_closest: Some(0.9),
        local_ball_position_at_closest: Some([180.0, 0.0, 0.0]),
        resolved_distance: Some(260.0),
        dodge_active: false,
        aerial: false,
        confidence: Some(0.85),
        disrupted_by: None,
    }
}

#[test]
fn flick_simultaneous_events_leave_only_latest_player_marked_last() {
    let mut acc = FlickStatsAccumulator::new();
    let p1 = PlayerId::Steam(1);
    let p2 = PlayerId::Steam(2);
    let f = frame(10, 1.0);

    acc.begin_sample(&f);
    acc.apply_event(&flick_event(p1.clone(), 10, 1.0), &f);
    acc.apply_event(&flick_event(p2.clone(), 10, 1.0), &f);

    assert!(!acc.player_stats()[&p1].is_last_flick);
    assert!(acc.player_stats()[&p2].is_last_flick);
}

#[test]
fn ceiling_shot_simultaneous_events_leave_only_latest_player_marked_last() {
    let mut acc = CeilingShotStatsAccumulator::new();
    let p1 = PlayerId::Steam(1);
    let p2 = PlayerId::Steam(2);
    let f = frame(10, 1.0);

    acc.begin_sample(&f);
    acc.apply_event(&ceiling_shot_event(p1.clone(), 10, 1.0), &f);
    acc.apply_event(&ceiling_shot_event(p2.clone(), 10, 1.0), &f);

    assert!(!acc.player_stats()[&p1].is_last_ceiling_shot);
    assert!(acc.player_stats()[&p2].is_last_ceiling_shot);
}

#[test]
fn whiff_simultaneous_events_leave_only_latest_whiff_player_marked_last() {
    let mut acc = WhiffStatsAccumulator::new();
    let p1 = PlayerId::Steam(1);
    let p2 = PlayerId::Steam(2);
    let p3 = PlayerId::Steam(3);
    let f = frame(10, 1.0);

    acc.begin_sample(&f);
    acc.apply_event(&whiff_event(p1.clone(), WhiffEventKind::Whiff, 10, 1.0), &f);
    acc.apply_event(&whiff_event(p2.clone(), WhiffEventKind::Whiff, 10, 1.0), &f);
    // Disrupted attempts should not clear the last clean whiff marker.
    acc.apply_event(
        &whiff_event(p3.clone(), WhiffEventKind::DisruptedAttempt, 10, 1.0),
        &f,
    );
    acc.restore_current_last_event_marker();

    assert!(!acc.player_stats()[&p1].is_last_whiff);
    assert!(acc.player_stats()[&p2].is_last_whiff);
    assert!(!acc.player_stats()[&p3].is_last_whiff);
}

#[test]
fn boost_accumulator_projects_directly_to_player_and_team_stats() {
    let mut acc = BoostStatsAccumulator::new();
    let p1 = PlayerId::Steam(1);
    let p2 = PlayerId::Steam(2);

    acc.apply_respawn(&p1, true, 85.0);
    acc.apply_pickup(
        &p1,
        true,
        Some(BoostPadSize::Big),
        BoostPickupActivity::Active,
        BoostPickupFieldHalf::Opponent,
        true,
        170.0,
        85.0,
    );
    acc.apply_respawn(&p2, false, 85.0);

    let p1_stats = acc.player_stats_for(&p1);
    assert_eq!(p1_stats.amount_respawned, 85.0);
    assert_eq!(p1_stats.amount_collected_big, 170.0);
    assert_eq!(p1_stats.big_pads_stolen, 1);
    assert_eq!(acc.team_zero_stats().amount_collected_big, 170.0);
    assert_eq!(acc.team_one_stats().amount_respawned, 85.0);
}
