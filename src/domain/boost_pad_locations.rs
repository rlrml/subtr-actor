use std::sync::LazyLock;

use crate::arena_geometry::{ArenaGeometry, ArenaGoal};
use crate::replay_model::BoostPadSize;

pub(crate) const STANDARD_PAD_MATCH_RADIUS_SMALL: f32 = 450.0;
pub(crate) const STANDARD_PAD_MATCH_RADIUS_BIG: f32 = 1000.0;
pub(crate) const BOOST_PAD_MIDFIELD_TOLERANCE_Y: f32 = 128.0;
const BOOST_PAD_SMALL_Z: f32 = 70.0;
const BOOST_PAD_BIG_Z: f32 = 73.0;
pub(crate) const BOOST_PAD_BACK_CORNER_X: f32 = 3072.0;
pub(crate) const BOOST_PAD_BACK_CORNER_Y: f32 = 4096.0;
const BOOST_PAD_BACK_LANE_X: f32 = 1792.0;
const BOOST_PAD_BACK_LANE_Y: f32 = 4184.0;
const BOOST_PAD_BACK_MID_X: f32 = 940.0;
const BOOST_PAD_BACK_MID_Y: f32 = 3308.0;
const BOOST_PAD_CENTER_BACK_Y: f32 = 2816.0;
const BOOST_PAD_SIDE_WALL_X: f32 = 3584.0;
const BOOST_PAD_SIDE_WALL_Y: f32 = 2484.0;
const BOOST_PAD_SIDE_LANE_X: f32 = 1788.0;
pub(crate) const BOOST_PAD_SIDE_LANE_Y: f32 = 2300.0;
const BOOST_PAD_FRONT_LANE_X: f32 = 2048.0;
const BOOST_PAD_FRONT_LANE_Y: f32 = 1036.0;
const BOOST_PAD_CENTER_X: f32 = 1024.0;
const BOOST_PAD_CENTER_MID_Y: f32 = 1024.0;
const BOOST_PAD_GOAL_LINE_Y: f32 = 4240.0;

fn push_pad(
    pads: &mut Vec<(glam::Vec3, BoostPadSize)>,
    x: f32,
    y: f32,
    z: f32,
    size: BoostPadSize,
) {
    pads.push((glam::Vec3::new(x, y, z), size));
}

fn push_mirror_x(
    pads: &mut Vec<(glam::Vec3, BoostPadSize)>,
    x: f32,
    y: f32,
    z: f32,
    size: BoostPadSize,
) {
    push_pad(pads, -x, y, z, size);
    push_pad(pads, x, y, z, size);
}

fn push_mirror_y(
    pads: &mut Vec<(glam::Vec3, BoostPadSize)>,
    x: f32,
    y: f32,
    z: f32,
    size: BoostPadSize,
) {
    push_pad(pads, x, -y, z, size);
    push_pad(pads, x, y, z, size);
}

fn push_mirror_xy(
    pads: &mut Vec<(glam::Vec3, BoostPadSize)>,
    x: f32,
    y: f32,
    z: f32,
    size: BoostPadSize,
) {
    push_mirror_x(pads, x, -y, z, size);
    push_mirror_x(pads, x, y, z, size);
}

fn build_standard_soccar_boost_pad_layout() -> Vec<(glam::Vec3, BoostPadSize)> {
    let mut pads = Vec::with_capacity(34);

    push_mirror_y(
        &mut pads,
        0.0,
        BOOST_PAD_GOAL_LINE_Y,
        BOOST_PAD_SMALL_Z,
        BoostPadSize::Small,
    );
    push_mirror_xy(
        &mut pads,
        BOOST_PAD_BACK_LANE_X,
        BOOST_PAD_BACK_LANE_Y,
        BOOST_PAD_SMALL_Z,
        BoostPadSize::Small,
    );
    push_mirror_xy(
        &mut pads,
        BOOST_PAD_BACK_CORNER_X,
        BOOST_PAD_BACK_CORNER_Y,
        BOOST_PAD_BIG_Z,
        BoostPadSize::Big,
    );
    push_mirror_xy(
        &mut pads,
        BOOST_PAD_BACK_MID_X,
        BOOST_PAD_BACK_MID_Y,
        BOOST_PAD_SMALL_Z,
        BoostPadSize::Small,
    );
    push_mirror_y(
        &mut pads,
        0.0,
        BOOST_PAD_CENTER_BACK_Y,
        BOOST_PAD_SMALL_Z,
        BoostPadSize::Small,
    );
    push_mirror_xy(
        &mut pads,
        BOOST_PAD_SIDE_WALL_X,
        BOOST_PAD_SIDE_WALL_Y,
        BOOST_PAD_SMALL_Z,
        BoostPadSize::Small,
    );
    push_mirror_xy(
        &mut pads,
        BOOST_PAD_SIDE_LANE_X,
        BOOST_PAD_SIDE_LANE_Y,
        BOOST_PAD_SMALL_Z,
        BoostPadSize::Small,
    );
    push_mirror_xy(
        &mut pads,
        BOOST_PAD_FRONT_LANE_X,
        BOOST_PAD_FRONT_LANE_Y,
        BOOST_PAD_SMALL_Z,
        BoostPadSize::Small,
    );
    push_mirror_y(
        &mut pads,
        0.0,
        BOOST_PAD_CENTER_MID_Y,
        BOOST_PAD_SMALL_Z,
        BoostPadSize::Small,
    );
    push_mirror_x(
        &mut pads,
        BOOST_PAD_SIDE_WALL_X,
        0.0,
        BOOST_PAD_BIG_Z,
        BoostPadSize::Big,
    );
    push_mirror_x(
        &mut pads,
        BOOST_PAD_CENTER_X,
        0.0,
        BOOST_PAD_SMALL_Z,
        BoostPadSize::Small,
    );

    pads
}

static STANDARD_SOCCAR_BOOST_PAD_LAYOUT: LazyLock<Vec<(glam::Vec3, BoostPadSize)>> =
    LazyLock::new(build_standard_soccar_boost_pad_layout);

pub fn standard_soccar_boost_pad_layout() -> &'static [(glam::Vec3, BoostPadSize)] {
    STANDARD_SOCCAR_BOOST_PAD_LAYOUT.as_slice()
}

const HOOPS_BOOST_PAD_SMALL_Z: f32 = 64.0;
const HOOPS_BOOST_PAD_BIG_Z: f32 = 72.0;

fn build_hoops_boost_pad_layout() -> Vec<(glam::Vec3, BoostPadSize)> {
    let mut pads = Vec::with_capacity(20);
    let small = BoostPadSize::Small;
    let big = BoostPadSize::Big;

    push_mirror_y(&mut pads, 0.0, 2816.0, HOOPS_BOOST_PAD_SMALL_Z, small);
    push_mirror_xy(&mut pads, 1280.0, 2304.0, HOOPS_BOOST_PAD_SMALL_Z, small);
    push_mirror_xy(&mut pads, 1536.0, 1024.0, HOOPS_BOOST_PAD_SMALL_Z, small);
    push_mirror_xy(&mut pads, 512.0, 512.0, HOOPS_BOOST_PAD_SMALL_Z, small);
    push_mirror_xy(&mut pads, 2176.0, 2944.0, HOOPS_BOOST_PAD_BIG_Z, big);
    push_mirror_x(&mut pads, 2432.0, 0.0, HOOPS_BOOST_PAD_BIG_Z, big);

    pads
}

static HOOPS_BOOST_PAD_LAYOUT: LazyLock<Vec<(glam::Vec3, BoostPadSize)>> =
    LazyLock::new(build_hoops_boost_pad_layout);

// Behind-goal pad rows in Throwback Stadium, clustered from pickup car
// positions across `assets/arena-throwback-stadium.replay` and `spike_rush.replay`
// (42 of 44 pads observed directly; `(±3072, -6016)` inferred by y-symmetry).
const THROWBACK_BEHIND_GOAL_SMALL_Y: f32 = 6016.0;
const THROWBACK_BEHIND_GOAL_BIG_Y: f32 = 6528.0;

fn build_throwback_stadium_boost_pad_layout() -> Vec<(glam::Vec3, BoostPadSize)> {
    let mut pads = build_standard_soccar_boost_pad_layout();
    pads.reserve(10);

    push_mirror_xy(
        &mut pads,
        BOOST_PAD_BACK_LANE_X,
        THROWBACK_BEHIND_GOAL_SMALL_Y,
        BOOST_PAD_SMALL_Z,
        BoostPadSize::Small,
    );
    push_mirror_xy(
        &mut pads,
        BOOST_PAD_BACK_CORNER_X,
        THROWBACK_BEHIND_GOAL_SMALL_Y,
        BOOST_PAD_SMALL_Z,
        BoostPadSize::Small,
    );
    push_mirror_y(
        &mut pads,
        0.0,
        THROWBACK_BEHIND_GOAL_BIG_Y,
        BOOST_PAD_BIG_Z,
        BoostPadSize::Big,
    );

    pads
}

static THROWBACK_STADIUM_BOOST_PAD_LAYOUT: LazyLock<Vec<(glam::Vec3, BoostPadSize)>> =
    LazyLock::new(build_throwback_stadium_boost_pad_layout);

// Tokyo Underpass (legacy multi-tiered Neo Tokyo) pads, clustered from pickup
// car positions in `Neotokyo_p` replay `160c.replay` (42 of 44 pads observed
// directly; `(-3424, 3392)` and `(3424, 0)` on the raised side shelves inferred
// by x/y-symmetry).
const TOKYO_UNDERPASS_SHELF_SMALL_Z: f32 = 390.0;

fn build_tokyo_underpass_boost_pad_layout() -> Vec<(glam::Vec3, BoostPadSize)> {
    let mut pads = Vec::with_capacity(44);
    let small = BoostPadSize::Small;
    let big = BoostPadSize::Big;

    // Lower floor small pads (28).
    push_mirror_y(&mut pads, 0.0, 4352.0, BOOST_PAD_SMALL_Z, small);
    push_mirror_xy(&mut pads, 1024.0, 3264.0, BOOST_PAD_SMALL_Z, small);
    push_mirror_y(&mut pads, 0.0, 2880.0, BOOST_PAD_SMALL_Z, small);
    push_mirror_xy(&mut pads, 1984.0, 2816.0, BOOST_PAD_SMALL_Z, small);
    push_mirror_xy(&mut pads, 1216.0, 2112.0, BOOST_PAD_SMALL_Z, small);
    push_mirror_xy(&mut pads, 2240.0, 1280.0, BOOST_PAD_SMALL_Z, small);
    push_mirror_xy(&mut pads, 1280.0, 1024.0, BOOST_PAD_SMALL_Z, small);
    push_mirror_y(&mut pads, 0.0, 1024.0, BOOST_PAD_SMALL_Z, small);
    push_mirror_x(&mut pads, 1024.0, 0.0, BOOST_PAD_SMALL_Z, small);

    // Lower floor big pads (6).
    push_mirror_xy(&mut pads, 2048.0, 4352.0, BOOST_PAD_BIG_Z, big);
    push_mirror_x(&mut pads, 2368.0, 0.0, BOOST_PAD_BIG_Z, big);

    // Raised side-shelf small pads (10).
    push_mirror_xy(
        &mut pads,
        3424.0,
        3392.0,
        TOKYO_UNDERPASS_SHELF_SMALL_Z,
        small,
    );
    push_mirror_xy(
        &mut pads,
        3424.0,
        1792.0,
        TOKYO_UNDERPASS_SHELF_SMALL_Z,
        small,
    );
    push_mirror_x(&mut pads, 3424.0, 0.0, TOKYO_UNDERPASS_SHELF_SMALL_Z, small);

    pads
}

static TOKYO_UNDERPASS_BOOST_PAD_LAYOUT: LazyLock<Vec<(glam::Vec3, BoostPadSize)>> =
    LazyLock::new(build_tokyo_underpass_boost_pad_layout);

// Badlands (original Wasteland) shares the standard Soccar 34-pad footprint,
// elevated onto its banked floor surface.
fn build_badlands_boost_pad_layout() -> Vec<(glam::Vec3, BoostPadSize)> {
    build_standard_soccar_boost_pad_layout()
        .into_iter()
        .map(|(position, size)| {
            let floor_z = ArenaGeometry::BADLANDS.floor_z_at(position.x, position.y);
            (
                glam::Vec3::new(position.x, position.y, floor_z + position.z),
                size,
            )
        })
        .collect()
}

static BADLANDS_BOOST_PAD_LAYOUT: LazyLock<Vec<(glam::Vec3, BoostPadSize)>> =
    LazyLock::new(build_badlands_boost_pad_layout);

// ARCtagon and Rocket Labs Octagon pads, clustered from pickup car positions in
// `ARC_P` replays `NEGATIVE_WASTED_COLLECTION.replay` and `6320.replay` (all 34
// pads observed directly): the 24 interior small pads match standard Soccar,
// while the 10 outer pads follow the octagonal walls.
fn build_arctagon_boost_pad_layout() -> Vec<(glam::Vec3, BoostPadSize)> {
    let mut pads = Vec::with_capacity(34);
    let small = BoostPadSize::Small;
    let big = BoostPadSize::Big;

    // 24 interior small pads (same as standard Soccar).
    push_mirror_y(
        &mut pads,
        0.0,
        BOOST_PAD_GOAL_LINE_Y,
        BOOST_PAD_SMALL_Z,
        small,
    );
    push_mirror_xy(
        &mut pads,
        BOOST_PAD_BACK_LANE_X,
        BOOST_PAD_BACK_LANE_Y,
        BOOST_PAD_SMALL_Z,
        small,
    );
    push_mirror_xy(
        &mut pads,
        BOOST_PAD_BACK_MID_X,
        BOOST_PAD_BACK_MID_Y,
        BOOST_PAD_SMALL_Z,
        small,
    );
    push_mirror_y(
        &mut pads,
        0.0,
        BOOST_PAD_CENTER_BACK_Y,
        BOOST_PAD_SMALL_Z,
        small,
    );
    push_mirror_xy(
        &mut pads,
        BOOST_PAD_SIDE_LANE_X,
        BOOST_PAD_SIDE_LANE_Y,
        BOOST_PAD_SMALL_Z,
        small,
    );
    push_mirror_xy(
        &mut pads,
        BOOST_PAD_FRONT_LANE_X,
        BOOST_PAD_FRONT_LANE_Y,
        BOOST_PAD_SMALL_Z,
        small,
    );
    push_mirror_y(
        &mut pads,
        0.0,
        BOOST_PAD_CENTER_MID_Y,
        BOOST_PAD_SMALL_Z,
        small,
    );
    push_mirror_x(&mut pads, BOOST_PAD_CENTER_X, 0.0, BOOST_PAD_SMALL_Z, small);

    // 4 outer side small pads and 6 big pads following the octagonal walls.
    push_mirror_xy(&mut pads, 4184.0, 1728.0, BOOST_PAD_SMALL_Z, small);
    push_mirror_xy(&mut pads, 3136.0, 3136.0, BOOST_PAD_BIG_Z, big);
    push_mirror_x(&mut pads, 4320.0, 0.0, BOOST_PAD_BIG_Z, big);

    pads
}

static ARCTAGON_BOOST_PAD_LAYOUT: LazyLock<Vec<(glam::Vec3, BoostPadSize)>> =
    LazyLock::new(build_arctagon_boost_pad_layout);

// Rocket Labs Pillars pads, clustered from pickup car positions across
// `possession_rumble.replay` and `6210.replay` (all 36 pads observed directly).
fn build_pillars_boost_pad_layout() -> Vec<(glam::Vec3, BoostPadSize)> {
    let mut pads = Vec::with_capacity(36);
    let small = BoostPadSize::Small;
    let big = BoostPadSize::Big;

    // 30 small pads.
    push_mirror_y(&mut pads, 0.0, 3730.0, BOOST_PAD_SMALL_Z, small);
    push_mirror_y(&mut pads, 0.0, 2484.0, BOOST_PAD_SMALL_Z, small);
    push_mirror_xy(&mut pads, 712.0, 1416.0, BOOST_PAD_SMALL_Z, small);
    push_mirror_xy(&mut pads, 948.0, 3272.0, BOOST_PAD_SMALL_Z, small);
    push_mirror_x(&mut pads, 1090.0, 0.0, BOOST_PAD_SMALL_Z, small);
    push_mirror_xy(&mut pads, 1678.0, 2298.0, BOOST_PAD_SMALL_Z, small);
    push_mirror_xy(&mut pads, 2592.0, 1670.0, BOOST_PAD_SMALL_Z, small);
    push_mirror_xy(&mut pads, 3284.0, 860.0, BOOST_PAD_SMALL_Z, small);
    push_mirror_xy(&mut pads, 3520.0, 2308.0, BOOST_PAD_SMALL_Z, small);

    // 6 big pads.
    push_mirror_xy(&mut pads, 1936.0, 3356.0, BOOST_PAD_BIG_Z, big);
    push_mirror_x(&mut pads, 4288.0, 0.0, BOOST_PAD_BIG_Z, big);

    pads
}

static PILLARS_BOOST_PAD_LAYOUT: LazyLock<Vec<(glam::Vec3, BoostPadSize)>> =
    LazyLock::new(build_pillars_boost_pad_layout);

// Rocket Labs Double Goal pads, clustered from pickup car positions in
// `3d07e.replay` (all 32 pads observed directly): standard Soccar except the
// goal-line and back-lane small pads are replaced by four pads in front of the
// paired goals.
fn build_double_goal_boost_pad_layout() -> Vec<(glam::Vec3, BoostPadSize)> {
    let mut pads = Vec::with_capacity(32);
    let small = BoostPadSize::Small;
    let big = BoostPadSize::Big;

    push_mirror_xy(&mut pads, 896.0, 4312.0, BOOST_PAD_SMALL_Z, small);
    push_mirror_xy(
        &mut pads,
        BOOST_PAD_BACK_CORNER_X,
        BOOST_PAD_BACK_CORNER_Y,
        BOOST_PAD_BIG_Z,
        big,
    );
    push_mirror_xy(
        &mut pads,
        BOOST_PAD_BACK_MID_X,
        BOOST_PAD_BACK_MID_Y,
        BOOST_PAD_SMALL_Z,
        small,
    );
    push_mirror_y(
        &mut pads,
        0.0,
        BOOST_PAD_CENTER_BACK_Y,
        BOOST_PAD_SMALL_Z,
        small,
    );
    push_mirror_xy(
        &mut pads,
        BOOST_PAD_SIDE_WALL_X,
        BOOST_PAD_SIDE_WALL_Y,
        BOOST_PAD_SMALL_Z,
        small,
    );
    push_mirror_xy(
        &mut pads,
        BOOST_PAD_SIDE_LANE_X,
        BOOST_PAD_SIDE_LANE_Y,
        BOOST_PAD_SMALL_Z,
        small,
    );
    push_mirror_xy(
        &mut pads,
        BOOST_PAD_FRONT_LANE_X,
        BOOST_PAD_FRONT_LANE_Y,
        BOOST_PAD_SMALL_Z,
        small,
    );
    push_mirror_y(
        &mut pads,
        0.0,
        BOOST_PAD_CENTER_MID_Y,
        BOOST_PAD_SMALL_Z,
        small,
    );
    push_mirror_x(&mut pads, BOOST_PAD_SIDE_WALL_X, 0.0, BOOST_PAD_BIG_Z, big);
    push_mirror_x(&mut pads, BOOST_PAD_CENTER_X, 0.0, BOOST_PAD_SMALL_Z, small);

    pads
}

static DOUBLE_GOAL_BOOST_PAD_LAYOUT: LazyLock<Vec<(glam::Vec3, BoostPadSize)>> =
    LazyLock::new(build_double_goal_boost_pad_layout);

/// The boost pads of the arena a replay was played in. Dropshot arenas and
/// arenas with no described geometry have none.
pub fn boost_pad_layout_for_arena(
    arena: Option<&ArenaGeometry>,
) -> &'static [(glam::Vec3, BoostPadSize)] {
    let Some(arena) = arena else {
        return &[];
    };
    if *arena == ArenaGeometry::THROWBACK_STADIUM {
        return THROWBACK_STADIUM_BOOST_PAD_LAYOUT.as_slice();
    }
    if *arena == ArenaGeometry::TOKYO_UNDERPASS {
        return TOKYO_UNDERPASS_BOOST_PAD_LAYOUT.as_slice();
    }
    if *arena == ArenaGeometry::BADLANDS {
        return BADLANDS_BOOST_PAD_LAYOUT.as_slice();
    }
    if *arena == ArenaGeometry::ARCTAGON || *arena == ArenaGeometry::OCTAGON {
        return ARCTAGON_BOOST_PAD_LAYOUT.as_slice();
    }
    if *arena == ArenaGeometry::PILLARS {
        return PILLARS_BOOST_PAD_LAYOUT.as_slice();
    }
    if *arena == ArenaGeometry::DOUBLE_GOAL {
        return DOUBLE_GOAL_BOOST_PAD_LAYOUT.as_slice();
    }
    match arena.goal {
        ArenaGoal::Mouth(_) => STANDARD_SOCCAR_BOOST_PAD_LAYOUT.as_slice(),
        ArenaGoal::Hoop(_) => HOOPS_BOOST_PAD_LAYOUT.as_slice(),
        ArenaGoal::Floor => &[],
    }
}

#[derive(Debug, Clone, Default)]
pub(crate) struct PadPositionEstimate {
    observations: Vec<glam::Vec3>,
}

impl PadPositionEstimate {
    pub(crate) fn observe(&mut self, position: glam::Vec3) {
        if position.is_finite() {
            self.observations.push(position);
        }
    }

    pub(crate) fn observations(&self) -> &[glam::Vec3] {
        self.observations.as_slice()
    }

    pub(crate) fn mean(&self) -> Option<glam::Vec3> {
        if self.observations.is_empty() {
            return None;
        }

        let sum = self
            .observations
            .iter()
            .copied()
            .fold(glam::Vec3::ZERO, |acc, position| acc + position);
        Some(sum / self.observations.len() as f32)
    }
}

#[cfg(test)]
#[path = "boost_pad_locations_tests.rs"]
mod tests;
