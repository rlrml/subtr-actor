/// One 120 Hz sample of a blue car playing the ball off the orange backboard.
struct BackboardStep {
    ball_y: f32,
    ball_velocity_y: f32,
    touch: bool,
}

/// Feeds the samples through the live engine, draining after every frame as
/// the plugin does, and counts the drained backboard events.
fn drained_backboard_events(steps: &[BackboardStep]) -> usize {
    let engine = subtr_actor_bakkesmod_engine_create();
    let mut backboard = 0;
    for (index, step) in steps.iter().enumerate() {
        let frame_number = index as u64 + 1;
        let time = frame_number as f32 / 120.0;
        let players = [
            player_at_index(
                0,
                true,
                SaVec3 {
                    x: 0.0,
                    y: step.ball_y - 160.0,
                    z: 1000.0,
                },
            ),
            player_at_index(
                1,
                false,
                SaVec3 {
                    x: 2000.0,
                    y: -3000.0,
                    z: 17.0,
                },
            ),
        ];
        let touches = [SaTouchEvent {
            timing: SaEventTiming {
                frame_number,
                time,
                has_timing: 1,
                ..SaEventTiming::default()
            },
            player_index: 0,
            has_player: 1,
            is_team_0: 1,
            closest_approach_distance: 10.0,
            has_closest_approach_distance: 1,
        }];
        let mut frame = live_frame(
            frame_number,
            rigid_body(
                SaVec3 {
                    x: 0.0,
                    y: step.ball_y,
                    z: 1000.0,
                },
                SaVec3 {
                    x: 0.0,
                    y: step.ball_velocity_y,
                    z: 0.0,
                },
            ),
            &players,
        );
        frame.time = time;
        frame.dt = 1.0 / 120.0;
        if step.touch {
            frame.touches = touches.as_ptr();
            frame.touch_count = touches.len();
        }
        assert!(unsafe { subtr_actor_bakkesmod_process_frame(engine, &frame) } >= 0);

        let mut events = [SaMechanicEvent {
            kind: SaMechanicKind::Goal,
            player_index: 0,
            is_team_0: 0,
            frame_number: 0,
            time: 0.0,
            confidence: 0.0,
        }; 16];
        loop {
            let count = unsafe {
                subtr_actor_bakkesmod_drain_events(engine, events.as_mut_ptr(), events.len())
            };
            backboard += events[..count]
                .iter()
                .filter(|event| event.kind == SaMechanicKind::Backboard)
                .count();
            if count < events.len() {
                break;
            }
        }
    }
    unsafe { subtr_actor_bakkesmod_engine_destroy(engine) };
    backboard
}

/// The shot, the ball flying into the backboard and the rebound, sampled for
/// over a second so several interim projections pass.
fn backboard_shot_and_rebound() -> Vec<BackboardStep> {
    let mut steps = vec![BackboardStep {
        ball_y: 3000.0,
        ball_velocity_y: 1500.0,
        touch: true,
    }];
    let mut y = 3000.0;
    while y < 5010.0 {
        y += 1500.0 / 120.0;
        steps.push(BackboardStep {
            ball_y: y,
            ball_velocity_y: 1500.0,
            touch: false,
        });
    }
    for _ in 0..120 {
        y -= 900.0 / 120.0;
        steps.push(BackboardStep {
            ball_y: y,
            ball_velocity_y: -900.0,
            touch: false,
        });
    }
    steps
}

#[test]
fn one_backboard_bounce_drains_once_across_interim_projections() {
    assert_eq!(drained_backboard_events(&backboard_shot_and_rebound()), 1);
}

/// The double-tap follow-up pinches the ball between the car and the
/// backboard: it reverses off the board, off the car and off the board again
/// within a few samples. `BackboardBounceCalculator` reports every sampled
/// reversal as a new bounce, since it keeps no memory of the bounce it already
/// attributed to the same touch, so one follow-up drains as three.
#[test]
#[ignore = "BackboardBounceCalculator reports each reversal of a pinch; the fix belongs in backboard_bounce.rs"]
fn pinched_follow_up_is_one_more_backboard_bounce() {
    let mut steps = backboard_shot_and_rebound();
    steps.truncate(steps.len() - 118);
    let mut y = steps.last().unwrap().ball_y;
    for (velocity, touch) in [
        (1200.0, true),
        (1200.0, true),
        (-600.0, false),
        (800.0, true),
        (-500.0, false),
        (700.0, true),
        (-400.0, false),
    ] {
        y += velocity / 120.0;
        steps.push(BackboardStep {
            ball_y: y,
            ball_velocity_y: velocity,
            touch,
        });
    }
    for _ in 0..60 {
        y -= 600.0 / 120.0;
        steps.push(BackboardStep {
            ball_y: y,
            ball_velocity_y: -600.0,
            touch: false,
        });
    }
    assert_eq!(drained_backboard_events(&steps), 2);
}
