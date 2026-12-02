// Native reproduction of the live plugin's per-frame cost: a real replay is
// turned into the frames the plugin would sample and fed through
// `subtr_actor_bakkesmod_process_frame`.

const LIVE_PERF_REPLAY: &str = "assets/rlcs-2025-worlds-grand-final-flcn-nrg-g5.replay";
/// The plugin samples at the physics rate; replays are recorded near 30 Hz.
const LIVE_PERF_UPSAMPLE: usize = 4;
/// Seconds of the replay the equivalence test covers: two goals with their
/// shots, assists and kickoffs.
const LIVE_EQUIVALENCE_SECONDS: f32 = 75.0;

struct LivePerfFrame {
    frame: SaLiveFrame,
    players: Vec<SaPlayerFrame>,
    touches: Vec<SaTouchEvent>,
    dodge_refreshes: Vec<SaDodgeRefreshedEvent>,
    boost_pad_events: Vec<SaBoostPadEvent>,
    goals: Vec<SaGoalEvent>,
    player_stat_events: Vec<SaPlayerStatEvent>,
    demolishes: Vec<SaDemolishEvent>,
}

impl LivePerfFrame {
    /// Points the frame's ABI slices at this struct's owned vectors.
    fn abi(&self) -> SaLiveFrame {
        SaLiveFrame {
            players: self.players.as_ptr(),
            player_count: self.players.len(),
            touches: self.touches.as_ptr(),
            touch_count: self.touches.len(),
            dodge_refreshes: self.dodge_refreshes.as_ptr(),
            dodge_refresh_count: self.dodge_refreshes.len(),
            boost_pad_events: self.boost_pad_events.as_ptr(),
            boost_pad_event_count: self.boost_pad_events.len(),
            goals: self.goals.as_ptr(),
            goal_count: self.goals.len(),
            player_stat_events: self.player_stat_events.as_ptr(),
            player_stat_event_count: self.player_stat_events.len(),
            demolishes: self.demolishes.as_ptr(),
            demolish_count: self.demolishes.len(),
            ..self.frame
        }
    }
}

struct LivePerfFrames {
    frames: Vec<LivePerfFrame>,
    _names: Vec<CString>,
}

fn live_perf_sa_vec3(value: &boxcars::Vector3f) -> SaVec3 {
    SaVec3 {
        x: value.x,
        y: value.y,
        z: value.z,
    }
}

fn live_perf_sa_rigid_body(body: &RigidBody) -> SaRigidBody {
    SaRigidBody {
        location: live_perf_sa_vec3(&body.location),
        rotation: SaQuat {
            x: body.rotation.x,
            y: body.rotation.y,
            z: body.rotation.z,
            w: body.rotation.w,
        },
        linear_velocity: body
            .linear_velocity
            .as_ref()
            .map(live_perf_sa_vec3)
            .unwrap_or_default(),
        angular_velocity: body
            .angular_velocity
            .as_ref()
            .map(live_perf_sa_vec3)
            .unwrap_or_default(),
        has_linear_velocity: body.linear_velocity.is_some() as u8,
        has_angular_velocity: body.angular_velocity.is_some() as u8,
        sleeping: body.sleeping as u8,
    }
}

fn live_perf_lerp_vec3(a: SaVec3, b: SaVec3, t: f32) -> SaVec3 {
    SaVec3 {
        x: a.x + (b.x - a.x) * t,
        y: a.y + (b.y - a.y) * t,
        z: a.z + (b.z - a.z) * t,
    }
}

fn live_perf_lerp_rigid_body(a: SaRigidBody, b: SaRigidBody, t: f32) -> SaRigidBody {
    let dot = a.rotation.x * b.rotation.x
        + a.rotation.y * b.rotation.y
        + a.rotation.z * b.rotation.z
        + a.rotation.w * b.rotation.w;
    let sign = if dot < 0.0 { -1.0 } else { 1.0 };
    let mut rotation = SaQuat {
        x: a.rotation.x + (sign * b.rotation.x - a.rotation.x) * t,
        y: a.rotation.y + (sign * b.rotation.y - a.rotation.y) * t,
        z: a.rotation.z + (sign * b.rotation.z - a.rotation.z) * t,
        w: a.rotation.w + (sign * b.rotation.w - a.rotation.w) * t,
    };
    let norm = (rotation.x * rotation.x
        + rotation.y * rotation.y
        + rotation.z * rotation.z
        + rotation.w * rotation.w)
        .sqrt();
    if norm > f32::EPSILON {
        rotation.x /= norm;
        rotation.y /= norm;
        rotation.z /= norm;
        rotation.w /= norm;
    }
    SaRigidBody {
        location: live_perf_lerp_vec3(a.location, b.location, t),
        rotation,
        linear_velocity: live_perf_lerp_vec3(a.linear_velocity, b.linear_velocity, t),
        angular_velocity: live_perf_lerp_vec3(a.angular_velocity, b.angular_velocity, t),
        ..a
    }
}

fn live_perf_timing(frame_number: u64, time: f32) -> SaEventTiming {
    SaEventTiming {
        frame_number,
        time,
        has_timing: 1,
        ..SaEventTiming::default()
    }
}

struct LivePerfCollector {
    upsample: usize,
    builder: ReplayFrameInputBuilder,
    last_time: Option<f32>,
    player_indices: HashMap<subtr_actor::PlayerId, u32>,
    names: Vec<CString>,
    samples: Vec<LivePerfFrame>,
}

impl LivePerfCollector {
    fn player_index(&self, id: &subtr_actor::PlayerId) -> u32 {
        self.player_indices.get(id).copied().unwrap_or(u32::MAX)
    }
}

impl subtr_actor::Collector for LivePerfCollector {
    fn process_frame(
        &mut self,
        processor: &dyn subtr_actor::ProcessorView,
        _frame: &boxcars::Frame,
        frame_number: usize,
        current_time: f32,
    ) -> SubtrActorResult<subtr_actor::TimeAdvance> {
        if self.player_indices.is_empty() {
            let meta = processor.get_replay_meta()?;
            for (index, player) in meta.team_zero.iter().chain(meta.team_one.iter()).enumerate() {
                self.player_indices
                    .insert(player.remote_id.clone(), index as u32);
                self.names
                    .push(CString::new(player.name.clone()).unwrap_or_default());
            }
        }
        let dt = self
            .last_time
            .map(|last| (current_time - last).max(0.0))
            .unwrap_or(0.0);
        self.last_time = Some(current_time);
        let input = self
            .builder
            .aggregate(processor, frame_number, current_time, dt);
        let info = input.frame_info();
        let gameplay = input.gameplay_state();
        let events = input.frame_events_state();
        let upsample = self.upsample;
        let live_frame_number = (frame_number * upsample) as u64;
        let timing = |frame: usize, time: f32| live_perf_timing((frame * upsample) as u64, time);

        let mut players: Vec<_> = input
            .player_frame_state()
            .players
            .iter()
            .map(|player| SaPlayerFrame {
                player_index: self.player_index(&player.player_id),
                player_name: self
                    .names
                    .get(self.player_index(&player.player_id) as usize)
                    .map(|name| name.as_ptr())
                    .unwrap_or(ptr::null()),
                is_team_0: player.is_team_0 as u8,
                has_rigid_body: player.rigid_body.is_some() as u8,
                rigid_body: player
                    .rigid_body
                    .as_ref()
                    .map(live_perf_sa_rigid_body)
                    .unwrap_or_default(),
                boost_amount: player.boost_amount.unwrap_or_default(),
                last_boost_amount: player.last_boost_amount.unwrap_or_default(),
                boost_active: player.boost_active as u8,
                dodge_active: player.dodge_active as u8,
                powerslide_active: player.powerslide_active as u8,
                has_match_stats: player.match_score.is_some() as u8,
                match_goals: player.match_goals.unwrap_or_default(),
                match_assists: player.match_assists.unwrap_or_default(),
                match_saves: player.match_saves.unwrap_or_default(),
                match_shots: player.match_shots.unwrap_or_default(),
                match_score: player.match_score.unwrap_or_default(),
                ..SaPlayerFrame::default()
            })
            .filter(|player| player.player_index != u32::MAX)
            .collect();
        players.sort_by_key(|player| player.player_index);
        players.dedup_by_key(|player| player.player_index);

        let ball = input.ball_frame_state();
        let ball = ball.sample();
        let frame = SaLiveFrame {
            frame_number: live_frame_number,
            time: info.time,
            dt: info.dt / upsample as f32,
            seconds_remaining: info.seconds_remaining.unwrap_or_default(),
            has_seconds_remaining: info.seconds_remaining.is_some() as u8,
            game_state: gameplay.game_state.unwrap_or_default(),
            has_game_state: gameplay.game_state.is_some() as u8,
            kickoff_countdown_time: gameplay.kickoff_countdown_time.unwrap_or_default(),
            has_kickoff_countdown_time: gameplay.kickoff_countdown_time.is_some() as u8,
            ball_has_been_hit: gameplay.ball_has_been_hit.unwrap_or_default() as u8,
            has_ball_has_been_hit: gameplay.ball_has_been_hit.is_some() as u8,
            team_zero_score: gameplay.team_zero_score.unwrap_or_default(),
            has_team_zero_score: gameplay.team_zero_score.is_some() as u8,
            team_one_score: gameplay.team_one_score.unwrap_or_default(),
            has_team_one_score: gameplay.team_one_score.is_some() as u8,
            possession_team_is_team_0: gameplay.possession_team_is_team_0.unwrap_or_default()
                as u8,
            has_possession_team: gameplay.possession_team_is_team_0.is_some() as u8,
            scored_on_team_is_team_0: gameplay.scored_on_team_is_team_0.unwrap_or_default() as u8,
            has_scored_on_team: gameplay.scored_on_team_is_team_0.is_some() as u8,
            live_play: gameplay.is_live_play() as u8,
            has_live_play: 1,
            has_ball: ball.is_some() as u8,
            ball: ball
                .map(|ball| live_perf_sa_rigid_body(&ball.rigid_body))
                .unwrap_or_default(),
            ..SaLiveFrame::default()
        };

        self.samples.push(LivePerfFrame {
            frame,
            touches: events
                .touch_events
                .iter()
                .map(|touch| SaTouchEvent {
                    timing: timing(touch.frame, touch.time),
                    player_index: touch
                        .player
                        .as_ref()
                        .map(|id| self.player_index(id))
                        .unwrap_or_default(),
                    has_player: touch.player.is_some() as u8,
                    is_team_0: touch.team_is_team_0 as u8,
                    closest_approach_distance: touch.closest_approach_distance.unwrap_or_default(),
                    has_closest_approach_distance: touch.closest_approach_distance.is_some() as u8,
                })
                .collect(),
            dodge_refreshes: events
                .dodge_refreshed_events
                .iter()
                .map(|event| SaDodgeRefreshedEvent {
                    timing: timing(event.frame, event.time),
                    player_index: self.player_index(&event.player),
                    is_team_0: event.is_team_0 as u8,
                    counter_value: event.counter_value,
                })
                .collect(),
            boost_pad_events: events
                .boost_pad_events
                .iter()
                .filter_map(|event| {
                    let (kind, sequence) = match event.kind {
                        subtr_actor::BoostPadEventKind::PickedUp { sequence } => {
                            (SaBoostPadEventKind::PickedUp, sequence)
                        }
                        subtr_actor::BoostPadEventKind::Available => {
                            (SaBoostPadEventKind::Available, 0)
                        }
                    };
                    Some(SaBoostPadEvent {
                        timing: timing(event.frame, event.time),
                        pad_id: event.pad_id.parse().ok()?,
                        kind: kind as u32,
                        sequence,
                        player_index: event
                            .player
                            .as_ref()
                            .map(|id| self.player_index(id))
                            .unwrap_or_default(),
                        has_player: event.player.is_some() as u8,
                    })
                })
                .collect(),
            goals: events
                .goal_events
                .iter()
                .map(|event| SaGoalEvent {
                    timing: timing(event.frame, event.time),
                    scoring_team_is_team_0: event.scoring_team_is_team_0 as u8,
                    player_index: event
                        .player
                        .as_ref()
                        .map(|id| self.player_index(id))
                        .unwrap_or_default(),
                    has_player: event.player.is_some() as u8,
                    team_zero_score: event.team_zero_score.unwrap_or_default(),
                    has_team_zero_score: event.team_zero_score.is_some() as u8,
                    team_one_score: event.team_one_score.unwrap_or_default(),
                    has_team_one_score: event.team_one_score.is_some() as u8,
                })
                .collect(),
            player_stat_events: events
                .player_stat_events
                .iter()
                .map(|event| SaPlayerStatEvent {
                    timing: timing(event.frame, event.time),
                    player_index: self.player_index(&event.player),
                    is_team_0: event.is_team_0 as u8,
                    kind: (match event.kind {
                        subtr_actor::PlayerStatEventKind::Shot => SaPlayerStatEventKind::Shot,
                        subtr_actor::PlayerStatEventKind::Save => SaPlayerStatEventKind::Save,
                        subtr_actor::PlayerStatEventKind::Assist => SaPlayerStatEventKind::Assist,
                    }) as u32,
                    has_shot_ball: 0,
                    shot_ball: SaRigidBody::default(),
                    has_shot_player: 0,
                    shot_player: SaRigidBody::default(),
                })
                .collect(),
            demolishes: events
                .demo_events
                .iter()
                .map(|event| SaDemolishEvent {
                    timing: timing(event.frame, event.time),
                    attacker_index: self.player_index(&event.attacker),
                    victim_index: self.player_index(&event.victim),
                    attacker_velocity: live_perf_sa_vec3(&event.attacker_velocity),
                    victim_velocity: live_perf_sa_vec3(&event.victim_velocity),
                    victim_location: live_perf_sa_vec3(&event.victim_location),
                    active_duration_seconds: 3.0,
                })
                .collect(),
            players,
        });
        Ok(subtr_actor::TimeAdvance::NextFrame)
    }
}

/// Replay frames upsampled `upsample` times. Explicit events stay on the
/// first sub-frame; bodies and time are interpolated between samples.
fn live_perf_frames(replay_path: &str, max_seconds: Option<f32>, upsample: usize) -> LivePerfFrames {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../..")
        .join(replay_path);
    let bytes = std::fs::read(&path).expect("live perf replay fixture should exist");
    let replay = parse_replay_bytes(&bytes).expect("live perf replay should parse");
    let mut collector = LivePerfCollector {
        upsample,
        builder: ReplayFrameInputBuilder::default(),
        last_time: None,
        player_indices: HashMap::new(),
        names: Vec::new(),
        samples: Vec::new(),
    };
    subtr_actor::ReplayProcessor::new(&replay)
        .expect("live perf replay processor should build")
        .process(&mut collector)
        .expect("live perf replay should process");
    let samples = collector.samples;
    let start_time = samples.first().map(|sample| sample.frame.time).unwrap_or(0.0);

    let mut frames = Vec::with_capacity(samples.len() * upsample);
    for (index, sample) in samples.iter().enumerate() {
        if max_seconds.is_some_and(|max| sample.frame.time - start_time > max) {
            break;
        }
        let next = samples.get(index + 1);
        for step in 0..upsample {
            let t = step as f32 / upsample as f32;
            let mut frame = LivePerfFrame {
                frame: sample.frame,
                players: sample.players.clone(),
                touches: Vec::new(),
                dodge_refreshes: Vec::new(),
                boost_pad_events: Vec::new(),
                goals: Vec::new(),
                player_stat_events: Vec::new(),
                demolishes: Vec::new(),
            };
            frame.frame.frame_number += step as u64;
            if step == 0 {
                frame.touches = sample.touches.clone();
                frame.dodge_refreshes = sample.dodge_refreshes.clone();
                frame.boost_pad_events = sample.boost_pad_events.clone();
                frame.goals = sample.goals.clone();
                frame.player_stat_events = sample.player_stat_events.clone();
                frame.demolishes = sample.demolishes.clone();
            } else if let Some(next) = next {
                frame.frame.time += (next.frame.time - sample.frame.time) * t;
                frame.frame.dt = (next.frame.time - sample.frame.time) / upsample as f32;
                if sample.frame.has_ball != 0 && next.frame.has_ball != 0 {
                    frame.frame.ball =
                        live_perf_lerp_rigid_body(sample.frame.ball, next.frame.ball, t);
                }
                for player in &mut frame.players {
                    if let Some(next_player) = next
                        .players
                        .iter()
                        .find(|candidate| candidate.player_index == player.player_index)
                        && player.has_rigid_body != 0
                        && next_player.has_rigid_body != 0
                    {
                        player.rigid_body = live_perf_lerp_rigid_body(
                            player.rigid_body,
                            next_player.rigid_body,
                            t,
                        );
                    }
                }
            }
            frames.push(frame);
        }
    }
    LivePerfFrames {
        frames,
        _names: collector.names,
    }
}

/// Everything the HUD drains. Debug formatting keeps every field, and prints
/// floats so that distinct values stay distinct.
#[derive(Debug, Default, PartialEq)]
struct LivePerfDrained {
    events: Vec<String>,
    annotations: Vec<String>,
    team_events: Vec<String>,
    goal_context_events: Vec<String>,
}

impl LivePerfDrained {
    fn record(
        &mut self,
        events: &[SaMechanicEvent],
        annotations: &[SaReplayAnnotation],
        team_events: &[SaTeamEvent],
        goal_context_events: &[SaGoalContextEvent],
    ) {
        fn debug<T: std::fmt::Debug>(items: &[T]) -> impl Iterator<Item = String> + '_ {
            items.iter().map(|item| format!("{item:?}"))
        }
        self.events.extend(debug(events));
        self.annotations.extend(debug(annotations));
        self.team_events.extend(debug(team_events));
        self.goal_context_events.extend(debug(goal_context_events));
    }
}

/// Drains a whole queue through a caller-owned buffer, as the plugin does.
fn live_perf_drain_all<T: Copy>(
    engine: *mut SaEngine,
    drain: unsafe extern "C" fn(*mut SaEngine, *mut T, usize) -> usize,
) -> Vec<T> {
    let mut drained = Vec::new();
    loop {
        let mut buffer: Vec<T> = Vec::with_capacity(64);
        let count = unsafe { drain(engine, buffer.as_mut_ptr(), buffer.capacity()) };
        unsafe { buffer.set_len(count) };
        drained.extend(buffer);
        if count < 64 {
            return drained;
        }
    }
}

fn live_perf_drain(engine: *mut SaEngine, drained: &mut LivePerfDrained) {
    drained.record(
        &live_perf_drain_all(engine, subtr_actor_bakkesmod_drain_events),
        &live_perf_drain_all(engine, subtr_actor_bakkesmod_drain_annotations),
        &live_perf_drain_all(engine, subtr_actor_bakkesmod_drain_team_events),
        &live_perf_drain_all(engine, subtr_actor_bakkesmod_drain_goal_context_events),
    );
}

/// Sorts object keys and array elements, so outputs whose arrays come from
/// HashMap iteration compare equal.
fn live_perf_canonical_json(value: serde_json::Value) -> serde_json::Value {
    match value {
        serde_json::Value::Array(items) => {
            let mut items: Vec<_> = items.into_iter().map(live_perf_canonical_json).collect();
            items.sort_by_cached_key(|item| item.to_string());
            serde_json::Value::Array(items)
        }
        serde_json::Value::Object(map) => serde_json::Value::Object(
            map.into_iter()
                .map(|(key, value)| (key, live_perf_canonical_json(value)))
                .collect(),
        ),
        other => other,
    }
}

fn live_perf_json(
    engine: *const SaEngine,
    name: &str,
    len: unsafe extern "C" fn(*const SaEngine, *const c_char) -> usize,
    write: unsafe extern "C" fn(*const SaEngine, *const c_char, *mut u8, usize) -> usize,
) -> serde_json::Value {
    let name = CString::new(name).unwrap();
    let mut bytes = vec![0u8; unsafe { len(engine, name.as_ptr()) }];
    let written = unsafe { write(engine, name.as_ptr(), bytes.as_mut_ptr(), bytes.len()) };
    bytes.truncate(written);
    live_perf_canonical_json(serde_json::from_slice(&bytes).unwrap_or_default())
}

fn live_perf_graph_output(engine: *const SaEngine, name: &str) -> serde_json::Value {
    live_perf_json(
        engine,
        name,
        subtr_actor_bakkesmod_graph_output_json_len,
        subtr_actor_bakkesmod_write_graph_output_json,
    )
}

fn live_perf_analysis_node(engine: *const SaEngine, name: &str) -> serde_json::Value {
    live_perf_json(
        engine,
        name,
        subtr_actor_bakkesmod_analysis_node_json_len,
        subtr_actor_bakkesmod_write_analysis_node_json,
    )
}

fn live_perf_hash(value: &serde_json::Value) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    value.to_string().hash(&mut hasher);
    hasher.finish()
}

fn live_perf_projection_due(last_projection: &mut Option<f32>, time: f32) -> bool {
    let due = last_projection.is_none_or(|last| time < last || time - last >= 0.25);
    if due {
        *last_projection = Some(time);
    }
    due
}

/// The live engine as it ran before interim projections were scoped and the
/// drain became incremental: every interim projection covers the whole graph
/// and every refresh re-scans the whole event view.
struct ReferenceLiveEngine {
    engine: SaEngine,
    last_projection: Option<f32>,
    timeline_frames: Vec<ReplayStatsFrame>,
}

impl ReferenceLiveEngine {
    fn new() -> Self {
        Self {
            engine: SaEngine::default(),
            last_projection: None,
            timeline_frames: Vec::new(),
        }
    }

    fn process_frame(&mut self, frame: &SaLiveFrame) {
        let engine = &mut self.engine;
        let players = live_frame_players(frame);
        let explicit_events = unsafe { frame_event_slices(frame) }.unwrap();
        sync_live_replay_meta(engine, players).unwrap();
        let frame_input = frame_input(engine, frame, players, &explicit_events);
        engine.graph.evaluate_with_state(&frame_input).unwrap();
        self.record_timeline_frame();
        if live_perf_projection_due(&mut self.last_projection, frame.time) {
            self.engine.graph.project_events_now().unwrap();
            self.refresh();
        }
    }

    fn finish(&mut self) {
        self.engine.graph.finish().unwrap();
        self.refresh();
        self.record_timeline_frame();
    }

    fn record_timeline_frame(&mut self) {
        if let Some(frame) = current_timeline_frame(&self.engine.graph) {
            record_timeline_frame(&mut self.timeline_frames, frame);
        }
    }

    fn refresh(&mut self) {
        let engine = &mut self.engine;
        let events = current_timeline_events(&engine.graph).unwrap();
        let first_new_event = engine.pending_events.len();
        push_drainable_events_from_timeline(
            &mut engine.pending_events,
            &mut engine.emitted_mechanic_ids,
            &mut engine.pending_team_events,
            &mut engine.emitted_team_event_ids,
            &mut engine.pending_goal_context_events,
            &mut engine.emitted_goal_context_ids,
            &events,
        );
        let span_ends = events
            .events
            .iter()
            .filter_map(|event| {
                let EventTiming::Span {
                    start_frame,
                    end_frame,
                    end_time,
                    ..
                } = event.meta.timing
                else {
                    return None;
                };
                let kind = event_mechanic_kind(event)?;
                let player = player_index(event.meta.primary_player.as_ref()?);
                Some((
                    (kind as u32, player, start_frame as u64),
                    (end_frame as u64, end_time),
                ))
            })
            .collect::<HashMap<_, _>>();
        for event in &engine.pending_events[first_new_event..] {
            let (end_frame, end_time) = span_ends
                .get(&(event.kind as u32, event.player_index, event.frame_number))
                .copied()
                .unwrap_or((event.frame_number, event.time));
            engine.pending_annotations.push(SaReplayAnnotation {
                kind: event.kind,
                player_index: event.player_index,
                is_team_0: event.is_team_0,
                start_frame: event.frame_number,
                end_frame,
                start_time: event.time,
                end_time,
                confidence: event.confidence,
            });
        }
    }

    fn drain(&mut self, drained: &mut LivePerfDrained) {
        drained.record(
            &std::mem::take(&mut self.engine.pending_events),
            &std::mem::take(&mut self.engine.pending_annotations),
            &std::mem::take(&mut self.engine.pending_team_events),
            &std::mem::take(&mut self.engine.pending_goal_context_events),
        );
    }

    fn events_json(&self) -> serde_json::Value {
        let events = current_timeline_events(&self.engine.graph).unwrap();
        let bytes = serde_json::to_vec(&events).unwrap();
        live_perf_canonical_json(serde_json::from_slice(&bytes).unwrap())
    }

    fn analysis_node_json(&self, name: &str) -> serde_json::Value {
        let value = builtin_analysis_node_json(name, &self.engine.graph).unwrap();
        let bytes = serde_json::to_vec(&value).unwrap();
        live_perf_canonical_json(serde_json::from_slice(&bytes).unwrap())
    }
}

/// The drained HUD events must come out on the same frame with the same
/// content as under full projections, and the on-demand event view must match
/// what the full projection published.
#[test]
fn live_engine_matches_full_projection_reference() {
    let frames = live_perf_frames(LIVE_PERF_REPLAY, Some(LIVE_EQUIVALENCE_SECONDS), 1);
    let engine = subtr_actor_bakkesmod_engine_create();
    let mut reference = ReferenceLiveEngine::new();
    let mut drained = LivePerfDrained::default();
    let mut expected = LivePerfDrained::default();
    let mut last_projection = None;
    let mut next_view_check = 0.0;
    for (index, frame) in frames.frames.iter().enumerate() {
        let abi = frame.abi();
        assert_eq!(unsafe { subtr_actor_bakkesmod_process_frame(engine, &abi) }, 0);
        reference.process_frame(&abi);
        live_perf_drain(engine, &mut drained);
        reference.drain(&mut expected);
        assert_eq!(drained, expected, "drained output diverged at frame {index}");

        if live_perf_projection_due(&mut last_projection, abi.time) && abi.time >= next_view_check
        {
            next_view_check = abi.time + 15.0;
            assert_eq!(
                live_perf_graph_output(engine, "events"),
                reference.events_json(),
                "event view diverged at frame {index}"
            );
            assert_eq!(
                live_perf_analysis_node(engine, "stats_timeline_events"),
                reference.analysis_node_json("stats_timeline_events")
            );
        }
    }
    assert!(drained.events.len() > 100 && !drained.goal_context_events.is_empty());

    assert_eq!(unsafe { subtr_actor_bakkesmod_finish(engine) }, 0);
    reference.finish();
    live_perf_drain(engine, &mut drained);
    reference.drain(&mut expected);
    assert_eq!(drained, expected);
    assert_eq!(
        live_perf_graph_output(engine, "events"),
        reference.events_json()
    );
    let recorded_frames = unsafe { &*engine }.timeline_frames.to_vec();
    assert!(recorded_frames.len() > 1024, "should span several frame chunks");
    assert!(recorded_frames == reference.timeline_frames);
    unsafe { subtr_actor_bakkesmod_engine_destroy(engine) };
}

/// Per-frame cost of `subtr_actor_bakkesmod_process_frame` over a whole 3v3
/// match sampled at the plugin's rate. `LIVE_PERF_DUMP=<file>` also writes
/// fingerprints of the drained events and on-demand outputs, for comparing
/// two builds.
#[test]
#[ignore = "benchmark; run with `cargo test --release -p subtr-actor-bakkesmod --lib live_perf_benchmark -- --ignored --nocapture`"]
fn live_perf_benchmark() {
    const BUCKET_SECONDS: f32 = 30.0;
    let frames = live_perf_frames(LIVE_PERF_REPLAY, None, LIVE_PERF_UPSAMPLE);
    let start_time = frames.frames[0].frame.time;
    let engine = subtr_actor_bakkesmod_engine_create();
    let mut drained = LivePerfDrained::default();
    let dump_path = std::env::var_os("LIVE_PERF_DUMP");
    let mut dump = String::new();
    let mut last_projection = None;
    let mut next_checkpoint = start_time + 15.0;
    let mut bucket = Vec::new();
    let mut bucket_start = start_time;
    let mut total = std::time::Duration::ZERO;
    println!(
        "{} frames, {:.1}s of game time",
        frames.frames.len(),
        frames.frames.last().unwrap().frame.time - start_time
    );
    println!("{:>7} {:>9} {:>9} {:>9}", "time_s", "mean_us", "p99_us", "max_us");
    for frame in &frames.frames {
        let abi = frame.abi();
        let started = std::time::Instant::now();
        assert_eq!(unsafe { subtr_actor_bakkesmod_process_frame(engine, &abi) }, 0);
        let elapsed = started.elapsed();
        total += elapsed;
        bucket.push(elapsed);
        live_perf_drain(engine, &mut drained);

        let projected = live_perf_projection_due(&mut last_projection, abi.time);
        if dump_path.is_some() && projected && abi.time >= next_checkpoint {
            next_checkpoint += 15.0;
            for name in ["events", "stats", "frame", "analysis_nodes"] {
                let value = live_perf_graph_output(engine, name);
                dump.push_str(&format!("{:.3} {name} {:x}\n", abi.time, live_perf_hash(&value)));
            }
        }
        if abi.time - bucket_start >= BUCKET_SECONDS {
            bucket.sort();
            let mean = bucket.iter().sum::<std::time::Duration>() / bucket.len() as u32;
            println!(
                "{:>7.0} {:>9.1} {:>9.1} {:>9.1}",
                abi.time - start_time,
                mean.as_secs_f64() * 1e6,
                bucket[bucket.len() * 99 / 100].as_secs_f64() * 1e6,
                bucket[bucket.len() - 1].as_secs_f64() * 1e6
            );
            bucket.clear();
            bucket_start = abi.time;
        }
    }
    println!(
        "mean {:.1}us/frame, {} drained events",
        total.as_secs_f64() * 1e6 / frames.frames.len() as f64,
        drained.events.len()
    );
    if let Some(path) = dump_path {
        assert_eq!(unsafe { subtr_actor_bakkesmod_finish(engine) }, 0);
        live_perf_drain(engine, &mut drained);
        for name in ["events", "stats", "frame", "analysis_nodes"] {
            let value = live_perf_graph_output(engine, name);
            dump.push_str(&format!("final {name} {:x}\n", live_perf_hash(&value)));
        }
        dump.push_str(&format!("{drained:#?}\n"));
        std::fs::write(path, dump).unwrap();
    }
    unsafe { subtr_actor_bakkesmod_engine_destroy(engine) };
}
