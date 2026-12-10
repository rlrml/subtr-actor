import type { DodgeResetEvent } from "./generated/DodgeResetEvent.ts";
import type { DodgeResetStats } from "./generated/DodgeResetStats.ts";
import type { StatsFrame, MaterializedStatsTimeline } from "./statsTimeline.ts";
import { statsEventPayloads } from "./statsTimeline.ts";
import { remoteIdKey } from "./derivationUtils.ts";

function defaultDodgeResetStats(): DodgeResetStats {
  return {
    count: 0,
    on_ball_count: 0,
    flip_reset_used_count: 0,
    flip_reset_unused_count: 0,
    flip_reset_total_time_to_use: 0,
    flip_reset_min_time_to_use: null,
  };
}

function sortDodgeResetEvents(events: readonly DodgeResetEvent[]): DodgeResetEvent[] {
  return events
    .map((event, index) => ({ event, index }))
    .sort((left, right) => {
      if (left.event.frame !== right.event.frame) {
        return left.event.frame - right.event.frame;
      }
      if (left.event.time !== right.event.time) {
        return left.event.time - right.event.time;
      }
      return left.index - right.index;
    })
    .map(({ event }) => event);
}

function applyDodgeResetEvent(stats: DodgeResetStats, event: DodgeResetEvent): void {
  stats.count += 1;
  if (event.on_ball) {
    stats.on_ball_count += 1;
  }
}

const EMPTY_DODGE_RESET_STATS: DodgeResetStats = defaultDodgeResetStats();

export function applyDodgeResetEventDerivedStats(
  timeline: MaterializedStatsTimeline,
): MaterializedStatsTimeline {
  const accumulator = createDodgeResetEventDerivedStatsAccumulator(timeline);

  for (const frame of timeline.frames) {
    accumulator.applyFrame(frame);
  }

  return timeline;
}

export function createDodgeResetEventDerivedStatsAccumulator(timeline: MaterializedStatsTimeline): {
  applyFrame(frame: StatsFrame): void;
} {
  const events = sortDodgeResetEvents(statsEventPayloads(timeline, "dodge_reset"));

  let eventIndex = 0;
  const players = new Map<string, DodgeResetStats>();
  const playerSnapshots = new Map<string, DodgeResetStats>();

  return {
    applyFrame(frame: StatsFrame): void {
      while (eventIndex < events.length && events[eventIndex]!.frame <= frame.frame_number) {
        const event = events[eventIndex] as DodgeResetEvent;
        const playerKey = remoteIdKey(event.player);
        let stats = players.get(playerKey);
        if (!stats) {
          stats = defaultDodgeResetStats();
          players.set(playerKey, stats);
        }
        applyDodgeResetEvent(stats, event);
        playerSnapshots.set(playerKey, { ...stats });
        eventIndex += 1;
      }

      const framePlayers = frame.players;
      if (playerSnapshots.size === 0) {
        for (let index = 0; index < framePlayers.length; index += 1) {
          framePlayers[index]!.dodge_reset = EMPTY_DODGE_RESET_STATS;
        }
        return;
      }
      for (let index = 0; index < framePlayers.length; index += 1) {
        const player = framePlayers[index]!;
        player.dodge_reset =
          playerSnapshots.get(remoteIdKey(player.player_id)) ?? EMPTY_DODGE_RESET_STATS;
      }
    },
  };
}
