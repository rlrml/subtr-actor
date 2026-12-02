use boxcars::{Quaternion, RemoteId, RigidBody, Vector3f};
use subtr_actor::{EventLifecycle, EventTransaction, GameplayPhase, LivePlayState};
use subtr_actor_live::{
    FramePayload, LiveFrame, LiveMatchMeta, LivePlayerFrame, LiveRosterPlayer, WireEventHistory,
    WireFrameEventsState, WireTouchEvent,
};

use super::*;

fn rigid_body(x: f32, y: f32, z: f32, vx: f32) -> RigidBody {
    RigidBody {
        sleeping: false,
        location: Vector3f { x, y, z },
        rotation: Quaternion {
            x: 0.0,
            y: 0.0,
            z: 0.0,
            w: 1.0,
        },
        linear_velocity: Some(Vector3f {
            x: vx,
            y: 0.0,
            z: 0.0,
        }),
        angular_velocity: Some(Vector3f {
            x: 0.0,
            y: 0.0,
            z: 0.0,
        }),
    }
}

fn frame(frame_number: u64) -> LiveFrame {
    LiveFrame {
        frame_number,
        time: frame_number as f32 / 30.0,
        dt: 1.0 / 30.0,
        seconds_remaining: Some(300),
        ball_has_been_hit: Some(frame_number > 0),
        live_play: Some(true),
        ball: Some(rigid_body(0.0, 2000.0, 92.75, 0.0)),
        players: vec![LivePlayerFrame {
            player_index: 0,
            name: Some("Alice".to_owned()),
            is_team_0: true,
            rigid_body: Some(rigid_body(0.0, -1000.0, 17.0, 500.0)),
            boost_amount: 85.0,
            last_boost_amount: 85.0,
            ..LivePlayerFrame::default()
        }],
        ..LiveFrame::default()
    }
}

fn meta_named(name: &str) -> LiveMatchMeta {
    LiveMatchMeta {
        players: vec![LiveRosterPlayer {
            player_id: RemoteId::SplitScreen(0),
            name: Some(name.to_owned()),
            is_team_0: true,
            car_body_id: None,
        }],
        ..LiveMatchMeta::default()
    }
}

fn frame_message(seq: u64, match_id: u64, frame_number: u64) -> ServerMessage {
    frame_message_with_events(seq, match_id, frame_number, WireFrameEventsState::default())
}

fn frame_message_with_events(
    seq: u64,
    match_id: u64,
    frame_number: u64,
    derived_events: WireFrameEventsState,
) -> ServerMessage {
    ServerMessage::Frame {
        seq,
        match_id,
        payload: Box::new(FramePayload {
            frame: frame(frame_number),
            derived_events,
            live_play: LivePlayState::new(GameplayPhase::ActivePlay),
        }),
    }
}

fn server_info(
    seq: u64,
    server_session_id: u64,
    match_id: u64,
    frame_rate_capped: bool,
) -> ServerMessage {
    ServerMessage::ServerInfo {
        protocol_major: subtr_actor_live::PROTOCOL_MAJOR,
        protocol_minor: subtr_actor_live::PROTOCOL_MINOR,
        server: "test".to_owned(),
        server_session_id,
        match_id,
        frame_rate_capped,
        seq,
    }
}

fn touch_events(frame_number: usize) -> WireFrameEventsState {
    WireFrameEventsState {
        touch_events: vec![WireTouchEvent {
            touch_id: Some(frame_number as u64),
            time: frame_number as f32 / 30.0,
            frame: frame_number,
            team_is_team_0: true,
            player: Some(RemoteId::SplitScreen(0)),
            player_position: Some(Vector3f {
                x: 0.0,
                y: 0.0,
                z: 17.0,
            }),
            closest_approach_distance: Some(12.0),
            contact_local_ball_position: None,
            contact_local_hitbox_point: None,
            contact_world_hitbox_point: None,
            dodge_contact: false,
        }],
        ..WireFrameEventsState::default()
    }
}

#[test]
fn downsampled_frames_integrate_dt_guard_overflow_and_cap_large_jumps() {
    assert_eq!(
        effective_dt(None, &frame(10)),
        EffectiveDt {
            dt: 1.0 / 30.0,
            large_dt_jump: false
        }
    );
    assert_eq!(
        effective_dt(Some((9, 9.0 / 30.0)), &frame(10)),
        EffectiveDt {
            dt: 1.0 / 30.0,
            large_dt_jump: false
        }
    );
    let gap = effective_dt(Some((4, 4.0 / 30.0)), &frame(10));
    assert!((gap.dt - 6.0 / 30.0).abs() < 1e-6, "{gap:?}");
    assert!(!gap.large_dt_jump);

    // Guard against u64::MAX + 1 overflow.
    let at_max = effective_dt(Some((u64::MAX, 100.0)), &frame(0));
    assert_eq!(at_max.dt, 1.0 / 30.0);
    assert!(!at_max.large_dt_jump);

    // Large dt jumps across skipped frames are capped and flagged.
    let mut far_frame = frame(600);
    far_frame.time = 20.0;
    let capped = effective_dt(Some((10, 1.0)), &far_frame);
    assert_eq!(capped.dt, MAX_EFFECTIVE_DT_SECONDS);
    assert!(capped.large_dt_jump);
}

#[test]
fn legacy_reconnect_finishes_and_resets_previous_session() {
    let mut store = LiveStateStore::new();
    let mut driver = LiveGraphDriver::new();
    let mut outputs = Vec::new();
    let mut sink = |output| outputs.push(output);

    driver
        .on_message(&mut store, server_info(1, 0, 0, false), &mut sink)
        .unwrap();
    for (seq, frame_number) in (2..20).zip(0..) {
        driver
            .on_message(&mut store, frame_message(seq, 0, frame_number), &mut sink)
            .unwrap();
    }
    assert!(store.latest().is_some());

    // Legacy v1.0 server (session_id == 0): resubscribe cannot prove
    // same-match continuity, so it finishes and resets cleanly.
    driver
        .on_message(&mut store, server_info(40, 0, 0, false), &mut sink)
        .unwrap();

    assert!(matches!(outputs.last(), Some(DriverOutput::Resubscribed)));
    assert!(store.latest().is_none());
    assert!(store.meta().is_none());
}

#[test]
fn match_end_finalized_events_resolve_player_name_from_store() {
    let mut store = LiveStateStore::new();
    let mut driver = LiveGraphDriver::new();
    let mut outputs = Vec::new();
    let alice = RemoteId::SplitScreen(0);

    driver
        .on_message(&mut store, server_info(1, 77, 0, false), &mut |o| {
            outputs.push(o)
        })
        .unwrap();
    driver
        .on_message(
            &mut store,
            ServerMessage::MatchStart {
                seq: 2,
                match_id: 1,
                meta: meta_named("Alice"),
            },
            &mut |o| outputs.push(o),
        )
        .unwrap();
    driver
        .on_message(
            &mut store,
            frame_message_with_events(3, 1, 0, touch_events(0)),
            &mut |o| outputs.push(o),
        )
        .unwrap();

    outputs.clear();
    driver
        .on_message(
            &mut store,
            ServerMessage::MatchEnd {
                seq: 4,
                match_id: 1,
            },
            &mut |o| outputs.push(o),
        )
        .unwrap();

    // Finalized transactions emitted on MatchEnd can still resolve player names
    // via store.player_name() even though active match state has cleared.
    let finalized_players: Vec<_> = outputs
        .iter()
        .filter_map(|output| match output {
            DriverOutput::EventTransactions { transactions, .. } => Some(transactions.iter()),
            _ => None,
        })
        .flatten()
        .filter_map(|tx| match tx {
            EventTransaction::Upsert { event, .. }
                if event.meta.lifecycle == EventLifecycle::Finalized =>
            {
                event.meta.primary_player.clone()
            }
            _ => None,
        })
        .collect();
    assert!(
        finalized_players.contains(&alice),
        "MatchEnd should emit finalized events referencing Alice"
    );
    assert_eq!(store.player_name(&alice), Some("Alice"));
    assert!(store.meta().is_none());
    assert!(matches!(
        outputs.last(),
        Some(DriverOutput::MatchEnded {
            match_id: Some(1),
            coverage: AnalysisCoverage::Complete
        })
    ));
}

#[test]
fn same_match_reconnect_preserves_graph_and_marks_partial_coverage() {
    let mut store = LiveStateStore::new();
    let mut driver = LiveGraphDriver::new();
    let mut outputs = Vec::new();

    driver
        .on_message(&mut store, server_info(1, 50, 0, false), &mut |output| {
            outputs.push(output)
        })
        .unwrap();
    driver
        .on_message(
            &mut store,
            ServerMessage::MatchStart {
                seq: 2,
                match_id: 1,
                meta: meta_named("Alice"),
            },
            &mut |output| outputs.push(output),
        )
        .unwrap();
    for i in 0..=5 {
        driver
            .on_message(&mut store, frame_message(3 + i, 1, i), &mut |output| {
                outputs.push(output)
            })
            .unwrap();
    }
    assert_eq!(driver.coverage(), AnalysisCoverage::Complete);

    // Reconnect to the same session and match after missing frames 6..=10.
    outputs.clear();
    driver
        .on_message(&mut store, server_info(20, 50, 1, false), &mut |output| {
            outputs.push(output)
        })
        .unwrap();
    assert!(matches!(
        outputs.as_slice(),
        [DriverOutput::MatchResumed {
            match_id: Some(1),
            coverage: AnalysisCoverage::Partial {
                interrupted: true,
                ..
            }
        }]
    ));
    driver
        .on_message(
            &mut store,
            ServerMessage::MatchStart {
                seq: 21,
                match_id: 1,
                meta: meta_named("Alice"),
            },
            &mut |output| outputs.push(output),
        )
        .unwrap();
    driver
        .on_message(
            &mut store,
            ServerMessage::EventHistorySnapshot {
                seq: 22,
                match_id: 1,
                history: WireEventHistory::default(),
                latest_frame: Some(Box::new(FramePayload {
                    frame: frame(10),
                    derived_events: WireFrameEventsState::default(),
                    live_play: LivePlayState::new(GameplayPhase::ActivePlay),
                })),
            },
            &mut |output| outputs.push(output),
        )
        .unwrap();
    assert_eq!(
        driver.coverage(),
        AnalysisCoverage::Partial {
            missed_frames: 5,
            throttled: false,
            joined_mid_match: false,
            interrupted: true,
            large_dt_jumps: 0,
        }
    );

    // Continuing with frame 11 does not double-count the 5 skipped frames (6..=10).
    driver
        .on_message(&mut store, frame_message(23, 1, 11), &mut |output| {
            outputs.push(output)
        })
        .unwrap();
    assert_eq!(
        driver.coverage(),
        AnalysisCoverage::Partial {
            missed_frames: 5,
            throttled: false,
            joined_mid_match: false,
            interrupted: true,
            large_dt_jumps: 0,
        }
    );
}

#[test]
fn reconnect_after_missed_match_end_finalizes_match_1_and_starts_match_2() {
    let mut store = LiveStateStore::new();
    let mut driver = LiveGraphDriver::new();
    let mut outputs = Vec::new();
    let alice = RemoteId::SplitScreen(0);

    driver
        .on_message(&mut store, server_info(1, 50, 0, false), &mut |o| {
            outputs.push(o)
        })
        .unwrap();
    driver
        .on_message(
            &mut store,
            ServerMessage::MatchStart {
                seq: 2,
                match_id: 1,
                meta: meta_named("Alice"),
            },
            &mut |o| outputs.push(o),
        )
        .unwrap();
    driver
        .on_message(
            &mut store,
            frame_message_with_events(3, 1, 0, touch_events(0)),
            &mut |o| outputs.push(o),
        )
        .unwrap();

    // Disconnect; Match 1 ends and Match 2 begins on the same server.
    outputs.clear();
    driver
        .on_message(&mut store, server_info(40, 50, 2, false), &mut |o| {
            outputs.push(o)
        })
        .unwrap();
    assert_eq!(store.player_name(&alice), Some("Alice"));
    assert!(matches!(
        outputs.last(),
        Some(DriverOutput::MatchEnded {
            match_id: Some(1),
            coverage: AnalysisCoverage::Partial {
                interrupted: true,
                ..
            }
        })
    ));

    // Prologue for Match 2 cleanly starts a fresh session.
    driver
        .on_message(
            &mut store,
            ServerMessage::MatchStart {
                seq: 41,
                match_id: 2,
                meta: meta_named("Bob"),
            },
            &mut |o| outputs.push(o),
        )
        .unwrap();
    assert_eq!(store.player_name(&alice), Some("Bob"));
    assert!(matches!(
        outputs.last(),
        Some(DriverOutput::MatchStarted {
            match_id: Some(2),
            ..
        })
    ));
}

#[test]
fn server_restart_with_larger_seq_resets_session() {
    let mut store = LiveStateStore::new();
    let mut driver = LiveGraphDriver::new();
    let mut outputs = Vec::new();

    driver
        .on_message(&mut store, server_info(1, 100, 0, false), &mut |o| {
            outputs.push(o)
        })
        .unwrap();
    driver
        .on_message(
            &mut store,
            ServerMessage::MatchStart {
                seq: 2,
                match_id: 1,
                meta: meta_named("Alice"),
            },
            &mut |o| outputs.push(o),
        )
        .unwrap();
    driver
        .on_message(&mut store, frame_message(3, 1, 0), &mut |o| outputs.push(o))
        .unwrap();

    outputs.clear();
    // Restarted server has a new session_id (200) and a much larger seq (999).
    driver
        .on_message(&mut store, server_info(999, 200, 0, false), &mut |o| {
            outputs.push(o)
        })
        .unwrap();
    assert!(matches!(
        outputs.last(),
        Some(DriverOutput::ServerRestarted {
            server_session_id: Some(200)
        })
    ));
    assert!(store.latest().is_none());
    assert!(store.meta().is_none());
    assert_eq!(store.player_name(&RemoteId::SplitScreen(0)), Some("Alice"));
}

#[test]
fn empty_snapshot_after_old_frame_clears_latest_frame() {
    let mut store = LiveStateStore::new();
    let mut driver = LiveGraphDriver::new();
    let mut sink = |_| {};

    driver
        .on_message(&mut store, server_info(1, 50, 0, false), &mut sink)
        .unwrap();
    driver
        .on_message(&mut store, frame_message(2, 1, 5), &mut sink)
        .unwrap();
    assert!(store.latest().is_some());

    driver
        .on_message(
            &mut store,
            ServerMessage::EventHistorySnapshot {
                seq: 3,
                match_id: 0,
                history: WireEventHistory::default(),
                latest_frame: None,
            },
            &mut sink,
        )
        .unwrap();
    assert!(store.latest().is_none());
}

#[test]
fn throttled_stream_cannot_claim_complete_coverage() {
    let mut full_store = LiveStateStore::new();
    let mut full_driver = LiveGraphDriver::new();
    let mut full_outputs = Vec::new();

    let mut throttled_store = LiveStateStore::new();
    let mut throttled_driver = LiveGraphDriver::new();
    let mut throttled_outputs = Vec::new();

    full_driver
        .on_message(&mut full_store, server_info(1, 88, 0, false), &mut |o| {
            full_outputs.push(o)
        })
        .unwrap();
    throttled_driver
        .on_message(
            &mut throttled_store,
            server_info(1, 88, 0, true),
            &mut |o| throttled_outputs.push(o),
        )
        .unwrap();

    for (store, driver, outputs) in [
        (&mut full_store, &mut full_driver, &mut full_outputs),
        (
            &mut throttled_store,
            &mut throttled_driver,
            &mut throttled_outputs,
        ),
    ] {
        driver
            .on_message(
                store,
                ServerMessage::MatchStart {
                    seq: 2,
                    match_id: 1,
                    meta: meta_named("Alice"),
                },
                &mut |o| outputs.push(o),
            )
            .unwrap();
    }

    // 30 frames of motion: full stream receives every frame; throttled stream
    // receives every 5th frame (simulating max_frame_hz downsampling).
    for frame_number in 0..30u64 {
        let seq = 3 + frame_number;
        full_driver
            .on_message(
                &mut full_store,
                frame_message(seq, 1, frame_number),
                &mut |o| full_outputs.push(o),
            )
            .unwrap();
        if frame_number % 5 == 0 {
            throttled_driver
                .on_message(
                    &mut throttled_store,
                    frame_message(seq, 1, frame_number),
                    &mut |o| throttled_outputs.push(o),
                )
                .unwrap();
        }
    }

    full_driver
        .on_message(
            &mut full_store,
            ServerMessage::MatchEnd {
                seq: 100,
                match_id: 1,
            },
            &mut |o| full_outputs.push(o),
        )
        .unwrap();
    throttled_driver
        .on_message(
            &mut throttled_store,
            ServerMessage::MatchEnd {
                seq: 100,
                match_id: 1,
            },
            &mut |o| throttled_outputs.push(o),
        )
        .unwrap();

    assert!(matches!(
        full_outputs.last(),
        Some(DriverOutput::MatchEnded {
            coverage: AnalysisCoverage::Complete,
            ..
        })
    ));
    match throttled_outputs.last() {
        Some(DriverOutput::MatchEnded {
            coverage:
                AnalysisCoverage::Partial {
                    missed_frames,
                    throttled: true,
                    ..
                },
            ..
        }) => {
            assert_eq!(*missed_frames, 20);
        }
        other => panic!("throttled stream must report Partial coverage, got {other:?}"),
    }
}

#[test]
fn mid_match_first_frame_marks_joined_mid_match_partial_coverage() {
    let mut store = LiveStateStore::new();
    let mut driver = LiveGraphDriver::new();

    driver
        .on_message(&mut store, server_info(1, 90, 0, false), &mut |_| {})
        .unwrap();
    driver
        .on_message(
            &mut store,
            ServerMessage::EventHistorySnapshot {
                seq: 2,
                match_id: 0,
                history: WireEventHistory::default(),
                latest_frame: None,
            },
            &mut |_| {},
        )
        .unwrap();
    driver
        .on_message(
            &mut store,
            ServerMessage::MatchStart {
                seq: 3,
                match_id: 1,
                meta: meta_named("Alice"),
            },
            &mut |_| {},
        )
        .unwrap();

    let mut late_frame = frame(0);
    late_frame.time = 185.0;
    late_frame.seconds_remaining = Some(115);
    late_frame.team_zero_score = Some(2);
    late_frame.team_one_score = Some(1);
    late_frame.ball_has_been_hit = Some(true);

    driver
        .on_message(
            &mut store,
            ServerMessage::Frame {
                seq: 4,
                match_id: 1,
                payload: Box::new(FramePayload {
                    frame: late_frame,
                    derived_events: WireFrameEventsState::default(),
                    live_play: LivePlayState::new(GameplayPhase::ActivePlay),
                }),
            },
            &mut |_| {},
        )
        .unwrap();

    assert_eq!(
        driver.coverage(),
        AnalysisCoverage::Partial {
            missed_frames: 0,
            throttled: false,
            joined_mid_match: true,
            interrupted: false,
            large_dt_jumps: 0,
        }
    );
}

#[test]
fn consecutive_frame_large_dt_is_capped_and_flagged() {
    let mut store = LiveStateStore::new();
    let mut driver = LiveGraphDriver::new();

    driver
        .on_message(&mut store, server_info(1, 91, 0, false), &mut |_| {})
        .unwrap();
    driver
        .on_message(
            &mut store,
            ServerMessage::MatchStart {
                seq: 2,
                match_id: 1,
                meta: meta_named("Alice"),
            },
            &mut |_| {},
        )
        .unwrap();
    driver
        .on_message(&mut store, frame_message(3, 1, 0), &mut |_| {})
        .unwrap();
    assert_eq!(driver.coverage(), AnalysisCoverage::Complete);

    let mut stalled = frame(1);
    stalled.dt = 60.0;
    stalled.time = 60.0;
    driver
        .on_message(
            &mut store,
            ServerMessage::Frame {
                seq: 4,
                match_id: 1,
                payload: Box::new(FramePayload {
                    frame: stalled,
                    derived_events: WireFrameEventsState::default(),
                    live_play: LivePlayState::new(GameplayPhase::ActivePlay),
                }),
            },
            &mut |_| {},
        )
        .unwrap();

    assert_eq!(
        driver.coverage(),
        AnalysisCoverage::Partial {
            missed_frames: 0,
            throttled: false,
            joined_mid_match: false,
            interrupted: false,
            large_dt_jumps: 1,
        }
    );
}
