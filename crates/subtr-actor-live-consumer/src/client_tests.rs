use std::net::TcpListener;

use tungstenite::protocol::CloseFrame;

use super::*;
use subtr_actor_live::{LiveExportServer, LiveExportServerConfig};

#[test]
fn parses_bare_host_and_port() {
    let parts = parse_ws_url("ws://127.0.0.1:9000").unwrap();
    assert_eq!(parts.host, "127.0.0.1");
    assert_eq!(parts.port, 9000);
    assert_eq!(parts.path, "/");
}

#[test]
fn parses_path_and_query() {
    let parts = parse_ws_url("ws://localhost:8080/?format=json").unwrap();
    assert_eq!(parts.host, "localhost");
    assert_eq!(parts.port, 8080);
    assert_eq!(parts.path, "/?format=json");
}

#[test]
fn parses_bracketed_ipv6_host_literals() {
    let parts = parse_ws_url("ws://[::1]:49109").unwrap();
    assert_eq!(parts.host, "::1");
    assert_eq!(parts.port, 49109);
    assert_eq!(parts.path, "/");

    let with_path = parse_ws_url("ws://[::1]:49109/stream?x=1").unwrap();
    assert_eq!(with_path.host, "::1");
    assert_eq!(with_path.port, 49109);
    assert_eq!(with_path.path, "/stream?x=1");
}

#[test]
fn rejects_missing_scheme_port_or_host() {
    for url in [
        "http://127.0.0.1:9000",
        "ws://127.0.0.1",
        "ws://:9000",
        "ws://127.0.0.1:notaport",
        "wss://127.0.0.1:9000",
        "ws://::1:9000",
        "ws://[::1]",
        "ws://[]:9000",
        "ws://[::1:9000",
    ] {
        assert!(
            matches!(parse_ws_url(url), Err(ClientError::InvalidUrl(_))),
            "expected InvalidUrl for {url}"
        );
    }
}

#[test]
fn connects_over_bracketed_ipv6_loopback_when_supported() {
    let Ok(handle) = LiveExportServer::start(LiveExportServerConfig {
        bind_addr: "::1".to_owned(),
        heartbeat_interval: Duration::from_secs(120),
        server_name: "ipv6-test".to_owned(),
        ..LiveExportServerConfig::default()
    }) else {
        // Skip cleanly on environments without IPv6 loopback enabled.
        return;
    };
    let url = format!("ws://[::1]:{}", handle.local_addr().port());
    let mut client = LiveClient::connect(&url, Encoding::Postcard, None)
        .expect("client should connect to bracketed IPv6 literal");
    assert_eq!(client.server_name(), "ipv6-test");
    assert_eq!(client.server_session_id(), handle.session_id());
    assert!(matches!(
        client.next_message().unwrap(),
        Some(ServerMessage::ServerInfo { .. })
    ));
    handle.shutdown();
}

#[test]
fn clean_post_handshake_close_with_reason_returns_ok_none() {
    let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
    let addr = listener.local_addr().unwrap();
    let server = std::thread::spawn(move || {
        let (stream, _) = listener.accept().unwrap();
        let mut ws = tungstenite::accept(stream).unwrap();
        let _hello = ws.read().unwrap();
        let info = ServerMessage::ServerInfo {
            protocol_major: PROTOCOL_MAJOR,
            protocol_minor: PROTOCOL_MINOR,
            server: "close-test".to_owned(),
            server_session_id: 99,
            match_id: 0,
            frame_rate_capped: false,
            seq: 1,
        };
        let text = String::from_utf8(info.encode(Encoding::Json).unwrap()).unwrap();
        ws.send(Message::text(text)).unwrap();
        ws.close(Some(CloseFrame {
            code: CloseCode::Normal,
            reason: "server shutting down".into(),
        }))
        .unwrap();
        let _ = ws.read();
    });

    let mut client = LiveClient::connect(&format!("ws://{addr}"), Encoding::Json, None).unwrap();
    assert!(matches!(
        client.next_message().unwrap(),
        Some(ServerMessage::ServerInfo { .. })
    ));
    assert_eq!(
        client
            .next_message()
            .expect("normal close with reason should not be an error"),
        None
    );
    drop(client);
    server.join().unwrap();
}

#[test]
fn error_code_post_handshake_close_returns_rejected() {
    let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
    let addr = listener.local_addr().unwrap();
    let server = std::thread::spawn(move || {
        let (stream, _) = listener.accept().unwrap();
        let mut ws = tungstenite::accept(stream).unwrap();
        let _hello = ws.read().unwrap();
        let info = ServerMessage::ServerInfo {
            protocol_major: PROTOCOL_MAJOR,
            protocol_minor: PROTOCOL_MINOR,
            server: "close-err-test".to_owned(),
            server_session_id: 100,
            match_id: 0,
            frame_rate_capped: false,
            seq: 1,
        };
        let text = String::from_utf8(info.encode(Encoding::Json).unwrap()).unwrap();
        ws.send(Message::text(text)).unwrap();
        ws.close(Some(CloseFrame {
            code: CloseCode::Protocol,
            reason: "protocol violation".into(),
        }))
        .unwrap();
        let _ = ws.read();
    });

    let mut client = LiveClient::connect(&format!("ws://{addr}"), Encoding::Json, None).unwrap();
    assert!(matches!(
        client.next_message().unwrap(),
        Some(ServerMessage::ServerInfo { .. })
    ));
    match client.next_message() {
        Err(ClientError::Rejected(reason)) => assert!(reason.contains("protocol violation")),
        other => panic!("expected Rejected error, got {other:?}"),
    }
    drop(client);
    server.join().unwrap();
}

#[test]
fn pre_handshake_close_returns_rejected() {
    let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
    let addr = listener.local_addr().unwrap();
    let server = std::thread::spawn(move || {
        let (stream, _) = listener.accept().unwrap();
        let mut ws = tungstenite::accept(stream).unwrap();
        let _hello = ws.read().unwrap();
        ws.close(Some(CloseFrame {
            code: CloseCode::Normal,
            reason: "rejected before info".into(),
        }))
        .unwrap();
        let _ = ws.read();
    });

    match LiveClient::connect(&format!("ws://{addr}"), Encoding::Json, None) {
        Err(ClientError::Rejected(reason)) => assert!(reason.contains("rejected before info")),
        Ok(_) => panic!("expected Rejected error, got Ok"),
        Err(other) => panic!("expected Rejected error, got {other:?}"),
    }
    server.join().unwrap();
}
