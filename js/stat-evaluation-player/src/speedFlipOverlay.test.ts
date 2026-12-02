import test from "node:test";
import assert from "node:assert/strict";

import type { ReplayModel } from "@rlrml/player";
import { buildSpeedFlipMarkers, getVisibleSpeedFlipMarkers } from "./speedFlipOverlay.ts";
import { createLegacyStatsTimeline } from "./testStatsTimeline.ts";

test("buildSpeedFlipMarkers uses replay-normalized frame time and player names", () => {
  const replay = {
    frameCount: 4,
    duration: 4,
    frames: [{ time: 0 }, { time: 1.5 }, { time: 2.5 }, { time: 3.5 }],
    ballFrames: [],
    boostPads: [],
    players: [
      {
        id: "Steam:blue-id",
        name: "Blue",
      },
    ],
    timelineEvents: [],
    teamZeroNames: ["Blue"],
    teamOneNames: [],
  } as unknown as ReplayModel;

  const statsTimeline = createLegacyStatsTimeline({
    speed_flip_events: [
      {
        time: 9.2,
        frame: 2,
        player: { Steam: "blue-id" },
        is_team_0: true,
        time_since_kickoff_start: 0.41,
        start_position: [100, -250, 17],
        end_position: [920, -40, 17],
        start_speed: 1230,
        max_speed: 1815,
        forward_speed_gain: 540,
        min_travel_alignment: 0.94,
        max_forward_deviation_degrees: 22,
        roll_sweep_degrees: 165,
        dodge_side_component: 0.8,
        confidence: 0.86,
      },
    ],
  });

  assert.deepEqual(buildSpeedFlipMarkers(statsTimeline, replay), [
    {
      id: "speed-flip:2:Steam:blue-id:860",
      time: 2.5,
      frame: 2,
      isTeamZero: true,
      playerId: "Steam:blue-id",
      playerName: "Blue",
      position: { x: 100, y: -250, z: 17 },
      quality: 0.86,
      qualityLabel: "86%",
    },
  ]);
});

test("getVisibleSpeedFlipMarkers filters markers outside the decay window", () => {
  const markers = [
    {
      id: "speed-flip:1",
      time: 2,
      frame: 1,
      isTeamZero: true,
      playerId: "Steam:blue-id",
      playerName: "Blue",
      position: { x: 0, y: 0, z: 17 },
      quality: 0.8,
      qualityLabel: "80%",
    },
    {
      id: "speed-flip:2",
      time: 8.5,
      frame: 2,
      isTeamZero: false,
      playerId: "Steam:orange-id",
      playerName: "Orange",
      position: { x: 0, y: 0, z: 17 },
      quality: 0.62,
      qualityLabel: "62%",
    },
  ];

  assert.deepEqual(
    getVisibleSpeedFlipMarkers(markers, 10, 3).map((marker) => marker.id),
    ["speed-flip:2"],
  );
});

test("buildSpeedFlipMarkers prefers quality score and appends cancel latency and flaw", () => {
  const replay = {
    frameCount: 4,
    duration: 4,
    frames: [{ time: 0 }, { time: 1.5 }, { time: 2.5 }, { time: 3.5 }],
    ballFrames: [],
    boostPads: [],
    players: [{ id: "Steam:blue-id", name: "Blue" }],
    timelineEvents: [],
    teamZeroNames: ["Blue"],
    teamOneNames: [],
  } as unknown as ReplayModel;

  const statsTimeline = createLegacyStatsTimeline({
    speed_flip_events: [
      {
        time: 9.2,
        frame: 2,
        player: { Steam: "blue-id" },
        is_team_0: true,
        time_since_kickoff_start: 0.41,
        start_position: [100, -250, 17],
        end_position: [920, -40, 17],
        start_speed: 1230,
        max_speed: 1815,
        forward_speed_gain: 540,
        min_travel_alignment: 0.94,
        max_forward_deviation_degrees: 22,
        roll_sweep_degrees: 165,
        dodge_side_component: 0.8,
        confidence: 0.86,
        quality: {
          overall_score: 0.71,
          cancel_timing_score: 0.4,
          cancel_hold_score: 0.82,
          dodge_angle_score: 1,
          jump_crispness_score: 0.8,
          recovery_score: 0.8,
          boost_efficiency_score: null,
          cancel_onset_ms: 118,
          dodge_angle_off_forward_degrees: 34,
          pre_turn_angle_degrees: 5,
          first_jump_to_dodge_seconds: 0.11,
          max_height_during_dodge: 88,
          end_uprightness: -0.6,
          end_heading_alignment_degrees: 12,
          boost_mode: "boostless",
          boost_active_duration_seconds: 0,
          reached_supersonic: false,
          nose_scrape_detected: false,
          primary_flaw: "late_cancel",
        },
      },
    ],
  });

  const markers = buildSpeedFlipMarkers(statsTimeline, replay);
  assert.equal(markers[0]?.quality, 0.71);
  assert.equal(markers[0]?.qualityLabel, "71% · 118ms · late cancel");
});
