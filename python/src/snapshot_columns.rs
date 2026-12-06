use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

use numpy::IntoPyArray;
use numpy::ndarray::Array2;
use pyo3::prelude::*;
use pyo3::types::{PyDict, PyList};
use rustc_hash::FxHashMap;
use serde_json::{Map, Value};
use subtr_actor::{
    FrameTransform, GameplayPhase, PlayerInfo, ReplayMeta, ReplayStatsTimelineEvents,
    StatsCollector, StatsSnapshotFrame, SubtrActorError, SubtrActorErrorVariant, SubtrActorResult,
};

use crate::py_ser::{PyGcGuard, PyObjectCache, serialize_with_cache};
use crate::serialize_timeline_events_chunked;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
enum ScalarSection {
    Stats,
    TeamZero,
    TeamOne,
}

impl ScalarSection {
    fn as_str(self) -> &'static str {
        match self {
            Self::Stats => "stats",
            Self::TeamZero => "team_zero",
            Self::TeamOne => "team_one",
        }
    }
}

#[derive(Default)]
struct ModuleSchema {
    stats: Option<FxHashMap<String, u32>>,
    team_zero: Option<FxHashMap<String, u32>>,
    team_one: Option<FxHashMap<String, u32>>,
    player_stats: Option<FxHashMap<String, u32>>,
}

#[derive(Default)]
struct ColumnarSchema {
    player_ids: Vec<Value>,
    scalar_keys: Vec<(String, ScalarSection, String)>,
    player_keys: Vec<(String, String)>,
    modules: BTreeMap<String, ModuleSchema>,
}

impl ColumnarSchema {
    fn resolve_player(&mut self, player_id: &Value) -> u16 {
        if let Some(pos) = self
            .player_ids
            .iter()
            .position(|existing| existing == player_id)
        {
            return pos as u16;
        }
        let idx = self.player_ids.len();
        self.player_ids.push(player_id.clone());
        idx as u16
    }

    fn resolve_scalar_col(
        &mut self,
        module_name: &str,
        section: ScalarSection,
        stat_name: &str,
    ) -> u32 {
        let mod_schema = if let Some(existing) = self.modules.get_mut(module_name) {
            existing
        } else {
            self.modules.entry(module_name.to_owned()).or_default()
        };
        let sec_map = match section {
            ScalarSection::Stats => mod_schema.stats.get_or_insert_with(FxHashMap::default),
            ScalarSection::TeamZero => mod_schema.team_zero.get_or_insert_with(FxHashMap::default),
            ScalarSection::TeamOne => mod_schema.team_one.get_or_insert_with(FxHashMap::default),
        };
        if let Some(&col) = sec_map.get(stat_name) {
            return col;
        }
        let col = self.scalar_keys.len() as u32;
        self.scalar_keys
            .push((module_name.to_owned(), section, stat_name.to_owned()));
        sec_map.insert(stat_name.to_owned(), col);
        col
    }

    fn resolve_player_col(&mut self, module_name: &str, stat_name: &str) -> u32 {
        let mod_schema = if let Some(existing) = self.modules.get_mut(module_name) {
            existing
        } else {
            self.modules.entry(module_name.to_owned()).or_default()
        };
        let sec_map = mod_schema
            .player_stats
            .get_or_insert_with(FxHashMap::default);
        if let Some(&col) = sec_map.get(stat_name) {
            return col;
        }
        let col = self.player_keys.len() as u32;
        self.player_keys
            .push((module_name.to_owned(), stat_name.to_owned()));
        sec_map.insert(stat_name.to_owned(), col);
        col
    }

    fn mark_section_seen(&mut self, module_name: &str, sec_name: &str) {
        let mod_schema = if let Some(existing) = self.modules.get_mut(module_name) {
            existing
        } else {
            self.modules.entry(module_name.to_owned()).or_default()
        };
        match sec_name {
            "stats" => {
                mod_schema.stats.get_or_insert_with(FxHashMap::default);
            }
            "team_zero" => {
                mod_schema.team_zero.get_or_insert_with(FxHashMap::default);
            }
            "team_one" => {
                mod_schema.team_one.get_or_insert_with(FxHashMap::default);
            }
            "player_stats" => {
                mod_schema
                    .player_stats
                    .get_or_insert_with(FxHashMap::default);
            }
            _ => {}
        }
    }
}

struct CompactNumericFrame {
    frame_number: usize,
    time: f32,
    dt: f32,
    seconds_remaining: Option<i32>,
    game_state: Option<i32>,
    ball_has_been_hit: Option<bool>,
    kickoff_countdown_time: Option<i32>,
    gameplay_phase: GameplayPhase,
    is_live_play: bool,
    scalar_values: Vec<(u32, f64)>,
    player_values: Vec<(u32, u16, f64)>,
}

struct SnapshotColumnTransform {
    schema: Arc<Mutex<ColumnarSchema>>,
}

impl FrameTransform for SnapshotColumnTransform {
    type Output = CompactNumericFrame;

    fn transform(
        &mut self,
        _replay_meta: &ReplayMeta,
        frame: StatsSnapshotFrame,
    ) -> SubtrActorResult<Self::Output> {
        let mut schema = self.schema.lock().expect("columnar schema mutex poisoned");
        let mut scalar_values = Vec::new();
        let mut player_values = Vec::new();

        for (mod_name, mod_val) in &frame.modules {
            let Some(mod_obj) = mod_val.as_object() else {
                continue;
            };
            if !schema.modules.contains_key(mod_name.as_str()) {
                schema
                    .modules
                    .insert(mod_name.clone(), ModuleSchema::default());
            }
            for (sec_name, sec_val) in mod_obj {
                match sec_name.as_str() {
                    "stats" | "team_zero" | "team_one" => {
                        schema.mark_section_seen(mod_name, sec_name);
                        let section = match sec_name.as_str() {
                            "stats" => ScalarSection::Stats,
                            "team_zero" => ScalarSection::TeamZero,
                            _ => ScalarSection::TeamOne,
                        };
                        if let Some(stats_obj) = sec_val.as_object() {
                            for (stat_name, stat_val) in stats_obj {
                                if let Some(num) = stat_val.as_f64() {
                                    let col =
                                        schema.resolve_scalar_col(mod_name, section, stat_name);
                                    scalar_values.push((col, num));
                                }
                            }
                        }
                    }
                    "player_stats" => {
                        schema.mark_section_seen(mod_name, sec_name);
                        if let Some(entries) = sec_val.as_array() {
                            for entry in entries {
                                let Some(entry_obj) = entry.as_object() else {
                                    continue;
                                };
                                let Some(player_id) = entry_obj.get("player_id") else {
                                    continue;
                                };
                                let player_idx = schema.resolve_player(player_id);
                                if let Some(stats_obj) =
                                    entry_obj.get("stats").and_then(Value::as_object)
                                {
                                    for (stat_name, stat_val) in stats_obj {
                                        if let Some(num) = stat_val.as_f64() {
                                            let col =
                                                schema.resolve_player_col(mod_name, stat_name);
                                            player_values.push((col, player_idx, num));
                                        }
                                    }
                                }
                            }
                        }
                    }
                    _ => {}
                }
            }
        }

        Ok(CompactNumericFrame {
            frame_number: frame.frame_number,
            time: frame.time,
            dt: frame.dt,
            seconds_remaining: frame.seconds_remaining,
            game_state: frame.game_state,
            ball_has_been_hit: frame.ball_has_been_hit,
            kickoff_countdown_time: frame.kickoff_countdown_time,
            gameplay_phase: frame.gameplay_phase,
            is_live_play: frame.is_live_play,
            scalar_values,
            player_values,
        })
    }
}

pub(crate) struct ColumnarPlayerInfo {
    player_id: Value,
    name: String,
    is_team_0: Option<bool>,
}

pub(crate) struct ColumnarSnapshotData {
    replay_meta: ReplayMeta,
    config: Map<String, Value>,
    modules: Map<String, Value>,
    events: ReplayStatsTimelineEvents,
    players: Vec<ColumnarPlayerInfo>,
    frame_number: Vec<i64>,
    time: Vec<f32>,
    dt: Vec<f32>,
    seconds_remaining: Vec<f64>,
    game_state: Vec<f64>,
    ball_has_been_hit: Vec<f64>,
    kickoff_countdown_time: Vec<f64>,
    gameplay_phase: Vec<GameplayPhase>,
    is_live_play: Vec<bool>,
    modules_seen: BTreeMap<String, (bool, bool, bool, bool)>,
    scalar_columns: Vec<(String, ScalarSection, String, Vec<f64>)>,
    player_columns: Vec<(String, String, Array2<f64>)>,
}

#[allow(clippy::result_large_err)]
fn push_meta_player(
    players: &mut Vec<ColumnarPlayerInfo>,
    player: &PlayerInfo,
    is_team_0: bool,
) -> SubtrActorResult<()> {
    let player_id = serde_json::to_value(&player.remote_id).map_err(|error| {
        SubtrActorError::new(SubtrActorErrorVariant::StatsSerializationError(
            error.to_string(),
        ))
    })?;
    if players
        .iter()
        .any(|existing| existing.player_id == player_id)
    {
        return Ok(());
    }
    players.push(ColumnarPlayerInfo {
        player_id,
        name: player.name.clone(),
        is_team_0: Some(is_team_0),
    });
    Ok(())
}

#[allow(clippy::result_large_err)]
pub(crate) fn collect_columnar_snapshot_data(
    collector: StatsCollector,
    replay: &boxcars::Replay,
) -> SubtrActorResult<ColumnarSnapshotData> {
    let schema = Arc::new(Mutex::new(ColumnarSchema::default()));
    let transform = SnapshotColumnTransform {
        schema: Arc::clone(&schema),
    };
    let captured = collector
        .with_frame_transform(transform)
        .capture_frames()
        .get_captured_data(replay)?;

    let schema = {
        let mut guard = schema.lock().expect("columnar schema mutex poisoned");
        std::mem::take(&mut *guard)
    };

    let mut players = Vec::with_capacity(
        captured.replay_meta.team_zero.len() + captured.replay_meta.team_one.len(),
    );
    for player in &captured.replay_meta.team_zero {
        push_meta_player(&mut players, player, true)?;
    }
    for player in &captured.replay_meta.team_one {
        push_meta_player(&mut players, player, false)?;
    }

    let mut old_to_new_player: Vec<usize> = Vec::with_capacity(schema.player_ids.len());
    for seen_id in &schema.player_ids {
        if let Some(pos) = players
            .iter()
            .position(|existing| &existing.player_id == seen_id)
        {
            old_to_new_player.push(pos);
        } else {
            let new_idx = players.len();
            players.push(ColumnarPlayerInfo {
                player_id: seen_id.clone(),
                name: String::new(),
                is_team_0: None,
            });
            old_to_new_player.push(new_idx);
        }
    }

    let num_frames = captured.frames.len();
    let num_players = players.len();

    let mut frame_number = Vec::with_capacity(num_frames);
    let mut time = Vec::with_capacity(num_frames);
    let mut dt = Vec::with_capacity(num_frames);
    let mut seconds_remaining = Vec::with_capacity(num_frames);
    let mut game_state = Vec::with_capacity(num_frames);
    let mut ball_has_been_hit = Vec::with_capacity(num_frames);
    let mut kickoff_countdown_time = Vec::with_capacity(num_frames);
    let mut gameplay_phase = Vec::with_capacity(num_frames);
    let mut is_live_play = Vec::with_capacity(num_frames);

    let mut scalar_buffers: Vec<Vec<f64>> = (0..schema.scalar_keys.len())
        .map(|_| vec![f64::NAN; num_frames])
        .collect();
    let mut player_buffers: Vec<Array2<f64>> = (0..schema.player_keys.len())
        .map(|_| Array2::from_elem((num_frames, num_players), f64::NAN))
        .collect();

    for (frame_idx, frame) in captured.frames.into_iter().enumerate() {
        frame_number.push(frame.frame_number as i64);
        time.push(frame.time);
        dt.push(frame.dt);
        seconds_remaining.push(frame.seconds_remaining.map_or(f64::NAN, f64::from));
        game_state.push(frame.game_state.map_or(f64::NAN, f64::from));
        ball_has_been_hit.push(match frame.ball_has_been_hit {
            Some(true) => 1.0,
            Some(false) => 0.0,
            None => f64::NAN,
        });
        kickoff_countdown_time.push(frame.kickoff_countdown_time.map_or(f64::NAN, f64::from));
        gameplay_phase.push(frame.gameplay_phase);
        is_live_play.push(frame.is_live_play);

        for (col_idx, value) in frame.scalar_values {
            scalar_buffers[col_idx as usize][frame_idx] = value;
        }
        for (col_idx, old_player_idx, value) in frame.player_values {
            let player_idx = old_to_new_player[old_player_idx as usize];
            player_buffers[col_idx as usize][[frame_idx, player_idx]] = value;
        }
    }

    let scalar_columns = schema
        .scalar_keys
        .into_iter()
        .zip(scalar_buffers)
        .map(|((module_name, section, stat_name), buf)| (module_name, section, stat_name, buf))
        .collect();
    let player_columns = schema
        .player_keys
        .into_iter()
        .zip(player_buffers)
        .map(|((module_name, stat_name), buf)| (module_name, stat_name, buf))
        .collect();

    let modules_seen = schema
        .modules
        .into_iter()
        .map(|(name, m)| {
            (
                name,
                (
                    m.stats.is_some(),
                    m.team_zero.is_some(),
                    m.team_one.is_some(),
                    m.player_stats.is_some(),
                ),
            )
        })
        .collect();

    Ok(ColumnarSnapshotData {
        replay_meta: captured.replay_meta,
        config: captured.config,
        modules: captured.modules,
        events: captured.events,
        players,
        frame_number,
        time,
        dt,
        seconds_remaining,
        game_state,
        ball_has_been_hit,
        kickoff_countdown_time,
        gameplay_phase,
        is_live_play,
        modules_seen,
        scalar_columns,
        player_columns,
    })
}

pub(crate) fn columnar_snapshot_data_to_py<'py>(
    py: Python<'py>,
    data: ColumnarSnapshotData,
) -> PyResult<Py<PyAny>> {
    let _gc_guard = PyGcGuard::disable(py)?;
    let mut cache = PyObjectCache::new(py);
    let ColumnarSnapshotData {
        replay_meta,
        config,
        modules,
        events,
        players,
        frame_number,
        time,
        dt,
        seconds_remaining,
        game_state,
        ball_has_been_hit,
        kickoff_countdown_time,
        gameplay_phase,
        is_live_play,
        modules_seen,
        scalar_columns,
        player_columns,
    } = data;

    let root = PyDict::new(py);
    let key_replay_meta = cache.intern_static_str("replay_meta");
    root.set_item(
        key_replay_meta,
        serialize_with_cache(py, &mut cache, &replay_meta)?,
    )?;
    let key_config = cache.intern_static_str("config");
    root.set_item(key_config, serialize_with_cache(py, &mut cache, &config)?)?;
    let key_modules = cache.intern_static_str("modules");
    root.set_item(key_modules, serialize_with_cache(py, &mut cache, &modules)?)?;
    py.detach(|| drop((replay_meta, config, modules)));

    let key_events = cache.intern_static_str("events");
    let py_events = serialize_timeline_events_chunked(py, &mut cache, events)?;
    root.set_item(key_events, py_events)?;

    let py_players = PyList::empty(py);
    for player in &players {
        let p_dict = PyDict::new(py);
        let k_pid = cache.intern_static_str("player_id");
        p_dict.set_item(
            k_pid,
            serialize_with_cache(py, &mut cache, &player.player_id)?,
        )?;
        let k_name = cache.intern_static_str("name");
        p_dict.set_item(k_name, cache.intern_str(&player.name))?;
        let k_team = cache.intern_static_str("is_team_0");
        p_dict.set_item(
            k_team,
            serialize_with_cache(py, &mut cache, &player.is_team_0)?,
        )?;
        py_players.append(p_dict)?;
    }
    py.detach(|| drop(players));
    let key_players = cache.intern_static_str("players");
    root.set_item(key_players, py_players)?;

    let frames_dict = PyDict::new(py);
    frames_dict.set_item(
        cache.intern_static_str("frame_number"),
        frame_number.into_pyarray(py),
    )?;
    frames_dict.set_item(cache.intern_static_str("time"), time.into_pyarray(py))?;
    frames_dict.set_item(cache.intern_static_str("dt"), dt.into_pyarray(py))?;
    frames_dict.set_item(
        cache.intern_static_str("seconds_remaining"),
        seconds_remaining.into_pyarray(py),
    )?;
    frames_dict.set_item(
        cache.intern_static_str("game_state"),
        game_state.into_pyarray(py),
    )?;
    frames_dict.set_item(
        cache.intern_static_str("ball_has_been_hit"),
        ball_has_been_hit.into_pyarray(py),
    )?;
    frames_dict.set_item(
        cache.intern_static_str("kickoff_countdown_time"),
        kickoff_countdown_time.into_pyarray(py),
    )?;
    let py_gameplay_phase = serialize_with_cache(py, &mut cache, &gameplay_phase)?;
    py.detach(|| drop(gameplay_phase));
    frames_dict.set_item(cache.intern_static_str("gameplay_phase"), py_gameplay_phase)?;
    frames_dict.set_item(
        cache.intern_static_str("is_live_play"),
        is_live_play.into_pyarray(py),
    )?;

    let modules_dict = PyDict::new(py);
    let mut mod_dicts: BTreeMap<String, Bound<'py, PyDict>> = BTreeMap::new();
    for (mod_name, &(has_stats, has_t0, has_t1, has_players)) in &modules_seen {
        let mod_dict = PyDict::new(py);
        if has_stats {
            mod_dict.set_item(cache.intern_static_str("stats"), PyDict::new(py))?;
        }
        if has_t0 {
            mod_dict.set_item(cache.intern_static_str("team_zero"), PyDict::new(py))?;
        }
        if has_t1 {
            mod_dict.set_item(cache.intern_static_str("team_one"), PyDict::new(py))?;
        }
        if has_players {
            mod_dict.set_item(cache.intern_static_str("player_stats"), PyDict::new(py))?;
        }
        modules_dict.set_item(cache.intern_str(mod_name), &mod_dict)?;
        mod_dicts.insert(mod_name.clone(), mod_dict);
    }

    for (mod_name, section, stat_name, buf) in scalar_columns {
        if let Some(mod_dict) = mod_dicts.get(&mod_name)
            && let Some(sec_obj) = mod_dict.get_item(section.as_str())?
        {
            let sec_dict = sec_obj.cast::<PyDict>()?;
            sec_dict.set_item(cache.intern_str(&stat_name), buf.into_pyarray(py))?;
        }
    }

    for (mod_name, stat_name, buf) in player_columns {
        if let Some(mod_dict) = mod_dicts.get(&mod_name)
            && let Some(sec_obj) = mod_dict.get_item("player_stats")?
        {
            let sec_dict = sec_obj.cast::<PyDict>()?;
            sec_dict.set_item(cache.intern_str(&stat_name), buf.into_pyarray(py))?;
        }
    }

    frames_dict.set_item(cache.intern_static_str("modules"), modules_dict)?;
    root.set_item(cache.intern_static_str("frames"), frames_dict)?;

    Ok(root.into_any().unbind())
}
