import test from "node:test";
import assert from "node:assert/strict";
import {
  DROPSHOT_TILE_DAMAGED,
  DROPSHOT_TILE_DESTROYED,
  DROPSHOT_TILE_INTACT,
  buildReplayDropshotFloor,
  clipToConvexPolygon,
  dropshotTileStateAt,
  insetConvexPolygon,
  tiledAreaBoundary,
} from "../src/replay-dropshot";
import type { RawReplayFramesData } from "../src/raw-types";

type RawDropshotFloor = NonNullable<RawReplayFramesData["dropshot_floor"]>;

const HALF_WIDTH = 384;
const RADIUS = 443.4;

function hexagon(x: number, y: number): Array<[number, number]> {
  return [
    [x, y + RADIUS],
    [x - HALF_WIDTH, y + RADIUS / 2],
    [x - HALF_WIDTH, y - RADIUS / 2],
    [x, y - RADIUS],
    [x + HALF_WIDTH, y - RADIUS / 2],
    [x + HALF_WIDTH, y + RADIUS / 2],
  ];
}

function rawFloor(tile_events: RawDropshotFloor["tile_events"]): RawDropshotFloor {
  return {
    tiles: [
      { actor_number: 1, x: 0, y: 1000, team_is_team_0: false, outline: hexagon(0, 1000) },
      { actor_number: 2, x: 768, y: 1000, team_is_team_0: false, outline: hexagon(768, 1000) },
      {
        actor_number: 3,
        x: 384,
        y: 1665.1,
        team_is_team_0: false,
        outline: hexagon(384, 1665.1),
      },
    ],
    tile_events,
  };
}

test("a tile holds each state from its change until the next", () => {
  const floor = buildReplayDropshotFloor(
    {
      dropshot_floor: rawFloor([
        { time: 12, frame: 60, tile: 1, state: "Damaged" },
        { time: 15, frame: 150, tile: 1, state: "Destroyed" },
        { time: 20, frame: 300, tile: 1, state: "Intact" },
      ]),
    },
    10,
  )!;
  const [untouched, hit] = floor.tiles;
  assert.deepEqual(
    [0, 1.9, 2, 4.9, 5, 9.9, 10, 60].map((time) => dropshotTileStateAt(hit!, time)),
    [
      DROPSHOT_TILE_INTACT,
      DROPSHOT_TILE_INTACT,
      DROPSHOT_TILE_DAMAGED,
      DROPSHOT_TILE_DAMAGED,
      DROPSHOT_TILE_DESTROYED,
      DROPSHOT_TILE_DESTROYED,
      DROPSHOT_TILE_INTACT,
      DROPSHOT_TILE_INTACT,
    ],
  );
  assert.equal(dropshotTileStateAt(untouched!, 60), DROPSHOT_TILE_INTACT);
});

test("replay data with no dropshot floor has none", () => {
  assert.equal(buildReplayDropshotFloor({ dropshot_floor: null }, 0), null);
  assert.equal(
    buildReplayDropshotFloor({} as Pick<RawReplayFramesData, "dropshot_floor">, 0),
    null,
  );
});

test("neighboring tiles share one boundary", () => {
  const outlines = rawFloor([]).tiles.map((tile) => tile.outline);
  const boundary = tiledAreaBoundary(outlines);
  // Three hexagons around a shared corner: 18 edges, 3 of them shared.
  assert.equal(boundary.length, 12);
  const area = (points: ReadonlyArray<readonly [number, number]>) =>
    points.reduce((sum, [x, y], index) => {
      const [nextX, nextY] = points[(index + 1) % points.length]!;
      return sum + (x * nextY - nextX * y) / 2;
    }, 0);
  const tileArea = outlines.reduce((sum, outline) => sum + area(outline), 0);
  assert.ok(Math.abs(area(boundary) - tileArea) < 20, `${area(boundary)} vs ${tileArea}`);
});

test("insetting a tile moves every edge inward by the same distance", () => {
  const inset = insetConvexPolygon(hexagon(0, 0), 16);
  assert.equal(inset.length, 6);
  const leftEdge = inset.filter(([x]) => Math.abs(x - (-HALF_WIDTH + 16)) < 1e-6);
  assert.equal(leftEdge.length, 2);
  const top = Math.max(...inset.map(([, y]) => y));
  assert.ok(top < RADIUS - 16 && top > RADIUS - 40);
  assert.deepEqual(insetConvexPolygon(hexagon(0, 0), 500), []);
});

test("tiles cut by one line still share their boundary", () => {
  const bounds: Array<[number, number]> = [
    [-2000, 0],
    [1000, 0],
    [1000, 1400],
    [-2000, 1400],
  ];
  const outlines = rawFloor([]).tiles.map((tile) => clipToConvexPolygon(tile.outline, bounds));
  for (const outline of outlines) {
    assert.ok(outline.every(([x, y]) => x <= 1000 + 1e-9 && y <= 1400 + 1e-9));
  }
  const boundary = tiledAreaBoundary(outlines);
  const edgeCount = outlines.reduce((sum, outline) => sum + outline.length, 0);
  // Every edge is either on the boundary or shared by exactly two tiles.
  assert.equal((edgeCount - boundary.length) % 2, 0);
  assert.ok(boundary.length >= 8);
  assert.deepEqual(clipToConvexPolygon(hexagon(5000, 5000), bounds), []);
});
