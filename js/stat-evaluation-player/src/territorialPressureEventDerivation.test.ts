import test from "node:test";
import assert from "node:assert/strict";

import { applyTerritorialPressureEventDerivedStats } from "./territorialPressureEventDerivation.ts";
import { createStatsFrame, createStatsTimeline } from "./testStatsTimeline.ts";

function assertClose(actual: number | undefined, expected: number): void {
  assert.ok(actual != null && Math.abs(actual - expected) < 1e-5, `${actual} != ${expected}`);
}

test("territorial pressure derivation tracks live play time and projects in-flight sessions", () => {
  const timeline = createStatsTimeline({
    events: {
      ball_half: [
        {
          time: 1,
          frame: 10,
          end_time: 5,
          end_frame: 14,
          active: true,
          duration: 4,
          field_half: "team_one_side",
        },
      ],
      ball_third: [
        {
          time: 1,
          frame: 10,
          end_time: 5,
          end_frame: 14,
          active: true,
          duration: 4,
          field_third: "team_one_third",
        },
      ],
      territorial_pressure: [
        {
          start_time: 1,
          start_frame: 10,
          end_time: 5,
          end_frame: 14,
          team_is_team_0: true,
          duration: 4,
          offensive_half_time: 4,
          offensive_third_time: 4,
          end_reason: "relieved",
        },
      ],
    },
    frames: [
      createStatsFrame({ frame_number: 9, time: 0.5, dt: 0.5, is_live_play: false }),
      createStatsFrame({ frame_number: 10, time: 1, dt: 1, is_live_play: true }),
      createStatsFrame({ frame_number: 11, time: 2, dt: 1, is_live_play: true }),
      createStatsFrame({ frame_number: 12, time: 3, dt: 1, is_live_play: true }),
      createStatsFrame({ frame_number: 13, time: 4, dt: 1, is_live_play: true }),
      createStatsFrame({ frame_number: 14, time: 5, dt: 0, is_live_play: true }),
    ],
  });

  const derived = applyTerritorialPressureEventDerivedStats(timeline);

  // Non-live frame does not add tracked_time.
  assert.equal(derived.frames[0]!.team_zero.territorial_pressure.tracked_time, 0);
  assert.equal(derived.frames[0]!.team_one.territorial_pressure.tracked_time, 0);

  // Live frames accumulate tracked_time on both teams.
  assertClose(derived.frames[1]!.team_zero.territorial_pressure.tracked_time, 1);
  assertClose(derived.frames[1]!.team_one.territorial_pressure.tracked_time, 1);

  // By frame 12 (3s elapsed in offensive third, above min_establish_third_seconds),
  // the in-flight session is projected onto team_zero before end_frame (14).
  assert.equal(derived.frames[3]!.team_zero.territorial_pressure.session_count, 1);
  assertClose(derived.frames[3]!.team_zero.territorial_pressure.session_time, 3);
  assertClose(derived.frames[3]!.team_zero.territorial_pressure.offensive_half_time, 3);
  assertClose(derived.frames[3]!.team_zero.territorial_pressure.offensive_third_time, 3);
  assert.equal(derived.frames[3]!.team_one.territorial_pressure.session_count, 0);

  // At end_frame (14), the committed event is folded cleanly with exact totals.
  assert.equal(derived.frames[5]!.team_zero.territorial_pressure.session_count, 1);
  assertClose(derived.frames[5]!.team_zero.territorial_pressure.session_time, 4);
  assertClose(derived.frames[5]!.team_zero.territorial_pressure.longest_session_time, 4);
  assertClose(derived.frames[5]!.team_zero.territorial_pressure.offensive_half_time, 4);
  assertClose(derived.frames[5]!.team_zero.territorial_pressure.offensive_third_time, 4);
  assertClose(derived.frames[5]!.team_zero.territorial_pressure.tracked_time, 4);
});
