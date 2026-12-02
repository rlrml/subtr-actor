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

fn ball(y: f32, velocity: glam::Vec3) -> BallFrameState {
    BallFrameState::Present(BallSample {
        rigid_body: rigid_body(glam::Vec3::new(0.0, y, BALL_RADIUS_Z), velocity),
    })
}

fn frame(frame_number: usize, time: f32) -> FrameInfo {
    FrameInfo {
        frame_number,
        time,
        dt: 0.1,
        seconds_remaining: None,
    }
}

fn touch(frame_number: usize, time: f32, player_id: PlayerId, is_team_0: bool) -> TouchEvent {
    TouchEvent {
        touch_id: None,
        time,
        frame: frame_number,
        team_is_team_0: is_team_0,
        player: Some(player_id),
        player_position: None,
        closest_approach_distance: Some(0.0),
        contact_local_ball_position: None,
        contact_local_hitbox_point: None,
        contact_world_hitbox_point: None,
        dodge_contact: false,
    }
}

fn update_pass(
    calculator: &mut PassCalculator,
    frame: FrameInfo,
    ball: BallFrameState,
    touch_events: Vec<TouchEvent>,
) {
    calculator
        .update(
            &frame,
            &ball,
            &PlayerFrameState::default(),
            &TouchState {
                touch_events,
                ..TouchState::default()
            },
            &BackboardBounceState::default(),
            &FiftyFiftyState::default(),
            &LivePlayState::active_play(),
        )
        .unwrap();
}

fn update_pass_with_backboard(
    calculator: &mut PassCalculator,
    frame: FrameInfo,
    ball: BallFrameState,
    touch_events: Vec<TouchEvent>,
    backboard_bounce_state: &BackboardBounceState,
) {
    calculator
        .update(
            &frame,
            &ball,
            &PlayerFrameState::default(),
            &TouchState {
                touch_events,
                ..TouchState::default()
            },
            backboard_bounce_state,
            &FiftyFiftyState::default(),
            &LivePlayState::active_play(),
        )
        .unwrap();
}

fn update_one_timer(
    calculator: &mut OneTimerCalculator,
    pass_calculator: &PassCalculator,
    frame: FrameInfo,
    ball: BallFrameState,
) {
    calculator
        .update(
            &frame,
            &ball,
            pass_calculator,
            &TouchState::default(),
            &LivePlayState::active_play(),
        )
        .unwrap();
}

/// Closes the post-touch impulse window so pending one-timers resolve.
fn finish_one_timer(calculator: &mut OneTimerCalculator, pass_calculator: &PassCalculator) {
    calculator
        .update(
            &frame(1000, 100.0),
            &BallFrameState::Missing,
            pass_calculator,
            &TouchState::default(),
            &LivePlayState::default(),
        )
        .unwrap();
}

#[test]
fn counts_goal_directed_fast_receiver_touch_after_completed_pass() {
    let passer = PlayerId::Steam(1);
    let receiver = PlayerId::Steam(2);
    let mut pass_calculator = PassCalculator::new();
    let mut one_timer = OneTimerCalculator::new();

    update_pass(
        &mut pass_calculator,
        frame(10, 1.0),
        ball(0.0, glam::Vec3::ZERO),
        vec![touch(10, 1.0, passer, true)],
    );
    update_one_timer(
        &mut one_timer,
        &pass_calculator,
        frame(10, 1.0),
        ball(0.0, glam::Vec3::ZERO),
    );

    update_pass(
        &mut pass_calculator,
        frame(20, 2.0),
        ball(800.0, glam::Vec3::new(0.0, 1600.0, 0.0)),
        vec![touch(20, 2.0, receiver.clone(), true)],
    );
    update_one_timer(
        &mut one_timer,
        &pass_calculator,
        frame(20, 2.0),
        ball(800.0, glam::Vec3::new(0.0, 1600.0, 0.0)),
    );

    finish_one_timer(&mut one_timer, &pass_calculator);
    let stats = one_timer.player_stats().get(&receiver).unwrap();
    assert_eq!(stats.count, 1);
    assert_eq!(one_timer.team_zero_stats().count, 1);
    assert_eq!(one_timer.events().len(), 1);
}

#[test]
fn rejects_slow_receiver_touch_even_after_completed_pass() {
    let passer = PlayerId::Steam(1);
    let receiver = PlayerId::Steam(2);
    let mut pass_calculator = PassCalculator::new();
    let mut one_timer = OneTimerCalculator::new();

    update_pass(
        &mut pass_calculator,
        frame(10, 1.0),
        ball(0.0, glam::Vec3::ZERO),
        vec![touch(10, 1.0, passer, true)],
    );
    update_pass(
        &mut pass_calculator,
        frame(20, 2.0),
        ball(800.0, glam::Vec3::new(0.0, 400.0, 0.0)),
        vec![touch(20, 2.0, receiver.clone(), true)],
    );
    update_one_timer(
        &mut one_timer,
        &pass_calculator,
        frame(20, 2.0),
        ball(800.0, glam::Vec3::new(0.0, 400.0, 0.0)),
    );

    finish_one_timer(&mut one_timer, &pass_calculator);
    assert!(one_timer.player_stats().get(&receiver).is_none());
    assert!(one_timer.events().is_empty());
}

#[test]
fn rejects_backboard_pass_double_tap() {
    let passer = PlayerId::Steam(1);
    let receiver = PlayerId::Steam(2);
    let mut pass_calculator = PassCalculator::new();
    let mut one_timer = OneTimerCalculator::new();

    update_pass(
        &mut pass_calculator,
        frame(10, 1.0),
        ball(0.0, glam::Vec3::ZERO),
        vec![touch(10, 1.0, passer.clone(), true)],
    );
    update_one_timer(
        &mut one_timer,
        &pass_calculator,
        frame(10, 1.0),
        ball(0.0, glam::Vec3::ZERO),
    );

    // The passer knocks the ball off the backboard before the teammate finishes
    // it: this is a double tap / backboard play, not a one-timer.
    let backboard_bounce_state = BackboardBounceState {
        last_bounce_event: Some(BackboardBounceEvent {
            time: 1.5,
            frame: 15,
            player: passer,
            player_position: None,
            is_team_0: true,
        }),
        ..BackboardBounceState::default()
    };
    update_pass_with_backboard(
        &mut pass_calculator,
        frame(20, 2.0),
        ball(800.0, glam::Vec3::new(0.0, 1600.0, 0.0)),
        vec![touch(20, 2.0, receiver.clone(), true)],
        &backboard_bounce_state,
    );
    update_one_timer(
        &mut one_timer,
        &pass_calculator,
        frame(20, 2.0),
        ball(800.0, glam::Vec3::new(0.0, 1600.0, 0.0)),
    );

    // The underlying pass is detected, but classified as a backboard pass...
    finish_one_timer(&mut one_timer, &pass_calculator);
    assert_eq!(pass_calculator.events().len(), 1);
    assert_eq!(pass_calculator.events()[0].pass_kind, PassKind::Backboard);
    // ...so it must not be counted as a one-timer.
    assert!(one_timer.player_stats().get(&receiver).is_none());
    assert!(one_timer.events().is_empty());
}

#[test]
fn rejects_fast_goal_aligned_touch_that_sails_wide_of_net() {
    let passer = PlayerId::Steam(1);
    let receiver = PlayerId::Steam(2);
    let mut pass_calculator = PassCalculator::new();
    let mut one_timer = OneTimerCalculator::new();

    update_pass(
        &mut pass_calculator,
        frame(10, 1.0),
        ball(0.0, glam::Vec3::ZERO),
        vec![touch(10, 1.0, passer, true)],
    );
    // Fast and pointed at the goal's general direction (passes the alignment
    // cosine), but the sideways component carries it well wide of the posts:
    // off net, so it is not a one-timer.
    let velocity = glam::Vec3::new(600.0, 1500.0, 0.0);
    update_pass(
        &mut pass_calculator,
        frame(20, 2.0),
        ball(800.0, velocity),
        vec![touch(20, 2.0, receiver.clone(), true)],
    );
    update_one_timer(
        &mut one_timer,
        &pass_calculator,
        frame(20, 2.0),
        ball(800.0, velocity),
    );

    finish_one_timer(&mut one_timer, &pass_calculator);
    assert!(one_timer.player_stats().get(&receiver).is_none());
    assert!(one_timer.events().is_empty());
}

#[test]
fn rejects_fast_touch_not_aimed_toward_goal() {
    let passer = PlayerId::Steam(1);
    let receiver = PlayerId::Steam(2);
    let mut pass_calculator = PassCalculator::new();
    let mut one_timer = OneTimerCalculator::new();

    update_pass(
        &mut pass_calculator,
        frame(10, 1.0),
        ball(0.0, glam::Vec3::ZERO),
        vec![touch(10, 1.0, passer, true)],
    );
    update_pass(
        &mut pass_calculator,
        frame(20, 2.0),
        ball(800.0, glam::Vec3::new(1600.0, 0.0, 0.0)),
        vec![touch(20, 2.0, receiver.clone(), true)],
    );
    update_one_timer(
        &mut one_timer,
        &pass_calculator,
        frame(20, 2.0),
        ball(800.0, glam::Vec3::new(1600.0, 0.0, 0.0)),
    );

    finish_one_timer(&mut one_timer, &pass_calculator);
    assert!(one_timer.player_stats().get(&receiver).is_none());
    assert!(one_timer.events().is_empty());
}

/// `(frame, time, ball position, ball velocity)` from a live capture.
type RecordedBallFrame = (usize, f32, [f32; 3], [f32; 3]);

fn recorded_ball(&(_, _, position, velocity): &RecordedBallFrame) -> BallFrameState {
    BallFrameState::Present(BallSample {
        rigid_body: rigid_body(
            glam::Vec3::from_array(position),
            glam::Vec3::from_array(velocity),
        ),
    })
}

/// Runs a pass from `passer_frame` and the receiver's touch on `touch_frame`
/// through the recorded ball samples.
fn run_recorded_one_timer(
    passer_frame: &RecordedBallFrame,
    frames: &[RecordedBallFrame],
    touch_frame: usize,
    is_team_0: bool,
) -> OneTimerCalculator {
    let mut pass_calculator = PassCalculator::new();
    let mut one_timer = OneTimerCalculator::new();
    let samples = std::iter::once(passer_frame).chain(frames);
    for (index, recorded) in samples.enumerate() {
        let &(frame_number, time, _, _) = recorded;
        let touch_events = if index == 0 {
            vec![touch(frame_number, time, PlayerId::Steam(1), is_team_0)]
        } else if frame_number == touch_frame {
            vec![touch(frame_number, time, PlayerId::Steam(2), is_team_0)]
        } else {
            Vec::new()
        };
        update_pass(
            &mut pass_calculator,
            frame(frame_number, time),
            recorded_ball(recorded),
            touch_events,
        );
        update_one_timer(
            &mut one_timer,
            &pass_calculator,
            frame(frame_number, time),
            recorded_ball(recorded),
        );
    }
    finish_one_timer(&mut one_timer, &pass_calculator);
    one_timer
}

// Live capture soak-2 at 120 Hz: the receiver's strike lands over two ticks
// (+1217 then +570 uu/s, the same direction). Only the second leaves the ball
// at its shot speed (1895 uu/s, on net); after the first it is at 1360 uu/s
// and not yet heading on net.
#[allow(clippy::excessive_precision)]
const LIVE_STRIKE_OVER_TWO_TICKS_ON_NET: &[RecordedBallFrame] = &[
    (
        29734,
        287.7212,
        [2039.899, 561.230, 93.130],
        [462.705, -291.970, 0.000],
    ),
    (
        29735,
        287.7338,
        [2041.909, 550.814, 93.205],
        [-132.518, -1353.184, 28.683],
    ),
    (
        29736,
        287.7421,
        [2038.618, 535.881, 93.465],
        [-411.066, -1849.701, 38.412],
    ),
    (
        29737,
        287.7547,
        [2033.290, 512.534, 93.870],
        [-410.901, -1848.996, 30.266],
    ),
    (
        29738,
        287.7630,
        [2029.869, 497.125, 94.081],
        [-410.791, -1848.526, 24.835],
    ),
];

#[test]
fn reads_a_strike_spread_over_two_ticks_after_both_land() {
    let passer = (
        29500,
        285.6221,
        [692.829, 1409.897, 122.231],
        [72.891, 416.057, -1178.642],
    );
    let one_timer =
        run_recorded_one_timer(&passer, LIVE_STRIKE_OVER_TWO_TICKS_ON_NET, 29735, false);
    let event = one_timer.events().first().expect("one-timer event");
    assert!(event.ball_speed > 1800.0, "{event:?}");
}

// Pair 2's live capture at 120 Hz: the receiver's strike lands over two ticks
// (+1128 then +571 uu/s). After the first the ball would cross the goal line
// under the crossbar; the finished strike (2254 uu/s) sails over it, as the
// replay and the 30 Hz resample of the same match read it.
#[allow(clippy::excessive_precision)]
const LIVE_STRIKE_OVER_TWO_TICKS_OVER_BAR: &[RecordedBallFrame] = &[
    (
        2812,
        27.0232,
        [-2621.703, 311.422, 136.790],
        [500.475, 451.931, -144.061],
    ),
    (
        2813,
        27.0315,
        [-2615.886, 319.274, 137.309],
        [820.183, 1477.401, 194.763],
    ),
    (
        2814,
        27.0440,
        [-2604.009, 342.225, 141.727],
        [981.880, 1996.337, 360.918],
    ),
    (
        2815,
        27.0524,
        [-2595.829, 358.857, 144.689],
        [981.630, 1995.827, 355.408],
    ),
    (
        2816,
        27.0607,
        [-2587.648, 375.486, 147.602],
        [981.380, 1995.317, 349.897],
    ),
    (
        2817,
        27.0690,
        [-2579.469, 392.108, 150.474],
        [981.130, 1994.807, 344.387],
    ),
];

#[test]
fn judges_a_strike_spread_over_two_ticks_by_its_finished_trajectory() {
    let passer = (
        2635,
        25.3809,
        [-3669.443, -615.913, 249.358],
        [501.103, 672.763, -419.245],
    );
    let one_timer =
        run_recorded_one_timer(&passer, LIVE_STRIKE_OVER_TWO_TICKS_OVER_BAR, 2813, true);
    assert!(one_timer.events().is_empty(), "{:?}", one_timer.events());
}

// Paired capture 2 (SAFRAME4) resampled to one frame per 1/30 s: the receiver
// strikes the ball 400 uu from the goal line (6247, 3132 uu/s, on net). From
// where it was struck the shot is 0.68 off the goal centre; the first sample
// after the strike is already 80 uu further on, where the angle to the goal
// centre reads 0.63, under the 0.65 gate. At 120 Hz the sample 8 ms after the
// strike reads 0.67.
#[allow(clippy::excessive_precision)]
const STRIKE_NEAR_GOAL_RESAMPLED: &[RecordedBallFrame] = &[
    (
        6245,
        209.2973,
        [722.684, -4717.092, 93.140],
        [-781.992, 225.860, 0.000],
    ),
    (
        6246,
        209.3306,
        [696.787, -4709.616, 93.140],
        [-773.911, 223.500, 0.000],
    ),
    (
        6247,
        209.3640,
        [676.062, -4789.350, 105.454],
        [-704.621, -3022.149, 426.649],
    ),
    (
        6248,
        209.3973,
        [652.583, -4890.030, 119.215],
        [-703.901, -3019.069, 404.530],
    ),
];

#[test]
fn reads_goal_alignment_from_where_the_shot_was_struck() {
    let passer = (
        6175,
        206.9659,
        [3284.916, -4618.994, 175.379],
        [-1107.118, -1488.693, 27.339],
    );
    let one_timer = run_recorded_one_timer(&passer, STRIKE_NEAR_GOAL_RESAMPLED, 6247, false);
    let event = one_timer.events().first().expect("one-timer event");
    assert!((0.67..0.70).contains(&event.goal_alignment), "{event:?}");
}
