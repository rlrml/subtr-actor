use super::*;
use subtr_actor_live::{
    FramePayload, LiveFrame, LivePlayerFrame, LiveRosterPlayer, WireDodgeRefreshedEvent,
    WireEventHistory, WireFrameEventsState,
};

fn dodge_event(frame: usize) -> WireDodgeRefreshedEvent {
    WireDodgeRefreshedEvent {
        time: frame as f32 / 30.0,
        frame,
        player: boxcars::RemoteId::SplitScreen(0),
        player_position: None,
        is_team_0: true,
        counter_value: frame as i32,
    }
}

fn frame_message(
    seq: u64,
    match_id: u64,
    frame_number: u64,
    events: WireFrameEventsState,
) -> ServerMessage {
    ServerMessage::Frame {
        seq,
        match_id,
        payload: Box::new(FramePayload {
            frame: LiveFrame {
                frame_number,
                time: frame_number as f32 / 30.0,
                dt: 1.0 / 30.0,
                players: vec![LivePlayerFrame {
                    player_index: 0,
                    name: Some("Player 0".to_owned()),
                    is_team_0: true,
                    ..LivePlayerFrame::default()
                }],
                ..LiveFrame::default()
            },
            derived_events: events,
            live_play: LivePlayState::default(),
        }),
    }
}

fn events_with_dodge(frame: usize) -> WireFrameEventsState {
    WireFrameEventsState {
        dodge_refreshed_events: vec![dodge_event(frame)],
        ..WireFrameEventsState::default()
    }
}

fn test_meta() -> LiveMatchMeta {
    test_meta_named("Player 0")
}

fn test_meta_named(name: &str) -> LiveMatchMeta {
    LiveMatchMeta {
        players: vec![LiveRosterPlayer {
            player_id: boxcars::RemoteId::SplitScreen(0),
            name: Some(name.to_owned()),
            is_team_0: true,
            car_body_id: None,
        }],
        ..LiveMatchMeta::default()
    }
}

fn server_info(seq: u64, server_session_id: u64, match_id: u64) -> ServerMessage {
    ServerMessage::ServerInfo {
        protocol_major: subtr_actor_live::PROTOCOL_MAJOR,
        protocol_minor: subtr_actor_live::PROTOCOL_MINOR,
        server: "test".to_owned(),
        server_session_id,
        match_id,
        frame_rate_capped: false,
        seq,
    }
}

#[test]
fn frames_append_to_history_and_empty_snapshot_clears_stale_latest_frame() {
    let mut store = LiveStateStore::new();
    assert_eq!(
        store.apply(frame_message(1, 1, 0, events_with_dodge(0))),
        Applied::Frame
    );
    assert_eq!(
        store.apply(frame_message(2, 1, 1, events_with_dodge(1))),
        Applied::Frame
    );
    assert_eq!(store.history().dodge_refreshed_events.len(), 2);
    assert_eq!(store.latest().unwrap().frame.frame_number, 1);

    // An EventHistorySnapshot replaces history wholesale AND clears `latest`
    // when `latest_frame` is None so a stale frame from an earlier match or
    // idle state can never survive into the new snapshot state.
    let mut snapshot_history = WireEventHistory::default();
    snapshot_history.dodge_refreshed_events.push(dodge_event(7));
    let applied = store.apply(ServerMessage::EventHistorySnapshot {
        seq: 3,
        match_id: 0,
        history: snapshot_history,
        latest_frame: None,
    });
    assert_eq!(applied, Applied::Snapshot);
    assert_eq!(store.history().dodge_refreshed_events.len(), 1);
    assert_eq!(store.history().dodge_refreshed_events[0].frame, 7);
    assert!(
        store.latest().is_none(),
        "empty snapshot must clear stale latest_frame rather than retaining an old frame"
    );
}

#[test]
fn view_requires_a_frame_and_exposes_history() {
    let mut store = LiveStateStore::new();
    assert!(store.view().is_none());
    store.apply(ServerMessage::MatchStart {
        seq: 1,
        match_id: 1,
        meta: test_meta(),
    });
    assert!(store.view().is_none());
    store.apply(frame_message(2, 1, 0, events_with_dodge(0)));
    let view = store.view().expect("frame applied");
    use subtr_actor::ProcessorView;
    assert_eq!(view.player_count(), 1);
    assert_eq!(view.dodge_refreshed_events().len(), 1);
    assert!(view.get_replay_meta().is_ok());
}

#[test]
fn match_end_clears_active_state_preserves_player_name_and_seq_tracking() {
    let mut store = LiveStateStore::new();
    let player_id = boxcars::RemoteId::SplitScreen(0);
    store.apply(ServerMessage::MatchStart {
        seq: 5,
        match_id: 1,
        meta: test_meta_named("Alice"),
    });
    store.apply(frame_message(6, 1, 0, events_with_dodge(0)));
    assert_eq!(
        store.apply(ServerMessage::MatchEnd {
            seq: 7,
            match_id: 1,
        }),
        Applied::MatchEnd {
            ended_match_id: Some(1)
        }
    );
    assert!(store.meta().is_none());
    assert!(store.latest().is_none());
    assert!(store.history().dodge_refreshed_events.is_empty());
    // Player names from the ending match remain resolvable for finalized events
    // until a new match starts.
    assert_eq!(store.player_name(&player_id), Some("Alice"));

    // Seq tracking survives the match reset: a later, higher seq is normal.
    assert_eq!(
        store.apply(ServerMessage::Heartbeat { seq: 8, time: 1.0 }),
        Applied::Heartbeat
    );

    // Starting match 2 replaces the roster and stops falling back to match 1.
    store.apply(ServerMessage::MatchStart {
        seq: 9,
        match_id: 2,
        meta: test_meta_named("Bob"),
    });
    assert_eq!(store.player_name(&player_id), Some("Bob"));
    assert!(store.previous_meta().is_none());
}

#[test]
fn seq_decrease_reports_server_restart_and_resets() {
    let mut store = LiveStateStore::new();
    store.apply(ServerMessage::MatchStart {
        seq: 100,
        match_id: 1,
        meta: test_meta(),
    });
    store.apply(frame_message(101, 1, 0, events_with_dodge(0)));
    assert!(store.meta().is_some());

    // A fresh server restarts its seq counter near zero; the store resets
    // and still applies the message (here: the reconnect prologue's info).
    let applied = store.apply(ServerMessage::ServerInfo {
        protocol_major: 1,
        protocol_minor: 1,
        server: "restarted".to_owned(),
        server_session_id: 2,
        match_id: 0,
        frame_rate_capped: false,
        seq: 1,
    });
    assert_eq!(applied, Applied::ServerRestart);
    assert!(store.meta().is_none());
    assert!(store.latest().is_none());

    // Subsequent messages resume normal application.
    assert_eq!(
        store.apply(ServerMessage::MatchStart {
            seq: 2,
            match_id: 1,
            meta: test_meta(),
        }),
        Applied::MatchStart
    );
    assert!(store.meta().is_some());
}

#[test]
fn session_id_change_reports_server_restart_even_with_larger_seq() {
    let mut store = LiveStateStore::new();
    assert_eq!(store.apply(server_info(1, 100, 0)), Applied::Info);
    assert_eq!(
        store.apply(ServerMessage::MatchStart {
            seq: 2,
            match_id: 1,
            meta: test_meta_named("Alice"),
        }),
        Applied::MatchStart
    );
    assert_eq!(
        store.apply(frame_message(3, 1, 0, events_with_dodge(0))),
        Applied::Frame
    );

    // Server restarted with a new session id and already reached a higher seq.
    assert_eq!(
        store.apply(server_info(500, 200, 1)),
        Applied::ServerRestart
    );
    assert_eq!(store.server_session_id(), Some(200));
    assert!(store.meta().is_none());
    assert!(store.latest().is_none());
    assert_eq!(
        store.player_name(&boxcars::RemoteId::SplitScreen(0)),
        Some("Alice")
    );
}

#[test]
fn same_match_reconnect_preserves_state_and_missed_match_end_clears_it() {
    let mut store = LiveStateStore::new();
    assert_eq!(store.apply(server_info(1, 100, 0)), Applied::Info);
    assert_eq!(
        store.apply(ServerMessage::MatchStart {
            seq: 2,
            match_id: 1,
            meta: test_meta_named("Alice"),
        }),
        Applied::MatchStart
    );
    assert_eq!(
        store.apply(frame_message(3, 1, 0, events_with_dodge(0))),
        Applied::Frame
    );

    // Reconnect within the same session and match preserves active state.
    assert_eq!(
        store.apply(server_info(10, 100, 1)),
        Applied::SameMatchReconnect
    );
    assert_eq!(store.match_id(), Some(1));
    assert!(store.meta().is_some());
    assert_eq!(
        store.apply(ServerMessage::MatchStart {
            seq: 11,
            match_id: 1,
            meta: test_meta_named("Alice"),
        }),
        Applied::MatchSync
    );

    // Reconnect on the same session when match 2 is now live reports MissedMatchEnd.
    assert_eq!(
        store.apply(server_info(50, 100, 2)),
        Applied::MissedMatchEnd {
            ended_match_id: Some(1)
        }
    );
    assert!(store.meta().is_none());
    assert!(store.latest().is_none());
    assert_eq!(
        store.player_name(&boxcars::RemoteId::SplitScreen(0)),
        Some("Alice")
    );
}
