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
const CENTER_CIRCLE_RADIUS = 1000;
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

/** The walls as a surface swept round the arena along their cross-section. */
function wallMesh(
  outline: readonly ArenaWallPoint[],
  profile: readonly ArenaWallProfilePoint[],
): THREE.Mesh {
  const positions: number[] = [];
  const indices: number[] = [];
  const rows = profile.length;
  outline.forEach(({ point, normal }, column) => {
    for (const { inset, z } of profile) {
      positions.push(point[0] - normal[0] * inset, z, point[1] - normal[1] * inset);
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
  geometry.setIndex(indices);
  geometry.computeVertexNormals();
  return new THREE.Mesh(
    geometry,
    new THREE.MeshBasicMaterial({
      color: WALL_COLOR,
      transparent: true,
      opacity: 0.07,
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
    const material = object.material;
    if (Array.isArray(material)) {
      material.forEach((entry) => entry.dispose());
    } else {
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
    insetWallOutline(wallOutline, inset).map(([x, y]) => toScene(x, y, z + lift));
  const scoresThroughFloor = arena.goal === "Floor";
  const floorTint = scoresThroughFloor ? 0.26 : 0.08;

  const markingZ = arena.floor_z + 2;
  const markings = lineMaterial(LINE_COLOR, 0.55);
  group.add(closedLine(ringAt(wallProfile[0]!, 2), markings));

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
    for (const positiveY of [false, true]) {
      const color = new THREE.Color(FLOOR_COLOR).lerp(
        new THREE.Color(TEAM_COLORS[defendingTeam(positiveY)]),
        floorTint,
      );
      const half = new THREE.Mesh(
        floorGeometry(clipOutlineToHalf(outline, positiveY), arena.floor_z),
        new THREE.MeshBasicMaterial({ color, side: THREE.DoubleSide, toneMapped: false }),
      );
      group.add(half);
      raycastMeshes.push(half);
    }
    const shadows = new THREE.Mesh(
      floorGeometry(outline, arena.floor_z + 1),
      new THREE.ShadowMaterial({ opacity: 0.4, side: THREE.DoubleSide }),
    );
    shadows.receiveShadow = true;
    group.add(shadows);

    const midfieldHalfWidth = Math.max(
      ...clipOutlineToHalf(outline, true)
        .filter(([, y]) => y === 0)
        .map(([x]) => x),
    );
    group.add(
      lineSegments(
        [toScene(-midfieldHalfWidth, 0, markingZ), toScene(midfieldHalfWidth, 0, markingZ)],
        markings,
      ),
    );
    group.add(
      closedLine(
        ellipsePoints(0, CENTER_CIRCLE_RADIUS, CENTER_CIRCLE_RADIUS, markingZ, 64),
        markings,
      ),
    );
  }

  const walls = wallMesh(wallOutline, wallProfile);
  group.add(walls);
  raycastMeshes.push(walls);

  // Rings where each curve starts and ends, and up the flat of the wall.
  const curveSteps = wallProfile.length / 2 - 1;
  const flatBottom = wallProfile[curveSteps]!;
  const flatTop = wallProfile[curveSteps + 1]!;
  const cage = lineMaterial(WALL_COLOR, 0.22);
  for (const ring of [
    flatBottom,
    { inset: 0, z: flatBottom.z + (flatTop.z - flatBottom.z) / 2 },
    flatTop,
  ]) {
    group.add(closedLine(ringAt(ring), cage));
  }
  group.add(closedLine(ringAt(wallProfile.at(-1)!), lineMaterial(WALL_COLOR, 0.6)));

  // Ribs following the wall's cross-section at each joint.
  group.add(
    lineSegments(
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
      lineMaterial(WALL_COLOR, 0.32),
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
