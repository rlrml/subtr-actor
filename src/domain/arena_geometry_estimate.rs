//! Estimates arena geometry from the motion recorded in a replay.
//!
//! Replays carry no collision mesh, but the bodies in them trace one out: a
//! car driving on a surface sits a fixed height above it with its roof along
//! the surface normal, and the ball changes velocity where it hits something.
//! Collecting those observations over a whole replay recovers the flat
//! surfaces of the arena without assuming any particular map.

use std::collections::BTreeMap;

use crate::{
    ArenaGeometry, ArenaGoal, ArenaGoalMouth, BallFrame, PlayerFrame, ReplayData,
    ReplayDataCollector, STANDARD_ARENA_BACK_WALL_Y, STANDARD_ARENA_CEILING_Z,
    STANDARD_ARENA_CORNER_WALL_OFFSET, STANDARD_ARENA_MATCH_TOLERANCE, STANDARD_ARENA_SIDE_WALL_X,
    STANDARD_BALL_GRAVITY_Z, SubtrActorResult, quat_to_glam, vec_to_glam,
};

/// Height of a car's rigid-body origin above the surface it is driving on.
const CAR_SURFACE_REST_HEIGHT: f32 = 17.0;
const CONTACT_MAX_NORMAL_SPEED: f32 = 20.0;
const CONTACT_MAX_NORMAL_DRIFT: f32 = 4.0;
const CONTACT_MIN_UP_AGREEMENT: f32 = 0.9986;
const CONTACT_MIN_TRAVEL: f32 = 1.0;

const NORMAL_CELL_RESOLUTION: f32 = 16.0;
const NORMAL_CELL_MIN_SAMPLES: usize = 12;
const DIRECTION_MIN_SEPARATION_COSINE: f32 = 0.9962;
const DIRECTION_MEMBER_MIN_COSINE: f32 = 0.9976;
const MAX_DIRECTIONS: usize = 48;
const OFFSET_BIN: f32 = 8.0;
const OFFSET_PEAK_HALF_WIDTH_BINS: i32 = 2;
const OFFSET_PEAK_SUPPRESSION_BINS: i32 = 8;
const PLANE_MIN_SAMPLES: usize = 30;
const PLANE_MIN_DIRECTION_SHARE: f32 = 0.15;
const MAX_PLANES_PER_DIRECTION: usize = 2;

const AXIS_ALIGNED_MIN_COSINE: f32 = 0.996;
const CORNER_COMPONENT_TOLERANCE: f32 = 0.05;

const BOUNCE_MIN_IMPULSE: f32 = 300.0;
const BOUNCE_MIN_CAR_DISTANCE: f32 = 400.0;
const BOUNCE_MAX_FRAME_SECONDS: f32 = 0.2;
const BOUNCE_AXIS_MIN_COSINE: f32 = 0.9;
const BOUNCE_MIN_SAMPLES: usize = 3;
const BOUNCE_CLUSTER_WIDTH: f32 = 16.0;
const OUTER_WALL_MAX_OPENING_SPAN: f32 = 2400.0;
const ENVELOPE_MIN_BALL_FRAMES: usize = 300;
const ENVELOPE_PERCENTILE: f32 = 0.9995;
/// How far past the goal line the ball's centre is when a goal is awarded.
const GOAL_EVENT_BALL_DEPTH: f32 = 95.5;
const GOAL_LINE_MIN_GOALS: usize = 2;

/// A flat arena surface recovered from car contact.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ArenaSurfacePlane {
    /// Unit normal pointing into the playable space.
    pub normal: glam::Vec3,
    /// Points `p` on the surface satisfy `p · normal = offset`.
    pub offset: f32,
    pub samples: usize,
}

/// What kind of observation an [`ArenaExtent`] rests on, strongest first.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ArenaExtentEvidence {
    /// Cars driving on the surface.
    CarContact,
    /// Ball impacts against the surface.
    BallBounce,
    /// The furthest the ball ever travelled; a lower bound.
    BallEnvelope,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ArenaExtent {
    pub value: f32,
    pub evidence: ArenaExtentEvidence,
    pub samples: usize,
}

/// Where the ball is when a goal is awarded.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ArenaGoalStyle {
    /// Past the end wall, as in Soccar.
    EndWall,
    /// Inside the playable volume, as in Hoops or a free-standing goal.
    Interior,
    /// Below the floor, as in Dropshot.
    Floor,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ArenaGoalObservation {
    pub scoring_team_is_team_0: bool,
    pub ball_position: glam::Vec3,
}

/// Size of the opening behind the end wall, from bodies seen inside it.
///
/// Both dimensions are lower bounds: they grow toward the true mouth as more
/// of it gets visited.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ArenaGoalMouthExtent {
    pub half_width_x: f32,
    pub height_z: f32,
    pub samples: usize,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct ArenaGeometryEstimate {
    /// Every flat surface found, most observed first.
    pub planes: Vec<ArenaSurfacePlane>,
    pub floor_z: Option<ArenaExtent>,
    pub ceiling_z: Option<ArenaExtent>,
    pub side_wall_x: Option<ArenaExtent>,
    pub back_wall_y: Option<ArenaExtent>,
    /// Distance from the origin to the 45° corner walls.
    pub corner_wall_offset: Option<ArenaExtent>,
    pub ball_radius: Option<f32>,
    pub goals: Vec<ArenaGoalObservation>,
    pub goal_style: Option<ArenaGoalStyle>,
    pub goal_mouth: Option<ArenaGoalMouthExtent>,
    pub car_contact_samples: usize,
    pub ball_bounce_samples: usize,
}

impl ArenaGeometryEstimate {
    /// Whether the measurements agree with standard Soccar dimensions.
    ///
    /// `Some(false)` means something measured contradicts the standard arena;
    /// `None` means too little was measured to say either way.
    pub fn is_standard_soccar(&self) -> Option<bool> {
        let expectations = [
            (self.side_wall_x, STANDARD_ARENA_SIDE_WALL_X),
            (self.back_wall_y, STANDARD_ARENA_BACK_WALL_Y),
            (self.ceiling_z, STANDARD_ARENA_CEILING_Z),
            (self.corner_wall_offset, STANDARD_ARENA_CORNER_WALL_OFFSET),
        ];
        let contradicted = expectations.iter().any(|(extent, standard)| {
            extent.is_some_and(|extent| {
                let difference = extent.value - standard;
                match extent.evidence {
                    ArenaExtentEvidence::BallEnvelope => {
                        difference > STANDARD_ARENA_MATCH_TOLERANCE
                    }
                    _ => difference.abs() > STANDARD_ARENA_MATCH_TOLERANCE,
                }
            })
        });
        if contradicted
            || self
                .goal_style
                .is_some_and(|style| style != ArenaGoalStyle::EndWall)
        {
            return Some(false);
        }
        let measured = |extent: Option<ArenaExtent>| {
            extent.is_some_and(|extent| extent.evidence == ArenaExtentEvidence::CarContact)
        };
        (measured(self.side_wall_x) && measured(self.back_wall_y)).then_some(true)
    }

    /// `base` with every dimension this estimate measured differently
    /// replaced by the measurement.
    ///
    /// Measurements within [`STANDARD_ARENA_MATCH_TOLERANCE`] of `base` keep
    /// the exact `base` value, so a standard arena resolves to the standard
    /// constants rather than to a noisy copy of them.
    pub fn refine(&self, base: ArenaGeometry) -> ArenaGeometry {
        let differing = |extent: Option<ArenaExtent>, known: f32| {
            extent
                .filter(|extent| {
                    let difference = extent.value - known;
                    match extent.evidence {
                        ArenaExtentEvidence::BallEnvelope => {
                            difference > STANDARD_ARENA_MATCH_TOLERANCE
                        }
                        _ => difference.abs() > STANDARD_ARENA_MATCH_TOLERANCE,
                    }
                })
                .map(|extent| extent.value)
        };
        let moved = ArenaGeometry {
            floor_z: differing(self.floor_z, base.floor_z).unwrap_or(base.floor_z),
            ceiling_z: differing(self.ceiling_z, base.ceiling_z).unwrap_or(base.ceiling_z),
            side_wall_x: differing(self.side_wall_x, base.side_wall_x).unwrap_or(base.side_wall_x),
            back_wall_y: differing(self.back_wall_y, base.back_wall_y).unwrap_or(base.back_wall_y),
            goal: match base.goal {
                ArenaGoal::Mouth(mouth) => ArenaGoal::Mouth(ArenaGoalMouth {
                    line_y: self
                        .goal_line_y()
                        .filter(|line| (line - mouth.line_y).abs() > STANDARD_ARENA_MATCH_TOLERANCE)
                        .unwrap_or(mouth.line_y),
                    ..mouth
                }),
                goal => goal,
            },
            ..base
        };
        // An unmeasured corner keeps its cut out of the moved walls. Only 45°
        // corner walls are measured.
        let Some(corner_cut) = differing(self.corner_wall_offset, moved.corner_wall_offset())
            .filter(|_| base.corner_cut_x == base.corner_cut_y)
            .map(|offset| {
                (moved.side_wall_x + moved.back_wall_y - offset * std::f32::consts::SQRT_2).max(0.0)
            })
        else {
            return moved;
        };
        ArenaGeometry {
            corner_cut_x: corner_cut,
            corner_cut_y: corner_cut,
            ..moved
        }
    }

    /// The goal line implied by where the ball was when goals were awarded.
    pub fn goal_line_y(&self) -> Option<f32> {
        if self.goal_style == Some(ArenaGoalStyle::Floor) || self.goals.len() < GOAL_LINE_MIN_GOALS
        {
            return None;
        }
        let depth = median(
            self.goals
                .iter()
                .map(|goal| goal.ball_position.y.abs())
                .collect(),
        )?;
        Some(depth - GOAL_EVENT_BALL_DEPTH)
    }
}

/// The arena `replay` was played in: the known geometry for its map when
/// there is one, otherwise standard Soccar corrected by whatever the replay's
/// own motion measures differently.
///
/// Measuring costs a full extra pass over the replay, so stats collectors
/// only look the map name up unless handed this result.
pub fn resolve_arena_geometry(replay: &boxcars::Replay) -> SubtrActorResult<ArenaGeometry> {
    let known = replay
        .properties
        .iter()
        .find(|(key, _)| key == "MapName")
        .and_then(|(_, value)| value.as_string())
        .and_then(ArenaGeometry::for_map_name);
    if let Some(known) = known {
        return Ok(known);
    }
    let replay_data = ReplayDataCollector::new().get_replay_data(replay)?;
    Ok(estimate_arena_geometry(&replay_data).refine(ArenaGeometry::STANDARD_SOCCAR))
}

#[derive(Debug, Clone, Copy)]
struct SurfaceSample {
    point: glam::Vec3,
    normal: glam::Vec3,
}

#[derive(Debug, Clone, Copy)]
struct BallBounce {
    center: glam::Vec3,
    normal: glam::Vec3,
}

/// Estimates the arena a replay was played in from its car and ball motion.
pub fn estimate_arena_geometry(replay_data: &ReplayData) -> ArenaGeometryEstimate {
    let contact_samples = car_contact_samples(replay_data);
    let bounces = ball_bounces(replay_data);
    let planes = fit_planes(&contact_samples);

    let floor_z = strongest_plane(&planes, glam::Vec3::Z).map(|plane| ArenaExtent {
        value: plane.offset,
        evidence: ArenaExtentEvidence::CarContact,
        samples: plane.samples,
    });
    let floor = floor_z.map_or(0.0, |extent| extent.value);
    let ball_radius = densest_cluster(
        bounces
            .iter()
            .filter(|bounce| bounce.normal.z > BOUNCE_AXIS_MIN_COSINE)
            .map(|bounce| bounce.center.z - floor)
            .collect(),
    )
    .map(|(radius, _)| radius);

    let ball_positions = ball_positions(replay_data);
    let outer_planes = outer_wall_planes(&planes, &ball_positions);
    let ceiling_z = opposing_wall_extent(&outer_planes, glam::Vec3::Z, false).or_else(|| {
        let radius = ball_radius?;
        let (center_z, samples) = densest_cluster(
            bounces
                .iter()
                .filter(|bounce| bounce.normal.z < -BOUNCE_AXIS_MIN_COSINE)
                .map(|bounce| bounce.center.z)
                .collect(),
        )?;
        Some(ArenaExtent {
            value: center_z + radius,
            evidence: ArenaExtentEvidence::BallBounce,
            samples,
        })
    });
    let side_wall_x = opposing_wall_extent(&outer_planes, glam::Vec3::X, true).or_else(|| {
        let radius = ball_radius?;
        if ball_positions.len() < ENVELOPE_MIN_BALL_FRAMES {
            return None;
        }
        let mut reach: Vec<f32> = ball_positions.iter().map(|point| point.x.abs()).collect();
        Some(ArenaExtent {
            value: percentile(&mut reach, ENVELOPE_PERCENTILE)? + radius,
            evidence: ArenaExtentEvidence::BallEnvelope,
            samples: ball_positions.len(),
        })
    });
    let back_wall_y = opposing_wall_extent(&outer_planes, glam::Vec3::Y, true);
    let corner_wall_offset = corner_wall_extent(&outer_planes);

    let goals = goal_observations(replay_data);
    let goal_style = goal_style(&goals, floor, ball_radius, back_wall_y);
    let goal_mouth = (goal_style == Some(ArenaGoalStyle::EndWall))
        .then(|| {
            goal_mouth_extent(
                replay_data,
                &ball_positions,
                back_wall_y?.value,
                ball_radius,
            )
        })
        .flatten();

    ArenaGeometryEstimate {
        planes,
        floor_z,
        ceiling_z,
        side_wall_x,
        back_wall_y,
        corner_wall_offset,
        ball_radius,
        goals,
        goal_style,
        goal_mouth,
        car_contact_samples: contact_samples.len(),
        ball_bounce_samples: bounces.len(),
    }
}

fn car_contact_samples(replay_data: &ReplayData) -> Vec<SurfaceSample> {
    let mut samples = Vec::new();
    for (_, player) in &replay_data.frame_data.players {
        let mut previous: Option<(glam::Vec3, glam::Vec3)> = None;
        for frame in player.frames() {
            let PlayerFrame::Data { rigid_body, .. } = frame else {
                previous = None;
                continue;
            };
            let position = vec_to_glam(&rigid_body.location);
            let up = quat_to_glam(&rigid_body.rotation) * glam::Vec3::Z;
            let velocity = rigid_body
                .linear_velocity
                .as_ref()
                .map_or(glam::Vec3::ZERO, vec_to_glam);
            let settled = velocity.dot(up).abs() < CONTACT_MAX_NORMAL_SPEED;
            if settled
                && let Some((previous_position, previous_up)) = previous
                && previous_up.dot(up) > CONTACT_MIN_UP_AGREEMENT
                && (position - previous_position).dot(up).abs() < CONTACT_MAX_NORMAL_DRIFT
                && position.distance(previous_position) > CONTACT_MIN_TRAVEL
            {
                samples.push(SurfaceSample {
                    point: position - up * CAR_SURFACE_REST_HEIGHT,
                    normal: up,
                });
            }
            previous = settled.then_some((position, up));
        }
    }
    samples
}

fn ball_positions(replay_data: &ReplayData) -> Vec<glam::Vec3> {
    replay_data
        .frame_data
        .ball_data
        .frames()
        .iter()
        .filter_map(|frame| match frame {
            BallFrame::Data { rigid_body } => Some(vec_to_glam(&rigid_body.location)),
            BallFrame::Empty => None,
        })
        .collect()
}

fn ball_bounces(replay_data: &ReplayData) -> Vec<BallBounce> {
    let frames = replay_data.frame_data.ball_data.frames();
    let metadata = &replay_data.frame_data.metadata_frames;
    let mut bounces = Vec::new();
    for index in 1..frames.len().min(metadata.len()) {
        let (BallFrame::Data { rigid_body: before }, BallFrame::Data { rigid_body: after }) =
            (&frames[index - 1], &frames[index])
        else {
            continue;
        };
        let dt = metadata[index].time - metadata[index - 1].time;
        if !(f32::EPSILON..BOUNCE_MAX_FRAME_SECONDS).contains(&dt) {
            continue;
        }
        let velocity_of = |body: &boxcars::RigidBody| {
            body.linear_velocity
                .as_ref()
                .map_or(glam::Vec3::ZERO, vec_to_glam)
        };
        let (position_before, velocity_before) =
            (vec_to_glam(&before.location), velocity_of(before));
        let (position_after, velocity_after) = (vec_to_glam(&after.location), velocity_of(after));
        let impulse = velocity_after
            - velocity_before
            - glam::Vec3::new(0.0, 0.0, STANDARD_BALL_GRAVITY_Z * dt);
        if impulse.length() < BOUNCE_MIN_IMPULSE {
            continue;
        }
        let car_nearby = replay_data.frame_data.players.iter().any(|(_, player)| {
            [index - 1, index].into_iter().any(|frame_index| {
                matches!(
                    player.frames().get(frame_index),
                    Some(PlayerFrame::Data { rigid_body, .. })
                        if vec_to_glam(&rigid_body.location).distance(position_after)
                            < BOUNCE_MIN_CAR_DISTANCE
                )
            })
        });
        if car_nearby {
            continue;
        }
        // The impact happened between the two frames, where the incoming and
        // outgoing straight-line paths meet.
        let closing = velocity_before - velocity_after;
        let impact_time = ((position_after - velocity_after * dt - position_before).dot(closing)
            / closing.length_squared())
        .clamp(0.0, dt);
        bounces.push(BallBounce {
            center: position_before + velocity_before * impact_time,
            normal: impulse.normalize(),
        });
    }
    bounces
}

fn fit_planes(samples: &[SurfaceSample]) -> Vec<ArenaSurfacePlane> {
    let mut cells: BTreeMap<[i32; 3], (usize, glam::Vec3)> = BTreeMap::new();
    for sample in samples {
        let key = (sample.normal * NORMAL_CELL_RESOLUTION)
            .round()
            .to_array()
            .map(|component| component as i32);
        let cell = cells.entry(key).or_insert((0, glam::Vec3::ZERO));
        cell.0 += 1;
        cell.1 += sample.normal;
    }
    let mut cells: Vec<(usize, glam::Vec3)> = cells
        .into_values()
        .filter(|(count, _)| *count >= NORMAL_CELL_MIN_SAMPLES)
        .collect();
    cells.sort_by_key(|(count, _)| std::cmp::Reverse(*count));

    let mut directions: Vec<glam::Vec3> = Vec::new();
    for (_, normal_sum) in cells {
        let direction = normal_sum.normalize();
        if directions
            .iter()
            .all(|accepted| accepted.dot(direction) < DIRECTION_MIN_SEPARATION_COSINE)
        {
            directions.push(direction);
            if directions.len() == MAX_DIRECTIONS {
                break;
            }
        }
    }

    let mut planes: Vec<ArenaSurfacePlane> = directions
        .into_iter()
        .flat_map(|direction| planes_along_direction(samples, direction))
        .collect();
    planes.sort_by_key(|plane| std::cmp::Reverse(plane.samples));
    planes
}

fn planes_along_direction(
    samples: &[SurfaceSample],
    direction: glam::Vec3,
) -> Vec<ArenaSurfacePlane> {
    let members: Vec<(f32, glam::Vec3)> = samples
        .iter()
        .filter(|sample| sample.normal.dot(direction) > DIRECTION_MEMBER_MIN_COSINE)
        .map(|sample| (sample.point.dot(direction), sample.normal))
        .collect();
    let bin_of = |offset: f32| (offset / OFFSET_BIN).round() as i32;
    let mut histogram: BTreeMap<i32, usize> = BTreeMap::new();
    for (offset, _) in &members {
        *histogram.entry(bin_of(*offset)).or_default() += 1;
    }
    let mut bins: Vec<(i32, usize)> = histogram
        .iter()
        .map(|(bin, count)| (*bin, *count))
        .collect();
    bins.sort_by_key(|(bin, count)| (std::cmp::Reverse(*count), *bin));

    let mut peaks: Vec<i32> = Vec::new();
    let mut planes = Vec::new();
    for (bin, _) in bins {
        if planes.len() == MAX_PLANES_PER_DIRECTION {
            break;
        }
        if peaks
            .iter()
            .any(|peak| (peak - bin).abs() <= OFFSET_PEAK_SUPPRESSION_BINS)
        {
            continue;
        }
        let in_peak = |offset: f32| (bin_of(offset) - bin).abs() <= OFFSET_PEAK_HALF_WIDTH_BINS;
        let offsets: Vec<f32> = members
            .iter()
            .filter(|(offset, _)| in_peak(*offset))
            .map(|(offset, _)| *offset)
            .collect();
        let samples_in_peak = offsets.len();
        if samples_in_peak < PLANE_MIN_SAMPLES
            || (samples_in_peak as f32) < members.len() as f32 * PLANE_MIN_DIRECTION_SHARE
        {
            continue;
        }
        let normal = members
            .iter()
            .filter(|(offset, _)| in_peak(*offset))
            .map(|(_, normal)| *normal)
            .sum::<glam::Vec3>()
            .normalize();
        if let Some(offset) = median(offsets) {
            peaks.push(bin);
            planes.push(ArenaSurfacePlane {
                normal,
                offset,
                samples: samples_in_peak,
            });
        }
    }
    planes
}

/// Keeps the planes that bound the arena rather than stand inside it.
///
/// The ball only gets past a boundary through an opening such as a goal
/// mouth, so wherever it is seen behind a plane it stays within a narrow
/// span. Behind a pillar or other interior surface it roams freely.
fn outer_wall_planes(
    planes: &[ArenaSurfacePlane],
    ball_positions: &[glam::Vec3],
) -> Vec<ArenaSurfacePlane> {
    planes
        .iter()
        .copied()
        .filter(|plane| {
            let behind: Vec<glam::Vec3> = ball_positions
                .iter()
                .copied()
                .filter(|point| point.dot(plane.normal) < plane.offset)
                .collect();
            let (first, second) = plane.normal.any_orthonormal_pair();
            let span = [first, second]
                .into_iter()
                .filter_map(|lateral| {
                    let mut reach: Vec<f32> =
                        behind.iter().map(|point| point.dot(lateral)).collect();
                    Some(percentile(&mut reach, 0.99)? - percentile(&mut reach, 0.01)?)
                })
                .fold(0.0, f32::max);
            span <= OUTER_WALL_MAX_OPENING_SPAN
        })
        .collect()
}

fn strongest_plane(planes: &[ArenaSurfacePlane], normal: glam::Vec3) -> Option<ArenaSurfacePlane> {
    planes
        .iter()
        .filter(|plane| plane.normal.dot(normal) > AXIS_ALIGNED_MIN_COSINE)
        .max_by_key(|plane| plane.samples)
        .copied()
}

/// Distance from the origin to the walls facing each other along `axis`,
/// averaged over whichever of the two sides was observed.
fn opposing_wall_extent(
    planes: &[ArenaSurfacePlane],
    axis: glam::Vec3,
    both_sides: bool,
) -> Option<ArenaExtent> {
    let sides = [
        strongest_plane(planes, -axis),
        both_sides.then(|| strongest_plane(planes, axis)).flatten(),
    ];
    weighted_distance(sides.into_iter().flatten())
}

fn corner_wall_extent(planes: &[ArenaSurfacePlane]) -> Option<ArenaExtent> {
    let diagonal = std::f32::consts::FRAC_1_SQRT_2;
    weighted_distance(planes.iter().copied().filter(|plane| {
        plane.normal.z.abs() < CORNER_COMPONENT_TOLERANCE
            && (plane.normal.x.abs() - diagonal).abs() < CORNER_COMPONENT_TOLERANCE
            && (plane.normal.y.abs() - diagonal).abs() < CORNER_COMPONENT_TOLERANCE
    }))
}

fn weighted_distance(planes: impl Iterator<Item = ArenaSurfacePlane>) -> Option<ArenaExtent> {
    let (weighted_sum, samples) = planes.fold((0.0, 0), |(sum, samples), plane| {
        (
            sum - plane.offset * plane.samples as f32,
            samples + plane.samples,
        )
    });
    (samples > 0).then(|| ArenaExtent {
        value: weighted_sum / samples as f32,
        evidence: ArenaExtentEvidence::CarContact,
        samples,
    })
}

fn goal_observations(replay_data: &ReplayData) -> Vec<ArenaGoalObservation> {
    let frames = replay_data.frame_data.ball_data.frames();
    replay_data
        .goal_events
        .iter()
        .filter_map(|goal| {
            let last = goal.frame.min(frames.len().checked_sub(1)?);
            let ball_position =
                frames[..=last]
                    .iter()
                    .rev()
                    .take(10)
                    .find_map(|frame| match frame {
                        BallFrame::Data { rigid_body } => Some(vec_to_glam(&rigid_body.location)),
                        BallFrame::Empty => None,
                    })?;
            Some(ArenaGoalObservation {
                scoring_team_is_team_0: goal.scoring_team_is_team_0,
                ball_position,
            })
        })
        .collect()
}

fn goal_style(
    goals: &[ArenaGoalObservation],
    floor_z: f32,
    ball_radius: Option<f32>,
    back_wall_y: Option<ArenaExtent>,
) -> Option<ArenaGoalStyle> {
    let style_of = |goal: &ArenaGoalObservation| {
        if goal.ball_position.z < floor_z + ball_radius.unwrap_or(0.0) * 0.5 {
            Some(ArenaGoalStyle::Floor)
        } else if goal.ball_position.y.abs() > back_wall_y?.value {
            Some(ArenaGoalStyle::EndWall)
        } else {
            Some(ArenaGoalStyle::Interior)
        }
    };
    let mut counts: BTreeMap<u8, (usize, ArenaGoalStyle)> = BTreeMap::new();
    for style in goals.iter().filter_map(style_of) {
        counts.entry(style as u8).or_insert((0, style)).0 += 1;
    }
    counts
        .into_values()
        .max_by_key(|(count, _)| *count)
        .map(|(_, style)| style)
}

fn goal_mouth_extent(
    replay_data: &ReplayData,
    ball_positions: &[glam::Vec3],
    back_wall_y: f32,
    ball_radius: Option<f32>,
) -> Option<ArenaGoalMouthExtent> {
    let radius = ball_radius.unwrap_or(0.0);
    let inside = |point: &glam::Vec3| point.y.abs() > back_wall_y;
    let ball_inside = ball_positions
        .iter()
        .filter(|point| inside(point))
        .map(|point| (point.x.abs() + radius, point.z + radius));
    let cars_inside = replay_data
        .frame_data
        .players
        .iter()
        .flat_map(|(_, player)| player.frames())
        .filter_map(|frame| match frame {
            PlayerFrame::Data { rigid_body, .. } => Some(vec_to_glam(&rigid_body.location)),
            PlayerFrame::Empty => None,
        })
        .filter(|point| inside(point))
        .map(|point| (point.x.abs(), point.z));
    let (half_width_x, height_z, samples) = ball_inside.chain(cars_inside).fold(
        (0.0_f32, 0.0_f32, 0),
        |(half_width, height, samples), (x, z)| (half_width.max(x), height.max(z), samples + 1),
    );
    (samples > 0).then_some(ArenaGoalMouthExtent {
        half_width_x,
        height_z,
        samples,
    })
}

fn median(mut values: Vec<f32>) -> Option<f32> {
    percentile(&mut values, 0.5)
}

/// Median and size of the tightest group of values, ignoring stray outliers.
fn densest_cluster(mut values: Vec<f32>) -> Option<(f32, usize)> {
    values.sort_by(f32::total_cmp);
    let (start, count) = (0..values.len())
        .map(|start| {
            let end =
                values.partition_point(|value| *value <= values[start] + BOUNCE_CLUSTER_WIDTH);
            (start, end - start)
        })
        .max_by_key(|(start, count)| (*count, std::cmp::Reverse(*start)))?;
    (count >= BOUNCE_MIN_SAMPLES).then(|| (values[start + count / 2], count))
}

fn percentile(values: &mut [f32], fraction: f32) -> Option<f32> {
    values.sort_by(f32::total_cmp);
    let index = (values.len().checked_sub(1)? as f32 * fraction).round() as usize;
    values.get(index).copied()
}

#[cfg(test)]
#[path = "arena_geometry_estimate_tests.rs"]
mod tests;
