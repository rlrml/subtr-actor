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

/** A convex counter-clockwise polygon with every edge moved inward. */
export function insetConvexPolygon(points: readonly ArenaPoint[], distance: number): ArenaPoint[] {
  const count = points.length;
  // Each edge as a point on its inset line and its direction.
  const edges = points.map((point, index) => {
    const next = points[(index + 1) % count]!;
    const length = Math.hypot(next[0] - point[0], next[1] - point[1]);
    const direction = [(next[0] - point[0]) / length, (next[1] - point[1]) / length] as const;
    // The interior of a counter-clockwise polygon is to the left of each edge.
    return {
      origin: [point[0] - direction[1] * distance, point[1] + direction[0] * distance] as const,
      direction,
    };
  });
  return edges.map((edge, index) => {
    const previous = edges[(index + count - 1) % count]!;
    const cross =
      previous.direction[0] * edge.direction[1] - previous.direction[1] * edge.direction[0];
    const t =
      ((edge.origin[0] - previous.origin[0]) * edge.direction[1] -
        (edge.origin[1] - previous.origin[1]) * edge.direction[0]) /
      cross;
    return [
      previous.origin[0] + previous.direction[0] * t,
      previous.origin[1] + previous.direction[1] * t,
    ] as const;
  });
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
