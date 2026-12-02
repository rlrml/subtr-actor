import type { PositioningStats } from "./generated/PositioningStats.ts";
import type { PositioningTeamStats } from "./generated/PositioningTeamStats.ts";
import type {
  BallDepthEvent,
  BallProximityEvent,
  DepthRoleEvent,
  FieldHalfEvent,
  FieldThirdEvent,
  PlayerActivityEvent,
  ShadowDefenseEvent,
  StatsFrame,
  MaterializedStatsTimeline,
} from "./statsTimeline.ts";
import { statsEventPayloads } from "./statsTimeline.ts";
import { addF32, remoteIdKey } from "./derivationUtils.ts";

type PositioningSpanEvent =
  | PlayerActivityEvent
  | FieldThirdEvent
  | FieldHalfEvent
  | BallDepthEvent
  | DepthRoleEvent
  | BallProximityEvent
  | ShadowDefenseEvent;

interface EventStreamCursor {
  advanceFrame(
    frame: StatsFrame,
    overlayPlayers: Map<string, PositioningStats>,
    overlayTeamZero: PositioningTeamStats,
    overlayTeamOne: PositioningTeamStats,
  ): void;
}

interface ActiveSpanEntry<TEvent extends PositioningSpanEvent> {
  event: TEvent;
  playerKey: string;
}

function defaultPositioningStats(): PositioningStats {
  return {
    active_game_time: 0,
    tracked_time: 0,
    sum_distance_to_teammates: 0,
    sum_distance_to_ball: 0,
    sum_distance_to_ball_has_possession: 0,
    time_has_possession: 0,
    sum_distance_to_ball_no_possession: 0,
    time_no_possession: 0,
    time_demolished: 0,
    time_no_teammates: 0,
    time_most_back: 0,
    time_most_forward: 0,
    time_mid_role: 0,
    time_other_role: 0,
    time_defensive_third: 0,
    time_neutral_third: 0,
    time_offensive_third: 0,
    time_defensive_half: 0,
    time_offensive_half: 0,
    time_closest_to_ball_team: 0,
    time_closest_to_ball_absolute: 0,
    time_farthest_from_ball: 0,
    time_shadow_defense: 0,
    time_behind_ball: 0,
    time_level_with_ball: 0,
    time_in_front_of_ball: 0,
  };
}

function defaultPositioningTeamStats(): PositioningTeamStats {
  return {
    tracked_time: 0,
    time_closest_to_ball_team: 0,
    time_closest_to_ball_absolute: 0,
  };
}

function sortPositioningEvents<TEvent extends PositioningSpanEvent>(
  events: readonly TEvent[],
): TEvent[] {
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

function playerStatsForKey(
  players: Map<string, PositioningStats>,
  playerKey: string,
): PositioningStats {
  let stats = players.get(playerKey);
  if (!stats) {
    stats = defaultPositioningStats();
    players.set(playerKey, stats);
  }
  return stats;
}

function applyActivityEvent(
  stats: PositioningStats,
  event: PlayerActivityEvent,
  duration: number,
): void {
  stats.active_game_time = addF32(stats.active_game_time, duration);
  switch (event.state) {
    case "tracked":
      stats.tracked_time = addF32(stats.tracked_time, duration);
      break;
    case "demolished":
      stats.time_demolished = addF32(stats.time_demolished, duration);
      break;
  }
}

function applyFieldThirdEvent(
  stats: PositioningStats,
  event: FieldThirdEvent,
  duration: number,
): void {
  switch (event.state) {
    case "defensive":
      stats.time_defensive_third = addF32(stats.time_defensive_third, duration);
      break;
    case "neutral":
      stats.time_neutral_third = addF32(stats.time_neutral_third, duration);
      break;
    case "offensive":
      stats.time_offensive_third = addF32(stats.time_offensive_third, duration);
      break;
  }
}

function applyFieldHalfEvent(
  stats: PositioningStats,
  event: FieldHalfEvent,
  duration: number,
): void {
  switch (event.state) {
    case "defensive":
      stats.time_defensive_half = addF32(stats.time_defensive_half, duration);
      break;
    case "offensive":
      stats.time_offensive_half = addF32(stats.time_offensive_half, duration);
      break;
  }
}

function applyBallDepthEvent(
  stats: PositioningStats,
  event: BallDepthEvent,
  duration: number,
): void {
  switch (event.state) {
    case "behind_ball":
      stats.time_behind_ball = addF32(stats.time_behind_ball, duration);
      break;
    case "level_with_ball":
      stats.time_level_with_ball = addF32(stats.time_level_with_ball, duration);
      break;
    case "ahead_of_ball":
      stats.time_in_front_of_ball = addF32(stats.time_in_front_of_ball, duration);
      break;
  }
}

function applyDepthRoleEvent(
  stats: PositioningStats,
  event: DepthRoleEvent,
  duration: number,
): void {
  switch (event.state) {
    case "no_teammates":
      stats.time_no_teammates = addF32(stats.time_no_teammates, duration);
      break;
    case "most_back":
      stats.time_most_back = addF32(stats.time_most_back, duration);
      break;
    case "most_forward":
      stats.time_most_forward = addF32(stats.time_most_forward, duration);
      break;
    case "mid":
      stats.time_mid_role = addF32(stats.time_mid_role, duration);
      break;
    case "other":
      stats.time_other_role = addF32(stats.time_other_role, duration);
      break;
  }
}

function applyBallProximityEvent(
  stats: PositioningStats,
  teamStats: PositioningTeamStats,
  event: BallProximityEvent,
  duration: number,
): void {
  if (event.state.closest_to_ball_team) {
    teamStats.tracked_time = addF32(teamStats.tracked_time, duration);
    teamStats.time_closest_to_ball_team = addF32(teamStats.time_closest_to_ball_team, duration);
    stats.time_closest_to_ball_team = addF32(stats.time_closest_to_ball_team, duration);
  }
  if (event.state.closest_to_ball_absolute) {
    teamStats.time_closest_to_ball_absolute = addF32(
      teamStats.time_closest_to_ball_absolute,
      duration,
    );
    stats.time_closest_to_ball_absolute = addF32(stats.time_closest_to_ball_absolute, duration);
  }
  if (event.state.farthest_from_ball) {
    stats.time_farthest_from_ball = addF32(stats.time_farthest_from_ball, duration);
  }
}

function applyShadowDefenseEvent(
  stats: PositioningStats,
  event: ShadowDefenseEvent,
  duration: number,
): void {
  switch (event.state) {
    case "shadowing":
      stats.time_shadow_defense = addF32(stats.time_shadow_defense, duration);
      break;
  }
}

function assignPositioningStats(
  target: PositioningStats,
  source: PositioningStats | undefined,
): void {
  Object.assign(target, source ?? defaultPositioningStats());
}

function assignPositioningTeamStats(
  target: PositioningTeamStats,
  source: PositioningTeamStats | undefined,
): void {
  Object.assign(target, source ?? defaultPositioningTeamStats());
}

function createEventStreamCursor<TEvent extends PositioningSpanEvent>(
  events: readonly TEvent[],
  apply: (
    event: TEvent,
    playerKey: string,
    duration: number,
    targetPlayers: Map<string, PositioningStats>,
    targetTeamZero: PositioningTeamStats,
    targetTeamOne: PositioningTeamStats,
  ) => void,
  committedPlayers: Map<string, PositioningStats>,
  committedTeamZero: PositioningTeamStats,
  committedTeamOne: PositioningTeamStats,
): EventStreamCursor {
  const sortedEvents = sortPositioningEvents(events);
  let nextEventIndex = 0;
  const active: ActiveSpanEntry<TEvent>[] = [];

  return {
    advanceFrame(
      frame: StatsFrame,
      overlayPlayers: Map<string, PositioningStats>,
      overlayTeamZero: PositioningTeamStats,
      overlayTeamOne: PositioningTeamStats,
    ): void {
      while (
        nextEventIndex < sortedEvents.length &&
        sortedEvents[nextEventIndex]!.frame <= frame.frame_number
      ) {
        const event = sortedEvents[nextEventIndex]!;
        const playerKey = remoteIdKey(event.player);
        if (frame.frame_number >= event.end_frame) {
          apply(
            event,
            playerKey,
            event.duration,
            committedPlayers,
            committedTeamZero,
            committedTeamOne,
          );
        } else {
          active.push({ event, playerKey });
        }
        nextEventIndex += 1;
      }

      let writeIndex = 0;
      for (let index = 0; index < active.length; index += 1) {
        const entry = active[index]!;
        if (frame.frame_number >= entry.event.end_frame) {
          apply(
            entry.event,
            entry.playerKey,
            entry.event.duration,
            committedPlayers,
            committedTeamZero,
            committedTeamOne,
          );
          continue;
        }
        const duration = creditedDurationThroughFrame(entry.event, frame);
        if (duration > 0) {
          apply(
            entry.event,
            entry.playerKey,
            duration,
            overlayPlayers,
            overlayTeamZero,
            overlayTeamOne,
          );
        }
        active[writeIndex] = entry;
        writeIndex += 1;
      }
      active.length = writeIndex;
    },
  };
}

function creditedDurationThroughFrame(event: PositioningSpanEvent, frame: StatsFrame): number {
  if (frame.frame_number >= event.end_frame) {
    return event.duration;
  }
  const totalTime = event.end_time - event.time;
  if (totalTime <= 0) {
    return 0;
  }
  const elapsedTime = Math.max(0, frame.time - event.time);
  return event.duration * Math.min(1, elapsedTime / totalTime);
}

function buildPositioningSummaryMap(
  timeline: MaterializedStatsTimeline,
): Map<string, Partial<PositioningStats>> {
  const map = new Map<string, Partial<PositioningStats>>();
  const summaries = (timeline as unknown as { positioning_summary?: unknown }).positioning_summary;
  if (!Array.isArray(summaries)) {
    return map;
  }
  for (const candidate of summaries) {
    if (!candidate || typeof candidate !== "object") {
      continue;
    }
    const entry = candidate as { player_id?: unknown; distance?: Partial<PositioningStats> };
    if (!entry.distance) {
      continue;
    }
    const playerKey = remoteIdKey(entry.player_id);
    if (!map.has(playerKey)) {
      map.set(playerKey, entry.distance);
    }
  }
  return map;
}

export function applyPositioningEventDerivedStats(
  timeline: MaterializedStatsTimeline,
): MaterializedStatsTimeline {
  const accumulator = createPositioningEventDerivedStatsAccumulator(timeline);

  for (const frame of timeline.frames) {
    accumulator.applyFrame(frame);
  }

  return timeline;
}

function addOverlayPositioningStats(target: PositioningStats, overlay: PositioningStats): void {
  target.active_game_time = addF32(target.active_game_time, overlay.active_game_time);
  target.tracked_time = addF32(target.tracked_time, overlay.tracked_time);
  target.time_demolished = addF32(target.time_demolished, overlay.time_demolished);
  target.time_no_teammates = addF32(target.time_no_teammates, overlay.time_no_teammates);
  target.time_most_back = addF32(target.time_most_back, overlay.time_most_back);
  target.time_most_forward = addF32(target.time_most_forward, overlay.time_most_forward);
  target.time_mid_role = addF32(target.time_mid_role, overlay.time_mid_role);
  target.time_other_role = addF32(target.time_other_role, overlay.time_other_role);
  target.time_defensive_third = addF32(target.time_defensive_third, overlay.time_defensive_third);
  target.time_neutral_third = addF32(target.time_neutral_third, overlay.time_neutral_third);
  target.time_offensive_third = addF32(target.time_offensive_third, overlay.time_offensive_third);
  target.time_defensive_half = addF32(target.time_defensive_half, overlay.time_defensive_half);
  target.time_offensive_half = addF32(target.time_offensive_half, overlay.time_offensive_half);
  target.time_closest_to_ball_team = addF32(
    target.time_closest_to_ball_team,
    overlay.time_closest_to_ball_team,
  );
  target.time_closest_to_ball_absolute = addF32(
    target.time_closest_to_ball_absolute,
    overlay.time_closest_to_ball_absolute,
  );
  target.time_farthest_from_ball = addF32(
    target.time_farthest_from_ball,
    overlay.time_farthest_from_ball,
  );
  target.time_shadow_defense = addF32(target.time_shadow_defense, overlay.time_shadow_defense);
  target.time_behind_ball = addF32(target.time_behind_ball, overlay.time_behind_ball);
  target.time_level_with_ball = addF32(target.time_level_with_ball, overlay.time_level_with_ball);
  target.time_in_front_of_ball = addF32(
    target.time_in_front_of_ball,
    overlay.time_in_front_of_ball,
  );
}

function addOverlayPositioningTeamStats(
  target: PositioningTeamStats,
  overlay: PositioningTeamStats,
): void {
  target.tracked_time = addF32(target.tracked_time, overlay.tracked_time);
  target.time_closest_to_ball_team = addF32(
    target.time_closest_to_ball_team,
    overlay.time_closest_to_ball_team,
  );
  target.time_closest_to_ball_absolute = addF32(
    target.time_closest_to_ball_absolute,
    overlay.time_closest_to_ball_absolute,
  );
}

export function createPositioningEventDerivedStatsAccumulator(
  timeline: MaterializedStatsTimeline,
): {
  applyFrame(frame: StatsFrame): void;
} {
  const players = new Map<string, PositioningStats>();
  const teamZero = defaultPositioningTeamStats();
  const teamOne = defaultPositioningTeamStats();
  const positioningSummaryByPlayer = buildPositioningSummaryMap(timeline);

  const streams: EventStreamCursor[] = [
    createEventStreamCursor(
      statsEventPayloads(timeline, "player_activity"),
      (event, playerKey, duration, targetPlayers) =>
        applyActivityEvent(playerStatsForKey(targetPlayers, playerKey), event, duration),
      players,
      teamZero,
      teamOne,
    ),
    createEventStreamCursor(
      statsEventPayloads(timeline, "field_third"),
      (event, playerKey, duration, targetPlayers) =>
        applyFieldThirdEvent(playerStatsForKey(targetPlayers, playerKey), event, duration),
      players,
      teamZero,
      teamOne,
    ),
    createEventStreamCursor(
      statsEventPayloads(timeline, "field_half"),
      (event, playerKey, duration, targetPlayers) =>
        applyFieldHalfEvent(playerStatsForKey(targetPlayers, playerKey), event, duration),
      players,
      teamZero,
      teamOne,
    ),
    createEventStreamCursor(
      statsEventPayloads(timeline, "ball_depth"),
      (event, playerKey, duration, targetPlayers) =>
        applyBallDepthEvent(playerStatsForKey(targetPlayers, playerKey), event, duration),
      players,
      teamZero,
      teamOne,
    ),
    createEventStreamCursor(
      statsEventPayloads(timeline, "depth_role"),
      (event, playerKey, duration, targetPlayers) =>
        applyDepthRoleEvent(playerStatsForKey(targetPlayers, playerKey), event, duration),
      players,
      teamZero,
      teamOne,
    ),
    createEventStreamCursor(
      statsEventPayloads(timeline, "ball_proximity"),
      (event, playerKey, duration, targetPlayers, targetTeamZero, targetTeamOne) =>
        applyBallProximityEvent(
          playerStatsForKey(targetPlayers, playerKey),
          event.is_team_0 ? targetTeamZero : targetTeamOne,
          event,
          duration,
        ),
      players,
      teamZero,
      teamOne,
    ),
    createEventStreamCursor(
      statsEventPayloads(timeline, "shadow_defense"),
      (event, playerKey, duration, targetPlayers) =>
        applyShadowDefenseEvent(playerStatsForKey(targetPlayers, playerKey), event, duration),
      players,
      teamZero,
      teamOne,
    ),
  ];

  return {
    applyFrame(frame: StatsFrame): void {
      const overlayPlayers = new Map<string, PositioningStats>();
      const overlayTeamZero = defaultPositioningTeamStats();
      const overlayTeamOne = defaultPositioningTeamStats();
      for (const stream of streams) {
        stream.advanceFrame(frame, overlayPlayers, overlayTeamZero, overlayTeamOne);
      }

      assignPositioningTeamStats(frame.team_zero.positioning, teamZero);
      addOverlayPositioningTeamStats(frame.team_zero.positioning, overlayTeamZero);
      assignPositioningTeamStats(frame.team_one.positioning, teamOne);
      addOverlayPositioningTeamStats(frame.team_one.positioning, overlayTeamOne);
      for (const player of frame.players) {
        const playerKey = remoteIdKey(player.player_id);
        assignPositioningStats(player.positioning, players.get(playerKey));
        const overlay = overlayPlayers.get(playerKey);
        if (overlay) {
          addOverlayPositioningStats(player.positioning, overlay);
        }
        const distanceSummary = positioningSummaryByPlayer.get(playerKey);
        if (distanceSummary) {
          Object.assign(player.positioning, distanceSummary);
        }
      }
    },
  };
}
