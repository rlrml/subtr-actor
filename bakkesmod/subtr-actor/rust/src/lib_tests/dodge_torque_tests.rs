#[derive(Clone, Copy)]
enum TorqueEntry {
    Host,
    Client { local: u32, replicated: bool },
    LegacyContact,
}

/// Feeds a jump and dodge by car 0 at 120 Hz beside a stationary car 1. Each
/// frame from the dodge on reports `torques` through `entry`. Returns the
/// finished `dodge` events.
fn run_dodge(entry: TorqueEntry, torques: &[SaPlayerDodgeTorque]) -> Vec<serde_json::Value> {
    let engine = subtr_actor_bakkesmod_engine_create();
    let dt = 1.0 / 120.0;
    for frame_number in 0..120u64 {
        let time = 1.0 + frame_number as f32 * dt;
        let airborne = frame_number >= 20;
        let height = if airborne {
            17.0 + (frame_number - 20) as f32 * 2.5
        } else {
            17.0
        };
        let mut dodger = player_at_index(
            0,
            true,
            SaVec3 {
                x: frame_number as f32 * 10.0,
                y: 0.0,
                z: height.min(140.0),
            },
        );
        dodger.rigid_body.linear_velocity = SaVec3 {
            x: 1200.0,
            y: 0.0,
            z: if airborne { 300.0 } else { 0.0 },
        };
        dodger.jump_active = u8::from(airborne);
        dodger.dodge_active = u8::from(frame_number >= 30);
        let parked = player_at_index(
            1,
            false,
            SaVec3 {
                x: -3000.0,
                y: 2000.0,
                z: 17.0,
            },
        );
        let players = [dodger, parked];
        let ball = rigid_body(
            SaVec3 {
                x: 3000.0,
                y: 3000.0,
                z: 92.75,
            },
            SaVec3::default(),
        );
        let mut frame = live_frame(frame_number, ball, &players);
        frame.time = time;
        frame.dt = dt;
        let sidecar: &[SaPlayerDodgeTorque] = if frame_number >= 30 { torques } else { &[] };
        let status = unsafe {
            match entry {
                TorqueEntry::Host => subtr_actor_bakkesmod_process_torque_contact_frame(
                    engine,
                    &frame,
                    sidecar.as_ptr(),
                    sidecar.len(),
                ),
                TorqueEntry::Client { local, replicated } => {
                    frame.has_replicated_car_components = u8::from(replicated);
                    subtr_actor_bakkesmod_process_client_torque_contact_frame(
                        engine,
                        &frame,
                        local,
                        sidecar.as_ptr(),
                        sidecar.len(),
                    )
                }
                TorqueEntry::LegacyContact => {
                    subtr_actor_bakkesmod_process_contact_frame(engine, &frame)
                }
            }
        };
        assert!(status >= 0, "frame {frame_number} rejected: {status}");
    }
    assert_eq!(unsafe { subtr_actor_bakkesmod_finish(engine) }, 0);
    let events = live_events_json_value(engine)["events"]
        .as_array()
        .expect("events array")
        .iter()
        .filter(|event| event["meta"]["stream"] == "dodge")
        .cloned()
        .collect();
    unsafe { subtr_actor_bakkesmod_engine_destroy(engine) };
    events
}

const SIDE_DIAGONAL_TORQUE: SaVec3 = SaVec3 {
    x: 253.0,
    y: 53.0,
    z: 0.0,
};

fn torque_for(player_index: u32, torque: SaVec3) -> SaPlayerDodgeTorque {
    SaPlayerDodgeTorque {
        player_index,
        torque,
    }
}

fn dodge_torques(events: &[serde_json::Value]) -> Vec<serde_json::Value> {
    events
        .iter()
        .map(|event| event["payload"]["payload"]["dodge_torque"].clone())
        .collect()
}

#[test]
fn reported_dodge_torque_reaches_the_dodge_in_replay_units() {
    let events = run_dodge(
        TorqueEntry::Host,
        &[torque_for(0, SIDE_DIAGONAL_TORQUE)],
    );
    assert_eq!(events.len(), 1, "{events:?}");
    let torque: Vec<f64> = serde_json::from_value(dodge_torques(&events)[0].clone()).unwrap();
    for (got, want) in torque.iter().zip([2.53, 0.53, 0.0]) {
        assert!((got - want).abs() < 1e-4, "{torque:?}");
    }
    // The same dodge reported through the local car of a client session.
    let events = run_dodge(
        TorqueEntry::Client {
            local: 0,
            replicated: false,
        },
        &[torque_for(0, SIDE_DIAGONAL_TORQUE)],
    );
    assert_eq!(dodge_torques(&events).len(), 1);
    assert!(dodge_torques(&events)[0].is_array(), "{events:?}");
}

#[test]
fn a_spectator_observes_remote_dodge_and_torque_only_with_replicated_components() {
    let torques = [torque_for(0, SIDE_DIAGONAL_TORQUE)];
    let spectator = |replicated| {
        run_dodge(
            TorqueEntry::Client {
                local: SA_NO_PLAYER_INDEX,
                replicated,
            },
            &torques,
        )
    };
    assert_eq!(
        dodge_torques(&spectator(true)),
        dodge_torques(&run_dodge(TorqueEntry::Host, &torques))
    );
    assert!(spectator(false).is_empty());
}

#[test]
fn no_torque_is_reported_without_a_sidecar_entry() {
    for (entry, torques) in [
        (TorqueEntry::LegacyContact, vec![]),
        (TorqueEntry::Host, vec![]),
        // Another car's reading is not this car's.
        (TorqueEntry::Host, vec![torque_for(1, SIDE_DIAGONAL_TORQUE)]),
    ] {
        let events = run_dodge(entry, &torques);
        assert_eq!(events.len(), 1, "{events:?}");
        assert_eq!(dodge_torques(&events), [serde_json::Value::Null]);
    }
}

#[test]
fn a_legacy_client_keeps_only_the_local_cars_torque() {
    let mut frame = LiveFrame {
        players: vec![
            live_player_frame(&player_at_index(0, true, SaVec3::default())),
            live_player_frame(&player_at_index(1, false, SaVec3::default())),
        ],
        ..live_frame_data(&SaLiveFrame::default())
    };
    apply_dodge_torques(
        &mut frame,
        &[
            torque_for(0, SIDE_DIAGONAL_TORQUE),
            torque_for(1, SIDE_DIAGONAL_TORQUE),
        ],
    )
    .unwrap();
    client_sampling::ClientSample::default().derive(&mut frame, Some(1));
    assert_eq!(frame.players[0].dodge_torque, None);
    assert_eq!(frame.players[1].dodge_torque, Some([2.53, 0.53, 0.0]));
}

#[test]
fn invalid_torque_sidecars_reject_the_frame_without_consuming_it() {
    let players = [
        player_at_index(0, true, SaVec3::default()),
        player_at_index(1, false, SaVec3::default()),
    ];
    let ball = rigid_body(SaVec3::default(), SaVec3::default());
    let frame = live_frame(1, ball, &players);
    let nan = SaVec3 {
        x: f32::NAN,
        y: 0.0,
        z: 0.0,
    };
    let engine = subtr_actor_bakkesmod_engine_create();
    for torques in [
        vec![torque_for(7, SIDE_DIAGONAL_TORQUE)],
        vec![
            torque_for(0, SIDE_DIAGONAL_TORQUE),
            torque_for(0, SIDE_DIAGONAL_TORQUE),
        ],
        vec![torque_for(0, nan)],
    ] {
        for status in unsafe {
            [
                subtr_actor_bakkesmod_process_torque_contact_frame(
                    engine,
                    &frame,
                    torques.as_ptr(),
                    torques.len(),
                ),
                subtr_actor_bakkesmod_process_client_torque_contact_frame(
                    engine,
                    &frame,
                    0,
                    torques.as_ptr(),
                    torques.len(),
                ),
            ]
        } {
            assert_eq!(status, -1, "{torques:?}");
        }
    }
    let status = unsafe {
        subtr_actor_bakkesmod_process_torque_contact_frame(engine, &frame, ptr::null(), 1)
    };
    assert_eq!(status, -1);
    assert!(engine_last_error(engine).unwrap_or_default().contains("dodge torque"));
    // Nothing was consumed: the same frame is still accepted.
    let status = unsafe {
        subtr_actor_bakkesmod_process_torque_contact_frame(engine, &frame, ptr::null(), 0)
    };
    assert!(status >= 0, "{status}");
    unsafe { subtr_actor_bakkesmod_engine_destroy(engine) };
}
