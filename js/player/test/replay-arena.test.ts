import test from "node:test";
import assert from "node:assert/strict";

import {
  ARENA_WALL_FILLET_RADIUS,
  STANDARD_SOCCAR_ARENA,
  arenaFloorOutline,
  arenaWallCorners,
  clipOutlineToHalf,
  estimateGroundHeight,
  isStandardSoccarArena,
  resolveReplayArena,
  resolveReplayBallShape,
  type ReplayArena,
} from "../src/replay-arena";
import { usesFallbackBoostPads } from "../src/replay-boost-pads";
import type { RawReplayFramesData } from "../src/types";

const DROPSHOT: ReplayArena = {
  floor_z: 1.5,
  ceiling_z: 2024,
  side_wall_x: 5302,
  back_wall_y: 4591.65,
  corner_cut_x: 2651,
  corner_cut_y: 4591.65,
  goal: "Floor",
};

function polygonArea(points: ReadonlyArray<readonly [number, number]>): number {
  let twiceArea = 0;
  points.forEach(([x, y], index) => {
    const [nextX, nextY] = points[(index + 1) % points.length]!;
    twiceArea += x * nextY - nextX * y;
  });
  return twiceArea / 2;
}

test("replay data from before arenas were exported is standard Soccar", () => {
  assert.equal(resolveReplayArena({} as RawReplayFramesData), STANDARD_SOCCAR_ARENA);
  assert.equal(resolveReplayArena({ arena: null }), null);
  assert.equal(resolveReplayArena({ arena: DROPSHOT }), DROPSHOT);

  assert.equal(usesFallbackBoostPads({ boost_pads: [] } as unknown as RawReplayFramesData), true);
  assert.equal(
    usesFallbackBoostPads({ arena: DROPSHOT, boost_pads: [] } as unknown as RawReplayFramesData),
    false,
  );
});

test("only the standard Soccar shape uses the stadium model", () => {
  assert.equal(isStandardSoccarArena(STANDARD_SOCCAR_ARENA), true);
  assert.equal(isStandardSoccarArena({ ...STANDARD_SOCCAR_ARENA, side_wall_x: 4540 }), false);
  assert.equal(
    isStandardSoccarArena({
      ...STANDARD_SOCCAR_ARENA,
      back_wall_y: 6910,
      goal: { Mouth: { line_y: 4908, half_width_x: 892.755, height_z: 642.775 } },
    }),
    false,
  );
  assert.equal(isStandardSoccarArena(DROPSHOT), false);
  assert.equal(isStandardSoccarArena(null), false);
});

test("the floor outline follows the walls with rounded joints", () => {
  assert.equal(arenaWallCorners(STANDARD_SOCCAR_ARENA).length, 8);
  assert.equal(arenaWallCorners(DROPSHOT).length, 6);

  for (const arena of [STANDARD_SOCCAR_ARENA, DROPSHOT]) {
    const corners = arenaWallCorners(arena);
    const outline = arenaFloorOutline(arena);
    const cornerArea = polygonArea(corners);
    const outlineArea = polygonArea(outline);
    assert.ok(outlineArea > 0, "outline runs counter-clockwise");
    assert.ok(outlineArea < cornerArea, "rounding only removes floor");
    assert.ok(outlineArea > cornerArea * 0.97);
    for (const [x, y] of outline) {
      assert.ok(Math.abs(x) <= arena.side_wall_x + 1e-6);
      assert.ok(Math.abs(y) <= arena.back_wall_y + 1e-6);
    }
    const halves = [true, false].map((positiveY) =>
      polygonArea(clipOutlineToHalf(outline, positiveY)),
    );
    assert.ok(Math.abs(halves[0]! - halves[1]!) < 1e-3 * outlineArea);
    assert.ok(Math.abs(halves[0]! + halves[1]! - outlineArea) < 1e-6 * outlineArea);
  }

  // The hexagon's midfield corner is rounded back from where its walls meet.
  const widestX = Math.max(...arenaFloorOutline(DROPSHOT).map(([x]) => x));
  assert.ok(widestX < DROPSHOT.side_wall_x - 100);
  assert.ok(widestX > DROPSHOT.side_wall_x - ARENA_WALL_FILLET_RADIUS);
});

test("ball shape follows the ball archetype", () => {
  const shape = (game_mode: string, ball_archetype: string | null) =>
    resolveReplayBallShape({ meta: { game_type: { game_mode, ball_archetype } } });

  assert.deepEqual(shape("Soccar", "Ball_Default"), { kind: "sphere", radius: 92.75 });
  assert.equal(shape("SnowDay", "Ball_Puck")?.kind, "puck");
  const basketball = shape("Hoops", "Ball_BasketBall_Mutator");
  assert.ok(basketball?.kind === "sphere" && basketball.radius > 92.75);
  assert.equal(shape("Knockout", null), null);
  assert.deepEqual(resolveReplayBallShape({}), { kind: "sphere", radius: 92.75 });
});

test("ground height is where upright cars spend their time", () => {
  const frame = (z: number, upZ = 1) => ({ position: { z }, up: { z: upZ } });
  const frames = [
    ...Array.from({ length: 200 }, () => frame(1041.5)),
    ...Array.from({ length: 60 }, () => frame(1600)),
    ...Array.from({ length: 300 }, () => frame(300, 0.2)),
  ];
  const ground = estimateGroundHeight([{ frames }]);
  assert.ok(Math.abs(ground - 1024) < 16, `ground estimated at ${ground}`);
  assert.equal(estimateGroundHeight([]), 0);
});
