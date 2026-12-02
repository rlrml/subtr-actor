import test from "node:test";
import assert from "node:assert/strict";

import { SubtrActorPlayer } from "../src/player/adapter/SubtrActorPlayer.ts";

test("players sharing a display name keep separate entities", () => {
  const raw = {
    meta: {
      team_zero: [{ remote_id: { Steam: "1" }, name: "Same" }],
      team_one: [{ remote_id: { Steam: "2" }, name: "Same" }],
    },
    frame_data: {
      metadata_frames: [{ time: 0 }, { time: 1 }],
      ball_data: { frames: [] },
      players: [
        [{ Steam: "1" }, { frames: [] }],
        [{ Steam: "2" }, { frames: [] }],
      ],
    },
  };

  const adapter = new SubtrActorPlayer(raw as never);

  assert.deepEqual(
    adapter.playerList.map(({ id, name, team }) => ({ id, name, team })),
    [
      { id: "Steam:1", name: "Same", team: 0 },
      { id: "Steam:2", name: "Same (2)", team: 1 },
    ],
  );
  assert.equal(adapter.players.size, 2);
  assert.equal(adapter.players.get("Same (2)")?.id, "Steam:2");
});

test("car visibility follows missing bodies across demolition and respawn seeks", () => {
  const live = {
    Data: {
      rigid_body: {
        location: { x: 100, y: 200, z: 17 },
        rotation: { x: 0, y: 0, z: 0, w: 1 },
      },
      boost_amount: 100,
      boost_active: true,
      player_name: "Driver",
      team: 0,
      is_team_0: true,
    },
  };
  const raw = {
    meta: { team_zero: [], team_one: [] },
    frame_data: {
      metadata_frames: Array.from({ length: 6 }, (_, time) => ({
        time: time + 10,
        seconds_remaining: 300 - time,
      })),
      ball_data: { frames: [] },
      players: [["driver", { frames: ["Empty", live, "Empty", "Empty", live, "Empty"] }]],
    },
  } satisfies ConstructorParameters<typeof SubtrActorPlayer>[0];
  const adapter = new SubtrActorPlayer(raw, { timelineCompaction: false });
  const car = adapter.getPlayer("Driver")!;
  for (const [time, visible] of [
    [0, false],
    [1, true],
    [1.99, true],
    [2, false],
    [3.99, false],
    [4, true],
    [5, false],
    [3, false],
    [1, true],
    [4, true],
    [0, false],
  ] as const) {
    adapter.seek(time);
    assert.equal(car.isVisible, visible, `visibility at ${time}`);
    if (!visible) assert.equal(car.isBoosting, false);
  }
});

test("ball visibility tracks Empty vs Data frames across seeks", () => {
  const ballLive = {
    Data: {
      rigid_body: {
        location: { x: 0, y: 0, z: 93 },
        rotation: { x: 0, y: 0, z: 0, w: 1 },
      },
    },
  };
  const raw = {
    meta: { team_zero: [], team_one: [] },
    frame_data: {
      metadata_frames: Array.from({ length: 5 }, (_, time) => ({
        time: time + 5,
        seconds_remaining: 300 - time,
      })),
      ball_data: { frames: ["Empty", ballLive, "Empty", ballLive, "Empty"] },
      players: [],
    },
  } satisfies ConstructorParameters<typeof SubtrActorPlayer>[0];

  const adapter = new SubtrActorPlayer(raw, { timelineCompaction: false });
  for (const [time, visible] of [
    [0, false],
    [1, true],
    [2, false],
    [3, true],
    [4, false],
    [1, true],
    [0, false],
  ] as const) {
    adapter.seek(time);
    assert.equal(adapter.ball.visible, visible, `ball visibility at ${time}`);
  }
});

test("player ballCam respects event time bounds, scans past null entries, and compacts with timelineCompaction", () => {
  const live = {
    Data: {
      rigid_body: {
        location: { x: 100, y: 200, z: 17 },
        rotation: { x: 0, y: 0, z: 0, w: 1 },
      },
      boost_amount: 100,
      boost_active: false,
      player_name: "Driver",
      team: 0,
      is_team_0: true,
    },
  };
  // Prematch frames at t=0,1 (countdown > 0), kickoff go at frame 2 (t=2),
  // then events at frames 4 (t=4, ballCam=false), 5 (t=5, ballCam=null),
  // 6 (t=6, ballCam=true), 7 (t=7, ballCam=null).
  const raw = {
    meta: {
      team_zero: [{ remote_id: { Steam: "1" }, name: "Driver" }],
      team_one: [],
    },
    frame_data: {
      metadata_frames: [
        { time: 10, seconds_remaining: 300, replicated_game_state_time_remaining: 2 },
        { time: 11, seconds_remaining: 300, replicated_game_state_time_remaining: 1 },
        { time: 12, seconds_remaining: 300, replicated_game_state_time_remaining: 0 },
        { time: 13, seconds_remaining: 299, replicated_game_state_time_remaining: 0 },
        { time: 14, seconds_remaining: 298, replicated_game_state_time_remaining: 0 },
        { time: 15, seconds_remaining: 297, replicated_game_state_time_remaining: 0 },
        { time: 16, seconds_remaining: 296, replicated_game_state_time_remaining: 0 },
        { time: 17, seconds_remaining: 295, replicated_game_state_time_remaining: 0 },
      ],
      ball_data: { frames: [] },
      players: [[{ Steam: "1" }, { frames: Array.from({ length: 8 }, () => live) }]],
    },
    player_camera_events: [
      [
        { Steam: "1" },
        [
          { frame: 4, ball_cam_active: false },
          { frame: 5, ball_cam_active: null },
          { frame: 6, ball_cam_active: true },
          { frame: 7, ball_cam_active: null },
        ],
      ],
    ],
  } satisfies ConstructorParameters<typeof SubtrActorPlayer>[0];

  // Uncompacted: first event is at t=4.
  const rawAdapter = new SubtrActorPlayer(raw, { timelineCompaction: false });
  const rawCar = rawAdapter.getPlayer("Driver")!;
  rawAdapter.seek(3);
  assert.equal(rawCar.isBallCam, true, "before first camera event should keep default true");
  // Jump directly onto the null entry at t=5 (after false at t=4).
  rawAdapter.seek(5);
  assert.equal(rawCar.isBallCam, false, "null entry should scan back to last non-null ballCam");
  rawAdapter.seek(7);
  assert.equal(rawCar.isBallCam, true, "null entry at t=7 should scan back to true at t=6");
  // Scrubbing back before the first event resets to default true.
  rawAdapter.seek(5);
  assert.equal(rawCar.isBallCam, false);
  rawAdapter.seek(2);
  assert.equal(rawCar.isBallCam, true);

  // Compacted: prematch of 2s is removed, so frame 4 shifts from t=4 to t=2.
  const compactedAdapter = new SubtrActorPlayer(raw, { timelineCompaction: true });
  const compactedCar = compactedAdapter.getPlayer("Driver")!;
  compactedAdapter.seek(1.5);
  assert.equal(compactedCar.isBallCam, true, "before compacted t=2 event");
  compactedAdapter.seek(2.5);
  assert.equal(compactedCar.isBallCam, false, "after compacted t=2 event (shifted from t=4)");
  compactedAdapter.seek(4.5);
  assert.equal(compactedCar.isBallCam, true, "after compacted t=4 event (shifted from t=6)");
});

test("SubtrActorPlayer compacts sparse camera events across post-goal gaps without flipping early", () => {
  const live = {
    location: { x: 0, y: 0, z: 17 },
    rotation: { x: 0, y: 0, z: 0, w: 1 },
    boost_amount: 33,
    boost_active: false,
    powerslide_active: false,
    jump_active: false,
    double_jump_active: false,
    dodge_active: false,
  };
  // Frames 0..3 at t=0.0..0.3, goal at frame 2, then a 5.0s post-goal gap
  // between frame 3 (t=0.3) and frame 4 (t=5.3), continuing through frame 14 (t=6.3).
  const frameTimes = [0.0, 0.1, 0.2, 0.3, 5.3, 5.4, 5.5, 5.6, 5.7, 5.8, 5.9, 6.0, 6.1, 6.2, 6.3];
  const raw = {
    meta: {
      team_zero: [{ name: "Driver", remote_id: { Steam: "1" } }],
      team_one: [],
    },
    frame_data: {
      metadata_frames: frameTimes.map((time) => ({
        time,
        seconds_remaining: 300,
        replicated_game_state_time_remaining: 0,
      })),
      ball_data: { frames: [] },
      players: [[{ Steam: "1" }, { frames: frameTimes.map(() => live) }]],
    },
    goal_events: [{ frame: 2, time: 0.2 }],
    player_camera_events: [
      [
        { Steam: "1" },
        [
          { frame: 0, ball_cam_active: true },
          { frame: 14, ball_cam_active: false },
        ],
      ],
    ],
  } satisfies ConstructorParameters<typeof SubtrActorPlayer>[0];

  const adapter = new SubtrActorPlayer(raw, { timelineCompaction: true });
  const car = adapter.getPlayer("Driver")!;

  // Gap of 5.0s is removed, so frame 14 (t=6.3) compacts to t=1.3.
  // Ball cam must remain true right after the gap boundary (t=0.35, t=1.0)
  // and only flip to false once reaching the compacted toggle time (t=1.3).
  adapter.seek(0.2);
  assert.equal(car.isBallCam, true);
  adapter.seek(0.35);
  assert.equal(car.isBallCam, true, "must not flip early at post-goal gap boundary");
  adapter.seek(1.0);
  assert.equal(car.isBallCam, true, "must remain true until the actual compacted toggle time");
  adapter.seek(1.35);
  assert.equal(car.isBallCam, false, "must flip to false after compacted toggle at t=1.3");
});

test("SubtrActorPlayer preserves last non-null prematch ballCam when final prematch event is null", () => {
  const live = {
    location: { x: 0, y: 0, z: 17 },
    rotation: { x: 0, y: 0, z: 0, w: 1 },
    boost_amount: 33,
    boost_active: false,
    powerslide_active: false,
    jump_active: false,
    double_jump_active: false,
    dodge_active: false,
  };
  const raw = {
    meta: {
      team_zero: [{ name: "Driver", remote_id: { Steam: "1" } }],
      team_one: [],
    },
    frame_data: {
      metadata_frames: [
        { time: 10, seconds_remaining: 300, replicated_game_state_time_remaining: 2 },
        { time: 11, seconds_remaining: 300, replicated_game_state_time_remaining: 1 },
        { time: 12, seconds_remaining: 300, replicated_game_state_time_remaining: 0 },
        { time: 13, seconds_remaining: 299, replicated_game_state_time_remaining: 0 },
      ],
      ball_data: { frames: [] },
      players: [[{ Steam: "1" }, { frames: Array.from({ length: 4 }, () => live) }]],
    },
    player_camera_events: [
      [
        { Steam: "1" },
        [
          { frame: 0, ball_cam_active: false },
          { frame: 1, ball_cam_active: null },
        ],
      ],
    ],
  } satisfies ConstructorParameters<typeof SubtrActorPlayer>[0];

  const adapter = new SubtrActorPlayer(raw, { timelineCompaction: true });
  const car = adapter.getPlayer("Driver")!;
  adapter.seek(0.5);
  assert.equal(
    car.isBallCam,
    false,
    "prematch compaction should retain earlier non-null ballCam when final prematch entry is null",
  );
});
