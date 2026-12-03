use super::*;

pub const PLAYER_GROUND_Z_THRESHOLD: f32 = 20.0;
pub const PLAYER_HIGH_AIR_Z_THRESHOLD: f32 = 642.775 + BALL_RADIUS_Z;

/// Vertical band a player occupies (ground, low air, high air).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlayerVerticalBand {
    Ground,
    LowAir,
    HighAir,
}

pub const ALL_PLAYER_VERTICAL_BANDS: [PlayerVerticalBand; 3] = [
    PlayerVerticalBand::Ground,
    PlayerVerticalBand::LowAir,
    PlayerVerticalBand::HighAir,
];

impl PlayerVerticalBand {
    pub fn from_height(height: f32) -> Self {
        if height <= PLAYER_GROUND_Z_THRESHOLD {
            Self::Ground
        } else if height >= PLAYER_HIGH_AIR_Z_THRESHOLD {
            Self::HighAir
        } else {
            Self::LowAir
        }
    }

    pub fn as_label(self) -> StatLabel {
        let value = match self {
            Self::Ground => "ground",
            Self::LowAir => "low_air",
            Self::HighAir => "high_air",
        };
        StatLabel::new("height_band", value)
    }

    pub fn is_grounded(self) -> bool {
        matches!(self, Self::Ground)
    }

    pub fn is_airborne(self) -> bool {
        !self.is_grounded()
    }

    pub fn is_high_air(self) -> bool {
        matches!(self, Self::HighAir)
    }
}

/// A sampled per-player vertical-state measurement.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PlayerVerticalSample {
    pub height: f32,
    pub band: PlayerVerticalBand,
}

impl PlayerVerticalSample {
    pub fn from_height(height: f32) -> Self {
        Self {
            height,
            band: PlayerVerticalBand::from_height(height),
        }
    }
}

/// Per-player airborne/vertical state.
#[derive(Debug, Clone, Default)]
pub struct PlayerVerticalState {
    pub players: HashMap<PlayerId, PlayerVerticalSample>,
}

impl PlayerVerticalState {
    pub fn sample(&self, player_id: &PlayerId) -> Option<&PlayerVerticalSample> {
        self.players.get(player_id)
    }

    pub fn band_for_player(&self, player_id: &PlayerId) -> Option<PlayerVerticalBand> {
        self.sample(player_id).map(|sample| sample.band)
    }

    pub fn is_grounded(&self, player_id: &PlayerId) -> bool {
        self.band_for_player(player_id)
            .is_some_and(PlayerVerticalBand::is_grounded)
    }
}

/// Tracks per-player airborne/vertical state relative to the arena floor.
#[derive(Default)]
pub struct PlayerVerticalStateCalculator {
    arena: ArenaGeometry,
}

impl PlayerVerticalStateCalculator {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn set_arena_geometry(&mut self, arena: ArenaGeometry) {
        self.arena = arena;
    }

    pub fn update(&mut self, players: &PlayerFrameState) -> PlayerVerticalState {
        let players = players
            .players
            .iter()
            .filter_map(|player| {
                let height = self.arena.height_above_floor(player.position()?);
                Some((
                    player.player_id.clone(),
                    PlayerVerticalSample::from_height(height),
                ))
            })
            .collect();

        PlayerVerticalState { players }
    }
}

#[cfg(test)]
#[path = "player_vertical_state_tests.rs"]
mod tests;
