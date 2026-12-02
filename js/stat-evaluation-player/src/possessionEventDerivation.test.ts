import test from "node:test";
import assert from "node:assert/strict";

import { applyPossessionEventDerivedStats } from "./possessionEventDerivation.ts";
import { createStatsFrame, createStatsTimeline } from "./testStatsTimeline.ts";

function assertClose(actual: number | undefined, expected: number): void {
  assert.ok(actual != null && Math.abs(actual - expected) < 1e-6, `${actual} != ${expected}`);
}

test("possession event derivation populates compacted team stats", () => {
  const timeline = createStatsTimeline({
    events: {
      // Possession events carry only who-has-the-ball; the ball's third/half
      // come from the ball_third / ball_half streams and are joined per frame.
      possession: [
        { time: 1, frame: 10, active: true, possession_state: "team_zero" },
        { time: 1.1, frame: 11, active: true, possession_state: "neutral" },
        { time: 1.2, frame: 12, active: true, possession_state: "team_one" },
      ],
      ball_third: [
        { time: 1, frame: 10, active: true, field_third: "team_zero_third" },
        { time: 1.1, frame: 11, active: true, field_third: "neutral_third" },
        { time: 1.2, frame: 12, active: true, field_third: "team_one_third" },
      ],
      ball_half: [
        { time: 1, frame: 10, active: true, field_half: "team_zero_side" },
        { time: 1.1, frame: 11, active: true, field_half: "team_zero_side" },
        { time: 1.2, frame: 12, active: true, field_half: "team_one_side" },
      ],
    },
    frames: [
      createStatsFrame({ frame_number: 9, time: 0.9 }),
      createStatsFrame({ frame_number: 10, time: 1, dt: 0.1 }),
      createStatsFrame({ frame_number: 11, time: 1.1, dt: 0.2 }),
      createStatsFrame({ frame_number: 12, time: 1.2, dt: 0.3 }),
    ],
  });

  for (const frame of timeline.frames) {
    Object.keys(frame.team_zero.possession).forEach((key) => {
      delete (frame.team_zero.possession as Record<string, unknown>)[key];
    });
    Object.keys(frame.team_one.possession).forEach((key) => {
      delete (frame.team_one.possession as Record<string, unknown>)[key];
    });
  }

  const derived = applyPossessionEventDerivedStats(timeline);

  assert.equal(derived.frames[0]!.team_zero.possession.tracked_time, 0);
  assertClose(derived.frames[3]!.team_zero.possession.tracked_time, 0.6);
  assertClose(derived.frames[3]!.team_zero.possession.possession_time, 0.1);
  assertClose(derived.frames[3]!.team_zero.possession.neutral_time, 0.2);
  assertClose(derived.frames[3]!.team_zero.possession.opponent_possession_time, 0.3);
  assertClose(derived.frames[3]!.team_one.possession.possession_time, 0.3);
  assertClose(derived.frames[3]!.team_one.possession.opponent_possession_time, 0.1);

  const blueDefensive = derived.frames[3]!.team_zero.possession.labeled_time?.entries.find(
    (entry) =>
      entry.labels.some((label) => label.key === "possession_state" && label.value === "own") &&
      entry.labels.some(
        (label) => label.key === "field_third" && label.value === "defensive_third",
      ),
  );
  assertClose(blueDefensive?.value, 0.1);

  const blueDefensiveHalf = derived.frames[3]!.team_zero.possession.labeled_time?.entries.find(
    (entry) =>
      entry.labels.some((label) => label.key === "possession_state" && label.value === "own") &&
      entry.labels.some((label) => label.key === "field_half" && label.value === "defensive_half"),
  );
  assertClose(blueDefensiveHalf?.value, 0.1);

  const orangeDefensive = derived.frames[3]!.team_one.possession.labeled_time?.entries.find(
    (entry) =>
      entry.labels.some((label) => label.key === "possession_state" && label.value === "own") &&
      entry.labels.some(
        (label) => label.key === "field_third" && label.value === "defensive_third",
      ),
  );
  assertClose(orangeDefensive?.value, 0.3);

  const orangeDefensiveHalf = derived.frames[3]!.team_one.possession.labeled_time?.entries.find(
    (entry) =>
      entry.labels.some((label) => label.key === "possession_state" && label.value === "own") &&
      entry.labels.some((label) => label.key === "field_half" && label.value === "defensive_half"),
  );
  assertClose(orangeDefensiveHalf?.value, 0.3);
});

test("possession event derivation attributes shared end_frame boundaries to the ending segment and skips non-live frames", () => {
  const timeline = createStatsTimeline({
    events: {
      possession: [
        {
          time: 1,
          frame: 10,
          end_time: 1.2,
          end_frame: 11,
          active: true,
          duration: 0.2,
          possession_state: "team_zero",
        },
        {
          time: 1.2,
          frame: 11,
          end_time: 1.5,
          end_frame: 13,
          active: true,
          duration: 0.3,
          possession_state: "team_one",
        },
      ],
    },
    frames: [
      createStatsFrame({ frame_number: 10, time: 1, dt: 0.1, is_live_play: true }),
      createStatsFrame({ frame_number: 11, time: 1.1, dt: 0.2, is_live_play: true }),
      createStatsFrame({ frame_number: 12, time: 1.2, dt: 0.3, is_live_play: true }),
      createStatsFrame({ frame_number: 13, time: 1.3, dt: 0.4, is_live_play: false }),
    ],
  });

  const derived = applyPossessionEventDerivedStats(timeline);

  // Frame 11 is the shared boundary (seg0.end_frame === seg1.frame) and stays on team_zero.
  assertClose(derived.frames[1]!.team_zero.possession.possession_time, 0.3);
  assertClose(derived.frames[1]!.team_zero.possession.opponent_possession_time, 0);
  // Frame 12 belongs to team_one; frame 13 is non-live and is skipped.
  assertClose(derived.frames[3]!.team_zero.possession.possession_time, 0.3);
  assertClose(derived.frames[3]!.team_zero.possession.opponent_possession_time, 0.3);
  assertClose(derived.frames[3]!.team_zero.possession.tracked_time, 0.6);
});
