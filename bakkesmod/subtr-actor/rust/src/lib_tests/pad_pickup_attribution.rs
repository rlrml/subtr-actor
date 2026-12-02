/// The sampler reports pad 7's picker (index 0) while a bystander (index 1) is parked on
/// the pad and the picker has been carried away from it, as after a scripted teleport.
fn pad_pickup_credits(
    reported_picker: Option<u32>,
) -> (Option<subtr_actor::PlayerId>, Vec<subtr_actor::PlayerId>) {
    let engine = subtr_actor_bakkesmod_engine_create();
    let pad = SaVec3 {
        x: -3072.0,
        y: -4096.0,
        z: 17.0,
    };
    let picker = |boost: f32| {
        let mut player = player_at_index(
            0,
            true,
            SaVec3 {
                x: 0.0,
                y: 0.0,
                z: 17.0,
            },
        );
        player.boost_amount = boost;
        player.last_boost_amount = boost;
        player
    };
    let mut bystander = player_at_index(1, false, pad);
    bystander.boost_amount = 255.0;
    bystander.last_boost_amount = 255.0;
    let ball = rigid_body(
        SaVec3 {
            x: 0.0,
            y: 2000.0,
            z: 92.75,
        },
        SaVec3::default(),
    );
    let before = [picker(50.0), bystander];
    let frame = live_frame(1, ball, &before);
    assert_eq!(unsafe { subtr_actor_bakkesmod_process_frame(engine, &frame) }, 0);

    let after = [picker(255.0), bystander];
    let pickup = [SaBoostPadEvent {
        timing: SaEventTiming::default(),
        pad_id: 7,
        kind: SaBoostPadEventKind::PickedUp as u32,
        sequence: 1,
        player_index: reported_picker.unwrap_or(0),
        has_player: u8::from(reported_picker.is_some()),
    }];
    let mut frame = live_frame(2, ball, &after);
    frame.boost_pad_events = pickup.as_ptr();
    frame.boost_pad_event_count = pickup.len();
    assert_eq!(unsafe { subtr_actor_bakkesmod_process_frame(engine, &frame) }, 0);
    for number in 3..10 {
        let frame = live_frame(number, ball, &after);
        assert_eq!(unsafe { subtr_actor_bakkesmod_process_frame(engine, &frame) }, 0);
    }

    let engine_ref = unsafe { engine.as_ref().expect("engine should be valid") };
    let reported = engine_ref
        .live_event_history
        .boost_pad_events
        .iter()
        .find(|event| event.pad_id == "7")
        .expect("pad 7 pickup reaches the graph")
        .player
        .clone();
    let credited = engine_ref
        .graph
        .state::<subtr_actor::BoostCalculator>()
        .expect("boost calculator")
        .pickup_events()
        .iter()
        .map(|event| event.player_id.clone())
        .collect();
    unsafe { subtr_actor_bakkesmod_engine_destroy(engine) };
    (reported, credited)
}

#[test]
fn reported_pad_picker_is_credited_over_a_nearer_bystander() {
    let (reported, credited) = pad_pickup_credits(Some(0));
    assert_eq!(reported, Some(player_id(0)));
    assert_eq!(credited, vec![player_id(0)]);
}

#[test]
fn unreported_pad_picker_is_not_inferred_from_a_nearby_car() {
    let (reported, credited) = pad_pickup_credits(None);
    assert_eq!(reported, None);
    assert!(!credited.contains(&player_id(1)), "credited {credited:?}");
}
