import type { DemolitionEvent } from "./generated/DemolitionEvent.ts";
import type { DemoPlayerStats } from "./generated/DemoPlayerStats.ts";
import type { DemoTeamStats } from "./generated/DemoTeamStats.ts";
import type { StatsFrame, MaterializedStatsTimeline } from "./statsTimeline.ts";
import { statsEventPayloads } from "./statsTimeline.ts";
import { remoteIdKey } from "./derivationUtils.ts";

function defaultDemoPlayerStats(): DemoPlayerStats {
  return {
    demos_inflicted: 0,
    demos_taken: 0,
  };
}

function defaultDemoTeamStats(): DemoTeamStats {
  return {
    demos_inflicted: 0,
  };
}

function sortDemolitionEvents(events: readonly DemolitionEvent[]): DemolitionEvent[] {
  return events
    .map((event, index) => ({ event, index }))
    .sort((left, right) => {
      if (left.event.time !== right.event.time) {
        return left.event.time - right.event.time;
      }
      return left.index - right.index;
    })
    .map(({ event }) => event);
}

const EMPTY_DEMO_PLAYER_STATS: DemoPlayerStats = defaultDemoPlayerStats();
const EMPTY_DEMO_TEAM_STATS: DemoTeamStats = defaultDemoTeamStats();

export function applyDemoEventDerivedStats(
  timeline: MaterializedStatsTimeline,
): MaterializedStatsTimeline {
  const accumulator = createDemoEventDerivedStatsAccumulator(timeline);

  for (const frame of timeline.frames) {
    accumulator.applyFrame(frame);
  }

  return timeline;
}

export function createDemoEventDerivedStatsAccumulator(timeline: MaterializedStatsTimeline): {
  applyFrame(frame: StatsFrame): void;
} {
  const events = sortDemolitionEvents(statsEventPayloads(timeline, "demolition"));

  let eventIndex = 0;
  const players = new Map<string, DemoPlayerStats>();
  const playerSnapshots = new Map<string, DemoPlayerStats>();
  const teamZero = defaultDemoTeamStats();
  const teamOne = defaultDemoTeamStats();
  let teamZeroSnapshot: DemoTeamStats = EMPTY_DEMO_TEAM_STATS;
  let teamOneSnapshot: DemoTeamStats = EMPTY_DEMO_TEAM_STATS;

  function playerStats(playerKey: string): DemoPlayerStats {
    let stats = players.get(playerKey);
    if (!stats) {
      stats = defaultDemoPlayerStats();
      players.set(playerKey, stats);
    }
    return stats;
  }

  return {
    applyFrame(frame: StatsFrame): void {
      while (eventIndex < events.length && events[eventIndex]!.time <= frame.time) {
        const event = events[eventIndex] as DemolitionEvent;

        const attackerKey = remoteIdKey(event.attacker);
        const attackerStats = playerStats(attackerKey);
        attackerStats.demos_inflicted += 1;
        playerSnapshots.set(attackerKey, { ...attackerStats });
        if (event.attacker_is_team_0 === true) {
          teamZero.demos_inflicted += 1;
          teamZeroSnapshot = { ...teamZero };
        } else if (event.attacker_is_team_0 === false) {
          teamOne.demos_inflicted += 1;
          teamOneSnapshot = { ...teamOne };
        }

        const victimKey = remoteIdKey(event.victim);
        const victimStats = playerStats(victimKey);
        victimStats.demos_taken += 1;
        playerSnapshots.set(victimKey, { ...victimStats });

        eventIndex += 1;
      }

      frame.team_zero.demo = teamZeroSnapshot;
      frame.team_one.demo = teamOneSnapshot;
      const framePlayers = frame.players;
      if (playerSnapshots.size === 0) {
        for (let index = 0; index < framePlayers.length; index += 1) {
          framePlayers[index]!.demo = EMPTY_DEMO_PLAYER_STATS;
        }
        return;
      }
      for (let index = 0; index < framePlayers.length; index += 1) {
        const player = framePlayers[index]!;
        player.demo = playerSnapshots.get(remoteIdKey(player.player_id)) ?? EMPTY_DEMO_PLAYER_STATS;
      }
    },
  };
}
