use crate::*;

use super::{BallSample, DemoEventSample, PlayerSample};

/// Per-frame timing and index metadata.
#[derive(Debug, Clone, Default)]
pub struct FrameInfo {
    pub frame_number: usize,
    pub time: f32,
    pub dt: f32,
    pub seconds_remaining: Option<i32>,
}

/// Per-frame gameplay state such as game phase and ball-hit flags.
#[derive(Debug, Clone, Default)]
pub struct GameplayState {
    pub game_state: Option<i32>,
    pub ball_has_been_hit: Option<bool>,
    pub kickoff_countdown_time: Option<i32>,
    pub team_zero_score: Option<i32>,
    pub team_one_score: Option<i32>,
    pub possession_team_is_team_0: Option<bool>,
    pub scored_on_team_is_team_0: Option<bool>,
    pub current_in_game_team_player_counts: [usize; 2],
}

impl GameplayState {
    pub fn is_live_play(&self) -> bool {
        !self.kickoff_phase_active() && self.game_state != Some(GAME_STATE_GOAL_SCORED_REPLAY)
    }

    pub fn current_score(&self) -> Option<(i32, i32)> {
        Some((self.team_zero_score?, self.team_one_score?))
    }

    pub fn kickoff_countdown_active(&self) -> bool {
        self.kickoff_countdown_time
            .is_some_and(|time| (1..=3).contains(&time))
            || (self.game_state == Some(GAME_STATE_KICKOFF_COUNTDOWN)
                && self.kickoff_countdown_time.is_none())
    }

    pub fn kickoff_phase_active(&self) -> bool {
        self.game_state != Some(GAME_STATE_GOAL_SCORED_REPLAY)
            && (self.kickoff_countdown_active() || self.ball_has_been_hit == Some(false))
    }

    pub fn current_in_game_team_player_count(&self, is_team_0: bool) -> usize {
        self.current_in_game_team_player_counts[usize::from(!is_team_0)]
    }
}

/// Per-frame ball state (present with position/velocity, or absent).
#[derive(Debug, Clone, Default)]
pub enum BallFrameState {
    #[default]
    Missing,
    Present(BallSample),
}

impl BallFrameState {
    pub fn sample(&self) -> Option<&BallSample> {
        match self {
            Self::Missing => None,
            Self::Present(ball) => Some(ball),
        }
    }

    pub fn into_sample(self) -> Option<BallSample> {
        match self {
            Self::Missing => None,
            Self::Present(ball) => Some(ball),
        }
    }

    pub fn position(&self) -> Option<glam::Vec3> {
        self.sample().map(BallSample::position)
    }

    pub fn velocity(&self) -> Option<glam::Vec3> {
        self.sample().map(BallSample::velocity)
    }
}

impl From<BallSample> for BallFrameState {
    fn from(ball: BallSample) -> Self {
        Self::Present(ball)
    }
}

impl From<Option<BallSample>> for BallFrameState {
    fn from(ball: Option<BallSample>) -> Self {
        match ball {
            Some(ball) => Self::Present(ball),
            None => Self::Missing,
        }
    }
}

/// Per-frame per-player state (position, velocity, boost, inputs).
#[derive(Debug, Clone, Default)]
pub struct PlayerFrameState {
    pub players: Vec<PlayerSample>,
}

/// Per-player replicated second-jump/dodge action bytes used by stateful feature
/// extraction. These are kept separate from physical player samples so
/// callers constructing synthetic physics fixtures do not need to provide
/// controller-state details.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
pub struct PlayerControlSample {
    pub double_jump_active: bool,
    pub dodge_active: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PlayerControlState {
    pub players: HashMap<PlayerId, PlayerControlSample>,
}

impl PlayerControlState {
    pub fn sample(&self, player_id: &PlayerId) -> PlayerControlSample {
        self.players.get(player_id).copied().unwrap_or_default()
    }
}

impl PlayerFrameState {
    pub fn player(&self, player_id: &PlayerId) -> Option<&PlayerSample> {
        self.players
            .iter()
            .find(|player| &player.player_id == player_id)
    }

    pub fn player_position(&self, player_id: &PlayerId) -> Option<[f32; 3]> {
        self.player(player_id)
            .and_then(PlayerSample::position)
            .map(|position| position.to_array())
    }
}

/// Per-frame discrete game events extracted from the replay.
#[derive(Debug, Clone, Default)]
pub struct FrameEventsState {
    pub active_demos: Vec<DemoEventSample>,
    pub demo_events: Vec<DemolishInfo>,
    pub boost_pad_events: Vec<BoostPadEvent>,
    pub touch_events: Vec<TouchEvent>,
    /// Whether the replay exposes the authoritative refreshed-dodge counter.
    ///
    /// When this is present, flip-reset detection should prefer counter-derived
    /// dodge refreshes and avoid geometry fallback candidates.
    pub dodge_refreshed_counter_available: bool,
    pub dodge_refreshed_events: Vec<DodgeRefreshedEvent>,
    pub player_stat_events: Vec<PlayerStatEvent>,
    pub goal_events: Vec<GoalEvent>,
}

impl FrameEventsState {
    /// Use a named hit's sub-frame timestamp for its sampled contact.
    pub fn reported_touch_time(&self, frame: &FrameInfo, touch: &TouchEvent) -> f32 {
        if touch.player.is_none() || touch.frame != frame.frame_number || touch.time != frame.time {
            return touch.time;
        }
        self.touch_events
            .iter()
            .filter(|report| {
                report.player == touch.player
                    && report.team_is_team_0 == touch.team_is_team_0
                    && report.frame == touch.frame
                    && report.time >= frame.time - frame.dt
                    && report.time < touch.time
            })
            .map(|report| report.time)
            .fold(touch.time, f32::min)
    }
}

pub const GAME_STATE_KICKOFF_COUNTDOWN: i32 = 53;
pub const GAME_STATE_GOAL_SCORED_REPLAY: i32 = 67;

/// Maps a replicated game-state name to its canonical `GAME_STATE_*` code, or
/// `None` for states the stats treat as ordinary play.
pub(crate) fn canonical_game_state(state_name: &str) -> Option<i32> {
    match state_name {
        // Cars are held before the opening countdown just as during it.
        "WaitingForPlayers" | "Countdown" => Some(GAME_STATE_KICKOFF_COUNTDOWN),
        "PostGoalScored" | "ReplayPlayback" => Some(GAME_STATE_GOAL_SCORED_REPLAY),
        _ => None,
    }
}
