import test from "node:test";
import assert from "node:assert/strict";

import { applyPinchEventDerivedStats } from "./pinchEventDerivation.ts";
import { createStatsFrame, createStatsTimeline } from "./testStatsTimeline.ts";

const blue = { Steam: "blue-pinch" } as Record<string, unknown>;
const blueMate = { Steam: "blue-pinch-mate" } as Record<string, unknown>;
const orange = { Steam: "orange-pinch" } as Record<string, unknown>;

function pinch(
  frame: number,
  player: Record<string, unknown>,
  isTeam0: boolean,
  surface: "floor" | "wall" | "ceiling" | "teammate",
  ballSpeed: number,
  teammate: Record<string, unknown> | null = null,
) {
  return {
    time: frame / 10,
    frame,
    sample_time: (frame + 2) / 10,
    sample_frame: frame + 2,
    player,
    is_team_0: isTeam0,
    surface,
    teammate,
    ball_position: [0, 0, 100] as [number, number, number],
    incoming_ball_speed: 1500,
    ball_speed: ballSpeed,
  };
}

test("pinch derivation counts surfaces, credits both teammates, and skips dead-ball frames", () => {
  const players = [
    { player_id: blue, is_team_0: true },
    { player_id: blueMate, is_team_0: true },
    { player_id: orange, is_team_0: false },
  ];
  const timeline = createStatsTimeline({
    events: {
      pinch: [
        pinch(10, blue, true, "floor", 4500),
        pinch(20, blue, true, "teammate", 5200, blueMate),
        pinch(30, orange, false, "wall", 4100),
      ],
    },
    frames: [
      createStatsFrame({ frame_number: 12, time: 1.2, is_live_play: true, players }),
      createStatsFrame({ frame_number: 22, time: 2.2, is_live_play: true, players }),
      createStatsFrame({ frame_number: 32, time: 3.2, is_live_play: false, players }),
      createStatsFrame({ frame_number: 40, time: 4.0, is_live_play: true, players }),
    ],
  });

  applyPinchEventDerivedStats(timeline);

  const [, afterTeamPinch, deadBall, resumed] = timeline.frames;
  const [bluePlayer, mate, orangePlayer] = afterTeamPinch!.players;
  assert.equal(bluePlayer!.pinch.count, 2);
  assert.equal(bluePlayer!.pinch.floor_count, 1);
  assert.equal(bluePlayer!.pinch.teammate_count, 1);
  assert.equal(bluePlayer!.pinch.fastest_ball_speed, 5200);
  assert.equal(bluePlayer!.pinch.is_last_pinch, true);
  assert.equal(mate!.pinch.count, 1);
  assert.equal(mate!.pinch.teammate_count, 1);
  assert.equal(mate!.pinch.is_last_pinch, false);
  assert.equal(orangePlayer!.pinch.count, 0);
  assert.equal(afterTeamPinch!.team_zero.pinch.count, 2);
  assert.equal(afterTeamPinch!.team_zero.pinch.total_ball_speed, 9700);

  assert.equal(deadBall!.team_one.pinch.count, 0);
  assert.equal(resumed!.team_one.pinch.count, 1);
  assert.equal(resumed!.team_one.pinch.wall_count, 1);
  assert.equal(resumed!.players[2]!.pinch.is_last_pinch, true);
});
