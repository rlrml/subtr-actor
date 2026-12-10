import type { DoubleTapEvent } from "./generated/DoubleTapEvent.ts";
import type { DoubleTapPlayerStats } from "./generated/DoubleTapPlayerStats.ts";
import type { DoubleTapTeamStats } from "./generated/DoubleTapTeamStats.ts";
import type { StatsFrame, MaterializedStatsTimeline } from "./statsTimeline.ts";
import { statsEventPayloads } from "./statsTimeline.ts";
import { remoteIdKey } from "./derivationUtils.ts";

function defaultDoubleTapPlayerStats(): DoubleTapPlayerStats {
  return {
    count: 0,
    is_last_double_tap: false,
    last_double_tap_time: null,
    last_double_tap_frame: null,
    time_since_last_double_tap: null,
    frames_since_last_double_tap: null,
  };
}

function sortDoubleTapEvents(events: readonly DoubleTapEvent[]): DoubleTapEvent[] {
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

function advanceDoubleTapFrame(
  stats: DoubleTapPlayerStats,
  frameNumber: number,
  frameTime: number,
  isLastDoubleTapPlayer: boolean,
): void {
  stats.is_last_double_tap = isLastDoubleTapPlayer;
  stats.time_since_last_double_tap =
    stats.last_double_tap_time == null ? null : Math.max(0, frameTime - stats.last_double_tap_time);
  stats.frames_since_last_double_tap =
    stats.last_double_tap_frame == null
      ? null
      : Math.max(0, frameNumber - stats.last_double_tap_frame);
}

function applyDoubleTapEvent(
  stats: DoubleTapPlayerStats,
  event: DoubleTapEvent,
  frameNumber: number,
  frameTime: number,
): void {
  stats.count += 1;
  stats.last_double_tap_time = event.time;
  stats.last_double_tap_frame = event.frame;
  stats.time_since_last_double_tap = Math.max(0, frameTime - event.time);
  stats.frames_since_last_double_tap = Math.max(0, frameNumber - event.frame);
}

const EMPTY_DOUBLE_TAP_PLAYER_STATS: DoubleTapPlayerStats = defaultDoubleTapPlayerStats();
const EMPTY_DOUBLE_TAP_TEAM_STATS: DoubleTapTeamStats = { count: 0 };

export function applyDoubleTapEventDerivedStats(
  timeline: MaterializedStatsTimeline,
): MaterializedStatsTimeline {
  const accumulator = createDoubleTapEventDerivedStatsAccumulator(timeline);

  for (const frame of timeline.frames) {
    accumulator.applyFrame(frame);
  }

  return timeline;
}

export function createDoubleTapEventDerivedStatsAccumulator(timeline: MaterializedStatsTimeline): {
  applyFrame(frame: StatsFrame): void;
} {
  const events = sortDoubleTapEvents(statsEventPayloads(timeline, "double_tap"));

  let eventIndex = 0;
  let teamZeroCount = 0;
  let teamOneCount = 0;
  let teamZeroSnapshot: DoubleTapTeamStats = EMPTY_DOUBLE_TAP_TEAM_STATS;
  let teamOneSnapshot: DoubleTapTeamStats = EMPTY_DOUBLE_TAP_TEAM_STATS;
  let lastDoubleTapPlayer: string | null = null;
  const players = new Map<string, DoubleTapPlayerStats>();

  return {
    applyFrame(frame: StatsFrame): void {
      if (players.size > 0) {
        for (const [playerKey, stats] of players) {
          advanceDoubleTapFrame(
            stats,
            frame.frame_number,
            frame.time,
            playerKey === lastDoubleTapPlayer,
          );
        }
      }

      let processedEvent = false;
      while (eventIndex < events.length && events[eventIndex]!.frame <= frame.frame_number) {
        const event = events[eventIndex] as DoubleTapEvent;
        const playerKey = remoteIdKey(event.player);
        let stats = players.get(playerKey);
        if (!stats) {
          stats = defaultDoubleTapPlayerStats();
          players.set(playerKey, stats);
        }
        applyDoubleTapEvent(stats, event, frame.frame_number, frame.time);
        if (event.is_team_0) {
          teamZeroCount += 1;
          teamZeroSnapshot = { count: teamZeroCount };
        } else {
          teamOneCount += 1;
          teamOneSnapshot = { count: teamOneCount };
        }
        lastDoubleTapPlayer = playerKey;
        processedEvent = true;
        eventIndex += 1;
      }

      if (processedEvent) {
        for (const stats of players.values()) {
          stats.is_last_double_tap = false;
        }
      }
      if (lastDoubleTapPlayer != null) {
        const stats = players.get(lastDoubleTapPlayer);
        if (stats) {
          stats.is_last_double_tap = true;
        }
      }

      frame.team_zero.double_tap = teamZeroSnapshot;
      frame.team_one.double_tap = teamOneSnapshot;
      const framePlayers = frame.players;
      if (players.size === 0) {
        for (let index = 0; index < framePlayers.length; index += 1) {
          framePlayers[index]!.double_tap = EMPTY_DOUBLE_TAP_PLAYER_STATS;
        }
        return;
      }
      for (let index = 0; index < framePlayers.length; index += 1) {
        const player = framePlayers[index]!;
        const stats = players.get(remoteIdKey(player.player_id));
        player.double_tap = stats ? { ...stats } : EMPTY_DOUBLE_TAP_PLAYER_STATS;
      }
    },
  };
}
