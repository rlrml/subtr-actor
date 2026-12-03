import type { RawReplayFramesData } from "./raw-types";
import type { ArenaPoint } from "./replay-arena";

export const DROPSHOT_TILE_INTACT = 0;
export const DROPSHOT_TILE_DAMAGED = 1;
/** Open: a ball that falls through scores. */
export const DROPSHOT_TILE_DESTROYED = 2;

export type DropshotTileState =
  typeof DROPSHOT_TILE_INTACT | typeof DROPSHOT_TILE_DAMAGED | typeof DROPSHOT_TILE_DESTROYED;

export interface ReplayDropshotTileChange {
  time: number;
  state: DropshotTileState;
}

export interface ReplayDropshotTile {
  /** The team whose floor the tile is part of. */
  team: 0 | 1;
  /** Corners, counter-clockwise. */
  outline: ArenaPoint[];
  /** State changes in time order. The tile is intact before the first. */
  changes: ReplayDropshotTileChange[];
}

export interface ReplayDropshotFloor {
  tiles: ReplayDropshotTile[];
}

const TILE_STATES = {
  Intact: DROPSHOT_TILE_INTACT,
  Damaged: DROPSHOT_TILE_DAMAGED,
  Destroyed: DROPSHOT_TILE_DESTROYED,
} as const;

/** The Dropshot floor of a replay, or `null` for a replay with no such floor. */
export function buildReplayDropshotFloor(
  raw: Pick<RawReplayFramesData, "dropshot_floor">,
  startTime: number,
): ReplayDropshotFloor | null {
  const floor = raw.dropshot_floor;
  if (!floor) {
    return null;
  }
  const tiles: ReplayDropshotTile[] = floor.tiles.map((tile) => ({
    team: tile.team_is_team_0 ? 0 : 1,
    outline: tile.outline.map(([x, y]) => [x, y] as const),
    changes: [],
  }));
  for (const event of floor.tile_events) {
    tiles[event.tile]?.changes.push({
      time: Math.max(0, event.time - startTime),
      state: TILE_STATES[event.state],
    });
  }
  return { tiles };
}

export function dropshotTileStateAt(tile: ReplayDropshotTile, time: number): DropshotTileState {
  const changes = tile.changes;
  let low = 0;
  let high = changes.length;
  while (low < high) {
    const middle = (low + high) >> 1;
    if (changes[middle]!.time <= time) {
      low = middle + 1;
    } else {
      high = middle;
    }
  }
  return low === 0 ? DROPSHOT_TILE_INTACT : changes[low - 1]!.state;
}

/**
 * The part of a polygon to the left of the line from `from` to `to`. A new
 * corner is computed the same way whichever polygon its edge is read from, so
 * neighbors cut by one line keep sharing their corners exactly.
 */
function clipToLeftOf(
  polygon: readonly ArenaPoint[],
  from: ArenaPoint,
  to: ArenaPoint,
): ArenaPoint[] {
  const side = (point: ArenaPoint) =>
    (to[0] - from[0]) * (point[1] - from[1]) - (to[1] - from[1]) * (point[0] - from[0]);
  const clipped: ArenaPoint[] = [];
  polygon.forEach((point, index) => {
    const next = polygon[(index + 1) % polygon.length]!;
    const pointSide = side(point);
    const nextSide = side(next);
    if (pointSide >= 0) {
      clipped.push(point);
    }
    if (pointSide >= 0 !== nextSide >= 0) {
      const flipped = point[0] > next[0] || (point[0] === next[0] && point[1] > next[1]);
      const [a, b, aSide, bSide] = flipped
        ? [next, point, nextSide, pointSide]
        : [point, next, pointSide, nextSide];
      const t = aSide / (aSide - bSide);
      clipped.push([a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t]);
    }
  });
  return clipped.filter((point, index) => {
    const previous = clipped[(index + clipped.length - 1) % clipped.length]!;
    return Math.hypot(point[0] - previous[0], point[1] - previous[1]) > 1e-6;
  });
}

/** The part of a polygon inside a convex counter-clockwise one. */
export function clipToConvexPolygon(
  polygon: readonly ArenaPoint[],
  bounds: readonly ArenaPoint[],
): ArenaPoint[] {
  let clipped = [...polygon];
  for (let index = 0; index < bounds.length && clipped.length > 0; index += 1) {
    clipped = clipToLeftOf(clipped, bounds[index]!, bounds[(index + 1) % bounds.length]!);
  }
  return clipped;
}

/**
 * A convex counter-clockwise polygon with every edge moved inward. Edges too
 * short to survive drop out.
 */
export function insetConvexPolygon(points: readonly ArenaPoint[], distance: number): ArenaPoint[] {
  let inset = [...points];
  points.forEach((point, index) => {
    const next = points[(index + 1) % points.length]!;
    const length = Math.hypot(next[0] - point[0], next[1] - point[1]);
    if (length === 0 || inset.length === 0) {
      return;
    }
    // The interior of a counter-clockwise polygon is to the left of each edge.
    const shift: ArenaPoint = [
      (-(next[1] - point[1]) / length) * distance,
      ((next[0] - point[0]) / length) * distance,
    ];
    inset = clipToLeftOf(
      inset,
      [point[0] + shift[0], point[1] + shift[1]],
      [next[0] + shift[0], next[1] + shift[1]],
    );
  });
  return inset;
}

/**
 * The outer edge of a set of tiles that share their inner edges,
 * counter-clockwise.
 */
export function tiledAreaBoundary(outlines: ReadonlyArray<readonly ArenaPoint[]>): ArenaPoint[] {
  const key = (point: ArenaPoint) => `${Math.round(point[0])},${Math.round(point[1])}`;
  const edges = new Map<string, { end: ArenaPoint; endKey: string }>();
  const directed = new Set<string>();
  for (const outline of outlines) {
    outline.forEach((point, index) => {
      directed.add(`${key(point)}>${key(outline[(index + 1) % outline.length]!)}`);
    });
  }
  for (const outline of outlines) {
    outline.forEach((point, index) => {
      const next = outline[(index + 1) % outline.length]!;
      // An edge two tiles share runs the other way along the neighbor.
      if (!directed.has(`${key(next)}>${key(point)}`)) {
        edges.set(key(point), { end: next, endKey: key(next) });
      }
    });
  }
  const boundary: ArenaPoint[] = [];
  let edge = edges.values().next().value;
  while (edge && boundary.length < edges.size) {
    boundary.push(edge.end);
    edge = edges.get(edge.endKey);
  }
  return boundary;
}
