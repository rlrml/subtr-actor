import type { ControlledPlayEvent } from "./generated/ControlledPlayEvent.ts";
import type { ControlledPlayStats } from "./generated/ControlledPlayStats.ts";
import type { StatsFrame, MaterializedStatsTimeline } from "./statsTimeline.ts";
import { statsEventPayloads } from "./statsTimeline.ts";
import { remoteIdKey } from "./derivationUtils.ts";

function f32(value: number): number {
  return Math.fround(value);
}

function addF32(left: number, right: number): number {
  return f32(f32(left) + f32(right));
}

function defaultControlledPlayStats(): ControlledPlayStats {
  return {
    count: 0,
    total_time: 0,
    longest_time: 0,
    touch_count: 0,
    total_advance_distance: 0,
  };
}

function sortControlledPlayEvents(events: readonly ControlledPlayEvent[]): ControlledPlayEvent[] {
  return events
    .map((event, index) => ({ event, index }))
    .sort((left, right) => {
      if (left.event.end_frame !== right.event.end_frame) {
        return left.event.end_frame - right.event.end_frame;
      }
      if (left.event.end_time !== right.event.end_time) {
        return left.event.end_time - right.event.end_time;
      }
      return left.index - right.index;
    })
    .map(({ event }) => event);
}

function applyControlledPlayEvent(stats: ControlledPlayStats, event: ControlledPlayEvent): void {
  stats.count += 1;
  stats.total_time = addF32(stats.total_time, event.duration);
  stats.longest_time = Math.max(stats.longest_time, event.duration);
  stats.touch_count += event.touch_count;
  stats.total_advance_distance = addF32(stats.total_advance_distance, event.total_advance_distance);
}

const EMPTY_CONTROLLED_PLAY_STATS: ControlledPlayStats = defaultControlledPlayStats();

export function applyControlledPlayEventDerivedStats(
  timeline: MaterializedStatsTimeline,
): MaterializedStatsTimeline {
  const accumulator = createControlledPlayEventDerivedStatsAccumulator(timeline);

  for (const frame of timeline.frames) {
    accumulator.applyFrame(frame);
  }

  return timeline;
}

export function createControlledPlayEventDerivedStatsAccumulator(
  timeline: MaterializedStatsTimeline,
): {
  applyFrame(frame: StatsFrame): void;
} {
  const events = sortControlledPlayEvents(statsEventPayloads(timeline, "controlled_play"));

  let eventIndex = 0;
  const players = new Map<string, ControlledPlayStats>();
  const playerSnapshots = new Map<string, ControlledPlayStats>();
  const teamZero = defaultControlledPlayStats();
  const teamOne = defaultControlledPlayStats();
  let teamZeroSnapshot: ControlledPlayStats = EMPTY_CONTROLLED_PLAY_STATS;
  let teamOneSnapshot: ControlledPlayStats = EMPTY_CONTROLLED_PLAY_STATS;

  return {
    applyFrame(frame: StatsFrame): void {
      while (eventIndex < events.length && events[eventIndex]!.end_frame < frame.frame_number) {
        const event = events[eventIndex] as ControlledPlayEvent;
        const playerKey = remoteIdKey(event.player_id);
        let playerStats = players.get(playerKey);
        if (!playerStats) {
          playerStats = defaultControlledPlayStats();
          players.set(playerKey, playerStats);
        }
        applyControlledPlayEvent(playerStats, event);
        playerSnapshots.set(playerKey, { ...playerStats });
        if (event.is_team_0) {
          applyControlledPlayEvent(teamZero, event);
          teamZeroSnapshot = { ...teamZero };
        } else {
          applyControlledPlayEvent(teamOne, event);
          teamOneSnapshot = { ...teamOne };
        }
        eventIndex += 1;
      }

      frame.team_zero.controlled_play = teamZeroSnapshot;
      frame.team_one.controlled_play = teamOneSnapshot;
      const framePlayers = frame.players;
      if (playerSnapshots.size === 0) {
        for (let index = 0; index < framePlayers.length; index += 1) {
          framePlayers[index]!.controlled_play = EMPTY_CONTROLLED_PLAY_STATS;
        }
        return;
      }
      for (let index = 0; index < framePlayers.length; index += 1) {
        const player = framePlayers[index]!;
        player.controlled_play =
          playerSnapshots.get(remoteIdKey(player.player_id)) ?? EMPTY_CONTROLLED_PLAY_STATS;
      }
    },
  };
}
