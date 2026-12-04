use super::*;
use subtr_actor::stats::analysis_graph::{
    AnalysisNodeCollector, StatsProjectionState, graph_with_builtin_analysis_nodes,
};
use subtr_actor::{
    BoostCalculator, Collector, FlickCalculator, PlayerId, PlayerPossessionCalculator,
    ProcessorView, ReplayProcessor, TimeAdvance,
};

#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct ReplayPlayerStats {
    pub(crate) activity: SaPlayerActivityStats,
    pub(crate) boost: Option<SaBoostStats>,
    pub(crate) flick: SaFlickStats,
    pub(crate) pinch: SaPinchStats,
}

/// A replay's cumulative stats at every frame, computed with the same graph
/// state and conversions the live engine reads, so the stats panel shows the
/// same numbers in replays as in live matches.
pub struct SaReplayStats {
    pub(crate) times: Vec<f32>,
    /// `times.len()` rows of `player_count` entries, in replay-meta player order.
    players: Vec<ReplayPlayerStats>,
    teams: Vec<SaTeamActivityStats>,
    pub(crate) player_count: usize,
}

impl SaReplayStats {
    fn row_at(&self, replay_time: f32) -> Option<usize> {
        let after = self
            .times
            .partition_point(|time| *time <= replay_time + f32::EPSILON);
        (!self.times.is_empty()).then(|| after.saturating_sub(1))
    }

    pub(crate) fn player_at(
        &self,
        replay_time: f32,
        player_index: u32,
    ) -> Option<ReplayPlayerStats> {
        let player_index = player_index as usize;
        if player_index >= self.player_count {
            return None;
        }
        let row = self.row_at(replay_time)?;
        self.players
            .get(row * self.player_count + player_index)
            .copied()
    }

    pub(crate) fn team_at(&self, replay_time: f32) -> Option<SaTeamActivityStats> {
        self.teams.get(self.row_at(replay_time)?).copied()
    }
}

struct ReplayStatsCollector {
    inner: AnalysisNodeCollector,
    times: Vec<f32>,
    /// Players in first-seen order; rows index into this until `finish_replay`.
    seen_players: Vec<PlayerId>,
    rows: Vec<Vec<ReplayPlayerStats>>,
    teams: Vec<SaTeamActivityStats>,
    final_order: Vec<PlayerId>,
}

impl ReplayStatsCollector {
    fn new() -> SubtrActorResult<Self> {
        let graph =
            graph_with_builtin_analysis_nodes(["stats_projection", "player_possession", "boost"])?;
        Ok(Self {
            inner: AnalysisNodeCollector::new(graph),
            times: Vec::new(),
            seen_players: Vec::new(),
            rows: Vec::new(),
            teams: Vec::new(),
            final_order: Vec::new(),
        })
    }

    fn into_stats(self) -> SaReplayStats {
        let columns: Vec<Option<usize>> = self
            .final_order
            .iter()
            .map(|id| self.seen_players.iter().position(|seen| seen == id))
            .collect();
        let players = self
            .rows
            .iter()
            .flat_map(|row| {
                columns.iter().map(|column| {
                    column
                        .and_then(|column| row.get(column).copied())
                        .unwrap_or_default()
                })
            })
            .collect();
        SaReplayStats {
            times: self.times,
            players,
            teams: self.teams,
            player_count: columns.len(),
        }
    }
}

impl Collector for ReplayStatsCollector {
    fn process_frame(
        &mut self,
        processor: &dyn ProcessorView,
        frame: &boxcars::Frame,
        frame_number: usize,
        current_time: f32,
    ) -> SubtrActorResult<TimeAdvance> {
        let advance = self
            .inner
            .process_frame(processor, frame, frame_number, current_time)?;
        for id in processor.iter_player_ids_in_order() {
            if !self.seen_players.contains(id) {
                self.seen_players.push(id.clone());
            }
        }
        let graph = self.inner.graph();
        if let Some(projection) = graph.state::<StatsProjectionState>() {
            let possession = graph.state::<PlayerPossessionCalculator>();
            let boost = graph.state::<BoostCalculator>();
            let flick = graph.state::<FlickCalculator>();
            self.rows.push(
                self.seen_players
                    .iter()
                    .map(|id| ReplayPlayerStats {
                        activity: player_activity_snapshot(projection, possession, id),
                        boost: boost.and_then(|boost| boost_stats_snapshot(boost, id)),
                        flick: flick_stats_snapshot(projection, flick, id),
                        pinch: pinch_stats_snapshot(projection, id),
                    })
                    .collect(),
            );
            self.teams.push(team_activity_snapshot(projection));
            self.times.push(current_time);
        }
        Ok(advance)
    }

    fn finish_replay(&mut self, processor: &dyn ProcessorView) -> SubtrActorResult<()> {
        self.inner.finish_replay(processor)?;
        self.final_order = processor
            .get_replay_meta()?
            .player_order()
            .map(|player| player.remote_id.clone())
            .collect();
        Ok(())
    }
}

pub(crate) fn build_replay_stats_from_replay(
    replay: &boxcars::Replay,
) -> SubtrActorResult<SaReplayStats> {
    let mut collector = ReplayStatsCollector::new()?;
    ReplayProcessor::new(replay)?.process(&mut collector)?;
    Ok(collector.into_stats())
}

pub(crate) fn build_replay_stats(replay_bytes: &[u8]) -> SubtrActorResult<SaReplayStats> {
    let replay = parse_replay_bytes(replay_bytes)?;
    build_replay_stats_from_replay(&replay)
}

/// Builds a replay's per-frame cumulative stats (touches, possession,
/// positioning, boost). Takes seconds; call it off the game thread.
///
/// Returns null on failure. The handle must be destroyed with
/// `subtr_actor_bakkesmod_replay_stats_destroy`.
///
/// # Safety
/// `replay_path` must be null or a valid nul-terminated string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn subtr_actor_bakkesmod_replay_stats_create(
    replay_path: *const c_char,
) -> *mut SaReplayStats {
    crate::ffi_guard(ptr::null_mut(), || {
        let Some(path) = (unsafe { raw_c_str(replay_path) }).and_then(|path| path.to_str().ok())
        else {
            return ptr::null_mut();
        };
        let Ok(bytes) = std::fs::read(path) else {
            return ptr::null_mut();
        };
        match build_replay_stats(&bytes) {
            Ok(stats) => Box::into_raw(Box::new(stats)),
            Err(_) => ptr::null_mut(),
        }
    })
}

/// Destroys a handle from `subtr_actor_bakkesmod_replay_stats_create`.
///
/// # Safety
/// `stats` must be null or a handle that has not been destroyed yet.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn subtr_actor_bakkesmod_replay_stats_destroy(stats: *mut SaReplayStats) {
    crate::ffi_guard((), || unsafe { drop_raw_box(stats) })
}

/// Copies a replay player's cumulative touches, possessions, and positioning
/// as of `replay_time`. `player_index` uses the replay annotation player indices.
///
/// # Safety
/// `stats` must be null or a valid handle. `out_stats` must be null or point
/// to writable storage for one `SaPlayerActivityStats`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn subtr_actor_bakkesmod_read_replay_player_activity_stats(
    stats: *const SaReplayStats,
    replay_time: f32,
    player_index: u32,
    out_stats: *mut SaPlayerActivityStats,
) -> u8 {
    crate::ffi_guard(0, || {
        let Some(player) = (unsafe { raw_ref(stats) })
            .and_then(|stats| stats.player_at(replay_time, player_index))
        else {
            return 0;
        };
        u8::from(unsafe { write_one(out_stats, player.activity) })
    })
}

/// Copies a replay's team possession and ball thirds as of `replay_time`.
///
/// # Safety
/// `stats` must be null or a valid handle. `out_stats` must be null or point
/// to writable storage for one `SaTeamActivityStats`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn subtr_actor_bakkesmod_read_replay_team_activity_stats(
    stats: *const SaReplayStats,
    replay_time: f32,
    out_stats: *mut SaTeamActivityStats,
) -> u8 {
    crate::ffi_guard(0, || {
        let Some(team) = (unsafe { raw_ref(stats) }).and_then(|stats| stats.team_at(replay_time))
        else {
            return 0;
        };
        u8::from(unsafe { write_one(out_stats, team) })
    })
}

/// Copies a replay player's cumulative boost stats as of `replay_time`.
/// Returns zero without writing before the player has boost stats.
///
/// # Safety
/// `stats` must be null or a valid handle. `out_stats` must be null or point
/// to writable storage for one `SaBoostStats`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn subtr_actor_bakkesmod_read_replay_boost_stats(
    stats: *const SaReplayStats,
    replay_time: f32,
    player_index: u32,
    out_stats: *mut SaBoostStats,
) -> u8 {
    crate::ffi_guard(0, || {
        let Some(boost) = (unsafe { raw_ref(stats) })
            .and_then(|stats| stats.player_at(replay_time, player_index))
            .and_then(|player| player.boost)
        else {
            return 0;
        };
        u8::from(unsafe { write_one(out_stats, boost) })
    })
}

/// Copies a replay player's cumulative flick stats as of `replay_time`.
/// `player_index` uses the replay annotation player indices.
///
/// # Safety
/// `stats` must be null or a valid handle. `out_stats` must be null or point
/// to writable storage for one `SaFlickStats`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn subtr_actor_bakkesmod_read_replay_flick_stats(
    stats: *const SaReplayStats,
    replay_time: f32,
    player_index: u32,
    out_stats: *mut SaFlickStats,
) -> u8 {
    crate::ffi_guard(0, || {
        let Some(player) = (unsafe { raw_ref(stats) })
            .and_then(|stats| stats.player_at(replay_time, player_index))
        else {
            return 0;
        };
        u8::from(unsafe { write_one(out_stats, player.flick) })
    })
}

/// Copies a replay player's cumulative pinch stats as of `replay_time`.
/// `player_index` uses the replay annotation player indices.
///
/// # Safety
/// `stats` must be null or a valid handle. `out_stats` must be null or point
/// to writable storage for one `SaPinchStats`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn subtr_actor_bakkesmod_read_replay_pinch_stats(
    stats: *const SaReplayStats,
    replay_time: f32,
    player_index: u32,
    out_stats: *mut SaPinchStats,
) -> u8 {
    crate::ffi_guard(0, || {
        let Some(player) = (unsafe { raw_ref(stats) })
            .and_then(|stats| stats.player_at(replay_time, player_index))
        else {
            return 0;
        };
        u8::from(unsafe { write_one(out_stats, player.pinch) })
    })
}
