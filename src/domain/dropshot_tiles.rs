//! Dropshot's breakable floor.
//!
//! The floor of Core 707 is 140 hexagonal tiles, 70 per team. A replay reports
//! each tile's damage state by the name of its level actor but not where that
//! actor is, so the layout lives here. Positions were recovered from the ball
//! positions replays report for direct hits and the tiles each hit spread to.

use std::sync::LazyLock;

use serde::Serialize;

/// Distance between the centers of neighboring tiles in a row.
pub const DROPSHOT_TILE_SPACING_X: f32 = 768.0;
/// Distance between rows of tiles.
pub const DROPSHOT_TILE_ROW_SPACING_Y: f32 = 665.1;
/// Distance from midfield to the centers of the first row of tiles.
pub const DROPSHOT_TILE_FIRST_ROW_Y: f32 = 127.9;
/// Distance from a tile's center to the corners pointing at the end walls.
pub const DROPSHOT_TILE_CIRCUMRADIUS: f32 = DROPSHOT_TILE_ROW_SPACING_Y / 1.5;

const TILE_ACTOR_NAME_PREFIX: &str = "BreakOutActor_Platform_TA_";

/// Level actor numbers of the tiles on team zero's (negative y) half: rows
/// from midfield outward, each in order of increasing x.
const TEAM_ZERO_TILE_ROWS: [&[u16]; 7] = [
    &[92, 9, 23, 22, 21, 20, 169, 1, 14, 16, 17, 97, 42],
    &[93, 25, 183, 182, 181, 180, 191, 190, 189, 188, 98, 101],
    &[29, 197, 196, 195, 193, 192, 199, 202, 203, 204, 99],
    &[142, 141, 140, 139, 138, 146, 145, 144, 143, 213],
    &[151, 150, 149, 148, 147, 152, 153, 154, 155],
    &[209, 208, 207, 206, 217, 216, 215, 214],
    &[173, 220, 219, 218, 221, 222, 178],
];

/// Level actor numbers of the tiles on team one's (positive y) half, in the
/// same order.
const TEAM_ONE_TILE_ROWS: [&[u16]; 7] = [
    &[90, 4, 13, 12, 11, 10, 227, 18, 27, 28, 31, 94, 32],
    &[91, 5, 41, 43, 44, 45, 33, 34, 35, 36, 95, 100],
    &[6, 56, 55, 54, 53, 46, 47, 48, 50, 51, 96],
    &[65, 107, 108, 109, 110, 102, 103, 104, 105, 106],
    &[119, 118, 117, 116, 111, 112, 113, 114, 115],
    &[66, 67, 68, 69, 58, 59, 60, 61],
    &[78, 77, 76, 70, 71, 72, 73],
];

/// One tile of the Dropshot floor.
///
/// Tiles are hexagons with corners toward the end walls, laid out in rows that
/// shorten by one tile toward each end wall. The first row of each half is cut
/// off at midfield.
#[derive(Debug, Clone, PartialEq, Serialize, ts_rs::TS)]
#[ts(export)]
pub struct DropshotTile {
    /// The `N` of the tile's level actor, `BreakOutActor_Platform_TA_N`
    pub actor_number: u16,
    pub x: f32,
    pub y: f32,
    /// Whether the tile is part of the floor team zero defends
    pub team_is_team_0: bool,
    /// The tile's corners as `[x, y]`, counter-clockwise
    pub outline: Vec<[f32; 2]>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, ts_rs::TS)]
#[ts(export)]
pub enum DropshotTileState {
    Intact,
    Damaged,
    /// Open: a ball that falls through scores
    Destroyed,
}

impl DropshotTileState {
    pub(crate) fn from_replay_value(value: u8) -> Option<Self> {
        match value {
            0 => Some(Self::Intact),
            1 => Some(Self::Damaged),
            2 => Some(Self::Destroyed),
            _ => None,
        }
    }
}

/// A change of one tile's state, including the repairs after a goal.
#[derive(Debug, Clone, PartialEq, Serialize, ts_rs::TS)]
#[ts(export)]
pub struct DropshotTileEvent {
    pub time: f32,
    pub frame: usize,
    /// Index into [`DropshotFloor::tiles`]
    pub tile: usize,
    pub state: DropshotTileState,
}

/// The Dropshot floor and what happened to it over a replay. Every tile starts
/// intact.
#[derive(Debug, Clone, PartialEq, Serialize, ts_rs::TS)]
#[ts(export)]
pub struct DropshotFloor {
    pub tiles: Vec<DropshotTile>,
    pub tile_events: Vec<DropshotTileEvent>,
}

impl DropshotFloor {
    pub fn new(tile_events: Vec<DropshotTileEvent>) -> Self {
        Self {
            tiles: DROPSHOT_TILES.clone(),
            tile_events,
        }
    }
}

/// A tile's hexagon, cut off at midfield where it would cross into the other
/// team's half.
fn tile_outline(x: f32, y: f32) -> Vec<[f32; 2]> {
    let half_width = DROPSHOT_TILE_SPACING_X / 2.0;
    let radius = DROPSHOT_TILE_CIRCUMRADIUS;
    let hexagon = [
        [x, y + radius],
        [x - half_width, y + radius / 2.0],
        [x - half_width, y - radius / 2.0],
        [x, y - radius],
        [x + half_width, y - radius / 2.0],
        [x + half_width, y + radius / 2.0],
    ];
    let side = y.signum();
    let mut outline = Vec::with_capacity(hexagon.len());
    for (index, corner) in hexagon.iter().enumerate() {
        let next = hexagon[(index + 1) % hexagon.len()];
        let inside = corner[1] * side >= 0.0;
        if inside {
            outline.push(*corner);
        }
        if inside != (next[1] * side >= 0.0) {
            let t = corner[1] / (corner[1] - next[1]);
            outline.push([corner[0] + (next[0] - corner[0]) * t, 0.0]);
        }
    }
    outline
}

fn build_dropshot_tiles() -> Vec<DropshotTile> {
    let mut tiles = Vec::new();
    for (team_is_team_0, rows) in [(true, &TEAM_ZERO_TILE_ROWS), (false, &TEAM_ONE_TILE_ROWS)] {
        let side = if team_is_team_0 { -1.0 } else { 1.0 };
        for (row, actor_numbers) in rows.iter().enumerate() {
            let first_x = -DROPSHOT_TILE_SPACING_X * (actor_numbers.len() - 1) as f32 / 2.0;
            for (column, actor_number) in actor_numbers.iter().enumerate() {
                let x = first_x + DROPSHOT_TILE_SPACING_X * column as f32;
                let y =
                    side * (DROPSHOT_TILE_FIRST_ROW_Y + DROPSHOT_TILE_ROW_SPACING_Y * row as f32);
                tiles.push(DropshotTile {
                    actor_number: *actor_number,
                    x,
                    y,
                    team_is_team_0,
                    outline: tile_outline(x, y),
                });
            }
        }
    }
    tiles
}

/// The tiles of the Dropshot floor: team zero's, then team one's.
pub static DROPSHOT_TILES: LazyLock<Vec<DropshotTile>> = LazyLock::new(build_dropshot_tiles);

/// The index in [`DROPSHOT_TILES`] of the tile a level actor name belongs to.
pub fn dropshot_tile_index_for_actor_name(actor_name: &str) -> Option<usize> {
    let actor_number: u16 = actor_name
        .strip_prefix(TILE_ACTOR_NAME_PREFIX)?
        .parse()
        .ok()?;
    DROPSHOT_TILES
        .iter()
        .position(|tile| tile.actor_number == actor_number)
}

#[cfg(test)]
#[path = "dropshot_tiles_tests.rs"]
mod tests;
