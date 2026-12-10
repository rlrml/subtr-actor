import type {
  Event,
  MaterializedStatsTimeline,
  PlayerStatsSnapshot,
  StatsFrame,
  TeamStatsSnapshot,
} from "./statsTimeline.ts";
import { statsEventEnvelopes } from "./statsTimeline.ts";
import { remoteIdKey as cachedRemoteIdKey } from "./derivationUtils.ts";
import { isVisibleMechanicKind } from "./timelinePresentation.ts";

export const STATS_EVENT_STREAM_COUNT_TYPES = [
  "timeline",
  "core_player",
  "player_possession",
  "possession",
  "loose_possession",
  "ball_half",
  "ball_third",
  "territorial_pressure",
  "movement",
  "player_activity",
  "field_third",
  "field_half",
  "ball_depth",
  "depth_role",
  "ball_proximity",
  "shadow_defense",
  "rotation_role",
  "first_man_change",
  "goal_context",
  "backboard",
  "ceiling_shot",
  "wall_aerial",
  "wall_aerial_shot",
  "center",
  "flick",
  "flip_reset",
  "dodge_reset",
  "double_tap",
  "fifty_fifty",
  "kickoff",
  "one_timer",
  "pass",
  "ball_carry",
  "controlled_play",
  "rush",
  "dodge",
  "speed_flip",
  "half_flip",
  "half_volley",
  "pinch",
  "wavedash",
  "whiff",
  "beaten_to_ball",
  "powerslide",
  "touch",
  "boost_pickups",
  "boost_respawn",
  "bump",
  "demolition",
] as const;

export const STATS_MECHANIC_EVENT_COUNT_TYPES = [
  "air_dribble",
  "ball_carry",
  "ceiling_shot",
  "double_tap",
  "flick",
  "flip_reset",
  "half_flip",
  "half_volley",
  "one_timer",
  "pinch",
  "speed_flip",
  "wall_aerial",
  "wall_aerial_shot",
  "wavedash",
] as const;

export const STATS_EVENT_COUNT_TYPES = [
  ...new Set([...STATS_EVENT_STREAM_COUNT_TYPES, ...STATS_MECHANIC_EVENT_COUNT_TYPES]),
] as const;

const STATS_MECHANIC_EVENT_COUNT_TYPE_SET = new Set<string>(STATS_MECHANIC_EVENT_COUNT_TYPES);

export type StatsEventCountType = (typeof STATS_EVENT_COUNT_TYPES)[number];
export type EventCountStats = Record<StatsEventCountType, number>;

export type EventCountedPlayerStatsSnapshot = PlayerStatsSnapshot & {
  event_counts: EventCountStats;
};

export type EventCountedTeamStatsSnapshot = TeamStatsSnapshot & {
  event_counts: EventCountStats;
};

export function createEmptyEventCountStats(): EventCountStats {
  return Object.fromEntries(
    STATS_EVENT_COUNT_TYPES.map((eventType) => [eventType, 0]),
  ) as EventCountStats;
}

function incrementEventCount(counts: EventCountStats, eventType: StatsEventCountType): void {
  counts[eventType] += 1;
}

function isStatsEventCountType(value: string): value is StatsEventCountType {
  return (STATS_EVENT_COUNT_TYPES as readonly string[]).includes(value);
}

function remoteIdKey(playerId: unknown): string | null {
  if (playerId === null || playerId === undefined) {
    return null;
  }
  return cachedRemoteIdKey(playerId);
}

function eventPlayerKey(event: Event): string | null {
  return remoteIdKey(event.meta.primary_player);
}

function eventTeamIsTeam0(event: Event): boolean | null {
  return event.meta.team_is_team_0 ?? null;
}

function mechanicEventCountType(event: Event): StatsEventCountType | null {
  const kind = event.meta.stream;
  if (!STATS_MECHANIC_EVENT_COUNT_TYPE_SET.has(kind) || !isStatsEventCountType(kind)) {
    return null;
  }
  return kind;
}

function eventFrame(event: Event): number | null {
  const frame =
    event.meta.timing.type === "span" ? event.meta.timing.end_frame : event.meta.timing.frame;
  return typeof frame === "number" && Number.isFinite(frame) ? frame : null;
}

function eventTime(event: Event): number | null {
  const time =
    event.meta.timing.type === "span" ? event.meta.timing.end_time : event.meta.timing.time;
  return typeof time === "number" && Number.isFinite(time) ? time : null;
}

function eventOccursOnOrBeforeFrame(event: Event, frame: StatsFrame): boolean {
  const frameNumber = eventFrame(event);
  if (frameNumber !== null) {
    return frameNumber <= frame.frame_number;
  }
  const time = eventTime(event);
  return time !== null && time <= frame.time;
}

function sortEvents(events: readonly Event[]): Event[] {
  return [...events].sort((left, right) => {
    const leftFrame = eventFrame(left);
    const rightFrame = eventFrame(right);
    if (leftFrame !== rightFrame) {
      return (leftFrame ?? Number.POSITIVE_INFINITY) - (rightFrame ?? Number.POSITIVE_INFINITY);
    }

    const leftTime = eventTime(left);
    const rightTime = eventTime(right);
    if (leftTime !== rightTime) {
      return (leftTime ?? Number.POSITIVE_INFINITY) - (rightTime ?? Number.POSITIVE_INFINITY);
    }

    return (eventPlayerKey(left) ?? "").localeCompare(eventPlayerKey(right) ?? "");
  });
}

export function applyEventCountDerivedStats(
  timeline: MaterializedStatsTimeline,
): MaterializedStatsTimeline {
  const accumulator = createEventCountDerivedStatsAccumulator(timeline);

  for (const frame of timeline.frames) {
    accumulator.applyFrame(frame);
  }

  return timeline;
}

const EMPTY_EVENT_COUNT_STATS: EventCountStats = createEmptyEventCountStats();

export function createEventCountDerivedStatsAccumulator(timeline: MaterializedStatsTimeline): {
  applyFrame(frame: StatsFrame): void;
} {
  const validTypes = new Set<string>(STATS_EVENT_COUNT_TYPES);
  const eventsByType = new Map<StatsEventCountType, Event[]>();
  const envelopes = statsEventEnvelopes(timeline);
  for (let index = 0; index < envelopes.length; index += 1) {
    const event = envelopes[index]!;
    const stream = event.meta.stream;
    if (!validTypes.has(stream)) {
      continue;
    }
    const eventType = stream as StatsEventCountType;
    let bucket = eventsByType.get(eventType);
    if (!bucket) {
      bucket = [];
      eventsByType.set(eventType, bucket);
    }
    bucket.push(event);
  }
  const eventGroups: { eventType: StatsEventCountType; events: Event[]; index: number }[] = [];
  for (const [eventType, bucket] of eventsByType) {
    eventGroups.push({
      eventType,
      events: sortEvents(bucket),
      index: 0,
    });
  }

  const playerCounts = new Map<string, EventCountStats>();
  const playerSnapshots = new Map<string, EventCountStats>();
  const teamZero = createEmptyEventCountStats();
  const teamOne = createEmptyEventCountStats();
  let teamZeroSnapshot: EventCountStats = EMPTY_EVENT_COUNT_STATS;
  let teamOneSnapshot: EventCountStats = EMPTY_EVENT_COUNT_STATS;
  const dirtyPlayerKeys = new Set<string>();

  return {
    applyFrame(frame: StatsFrame): void {
      let teamZeroDirty = false;
      let teamOneDirty = false;
      for (let groupIndex = 0; groupIndex < eventGroups.length; groupIndex += 1) {
        const group = eventGroups[groupIndex]!;
        while (
          group.index < group.events.length &&
          eventOccursOnOrBeforeFrame(group.events[group.index]!, frame)
        ) {
          const event = group.events[group.index]!;
          const playerKey = eventPlayerKey(event);
          const mechanicEventType = mechanicEventCountType(event);
          if (playerKey !== null) {
            let counts = playerCounts.get(playerKey);
            if (!counts) {
              counts = createEmptyEventCountStats();
              playerCounts.set(playerKey, counts);
            }
            incrementEventCount(counts, group.eventType);
            if (mechanicEventType !== null && mechanicEventType !== group.eventType) {
              incrementEventCount(counts, mechanicEventType);
            }
            if (isVisibleMechanicKind(event.meta.stream)) {
              (counts as Record<string, number>).mechanics =
                ((counts as Record<string, number>).mechanics ?? 0) + 1;
            }
            dirtyPlayerKeys.add(playerKey);
          }

          const isTeamZero = eventTeamIsTeam0(event);
          if (isTeamZero !== null) {
            const counts = isTeamZero ? teamZero : teamOne;
            incrementEventCount(counts, group.eventType);
            if (mechanicEventType !== null && mechanicEventType !== group.eventType) {
              incrementEventCount(counts, mechanicEventType);
            }
            if (isVisibleMechanicKind(event.meta.stream)) {
              (counts as Record<string, number>).mechanics =
                ((counts as Record<string, number>).mechanics ?? 0) + 1;
            }
            if (isTeamZero) {
              teamZeroDirty = true;
            } else {
              teamOneDirty = true;
            }
          }

          group.index += 1;
        }
      }

      if (teamZeroDirty) {
        teamZeroSnapshot = { ...teamZero };
      }
      if (teamOneDirty) {
        teamOneSnapshot = { ...teamOne };
      }
      if (dirtyPlayerKeys.size > 0) {
        for (const playerKey of dirtyPlayerKeys) {
          const counts = playerCounts.get(playerKey);
          if (counts) {
            playerSnapshots.set(playerKey, { ...counts });
          }
        }
        dirtyPlayerKeys.clear();
      }

      const framePlayers = frame.players as EventCountedPlayerStatsSnapshot[];
      for (let index = 0; index < framePlayers.length; index += 1) {
        const player = framePlayers[index]!;
        const playerKey = remoteIdKey(player.player_id);
        player.event_counts =
          playerKey === null
            ? EMPTY_EVENT_COUNT_STATS
            : (playerSnapshots.get(playerKey) ?? EMPTY_EVENT_COUNT_STATS);
      }

      (frame.team_zero as EventCountedTeamStatsSnapshot).event_counts = teamZeroSnapshot;
      (frame.team_one as EventCountedTeamStatsSnapshot).event_counts = teamOneSnapshot;
    },
  };
}
