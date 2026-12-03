//! The dimensions of the arena a match is played in.
//!
//! Most maps share the standard Soccar collision shape, but a handful of
//! legacy and limited-time arenas are wider, longer or lower, and Hoops and
//! Dropshot are played in arenas of their own with goals that are not a mouth
//! in the end wall. Stat detection reads its walls, ceiling and goals from
//! [`ArenaGeometry`] so those arenas are judged by their own shape.

use boxcars::HeaderProp;
use serde::Serialize;

use crate::{
    ReplayMeta, STANDARD_ARENA_BACK_WALL_Y, STANDARD_ARENA_CEILING_Z, STANDARD_ARENA_SIDE_WALL_X,
    STANDARD_BALL_GRAVITY_Z, STANDARD_BALL_RADIUS, STANDARD_BALL_RESTITUTION, STANDARD_GOAL_LINE_Y,
    STANDARD_GOAL_MOUTH_HALF_WIDTH_X, STANDARD_GOAL_MOUTH_HEIGHT_Z,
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
/// Contact band as a distance from the wall surface, for the corner walls and
/// the curves either side of them, which the side/back wall bands miss on
/// arenas with wide curves. Cars riding a wall keep their pivot ~17uu off it.
const WALL_CONTACT_MAX_DISTANCE: f32 = 120.0;
/// Radius of the rounding where two standard Soccar walls join, fitted to
/// recorded wall rides (car pivots ~17uu off the surface all the way round).
/// The collision mesh's own rounding is within 30uu of it, at both ends of
/// each corner wall.
pub const STANDARD_ARENA_WALL_JOINT_RADIUS: f32 = 900.0;
/// Radius of the quarter pipe where the standard Soccar walls meet the floor.
pub const STANDARD_ARENA_FLOOR_RAMP_RADIUS: f32 = 256.0;
/// Radius of the curve where the standard Soccar walls meet the ceiling.
pub const STANDARD_ARENA_CEILING_RAMP_RADIUS: f32 = 512.0;
const BACK_WALL_GOAL_MOUTH_MARGIN: f32 = 7.245;
/// Maximum distance behind a goal line at which the goal mouth still cuts an
/// opening into the end wall (free-standing goals like Throwback Stadium stand
/// thousands of units in front of a solid back wall).
pub(crate) const GOAL_MOUTH_IN_END_WALL_TOLERANCE: f32 = 256.0;
const CEILING_CONTACT_MAX_GAP: f32 = 90.0;
const FIELD_THIRD_BOUNDARY_FRACTION: f32 = 2300.0 / STANDARD_GOAL_LINE_Y;
/// A ball dropping toward a hoop counts as entering it once its center is
/// this far above the rim.
const HOOP_ENTRY_HEIGHT_ABOVE_RIM: f32 = STANDARD_BALL_RADIUS * 1.2;

fn is_knockout_map_name(map_name: &str) -> bool {
    map_name
        .get(..3)
        .is_some_and(|prefix| prefix.eq_ignore_ascii_case("ko_"))
}

/// Which of an arena's wall surfaces is nearest a position.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ArenaWall {
    Side,
    Back,
    /// A slanted wall joining a side wall to an end wall. On the Dropshot
    /// hexagon these run all the way to midfield in place of side walls.
    Corner,
}

/// A Soccar goal: an opening in each end wall, or a free-standing frame in
/// front of it.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, ts_rs::TS)]
#[ts(export)]
pub struct ArenaGoalMouth {
    /// Where a team scores. In front of the back wall when the goal is
    /// free-standing.
    pub line_y: f32,
    pub half_width_x: f32,
    pub height_z: f32,
}

impl ArenaGoalMouth {
    /// Half-width of the gap the goal leaves in the wall it sits in.
    pub fn reach_x(&self) -> f32 {
        self.half_width_x + BACK_WALL_GOAL_MOUTH_MARGIN
    }
}

/// A Hoops goal: an elliptical rim in front of each end wall that the ball
/// drops through from above.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, ts_rs::TS)]
#[ts(export)]
pub struct ArenaHoop {
    pub center_y: f32,
    pub half_width_x: f32,
    pub half_depth_y: f32,
    pub rim_z: f32,
}

impl ArenaHoop {
    /// How far outside the rim a point is, as a signed distance along x. A
    /// negative margin is inside.
    fn rim_margin(&self, x: f32, y: f32) -> f32 {
        let depth = (y.abs() - self.center_y) * self.half_width_x / self.half_depth_y;
        x.hypot(depth) - self.half_width_x
    }
}

/// How a team scores in an arena.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, ts_rs::TS)]
#[ts(export)]
pub enum ArenaGoal {
    Mouth(ArenaGoalMouth),
    Hoop(ArenaHoop),
    /// Dropshot: through the floor of the half the opponents defend.
    Floor,
}

/// How an arena's floor height varies across `(x, y)` relative to
/// [`ArenaGeometry::floor_z`].
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, ts_rs::TS)]
#[ts(export)]
pub enum ArenaFloor {
    /// Level floor at `floor_z` everywhere.
    #[default]
    Flat,
    /// Concave banked floor (Badlands): level down the center strip, curving
    /// quadratically upward toward the side walls and slightly earlier near the
    /// ends where the side walls bow inward.
    Banked {
        /// Half-width of the flat center strip at midfield (`y = 0`).
        center_flat_half_width_x: f32,
        /// How much `center_flat_half_width_x` narrows with `y^2` toward the
        /// ends, following the bowed side walls.
        end_narrowing_per_y2: f32,
        /// Quadratic vertical rise per squared unit past the flat center strip.
        curvature: f32,
    },
    /// Raised side shelves (Tokyo Underpass / Labs Underpass): level center
    /// field climbing a steep ramp on each side onto gently banked elevated
    /// shelves that rise further into the corners.
    SideShelves {
        /// `|x|` where the ramp leaves the lower floor.
        ramp_start_x: f32,
        /// `|x|` where the ramp reaches the raised shelf.
        ramp_end_x: f32,
        /// Shelf height at `|x| = ramp_end_x` before the outer slope.
        shelf_base_z: f32,
        /// Gentle upward slope of the shelf per unit past `ramp_end_x`.
        shelf_slope_x: f32,
        /// `|y|` beyond which the shelf climbs further into the corners.
        corner_rise_start_y: f32,
        /// Upward slope of the shelf per unit past `corner_rise_start_y`.
        corner_rise_slope_y: f32,
    },
}

impl ArenaFloor {
    /// Height of the floor surface at `(x, y)` above the arena's base `floor_z`.
    pub fn elevation_at(&self, x: f32, y: f32) -> f32 {
        match *self {
            Self::Flat => 0.0,
            Self::Banked {
                center_flat_half_width_x,
                end_narrowing_per_y2,
                curvature,
            } => {
                let flat_half_x =
                    (center_flat_half_width_x - end_narrowing_per_y2 * y * y).max(0.0);
                let bank_dx = (x.abs() - flat_half_x).max(0.0);
                curvature * bank_dx * bank_dx
            }
            Self::SideShelves {
                ramp_start_x,
                ramp_end_x,
                shelf_base_z,
                shelf_slope_x,
                corner_rise_start_y,
                corner_rise_slope_y,
            } => {
                let abs_x = x.abs();
                if abs_x <= ramp_start_x {
                    return 0.0;
                }
                let shelf_z = shelf_base_z
                    + shelf_slope_x * (abs_x - ramp_end_x).max(0.0)
                    + corner_rise_slope_y * (y.abs() - corner_rise_start_y).max(0.0);
                if abs_x >= ramp_end_x || ramp_end_x <= ramp_start_x {
                    shelf_z
                } else {
                    let t = (abs_x - ramp_start_x) / (ramp_end_x - ramp_start_x);
                    let smooth = t * t * (3.0 - 2.0 * t);
                    shelf_z * smooth
                }
            }
        }
    }
}

/// Symmetric pair of vertical triangular pillars mirrored across `x = 0`
/// (Rocket Labs Pillars). In `+x`, each pillar spans from its flat inner face
/// at `x = inner_x` (`|y| <= half_length_y`) to its outer apex at `(outer_x, 0)`.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, ts_rs::TS)]
#[ts(export)]
pub struct ArenaPillars {
    pub inner_x: f32,
    pub outer_x: f32,
    pub half_length_y: f32,
}

impl ArenaPillars {
    /// Horizontal outward normal (pointing into the pillar, away from the
    /// playable field) and signed distance from `position` to the nearest
    /// pillar wall.
    fn nearest_surface(&self, position: glam::Vec3) -> (glam::Vec3, f32) {
        let p = glam::Vec2::new(position.x.abs(), position.y.abs());
        let b = glam::Vec2::new(self.inner_x, self.half_length_y);
        let c = glam::Vec2::new(self.outer_x, 0.0);

        // Outward normal of slanted face BC (pointing into the playable field).
        let slant_field_normal = glam::Vec2::new(self.half_length_y, self.outer_x - self.inner_x)
            .try_normalize()
            .unwrap_or(glam::Vec2::X);
        let inside = p.x >= self.inner_x && (p - c).dot(slant_field_normal) <= 0.0;

        let closest_inner = glam::Vec2::new(self.inner_x, p.y.clamp(0.0, self.half_length_y));
        let d_inner = p.distance(closest_inner);

        let edge = c - b;
        let edge_len_sq = edge.length_squared();
        let t = if edge_len_sq > f32::EPSILON {
            ((p - b).dot(edge) / edge_len_sq).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let closest_slant = b + edge * t;
        let d_slant = p.distance(closest_slant);

        let (closest, dist_mag, fallback_into_pillar) = if d_inner <= d_slant {
            (closest_inner, d_inner, glam::Vec2::X)
        } else {
            (closest_slant, d_slant, -slant_field_normal)
        };

        let into_pillar = if dist_mag > f32::EPSILON {
            let dir = (closest - p) / dist_mag;
            if inside { -dir } else { dir }
        } else {
            fallback_into_pillar
        };
        let signed_distance = if inside { -dist_mag } else { dist_mag };
        let normal = glam::Vec3::new(
            into_pillar.x * position.x.signum(),
            into_pillar.y * position.y.signum(),
            0.0,
        );
        (normal, signed_distance)
    }
}

/// The shape of an arena, in unreal units from the origin.
///
/// The walls are flat side walls at `|x| = side_wall_x` and end walls at
/// `|y| = back_wall_y`, joined by flat corner walls that run from
/// `(side_wall_x, back_wall_y - corner_cut_y)` to
/// `(side_wall_x - corner_cut_x, back_wall_y)` in each quadrant. Walls round
/// into each other, and curve into the floor and the ceiling; those radii are
/// taken from each arena's collision mesh.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, ts_rs::TS)]
#[ts(export)]
pub struct ArenaGeometry {
    pub floor_z: f32,
    pub ceiling_z: f32,
    pub side_wall_x: f32,
    pub back_wall_y: f32,
    /// Length each corner wall cuts off the end wall it joins.
    pub corner_cut_x: f32,
    /// Length each corner wall cuts off the side wall it joins.
    pub corner_cut_y: f32,
    /// Radius of the rounding where a side wall turns into a corner wall,
    /// or where Dropshot's corner walls meet at midfield.
    pub side_joint_radius: f32,
    /// Radius of the rounding where a corner wall turns into an end wall.
    pub end_joint_radius: f32,
    /// Radius of the quarter pipe where the walls meet the floor.
    pub floor_ramp_radius: f32,
    /// Radius of the curve where the walls meet the ceiling.
    pub ceiling_ramp_radius: f32,
    pub goal: ArenaGoal,
    /// How the floor height varies across `(x, y)` (flat on standard arenas,
    /// banked on Badlands, raised side shelves on Tokyo Underpass).
    #[serde(default)]
    pub floor: ArenaFloor,
    /// Symmetric interior pillars (Rocket Labs Pillars), when present.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub pillars: Option<ArenaPillars>,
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
        corner_cut_x: STANDARD_ARENA_CORNER_CUT,
        corner_cut_y: STANDARD_ARENA_CORNER_CUT,
        side_joint_radius: STANDARD_ARENA_WALL_JOINT_RADIUS,
        end_joint_radius: STANDARD_ARENA_WALL_JOINT_RADIUS,
        floor_ramp_radius: STANDARD_ARENA_FLOOR_RAMP_RADIUS,
        ceiling_ramp_radius: STANDARD_ARENA_CEILING_RAMP_RADIUS,
        goal: ArenaGoal::Mouth(Self::STANDARD_GOAL_MOUTH),
        floor: ArenaFloor::Flat,
        pillars: None,
    };

    pub const STANDARD_GOAL_MOUTH: ArenaGoalMouth = ArenaGoalMouth {
        line_y: STANDARD_GOAL_LINE_Y,
        half_width_x: STANDARD_GOAL_MOUTH_HALF_WIDTH_X,
        height_z: STANDARD_GOAL_MOUTH_HEIGHT_Z,
    };

    /// Throwback Stadium, from the RLUtilities collision mesh. Its goals stand
    /// in front of the back wall; the goal line is where replays award goals.
    pub const THROWBACK_STADIUM: Self = Self {
        ceiling_z: 2048.0,
        back_wall_y: 6910.0,
        goal: ArenaGoal::Mouth(ArenaGoalMouth {
            line_y: 4908.0,
            ..Self::STANDARD_GOAL_MOUTH
        }),
        ..Self::STANDARD_SOCCAR
    };

    /// Badlands (the original Wasteland), fitted to recorded wall rides and
    /// grounded floor drives. Its side walls bow inward along their whole
    /// length, and its floor banks upward toward the side walls.
    pub const BADLANDS: Self = Self {
        side_wall_x: 4540.0,
        corner_cut_x: 1121.0,
        corner_cut_y: 2864.0,
        side_joint_radius: 10471.0,
        end_joint_radius: 1611.0,
        floor: ArenaFloor::Banked {
            center_flat_half_width_x: 1000.0,
            end_narrowing_per_y2: 2.5e-5,
            curvature: 2.77e-5,
        },
        ..Self::STANDARD_SOCCAR
    };

    /// Tokyo Underpass (the original Neo Tokyo and Rocket Labs Underpass),
    /// fitted to recorded wall rides and raised-shelf floor drives.
    pub const TOKYO_UNDERPASS: Self = Self {
        side_wall_x: 4156.0,
        back_wall_y: 5180.0,
        corner_cut_x: 778.0,
        corner_cut_y: 1052.0,
        side_joint_radius: 1707.0,
        end_joint_radius: 2205.0,
        goal: ArenaGoal::Mouth(ArenaGoalMouth {
            line_y: 5168.0,
            ..Self::STANDARD_GOAL_MOUTH
        }),
        floor: ArenaFloor::SideShelves {
            ramp_start_x: 2500.0,
            ramp_end_x: 2960.0,
            shelf_base_z: 307.0,
            shelf_slope_x: 0.04424,
            corner_rise_start_y: 3800.0,
            corner_rise_slope_y: 0.112,
        },
        ..Self::STANDARD_SOCCAR
    };

    /// ARCtagon (the original Starbase ARC), measured from replays.
    pub const ARCTAGON: Self = Self {
        side_wall_x: 5120.0,
        corner_cut_x: 2943.0,
        corner_cut_y: 2943.0,
        ..Self::STANDARD_SOCCAR
    };

    /// Rocket Labs Octagon, measured from replays. Slightly tighter 45° corners
    /// than ARCtagon.
    pub const OCTAGON: Self = Self {
        side_wall_x: 5120.0,
        corner_cut_x: 3074.0,
        corner_cut_y: 3074.0,
        ..Self::STANDARD_SOCCAR
    };

    /// Rocket Labs Pillars: a stadium-shaped outer wall (two semicircles of
    /// radius 4060 centered at `(±890, 0)`) and two symmetric interior pillars,
    /// fitted to recorded wall rides and goal positions.
    pub const PILLARS: Self = Self {
        side_wall_x: 4950.0,
        back_wall_y: 4060.0,
        corner_cut_x: 2378.0,
        corner_cut_y: 2378.0,
        side_joint_radius: 4060.0,
        end_joint_radius: 4060.0,
        goal: ArenaGoal::Mouth(ArenaGoalMouth {
            line_y: 4060.0,
            ..Self::STANDARD_GOAL_MOUTH
        }),
        pillars: Some(ArenaPillars {
            inner_x: 1604.0,
            outer_x: 2840.0,
            half_length_y: 1500.0,
        }),
        ..Self::STANDARD_SOCCAR
    };

    /// Rocket Labs Double Goal: rounded-corner outer walls with paired goals in
    /// front of the end wall, fitted to recorded wall rides and goal positions.
    pub const DOUBLE_GOAL: Self = Self {
        side_wall_x: 4163.0,
        back_wall_y: 5138.0,
        corner_cut_x: 1054.0,
        corner_cut_y: 1054.0,
        side_joint_radius: 1800.0,
        end_joint_radius: 1800.0,
        goal: ArenaGoal::Mouth(ArenaGoalMouth {
            line_y: 4550.0,
            half_width_x: 1150.0,
            ..Self::STANDARD_GOAL_MOUTH
        }),
        ..Self::STANDARD_SOCCAR
    };

    /// The Hoops arenas (Dunk House and The Block). Walls, ceiling and hoop
    /// from RocketSim; the corner walls are measured from replays and agree
    /// with the RLUtilities collision mesh, which the curves are from.
    pub const HOOPS: Self = Self {
        floor_z: 0.0,
        ceiling_z: 1820.0,
        side_wall_x: 8900.0 / 3.0,
        back_wall_y: 3581.0,
        corner_cut_x: 766.0,
        corner_cut_y: 766.0,
        side_joint_radius: 618.0,
        end_joint_radius: 618.0,
        floor_ramp_radius: 192.0,
        ceiling_ramp_radius: 192.0,
        goal: ArenaGoal::Hoop(ArenaHoop {
            center_y: 2770.0 / 0.9,
            half_width_x: 716.0,
            half_depth_y: 716.0 / 0.9,
            rim_z: 365.0,
        }),
        floor: ArenaFloor::Flat,
        pillars: None,
    };

    /// Core 707, the Dropshot arena: a regular hexagon whose slanted walls
    /// meet at midfield in place of side walls. Wall distance and curves from
    /// the RLUtilities collision mesh, floor and ceiling from RocketSim.
    pub const DROPSHOT: Self = Self {
        floor_z: 1.5,
        ceiling_z: 2024.0,
        side_wall_x: 5302.0,
        back_wall_y: 4591.65,
        corner_cut_x: 2651.0,
        corner_cut_y: 4591.65,
        side_joint_radius: 1482.0,
        end_joint_radius: 1482.0,
        floor_ramp_radius: 298.0,
        ceiling_ramp_radius: 552.0,
        goal: ArenaGoal::Floor,
        floor: ArenaFloor::Flat,
        pillars: None,
    };

    /// The geometry of a map known to differ from standard Soccar, by its
    /// replay header `MapName`.
    pub fn for_map_name(map_name: &str) -> Option<Self> {
        match map_name.to_ascii_lowercase().as_str() {
            "throwbackstadium_p" => Some(Self::THROWBACK_STADIUM),
            "wasteland_p" | "wasteland_night_p" => Some(Self::BADLANDS),
            "neotokyo_p" | "labs_underpass_p" | "labs_underpass_v0_p" => {
                Some(Self::TOKYO_UNDERPASS)
            }
            "arc_p" => Some(Self::ARCTAGON),
            "labs_octagon_p" | "labs_octagon_02_p" => Some(Self::OCTAGON),
            "labs_circlepillars_p" => Some(Self::PILLARS),
            "labs_doublegoal_p" | "labs_doublegoal_v2_p" => Some(Self::DOUBLE_GOAL),
            "hoopsstadium_p" | "hoopsstreet_p" => Some(Self::HOOPS),
            "shattershot_p" => Some(Self::DROPSHOT),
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

    /// The geometry for a replay's `MapName` header, or `None` on a Knockout
    /// map: an open platform with no walls, ceiling or goals to describe.
    pub fn for_replay_headers(headers: &[(String, HeaderProp)]) -> Option<Self> {
        let map_name = headers
            .iter()
            .find(|(key, _)| key == "MapName")
            .and_then(|(_, value)| value.as_string());
        match map_name {
            Some(map_name) if is_knockout_map_name(map_name) => None,
            Some(map_name) => Some(Self::for_map_name(map_name).unwrap_or_default()),
            None => Some(Self::default()),
        }
    }

    /// The goal mouth, when teams score through one.
    pub fn goal_mouth(&self) -> Option<ArenaGoalMouth> {
        match self.goal {
            ArenaGoal::Mouth(mouth) => Some(mouth),
            ArenaGoal::Hoop(_) | ArenaGoal::Floor => None,
        }
    }

    /// The goal mouth when it actually opens into the end wall (as opposed to
    /// a free-standing goal in front of a solid back wall, like Throwback
    /// Stadium).
    pub fn goal_mouth_in_back_wall(&self) -> Option<ArenaGoalMouth> {
        self.goal_mouth()
            .filter(|mouth| mouth.line_y >= self.back_wall_y - GOAL_MOUTH_IN_END_WALL_TOLERANCE)
    }

    /// Height of the arena floor directly beneath `(x, y)`.
    pub fn floor_z_at(&self, x: f32, y: f32) -> f32 {
        self.floor_z + self.floor.elevation_at(x, y)
    }

    /// Vertical height of `position` above the arena floor directly beneath it.
    pub fn height_above_floor(&self, position: glam::Vec3) -> f32 {
        position.z - self.floor_z_at(position.x, position.y)
    }

    /// Distance from midfield to where a team scores: the goal line, the
    /// center of the hoop, or the middle of the opponents' floor.
    pub fn goal_y(&self) -> f32 {
        match self.goal {
            ArenaGoal::Mouth(mouth) => mouth.line_y,
            ArenaGoal::Hoop(hoop) => hoop.center_y,
            ArenaGoal::Floor => self.back_wall_y / 2.0,
        }
    }

    /// Where the team attacks, signed in field coordinates.
    pub fn attacking_goal_y(&self, is_team_0: bool) -> f32 {
        if is_team_0 {
            self.goal_y()
        } else {
            -self.goal_y()
        }
    }

    /// Distance from midfield to the end of the field: the goal line where
    /// there is one, otherwise the end wall.
    pub fn field_half_length_y(&self) -> f32 {
        self.goal_mouth()
            .map_or(self.back_wall_y, |mouth| mouth.line_y)
    }

    /// Distance from midfield to the edge of the defensive and offensive
    /// thirds.
    pub fn field_third_boundary_y(&self) -> f32 {
        self.field_half_length_y() * FIELD_THIRD_BOUNDARY_FRACTION
    }

    fn has_corner_walls(&self) -> bool {
        self.corner_cut_x > 0.0 && self.corner_cut_y > 0.0
    }

    /// Outward normal of the corner wall in the `+x, +y` quadrant.
    fn corner_wall_normal(&self) -> glam::Vec2 {
        glam::Vec2::new(self.corner_cut_y, self.corner_cut_x)
            .try_normalize()
            .unwrap_or(glam::Vec2::splat(std::f32::consts::FRAC_1_SQRT_2))
    }

    /// Distance from the origin to the corner walls.
    pub fn corner_wall_offset(&self) -> f32 {
        self.corner_wall_normal().dot(glam::Vec2::new(
            self.side_wall_x,
            self.back_wall_y - self.corner_cut_y,
        ))
    }

    /// Whether `position` is level with the opening a goal mouth leaves in
    /// the end wall, with the opening's height raised by `reach_z`. Returns
    /// `false` on arenas whose goals stand in front of a solid end wall.
    pub fn is_in_goal_mouth_opening(&self, position: glam::Vec3, reach_z: f32) -> bool {
        self.goal_mouth_in_back_wall().is_some_and(|mouth| {
            position.x.abs() <= mouth.reach_x()
                && self.height_above_floor(position) <= mouth.height_z + reach_z
        })
    }

    /// Whether a ball in free flight from `position` ends up in the goal the
    /// team attacks within `max_seconds`. Gravity is the only force: touches,
    /// spin and bounces are ignored, except a rebound off the backboard into a
    /// hoop. Dropshot's floor is never entered.
    pub fn free_flight_enters_goal(
        &self,
        is_team_0: bool,
        position: glam::Vec3,
        velocity: glam::Vec3,
        max_seconds: f32,
    ) -> bool {
        let direction = if is_team_0 { 1.0 } else { -1.0 };
        match self.goal {
            ArenaGoal::Mouth(mouth) => {
                let goalward_speed = velocity.y * direction;
                if goalward_speed <= f32::EPSILON {
                    return false;
                }
                let time = ((mouth.line_y - position.y * direction) / goalward_speed).max(0.0);
                if time > max_seconds {
                    return false;
                }
                let x = position.x + velocity.x * time;
                let z =
                    position.z + velocity.z * time + 0.5 * STANDARD_BALL_GRAVITY_Z * time * time;
                // A ball that reaches the floor first still arrives under the bar.
                x.abs() <= mouth.half_width_x && z <= mouth.height_z
            }
            ArenaGoal::Hoop(hoop) => {
                self.free_flight_enters_hoop(&hoop, direction, position, velocity, max_seconds)
            }
            ArenaGoal::Floor => false,
        }
    }

    /// After RocketSim's `Arena::IsBallProbablyGoingIn`.
    fn free_flight_enters_hoop(
        &self,
        hoop: &ArenaHoop,
        direction: f32,
        position: glam::Vec3,
        velocity: glam::Vec3,
        max_seconds: f32,
    ) -> bool {
        let entry_z = hoop.rim_z + HOOP_ENTRY_HEIGHT_ABOVE_RIM;
        let at_attacked_end = |y: f32| y * direction > 0.0;
        if velocity.z < 0.0
            && position.z < entry_z
            && at_attacked_end(position.y)
            && hoop.rim_margin(position.x, position.y) < 0.0
        {
            return true;
        }

        let height = position.z - entry_z;
        let discriminant = velocity.z * velocity.z - 2.0 * STANDARD_BALL_GRAVITY_Z * height;
        if discriminant <= 0.0 {
            return false;
        }
        let root = discriminant.sqrt();
        let rise_time = (-velocity.z + root) / STANDARD_BALL_GRAVITY_Z;
        let drop_time = (-velocity.z - root) / STANDARD_BALL_GRAVITY_Z;
        if !(0.0..=max_seconds).contains(&drop_time) {
            return false;
        }
        let at = |time: f32| position.truncate() + velocity.truncate() * time;
        // A ball below the rim cannot rise through the net or past the rim.
        if rise_time >= 0.0 {
            let rising = at(rise_time);
            if at_attacked_end(rising.y)
                && hoop.rim_margin(rising.x, rising.y) < STANDARD_BALL_RADIUS
            {
                return false;
            }
        }

        let dropping = at(drop_time);
        let backboard_y = self.back_wall_y - STANDARD_BALL_RADIUS;
        let mut depth = dropping.y * direction;
        if depth > backboard_y {
            depth -= (depth - backboard_y) * (1.0 + STANDARD_BALL_RESTITUTION);
        }
        depth > 0.0 && hoop.rim_margin(dropping.x, depth) < 0.0
    }

    /// The wall surface nearest `position`, its horizontal outward normal, and
    /// the distance to it. The distance is negative past the wall (e.g. inside
    /// a goal).
    pub fn nearest_wall(&self, position: glam::Vec3) -> (ArenaWall, glam::Vec3, f32) {
        let outer = self.nearest_outer_wall(position);
        if let Some(pillars) = self.pillars {
            let (pillar_normal, pillar_distance) = pillars.nearest_surface(position);
            if pillar_distance < outer.2 {
                return (ArenaWall::Side, pillar_normal, pillar_distance);
            }
        }
        outer
    }

    fn nearest_outer_wall(&self, position: glam::Vec3) -> (ArenaWall, glam::Vec3, f32) {
        let folded = glam::Vec2::new(position.x.abs(), position.y.abs());
        let unfold = |normal: glam::Vec2| {
            glam::Vec3::new(
                normal.x * position.x.signum(),
                normal.y * position.y.signum(),
                0.0,
            )
        };
        let side_distance = self.side_wall_x - folded.x;
        let back_distance = self.back_wall_y - folded.y;
        if !self.has_corner_walls() {
            return if side_distance <= back_distance {
                (ArenaWall::Side, unfold(glam::Vec2::X), side_distance)
            } else {
                (ArenaWall::Back, unfold(glam::Vec2::Y), back_distance)
            };
        }

        let corner_normal = self.corner_wall_normal();
        let corner_offset = self.corner_wall_offset();
        let flat_walls = [
            (ArenaWall::Side, glam::Vec2::X, self.side_wall_x),
            (ArenaWall::Back, glam::Vec2::Y, self.back_wall_y),
        ];
        for (flat_wall, flat_normal, flat_offset) in flat_walls {
            let radius = if flat_wall == ArenaWall::Side {
                self.side_joint_radius
            } else {
                self.end_joint_radius
            };
            // The fillet's center sits one radius inside both walls it joins.
            let along_corner = corner_offset - radius;
            let center = if flat_wall == ArenaWall::Side {
                // With no side wall the corner walls join each other at
                // midfield, and the fillet is centered on the halfway line.
                let along_flat = if self.corner_cut_y >= self.back_wall_y {
                    along_corner / corner_normal.x
                } else {
                    flat_offset - radius
                };
                glam::Vec2::new(
                    along_flat,
                    (along_corner - corner_normal.x * along_flat) / corner_normal.y,
                )
            } else {
                let along_flat = if self.corner_cut_x >= self.side_wall_x {
                    along_corner / corner_normal.y
                } else {
                    flat_offset - radius
                };
                glam::Vec2::new(
                    (along_corner - corner_normal.y * along_flat) / corner_normal.x,
                    along_flat,
                )
            };
            // Its sector lies between the two walls' normals.
            let offset = folded - center;
            let span = flat_normal.perp_dot(corner_normal);
            let toward_flat = offset.perp_dot(corner_normal) / span;
            let toward_corner = flat_normal.perp_dot(offset) / span;
            let length = offset.length();
            if toward_flat < 0.0 || toward_corner < 0.0 || length <= f32::EPSILON {
                continue;
            }
            let normal = offset / length;
            let wall = if normal.dot(flat_normal) >= normal.dot(corner_normal) {
                flat_wall
            } else {
                ArenaWall::Corner
            };
            return (wall, unfold(normal), radius - length);
        }

        let corner_distance = corner_offset - corner_normal.dot(folded);
        if corner_distance < side_distance && corner_distance < back_distance {
            (ArenaWall::Corner, unfold(corner_normal), corner_distance)
        } else if side_distance <= back_distance {
            (ArenaWall::Side, unfold(glam::Vec2::X), side_distance)
        } else {
            (ArenaWall::Back, unfold(glam::Vec2::Y), back_distance)
        }
    }

    /// Whether `position` is within contact distance of a corner wall.
    pub fn is_in_corner_wall_band(&self, position: glam::Vec3) -> bool {
        let (wall, _, distance) = self.nearest_wall(position);
        wall == ArenaWall::Corner && distance <= WALL_CONTACT_MAX_DISTANCE
    }

    /// Distance inside the back wall at which a car counts as riding it.
    pub fn back_wall_contact_y(&self) -> f32 {
        self.back_wall_y - BACK_WALL_CONTACT_MARGIN
    }

    /// Whether a car at `position` is high enough above the local floor and
    /// close enough to a wall to be riding it.
    pub fn is_on_wall(&self, position: glam::Vec3) -> bool {
        let beside_goal_mouth = self
            .goal_mouth_in_back_wall()
            .is_none_or(|mouth| position.x.abs() > mouth.reach_x());
        let is_side_wall = position.x.abs() >= self.side_wall_x - SIDE_WALL_CONTACT_MARGIN;
        let is_back_wall = position.y.abs() >= self.back_wall_contact_y() && beside_goal_mouth;
        let (wall, _, distance) = self.nearest_wall(position);
        let is_against_wall =
            distance <= WALL_CONTACT_MAX_DISTANCE && (wall != ArenaWall::Back || beside_goal_mouth);
        self.height_above_floor(position) >= WALL_CONTACT_MIN_Z
            && (is_side_wall || is_back_wall || is_against_wall)
    }

    pub fn is_on_ceiling(&self, position: glam::Vec3) -> bool {
        self.ceiling_z - position.z <= CEILING_CONTACT_MAX_GAP
    }
}

#[cfg(test)]
#[path = "arena_geometry_tests.rs"]
mod tests;
