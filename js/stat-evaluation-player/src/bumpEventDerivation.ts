import type { BumpEvent } from "./generated/BumpEvent.ts";
import type { BumpPlayerStats } from "./generated/BumpPlayerStats.ts";
import type { BumpTeamStats } from "./generated/BumpTeamStats.ts";
import type { StatsFrame, MaterializedStatsTimeline } from "./statsTimeline.ts";
import { statsEventPayloads } from "./statsTimeline.ts";
import { remoteIdKey } from "./derivationUtils.ts";

function defaultBumpPlayerStats(): BumpPlayerStats {
  return {
    bumps_inflicted: 0,
    bumps_taken: 0,
    team_bumps_inflicted: 0,
    team_bumps_taken: 0,
    last_bump_time: null,
    last_bump_frame: null,
    last_bump_strength: null,
    max_bump_strength: 0,
    cumulative_bump_strength: 0,
  };
}

function defaultBumpTeamStats(): BumpTeamStats {
  return {
    bumps_inflicted: 0,
    team_bumps_inflicted: 0,
  };
}

function bumpResolvedFrame(event: BumpEvent): number {
  return event.resolved_frame ?? event.frame;
}

function bumpResolvedTime(event: BumpEvent): number {
  return event.resolved_time ?? event.time;
}

function sortBumpEvents(events: readonly BumpEvent[]): BumpEvent[] {
  return events
    .map((event, index) => ({ event, index }))
    .sort((left, right) => {
      const leftFrame = bumpResolvedFrame(left.event);
      const rightFrame = bumpResolvedFrame(right.event);
      if (leftFrame !== rightFrame) {
        return leftFrame - rightFrame;
      }
      const leftTime = bumpResolvedTime(left.event);
      const rightTime = bumpResolvedTime(right.event);
      if (leftTime !== rightTime) {
        return leftTime - rightTime;
      }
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

function recordBumpInflicted(stats: BumpPlayerStats, event: BumpEvent): void {
  stats.bumps_inflicted += 1;
  if (event.is_team_bump) {
    stats.team_bumps_inflicted += 1;
  }
  stats.last_bump_time = event.time;
  stats.last_bump_frame = event.frame;
  stats.last_bump_strength = event.strength;
  stats.max_bump_strength = Math.max(stats.max_bump_strength, event.strength);
  stats.cumulative_bump_strength += event.strength;
}

function recordBumpTaken(stats: BumpPlayerStats, event: BumpEvent): void {
  stats.bumps_taken += 1;
  if (event.is_team_bump) {
    stats.team_bumps_taken += 1;
  }
}

function recordBumpTeamStats(stats: BumpTeamStats, event: BumpEvent): void {
  stats.bumps_inflicted += 1;
  if (event.is_team_bump) {
    stats.team_bumps_inflicted += 1;
  }
}

const EMPTY_BUMP_PLAYER_STATS: BumpPlayerStats = defaultBumpPlayerStats();
const EMPTY_BUMP_TEAM_STATS: BumpTeamStats = defaultBumpTeamStats();

export function applyBumpEventDerivedStats(
  timeline: MaterializedStatsTimeline,
): MaterializedStatsTimeline {
  const accumulator = createBumpEventDerivedStatsAccumulator(timeline);

  for (const frame of timeline.frames) {
    accumulator.applyFrame(frame);
  }

  return timeline;
}

export function createBumpEventDerivedStatsAccumulator(timeline: MaterializedStatsTimeline): {
  applyFrame(frame: StatsFrame): void;
} {
  const events = sortBumpEvents(statsEventPayloads(timeline, "bump"));

  let eventIndex = 0;
  const players = new Map<string, BumpPlayerStats>();
  const playerSnapshots = new Map<string, BumpPlayerStats>();
  const teamZero = defaultBumpTeamStats();
  const teamOne = defaultBumpTeamStats();
  let teamZeroSnapshot: BumpTeamStats = EMPTY_BUMP_TEAM_STATS;
  let teamOneSnapshot: BumpTeamStats = EMPTY_BUMP_TEAM_STATS;

  return {
    applyFrame(frame: StatsFrame): void {
      while (
        eventIndex < events.length &&
        bumpResolvedFrame(events[eventIndex]!) <= frame.frame_number
      ) {
        const event = events[eventIndex] as BumpEvent;
        const initiatorKey = remoteIdKey(event.initiator);
        let initiatorStats = players.get(initiatorKey);
        if (!initiatorStats) {
          initiatorStats = defaultBumpPlayerStats();
          players.set(initiatorKey, initiatorStats);
        }
        recordBumpInflicted(initiatorStats, event);
        playerSnapshots.set(initiatorKey, { ...initiatorStats });

        const victimKey = remoteIdKey(event.victim);
        let victimStats = players.get(victimKey);
        if (!victimStats) {
          victimStats = defaultBumpPlayerStats();
          players.set(victimKey, victimStats);
        }
        recordBumpTaken(victimStats, event);
        playerSnapshots.set(victimKey, { ...victimStats });

        if (event.initiator_is_team_0) {
          recordBumpTeamStats(teamZero, event);
          teamZeroSnapshot = { ...teamZero };
        } else {
          recordBumpTeamStats(teamOne, event);
          teamOneSnapshot = { ...teamOne };
        }
        eventIndex += 1;
      }

      frame.team_zero.bump = teamZeroSnapshot;
      frame.team_one.bump = teamOneSnapshot;
      const framePlayers = frame.players;
      if (playerSnapshots.size === 0) {
        for (let index = 0; index < framePlayers.length; index += 1) {
          framePlayers[index]!.bump = EMPTY_BUMP_PLAYER_STATS;
        }
        return;
      }
      for (let index = 0; index < framePlayers.length; index += 1) {
        const player = framePlayers[index]!;
        player.bump = playerSnapshots.get(remoteIdKey(player.player_id)) ?? EMPTY_BUMP_PLAYER_STATS;
      }
    },
  };
}
