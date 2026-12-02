use super::*;

pub(crate) fn current_timeline_frame(graph: &AnalysisGraph) -> Option<ReplayStatsFrame> {
    graph
        .state::<StatsTimelineFrameState>()
        .and_then(|state| state.frame.clone())
}

enum TimelineInput {
    Roster(Box<ReplayMeta>),
    Frame(Box<FrameInput>),
    Finish,
}

/// Keep compact inputs during play. Only the full-timeline export needs historical stats DTOs.
pub(crate) struct TimelineFrames {
    inputs: Vec<TimelineInput>,
    recorded_frames: usize,
    limit: usize,
    /// Set once more frames arrived than `limit` allows; the inputs are then
    /// dropped and no longer recorded.
    truncated: bool,
    snapshot_current: bool,
    pub(crate) encoded: std::sync::Mutex<Option<std::sync::Arc<Vec<u8>>>>,
}

impl Default for TimelineFrames {
    fn default() -> Self {
        Self::with_limit(SA_DEFAULT_FRAME_HISTORY_LIMIT)
    }
}

impl TimelineFrames {
    pub(crate) fn with_limit(limit: usize) -> Self {
        Self {
            inputs: Vec::new(),
            recorded_frames: 0,
            limit,
            truncated: false,
            snapshot_current: false,
            encoded: std::sync::Mutex::new(None),
        }
    }

    pub(crate) fn limit(&self) -> usize {
        self.limit
    }

    pub(crate) fn set_limit(&mut self, limit: usize) {
        self.limit = limit;
        if self.recorded_frames > limit {
            self.truncate();
        }
    }

    fn truncate(&mut self) {
        self.truncated = true;
        self.inputs = Vec::new();
    }

    fn push(&mut self, input: TimelineInput) {
        self.release_encoded();
        if self.truncated {
            return;
        }
        if matches!(input, TimelineInput::Frame(_)) {
            if self.recorded_frames >= self.limit {
                self.truncate();
                return;
            }
            self.recorded_frames += 1;
        }
        self.inputs.push(input);
    }

    /// Drops the cached full-timeline export.
    pub(crate) fn release_encoded(&self) {
        if let Ok(mut encoded) = self.encoded.lock() {
            encoded.take();
        }
    }

    pub(crate) fn roster(&mut self, meta: &ReplayMeta) {
        self.snapshot_current = false;
        self.push(TimelineInput::Roster(Box::new(meta.clone())));
    }

    pub(crate) fn record(&mut self, frame: FrameInput) {
        self.snapshot_current = true;
        self.push(TimelineInput::Frame(Box::new(frame)));
    }

    pub(crate) fn finish(&mut self) {
        self.snapshot_current = true;
        self.push(TimelineInput::Finish);
    }

    pub(crate) fn frame_rejected(&mut self) {
        self.snapshot_current = false;
    }

    pub(crate) fn frames(&self) -> impl Iterator<Item = SubtrActorResult<ReplayStatsFrame>> + '_ {
        let mut graph = graph_with_all_analysis_nodes();
        let mut inputs = self.inputs.iter();
        let mut pending: Option<ReplayStatsFrame> = None;
        std::iter::from_fn(move || {
            loop {
                let Some(input) = inputs.next() else {
                    return pending.take().map(Ok);
                };
                let result = match input {
                    TimelineInput::Roster(meta) => graph.on_replay_meta(meta),
                    TimelineInput::Frame(frame) => graph.evaluate_with_state(frame.as_ref()),
                    TimelineInput::Finish => graph.finish(),
                };
                if let Err(error) = result {
                    return Some(Err(error));
                }
                if matches!(input, TimelineInput::Roster(_)) {
                    continue;
                }
                if let Some(frame) = current_timeline_frame(&graph) {
                    let number = frame.frame_number;
                    // Finishing or resampling can replace the most recent frame.
                    if let Some(previous) = pending.replace(frame)
                        && previous.frame_number != number
                    {
                        return Some(Ok(previous));
                    }
                }
            }
        })
    }
}

impl serde::Serialize for TimelineFrames {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        use serde::ser::{Error, SerializeSeq};
        let mut sequence = serializer.serialize_seq(None)?;
        if self.truncated {
            return sequence.end();
        }
        for frame in self.frames() {
            let frame = frame.map_err(|error| S::Error::custom(format!("{:?}", error.variant)))?;
            sequence.serialize_element(&frame)?;
        }
        sequence.end()
    }
}

#[derive(serde::Serialize)]
struct LiveTimelineExport<'a> {
    config: subtr_actor::StatsTimelineConfig,
    replay_meta: &'a ReplayMeta,
    events: ReplayStatsTimelineEvents,
    frames: &'a TimelineFrames,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    frames_truncated: bool,
}

fn live_snapshot(engine: &SaEngine) -> Option<ReplayStatsFrame> {
    let meta = engine.live_replay_meta.as_ref()?;
    // Without the inputs, the live graph is the closest available view.
    if !engine.timeline_frames.snapshot_current && !engine.timeline_frames.truncated {
        return engine
            .timeline_frames
            .frames()
            .try_fold(None, |_, frame| frame.map(Some))
            .ok()
            .flatten();
    }
    StatsTimelineFrameNode::current_snapshot(&engine.graph, meta)
}

#[cfg(test)]
pub(crate) fn record_timeline_frame(frames: &mut Vec<ReplayStatsFrame>, frame: ReplayStatsFrame) {
    if let Some(last_frame) = frames.last_mut()
        && last_frame.frame_number == frame.frame_number
    {
        *last_frame = frame;
        return;
    }
    frames.push(frame);
}

#[cfg(test)]
pub(crate) fn serialize_live_timeline(
    replay_meta: Option<&ReplayMeta>,
    events: ReplayStatsTimelineEvents,
    frames: Vec<ReplayStatsFrame>,
) -> Vec<u8> {
    let Some(replay_meta) = replay_meta else {
        return Vec::new();
    };
    serde_json::to_vec(&ReplayStatsTimeline {
        config: default_stats_timeline_config(),
        replay_meta: replay_meta.clone(),
        events,
        frames,
    })
    .unwrap_or_default()
}

pub(crate) fn serialize_stats_graph_snapshot(engine: &SaEngine) -> Vec<u8> {
    match builtin_stats_graph_snapshot_json(&engine.graph, engine.live_replay_meta.as_ref()) {
        Ok(value) => serde_json::to_vec(&value).unwrap_or_default(),
        Err(_) => Vec::new(),
    }
}

pub(crate) fn serialize_analysis_nodes_snapshot(engine: &SaEngine) -> Vec<u8> {
    match callable_analysis_nodes_json(engine) {
        Ok(value) => serde_json::to_vec(&value).unwrap_or_default(),
        Err(_) => Vec::new(),
    }
}

pub(crate) fn callable_analysis_nodes_json(
    engine: &SaEngine,
) -> SubtrActorResult<serde_json::Value> {
    let mut values = serde_json::Map::new();
    for node_name in callable_analysis_node_names(engine) {
        values.insert(
            node_name.clone(),
            live_analysis_node_json(engine, &node_name)?,
        );
    }
    Ok(serde_json::Value::Object(values))
}

/// `builtin_analysis_node_json`, except that the timeline-events node reports
/// the engine's full event view rather than the drained streams the log holds
/// between interim projections.
fn live_analysis_node_json(
    engine: &SaEngine,
    node_name: &str,
) -> SubtrActorResult<serde_json::Value> {
    if node_name == "stats_timeline_events"
        && let Some(events) = live_timeline_events(engine)
    {
        return serde_json::to_value(&events).map_err(|error| {
            SubtrActorError::new(SubtrActorErrorVariant::StatsSerializationError(
                error.to_string(),
            ))
        });
    }
    if node_name == "stats_timeline_frame" {
        return Ok(live_snapshot(engine)
            .as_ref()
            .map(serde_json::to_value)
            .transpose()
            .map_err(|error| {
                SubtrActorError::new(SubtrActorErrorVariant::StatsSerializationError(
                    error.to_string(),
                ))
            })?
            .unwrap_or_default());
    }
    builtin_analysis_node_json(node_name, &engine.graph)
}

pub(crate) unsafe fn serialize_named_analysis_node(
    engine: *const SaEngine,
    node_name: *const c_char,
) -> Vec<u8> {
    let Some(engine) = (unsafe { raw_ref(engine) }) else {
        return Vec::new();
    };
    let Some(node_name) = (unsafe { c_string_arg(node_name) }) else {
        return Vec::new();
    };
    match live_analysis_node_json(engine, &node_name) {
        Ok(value) => serde_json::to_vec(&value).unwrap_or_default(),
        Err(_) => Vec::new(),
    }
}

pub(crate) fn callable_analysis_node_names_for_graph(graph: &AnalysisGraph) -> Vec<String> {
    let mut names = BTreeSet::new();
    names.extend(graph.node_names().map(str::to_owned));
    names.extend(
        builtin_analysis_node_names()
            .iter()
            .map(|name| (*name).to_owned()),
    );
    names.into_iter().collect()
}

pub(crate) fn callable_analysis_node_names(engine: &SaEngine) -> Vec<String> {
    callable_analysis_node_names_for_graph(&engine.graph)
}

pub(crate) unsafe fn serialize_analysis_node_names(engine: *const SaEngine) -> Vec<u8> {
    let Some(engine) = (unsafe { raw_ref(engine) }) else {
        return Vec::new();
    };
    serde_json::to_vec(&callable_analysis_node_names(engine)).unwrap_or_default()
}

pub(crate) unsafe fn c_string_arg(value: *const c_char) -> Option<String> {
    unsafe { raw_c_string(value) }
}

pub(crate) unsafe fn serialize_named_stats_module(
    engine: *const SaEngine,
    module_name: *const c_char,
) -> Vec<u8> {
    let Some(engine) = (unsafe { raw_ref(engine) }) else {
        return Vec::new();
    };
    let Some(module_name) = (unsafe { c_string_arg(module_name) }) else {
        return Vec::new();
    };
    match builtin_stats_module_json(&module_name, &engine.graph) {
        Ok(value) => serde_json::to_vec(&value).unwrap_or_default(),
        Err(_) => Vec::new(),
    }
}

pub(crate) unsafe fn serialize_named_stats_module_frame(
    engine: *const SaEngine,
    module_name: *const c_char,
) -> Vec<u8> {
    let Some(engine) = (unsafe { raw_ref(engine) }) else {
        return Vec::new();
    };
    let Some(module_name) = (unsafe { c_string_arg(module_name) }) else {
        return Vec::new();
    };
    let Some(replay_meta) = engine.live_replay_meta.as_ref() else {
        return Vec::new();
    };
    match builtin_stats_module_frame_json(&module_name, &engine.graph, replay_meta) {
        Ok(value) => serde_json::to_vec(&value).unwrap_or_default(),
        Err(_) => Vec::new(),
    }
}

pub(crate) unsafe fn serialize_named_stats_module_config(
    engine: *const SaEngine,
    module_name: *const c_char,
) -> Vec<u8> {
    let Some(engine) = (unsafe { raw_ref(engine) }) else {
        return Vec::new();
    };
    let Some(module_name) = (unsafe { c_string_arg(module_name) }) else {
        return Vec::new();
    };
    match builtin_stats_module_config_json(&module_name, &engine.graph) {
        Ok(value) => serde_json::to_vec(&value).unwrap_or_default(),
        Err(_) => Vec::new(),
    }
}

pub(crate) fn serialize_live_event_history(engine: &SaEngine) -> Vec<u8> {
    let active_demos: Vec<_> = engine
        .live_events
        .active_demos
        .iter()
        .map(|active_demo| {
            serde_json::json!({
                "attacker": &active_demo.sample.attacker,
                "victim": &active_demo.sample.victim,
            })
        })
        .collect();
    serde_json::to_vec(&serde_json::json!({
        "active_demos": active_demos,
        "demo_events": &engine.live_event_history.demo_events,
        "boost_pad_events": &engine.live_event_history.boost_pad_events,
        "touch_events": &engine.live_event_history.touch_events,
        "dodge_refreshed_events": &engine.live_event_history.dodge_refreshed_events,
        "player_stat_events": &engine.live_event_history.player_stat_events,
        "goal_events": &engine.live_event_history.goal_events,
    }))
    .unwrap_or_default()
}

/// The engine's full event view. Interim projections only cover
/// `LIVE_DRAINED_STREAMS`, so until the graph is finished the view is
/// projected when it is asked for.
pub(crate) fn live_timeline_events(engine: &SaEngine) -> Option<ReplayStatsTimelineEvents> {
    engine.graph.state::<StatsTimelineEventsState>()?;
    if engine.live_graph_finished || !engine.live_replay_meta_initialized {
        return current_timeline_events(&engine.graph);
    }
    let events = engine.graph.projected_events().ok()?;
    Some(ReplayStatsTimelineEvents { events })
}

/// The event view held by the graph's transaction log.
pub(crate) fn current_timeline_events(graph: &AnalysisGraph) -> Option<ReplayStatsTimelineEvents> {
    // The marker state gates on the timeline root node being part of the
    // graph, preserving the previous None behavior.
    graph
        .state::<StatsTimelineEventsState>()
        .map(|_| ReplayStatsTimelineEvents {
            events: graph
                .event_transaction_log()
                .current_events()
                .into_iter()
                .cloned()
                .collect(),
        })
}

pub(crate) enum GraphOutputBytes<'a> {
    Borrowed(&'a [u8]),
    Owned(Vec<u8>),
    Shared(std::sync::Arc<Vec<u8>>),
}

impl std::ops::Deref for GraphOutputBytes<'_> {
    type Target = [u8];

    fn deref(&self) -> &[u8] {
        match self {
            Self::Borrowed(bytes) => bytes,
            Self::Owned(bytes) => bytes,
            Self::Shared(bytes) => bytes,
        }
    }
}

pub(crate) fn serialize_live_graph_output<'a>(
    engine: &'a SaEngine,
    output_name: &str,
) -> Option<GraphOutputBytes<'a>> {
    if output_name == "timeline" {
        let mut encoded = engine.timeline_frames.encoded.lock().ok()?;
        let bytes = encoded.get_or_insert_with(|| {
            let bytes = (|| {
                let events = live_timeline_events(engine)?;
                let replay_meta = engine.live_replay_meta.as_ref()?;
                serde_json::to_vec(&LiveTimelineExport {
                    config: default_stats_timeline_config(),
                    replay_meta,
                    events,
                    frames: &engine.timeline_frames,
                    frames_truncated: engine.timeline_frames.truncated,
                })
                .ok()
            })();
            std::sync::Arc::new(bytes.unwrap_or_default())
        });
        return Some(GraphOutputBytes::Shared(std::sync::Arc::clone(bytes)));
    }
    match output_name {
        "events" => live_timeline_events(engine)
            .map(|events| serde_json::to_vec(&events).unwrap_or_default()),
        "frame" => {
            live_snapshot(engine).map(|frame| serde_json::to_vec(&frame).unwrap_or_default())
        }
        "stats" => Some(serialize_stats_graph_snapshot(engine)),
        "analysis_nodes" => Some(serialize_analysis_nodes_snapshot(engine)),
        "event_history" => Some(serialize_live_event_history(engine)),
        "graph_info" => return Some(GraphOutputBytes::Borrowed(&engine.graph_info_json)),
        _ => None,
    }
    .map(GraphOutputBytes::Owned)
}

pub(crate) const MAX_STATS_PLAYER_CONFIG_DECOMPRESSED_BYTES: usize = 1024 * 1024;

fn read_bounded_json(reader: impl Read) -> Option<Vec<u8>> {
    let mut json = Vec::new();
    let limit = (MAX_STATS_PLAYER_CONFIG_DECOMPRESSED_BYTES as u64) + 1;
    reader.take(limit).read_to_end(&mut json).ok()?;
    if json.len() > MAX_STATS_PLAYER_CONFIG_DECOMPRESSED_BYTES {
        return None;
    }
    serde_json::from_slice::<serde_json::Value>(&json).ok()?;
    Some(json)
}

pub(crate) fn inflate_stats_player_config_bytes(compressed: &[u8]) -> Option<Vec<u8>> {
    read_bounded_json(DeflateDecoder::new(compressed))
        .or_else(|| read_bounded_json(ZlibDecoder::new(compressed)))
}

pub(crate) fn decode_stats_player_config_json(value: &CStr) -> Option<Vec<u8>> {
    let value = value.to_str().ok()?.trim();
    if value.starts_with('{') {
        return Some(value.as_bytes().to_vec());
    }

    let compressed = URL_SAFE_NO_PAD
        .decode(value)
        .or_else(|_| URL_SAFE.decode(value))
        .ok()?;
    inflate_stats_player_config_bytes(&compressed)
}

pub(crate) fn encode_stats_player_config_json(value: &CStr) -> Option<Vec<u8>> {
    let value = value.to_str().ok()?.trim();
    serde_json::from_str::<serde_json::Value>(value).ok()?;

    let mut encoder = DeflateEncoder::new(Vec::new(), Compression::best());
    encoder.write_all(value.as_bytes()).ok()?;
    let compressed = encoder.finish().ok()?;
    Some(URL_SAFE_NO_PAD.encode(compressed).into_bytes())
}
