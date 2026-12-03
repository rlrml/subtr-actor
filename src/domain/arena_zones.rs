//! Field zones of an arena: lengths and widths given on the standard Soccar
//! field, scaled to the arena, and where each team's kickoff spawns are.

use crate::{ArenaGeometry, ArenaGoal, STANDARD_ARENA_SIDE_WALL_X, STANDARD_GOAL_LINE_Y};

/// Bounds that tell a team's five kickoff spawns apart by position, in
/// absolute field coordinates. A spawn is checked against center, then off
/// center, then diagonal.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct KickoffSpawnZones {
    pub center_max_abs_x: f32,
    pub center_min_abs_y: f32,
    pub off_center_max_abs_x: f32,
    pub off_center_min_abs_y: f32,
    pub diagonal_min_abs_x: f32,
    pub diagonal_max_abs_y: f32,
}

impl KickoffSpawnZones {
    /// Spawns at `(0, 4608)`, `(±256, 3840)` and `(±2048, 2560)`.
    pub const STANDARD_SOCCAR: Self = Self {
        center_max_abs_x: 350.0,
        center_min_abs_y: 4300.0,
        off_center_max_abs_x: 900.0,
        off_center_min_abs_y: 3300.0,
        diagonal_min_abs_x: 1500.0,
        diagonal_max_abs_y: 3300.0,
    };

    /// Spawns at `(0, 3200)`, `(±256, 2816)` and `(±1536, 3072)`.
    pub const HOOPS: Self = Self {
        center_max_abs_x: 128.0,
        center_min_abs_y: 3136.0,
        off_center_max_abs_x: 900.0,
        off_center_min_abs_y: 2600.0,
        diagonal_min_abs_x: 1200.0,
        diagonal_max_abs_y: 3300.0,
    };

    /// Spawns at `(0, 4088)`, `(±256, 3576)` and `(±1867, 2379)`.
    pub const DROPSHOT: Self = Self {
        center_max_abs_x: 128.0,
        center_min_abs_y: 3832.0,
        off_center_max_abs_x: 900.0,
        off_center_min_abs_y: 3100.0,
        diagonal_min_abs_x: 1500.0,
        diagonal_max_abs_y: 3100.0,
    };
}

impl ArenaGeometry {
    /// How much longer this arena's field is than standard Soccar's.
    pub fn field_length_scale(&self) -> f32 {
        self.field_half_length_y() / STANDARD_GOAL_LINE_Y
    }

    /// How much wider this arena is than standard Soccar.
    pub fn field_width_scale(&self) -> f32 {
        self.side_wall_x / STANDARD_ARENA_SIDE_WALL_X
    }

    /// A distance along the field's length, given on the standard Soccar
    /// field, scaled to this arena.
    pub fn scale_field_y(&self, standard_y: f32) -> f32 {
        standard_y * self.field_length_scale()
    }

    /// A distance across the field, given on the standard Soccar field,
    /// scaled to this arena.
    pub fn scale_field_x(&self, standard_x: f32) -> f32 {
        standard_x * self.field_width_scale()
    }

    /// Where this arena's kickoff spawns are. Arenas with Soccar goals share
    /// the standard spawns.
    pub fn kickoff_spawn_zones(&self) -> KickoffSpawnZones {
        match self.goal {
            ArenaGoal::Mouth(_) => KickoffSpawnZones::STANDARD_SOCCAR,
            ArenaGoal::Hoop(_) => KickoffSpawnZones::HOOPS,
            ArenaGoal::Floor => KickoffSpawnZones::DROPSHOT,
        }
    }
}

#[cfg(test)]
#[path = "arena_zones_tests.rs"]
mod tests;
