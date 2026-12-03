//! The dimensions of the arena a match is played in.
//!
//! Most maps share the standard Soccar collision shape, but a handful of
//! legacy and limited-time arenas are wider, longer or lower. Stat detection
//! reads its walls, ceiling and goal line from [`ArenaGeometry`] so those
//! arenas are judged by their own shape.

use boxcars::HeaderProp;
use serde::Serialize;

use crate::{
    ReplayMeta, STANDARD_ARENA_BACK_WALL_Y, STANDARD_ARENA_CEILING_Z, STANDARD_ARENA_SIDE_WALL_X,
    STANDARD_GOAL_LINE_Y, STANDARD_GOAL_MOUTH_HALF_WIDTH_X, STANDARD_GOAL_MOUTH_HEIGHT_Z,
};

/// Length the standard Soccar 45° corner walls cut off the side and back
/// walls they join.
pub const STANDARD_ARENA_CORNER_CUT: f32 = 1152.0;

/// Distance from the arena origin to the standard Soccar 45° corner walls.
pub const STANDARD_ARENA_CORNER_WALL_OFFSET: f32 = 5702.0;

/// Largest difference from a known arena dimension that still counts as
/// measurement error rather than a different arena.
pub const STANDARD_ARENA_MATCH_TOLERANCE: f32 = 32.0;

const WALL_CONTACT_MIN_Z: f32 = 120.0;
const SIDE_WALL_CONTACT_MARGIN: f32 = 496.0;
const BACK_WALL_CONTACT_MARGIN: f32 = 120.0;
/// Corner counterpart of the side/back wall contact bands, as a distance from
/// the corner wall surface. Cars riding a corner keep their pivot ~17uu off it.
const CORNER_WALL_CONTACT_MAX_DISTANCE: f32 = 120.0;
/// Each corner wall blends into the flat walls through a rounded fillet; the
/// radius is fitted to recorded wall rides (car pivots ~17uu off the surface
/// all the way round).
const CORNER_WALL_FILLET_RADIUS: f32 = 900.0;
/// `tan(22.5°)`: a fillet normal within 22.5° of an axis belongs to that flat
/// wall, otherwise to the corner.
const CORNER_WALL_FILLET_AXIS_RATIO: f32 = 0.414_213_57;
const BACK_WALL_GOAL_MOUTH_MARGIN: f32 = 7.245;
const CEILING_CONTACT_MAX_GAP: f32 = 90.0;
const FIELD_THIRD_BOUNDARY_FRACTION: f32 = 2300.0 / STANDARD_GOAL_LINE_Y;

/// Which of an arena's wall surfaces is nearest a position.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ArenaWall {
    Side,
    Back,
    Corner,
}

/// Flat-surface dimensions of an arena, in unreal units from the origin.
///
/// The walls are flat side walls at `|x| = side_wall_x` and end walls at
/// `|y| = back_wall_y`, joined by flat 45° corner walls on the plane
/// `|x| + |y| = side_wall_x + back_wall_y - corner_cut`.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct ArenaGeometry {
    pub floor_z: f32,
    pub ceiling_z: f32,
    pub side_wall_x: f32,
    pub back_wall_y: f32,
    /// Length each 45° corner wall cuts off the side and back walls it joins.
    pub corner_cut: f32,
    /// Where a team scores. In front of the back wall when the goal is
    /// free-standing.
    pub goal_line_y: f32,
    pub goal_mouth_half_width_x: f32,
    pub goal_mouth_height_z: f32,
}

impl Default for ArenaGeometry {
    fn default() -> Self {
        Self::STANDARD_SOCCAR
    }
}

impl ArenaGeometry {
    pub const STANDARD_SOCCAR: Self = Self {
        floor_z: 0.0,
        ceiling_z: STANDARD_ARENA_CEILING_Z,
        side_wall_x: STANDARD_ARENA_SIDE_WALL_X,
        back_wall_y: STANDARD_ARENA_BACK_WALL_Y,
        corner_cut: STANDARD_ARENA_CORNER_CUT,
        goal_line_y: STANDARD_GOAL_LINE_Y,
        goal_mouth_half_width_x: STANDARD_GOAL_MOUTH_HALF_WIDTH_X,
        goal_mouth_height_z: STANDARD_GOAL_MOUTH_HEIGHT_Z,
    };

    /// Throwback Stadium, from the RLUtilities collision mesh. Its goals stand
    /// in front of the back wall; the goal line is where replays award goals.
    pub const THROWBACK_STADIUM: Self = Self {
        ceiling_z: 2048.0,
        back_wall_y: 6910.0,
        goal_line_y: 4908.0,
        ..Self::STANDARD_SOCCAR
    };

    /// Badlands (the original Wasteland), measured from replays.
    pub const BADLANDS: Self = Self {
        side_wall_x: 4540.0,
        ..Self::STANDARD_SOCCAR
    };

    /// Tokyo Underpass (the original Neo Tokyo), measured from replays.
    pub const TOKYO_UNDERPASS: Self = Self {
        side_wall_x: 4156.0,
        back_wall_y: 5180.0,
        goal_line_y: 5168.0,
        ..Self::STANDARD_SOCCAR
    };

    /// ARCtagon (the original Starbase ARC), measured from replays.
    pub const ARCTAGON: Self = Self {
        side_wall_x: 5120.0,
        corner_cut: 2943.0,
        ..Self::STANDARD_SOCCAR
    };

    /// The geometry of a map known to differ from standard Soccar, by its
    /// replay header `MapName`.
    pub fn for_map_name(map_name: &str) -> Option<Self> {
        match map_name.to_ascii_lowercase().as_str() {
            "throwbackstadium_p" => Some(Self::THROWBACK_STADIUM),
            "wasteland_p" | "wasteland_night_p" => Some(Self::BADLANDS),
            "neotokyo_p" => Some(Self::TOKYO_UNDERPASS),
            "arc_p" => Some(Self::ARCTAGON),
            _ => None,
        }
    }

    /// The geometry for a replay's `MapName` header, standard Soccar when the
    /// map is absent or not known to differ.
    pub fn from_headers(headers: &[(String, HeaderProp)]) -> Self {
        headers
            .iter()
            .find(|(key, _)| key == "MapName")
            .and_then(|(_, value)| value.as_string())
            .and_then(Self::for_map_name)
            .unwrap_or_default()
    }

    pub fn from_replay_meta(meta: &ReplayMeta) -> Self {
        Self::from_headers(&meta.all_headers)
    }

    /// The goal line a team attacks, signed in field coordinates.
    pub fn attacking_goal_line_y(&self, is_team_0: bool) -> f32 {
        if is_team_0 {
            self.goal_line_y
        } else {
            -self.goal_line_y
        }
    }

    /// Distance from midfield to the edge of the defensive and offensive
    /// thirds.
    pub fn field_third_boundary_y(&self) -> f32 {
        self.goal_line_y * FIELD_THIRD_BOUNDARY_FRACTION
    }

    /// Distance from the origin to the 45° corner walls.
    pub fn corner_wall_offset(&self) -> f32 {
        (self.side_wall_x + self.back_wall_y - self.corner_cut) * std::f32::consts::FRAC_1_SQRT_2
    }

    /// Half-width of the gap the goal leaves in the wall it sits in.
    pub fn goal_mouth_reach_x(&self) -> f32 {
        self.goal_mouth_half_width_x + BACK_WALL_GOAL_MOUTH_MARGIN
    }

    /// The wall surface nearest `position`, its horizontal outward normal, and
    /// the distance to it. The distance is negative past the wall (e.g. inside
    /// a goal).
    pub fn nearest_wall(&self, position: glam::Vec3) -> (ArenaWall, glam::Vec3, f32) {
        let folded = glam::Vec2::new(position.x.abs(), position.y.abs());
        let unfold = |normal: glam::Vec2| {
            glam::Vec3::new(
                normal.x * position.x.signum(),
                normal.y * position.y.signum(),
                0.0,
            )
        };
        let corner_abs_sum = self.side_wall_x + self.back_wall_y - self.corner_cut;
        let fillet_inset = (std::f32::consts::SQRT_2 - 1.0) * CORNER_WALL_FILLET_RADIUS;
        let side_fillet_center = glam::Vec2::new(
            self.side_wall_x - CORNER_WALL_FILLET_RADIUS,
            corner_abs_sum - self.side_wall_x - fillet_inset,
        );
        let back_fillet_center = glam::Vec2::new(
            corner_abs_sum - self.back_wall_y - fillet_inset,
            self.back_wall_y - CORNER_WALL_FILLET_RADIUS,
        );
        for (center, toward_side) in [(side_fillet_center, true), (back_fillet_center, false)] {
            let offset = folded - center;
            let in_sector = if toward_side {
                offset.y >= 0.0 && offset.y <= offset.x
            } else {
                offset.x >= 0.0 && offset.x <= offset.y
            };
            let length = offset.length();
            if !in_sector || length <= f32::EPSILON {
                continue;
            }
            let normal = offset / length;
            let wall = if normal.y <= normal.x * CORNER_WALL_FILLET_AXIS_RATIO {
                ArenaWall::Side
            } else if normal.x <= normal.y * CORNER_WALL_FILLET_AXIS_RATIO {
                ArenaWall::Back
            } else {
                ArenaWall::Corner
            };
            return (wall, unfold(normal), CORNER_WALL_FILLET_RADIUS - length);
        }

        let side_distance = self.side_wall_x - folded.x;
        let back_distance = self.back_wall_y - folded.y;
        let corner_distance =
            (corner_abs_sum - folded.x - folded.y) * std::f32::consts::FRAC_1_SQRT_2;
        if corner_distance < side_distance && corner_distance < back_distance {
            (
                ArenaWall::Corner,
                unfold(glam::Vec2::splat(std::f32::consts::FRAC_1_SQRT_2)),
                corner_distance,
            )
        } else if side_distance <= back_distance {
            (ArenaWall::Side, unfold(glam::Vec2::X), side_distance)
        } else {
            (ArenaWall::Back, unfold(glam::Vec2::Y), back_distance)
        }
    }

    /// Whether `position` is within contact distance of a corner wall.
    pub fn is_in_corner_wall_band(&self, position: glam::Vec3) -> bool {
        let (wall, _, distance) = self.nearest_wall(position);
        wall == ArenaWall::Corner && distance <= CORNER_WALL_CONTACT_MAX_DISTANCE
    }

    /// Distance inside the back wall at which a car counts as riding it.
    pub fn back_wall_contact_y(&self) -> f32 {
        self.back_wall_y - BACK_WALL_CONTACT_MARGIN
    }

    /// Whether a car at `position` is high enough and close enough to a wall
    /// to be riding it.
    pub fn is_on_wall(&self, position: glam::Vec3) -> bool {
        let is_side_wall = position.x.abs() >= self.side_wall_x - SIDE_WALL_CONTACT_MARGIN;
        let is_back_wall = position.y.abs() >= self.back_wall_contact_y()
            && position.x.abs() > self.goal_mouth_reach_x();
        position.z >= self.floor_z + WALL_CONTACT_MIN_Z
            && (is_side_wall || is_back_wall || self.is_in_corner_wall_band(position))
    }

    pub fn is_on_ceiling(&self, position: glam::Vec3) -> bool {
        self.ceiling_z - position.z <= CEILING_CONTACT_MAX_GAP
    }
}

#[cfg(test)]
#[path = "arena_geometry_tests.rs"]
mod tests;
