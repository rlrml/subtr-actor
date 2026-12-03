import test from "node:test";
import assert from "node:assert/strict";

import {
  STANDARD_SOCCAR_ARENA,
  arenaFloorOutline,
  arenaFloorZAt,
  arenaPillarOutlines,
  arenaWallCorners,
  arenaWallOutline,
  arenaWallProfile,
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
  side_joint_radius: 1482,
  end_joint_radius: 1482,
  floor_ramp_radius: 298,
  ceiling_ramp_radius: 552,
  goal: "Floor",
  floor: "Flat",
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
  assert.ok(Math.abs(widestX - 5072.7) < 1, `${widestX}`);
});

test("walls curve out of the floor and into the ceiling", () => {
  const profile = arenaWallProfile(DROPSHOT);
  const close = (actual: number, expected: number) => Math.abs(actual - expected) < 1e-9;
  assert.ok(close(profile[0]!.inset, 298) && close(profile[0]!.z, DROPSHOT.floor_z));
  assert.ok(close(profile.at(-1)!.inset, 552) && close(profile.at(-1)!.z, DROPSHOT.ceiling_z));
  const flat = profile.filter(({ inset }) => Math.abs(inset) < 1e-9);
  assert.ok(close(flat[0]!.z, DROPSHOT.floor_z + 298));
  assert.ok(close(flat.at(-1)!.z, DROPSHOT.ceiling_z - 552));
  for (let index = 1; index < profile.length; index += 1) {
    assert.ok(profile[index]!.z >= profile[index - 1]!.z);
  }

  for (const { point, normal } of arenaWallOutline(DROPSHOT)) {
    assert.ok(Math.abs(Math.hypot(normal[0], normal[1]) - 1) < 1e-9);
    assert.ok(point[0] * normal[0] + point[1] * normal[1] > 0, "normals point outward");
  }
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

test("contoured floors and interior pillars are evaluated and rejected as standard", () => {
  const badlands: ReplayArena = {
    ...STANDARD_SOCCAR_ARENA,
    floor: {
      Banked: {
        center_flat_half_width_x: 1000,
        end_narrowing_per_y2: 2.5e-5,
        curvature: 2.77e-5,
      },
    },
  };
  assert.equal(isStandardSoccarArena(badlands), false);
  assert.equal(arenaFloorZAt(badlands, 0, 0), 0);
  assert.ok(Math.abs(arenaFloorZAt(badlands, 4000, 0) - 249.3) < 1);

  const tokyo: ReplayArena = {
    ...STANDARD_SOCCAR_ARENA,
    floor: {
      SideShelves: {
        ramp_start_x: 2500,
        ramp_end_x: 2960,
        shelf_base_z: 307,
        shelf_slope_x: 0.04424,
        corner_rise_start_y: 3800,
        corner_rise_slope_y: 0.112,
      },
    },
  };
  assert.equal(isStandardSoccarArena(tokyo), false);
  assert.equal(arenaFloorZAt(tokyo, 2000, 0), 0);
  assert.ok(Math.abs(arenaFloorZAt(tokyo, 3800, 1000) - 344.2) < 1);

  const pillars: ReplayArena = {
    ...STANDARD_SOCCAR_ARENA,
    pillars: { inner_x: 1604, outer_x: 2840, half_length_y: 1500 },
  };
  assert.equal(isStandardSoccarArena(pillars), false);
  const outlines = arenaPillarOutlines(pillars);
  assert.equal(outlines.length, 2);
  assert.ok(polygonArea(outlines[0]!) > 0);
  assert.ok(polygonArea(outlines[1]!) > 0);
});
