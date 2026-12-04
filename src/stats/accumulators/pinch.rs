use super::*;

/// Per-player accumulated pinch stats. A team pinch counts for both
/// teammates.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, ts_rs::TS)]
#[ts(export)]
pub struct PinchPlayerStats {
    pub count: u32,
    pub floor_count: u32,
    pub wall_count: u32,
    pub ceiling_count: u32,
    pub teammate_count: u32,
    pub total_ball_speed: f32,
    pub fastest_ball_speed: f32,
    pub is_last_pinch: bool,
    pub last_pinch_time: Option<f32>,
    pub last_pinch_frame: Option<usize>,
    pub time_since_last_pinch: Option<f32>,
    pub frames_since_last_pinch: Option<usize>,
}

impl PinchPlayerStats {
    pub fn average_ball_speed(&self) -> f32 {
        if self.count == 0 {
            0.0
        } else {
            self.total_ball_speed / self.count as f32
        }
    }

    fn record(&mut self, event: &PinchEvent, frame: &FrameInfo) {
        self.count += 1;
        match event.surface {
            PinchSurface::Floor => self.floor_count += 1,
            PinchSurface::Wall => self.wall_count += 1,
            PinchSurface::Ceiling => self.ceiling_count += 1,
            PinchSurface::Teammate => self.teammate_count += 1,
        }
        self.total_ball_speed += event.ball_speed;
        self.fastest_ball_speed = self.fastest_ball_speed.max(event.ball_speed);
        self.last_pinch_time = Some(event.time);
        self.last_pinch_frame = Some(event.frame);
        self.time_since_last_pinch = Some((frame.time - event.time).max(0.0));
        self.frames_since_last_pinch = Some(frame.frame_number.saturating_sub(event.frame));
    }
}

/// Per-team accumulated pinch stats.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, ts_rs::TS)]
#[ts(export)]
pub struct PinchTeamStats {
    pub count: u32,
    pub floor_count: u32,
    pub wall_count: u32,
    pub ceiling_count: u32,
    pub teammate_count: u32,
    pub total_ball_speed: f32,
    pub fastest_ball_speed: f32,
}

impl PinchTeamStats {
    pub fn average_ball_speed(&self) -> f32 {
        if self.count == 0 {
            0.0
        } else {
            self.total_ball_speed / self.count as f32
        }
    }
}

/// Accumulates pinch stats over the replay.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct PinchStatsAccumulator {
    player_stats: HashMap<PlayerId, PinchPlayerStats>,
    team_zero_stats: PinchTeamStats,
    team_one_stats: PinchTeamStats,
    current_last_pinch_player: Option<PlayerId>,
}

impl PinchStatsAccumulator {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn player_stats(&self) -> &HashMap<PlayerId, PinchPlayerStats> {
        &self.player_stats
    }

    pub fn team_zero_stats(&self) -> &PinchTeamStats {
        &self.team_zero_stats
    }

    pub fn team_one_stats(&self) -> &PinchTeamStats {
        &self.team_one_stats
    }

    pub fn begin_sample(&mut self, frame: &FrameInfo) {
        for stats in self.player_stats.values_mut() {
            stats.is_last_pinch = false;
            stats.time_since_last_pinch = stats
                .last_pinch_time
                .map(|time| (frame.time - time).max(0.0));
            stats.frames_since_last_pinch = stats
                .last_pinch_frame
                .map(|last_frame| frame.frame_number.saturating_sub(last_frame));
        }
    }

    pub fn apply_event(&mut self, event: &PinchEvent, frame: &FrameInfo) {
        for player in std::iter::once(&event.player).chain(event.teammate.as_ref()) {
            self.player_stats
                .entry(player.clone())
                .or_default()
                .record(event, frame);
        }

        let team_stats = if event.is_team_0 {
            &mut self.team_zero_stats
        } else {
            &mut self.team_one_stats
        };
        team_stats.count += 1;
        match event.surface {
            PinchSurface::Floor => team_stats.floor_count += 1,
            PinchSurface::Wall => team_stats.wall_count += 1,
            PinchSurface::Ceiling => team_stats.ceiling_count += 1,
            PinchSurface::Teammate => team_stats.teammate_count += 1,
        }
        team_stats.total_ball_speed += event.ball_speed;
        team_stats.fastest_ball_speed = team_stats.fastest_ball_speed.max(event.ball_speed);

        self.current_last_pinch_player = Some(event.player.clone());
    }

    pub fn restore_current_last_event_marker(&mut self) {
        if let Some(player_id) = self.current_last_pinch_player.as_ref()
            && let Some(stats) = self.player_stats.get_mut(player_id)
        {
            stats.is_last_pinch = true;
        }
    }

    pub fn reset_current_last_event_marker(&mut self) {
        self.current_last_pinch_player = None;
    }
}
