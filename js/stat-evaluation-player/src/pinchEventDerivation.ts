import type { PinchEvent } from "./generated/PinchEvent.ts";
import type { PinchPlayerStats } from "./generated/PinchPlayerStats.ts";
import type { PinchSurface } from "./generated/PinchSurface.ts";
import type { PinchTeamStats } from "./generated/PinchTeamStats.ts";
import type { StatsFrame, MaterializedStatsTimeline } from "./statsTimeline.ts";
import { statsEventPayloads } from "./statsTimeline.ts";
import { addF32, remoteIdKey, subF32 } from "./derivationUtils.ts";

type SurfaceCounts = Pick<
  PinchTeamStats,
  "floor_count" | "wall_count" | "ceiling_count" | "teammate_count"
>;

const SURFACE_COUNT_FIELD: Record<PinchSurface, keyof SurfaceCounts> = {
  floor: "floor_count",
  wall: "wall_count",
  ceiling: "ceiling_count",
  teammate: "teammate_count",
};

function defaultPinchTeamStats(): PinchTeamStats {
  return {
    count: 0,
    floor_count: 0,
    wall_count: 0,
    ceiling_count: 0,
    teammate_count: 0,
    total_ball_speed: 0,
    fastest_ball_speed: 0,
  };
}

function defaultPinchPlayerStats(): PinchPlayerStats {
  return {
    ...defaultPinchTeamStats(),
    is_last_pinch: false,
    last_pinch_time: null,
    last_pinch_frame: null,
    time_since_last_pinch: null,
    frames_since_last_pinch: null,
  };
}

const EMPTY_PINCH_TEAM_STATS: PinchTeamStats = defaultPinchTeamStats();
const EMPTY_PINCH_PLAYER_STATS: PinchPlayerStats = defaultPinchPlayerStats();

function recordPinch(stats: PinchTeamStats, event: PinchEvent): void {
  stats.count += 1;
  stats[SURFACE_COUNT_FIELD[event.surface]] += 1;
  stats.total_ball_speed = addF32(stats.total_ball_speed, event.ball_speed);
  stats.fastest_ball_speed = Math.max(stats.fastest_ball_speed, event.ball_speed);
}

function sortPinchEvents(events: readonly PinchEvent[]): PinchEvent[] {
  return events
    .map((event, index) => ({ event, index }))
    .sort((left, right) => {
      if (left.event.sample_frame !== right.event.sample_frame) {
        return left.event.sample_frame - right.event.sample_frame;
      }
      if (left.event.sample_time !== right.event.sample_time) {
        return left.event.sample_time - right.event.sample_time;
      }
      if (left.event.time !== right.event.time) {
        return left.event.time - right.event.time;
      }
      return left.index - right.index;
    })
    .map(({ event }) => event);
}

export function applyPinchEventDerivedStats(
  timeline: MaterializedStatsTimeline,
): MaterializedStatsTimeline {
  const accumulator = createPinchEventDerivedStatsAccumulator(timeline);
  for (const frame of timeline.frames) {
    accumulator.applyFrame(frame);
  }
  return timeline;
}

export function createPinchEventDerivedStatsAccumulator(timeline: MaterializedStatsTimeline): {
  applyFrame(frame: StatsFrame): void;
} {
  const events = sortPinchEvents(statsEventPayloads(timeline, "pinch"));

  let eventIndex = 0;
  let lastPinchPlayer: string | null = null;
  const players = new Map<string, PinchPlayerStats>();
  const teamZero = defaultPinchTeamStats();
  const teamOne = defaultPinchTeamStats();
  let teamZeroSnapshot: PinchTeamStats = EMPTY_PINCH_TEAM_STATS;
  let teamOneSnapshot: PinchTeamStats = EMPTY_PINCH_TEAM_STATS;

  return {
    applyFrame(frame: StatsFrame): void {
      for (const stats of players.values()) {
        stats.is_last_pinch = false;
        stats.time_since_last_pinch =
          stats.last_pinch_time == null
            ? null
            : Math.max(0, subF32(frame.time, stats.last_pinch_time));
        stats.frames_since_last_pinch =
          stats.last_pinch_frame == null
            ? null
            : Math.max(0, frame.frame_number - stats.last_pinch_frame);
      }

      if (!frame.is_live_play) {
        lastPinchPlayer = null;
      } else {
        while (
          eventIndex < events.length &&
          events[eventIndex]!.sample_frame <= frame.frame_number
        ) {
          const event = events[eventIndex]!;
          const credited = event.teammate == null ? [event.player] : [event.player, event.teammate];
          for (const playerId of credited) {
            const playerKey = remoteIdKey(playerId);
            const stats = players.get(playerKey) ?? defaultPinchPlayerStats();
            players.set(playerKey, stats);
            recordPinch(stats, event);
            stats.last_pinch_time = event.time;
            stats.last_pinch_frame = event.frame;
            stats.time_since_last_pinch = Math.max(0, subF32(frame.time, event.time));
            stats.frames_since_last_pinch = Math.max(0, frame.frame_number - event.frame);
          }
          if (event.is_team_0) {
            recordPinch(teamZero, event);
            teamZeroSnapshot = { ...teamZero };
          } else {
            recordPinch(teamOne, event);
            teamOneSnapshot = { ...teamOne };
          }
          lastPinchPlayer = remoteIdKey(event.player);
          eventIndex += 1;
        }
        const lastStats = lastPinchPlayer == null ? undefined : players.get(lastPinchPlayer);
        if (lastStats) {
          lastStats.is_last_pinch = true;
        }
      }

      frame.team_zero.pinch = teamZeroSnapshot;
      frame.team_one.pinch = teamOneSnapshot;
      for (const player of frame.players) {
        const stats = players.get(remoteIdKey(player.player_id));
        player.pinch = stats ? { ...stats } : EMPTY_PINCH_PLAYER_STATS;
      }
    },
  };
}
