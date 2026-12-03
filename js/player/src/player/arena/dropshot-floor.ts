/**
 * The Dropshot floor: one hexagon per tile, lit up while damaged and left as
 * an open hole once destroyed.
 */
import * as THREE from "three";
import type { ArenaPoint } from "../../replay-arena";
import {
  DROPSHOT_TILE_DAMAGED,
  DROPSHOT_TILE_DESTROYED,
  DROPSHOT_TILE_INTACT,
  clipToConvexPolygon,
  dropshotTileStateAt,
  insetConvexPolygon,
  tiledAreaBoundary,
  type DropshotTileState,
  type ReplayDropshotFloor,
} from "../../replay-dropshot";

/** Half the width of the seam between neighboring tiles. */
const TILE_SEAM_INSET = 16;
const PIT_DEPTH = 900;
const SEAM_COLOR = 0x070a0f;
const PIT_COLOR = 0x020305;
const TEAM_TINT: Record<DropshotTileState, number> = {
  [DROPSHOT_TILE_INTACT]: 0.26,
  [DROPSHOT_TILE_DAMAGED]: 0.85,
  [DROPSHOT_TILE_DESTROYED]: 0,
};

export interface DropshotFloorMeshes {
  group: THREE.Group;
  raycastMeshes: THREE.Mesh[];
  /** Shows every tile in the state it had at a replay time. */
  update(time: number): void;
}

interface TileGeometry {
  /** Indices of the tile's triangles in the tile-top geometry. */
  topIndices: number[];
  /** Indices of the walls below the tile's edges. */
  wallIndices: number[];
  fillVertexStart: number;
  fillVertexCount: number;
}

function basicMaterial(color?: number): THREE.MeshBasicMaterial {
  return new THREE.MeshBasicMaterial({
    color,
    vertexColors: color === undefined,
    side: THREE.DoubleSide,
    toneMapped: false,
  });
}

/** Walls hanging from a loop of floor-level points down to the pit. */
function pushWalls(
  loop: readonly ArenaPoint[],
  floorZ: number,
  topColor: THREE.Color,
  positions: number[],
  colors: number[],
  indices: number[],
): void {
  const bottom = new THREE.Color(PIT_COLOR);
  loop.forEach((point, index) => {
    const next = loop[(index + 1) % loop.length]!;
    const base = positions.length / 3;
    positions.push(point[0], floorZ, point[1], next[0], floorZ, next[1]);
    positions.push(point[0], floorZ - PIT_DEPTH, point[1], next[0], floorZ - PIT_DEPTH, next[1]);
    colors.push(topColor.r, topColor.g, topColor.b, topColor.r, topColor.g, topColor.b);
    colors.push(bottom.r, bottom.g, bottom.b, bottom.r, bottom.g, bottom.b);
    indices.push(base, base + 1, base + 2, base + 1, base + 3, base + 2);
  });
}

function coloredGeometry(positions: number[], colors: number[]): THREE.BufferGeometry {
  const geometry = new THREE.BufferGeometry();
  geometry.setAttribute("position", new THREE.Float32BufferAttribute(positions, 3));
  geometry.setAttribute("color", new THREE.Float32BufferAttribute(colors, 3));
  return geometry;
}

function flatGeometry(shape: THREE.Shape, z: number): THREE.BufferGeometry {
  const geometry = new THREE.ShapeGeometry(shape);
  // Shape space (x, y) -> scene (x, 0, y).
  geometry.rotateX(Math.PI / 2);
  geometry.translate(0, z, 0);
  return geometry;
}

function shapeOf(points: readonly ArenaPoint[]): THREE.Shape {
  return new THREE.Shape(points.map(([x, y]) => new THREE.Vector2(x, y)));
}

/**
 * `tileArea` is the flat of the floor: tiles are cut off where the walls curve
 * up out of it. `arenaOutline` is where the walls stand.
 */
export function buildDropshotFloor(
  floor: ReplayDropshotFloor,
  arenaOutline: readonly ArenaPoint[],
  tileArea: readonly ArenaPoint[],
  floorZ: number,
  floorColor: number,
  teamColors: readonly [number, number],
): DropshotFloorMeshes {
  const group = new THREE.Group();
  group.name = "dropshotFloor";

  const fillColor = (team: 0 | 1, state: DropshotTileState) =>
    new THREE.Color(floorColor).lerp(new THREE.Color(teamColors[team]), TEAM_TINT[state]);
  const wallColor = (team: 0 | 1) =>
    new THREE.Color(floorColor).lerp(new THREE.Color(teamColors[team]), 0.5);
  const seamColor = new THREE.Color(SEAM_COLOR);

  const outlines = floor.tiles.map((tile) => clipToConvexPolygon(tile.outline, tileArea));
  const topPositions: number[] = [];
  const topColors: number[] = [];
  const wallPositions: number[] = [];
  const wallColors: number[] = [];
  const tiles: TileGeometry[] = floor.tiles.map((tile, tileIndex) => {
    const outer = outlines[tileIndex]!;
    const inner = outer.length < 3 ? [] : insetConvexPolygon(outer, TILE_SEAM_INSET);
    const base = topPositions.length / 3;
    const fill = fillColor(tile.team, DROPSHOT_TILE_INTACT);
    // The seam ring's outer and inner corners, then the fill's corners.
    for (const [points, color] of [
      [outer, seamColor],
      [inner, seamColor],
      [inner, fill],
    ] as const) {
      for (const [x, y] of points) {
        topPositions.push(x, floorZ, y);
        topColors.push(color.r, color.g, color.b);
      }
    }
    const topIndices: number[] = [];
    const toVector = ([x, y]: ArenaPoint) => new THREE.Vector2(x, y);
    const seam =
      outer.length < 3
        ? []
        : THREE.ShapeUtils.triangulateShape(
            outer.map(toVector),
            inner.length < 3 ? [] : [inner.map(toVector)],
          );
    for (const face of seam) {
      topIndices.push(base + face[0]!, base + face[1]!, base + face[2]!);
    }
    const fillVertexStart = base + outer.length + inner.length;
    for (let index = 1; index < inner.length - 1; index += 1) {
      topIndices.push(fillVertexStart, fillVertexStart + index, fillVertexStart + index + 1);
    }
    const wallIndices: number[] = [];
    if (outer.length >= 3) {
      pushWalls(outer, floorZ, wallColor(tile.team), wallPositions, wallColors, wallIndices);
    }
    return { topIndices, wallIndices, fillVertexStart, fillVertexCount: inner.length };
  });

  const topGeometry = coloredGeometry(topPositions, topColors);
  const topIndex = new THREE.BufferAttribute(
    new Uint32Array(tiles.reduce((total, tile) => total + tile.topIndices.length, 0)),
    1,
  );
  topGeometry.setIndex(topIndex);
  const wallGeometry = coloredGeometry(wallPositions, wallColors);
  const wallIndex = new THREE.BufferAttribute(
    new Uint32Array(tiles.reduce((total, tile) => total + tile.wallIndices.length, 0)),
    1,
  );
  wallGeometry.setIndex(wallIndex);

  const tileTops = new THREE.Mesh(topGeometry, basicMaterial());
  group.add(tileTops);
  group.add(new THREE.Mesh(wallGeometry, basicMaterial()));

  // The strip between the tiles and the walls, and the walls below its edge.
  const boundary = tiledAreaBoundary(outlines.filter((outline) => outline.length >= 3));
  const apronShape = shapeOf(arenaOutline);
  apronShape.holes.push(new THREE.Path(boundary.map(([x, y]) => new THREE.Vector2(x, y))));
  const apronGeometry = flatGeometry(apronShape, floorZ);
  const apron = new THREE.Mesh(apronGeometry, basicMaterial(floorColor));
  group.add(apron);
  const edgePositions: number[] = [];
  const edgeColors: number[] = [];
  const edgeIndices: number[] = [];
  pushWalls(boundary, floorZ, new THREE.Color(floorColor), edgePositions, edgeColors, edgeIndices);
  const edgeGeometry = coloredGeometry(edgePositions, edgeColors);
  edgeGeometry.setIndex(edgeIndices);
  group.add(new THREE.Mesh(edgeGeometry, basicMaterial()));
  group.add(
    new THREE.Mesh(
      flatGeometry(shapeOf(arenaOutline), floorZ - PIT_DEPTH),
      basicMaterial(PIT_COLOR),
    ),
  );

  // The floor is unlit; shadow-only layers over it still ground the cars and
  // ball, and share the tiles' geometry so nothing is shadowed across a hole.
  const shadowMaterial = new THREE.ShadowMaterial({ opacity: 0.4, side: THREE.DoubleSide });
  for (const geometry of [topGeometry, apronGeometry]) {
    const shadows = new THREE.Mesh(geometry, shadowMaterial);
    shadows.position.y = 1;
    shadows.receiveShadow = true;
    group.add(shadows);
  }

  const states = new Uint8Array(tiles.length).fill(DROPSHOT_TILE_INTACT);
  const colorAttribute = topGeometry.getAttribute("color") as THREE.BufferAttribute;
  const rebuildIndices = () => {
    for (const [attribute, geometry, key] of [
      [topIndex, topGeometry, "topIndices"],
      [wallIndex, wallGeometry, "wallIndices"],
    ] as const) {
      let offset = 0;
      tiles.forEach((tile, index) => {
        if (states[index] !== DROPSHOT_TILE_DESTROYED) {
          (attribute.array as Uint32Array).set(tile[key], offset);
          offset += tile[key].length;
        }
      });
      attribute.needsUpdate = true;
      geometry.setDrawRange(0, offset);
    }
  };
  rebuildIndices();

  const update = (time: number) => {
    let holesChanged = false;
    let colorsChanged = false;
    floor.tiles.forEach((tile, index) => {
      const state = dropshotTileStateAt(tile, time);
      const previous = states[index];
      if (state === previous) {
        return;
      }
      states[index] = state;
      if (state === DROPSHOT_TILE_DESTROYED || previous === DROPSHOT_TILE_DESTROYED) {
        holesChanged = true;
      }
      if (state !== DROPSHOT_TILE_DESTROYED) {
        const color = fillColor(tile.team, state);
        const geometry = tiles[index]!;
        for (let vertex = 0; vertex < geometry.fillVertexCount; vertex += 1) {
          colorAttribute.setXYZ(geometry.fillVertexStart + vertex, color.r, color.g, color.b);
        }
        colorsChanged = true;
      }
    });
    if (colorsChanged) {
      colorAttribute.needsUpdate = true;
    }
    if (holesChanged) {
      rebuildIndices();
    }
  };

  return { group, raycastMeshes: [tileTops, apron], update };
}
