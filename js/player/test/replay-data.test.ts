import test from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";

import { normalizeReplayData, normalizeReplayDataAsync } from "../src/replay-data";
import { formatReplayLoadProgress, formatReplayLoadProgressMeta } from "../src/load-ui";
import {
  getReplayHitboxSpec,
  inferReplayHitboxKind,
  inferReplayHitboxKindFromBodyName,
} from "../src/hitboxes";
import type { RawReplayFramesData } from "../src/types";

type HitboxKind = "breakout" | "dominus" | "hybrid" | "merc" | "octane" | "plank";

const RUST_HITBOX_FAMILY_TO_KIND: Readonly<Record<string, HitboxKind>> = {
  Breakout: "breakout",
  Dominus: "dominus",
  Hybrid: "hybrid",
  Merc: "merc",
  Octane: "octane",
  Plank: "plank",
};

function rigidBody(x: number, y: number, z: number) {
  return {
    sleeping: false,
    location: { x, y, z },
    rotation: { x: 0, y: 0, z: 0, w: 1 },
    linear_velocity: { x: x * 10, y: y * 10, z: z * 10 },
    angular_velocity: { x: 0, y: 0, z: 0 },
  };
}

function playerFrame(playerName: string, index: number) {
  return {
    Data: {
      rigid_body: rigidBody(index, 0, 17),
      boost_amount: 128,
      boost_active: false,
      powerslide_active: false,
      jump_active: false,
      double_jump_active: false,
      dodge_active: false,
      player_name: playerName,
      team: playerName.startsWith("Blue") ? 0 : 1,
      is_team_0: playerName.startsWith("Blue"),
    },
  };
}

function ballFrame(index: number) {
  return {
    Data: {
      rigid_body: rigidBody(index, 50, 93),
    },
  };
}

function buildReplayData(frameCount: number, playerCount = 4): RawReplayFramesData {
  const teamZero = Array.from({ length: Math.ceil(playerCount / 2) }, (_, index) => ({
    remote_id: { Steam: `blue-player-${index}` },
    stats: null,
    name: `Blue ${index + 1}`,
  }));
  const teamOne = Array.from({ length: Math.floor(playerCount / 2) }, (_, index) => ({
    remote_id: { Steam: `orange-player-${index}` },
    stats: null,
    name: `Orange ${index + 1}`,
  }));
  const players: RawReplayFramesData["frame_data"]["players"] = [...teamZero, ...teamOne].map(
    (player): RawReplayFramesData["frame_data"]["players"][number] => [
      player.remote_id,
      {
        frames: Array.from({ length: frameCount }, (_, index) => playerFrame(player.name, index)),
      },
    ],
  );

  return {
    meta: {
      team_zero: teamZero,
      team_one: teamOne,
      all_headers: [],
    },
    frame_data: {
      metadata_frames: Array.from({ length: frameCount }, (_, index) => ({
        time: 10 + index * 0.1,
        seconds_remaining: 300 - index * 0.1,
        replicated_game_state_name: 0,
        replicated_game_state_time_remaining: 0,
      })),
      ball_data: {
        frames: Array.from({ length: frameCount }, (_, index) => ballFrame(index)),
      },
      players,
    },
    demolish_infos: [],
    boost_pad_events: [],
    boost_pads: [],
    replay_tick_marks: [],
    touch_events: [],
    dodge_refreshed_events: [],
    player_stat_events: [],
    goal_events: [],
  };
}

function assertMonotonicProgress(progressValues: number[]): void {
  assert.equal(progressValues[0], 0);
  assert.equal(progressValues.at(-1), 1);

  for (let index = 1; index < progressValues.length; index += 1) {
    assert.ok(progressValues[index]! >= progressValues[index - 1]!, "expected monotonic progress");
  }
}

function rustGeometrySource(): string {
  return readFileSync(new URL("../../../src/util/geometry.rs", import.meta.url), "utf8");
}

function rustFamilyToHitboxKind(family: string): HitboxKind {
  const kind = RUST_HITBOX_FAMILY_TO_KIND[family];
  assert.ok(kind, `unknown Rust hitbox family ${family}`);
  return kind;
}

function parseRustBodyIdHitboxes(): Map<number, HitboxKind> {
  const source = rustGeometrySource();
  const functionSource = source.match(
    /pub fn hitbox_family_for_body_id[\s\S]*?\n}\n\npub fn hitbox_family_for_body_name/,
  )?.[0];
  assert.ok(functionSource, "expected to find Rust body-id hitbox mapping");

  const out = new Map<number, HitboxKind>();
  const armPattern =
    /([0-9\s|]+)=>\s*(?:\{\s*)?Some\(CarHitboxFamily::(Breakout|Dominus|Hybrid|Merc|Octane|Plank)\)/g;
  for (const match of functionSource.matchAll(armPattern)) {
    const hitbox = rustFamilyToHitboxKind(match[2]!);
    for (const rawBodyId of match[1]!.match(/\d+/g) ?? []) {
      out.set(Number(rawBodyId), hitbox);
    }
  }

  assert.ok(out.size > 200, "expected Rust body-id hitbox mapping to be populated");
  return out;
}

function parseRustBodyNameHitboxes(): Array<readonly [string, HitboxKind]> {
  const source = rustGeometrySource();
  const out: Array<readonly [string, HitboxKind]> = [];
  const families = [
    ["BREAKOUT", "breakout"],
    ["DOMINUS", "dominus"],
    ["HYBRID", "hybrid"],
    ["MERC", "merc"],
    ["OCTANE", "octane"],
    ["PLANK", "plank"],
  ] as const;

  for (const [rustPrefix, hitbox] of families) {
    const bodyArraySource = source.match(
      new RegExp(`const ${rustPrefix}_HITBOX_BODIES: &\\[&str\\] = &\\[([\\s\\S]*?)\\];`),
    )?.[1];
    assert.ok(bodyArraySource, `expected to find Rust ${rustPrefix} body-name mapping`);

    for (const match of bodyArraySource.matchAll(/"((?:[^"\\]|\\.)*)"/g)) {
      out.push([match[1]!.replace(/\\"/g, '"'), hitbox]);
    }
  }

  assert.ok(out.length > 150, "expected Rust body-name hitbox mapping to be populated");
  return out;
}

interface RustHitboxSpec {
  kind: HitboxKind;
  length: number;
  width: number;
  height: number;
  slopeDegrees: number;
  groundHeightFront: number;
  groundHeightBack: number;
  offset: number;
  elevation: number;
}

function parseRustHitboxSpecs(): Map<HitboxKind, RustHitboxSpec> {
  const source = rustGeometrySource();
  const defaultOffset = Number(source.match(/const DEFAULT_OFFSET: f32 = ([\d.-]+);/)?.[1]);
  const defaultElevation = Number(source.match(/const DEFAULT_ELEVATION: f32 = ([\d.-]+);/)?.[1]);
  assert.ok(Number.isFinite(defaultOffset), "expected Rust default hitbox offset");
  assert.ok(Number.isFinite(defaultElevation), "expected Rust default hitbox elevation");

  const specs = new Map<HitboxKind, RustHitboxSpec>();
  const presetPattern =
    /pub const fn (breakout|dominus|hybrid|merc|octane|plank)\(\) -> Self \{\s*Self::from_preset\(\s*CarHitboxFamily::(Breakout|Dominus|Hybrid|Merc|Octane|Plank),\s*([\d.-]+),\s*([\d.-]+),\s*([\d.-]+),\s*([\d.-]+),\s*([\d.-]+),\s*([\d.-]+),\s*\)\s*\}/g;
  for (const match of source.matchAll(presetPattern)) {
    const kind = match[1] as HitboxKind;
    assert.equal(rustFamilyToHitboxKind(match[2]!), kind);
    specs.set(kind, {
      kind,
      length: Number(match[3]),
      width: Number(match[4]),
      height: Number(match[5]),
      slopeDegrees: Number(match[6]),
      groundHeightFront: Number(match[7]),
      groundHeightBack: Number(match[8]),
      offset: defaultOffset,
      elevation: defaultElevation,
    });
  }

  assert.equal(specs.size, 6, "expected every Rust hitbox preset to be parsed");
  return specs;
}

function assertNearlyEqual(actual: number, expected: number, label: string): void {
  assert.ok(
    Math.abs(actual - expected) < 0.000_001,
    `${label}: expected ${expected}, got ${actual}`,
  );
}

test("normalization progress is reported headlessly at a bounded cadence", () => {
  const progressValues: number[] = [];
  const frameCounts: number[] = [];

  normalizeReplayData(buildReplayData(240), {
    onProgress(progress, details) {
      progressValues.push(progress);
      frameCounts.push(details.processedFrames);
    },
  });

  assertMonotonicProgress(progressValues);
  assert.equal(frameCounts[0], 0);
  assert.equal(frameCounts.at(-1), 1440);
  assert.ok(progressValues.length > 10, "expected incremental progress reports");
  assert.ok(progressValues.length <= 210, "expected throttled progress reports");

  for (let index = 1; index < progressValues.length; index += 1) {
    const previous = progressValues[index - 1]!;
    const current = progressValues[index]!;
    if (current === 1) {
      continue;
    }
    assert.ok(
      current - previous >= 0.005 - Number.EPSILON,
      "expected reports to respect the default progress delta",
    );
  }
});

test("normalization progress can be reported by processed frame records", () => {
  const progressValues: number[] = [];
  const frameCounts: number[] = [];

  normalizeReplayData(buildReplayData(240), {
    progressReportMinDelta: 1,
    progressReportFrameInterval: 300,
    onProgress(progress, details) {
      progressValues.push(progress);
      frameCounts.push(details.processedFrames);
      assert.equal(details.totalFrames, 1440);
    },
  });

  assert.deepEqual(frameCounts, [0, 300, 600, 900, 1200, 1440]);
  assert.equal(progressValues[0], 0);
  assert.equal(progressValues.at(-1), 1);
});

test("normalization progress report cadence is configurable", () => {
  const progressValues: number[] = [];

  normalizeReplayData(buildReplayData(240), {
    progressReportMinDelta: 0.25,
    onProgress(progress) {
      progressValues.push(progress);
    },
  });

  assertMonotonicProgress(progressValues);
  assert.ok(progressValues.length >= 4, "expected phase-sized reports");
  assert.ok(progressValues.length <= 6, "expected sparse progress reports");

  for (let index = 1; index < progressValues.length; index += 1) {
    const previous = progressValues[index - 1]!;
    const current = progressValues[index]!;
    if (current === 1) {
      continue;
    }
    assert.ok(
      current - previous >= 0.25 - Number.EPSILON,
      "expected reports to respect the configured progress delta",
    );
  }
});

test("normalization carries inferred player hitbox metadata", () => {
  const raw = buildReplayData(2, 4);
  raw.meta.team_zero[0]!.car_hitbox_family = "Dominus";
  raw.meta.team_zero[1]!.car_body_id = 4284;
  raw.meta.team_one[0]!.car_body_id = 999_999;
  raw.meta.team_one[0]!.car_body_name = "Ford Mustang Shelby GT500";
  raw.meta.team_zero[0]!.stats = {
    Body: { Str: "Merc" },
  };
  raw.meta.team_one[0]!.stats = {
    LoadoutBody: { Str: "Merc" },
  };

  const replay = normalizeReplayData(raw);

  assert.equal(replay.players[0]!.hitbox.kind, "dominus");
  assert.equal(replay.players[1]!.hitbox.kind, "octane");
  assert.equal(replay.players[2]!.hitbox.kind, "dominus");
});

test("hitbox inference covers BakkesMod CARBODY ids", () => {
  const expected = parseRustBodyIdHitboxes();

  for (const [bodyId, hitbox] of expected) {
    assert.equal(
      inferReplayHitboxKind({
        remote_id: { Steam: `body-${bodyId}` },
        stats: null,
        name: `Body ${bodyId}`,
        car_body_id: bodyId,
      }),
      hitbox,
      `body id ${bodyId}`,
    );
  }
});

test("player hitbox specs match Rust hitbox presets", () => {
  for (const [kind, expected] of parseRustHitboxSpecs()) {
    const actual = getReplayHitboxSpec(kind);
    assert.equal(actual.kind, expected.kind);
    assertNearlyEqual(actual.length, expected.length, `${kind} length`);
    assertNearlyEqual(actual.width, expected.width, `${kind} width`);
    assertNearlyEqual(actual.height, expected.height, `${kind} height`);
    assertNearlyEqual(actual.slopeDegrees, expected.slopeDegrees, `${kind} slope`);
    assertNearlyEqual(
      actual.groundHeightFront,
      expected.groundHeightFront,
      `${kind} front ground height`,
    );
    assertNearlyEqual(
      actual.groundHeightBack,
      expected.groundHeightBack,
      `${kind} back ground height`,
    );
    assertNearlyEqual(actual.offset, expected.offset, `${kind} offset`);
    assertNearlyEqual(actual.elevation, expected.elevation, `${kind} elevation`);
  }
});

test("hitbox inference recognizes every Rust body-name mapping", () => {
  for (const [bodyName, hitbox] of parseRustBodyNameHitboxes()) {
    assert.equal(inferReplayHitboxKindFromBodyName(bodyName), hitbox, bodyName);
  }
});

test("hitbox inference prefers explicit family over body id and stats text", () => {
  assert.equal(
    inferReplayHitboxKind({
      remote_id: { Steam: "explicit-family" },
      stats: {
        Body: { Str: "Merc" },
      },
      name: "Explicit Family",
      car_body_id: 4284,
      car_body_name: "Merc",
      car_hitbox_family: "Dominus",
    }),
    "dominus",
  );
});

test("hitbox inference uses explicit body name before stats text", () => {
  assert.equal(
    inferReplayHitboxKind({
      remote_id: { Steam: "explicit-body-name" },
      stats: {
        Body: { Str: "Merc" },
      },
      name: "Explicit Body Name",
      car_body_id: 999_999,
      car_body_name: "Ford Mustang Shelby GT500",
    }),
    "dominus",
  );
});

test("hitbox inference treats explicit family as a family label, not a body name", () => {
  assert.equal(
    inferReplayHitboxKind({
      remote_id: { Steam: "malformed-explicit-family" },
      stats: null,
      name: "Malformed Explicit Family",
      car_body_id: 4284,
      car_body_name: "Merc",
      car_hitbox_family: "Ford Mustang Shelby GT500",
    }),
    "octane",
  );
});

test("hitbox inference recognizes newer body name aliases", () => {
  assert.equal(inferReplayHitboxKindFromBodyName("Aston Martin Valhalla"), "breakout");
  assert.equal(inferReplayHitboxKindFromBodyName("BMW M2 Racing"), "dominus");
  assert.equal(inferReplayHitboxKindFromBodyName("Ford Mustang Shelby GT500"), "dominus");
  assert.equal(inferReplayHitboxKindFromBodyName("Rivian R1S"), "hybrid");
  assert.equal(inferReplayHitboxKindFromBodyName("Pizza Planet Delivery Truck"), "merc");
  assert.equal(inferReplayHitboxKindFromBodyName("Psyclops"), "octane");
});

test("normalization uses explicit player hitbox fields before stats text", () => {
  const raw = buildReplayData(2, 2);
  raw.meta.team_zero[0]!.car_hitbox_family = "plank";
  raw.meta.team_zero[0]!.stats = {
    Body: { Str: "Dominus" },
  };
  raw.meta.team_one[0]!.car_body_id = 30;

  const replay = normalizeReplayData(raw);

  assert.equal(replay.players[0]!.hitbox.kind, "plank");
  assert.equal(replay.players[1]!.hitbox.kind, "merc");
});

test("async normalization can yield without a progress callback", async () => {
  let yieldCount = 0;
  const raw = buildReplayData(12);

  const replay = await normalizeReplayDataAsync(raw, {
    yieldEveryMs: 0,
    yieldToMainThread: async () => {
      yieldCount += 1;
    },
  });

  assert.deepEqual(replay, normalizeReplayData(raw));
  assert.ok(yieldCount > 1, "expected async normalization to yield headlessly");
});

test("normalization exposes replay tick marks and timeline bookmark events", () => {
  const raw = buildReplayData(4, 0);
  raw.replay_tick_marks = [
    {
      description: "Team0Goal",
      frame: 2,
      time: 12,
    },
  ];

  const replay = normalizeReplayData(raw);

  assert.deepEqual(replay.tickMarks, [
    {
      id: "bookmark:2:Team0Goal:0",
      description: "Team0Goal",
      frame: 2,
      time: 2,
    },
  ]);
  assert.deepEqual(
    replay.timelineEvents.filter((event) => event.kind === "bookmark"),
    [
      {
        id: "bookmark:2:Team0Goal:0",
        time: 2,
        seekTime: 2,
        frame: 2,
        kind: "bookmark",
        label: "Team0Goal",
        shortLabel: "BM",
        iconName: "bookmark",
      },
    ],
  );
});

test("normalization keeps PlayStation players with duplicate online ids distinct", () => {
  const firstId = {
    PlayStation: {
      online_id: "1",
      name: "Raptor_Attacks_",
      unknown1: [98, 51, 117, 115, 112, 115, 52, 0],
    },
  };
  const secondId = {
    PlayStation: {
      online_id: "1",
      name: "remrocker29",
      unknown1: [97, 51, 117, 115, 112, 115, 52, 0],
    },
  };
  const raw = buildReplayData(2, 0);
  raw.meta.team_zero = [{ remote_id: firstId, stats: null, name: "Raptor_Attacks_" }];
  raw.meta.team_one = [{ remote_id: secondId, stats: null, name: "remrocker29" }];
  raw.frame_data.players = [
    [
      firstId,
      {
        frames: [playerFrame("Raptor_Attacks_", 0), playerFrame("Raptor_Attacks_", 1)],
      },
    ],
    [
      secondId,
      {
        frames: [playerFrame("remrocker29", 0), playerFrame("remrocker29", 1)],
      },
    ],
  ];

  const replay = normalizeReplayData(raw);

  assert.equal(replay.players.length, 2);
  assert.notEqual(replay.players[0]!.id, replay.players[1]!.id);
  assert.deepEqual(
    replay.players.map((player) => player.name),
    ["Raptor_Attacks_", "remrocker29"],
  );
});

test("normalization marks carried player frame gaps as not present", () => {
  const raw = buildReplayData(3, 2);
  raw.frame_data.players[0]![1].frames = [
    playerFrame("Blue 1", 0),
    "Empty",
    playerFrame("Blue 1", 2),
  ];

  const replay = normalizeReplayData(raw);
  const frames = replay.players[0]!.frames;

  assert.equal(frames[0]!.isPresent, true);
  assert.equal(frames[1]!.isPresent, false);
  assert.deepEqual(frames[1]!.position, frames[0]!.position);
  assert.equal(frames[2]!.isPresent, true);
});

test("normalization includes victim location on demo timeline events", () => {
  const raw = buildReplayData(3, 2);
  raw.demolish_infos = [
    {
      time: 10.1,
      seconds_remaining: 299.9,
      frame: 1,
      attacker: { Steam: "blue-player-0" },
      victim: { Steam: "orange-player-0" },
      attacker_velocity: { x: 2300, y: 0, z: 0 },
      victim_velocity: { x: 0, y: 0, z: 0 },
      victim_location: { x: 120, y: -300, z: 17 },
    },
  ];

  const replay = normalizeReplayData(raw);
  const demoEvent = replay.timelineEvents.find((event) => event.kind === "demo");

  assert.equal(demoEvent?.secondaryPlayerId, "Steam:orange-player-0");
  assert.deepEqual(demoEvent?.location, { x: 120, y: -300, z: 17 });
});

test("normalization carries shot metadata onto shot timeline events", () => {
  const raw = buildReplayData(3, 2);
  const shot = {
    shot_touch_position: { x: 10, y: 1200, z: 93 },
    ball_position: { x: 10, y: 1200, z: 93 },
    ball_velocity: { x: 0, y: 1800, z: 0 },
    ball_speed: 1800,
    player_position: { x: 10, y: 1000, z: 17 },
    player_velocity: { x: 0, y: 1200, z: 0 },
    player_speed: 1200,
    player_distance_to_ball: 214,
    target_goal_position: { x: 0, y: 5120, z: 93 },
    distance_to_goal_center: 3920,
    distance_to_goal_line: 3920,
    ball_goal_alignment: 1,
    ball_speed_toward_goal: 1800,
    resulting_save: {
      time: 10.35,
      frame: 2,
      player: { Steam: "orange-player-0" },
      player_position: { x: 0, y: 5100, z: 17 },
      is_team_0: false,
    },
  };
  raw.player_stat_events = [
    {
      time: 10.1,
      frame: 1,
      player: { Steam: "blue-player-0" },
      is_team_0: true,
      kind: "Shot",
      shot,
    },
  ];

  const replay = normalizeReplayData(raw);
  const shotEvent = replay.timelineEvents.find((event) => event.kind === "shot");

  assert.deepEqual(shotEvent?.location, shot.shot_touch_position);
  assert.deepEqual(shotEvent?.shot, shot);
});

test("async normalization yields at configured frame progress intervals", async () => {
  let yieldCount = 0;
  const raw = buildReplayData(24);

  const replay = await normalizeReplayDataAsync(raw, {
    progressReportMinDelta: 1,
    progressReportFrameInterval: 24,
    yieldEveryMs: Number.POSITIVE_INFINITY,
    onProgress() {},
    yieldToMainThread: async () => {
      yieldCount += 1;
    },
  });

  assert.deepEqual(replay, normalizeReplayData(raw));
  assert.ok(
    yieldCount >= 5,
    "expected frame progress reports to give the browser paint opportunities",
  );
});

test("async normalization yields when percent progress reports are emitted", async () => {
  let yieldCount = 0;
  const raw = buildReplayData(240);

  const replay = await normalizeReplayDataAsync(raw, {
    progressReportMinDelta: 0.25,
    yieldEveryMs: Number.POSITIVE_INFINITY,
    onProgress() {},
    yieldToMainThread: async () => {
      yieldCount += 1;
    },
  });

  assert.deepEqual(replay, normalizeReplayData(raw));
  assert.ok(yieldCount >= 3, "expected progress reports to give the browser paint opportunities");
});

test("replay loading text shows incremental normalization substeps", () => {
  assert.equal(
    formatReplayLoadProgress({ stage: "normalizing", progress: 0.72 }),
    "Normalizing replay data... 72%",
  );
  assert.equal(
    formatReplayLoadProgressMeta({ stage: "normalizing", progress: 0.1 }),
    "Decoding structured replay data",
  );
  assert.equal(
    formatReplayLoadProgressMeta({ stage: "normalizing", progress: 0.5 }),
    "Parsing frame data",
  );
  assert.equal(
    formatReplayLoadProgressMeta({ stage: "normalizing", progress: 0.72 }),
    "Building playback model",
  );
  assert.equal(
    formatReplayLoadProgressMeta({ stage: "normalizing", progress: 1 }),
    "Playback model ready",
  );
});

test("normalizeReplayData extracts camera settings from camera_settings and tagged HeaderPropTs stats", () => {
  const raw = buildReplayData(3, 2);
  raw.meta.team_zero[0]!.camera_settings = {
    fov: 109,
    height: 110,
    angle: -5,
    distance: 280,
    stiffness: 0.7,
    swivel_speed: 5.5,
    transition_speed: 1.4,
  };
  raw.meta.team_one[0]!.stats = {
    CameraFOV: { Float: 105 },
    CameraHeight: { Int: 100 },
    CameraPitch: { Float: -3 },
    CameraDistance: { Float: 260 },
    CameraStiffness: { Float: 0.35 },
    CameraSwivelSpeed: { Float: 4.2 },
    CameraTransitionSpeed: { Float: 1.2 },
  };

  const replay = normalizeReplayData(raw);
  const blue = replay.players.find((player) => player.name === "Blue 1");
  const orange = replay.players.find((player) => player.name === "Orange 1");

  assert.deepEqual(blue?.cameraSettings, {
    fov: 109,
    height: 110,
    pitch: -5,
    distance: 280,
    stiffness: 0.7,
    swivelSpeed: 5.5,
    transitionSpeed: 1.4,
  });
  assert.deepEqual(orange?.cameraSettings, {
    fov: 105,
    height: 100,
    pitch: -3,
    distance: 260,
    stiffness: 0.35,
    swivelSpeed: 4.2,
    transitionSpeed: 1.2,
  });
});
