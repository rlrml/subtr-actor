use std::net::{SocketAddr, TcpStream};
use std::time::{Duration, Instant};

use boxcars::{Quaternion, RemoteId, RigidBody, Vector3f};

use super::*;
use crate::model::{LiveDodgeRefreshedEvent, LiveEventTiming, LivePlayerFrame};

const TEST_IO_TIMEOUT: Duration = Duration::from_secs(10);

fn test_config() -> LiveExportServerConfig {
    LiveExportServerConfig {
        // Keep heartbeats out of the way unless a test opts in.
        heartbeat_interval: Duration::from_secs(120),
        server_name: "test-server".to_owned(),
        ..LiveExportServerConfig::default()
    }
}

fn connect(addr: SocketAddr, path: &str) -> WebSocket<TcpStream> {
    let stream = TcpStream::connect(addr).unwrap();
    stream.set_read_timeout(Some(TEST_IO_TIMEOUT)).unwrap();
    stream.set_write_timeout(Some(TEST_IO_TIMEOUT)).unwrap();
    let (ws, _response) =
        tungstenite::client::client(format!("ws://{addr}{path}").as_str(), stream).unwrap();
    ws
}

fn send_hello(ws: &mut WebSocket<TcpStream>, encoding: Encoding, max_frame_hz: Option<f32>) {
    send_hello_versioned(ws, encoding, max_frame_hz, PROTOCOL_MAJOR, PROTOCOL_MINOR);
}

fn send_hello_versioned(
    ws: &mut WebSocket<TcpStream>,
    encoding: Encoding,
    max_frame_hz: Option<f32>,
    protocol_major: u16,
    protocol_minor: u16,
) {
    let hello = ClientMessage::Hello {
        protocol_major,
        protocol_minor,
        encoding,
        max_frame_hz,
    };
    let bytes = hello.encode(Encoding::Json).unwrap();
    ws.send(Message::text(String::from_utf8(bytes).unwrap()))
        .unwrap();
}

fn recv(ws: &mut WebSocket<TcpStream>, encoding: Encoding) -> ServerMessage {
    loop {
        match ws.read().unwrap() {
            Message::Binary(bytes) => {
                assert_eq!(
                    encoding,
                    Encoding::Postcard,
                    "binary frame sent to a json client"
                );
                return ServerMessage::decode(encoding, &bytes).unwrap();
            }
            Message::Text(text) => {
                assert_eq!(
                    encoding,
                    Encoding::Json,
                    "text frame sent to a postcard client"
                );
                return ServerMessage::decode(encoding, text.as_bytes()).unwrap();
            }
            Message::Ping(_) | Message::Pong(_) => continue,
            other => panic!("unexpected websocket message: {other:?}"),
        }
    }
}

fn vec3(x: f32, y: f32, z: f32) -> Vector3f {
    Vector3f { x, y, z }
}

fn test_rigid_body(location: Vector3f) -> RigidBody {
    RigidBody {
        sleeping: false,
        location,
        rotation: Quaternion {
            x: 0.0,
            y: 0.0,
            z: 0.0,
            w: 1.0,
        },
        linear_velocity: Some(vec3(0.0, 0.0, 0.0)),
        angular_velocity: Some(vec3(0.0, 0.0, 0.0)),
    }
}

fn test_player(index: u32, is_team_0: bool) -> LivePlayerFrame {
    LivePlayerFrame {
        player_index: index,
        name: Some(format!("Player {index}")),
        is_team_0,
        rigid_body: Some(test_rigid_body(vec3(
            index as f32 * 500.0 - 1000.0,
            -4000.0,
            17.0,
        ))),
        boost_amount: 85.0,
        last_boost_amount: 85.0,
        ..LivePlayerFrame::default()
    }
}

/// Ball far away from every player so no touches are synthesized.
fn test_frame(frame_number: u64) -> LiveFrame {
    LiveFrame {
        frame_number,
        time: frame_number as f32 / 30.0,
        dt: 1.0 / 30.0,
        seconds_remaining: Some(280),
        ball_has_been_hit: Some(true),
        live_play: Some(true),
        ball: Some(test_rigid_body(vec3(0.0, 4000.0, 92.75))),
        players: vec![test_player(0, true), test_player(1, false)],
        ..LiveFrame::default()
    }
}

fn frame_with_dodge_refresh(frame_number: u64, counter_value: i32) -> LiveFrame {
    let mut frame = test_frame(frame_number);
    frame.events.dodge_refreshes.push(LiveDodgeRefreshedEvent {
        timing: LiveEventTiming::default(),
        player: RemoteId::SplitScreen(0),
        is_team_0: true,
        counter_value,
    });
    frame
}

fn expect_server_info(message: &ServerMessage) -> u64 {
    match message {
        ServerMessage::ServerInfo {
            protocol_major,
            protocol_minor,
            server,
            server_session_id,
            seq,
            ..
        } => {
            assert_eq!(*protocol_major, PROTOCOL_MAJOR);
            assert_eq!(*protocol_minor, PROTOCOL_MINOR);
            assert_eq!(server, "test-server");
            assert_ne!(*server_session_id, 0);
            *seq
        }
        other => panic!("expected ServerInfo, got {other:?}"),
    }
}

#[test]
fn postcard_stream_and_midstream_json_joiner() {
    let handle = LiveExportServer::start(test_config()).unwrap();
    let addr = handle.local_addr();

    // (a) A postcard client subscribed from the start.
    let mut client_a = connect(addr, "/");
    send_hello(&mut client_a, Encoding::Postcard, None);
    expect_server_info(&recv(&mut client_a, Encoding::Postcard));
    match recv(&mut client_a, Encoding::Postcard) {
        ServerMessage::EventHistorySnapshot {
            history,
            latest_frame,
            ..
        } => {
            assert_eq!(history, WireEventHistory::default());
            assert!(latest_frame.is_none());
        }
        other => panic!("expected empty snapshot, got {other:?}"),
    }

    for frame_number in 0..5 {
        handle.push_frame(frame_with_dodge_refresh(
            frame_number,
            frame_number as i32 + 1,
        ));
    }

    match recv(&mut client_a, Encoding::Postcard) {
        ServerMessage::MatchStart { meta, .. } => assert_eq!(meta.players.len(), 2),
        other => panic!("expected MatchStart, got {other:?}"),
    }
    let mut accumulated = WireEventHistory::default();
    let mut last_payload = None;
    for _ in 0..5 {
        match recv(&mut client_a, Encoding::Postcard) {
            ServerMessage::Frame { payload, .. } => {
                accumulated.append_frame_events(&payload.derived_events);
                last_payload = Some(payload);
            }
            other => panic!("expected Frame, got {other:?}"),
        }
    }
    assert_eq!(accumulated.dodge_refreshed_events.len(), 5);

    // (b) A json client joining mid-stream gets a consistent prologue with
    // contiguous seq and the same accumulated history as the early joiner.
    let mut client_b = connect(addr, "/");
    send_hello(&mut client_b, Encoding::Json, None);
    let info_seq = expect_server_info(&recv(&mut client_b, Encoding::Json));
    let match_start_seq = match recv(&mut client_b, Encoding::Json) {
        ServerMessage::MatchStart {
            seq,
            match_id,
            meta,
        } => {
            assert_eq!(match_id, 1);
            assert_eq!(meta.players.len(), 2);
            seq
        }
        other => panic!("expected MatchStart, got {other:?}"),
    };
    assert_eq!(match_start_seq, info_seq + 1);
    let snapshot_seq = match recv(&mut client_b, Encoding::Json) {
        ServerMessage::EventHistorySnapshot {
            seq,
            match_id,
            history,
            latest_frame,
        } => {
            assert_eq!(match_id, 1);
            assert_eq!(history, accumulated);
            assert_eq!(latest_frame.as_deref(), last_payload.as_deref());
            seq
        }
        other => panic!("expected EventHistorySnapshot, got {other:?}"),
    };
    assert_eq!(snapshot_seq, match_start_seq + 1);

    // The next frame reaches both clients, contiguous for the new joiner.
    handle.push_frame(frame_with_dodge_refresh(5, 6));
    let payload_b = match recv(&mut client_b, Encoding::Json) {
        ServerMessage::Frame {
            seq,
            match_id,
            payload,
        } => {
            assert_eq!(seq, snapshot_seq + 1);
            assert_eq!(match_id, 1);
            payload
        }
        other => panic!("expected Frame, got {other:?}"),
    };
    let payload_a = match recv(&mut client_a, Encoding::Postcard) {
        ServerMessage::Frame { payload, .. } => payload,
        other => panic!("expected Frame, got {other:?}"),
    };
    assert_eq!(payload_a, payload_b);

    handle.shutdown();
}

// (c) `?format=json` subscribes without any Hello.
#[test]
fn query_param_json_subscription_without_hello() {
    let handle = LiveExportServer::start(test_config()).unwrap();
    let mut client = connect(handle.local_addr(), "/?format=json");
    expect_server_info(&recv(&mut client, Encoding::Json));
    match recv(&mut client, Encoding::Json) {
        ServerMessage::EventHistorySnapshot { .. } => {}
        other => panic!("expected EventHistorySnapshot, got {other:?}"),
    }
    assert_eq!(handle.client_count(), 1);
    handle.shutdown();
}

// (d) A protocol_major mismatch is rejected with a descriptive close reason.
#[test]
fn protocol_major_mismatch_is_rejected_with_close_reason() {
    let handle = LiveExportServer::start(test_config()).unwrap();
    let mut client = connect(handle.local_addr(), "/");
    send_hello_versioned(
        &mut client,
        Encoding::Json,
        None,
        PROTOCOL_MAJOR + 1,
        PROTOCOL_MINOR,
    );
    let close = loop {
        match client.read() {
            Ok(Message::Close(frame)) => break frame,
            Ok(_) => continue,
            Err(error) => panic!("expected a close frame, got error {error:?}"),
        }
    };
    let close = close.expect("close frame should carry a reason");
    assert!(
        close.reason.as_str().contains("protocol"),
        "reason should mention the protocol: {:?}",
        close.reason
    );
    handle.shutdown();
}

// A postcard client with a minor-version mismatch is also rejected.
#[test]
fn postcard_minor_mismatch_is_rejected() {
    let handle = LiveExportServer::start(test_config()).unwrap();
    let mut client = connect(handle.local_addr(), "/");
    send_hello_versioned(
        &mut client,
        Encoding::Postcard,
        None,
        PROTOCOL_MAJOR,
        PROTOCOL_MINOR + 1,
    );
    loop {
        match client.read() {
            Ok(Message::Close(_)) => break,
            Ok(_) => continue,
            Err(error) => panic!("expected a close frame, got error {error:?}"),
        }
    }
    handle.shutdown();
}

// (e) shutdown() joins cleanly while clients are connected.
#[test]
fn shutdown_joins_cleanly_with_connected_clients() {
    let handle = LiveExportServer::start(test_config()).unwrap();
    let addr = handle.local_addr();
    let mut client_a = connect(addr, "/");
    send_hello(&mut client_a, Encoding::Postcard, None);
    let mut client_b = connect(addr, "/?format=json");
    expect_server_info(&recv(&mut client_a, Encoding::Postcard));
    expect_server_info(&recv(&mut client_b, Encoding::Json));
    handle.push_frame(test_frame(0));

    let started = Instant::now();
    handle.shutdown();
    assert!(
        started.elapsed() < Duration::from_secs(10),
        "shutdown took {:?}",
        started.elapsed()
    );
    assert_eq!(handle.client_count(), 0);

    // The clients observe the server-initiated close (or a dropped socket).
    loop {
        match client_a.read() {
            Ok(Message::Close(_)) | Err(_) => break,
            Ok(_) => continue,
        }
    }
}

// (f) Ingest overflow drops raw frames but coalesces their explicit events
// into surviving frames, so no hook-driven event is lost.
#[test]
fn ingest_overflow_coalesces_explicit_events() {
    let handle = LiveExportServer::start(LiveExportServerConfig {
        max_ingest_frames: 1,
        // Large enough that the test client itself is never disconnected for
        // queue overflow while we stuff the ingest side.
        max_client_queue: 1_000_000,
        ..test_config()
    })
    .unwrap();
    let mut client = connect(handle.local_addr(), "/");
    send_hello(&mut client, Encoding::Postcard, None);
    expect_server_info(&recv(&mut client, Encoding::Postcard));
    match recv(&mut client, Encoding::Postcard) {
        ServerMessage::EventHistorySnapshot { .. } => {}
        other => panic!("expected EventHistorySnapshot, got {other:?}"),
    }

    // Push bursts until the drop counter moves; every frame carries a unique
    // dodge-refresh event.
    let mut pushed: i32 = 0;
    let mut batches = 0;
    while handle.stats().frames_dropped == 0 {
        batches += 1;
        assert!(
            batches <= 200,
            "server kept up with every burst; cannot exercise overflow"
        );
        for _ in 0..500 {
            pushed += 1;
            handle.push_frame(frame_with_dodge_refresh(pushed as u64, pushed));
        }
    }

    let expected = pushed as usize;
    let mut received = 0usize;
    let deadline = Instant::now() + Duration::from_secs(30);
    while received < expected {
        assert!(
            Instant::now() < deadline,
            "timed out with {received} of {expected} dodge-refresh events"
        );
        if let ServerMessage::Frame { payload, .. } = recv(&mut client, Encoding::Postcard) {
            received += payload.derived_events.dodge_refreshed_events.len();
        }
    }
    assert_eq!(received, expected);
    let stats = handle.stats();
    assert!(stats.frames_dropped > 0);
    assert!(stats.frames_sent < pushed as u64);
    handle.shutdown();
}

// Heartbeats flow when no frames do.
#[test]
fn heartbeat_when_idle() {
    let handle = LiveExportServer::start(LiveExportServerConfig {
        heartbeat_interval: Duration::from_millis(100),
        server_name: "test-server".to_owned(),
        ..LiveExportServerConfig::default()
    })
    .unwrap();
    let mut client = connect(handle.local_addr(), "/?format=json");
    expect_server_info(&recv(&mut client, Encoding::Json));
    match recv(&mut client, Encoding::Json) {
        ServerMessage::EventHistorySnapshot { .. } => {}
        other => panic!("expected EventHistorySnapshot, got {other:?}"),
    }
    match recv(&mut client, Encoding::Json) {
        ServerMessage::Heartbeat { time, .. } => assert!(time > 0.0),
        other => panic!("expected Heartbeat, got {other:?}"),
    }
    handle.shutdown();
}

// max_frame_hz downsamples event-free frames but never event-carrying ones.
#[test]
fn max_frame_hz_downsamples_only_event_free_frames() {
    let handle = LiveExportServer::start(test_config()).unwrap();
    let mut client = connect(handle.local_addr(), "/");
    send_hello(&mut client, Encoding::Json, Some(1.0));
    expect_server_info(&recv(&mut client, Encoding::Json));
    match recv(&mut client, Encoding::Json) {
        ServerMessage::EventHistorySnapshot { .. } => {}
        other => panic!("expected EventHistorySnapshot, got {other:?}"),
    }

    // A burst of event-free frames all lands within the 1s budget: exactly one
    // Frame passes the cap. The event-carrying frame afterwards must be
    // delivered regardless of the cap.
    for frame_number in 0..10 {
        handle.push_frame(test_frame(frame_number));
    }
    handle.push_frame(frame_with_dodge_refresh(10, 1));

    match recv(&mut client, Encoding::Json) {
        ServerMessage::MatchStart { .. } => {}
        other => panic!("expected MatchStart, got {other:?}"),
    }
    match recv(&mut client, Encoding::Json) {
        ServerMessage::Frame { payload, .. } => {
            assert!(!payload.derived_events.has_discrete_events());
        }
        other => panic!("expected the first Frame, got {other:?}"),
    }
    match recv(&mut client, Encoding::Json) {
        ServerMessage::Frame { payload, .. } => {
            assert_eq!(payload.derived_events.dodge_refreshed_events.len(), 1);
        }
        other => panic!("expected the event-carrying Frame, got {other:?}"),
    }
    handle.shutdown();
}

// set_match_context re-broadcasts the roster as a RosterChange carrying the
// context when a match is live, attaches held context to the eventual
// MatchStart, and match_end clears it.
#[test]
fn match_context_flows_through_meta() {
    let context = LiveMatchContext {
        match_guid: Some("A0538C3011F0B32D5C21F3A44E200F5E".to_owned()),
        playlist_id: Some(10),
        map_name: Some("Stadium_P".to_owned()),
    };
    let handle = LiveExportServer::start(test_config()).unwrap();
    let mut client = connect(handle.local_addr(), "/?format=json");
    expect_server_info(&recv(&mut client, Encoding::Json));
    match recv(&mut client, Encoding::Json) {
        ServerMessage::EventHistorySnapshot { .. } => {}
        other => panic!("expected EventHistorySnapshot, got {other:?}"),
    }

    // Context set before any frame is held and attached to the MatchStart.
    handle.set_match_context(context.clone());
    handle.push_frame(test_frame(0));
    match recv(&mut client, Encoding::Json) {
        ServerMessage::MatchStart { meta, .. } => {
            assert_eq!(meta.context, context);
            assert_eq!(meta.players.len(), 2);
        }
        other => panic!("expected MatchStart, got {other:?}"),
    }
    match recv(&mut client, Encoding::Json) {
        ServerMessage::Frame { .. } => {}
        other => panic!("expected Frame, got {other:?}"),
    }

    // A mid-match context change re-broadcasts the roster as a RosterChange.
    let updated = LiveMatchContext {
        playlist_id: Some(11),
        ..context.clone()
    };
    handle.set_match_context(updated.clone());
    match recv(&mut client, Encoding::Json) {
        ServerMessage::RosterChange { meta, .. } => {
            assert_eq!(meta.context, updated);
            assert_eq!(meta.players.len(), 2);
        }
        other => panic!("expected RosterChange, got {other:?}"),
    }

    // match_end clears the context and suspends postgame frames until the host
    // explicitly rearms the next match with a context (which may be empty).
    handle.match_end();
    match recv(&mut client, Encoding::Json) {
        ServerMessage::MatchEnd { .. } => {}
        other => panic!("expected MatchEnd, got {other:?}"),
    }
    handle.set_match_context(LiveMatchContext::default());
    handle.push_frame(test_frame(1));
    match recv(&mut client, Encoding::Json) {
        ServerMessage::MatchStart { meta, .. } => {
            assert_eq!(meta.context, LiveMatchContext::default());
        }
        other => panic!("expected MatchStart, got {other:?}"),
    }
    handle.shutdown();
}

// match_end broadcasts MatchEnd, resets state, and ignores postgame frames
// until a new match context explicitly rearms the stream.
#[test]
fn match_end_resets_and_restarts() {
    let handle = LiveExportServer::start(test_config()).unwrap();
    let mut client = connect(handle.local_addr(), "/?format=json");
    expect_server_info(&recv(&mut client, Encoding::Json));
    match recv(&mut client, Encoding::Json) {
        ServerMessage::EventHistorySnapshot { .. } => {}
        other => panic!("expected EventHistorySnapshot, got {other:?}"),
    }

    handle.push_frame(frame_with_dodge_refresh(0, 1));
    handle.match_end();
    // Rocket League continues exposing the ended ServerWrapper on its podium
    // screen. This frame must not create a phantom MatchStart or contaminate
    // the next match's history.
    handle.push_frame(frame_with_dodge_refresh(1, 1));
    handle.set_match_context(LiveMatchContext {
        match_guid: Some("next-match".to_owned()),
        playlist_id: None,
        map_name: Some("next-map".to_owned()),
    });
    handle.push_frame(frame_with_dodge_refresh(2, 1));

    let mut kinds = Vec::new();
    while kinds.len() < 5 {
        kinds.push(match recv(&mut client, Encoding::Json) {
            ServerMessage::MatchStart { .. } => "match_start",
            ServerMessage::Frame { .. } => "frame",
            ServerMessage::MatchEnd { .. } => "match_end",
            other => panic!("unexpected message {other:?}"),
        });
    }
    assert_eq!(
        kinds,
        ["match_start", "frame", "match_end", "match_start", "frame"]
    );

    // A fresh joiner after the second match frame sees only the new match's history
    // (one dodge refresh, not two).
    let mut late = connect(handle.local_addr(), "/?format=json");
    expect_server_info(&recv(&mut late, Encoding::Json));
    match recv(&mut late, Encoding::Json) {
        ServerMessage::MatchStart { .. } => {}
        other => panic!("expected MatchStart, got {other:?}"),
    }
    match recv(&mut late, Encoding::Json) {
        ServerMessage::EventHistorySnapshot { history, .. } => {
            assert_eq!(history.dodge_refreshed_events.len(), 1);
        }
        other => panic!("expected EventHistorySnapshot, got {other:?}"),
    }
    handle.shutdown();
}

#[test]
fn extreme_max_frame_hz_does_not_kill_the_client_thread() {
    let handle = LiveExportServer::start(test_config()).unwrap();
    let mut client = connect(handle.local_addr(), "/");
    send_hello(&mut client, Encoding::Postcard, Some(1e-20));
    expect_server_info(&recv(&mut client, Encoding::Postcard));
    handle.push_frame(test_frame(0));
    let deadline = Instant::now() + TEST_IO_TIMEOUT;
    while handle.client_count() == 0 && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(10));
    }
    assert_eq!(handle.client_count(), 1);
    handle.shutdown();
}

#[test]
fn pinging_without_hello_is_dropped_at_the_hello_deadline() {
    let handle = LiveExportServer::start(test_config()).unwrap();
    let mut client = connect(handle.local_addr(), "/");
    let started = Instant::now();
    let closed = loop {
        if started.elapsed() > HELLO_TIMEOUT * 3 {
            break false;
        }
        if client.send(Message::Ping(Vec::new().into())).is_err() {
            break true;
        }
        client
            .get_ref()
            .set_read_timeout(Some(Duration::from_millis(500)))
            .unwrap();
        match client.read() {
            Ok(Message::Close(_)) => break true,
            Err(tungstenite::Error::Io(error)) if is_timeout_io_error(&error) => {}
            Err(_) => break true,
            Ok(_) => {}
        }
    };
    assert!(closed, "server kept a Hello-less client open");
    assert!(started.elapsed() < HELLO_TIMEOUT * 2);
    handle.shutdown();
}

#[test]
fn shutdown_closes_clients_stuck_mid_handshake() {
    use std::io::Write as _;

    let handle = LiveExportServer::start(test_config()).unwrap();
    let mut stream = TcpStream::connect(handle.local_addr()).unwrap();
    stream.write_all(b"GET / HTTP/1.1\r\n").unwrap();
    let dripper = std::thread::spawn(move || {
        // One header byte per second keeps every individual read under the
        // socket timeout without ever completing the upgrade request.
        for _ in 0..15 {
            std::thread::sleep(Duration::from_secs(1));
            if stream.write_all(b"X").is_err() {
                break;
            }
        }
    });
    std::thread::sleep(Duration::from_millis(200));

    let started = Instant::now();
    handle.shutdown();
    assert!(
        started.elapsed() < Duration::from_secs(3),
        "shutdown took {:?}",
        started.elapsed()
    );
    dripper.join().unwrap();
}

#[test]
fn dripped_handshake_is_closed_at_the_hello_deadline() {
    use std::io::{Read as _, Write as _};

    let handle = LiveExportServer::start(test_config()).unwrap();
    let mut stream = TcpStream::connect(handle.local_addr()).unwrap();
    stream.write_all(b"GET / HTTP/1.1\r\n").unwrap();
    let mut reader = stream.try_clone().unwrap();
    let started = Instant::now();
    let dripper = std::thread::spawn(move || {
        for _ in 0..30 {
            std::thread::sleep(Duration::from_millis(500));
            if stream.write_all(b"X").is_err() {
                break;
            }
        }
    });

    reader.set_read_timeout(Some(HELLO_TIMEOUT * 3)).unwrap();
    let mut buffer = [0_u8; 64];
    let closed = matches!(reader.read(&mut buffer), Ok(0) | Err(_));
    assert!(closed, "server kept a dripping handshake open");
    assert!(
        started.elapsed() < HELLO_TIMEOUT + Duration::from_secs(2),
        "closed after {:?}",
        started.elapsed()
    );
    dripper.join().unwrap();
    handle.shutdown();
}

#[test]
fn server_instances_emit_distinct_session_ids_and_incrementing_match_ids() {
    let server_a = LiveExportServer::start(test_config()).unwrap();
    let server_b = LiveExportServer::start(test_config()).unwrap();
    assert_ne!(server_a.session_id(), 0);
    assert_ne!(server_b.session_id(), 0);
    assert_ne!(server_a.session_id(), server_b.session_id());

    let mut client = connect(server_a.local_addr(), "/?format=json");
    match recv(&mut client, Encoding::Json) {
        ServerMessage::ServerInfo {
            server_session_id,
            match_id,
            frame_rate_capped,
            ..
        } => {
            assert_eq!(server_session_id, server_a.session_id());
            assert_eq!(match_id, 0);
            assert!(!frame_rate_capped);
        }
        other => panic!("expected ServerInfo, got {other:?}"),
    }
    match recv(&mut client, Encoding::Json) {
        ServerMessage::EventHistorySnapshot { match_id, .. } => assert_eq!(match_id, 0),
        other => panic!("expected EventHistorySnapshot, got {other:?}"),
    }

    server_a.push_frame(test_frame(0));
    server_a.match_end();
    // New match starts at frame_number 0 without needing set_match_context().
    server_a.push_frame(test_frame(0));
    server_a.match_end();

    match recv(&mut client, Encoding::Json) {
        ServerMessage::MatchStart { match_id, .. } => assert_eq!(match_id, 1),
        other => panic!("expected MatchStart 1, got {other:?}"),
    }
    match recv(&mut client, Encoding::Json) {
        ServerMessage::Frame { match_id, .. } => assert_eq!(match_id, 1),
        other => panic!("expected Frame 1, got {other:?}"),
    }
    match recv(&mut client, Encoding::Json) {
        ServerMessage::MatchEnd { match_id, .. } => assert_eq!(match_id, 1),
        other => panic!("expected MatchEnd 1, got {other:?}"),
    }
    match recv(&mut client, Encoding::Json) {
        ServerMessage::MatchStart { match_id, .. } => assert_eq!(match_id, 2),
        other => panic!("expected MatchStart 2, got {other:?}"),
    }
    match recv(&mut client, Encoding::Json) {
        ServerMessage::Frame { match_id, .. } => assert_eq!(match_id, 2),
        other => panic!("expected Frame 2, got {other:?}"),
    }
    match recv(&mut client, Encoding::Json) {
        ServerMessage::MatchEnd { match_id, .. } => assert_eq!(match_id, 2),
        other => panic!("expected MatchEnd 2, got {other:?}"),
    }

    server_a.shutdown();
    server_b.shutdown();
}

#[test]
fn match_end_suspension_drops_stale_ticks_but_resumes_for_new_match_without_context() {
    let handle = LiveExportServer::start(test_config()).unwrap();
    let mut client = connect(handle.local_addr(), "/?format=json");
    expect_server_info(&recv(&mut client, Encoding::Json));
    match recv(&mut client, Encoding::Json) {
        ServerMessage::EventHistorySnapshot { .. } => {}
        other => panic!("expected EventHistorySnapshot, got {other:?}"),
    }

    // Match 1 runs through frame 10 and ends.
    handle.push_frame(test_frame(10));
    handle.match_end();
    // Stale podium ticks keep advancing frame_number/time with the same roster:
    // they must be dropped.
    handle.push_frame(test_frame(11));
    handle.push_frame(test_frame(12));
    // A new match starts without calling set_match_context(), resetting frame_number to 0.
    handle.push_frame(test_frame(0));
    handle.match_end();
    // Explicit resume_frames() also clears suspension even when frame_number keeps rising.
    handle.push_frame(test_frame(1)); // stale post-end tick -> dropped
    handle.resume_frames();
    handle.push_frame(test_frame(2)); // explicitly resumed -> Match 3

    match recv(&mut client, Encoding::Json) {
        ServerMessage::MatchStart { match_id, .. } => assert_eq!(match_id, 1),
        other => panic!("expected MatchStart 1, got {other:?}"),
    }
    match recv(&mut client, Encoding::Json) {
        ServerMessage::Frame {
            match_id, payload, ..
        } => {
            assert_eq!(match_id, 1);
            assert_eq!(payload.frame.frame_number, 10);
        }
        other => panic!("expected Frame 10, got {other:?}"),
    }
    match recv(&mut client, Encoding::Json) {
        ServerMessage::MatchEnd { match_id, .. } => assert_eq!(match_id, 1),
        other => panic!("expected MatchEnd 1, got {other:?}"),
    }
    match recv(&mut client, Encoding::Json) {
        ServerMessage::MatchStart { match_id, .. } => assert_eq!(match_id, 2),
        other => panic!("expected MatchStart 2, got {other:?}"),
    }
    match recv(&mut client, Encoding::Json) {
        ServerMessage::Frame {
            match_id, payload, ..
        } => {
            assert_eq!(match_id, 2);
            assert_eq!(payload.frame.frame_number, 0);
        }
        other => panic!("expected Frame 0 for Match 2, got {other:?}"),
    }
    match recv(&mut client, Encoding::Json) {
        ServerMessage::MatchEnd { match_id, .. } => assert_eq!(match_id, 2),
        other => panic!("expected MatchEnd 2, got {other:?}"),
    }
    match recv(&mut client, Encoding::Json) {
        ServerMessage::MatchStart { match_id, .. } => assert_eq!(match_id, 3),
        other => panic!("expected MatchStart 3, got {other:?}"),
    }
    match recv(&mut client, Encoding::Json) {
        ServerMessage::Frame {
            match_id, payload, ..
        } => {
            assert_eq!(match_id, 3);
            assert_eq!(payload.frame.frame_number, 2);
        }
        other => panic!("expected Frame 2 for Match 3, got {other:?}"),
    }

    handle.shutdown();
}

#[test]
fn playerless_frames_outside_active_match_are_not_broadcast() {
    let handle = LiveExportServer::start(test_config()).unwrap();
    let mut client = connect(handle.local_addr(), "/?format=json");
    expect_server_info(&recv(&mut client, Encoding::Json));
    match recv(&mut client, Encoding::Json) {
        ServerMessage::EventHistorySnapshot { .. } => {}
        other => panic!("expected EventHistorySnapshot, got {other:?}"),
    }

    let mut playerless = test_frame(0);
    playerless.players.clear();
    handle.push_frame(playerless);
    // Followed by a real frame with players.
    handle.push_frame(test_frame(1));

    // The first message after the prologue must be MatchStart (not a matchless Frame).
    match recv(&mut client, Encoding::Json) {
        ServerMessage::MatchStart { match_id, .. } => assert_eq!(match_id, 1),
        other => panic!("expected MatchStart, got {other:?}"),
    }
    match recv(&mut client, Encoding::Json) {
        ServerMessage::Frame {
            match_id, payload, ..
        } => {
            assert_eq!(match_id, 1);
            assert_eq!(payload.frame.frame_number, 1);
        }
        other => panic!("expected Frame 1, got {other:?}"),
    }
    assert_eq!(handle.stats().frames_sent, 1);

    handle.shutdown();
}

#[test]
fn drop_oldest_frame_reports_false_when_only_control_items_are_queued() {
    let mut ingest = IngestQueue::default();
    ingest
        .items
        .push_back(IngestItem::MatchContext(LiveMatchContext::default()));
    ingest.items.push_back(IngestItem::MatchEnd);
    let mut incoming = test_frame(0);
    assert!(!drop_oldest_frame(&mut ingest, &mut incoming));
    assert_eq!(ingest.items.len(), 2);

    ingest
        .items
        .push_back(IngestItem::Frame(Box::new(test_frame(1))));
    assert!(drop_oldest_frame(&mut ingest, &mut incoming));
    assert_eq!(ingest.items.len(), 2);
}

#[test]
fn tiny_max_client_queue_is_clamped_so_midmatch_prologue_succeeds() {
    let handle = LiveExportServer::start(LiveExportServerConfig {
        max_client_queue: 1,
        ..test_config()
    })
    .unwrap();
    handle.push_frame(test_frame(0));
    let deadline = Instant::now() + TEST_IO_TIMEOUT;
    while handle.stats().frames_sent == 0 && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(10));
    }

    let mut client = connect(handle.local_addr(), "/?format=json");
    expect_server_info(&recv(&mut client, Encoding::Json));
    match recv(&mut client, Encoding::Json) {
        ServerMessage::MatchStart { match_id, .. } => assert_eq!(match_id, 1),
        other => panic!("expected MatchStart, got {other:?}"),
    }
    match recv(&mut client, Encoding::Json) {
        ServerMessage::EventHistorySnapshot {
            match_id,
            latest_frame,
            ..
        } => {
            assert_eq!(match_id, 1);
            assert!(latest_frame.is_some());
        }
        other => panic!("expected EventHistorySnapshot, got {other:?}"),
    }
    handle.shutdown();
}

#[test]
fn max_clients_cap_rejects_excess_connections() {
    let handle = LiveExportServer::start_with_max_clients(test_config(), 1).unwrap();
    let mut first = connect(handle.local_addr(), "/?format=json");
    expect_server_info(&recv(&mut first, Encoding::Json));
    match recv(&mut first, Encoding::Json) {
        ServerMessage::EventHistorySnapshot { .. } => {}
        other => panic!("expected EventHistorySnapshot, got {other:?}"),
    }
    assert_eq!(handle.client_count(), 1);

    // Second connection exceeds max_clients=1 and is closed immediately.
    let stream = TcpStream::connect(handle.local_addr()).unwrap();
    stream
        .set_read_timeout(Some(Duration::from_secs(2)))
        .unwrap();
    stream
        .set_write_timeout(Some(Duration::from_secs(2)))
        .unwrap();
    let second = tungstenite::client::client(
        format!("ws://{}/?format=json", handle.local_addr()).as_str(),
        stream,
    );
    assert!(
        second.is_err(),
        "connection beyond max_clients cap should be rejected"
    );

    // Dropping the first client frees the slot for a new subscriber (retry briefly
    // in case the connection thread is still releasing its cap slot after drain).
    let _ = first.close(None);
    drop(first);
    let deadline = Instant::now() + TEST_IO_TIMEOUT;
    let mut replacement = loop {
        if handle.client_count() == 0 {
            let stream = TcpStream::connect(handle.local_addr()).unwrap();
            stream.set_read_timeout(Some(TEST_IO_TIMEOUT)).unwrap();
            stream.set_write_timeout(Some(TEST_IO_TIMEOUT)).unwrap();
            if let Ok((ws, _)) = tungstenite::client::client(
                format!("ws://{}/?format=json", handle.local_addr()).as_str(),
                stream,
            ) {
                break ws;
            }
        }
        assert!(
            Instant::now() < deadline,
            "timed out waiting for replacement client slot"
        );
        std::thread::sleep(Duration::from_millis(10));
    };
    expect_server_info(&recv(&mut replacement, Encoding::Json));
    handle.shutdown();
}

#[test]
fn post_match_suspension_ignores_podium_roster_change_and_resumes_on_countdown_reset() {
    let handle = LiveExportServer::start(test_config()).unwrap();
    let mut client = connect(handle.local_addr(), "/?format=json");
    expect_server_info(&recv(&mut client, Encoding::Json));
    match recv(&mut client, Encoding::Json) {
        ServerMessage::EventHistorySnapshot { .. } => {}
        other => panic!("expected EventHistorySnapshot, got {other:?}"),
    }

    // Match 1 with two players and live_play: None (as in-repo BakkesMod plugins send).
    let mut m1 = test_frame(10);
    m1.live_play = None;
    m1.players.push(LivePlayerFrame {
        player_index: 1,
        name: Some("Bob".to_owned()),
        is_team_0: false,
        ..LivePlayerFrame::default()
    });
    handle.push_frame(m1);
    handle.match_end();

    // Podium tick where one player leaves: roster changes, live_play is None,
    // frame/time keep advancing -> must stay suspended (no phantom Match 2).
    let mut podium_leave = test_frame(11);
    podium_leave.live_play = None;
    handle.push_frame(podium_leave);

    // Next match begins at frame 0 during opening kickoff countdown with live_play: Some(false):
    // must resume immediately without dropping countdown frames.
    let mut countdown = test_frame(0);
    countdown.live_play = Some(false);
    countdown.kickoff_countdown_time = Some(3);
    countdown.ball_has_been_hit = Some(false);
    handle.push_frame(countdown);

    match recv(&mut client, Encoding::Json) {
        ServerMessage::MatchStart { match_id, .. } => assert_eq!(match_id, 1),
        other => panic!("expected MatchStart 1, got {other:?}"),
    }
    match recv(&mut client, Encoding::Json) {
        ServerMessage::Frame {
            match_id, payload, ..
        } => {
            assert_eq!(match_id, 1);
            assert_eq!(payload.frame.frame_number, 10);
        }
        other => panic!("expected Frame 10, got {other:?}"),
    }
    match recv(&mut client, Encoding::Json) {
        ServerMessage::MatchEnd { match_id, .. } => assert_eq!(match_id, 1),
        other => panic!("expected MatchEnd 1, got {other:?}"),
    }
    match recv(&mut client, Encoding::Json) {
        ServerMessage::MatchStart { match_id, .. } => assert_eq!(match_id, 2),
        other => panic!("expected MatchStart 2, got {other:?}"),
    }
    match recv(&mut client, Encoding::Json) {
        ServerMessage::Frame {
            match_id, payload, ..
        } => {
            assert_eq!(match_id, 2);
            assert_eq!(payload.frame.frame_number, 0);
        }
        other => panic!("expected countdown Frame 0 of match 2, got {other:?}"),
    }
    handle.shutdown();
}

#[test]
fn skipped_playerless_frames_do_not_starve_heartbeats() {
    let mut config = test_config();
    config.heartbeat_interval = Duration::from_millis(50);
    let handle = LiveExportServer::start(config).unwrap();
    let mut client = connect(handle.local_addr(), "/?format=json");
    expect_server_info(&recv(&mut client, Encoding::Json));
    match recv(&mut client, Encoding::Json) {
        ServerMessage::EventHistorySnapshot { .. } => {}
        other => panic!("expected EventHistorySnapshot, got {other:?}"),
    }

    // Continuously push playerless frames faster than heartbeat_interval.
    let stop = std::sync::atomic::AtomicBool::new(false);
    let msg = std::thread::scope(|scope| {
        let pusher = scope.spawn(|| {
            let mut n = 0u64;
            while !stop.load(std::sync::atomic::Ordering::Relaxed) {
                let mut empty = test_frame(n);
                empty.players.clear();
                handle.push_frame(empty);
                n += 1;
                std::thread::sleep(Duration::from_millis(10));
            }
        });
        let msg = recv(&mut client, Encoding::Json);
        stop.store(true, std::sync::atomic::Ordering::Relaxed);
        pusher.join().unwrap();
        msg
    });
    assert!(
        matches!(msg, ServerMessage::Heartbeat { .. }),
        "expected Heartbeat while playerless frames are skipped, got {msg:?}"
    );
    handle.shutdown();
}
