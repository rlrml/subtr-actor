use super::*;
use crate::stats::calculators::ball_control_test_support::*;

#[test]
fn keeps_ground_carry_stats_separate_from_air_dribbles() {
    let player_id = boxcars::RemoteId::Steam(1);
    let mut harness = BallCarryHarness::default();

    for i in 1..=5 {
        let x = i as f32 * 50.0;
        harness.update(
            &frame(i, i as f32 * 0.2),
            &ball(
                glam::Vec3::new(x, 0.0, 120.0),
                glam::Vec3::new(250.0, 0.0, 0.0),
            ),
            &PlayerFrameState {
                players: vec![player(
                    glam::Vec3::new(x, 0.0, 20.0),
                    glam::Vec3::new(250.0, 0.0, 0.0),
                )],
            },
            &touch_state(),
            &LivePlayState {
                is_live_play: true,
                ..LivePlayState::default()
            },
        );
    }

    harness.finish();

    let stats = harness.calculator.player_stats().get(&player_id).unwrap();
    assert_eq!(stats.carry_count, 1);
    assert!(
        harness
            .calculator
            .player_air_dribble_stats()
            .get(&player_id)
            .is_none()
    );
    assert_eq!(
        harness.calculator.carry_events()[0].kind,
        BallCarryKind::Carry
    );
}

fn carry_events_with_off_car_gap(
    carry_frames_before: usize,
    gap_frames: usize,
    carry_frames_after: usize,
) -> Vec<BallCarryEvent> {
    let mut harness = BallCarryHarness::default();
    let total_frames = carry_frames_before + gap_frames + carry_frames_after;
    for i in 1..=total_frames {
        let x = i as f32 * 25.0;
        let in_gap = (carry_frames_before + 1..=carry_frames_before + gap_frames).contains(&i);
        let ball_offset_x = if in_gap { 140.0 } else { 0.0 };
        harness.update(
            &FrameInfo {
                frame_number: i,
                time: i as f32 * 0.1,
                dt: 0.1,
                seconds_remaining: None,
            },
            &ball(
                glam::Vec3::new(x + ball_offset_x, 0.0, 140.0),
                glam::Vec3::new(250.0, 0.0, 0.0),
            ),
            &PlayerFrameState {
                players: vec![player(
                    glam::Vec3::new(x, 0.0, 17.0),
                    glam::Vec3::new(250.0, 0.0, 0.0),
                )],
            },
            &touch_state(),
            &LivePlayState {
                is_live_play: true,
                ..LivePlayState::default()
            },
        );
    }
    harness.finish();
    harness.calculator.carry_events().to_vec()
}

#[test]
fn bridges_a_brief_off_car_gap_into_one_carry() {
    // Neither 0.5s nor 0.8s side of the gap is a carry on its own.
    let events = carry_events_with_off_car_gap(5, 2, 8);

    assert_eq!(events.len(), 1, "{events:#?}");
    assert!((events[0].start_time - 0.0).abs() < 1e-3);
    assert!((events[0].end_time - 1.5).abs() < 1e-3);
    assert!((events[0].duration - 1.5).abs() < 1e-3);
}

#[test]
fn splits_carries_across_a_gap_longer_than_the_tolerance() {
    let events = carry_events_with_off_car_gap(12, 4, 12);

    assert_eq!(events.len(), 2, "{events:#?}");
    assert!((events[0].end_time - 1.2).abs() < 1e-3);
    assert!((events[1].start_time - 1.6).abs() < 1e-3);
}
