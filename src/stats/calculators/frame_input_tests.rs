use super::*;

fn sample_replay() -> boxcars::Replay {
    let bytes = std::fs::read("assets/post-eac-ranked-duel-2026-04-28-a.replay").unwrap();
    boxcars::ParserBuilder::new(&bytes)
        .must_parse_network_data()
        .parse()
        .unwrap()
}

fn sample_demolish(attacker: PlayerId, victim: PlayerId, frame: usize) -> DemolishInfo {
    DemolishInfo {
        time: frame as f32 * 0.1,
        seconds_remaining: 250,
        frame,
        attacker,
        victim,
        attacker_velocity: boxcars::Vector3f {
            x: 1500.0,
            y: 0.0,
            z: 0.0,
        },
        victim_velocity: boxcars::Vector3f {
            x: 0.0,
            y: 0.0,
            z: 0.0,
        },
        attacker_location: Some(boxcars::Vector3f {
            x: 100.0,
            y: 200.0,
            z: 17.0,
        }),
        victim_location: boxcars::Vector3f {
            x: 150.0,
            y: 200.0,
            z: 17.0,
        },
    }
}

#[test]
fn timeline_frame_input_includes_current_frame_demolish_locations() {
    let replay = sample_replay();
    let mut processor = ReplayProcessor::new(&replay).unwrap();
    processor.process_long_enough_to_get_actor_ids().unwrap();

    let attacker = processor.team_one[0].clone();
    let victim = processor.team_zero[0].clone();
    let attacker_car = processor.get_car_actor_id(&attacker).unwrap();
    let victim_car = processor.get_car_actor_id(&victim).unwrap();

    let frame = boxcars::Frame {
        time: 20.0,
        delta: 0.1,
        new_actors: Vec::new(),
        deleted_actors: Vec::new(),
        updated_actors: vec![boxcars::UpdatedAttribute {
            actor_id: attacker_car,
            object_id: *processor
                .get_object_id_for_key(DEMOLISH_EXTENDED_KEY)
                .unwrap(),
            stream_id: boxcars::StreamId(0),
            attribute: boxcars::Attribute::DemolishExtended(Box::new(boxcars::DemolishExtended {
                attacker_pri: boxcars::ActiveActor {
                    active: true,
                    actor: processor.player_to_actor_id[&attacker],
                },
                self_demo: boxcars::ActiveActor {
                    active: true,
                    actor: boxcars::ActorId(-1),
                },
                self_demolish: false,
                goal_explosion_owner: boxcars::ActiveActor {
                    active: true,
                    actor: boxcars::ActorId(-1),
                },
                attacker: boxcars::ActiveActor {
                    active: true,
                    actor: attacker_car,
                },
                victim: boxcars::ActiveActor {
                    active: true,
                    actor: victim_car,
                },
                attacker_velocity: boxcars::Vector3f {
                    x: 20.0,
                    y: 0.0,
                    z: 0.0,
                },
                victim_velocity: boxcars::Vector3f {
                    x: 0.0,
                    y: 0.0,
                    z: 0.0,
                },
            })),
        }],
    };

    processor.demolishes.clear();
    processor.update_demolishes(&frame, 400).unwrap();

    let input = FrameInput::timeline(&processor, 400, frame.time, 0.1);
    let demo_events = &input.frame_events_state().demo_events;
    assert_eq!(demo_events.len(), 1);
    assert_eq!(demo_events[0].attacker, attacker);
    assert_eq!(demo_events[0].victim, victim);
    assert!(demo_events[0].attacker_location.is_some());

    // Subsequent frame with no demolish clears current-frame demolishes.
    let empty_frame = boxcars::Frame {
        time: 20.1,
        delta: 0.1,
        new_actors: Vec::new(),
        updated_actors: Vec::new(),
        deleted_actors: Vec::new(),
    };
    processor.update_demolishes(&empty_frame, 401).unwrap();
    let next_input = FrameInput::timeline(&processor, 401, empty_frame.time, 0.1);
    assert!(next_input.frame_events_state().demo_events.is_empty());
}

#[test]
fn aggregate_events_since_last_sample_does_not_panic_after_processor_reset() {
    let replay = sample_replay();
    let mut processor = ReplayProcessor::new(&replay).unwrap();
    processor.process_long_enough_to_get_actor_ids().unwrap();

    let attacker = processor.team_one[0].clone();
    let victim = processor.team_zero[0].clone();
    processor
        .demolishes
        .push(sample_demolish(attacker.clone(), victim.clone(), 10));
    processor
        .demolishes
        .push(sample_demolish(attacker, victim, 20));

    let mut builder = ReplayFrameInputBuilder::default();
    let first = builder.aggregate(&processor, 20, 2.0, 0.1);
    assert_eq!(first.frame_events_state().demo_events.len(), 2);

    // Resetting the processor shortens event slices below the saved cursors.
    processor.reset();
    let after_reset = builder.aggregate(&processor, 0, 0.0, 0.0);
    assert!(after_reset.frame_events_state().demo_events.is_empty());
    assert!(after_reset.frame_events_state().touch_events.is_empty());
    assert!(after_reset.frame_events_state().goal_events.is_empty());
}

#[test]
fn from_parts_supports_with_player_control_state() {
    let player_id = boxcars::RemoteId::Steam(42);
    let mut players = crate::util::hash::HashMap::default();
    players.insert(
        player_id.clone(),
        PlayerControlSample {
            double_jump_active: true,
            dodge_active: true,
        },
    );
    let control_state = PlayerControlState { players };

    let input = FrameInput::from_parts(
        FrameInfo {
            frame_number: 1,
            time: 0.1,
            dt: 0.1,
            seconds_remaining: Some(300),
        },
        GameplayState::default(),
        BallFrameState::Missing,
        PlayerFrameState::default(),
        FrameEventsState::default(),
    )
    .with_player_control_state(control_state.clone());

    assert_eq!(input.player_control_state().players.len(), 1);
    let sample = &input.player_control_state().players[&player_id];
    assert!(sample.double_jump_active);
    assert!(sample.dodge_active);
}
