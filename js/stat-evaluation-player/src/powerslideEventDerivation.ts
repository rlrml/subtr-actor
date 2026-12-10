import type { PowerslideEvent } from "./generated/PowerslideEvent.ts";
import type { PowerslideStats } from "./generated/PowerslideStats.ts";
import type { StatsFrame, MaterializedStatsTimeline } from "./statsTimeline.ts";
import { statsEventPayloads } from "./statsTimeline.ts";
import { remoteIdKey } from "./derivationUtils.ts";

interface PowerslideState {
  active: boolean;
  isTeamZero: boolean;
}

function defaultPowerslideStats(): PowerslideStats {
  return {
    total_duration: 0,
    press_count: 0,
  };
}

function sortPowerslideEvents(events: readonly PowerslideEvent[]): PowerslideEvent[] {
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

function frameCountsTowardPowerslide(frame: StatsFrame): boolean {
  return (
    frame.gameplay_phase === "active_play" || frame.gameplay_phase === "kickoff_waiting_for_touch"
  );
}

const EMPTY_POWERSLIDE_STATS: PowerslideStats = defaultPowerslideStats();

export function applyPowerslideEventDerivedStats(
  timeline: MaterializedStatsTimeline,
): MaterializedStatsTimeline {
  const accumulator = createPowerslideEventDerivedStatsAccumulator(timeline);

  for (const frame of timeline.frames) {
    accumulator.applyFrame(frame);
  }

  return timeline;
}

export function createPowerslideEventDerivedStatsAccumulator(timeline: MaterializedStatsTimeline): {
  applyFrame(frame: StatsFrame): void;
} {
  const events = sortPowerslideEvents(statsEventPayloads(timeline, "powerslide"));

  let eventIndex = 0;
  const activeStates = new Map<string, PowerslideState>();
  const players = new Map<string, PowerslideStats>();
  const playerSnapshots = new Map<string, PowerslideStats>();
  const teamZero = defaultPowerslideStats();
  const teamOne = defaultPowerslideStats();
  let teamZeroSnapshot: PowerslideStats = EMPTY_POWERSLIDE_STATS;
  let teamOneSnapshot: PowerslideStats = EMPTY_POWERSLIDE_STATS;

  return {
    applyFrame(frame: StatsFrame): void {
      const countsTowardPowerslide = frameCountsTowardPowerslide(frame);
      let teamZeroDirty = false;
      let teamOneDirty = false;

      while (eventIndex < events.length && events[eventIndex]!.frame <= frame.frame_number) {
        const event = events[eventIndex] as PowerslideEvent;
        const playerKey = remoteIdKey(event.player);
        const previousActive = activeStates.get(playerKey)?.active ?? false;
        activeStates.set(playerKey, { active: event.active, isTeamZero: event.is_team_0 });

        if (countsTowardPowerslide && event.active && !previousActive) {
          let playerStats = players.get(playerKey);
          if (!playerStats) {
            playerStats = defaultPowerslideStats();
            players.set(playerKey, playerStats);
          }
          playerStats.press_count += 1;
          playerSnapshots.set(playerKey, {
            total_duration: playerStats.total_duration,
            press_count: playerStats.press_count,
          });
          if (event.is_team_0) {
            teamZero.press_count += 1;
            teamZeroDirty = true;
          } else {
            teamOne.press_count += 1;
            teamOneDirty = true;
          }
        }

        eventIndex += 1;
      }

      const framePlayers = frame.players;
      if (countsTowardPowerslide && activeStates.size > 0) {
        for (let index = 0; index < framePlayers.length; index += 1) {
          const player = framePlayers[index]!;
          const playerKey = remoteIdKey(player.player_id);
          const state = activeStates.get(playerKey);
          if (!state?.active) {
            continue;
          }
          let playerStats = players.get(playerKey);
          if (!playerStats) {
            playerStats = defaultPowerslideStats();
            players.set(playerKey, playerStats);
          }
          playerStats.total_duration += frame.dt;
          playerSnapshots.set(playerKey, {
            total_duration: playerStats.total_duration,
            press_count: playerStats.press_count,
          });
          if (player.is_team_0) {
            teamZero.total_duration += frame.dt;
            teamZeroDirty = true;
          } else {
            teamOne.total_duration += frame.dt;
            teamOneDirty = true;
          }
        }
      }

      if (teamZeroDirty) {
        teamZeroSnapshot = {
          total_duration: teamZero.total_duration,
          press_count: teamZero.press_count,
        };
      }
      if (teamOneDirty) {
        teamOneSnapshot = {
          total_duration: teamOne.total_duration,
          press_count: teamOne.press_count,
        };
      }

      frame.team_zero.powerslide = teamZeroSnapshot;
      frame.team_one.powerslide = teamOneSnapshot;
      if (playerSnapshots.size === 0) {
        for (let index = 0; index < framePlayers.length; index += 1) {
          framePlayers[index]!.powerslide = EMPTY_POWERSLIDE_STATS;
        }
        return;
      }
      for (let index = 0; index < framePlayers.length; index += 1) {
        const player = framePlayers[index]!;
        player.powerslide =
          playerSnapshots.get(remoteIdKey(player.player_id)) ?? EMPTY_POWERSLIDE_STATS;
      }
    },
  };
}
