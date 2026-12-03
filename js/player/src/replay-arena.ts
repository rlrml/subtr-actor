import type { RawArenaGeometry, RawReplayFramesData } from "./raw-types";

export type ReplayArena = RawArenaGeometry;

export const STANDARD_SOCCAR_ARENA: ReplayArena = {
  floor_z: 0,
  ceiling_z: 2044,
  side_wall_x: 4096,
  back_wall_y: 5120,
  corner_cut_x: 1152,
  corner_cut_y: 1152,
  side_joint_radius: 900,
  end_joint_radius: 900,
  floor_ramp_radius: 256,
  ceiling_ramp_radius: 512,
  goal: { Mouth: { line_y: 5120, half_width_x: 892.755, height_z: 642.775 } },
  floor: "Flat",
};

const STANDARD_MATCH_TOLERANCE = 1;

/**
 * The arena a replay was played in. `null` is an arena with no described
 * shape (a Knockout platform). Replay data exported before arenas were
 * included is standard Soccar.
 */
export function resolveReplayArena(raw: Pick<RawReplayFramesData, "arena">): ReplayArena | null {
  return raw.arena === undefined ? STANDARD_SOCCAR_ARENA : raw.arena;
}

export function isStandardSoccarArena(arena: ReplayArena | null): boolean {
  if (!arena || typeof arena.goal !== "object" || !("Mouth" in arena.goal)) {
    return false;
  }
  if ((arena.floor ?? "Flat") !== "Flat" || arena.pillars != null) {
    return false;
  }
  const standard = STANDARD_SOCCAR_ARENA;
  const standardMouth = (standard.goal as { Mouth: { line_y: number; half_width_x: number } })
    .Mouth;
  const pairs: Array<[number, number]> = [
    [arena.floor_z, standard.floor_z],
    [arena.ceiling_z, standard.ceiling_z],
    [arena.side_wall_x, standard.side_wall_x],
    [arena.back_wall_y, standard.back_wall_y],
    [arena.corner_cut_x, standard.corner_cut_x],
    [arena.corner_cut_y, standard.corner_cut_y],
    [arena.goal.Mouth.line_y, standardMouth.line_y],
    [arena.goal.Mouth.half_width_x, standardMouth.half_width_x],
  ];
  return pairs.every(([value, expected]) => Math.abs(value - expected) <= STANDARD_MATCH_TOLERANCE);
}

export type ArenaPoint = readonly [x: number, y: number];

/** Height of the arena floor surface directly beneath `(x, y)`. */
export function arenaFloorZAt(arena: ReplayArena, x: number, y: number): number {
  const floor = arena.floor ?? "Flat";
  if (floor === "Flat") {
    return arena.floor_z;
  }
  if ("Banked" in floor) {
    const { center_flat_half_width_x, end_narrowing_per_y2, curvature } = floor.Banked;
    const flatHalfX = Math.max(0, center_flat_half_width_x - end_narrowing_per_y2 * y * y);
    const bankDx = Math.max(0, Math.abs(x) - flatHalfX);
    return arena.floor_z + curvature * bankDx * bankDx;
  }
  const {
    ramp_start_x,
    ramp_end_x,
    shelf_base_z,
    shelf_slope_x,
    corner_rise_start_y,
    corner_rise_slope_y,
  } = floor.SideShelves;
  const absX = Math.abs(x);
  if (absX <= ramp_start_x) {
    return arena.floor_z;
  }
  const shelfZ =
    shelf_base_z +
    shelf_slope_x * Math.max(0, absX - ramp_end_x) +
    corner_rise_slope_y * Math.max(0, Math.abs(y) - corner_rise_start_y);
  if (absX >= ramp_end_x || ramp_end_x <= ramp_start_x) {
    return arena.floor_z + shelfZ;
  }
  const t = (absX - ramp_start_x) / (ramp_end_x - ramp_start_x);
  const smooth = t * t * (3 - 2 * t);
  return arena.floor_z + shelfZ * smooth;
}

/** Counter-clockwise footprints of an arena's interior pillars, if any. */
export function arenaPillarOutlines(arena: ReplayArena): ArenaPoint[][] {
  const pillars = arena.pillars;
  if (!pillars) {
    return [];
  }
  const { inner_x, outer_x, half_length_y } = pillars;
  return [
    [
      [inner_x, -half_length_y],
      [outer_x, 0],
      [inner_x, half_length_y],
    ],
    [
      [-inner_x, half_length_y],
      [-outer_x, 0],
      [-inner_x, -half_length_y],
    ],
  ];
}

/**
 * The corners where the arena's flat walls would meet, counter-clockwise from
 * the +x side. Walls of zero length (the Dropshot hexagon has no side walls)
 * contribute no corner.
 */
export function arenaWallCorners(arena: ReplayArena): ArenaPoint[] {
  const sideX = arena.side_wall_x;
  const backY = arena.back_wall_y;
  const sideEndY = backY - arena.corner_cut_y;
  const backEndX = sideX - arena.corner_cut_x;
  const corners: ArenaPoint[] = [
    [sideX, -sideEndY],
    [sideX, sideEndY],
    [backEndX, backY],
    [-backEndX, backY],
    [-sideX, sideEndY],
    [-sideX, -sideEndY],
    [-backEndX, -backY],
    [backEndX, -backY],
  ];
  return corners.filter((corner, index) => {
    const previous = corners[(index + corners.length - 1) % corners.length]!;
    return Math.hypot(corner[0] - previous[0], corner[1] - previous[1]) > 1e-3;
  });
}

export interface ArenaWallPoint {
  point: ArenaPoint;
  /** Outward unit normal of the wall there. */
  normal: ArenaPoint;
}

/**
 * The line the arena's flat walls stand on, with the joints between them
 * rounded, counter-clockwise.
 */
export function arenaWallOutline(arena: ReplayArena, segmentsPerJoint = 12): ArenaWallPoint[] {
  const corners = arenaWallCorners(arena);
  const count = corners.length;
  const wallLengths = corners.map((corner, index) => {
    const next = corners[(index + 1) % count]!;
    return Math.hypot(next[0] - corner[0], next[1] - corner[1]);
  });
  const joints = corners.map((corner, index) => {
    const previous = corners[(index + count - 1) % count]!;
    const next = corners[(index + 1) % count]!;
    const inLength = wallLengths[(index + count - 1) % count]!;
    const outLength = wallLengths[index]!;
    const inDirection = [
      (corner[0] - previous[0]) / inLength,
      (corner[1] - previous[1]) / inLength,
    ];
    const outDirection = [(next[0] - corner[0]) / outLength, (next[1] - corner[1]) / outLength];
    const turn = Math.acos(
      Math.max(
        -1,
        Math.min(1, inDirection[0]! * outDirection[0]! + inDirection[1]! * outDirection[1]!),
      ),
    );
    const jointRadius =
      Math.abs(Math.abs(corner[1]) - arena.back_wall_y) < 1e-3
        ? arena.end_joint_radius
        : arena.side_joint_radius;
    return { inDirection, outDirection, turn, tangent: jointRadius * Math.tan(turn / 2) };
  });
  // Two joints that want more of a wall than it has share it in proportion.
  const fitTangent = (tangent: number, neighbor: number, length: number) =>
    tangent + neighbor > length ? (length * tangent) / (tangent + neighbor) : tangent;

  const outline: ArenaWallPoint[] = [];
  for (let index = 0; index < count; index += 1) {
    const corner = corners[index]!;
    const { inDirection, outDirection, turn, tangent } = joints[index]!;
    const tangentLength = Math.min(
      fitTangent(
        tangent,
        joints[(index + count - 1) % count]!.tangent,
        wallLengths[(index + count - 1) % count]!,
      ),
      fitTangent(tangent, joints[(index + 1) % count]!.tangent, wallLengths[index]!),
    );
    if (turn < 1e-3 || tangentLength < 1) {
      // The outline runs counter-clockwise, so outward is to the right.
      const normal = [inDirection[1]! + outDirection[1]!, -inDirection[0]! - outDirection[0]!];
      const length = Math.hypot(normal[0]!, normal[1]!);
      outline.push({ point: corner, normal: [normal[0]! / length, normal[1]! / length] });
      continue;
    }
    const radius = tangentLength / Math.tan(turn / 2);
    const start: ArenaPoint = [
      corner[0] - inDirection[0]! * tangentLength,
      corner[1] - inDirection[1]! * tangentLength,
    ];
    const center = [start[0] - inDirection[1]! * radius, start[1] + inDirection[0]! * radius];
    const startAngle = Math.atan2(start[1] - center[1]!, start[0] - center[0]!);
    for (let step = 0; step <= segmentsPerJoint; step += 1) {
      const angle = startAngle + (turn * step) / segmentsPerJoint;
      const normal: ArenaPoint = [Math.cos(angle), Math.sin(angle)];
      outline.push({
        point: [center[0]! + normal[0] * radius, center[1]! + normal[1] * radius],
        normal,
      });
    }
  }
  return outline;
}

/** A wall outline moved toward the inside of the arena. */
export function insetWallOutline(outline: readonly ArenaWallPoint[], inset: number): ArenaPoint[] {
  return outline.map(({ point, normal }) => [
    point[0] - normal[0] * inset,
    point[1] - normal[1] * inset,
  ]);
}

/** The whole floor, out to where the walls stand. */
export function arenaFloorOutline(arena: ReplayArena, segmentsPerJoint = 12): ArenaPoint[] {
  return insetWallOutline(arenaWallOutline(arena, segmentsPerJoint), 0);
}

export interface ArenaWallProfilePoint {
  /** Distance inside the flat part of the wall. */
  inset: number;
  z: number;
}

/**
 * A wall's cross-section from the floor to the ceiling: a quarter pipe out of
 * the floor, the flat wall, and the curve into the ceiling.
 */
export function arenaWallProfile(
  arena: ReplayArena,
  segmentsPerCurve = 8,
): ArenaWallProfilePoint[] {
  const height = arena.ceiling_z - arena.floor_z;
  const floorRadius = Math.min(arena.floor_ramp_radius, height / 2);
  const ceilingRadius = Math.min(arena.ceiling_ramp_radius, height / 2);
  const profile: ArenaWallProfilePoint[] = [];
  for (let step = 0; step <= segmentsPerCurve; step += 1) {
    const angle = (step / segmentsPerCurve) * (Math.PI / 2);
    profile.push({
      inset: floorRadius * (1 - Math.sin(angle)),
      z: arena.floor_z + floorRadius * (1 - Math.cos(angle)),
    });
  }
  for (let step = 0; step <= segmentsPerCurve; step += 1) {
    const angle = (step / segmentsPerCurve) * (Math.PI / 2);
    profile.push({
      inset: ceilingRadius * (1 - Math.cos(angle)),
      z: arena.ceiling_z - ceilingRadius * (1 - Math.sin(angle)),
    });
  }
  return profile;
}

/** The part of a polygon on one side of midfield. */
export function clipOutlineToHalf(
  outline: readonly ArenaPoint[],
  positiveY: boolean,
): ArenaPoint[] {
  const sign = positiveY ? 1 : -1;
  const clipped: ArenaPoint[] = [];
  for (let index = 0; index < outline.length; index += 1) {
    const current = outline[index]!;
    const next = outline[(index + 1) % outline.length]!;
    const currentInside = current[1] * sign >= 0;
    const nextInside = next[1] * sign >= 0;
    if (currentInside) {
      clipped.push(current);
    }
    if (currentInside !== nextInside) {
      const t = current[1] / (current[1] - next[1]);
      clipped.push([current[0] + (next[0] - current[0]) * t, 0]);
    }
  }
  return clipped;
}

export type ReplayBallShape =
  { kind: "sphere"; radius: number } | { kind: "puck"; radius: number; height: number };

/** Rendered radius of the standard ball. */
export const STANDARD_BALL_RENDER_RADIUS = 92.75;

const STANDARD_BALL_COLLISION_RADIUS = 91.25;
const RENDER_RADIUS_PER_COLLISION_RADIUS =
  STANDARD_BALL_RENDER_RADIUS / STANDARD_BALL_COLLISION_RADIUS;

/**
 * The shape of the ball a replay is played with, from its ball archetype.
 * `null` is a mode with no ball at all (Knockout).
 */
export function resolveReplayBallShape(raw: {
  meta?: { game_type?: { game_mode?: string; ball_archetype?: string | null } };
}): ReplayBallShape | null {
  const gameType = raw.meta?.game_type;
  const archetype = (gameType?.ball_archetype ?? "").toLowerCase();
  if (!archetype && gameType?.game_mode === "Knockout") {
    return null;
  }
  if (archetype.includes("puck")) {
    return { kind: "puck", radius: 114.25, height: 62.5 };
  }
  if (archetype.includes("basketball")) {
    return { kind: "sphere", radius: 96.3831 * RENDER_RADIUS_PER_COLLISION_RADIUS };
  }
  if (archetype.includes("breakout")) {
    return { kind: "sphere", radius: 100.2565 * RENDER_RADIUS_PER_COLLISION_RADIUS };
  }
  return { kind: "sphere", radius: STANDARD_BALL_RENDER_RADIUS };
}

const GROUND_HEIGHT_BIN = 16;
const GROUND_HEIGHT_SAMPLE_STRIDE = 5;
/** Height of a resting car's center above the surface it stands on. */
const CAR_REST_HEIGHT = 17;

/**
 * The height of the surface cars spend the most time driving on, for arenas
 * with no described floor.
 */
export function estimateGroundHeight(
  players: ReadonlyArray<{
    frames: ReadonlyArray<{ position: { z: number } | null; up: { z: number } | null }>;
  }>,
): number {
  const counts = new Map<number, number>();
  for (const player of players) {
    for (let index = 0; index < player.frames.length; index += GROUND_HEIGHT_SAMPLE_STRIDE) {
      const frame = player.frames[index]!;
      if (!frame.position || !frame.up || frame.up.z < 0.95) {
        continue;
      }
      const bin = Math.round(frame.position.z / GROUND_HEIGHT_BIN);
      counts.set(bin, (counts.get(bin) ?? 0) + 1);
    }
  }
  let bestBin: number | null = null;
  let bestCount = 0;
  for (const [bin, count] of counts) {
    if (count > bestCount) {
      bestBin = bin;
      bestCount = count;
    }
  }
  return bestBin === null ? 0 : bestBin * GROUND_HEIGHT_BIN - CAR_REST_HEIGHT;
}
