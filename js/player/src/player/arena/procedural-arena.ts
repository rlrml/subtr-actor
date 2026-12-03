/**
 * An arena drawn from its `ArenaGeometry` rather than from a stadium model:
 * floor, wall cage, ceiling outline and goals for the maps the standard
 * stadium mesh does not fit.
 *
 * Geometry is authored in replay coordinates (Z-up) and emitted in the
 * scene's Y-up space.
 */
import * as THREE from "three";
import {
  arenaFloorZAt,
  arenaPillarOutlines,
  arenaWallCorners,
  arenaWallOutline,
  arenaWallProfile,
  clipOutlineToHalf,
  insetWallOutline,
  type ArenaPoint,
  type ArenaWallPoint,
  type ArenaWallProfilePoint,
  type ReplayArena,
} from "../../replay-arena";
import type { ReplayDropshotFloor } from "../../replay-dropshot";
import { buildDropshotFloor } from "./dropshot-floor";

const TEAM_COLORS = [0x2f7dff, 0xff8a1f] as const;
const FLOOR_COLOR = 0x1a222d;
const LINE_COLOR = 0xd8e4f2;
const WALL_COLOR = 0x8fb0d8;
const GOAL_DEPTH = 880;
const GOAL_AREA_DEPTH = 1000;
const GOAL_AREA_EXTRA_HALF_WIDTH = 500;
const CENTER_CIRCLE_RADIUS = 1000;
/** Distance from midfield over which trim fades from neutral to team color. */
const MIDFIELD_BLEND = 700;
const FLOOR_TEXTURE_WIDTH = 128;
const FLOOR_TEXTURE_LENGTH = 512;
/** Mown bands from midfield to each end. */
const FLOOR_STRIPES_PER_HALF = 7;
const FLOOR_STRIPE_SHADE = 0.84;
/** How far each team's color is mixed into the floor: at midfield, added by the
 * far end, and added again at the goal. */
const FLOOR_TINT_MIDFIELD = 0.035;
const FLOOR_TINT_END = 0.085;
const FLOOR_TINT_GOAL = 0.2;
/** Reach of the glow round each goal, as a fraction of the half length. */
const FLOOR_GOAL_GLOW_REACH = 0.42;
const OPEN_GROUND_SIZE = 24000;
const OPEN_GROUND_GRID_SPACING = 1000;

export interface ProceduralArena {
  group: THREE.Group;
  /** Solid surfaces drawings and pings can land on. */
  raycastMeshes: THREE.Mesh[];
  /** Brings the parts of the arena that change during a replay to a time. */
  update?(time: number): void;
  dispose(): void;
}

function toScene(x: number, y: number, z: number): THREE.Vector3 {
  return new THREE.Vector3(x, z, y);
}

/** The team defending the half at the given side of midfield. */
function defendingTeam(positiveY: boolean): 0 | 1 {
  return positiveY ? 1 : 0;
}

function lineMaterial(color: number, opacity: number): THREE.LineBasicMaterial {
  return new THREE.LineBasicMaterial({ color, transparent: opacity < 1, opacity });
}

/** A color that is `neutral` at midfield and leans to the team defending `y`. */
function teamTint(y: number, neutral: number, mix: number): THREE.Color {
  const amount = mix * THREE.MathUtils.smoothstep(Math.abs(y), 0, MIDFIELD_BLEND);
  return new THREE.Color(neutral).lerp(new THREE.Color(TEAM_COLORS[defendingTeam(y > 0)]), amount);
}

/** Scene-space points colored by the half each is in. */
function teamTintAttribute(
  points: readonly THREE.Vector3[],
  neutral: number,
  mix: number,
): THREE.Float32BufferAttribute {
  return new THREE.Float32BufferAttribute(
    points.flatMap((point) => teamTint(point.z, neutral, mix).toArray()),
    3,
  );
}

/** A line that takes on the color of the team whose half it runs through. */
function teamLine(
  points: THREE.Vector3[],
  opacity: number,
  mix: number,
  closed = true,
): THREE.Line {
  const geometry = new THREE.BufferGeometry().setFromPoints(points);
  geometry.setAttribute("color", teamTintAttribute(points, WALL_COLOR, mix));
  const material = new THREE.LineBasicMaterial({
    vertexColors: true,
    transparent: opacity < 1,
    opacity,
  });
  return closed
    ? new THREE.LineLoop(geometry, material)
    : new THREE.LineSegments(geometry, material);
}

function closedLine(points: THREE.Vector3[], material: THREE.Material): THREE.LineLoop {
  return new THREE.LineLoop(new THREE.BufferGeometry().setFromPoints(points), material);
}

function lineSegments(points: THREE.Vector3[], material: THREE.Material): THREE.LineSegments {
  return new THREE.LineSegments(new THREE.BufferGeometry().setFromPoints(points), material);
}

function floorGeometry(outline: readonly ArenaPoint[], z: number): THREE.BufferGeometry {
  const shape = new THREE.Shape(outline.map(([x, y]) => new THREE.Vector2(x, y)));
  const geometry = new THREE.ShapeGeometry(shape);
  // Shape space (x, y) -> scene (x, 0, y).
  geometry.rotateX(Math.PI / 2);
  geometry.translate(0, z, 0);
  return geometry;
}

/** Intersects a horizontal line `y` with a convex polygon `outline`, returning `[minX, maxX]`. */
function outlineXSpanAtY(outline: readonly ArenaPoint[], y: number): [number, number] | null {
  let minX = Infinity;
  let maxX = -Infinity;
  const count = outline.length;
  for (let index = 0; index < count; index += 1) {
    const [x0, y0] = outline[index]!;
    const [x1, y1] = outline[(index + 1) % count]!;
    const minY = Math.min(y0, y1);
    const maxY = Math.max(y0, y1);
    if (y < minY - 1e-6 || y > maxY + 1e-6) {
      continue;
    }
    if (Math.abs(y1 - y0) < 1e-6) {
      minX = Math.min(minX, x0, x1);
      maxX = Math.max(maxX, x0, x1);
    } else {
      const t = Math.max(0, Math.min(1, (y - y0) / (y1 - y0)));
      const x = x0 + (x1 - x0) * t;
      minX = Math.min(minX, x);
      maxX = Math.max(maxX, x);
    }
  }
  return minX <= maxX ? [minX, maxX] : null;
}

/**
 * Watertight subdivided floor mesh for arenas with non-flat floors (Badlands'
 * banked floor, Tokyo Underpass's raised side shelves).
 */
function contouredFloorGeometry(
  arena: ReplayArena,
  outline: readonly ArenaPoint[],
  halfLength: number,
  lift = 0,
): THREE.BufferGeometry {
  const rows = 44;
  const cols = 48;
  const positions: number[] = [];
  const indices: number[] = [];
  const rowWidth = cols + 1;

  for (let row = 0; row <= rows; row += 1) {
    const y = -halfLength + (2 * halfLength * row) / rows;
    const span = outlineXSpanAtY(outline, y);
    const minX = span ? span[0] : 0;
    const maxX = span ? span[1] : 0;
    for (let col = 0; col <= cols; col += 1) {
      const x = minX + ((maxX - minX) * col) / cols;
      const z = arenaFloorZAt(arena, x, y) + lift;
      positions.push(x, z, y);
    }
  }

  for (let row = 0; row < rows; row += 1) {
    for (let col = 0; col < cols; col += 1) {
      const a = row * rowWidth + col;
      const b = a + 1;
      const c = (row + 1) * rowWidth + col;
      const d = c + 1;
      indices.push(a, c, b);
      indices.push(b, c, d);
    }
  }

  const geometry = new THREE.BufferGeometry();
  geometry.setAttribute("position", new THREE.Float32BufferAttribute(positions, 3));
  geometry.setIndex(indices);
  geometry.computeVertexNormals();
  return geometry;
}

/** Builds translucent vertical meshes and wireframe edges for interior pillars. */
function buildPillars(arena: ReplayArena, raycastMeshes: THREE.Mesh[]): THREE.Group | null {
  const outlines = arenaPillarOutlines(arena);
  if (outlines.length === 0) {
    return null;
  }
  const group = new THREE.Group();
  const minZ = arena.floor_z;
  const maxZ = arena.ceiling_z;
  const midZ = (minZ + maxZ) / 2;

  for (const outline of outlines) {
    const positions: number[] = [];
    const indices: number[] = [];
    const count = outline.length;
    outline.forEach(([x, y], index) => {
      positions.push(x, minZ, y, x, maxZ, y);
      const base = index * 2;
      const next = ((index + 1) % count) * 2;
      indices.push(base, next, base + 1);
      indices.push(base + 1, next, next + 1);
    });
    const geometry = new THREE.BufferGeometry();
    geometry.setAttribute("position", new THREE.Float32BufferAttribute(positions, 3));
    geometry.setIndex(indices);
    geometry.computeVertexNormals();
    const mesh = new THREE.Mesh(
      geometry,
      new THREE.MeshBasicMaterial({
        color: WALL_COLOR,
        transparent: true,
        opacity: 0.14,
        side: THREE.DoubleSide,
        depthWrite: false,
      }),
    );
    group.add(mesh);
    raycastMeshes.push(mesh);

    for (const [z, opacity] of [
      [minZ + 2, 0.85],
      [midZ, 0.3],
      [maxZ, 0.65],
    ] as const) {
      group.add(
        teamLine(
          outline.map(([x, y]) => toScene(x, y, z)),
          opacity,
          0.7,
        ),
      );
    }
    group.add(
      teamLine(
        outline.flatMap(([x, y]) => [toScene(x, y, minZ), toScene(x, y, maxZ)]),
        0.5,
        0.7,
        false,
      ),
    );
  }
  return group;
}

/**
 * The floor as a pitch lit from each end: mown bands, each half leaning to its
 * team's color toward the end wall, and a glow round each goal at `goalY`.
 */
function floorTexture(halfWidth: number, halfLength: number, goalY: number): THREE.DataTexture {
  const base = new THREE.Color(FLOOR_COLOR);
  const teams = TEAM_COLORS.map((color) => new THREE.Color(color));
  const glowReach = halfLength * FLOOR_GOAL_GLOW_REACH;
  const data = new Uint8Array(FLOOR_TEXTURE_WIDTH * FLOOR_TEXTURE_LENGTH * 4);
  const pixel = new THREE.Color();
  for (let row = 0; row < FLOOR_TEXTURE_LENGTH; row += 1) {
    const y = (((row + 0.5) / FLOOR_TEXTURE_LENGTH) * 2 - 1) * halfLength;
    const along = Math.abs(y) / halfLength;
    const stripe = Math.floor(along * FLOOR_STRIPES_PER_HALF) % 2 === 0 ? 1 : FLOOR_STRIPE_SHADE;
    for (let column = 0; column < FLOOR_TEXTURE_WIDTH; column += 1) {
      const x = (((column + 0.5) / FLOOR_TEXTURE_WIDTH) * 2 - 1) * halfWidth;
      const glow = Math.exp(-(x * x + (Math.abs(y) - goalY) ** 2) / glowReach ** 2);
      const tint =
        FLOOR_TINT_MIDFIELD +
        FLOOR_TINT_END * THREE.MathUtils.smoothstep(along, 0, 1) +
        FLOOR_TINT_GOAL * glow;
      pixel
        .copy(base)
        .lerp(teams[defendingTeam(y > 0)]!, tint)
        .multiplyScalar(stripe)
        .convertLinearToSRGB();
      const offset = (row * FLOOR_TEXTURE_WIDTH + column) * 4;
      data[offset] = Math.round(THREE.MathUtils.clamp(pixel.r, 0, 1) * 255);
      data[offset + 1] = Math.round(THREE.MathUtils.clamp(pixel.g, 0, 1) * 255);
      data[offset + 2] = Math.round(THREE.MathUtils.clamp(pixel.b, 0, 1) * 255);
      data[offset + 3] = 255;
    }
  }
  const texture = new THREE.DataTexture(data, FLOOR_TEXTURE_WIDTH, FLOOR_TEXTURE_LENGTH);
  texture.colorSpace = THREE.SRGBColorSpace;
  texture.magFilter = THREE.LinearFilter;
  texture.minFilter = THREE.LinearFilter;
  texture.needsUpdate = true;
  return texture;
}

/** Maps a floor's texture over its extents: u across x, v along y. */
function setFloorUvs(geometry: THREE.BufferGeometry, halfWidth: number, halfLength: number): void {
  const positions = geometry.getAttribute("position");
  const uvs = new Float32Array(positions.count * 2);
  for (let index = 0; index < positions.count; index += 1) {
    uvs[index * 2] = (positions.getX(index) / halfWidth + 1) / 2;
    uvs[index * 2 + 1] = (positions.getZ(index) / halfLength + 1) / 2;
  }
  geometry.setAttribute("uv", new THREE.BufferAttribute(uvs, 2));
}

/** The walls as a surface swept round the arena along their cross-section. */
function wallMesh(
  arena: ReplayArena,
  outline: readonly ArenaWallPoint[],
  profile: readonly ArenaWallProfilePoint[],
): THREE.Mesh {
  const positions: number[] = [];
  const indices: number[] = [];
  const rows = profile.length;
  outline.forEach(({ point, normal }, column) => {
    for (const { inset, z } of profile) {
      const x = point[0] - normal[0] * inset;
      const y = point[1] - normal[1] * inset;
      const liftedZ = Math.max(z, arenaFloorZAt(arena, x, y));
      positions.push(x, liftedZ, y);
    }
    const base = column * rows;
    const next = ((column + 1) % outline.length) * rows;
    for (let row = 0; row < rows - 1; row += 1) {
      indices.push(base + row, next + row, base + row + 1);
      indices.push(base + row + 1, next + row, next + row + 1);
    }
  });
  const geometry = new THREE.BufferGeometry();
  geometry.setAttribute("position", new THREE.Float32BufferAttribute(positions, 3));
  const colors: number[] = [];
  for (let index = 2; index < positions.length; index += 3) {
    colors.push(...teamTint(positions[index]!, WALL_COLOR, 0.7).toArray());
  }
  geometry.setAttribute("color", new THREE.Float32BufferAttribute(colors, 3));
  geometry.setIndex(indices);
  geometry.computeVertexNormals();
  return new THREE.Mesh(
    geometry,
    new THREE.MeshBasicMaterial({
      vertexColors: true,
      transparent: true,
      opacity: 0.09,
      side: THREE.DoubleSide,
      depthWrite: false,
    }),
  );
}

function ellipsePoints(
  centerY: number,
  halfWidthX: number,
  halfDepthY: number,
  z: number,
  segments = 48,
): THREE.Vector3[] {
  return Array.from({ length: segments }, (_, index) => {
    const angle = (index / segments) * Math.PI * 2;
    return toScene(Math.cos(angle) * halfWidthX, centerY + Math.sin(angle) * halfDepthY, z);
  });
}

function goalMouth(
  arena: ReplayArena,
  mouth: { line_y: number; half_width_x: number; height_z: number },
  positiveY: boolean,
): THREE.Object3D {
  const sign = positiveY ? 1 : -1;
  const color = TEAM_COLORS[defendingTeam(positiveY)];
  const frontY = sign * mouth.line_y;
  const backY = sign * (mouth.line_y + GOAL_DEPTH);
  const halfWidth = mouth.half_width_x;
  const floorZ = arena.floor_z;
  const topZ = arena.floor_z + mouth.height_z;
  const group = new THREE.Group();

  const corner = (x: number, y: number, z: number) => toScene(x, y, z);
  const front = [
    corner(-halfWidth, frontY, floorZ),
    corner(-halfWidth, frontY, topZ),
    corner(halfWidth, frontY, topZ),
    corner(halfWidth, frontY, floorZ),
  ];
  const back = [
    corner(-halfWidth, backY, floorZ),
    corner(-halfWidth, backY, topZ),
    corner(halfWidth, backY, topZ),
    corner(halfWidth, backY, floorZ),
  ];
  group.add(closedLine(front, lineMaterial(color, 1)));
  group.add(closedLine(back, lineMaterial(color, 0.55)));
  group.add(
    lineSegments(
      front.flatMap((point, index) => [point, back[index]!]),
      lineMaterial(color, 0.55),
    ),
  );

  const panelMaterial = new THREE.MeshBasicMaterial({
    color,
    transparent: true,
    opacity: 0.16,
    side: THREE.DoubleSide,
    depthWrite: false,
  });
  const panel = (points: THREE.Vector3[]) => {
    const geometry = new THREE.BufferGeometry().setFromPoints(points);
    geometry.setIndex([0, 1, 2, 0, 2, 3]);
    return new THREE.Mesh(geometry, panelMaterial);
  };
  const areaHalfWidth = halfWidth + GOAL_AREA_EXTRA_HALF_WIDTH;
  const areaY = sign * (mouth.line_y - GOAL_AREA_DEPTH);
  const areaZ = floorZ + 2;
  group.add(
    new THREE.Line(
      new THREE.BufferGeometry().setFromPoints([
        corner(-areaHalfWidth, frontY, areaZ),
        corner(-areaHalfWidth, areaY, areaZ),
        corner(areaHalfWidth, areaY, areaZ),
        corner(areaHalfWidth, frontY, areaZ),
      ]),
      lineMaterial(color, 0.7),
    ),
  );

  group.add(panel(back));
  group.add(panel([front[0]!, front[1]!, back[1]!, back[0]!]));
  group.add(panel([front[3]!, front[2]!, back[2]!, back[3]!]));
  group.add(panel([front[1]!, front[2]!, back[2]!, back[1]!]));
  return group;
}

function hoop(
  arena: ReplayArena,
  rim: { center_y: number; half_width_x: number; half_depth_y: number; rim_z: number },
  positiveY: boolean,
): THREE.Object3D {
  const sign = positiveY ? 1 : -1;
  const color = TEAM_COLORS[defendingTeam(positiveY)];
  const centerY = sign * rim.center_y;
  const group = new THREE.Group();

  const rimPoints = ellipsePoints(centerY, rim.half_width_x, rim.half_depth_y, rim.rim_z);
  const rimMesh = new THREE.Mesh(
    new THREE.TubeGeometry(new THREE.CatmullRomCurve3(rimPoints, true), 96, 22, 8, true),
    new THREE.MeshStandardMaterial({
      color,
      emissive: color,
      emissiveIntensity: 0.45,
      roughness: 0.5,
    }),
  );
  rimMesh.castShadow = true;
  group.add(rimMesh);

  const netBottomZ = Math.max(arena.floor_z, rim.rim_z - 260);
  const netBottom = ellipsePoints(
    centerY,
    rim.half_width_x * 0.72,
    rim.half_depth_y * 0.72,
    netBottomZ,
  );
  group.add(closedLine(netBottom, lineMaterial(color, 0.5)));
  group.add(
    closedLine(
      ellipsePoints(centerY, rim.half_width_x, rim.half_depth_y, arena.floor_z + 2),
      lineMaterial(color, 0.7),
    ),
  );
  const netStrands: THREE.Vector3[] = [];
  for (let index = 0; index < rimPoints.length; index += 4) {
    netStrands.push(rimPoints[index]!, netBottom[index]!);
  }
  group.add(lineSegments(netStrands, lineMaterial(color, 0.5)));

  const backboardY = sign * arena.back_wall_y;
  const backboardHalfWidth = rim.half_width_x * 1.25;
  const backboard = [
    toScene(-backboardHalfWidth, backboardY, rim.rim_z),
    toScene(-backboardHalfWidth, backboardY, rim.rim_z + 620),
    toScene(backboardHalfWidth, backboardY, rim.rim_z + 620),
    toScene(backboardHalfWidth, backboardY, rim.rim_z),
  ];
  const backboardGeometry = new THREE.BufferGeometry().setFromPoints(backboard);
  backboardGeometry.setIndex([0, 1, 2, 0, 2, 3]);
  group.add(
    new THREE.Mesh(
      backboardGeometry,
      new THREE.MeshBasicMaterial({
        color,
        transparent: true,
        opacity: 0.18,
        side: THREE.DoubleSide,
        depthWrite: false,
      }),
    ),
  );
  group.add(closedLine(backboard, lineMaterial(color, 0.9)));
  return group;
}

function openGround(groundZ: number): ProceduralArena {
  const group = new THREE.Group();
  group.name = "proceduralArena";
  const half = OPEN_GROUND_SIZE / 2;
  const ground = new THREE.Mesh(
    floorGeometry(
      [
        [-half, -half],
        [half, -half],
        [half, half],
        [-half, half],
      ],
      groundZ,
    ),
    new THREE.MeshBasicMaterial({
      color: FLOOR_COLOR,
      transparent: true,
      opacity: 0.7,
      side: THREE.DoubleSide,
      depthWrite: false,
      toneMapped: false,
    }),
  );
  group.add(ground);

  const gridPoints: THREE.Vector3[] = [];
  // One segment per cell: a line that runs behind the camera is dropped whole.
  for (let offset = -half; offset <= half; offset += OPEN_GROUND_GRID_SPACING) {
    for (let start = -half; start < half; start += OPEN_GROUND_GRID_SPACING) {
      const end = start + OPEN_GROUND_GRID_SPACING;
      gridPoints.push(toScene(offset, start, groundZ + 1), toScene(offset, end, groundZ + 1));
      gridPoints.push(toScene(start, offset, groundZ + 1), toScene(end, offset, groundZ + 1));
    }
  }
  group.add(lineSegments(gridPoints, lineMaterial(LINE_COLOR, 0.22)));
  return { group, raycastMeshes: [ground], dispose: () => disposeGroup(group) };
}

function disposeGroup(group: THREE.Group): void {
  group.traverse((child) => {
    const object = child as THREE.Mesh;
    object.geometry?.dispose();
    for (const material of [object.material].flat()) {
      (material as THREE.MeshBasicMaterial | undefined)?.map?.dispose();
      material?.dispose();
    }
  });
}

/**
 * Builds the meshes for an arena. `null` is an arena with no described shape,
 * drawn as an open reference grid at `groundZ`. A Dropshot floor replaces the
 * plain one with its tiles.
 */
export function buildProceduralArena(
  arena: ReplayArena | null,
  groundZ = 0,
  dropshotFloor: ReplayDropshotFloor | null = null,
): ProceduralArena {
  if (!arena) {
    return openGround(groundZ);
  }

  const group = new THREE.Group();
  group.name = "proceduralArena";
  const raycastMeshes: THREE.Mesh[] = [];
  const wallOutline = arenaWallOutline(arena);
  const wallProfile = arenaWallProfile(arena);
  // The floor runs out to where the walls stand, under their curve.
  const outline = insetWallOutline(wallOutline, 0);
  const ringAt = ({ inset, z }: ArenaWallProfilePoint, lift = 0) =>
    insetWallOutline(wallOutline, inset).map(([x, y]) =>
      toScene(x, y, Math.max(z, arenaFloorZAt(arena, x, y)) + lift),
    );

  const markingZ = arena.floor_z + 2;
  const markings = lineMaterial(LINE_COLOR, 0.55);
  group.add(teamLine(ringAt(wallProfile[0]!, 2), 0.85, 0.8));

  const isContouredFloor = (arena.floor ?? "Flat") !== "Flat";
  const tiledFloor = dropshotFloor
    ? buildDropshotFloor(
        dropshotFloor,
        outline,
        insetWallOutline(wallOutline, wallProfile[0]!.inset),
        arena.floor_z,
        FLOOR_COLOR,
        TEAM_COLORS,
      )
    : null;
  if (tiledFloor) {
    group.add(tiledFloor.group);
    raycastMeshes.push(...tiledFloor.raycastMeshes);
  } else {
    // The floor is unlit so its colors read the same under every environment;
    // a shadow-only layer on top still grounds the cars and ball.
    const halfWidth = Math.max(...outline.map(([x]) => Math.abs(x)));
    const halfLength = Math.max(...outline.map(([, y]) => Math.abs(y)));
    const goalY =
      typeof arena.goal !== "object"
        ? halfLength
        : "Mouth" in arena.goal
          ? arena.goal.Mouth.line_y
          : arena.goal.Hoop.center_y;
    const geometry = isContouredFloor
      ? contouredFloorGeometry(arena, outline, halfLength, 0)
      : floorGeometry(outline, arena.floor_z);
    setFloorUvs(geometry, halfWidth, halfLength);
    const floor = new THREE.Mesh(
      geometry,
      new THREE.MeshBasicMaterial({
        map: floorTexture(halfWidth, halfLength, goalY),
        side: THREE.DoubleSide,
        toneMapped: false,
      }),
    );
    group.add(floor);
    raycastMeshes.push(floor);
    const shadows = new THREE.Mesh(
      isContouredFloor
        ? contouredFloorGeometry(arena, outline, halfLength, 1)
        : floorGeometry(outline, arena.floor_z + 1),
      new THREE.ShadowMaterial({ opacity: 0.4, side: THREE.DoubleSide }),
    );
    shadows.receiveShadow = true;
    group.add(shadows);

    const midfieldHalfWidth = Math.max(
      ...clipOutlineToHalf(outline, true)
        .filter(([, y]) => y === 0)
        .map(([x]) => x),
    );
    if (isContouredFloor) {
      const midfieldPoints: THREE.Vector3[] = [];
      const steps = 48;
      for (let step = 0; step <= steps; step += 1) {
        const x = -midfieldHalfWidth + (2 * midfieldHalfWidth * step) / steps;
        midfieldPoints.push(toScene(x, 0, arenaFloorZAt(arena, x, 0) + 2));
      }
      group.add(new THREE.Line(new THREE.BufferGeometry().setFromPoints(midfieldPoints), markings));
    } else {
      group.add(
        lineSegments(
          [toScene(-midfieldHalfWidth, 0, markingZ), toScene(midfieldHalfWidth, 0, markingZ)],
          markings,
        ),
      );
    }
    group.add(
      closedLine(
        ellipsePoints(0, CENTER_CIRCLE_RADIUS, CENTER_CIRCLE_RADIUS, markingZ, 64),
        markings,
      ),
    );
  }

  const walls = wallMesh(arena, wallOutline, wallProfile);
  group.add(walls);
  raycastMeshes.push(walls);

  const pillars = buildPillars(arena, raycastMeshes);
  if (pillars) {
    group.add(pillars);
  }

  // Rings where each curve starts and ends, and up the flat of the wall.
  const curveSteps = wallProfile.length / 2 - 1;
  const flatBottom = wallProfile[curveSteps]!;
  const flatTop = wallProfile[curveSteps + 1]!;
  for (const ring of [
    flatBottom,
    { inset: 0, z: flatBottom.z + (flatTop.z - flatBottom.z) / 2 },
    flatTop,
  ]) {
    group.add(teamLine(ringAt(ring), 0.3, 0.7));
  }
  group.add(teamLine(ringAt(wallProfile.at(-1)!), 0.65, 0.7));

  // Ribs following the wall's cross-section at each joint.
  group.add(
    teamLine(
      arenaWallCorners(arena).flatMap(([x, y]) => {
        // Wall corners sit outside the rounded outline; pull each rib onto it.
        const nearest = wallOutline.reduce((best, candidate) =>
          Math.hypot(candidate.point[0] - x, candidate.point[1] - y) <
          Math.hypot(best.point[0] - x, best.point[1] - y)
            ? candidate
            : best,
        );
        const rib = wallProfile.map(({ inset, z }) =>
          toScene(
            nearest.point[0] - nearest.normal[0] * inset,
            nearest.point[1] - nearest.normal[1] * inset,
            z,
          ),
        );
        return rib.slice(1).flatMap((point, index) => [rib[index]!, point]);
      }),
      0.38,
      0.7,
      false,
    ),
  );

  if (typeof arena.goal === "object") {
    for (const positiveY of [false, true]) {
      if ("Mouth" in arena.goal) {
        group.add(goalMouth(arena, arena.goal.Mouth, positiveY));
      } else {
        group.add(hoop(arena, arena.goal.Hoop, positiveY));
      }
    }
  }

  return {
    group,
    raycastMeshes,
    update: tiledFloor?.update,
    dispose: () => disposeGroup(group),
  };
}
