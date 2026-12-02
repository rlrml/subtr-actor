//! End-to-end loopback test: a real `LiveExportServer` fed a scripted
//! synthetic match, consumed by two independent client/store/driver stacks —
//! one postcard client connected from the start, one JSON client joining
//! mid-stream via the snapshot prologue.

use std::collections::{HashMap, HashSet};
use std::time::Duration;

use boxcars::{Quaternion, RemoteId, RigidBody, Vector3f};

use subtr_actor::{Event, EventLifecycle, EventTiming, EventTransaction};
use subtr_actor_live::{
    Encoding, LiveDodgeRefreshedEvent, LiveEventTiming, LiveExportServer, LiveExportServerConfig,
    LiveFrame, LiveGoalEvent, LivePlayerFrame, LiveTouchEvent, ServerMessage, WireEventHistory,
};
use subtr_actor_live_consumer::{
    AnalysisCoverage, DriverOutput, LiveClient, LiveGraphDriver, LiveStateStore,
};

const FPS: f32 = 30.0;

fn vec3(x: f32, y: f32, z: f32) -> Vector3f {
    Vector3f { x, y, z }
}

fn rigid_body(location: Vector3f, linear_velocity: Vector3f) -> RigidBody {
    RigidBody {
        sleeping: false,
        location,
        rotation: Quaternion {
            x: 0.0,
            y: 0.0,
            z: 0.0,
            w: 1.0,
        },
        linear_velocity: Some(linear_velocity),
        angular_velocity: Some(vec3(0.0, 0.0, 0.0)),
    }
}

fn player(index: u32, is_team_0: bool, location: Vector3f) -> LivePlayerFrame {
    LivePlayerFrame {
        player_index: index,
        name: Some(format!("Player {index}")),
        is_team_0,
        rigid_body: Some(rigid_body(location, vec3(0.0, 100.0, 0.0))),
        boost_amount: 85.0,
        last_boost_amount: 85.0,
        ..LivePlayerFrame::default()
    }
}

/// Base frame: two players slowly advancing, ball far from both so no
/// geometric touches are synthesized unless the script adds explicit events.
fn frame(frame_number: u64) -> LiveFrame {
    let progress = frame_number as f32 * 10.0;
    LiveFrame {
        frame_number,
        time: frame_number as f32 / FPS,
        dt: 1.0 / FPS,
        seconds_remaining: Some(300),
        ball_has_been_hit: Some(frame_number > 0),
        live_play: Some(true),
        team_zero_score: Some(0),
        team_one_score: Some(0),
        ball: Some(rigid_body(vec3(0.0, 4000.0, 92.75), vec3(0.0, 0.0, 0.0))),
        players: vec![
            player(0, true, vec3(-1000.0, -4000.0 + progress, 17.0)),
            player(1, false, vec3(1000.0, 4000.0 - progress, 17.0)),
        ],
        ..LiveFrame::default()
    }
}

const TOUCH_FRAME: u64 = 45;
const GOAL_FRAME: u64 = 75;
/// Long enough past the discrete events that the driver's ~1s event
/// projections publish them well before `MatchEnd`.
const LAST_FRAME: u64 = 149;
/// The late joiner connects after this frame has been observed.
const JOIN_FRAME: u64 = 29;

/// The scripted second half of the match, containing every discrete event:
/// a dodge-refresh + touch, then a goal. All of it happens after
/// `JOIN_FRAME`, so both consumers' graphs see identical discrete inputs.
fn scripted_frame(frame_number: u64) -> LiveFrame {
    let mut frame = frame(frame_number);
    if frame_number >= GOAL_FRAME {
        frame.team_zero_score = Some(1);
    }
    if frame_number == TOUCH_FRAME {
        frame.events.touches.push(LiveTouchEvent {
            timing: LiveEventTiming::default(),
            player: Some(RemoteId::SplitScreen(0)),
            is_team_0: true,
            closest_approach_distance: Some(60.0),
        });
        frame.events.dodge_refreshes.push(LiveDodgeRefreshedEvent {
            timing: LiveEventTiming::default(),
            player: RemoteId::SplitScreen(0),
            is_team_0: true,
            counter_value: 1,
        });
    }
    if frame_number == GOAL_FRAME {
        frame.events.goals.push(LiveGoalEvent {
            timing: LiveEventTiming::default(),
            scoring_team_is_team_0: true,
            player: Some(RemoteId::SplitScreen(0)),
            team_zero_score: Some(1),
            team_one_score: Some(0),
        });
    }
    frame
}

/// One consumer stack plus everything it observed.
struct Consumer {
    client: LiveClient,
    store: LiveStateStore,
    driver: LiveGraphDriver,
    outputs: Vec<DriverOutput>,
    /// History snapshot taken just before each `MatchEnd` clears the store.
    pre_match_end_history: Option<WireEventHistory>,
    /// Output count when the first `MatchEnd` message arrived, separating
    /// events drained live (from interim captures) from the finish drain.
    outputs_before_first_match_end: Option<usize>,
    match_end_count: usize,
}

impl Consumer {
    fn connect(url: &str, encoding: Encoding) -> Self {
        Self::connect_with_hz(url, encoding, None)
    }

    fn connect_with_hz(url: &str, encoding: Encoding, max_frame_hz: Option<f32>) -> Self {
        Self {
            client: LiveClient::connect(url, encoding, max_frame_hz).expect("connect"),
            store: LiveStateStore::new(),
            driver: LiveGraphDriver::new(),
            outputs: Vec::new(),
            pre_match_end_history: None,
            outputs_before_first_match_end: None,
            match_end_count: 0,
        }
    }

    fn reconnect(&mut self, url: &str, encoding: Encoding, max_frame_hz: Option<f32>) {
        self.client = LiveClient::connect(url, encoding, max_frame_hz).expect("reconnect");
    }

    /// Reads and applies messages until `stop` matches one (inclusive).
    fn pump_until(&mut self, stop: impl Fn(&ServerMessage) -> bool) {
        loop {
            let message = self
                .client
                .next_message()
                .expect("read message")
                .expect("stream should not close during the test");
            let is_stop = stop(&message);
            if matches!(message, ServerMessage::MatchEnd { .. }) {
                self.pre_match_end_history = Some(self.store.history().clone().into());
                self.outputs_before_first_match_end
                    .get_or_insert(self.outputs.len());
                self.match_end_count += 1;
            }
            let outputs = &mut self.outputs;
            self.driver
                .on_message(&mut self.store, message, &mut |output| outputs.push(output))
                .expect("driver should process every message");
            if is_stop {
                return;
            }
        }
    }

    /// All drained transactions in log order, optionally truncated to those
    /// emitted before the first `MatchEnd` message (i.e. from interim
    /// captures only, excluding the finish drain).
    fn transactions(&self, before_match_end_only: bool) -> Vec<&EventTransaction> {
        let output_count = if before_match_end_only {
            self.outputs_before_first_match_end
                .expect("a MatchEnd message was consumed")
        } else {
            self.outputs.len()
        };
        self.outputs[..output_count]
            .iter()
            .filter_map(|output| match output {
                DriverOutput::EventTransactions { transactions, .. } => Some(transactions.iter()),
                _ => None,
            })
            .flatten()
            .collect()
    }

    /// The latest upserted version of every event id, replaying every drained
    /// transaction (there are no retracts in a normal match; asserted by the
    /// test body).
    fn reduced_events(&self) -> HashMap<&str, &Event> {
        let mut events: HashMap<&str, &Event> = HashMap::new();
        for transaction in self.transactions(false) {
            match transaction {
                EventTransaction::Upsert { event, .. } => {
                    events.insert(&event.meta.id, event);
                }
                EventTransaction::Retract { id, .. } => {
                    events.remove(id.as_str());
                }
            }
        }
        events
    }
}

fn is_frame(message: &ServerMessage, frame_number: u64) -> bool {
    matches!(
        message,
        ServerMessage::Frame { payload, .. } if payload.frame.frame_number == frame_number
    )
}

#[test]
fn two_consumers_converge_over_a_scripted_match() {
    let handle = LiveExportServer::start(LiveExportServerConfig {
        server_name: "loopback-test".to_owned(),
        // Keep heartbeats flowing so client reads never stall between the
        // test's push batches.
        heartbeat_interval: Duration::from_millis(500),
        ..LiveExportServerConfig::default()
    })
    .expect("server start");
    let url = format!("ws://{}", handle.local_addr());

    // Early consumer: postcard, subscribed before the first frame.
    let mut early = Consumer::connect(&url, Encoding::Postcard);

    for frame_number in 0..=JOIN_FRAME {
        handle.push_frame(scripted_frame(frame_number));
    }
    // Make the join point deterministic: the server has broadcast (and the
    // early consumer has consumed) everything up to JOIN_FRAME before the
    // late consumer subscribes and snapshots.
    early.pump_until(|message| is_frame(message, JOIN_FRAME));

    // Late consumer: JSON, joining mid-stream via the snapshot prologue.
    let mut late = Consumer::connect(&url, Encoding::Json);
    late.pump_until(|message| matches!(message, ServerMessage::EventHistorySnapshot { .. }));
    assert!(
        late.store.latest().is_some(),
        "snapshot should carry the latest frame for a mid-match joiner"
    );
    assert_eq!(
        WireEventHistory::from(late.store.history().clone()),
        WireEventHistory::from(early.store.history().clone()),
        "snapshot history should equal the early consumer's accumulated history"
    );

    for frame_number in (JOIN_FRAME + 1)..=LAST_FRAME {
        handle.push_frame(scripted_frame(frame_number));
    }
    handle.match_end();

    early.pump_until(|message| matches!(message, ServerMessage::MatchEnd { .. }));
    late.pump_until(|message| matches!(message, ServerMessage::MatchEnd { .. }));

    // (a) Both consumers accumulated identical event histories (compared via
    // the PartialEq wire mirror, snapshotted just before MatchEnd reset).
    let early_history = early.pre_match_end_history.clone().expect("match ended");
    let late_history = late.pre_match_end_history.clone().expect("match ended");
    assert_eq!(early_history, late_history);
    assert!(
        !early_history.touch_events.is_empty(),
        "scripted touch should be in the shared history"
    );
    assert_eq!(early_history.goal_events.len(), 1);

    // (b) The early consumer's driver streamed discrete events LIVE — drained
    // from interim projections before the MatchEnd message arrived — including
    // the scripted touch, which arrives as a Confirmed upsert (its outcome
    // enrichment may still upgrade it until finish).
    let early_live_transactions = early.transactions(true);
    assert!(
        !early_live_transactions.is_empty(),
        "early driver should drain timeline transactions before match end"
    );
    assert!(
        early_live_transactions.iter().any(|transaction| matches!(
            transaction,
            EventTransaction::Upsert { event, .. }
                if event.meta.stream == "touch"
                    && event.meta.lifecycle == EventLifecycle::Confirmed
        )),
        "the scripted touch should stream as a Confirmed upsert before match end"
    );

    // No retracts anywhere: nothing legitimately vanishes during a match.
    let early_transactions = early.transactions(false);
    assert!(
        early_transactions
            .iter()
            .all(|transaction| matches!(transaction, EventTransaction::Upsert { .. })),
        "a normal match should never retract an event"
    );

    // Drained transactions carry strictly increasing seqs, in drain order.
    let mut last_seq = None;
    for transaction in &early_transactions {
        assert!(
            last_seq.is_none_or(|last| transaction.seq() > last),
            "transaction seq must be strictly increasing, got {} after {last_seq:?}",
            transaction.seq()
        );
        last_seq = Some(transaction.seq());
    }

    // The finish drain completes the set with goal-derived events and
    // finalizes everything: replaying every transaction leaves only
    // Finalized events.
    let early_events = early.reduced_events();
    let early_streams: HashSet<&str> = early_events
        .values()
        .map(|event| event.meta.stream.as_str())
        .collect();
    assert!(
        early_streams.contains("timeline") || early_streams.contains("goal_context"),
        "goal-derived events should be present, got streams {early_streams:?}"
    );
    assert!(
        early_events
            .values()
            .all(|event| event.meta.lifecycle == EventLifecycle::Finalized),
        "after MatchEnd every received event must be Finalized"
    );

    // (c) The late joiner's drained Moment-timed events (after its first
    // evaluated frame) are a subset of the early consumer's — ids are a
    // deterministic function of calculator state, so both graphs mint the
    // same ids for the same discrete inputs. Two id-stable exclusions apply:
    // span events, whose start frame — and therefore id — legitimately
    // differs when a graph first sees the world mid-match, and initial-state
    // moment events (e.g. boost_respawn), which anchor to whichever frame a
    // graph evaluates first. The script schedules every discrete event well
    // after JOIN_FRAME, so the filtered set is non-empty.
    let late_first_frame = (JOIN_FRAME + 1) as usize;
    let late_events = late.reduced_events();
    assert!(
        !late_events.is_empty(),
        "late driver should drain timeline transactions"
    );
    let late_moment_ids: Vec<&str> = late_events
        .values()
        .filter(|event| {
            matches!(event.meta.timing, EventTiming::Moment { frame, .. } if frame > late_first_frame)
        })
        .map(|event| event.meta.id.as_str())
        .collect();
    assert!(
        !late_moment_ids.is_empty(),
        "the scripted touch/goal should yield moment events for the late joiner"
    );
    for id in &late_moment_ids {
        assert!(
            early_events.contains_key(id),
            "late joiner drained {id} that the early consumer never saw; early ids: {:?}",
            early_events.keys().collect::<Vec<_>>()
        );
    }

    // (d) MatchEnd finished + reset both drivers without error, and the
    // early consumer can process a fresh match afterwards.
    assert_eq!(early.match_end_count, 1);
    assert_eq!(late.match_end_count, 1);
    assert!(
        early.outputs.iter().any(|output| matches!(
            output,
            DriverOutput::MatchEnded {
                match_id: Some(1),
                coverage: AnalysisCoverage::Complete,
            }
        )),
        "uninterrupted early consumer should report Complete coverage at match end"
    );
    assert!(
        late.outputs.iter().any(|output| matches!(
            output,
            DriverOutput::MatchEnded {
                match_id: Some(1),
                coverage: AnalysisCoverage::Partial {
                    joined_mid_match: true,
                    ..
                },
            }
        )),
        "mid-match late joiner must report Partial coverage (joined_mid_match=true)"
    );
    assert!(early.store.latest().is_none(), "store resets at match end");

    handle.set_match_context(subtr_actor_live::LiveMatchContext {
        match_guid: Some("second-scripted-match".to_owned()),
        playlist_id: None,
        map_name: Some("second-scripted-map".to_owned()),
    });
    for frame_number in 0..5 {
        handle.push_frame(scripted_frame(frame_number));
    }
    handle.match_end();
    early.pump_until(|message| matches!(message, ServerMessage::MatchEnd { .. }));
    assert_eq!(early.match_end_count, 2);
    assert!(
        early.outputs.iter().any(|output| matches!(
            output,
            DriverOutput::MatchEnded {
                match_id: Some(2),
                coverage: AnalysisCoverage::Complete,
            }
        )),
        "second match should carry match_id=2 and Complete coverage"
    );

    handle.shutdown();
}

#[test]
fn loopback_reconnect_within_match_resumes_and_reports_missed_frames() {
    let handle = LiveExportServer::start(LiveExportServerConfig {
        server_name: "reconnect-same-match".to_owned(),
        heartbeat_interval: Duration::from_millis(500),
        ..LiveExportServerConfig::default()
    })
    .expect("server start");
    let url = format!("ws://{}", handle.local_addr());

    let mut observer = Consumer::connect(&url, Encoding::Json);
    let mut consumer = Consumer::connect(&url, Encoding::Postcard);

    for frame_number in 0..=15 {
        handle.push_frame(scripted_frame(frame_number));
    }
    observer.pump_until(|message| is_frame(message, 15));
    consumer.pump_until(|message| is_frame(message, 15));
    assert_eq!(consumer.driver.coverage(), AnalysisCoverage::Complete);

    // Advance the server while `consumer` is disconnected (frames 16..=25).
    for frame_number in 16..=25 {
        handle.push_frame(scripted_frame(frame_number));
    }
    observer.pump_until(|message| is_frame(message, 25));

    // Reconnect `consumer` to the same server and match, preserving store & driver.
    consumer.reconnect(&url, Encoding::Postcard, None);
    consumer.pump_until(|message| matches!(message, ServerMessage::EventHistorySnapshot { .. }));
    assert!(
        consumer.outputs.iter().any(|output| matches!(
            output,
            DriverOutput::MatchResumed {
                match_id: Some(1),
                ..
            }
        )),
        "same-match reconnect should emit MatchResumed"
    );
    assert_eq!(
        consumer.driver.coverage(),
        AnalysisCoverage::Partial {
            missed_frames: 10,
            throttled: false,
            joined_mid_match: false,
            interrupted: true,
            large_dt_jumps: 0,
        }
    );

    for frame_number in 26..=30 {
        handle.push_frame(scripted_frame(frame_number));
    }
    handle.match_end();
    consumer.pump_until(|message| matches!(message, ServerMessage::MatchEnd { .. }));

    assert!(
        consumer.outputs.iter().any(|output| matches!(
            output,
            DriverOutput::MatchEnded {
                match_id: Some(1),
                coverage: AnalysisCoverage::Partial {
                    missed_frames: 10,
                    interrupted: true,
                    ..
                },
            }
        )),
        "resumed match must never claim Complete coverage"
    );
    handle.shutdown();
}

#[test]
fn loopback_reconnect_after_missed_match_end_finalizes_and_starts_new_match() {
    let handle = LiveExportServer::start(LiveExportServerConfig {
        server_name: "missed-match-end".to_owned(),
        heartbeat_interval: Duration::from_millis(500),
        ..LiveExportServerConfig::default()
    })
    .expect("server start");
    let url = format!("ws://{}", handle.local_addr());

    let mut observer = Consumer::connect(&url, Encoding::Json);
    let mut consumer = Consumer::connect(&url, Encoding::Postcard);

    for frame_number in 0..=TOUCH_FRAME {
        handle.push_frame(scripted_frame(frame_number));
    }
    observer.pump_until(|message| is_frame(message, TOUCH_FRAME));
    consumer.pump_until(|message| is_frame(message, TOUCH_FRAME));

    // Match 1 ends and Match 2 begins while `consumer` is disconnected.
    handle.match_end();
    observer.pump_until(|message| matches!(message, ServerMessage::MatchEnd { .. }));
    for frame_number in 0..=5 {
        handle.push_frame(scripted_frame(frame_number));
    }
    observer.pump_until(|message| is_frame(message, 5));

    // Reconnect `consumer` directly into Match 2.
    consumer.reconnect(&url, Encoding::Postcard, None);
    consumer.pump_until(|message| matches!(message, ServerMessage::ServerInfo { .. }));
    assert_eq!(
        consumer.store.player_name(&RemoteId::SplitScreen(0)),
        Some("Player 0"),
        "ending match roster must stay resolvable during MissedMatchEnd finalization"
    );
    assert!(
        consumer.outputs.iter().any(|output| matches!(
            output,
            DriverOutput::MatchEnded {
                match_id: Some(1),
                coverage: AnalysisCoverage::Partial {
                    interrupted: true,
                    ..
                },
            }
        )),
        "reconnect into match 2 must finalize match 1 with interrupted coverage"
    );

    consumer.pump_until(|message| matches!(message, ServerMessage::EventHistorySnapshot { .. }));
    assert!(
        consumer.outputs.iter().any(|output| matches!(
            output,
            DriverOutput::MatchStarted {
                match_id: Some(2),
                ..
            }
        )),
        "match 2 should start cleanly after match 1 finalized"
    );
    assert!(matches!(
        consumer.driver.coverage(),
        AnalysisCoverage::Partial {
            joined_mid_match: true,
            ..
        }
    ));

    handle.shutdown();
}

#[test]
fn loopback_server_restart_with_larger_seq_resets_session() {
    let server1 = LiveExportServer::start(LiveExportServerConfig {
        server_name: "server-1".to_owned(),
        heartbeat_interval: Duration::from_millis(500),
        ..LiveExportServerConfig::default()
    })
    .expect("server1 start");
    let url1 = format!("ws://{}", server1.local_addr());

    let mut consumer = Consumer::connect(&url1, Encoding::Postcard);
    for frame_number in 0..=2 {
        server1.push_frame(scripted_frame(frame_number));
    }
    consumer.pump_until(|message| is_frame(message, 2));
    server1.shutdown();

    // Start a fresh server instance and advance its seq well past consumer's last_seq.
    let server2 = LiveExportServer::start(LiveExportServerConfig {
        server_name: "server-2".to_owned(),
        heartbeat_interval: Duration::from_millis(500),
        ..LiveExportServerConfig::default()
    })
    .expect("server2 start");
    let url2 = format!("ws://{}", server2.local_addr());
    let mut observer = Consumer::connect(&url2, Encoding::Json);
    for frame_number in 0..30 {
        server2.push_frame(scripted_frame(frame_number));
    }
    observer.pump_until(|message| is_frame(message, 29));

    consumer.reconnect(&url2, Encoding::Postcard, None);
    consumer.pump_until(|message| matches!(message, ServerMessage::ServerInfo { .. }));
    assert!(
        consumer.outputs.iter().any(|output| matches!(
            output,
            DriverOutput::ServerRestarted {
                server_session_id: Some(id),
            } if *id == server2.session_id()
        )),
        "different server_session_id must report ServerRestarted even when seq > last_seq"
    );

    server2.shutdown();
}

#[test]
fn loopback_throttled_stream_cannot_claim_complete_coverage() {
    let handle = LiveExportServer::start(LiveExportServerConfig {
        server_name: "throttle-coverage".to_owned(),
        heartbeat_interval: Duration::from_millis(500),
        ..LiveExportServerConfig::default()
    })
    .expect("server start");
    let url = format!("ws://{}", handle.local_addr());

    let mut full = Consumer::connect_with_hz(&url, Encoding::Postcard, None);
    let mut throttled = Consumer::connect_with_hz(&url, Encoding::Json, Some(1.0));

    // Wait for both prologues to finish before streaming frames.
    full.pump_until(|message| matches!(message, ServerMessage::EventHistorySnapshot { .. }));
    throttled.pump_until(|message| matches!(message, ServerMessage::EventHistorySnapshot { .. }));

    // Synthetic motion/carry span: push 60 frames in a burst (all within 1s)
    // so the 1 Hz subscriber drops most event-free frames while `full` sees every frame.
    for frame_number in 0..60 {
        handle.push_frame(scripted_frame(frame_number));
    }
    handle.match_end();

    full.pump_until(|message| matches!(message, ServerMessage::MatchEnd { .. }));
    throttled.pump_until(|message| matches!(message, ServerMessage::MatchEnd { .. }));

    assert!(
        full.outputs.iter().any(|output| matches!(
            output,
            DriverOutput::MatchEnded {
                coverage: AnalysisCoverage::Complete,
                ..
            }
        )),
        "uninterrupted stream should report Complete coverage"
    );
    let throttled_end = throttled.outputs.iter().find_map(|output| match output {
        DriverOutput::MatchEnded { coverage, .. } => Some(*coverage),
        _ => None,
    });
    match throttled_end {
        Some(AnalysisCoverage::Partial {
            missed_frames,
            throttled: true,
            ..
        }) => {
            assert!(
                missed_frames > 0,
                "throttled 1 Hz stream over 60 frames should report missed_frames > 0"
            );
        }
        other => panic!("throttled stream must report Partial coverage, got {other:?}"),
    }
    assert!(
        !throttled.outputs.iter().any(|output| matches!(
            output,
            DriverOutput::EventTransactions {
                coverage: AnalysisCoverage::Complete,
                ..
            }
        )),
        "throttled stream must never emit EventTransactions labeled Complete"
    );

    handle.shutdown();
}
