import type { BeatenToBallEvent } from "./generated/BeatenToBallEvent.ts";
import type { WhiffEvent } from "./generated/WhiffEvent.ts";
import type { WhiffStats } from "./generated/WhiffStats.ts";
import type { StatsFrame, MaterializedStatsTimeline } from "./statsTimeline.ts";
import { statsEventPayloads } from "./statsTimeline.ts";
import {
  addF32,
  cloneLabeledCounts,
  incrementLabeledCounts,
  remoteIdKey,
  subF32,
} from "./derivationUtils.ts";

function defaultWhiffStats(): WhiffStats {
  return {
    whiff_count: 0,
    beaten_to_ball_count: 0,
    disrupted_attempt_count: 0,
    aerial_disrupted_attempt_count: 0,
    grounded_whiff_count: 0,
    aerial_whiff_count: 0,
    dodge_whiff_count: 0,
    is_last_whiff: false,
    last_whiff_time: null,
    last_whiff_frame: null,
    time_since_last_whiff: null,
    frames_since_last_whiff: null,
    last_closest_approach_distance: null,
    best_closest_approach_distance: null,
    cumulative_closest_approach_distance: 0,
  };
}

function sortWhiffEvents(events: readonly WhiffEvent[]): WhiffEvent[] {
  return events
    .map((event, index) => ({ event, index }))
    .sort((left, right) => {
      if (left.event.resolved_frame !== right.event.resolved_frame) {
        return left.event.resolved_frame - right.event.resolved_frame;
      }
      if (left.event.resolved_time !== right.event.resolved_time) {
        return left.event.resolved_time - right.event.resolved_time;
      }
      return left.index - right.index;
    })
    .map(({ event }) => event);
}

function advanceWhiffFrame(stats: WhiffStats, frameNumber: number, frameTime: number): void {
  stats.is_last_whiff = false;
  stats.time_since_last_whiff =
    stats.last_whiff_time == null ? null : Math.max(0, subF32(frameTime, stats.last_whiff_time));
  stats.frames_since_last_whiff =
    stats.last_whiff_frame == null ? null : Math.max(0, frameNumber - stats.last_whiff_frame);
}

function applyWhiffEvent(
  stats: WhiffStats,
  event: WhiffEvent,
  frameNumber: number,
  frameTime: number,
): void {
  if ((event.kind ?? "whiff") === "beaten_to_ball") {
    stats.beaten_to_ball_count += 1;
    return;
  }
  if (event.kind === "disrupted_attempt") {
    stats.disrupted_attempt_count += 1;
    if (event.aerial) {
      stats.aerial_disrupted_attempt_count += 1;
    }
    return;
  }

  stats.labeled_whiff_counts ??= { entries: [] };
  incrementLabeledCounts(stats.labeled_whiff_counts, [
    { key: "vertical_state", value: event.aerial ? "aerial" : "grounded" },
    { key: "dodge_state", value: event.dodge_active ? "dodge" : "no_dodge" },
  ]);
  stats.whiff_count += 1;
  if (event.aerial) {
    stats.aerial_whiff_count += 1;
  } else {
    stats.grounded_whiff_count += 1;
  }
  if (event.dodge_active) {
    stats.dodge_whiff_count += 1;
  }
  stats.last_whiff_time = event.time;
  stats.last_whiff_frame = event.frame;
  stats.time_since_last_whiff = Math.max(0, subF32(frameTime, event.time));
  stats.frames_since_last_whiff = Math.max(0, frameNumber - event.frame);
  stats.last_closest_approach_distance = event.closest_approach_distance;
  stats.best_closest_approach_distance =
    stats.best_closest_approach_distance == null
      ? event.closest_approach_distance
      : Math.min(stats.best_closest_approach_distance, event.closest_approach_distance);
  stats.cumulative_closest_approach_distance = addF32(
    stats.cumulative_closest_approach_distance,
    event.closest_approach_distance,
  );
}

const EMPTY_WHIFF_STATS: WhiffStats = defaultWhiffStats();

function snapshotWhiffStats(stats: WhiffStats): WhiffStats {
  const copy: WhiffStats = { ...stats };
  if (stats.labeled_whiff_counts && stats.labeled_whiff_counts.entries.length > 0) {
    copy.labeled_whiff_counts = cloneLabeledCounts(stats.labeled_whiff_counts);
  }
  return copy;
}

export function applyWhiffEventDerivedStats(
  timeline: MaterializedStatsTimeline,
): MaterializedStatsTimeline {
  const accumulator = createWhiffEventDerivedStatsAccumulator(timeline);

  for (const frame of timeline.frames) {
    accumulator.applyFrame(frame);
  }

  return timeline;
}

export function createWhiffEventDerivedStatsAccumulator(timeline: MaterializedStatsTimeline): {
  applyFrame(frame: StatsFrame): void;
} {
  const events = sortWhiffEvents(statsEventPayloads(timeline, "whiff"));
  const beatenToBallEvents = [...statsEventPayloads(timeline, "beaten_to_ball")].sort(
    (left, right) => left.frame - right.frame,
  );

  let eventIndex = 0;
  let beatenToBallEventIndex = 0;
  let lastWhiffPlayer: string | null = null;
  const players = new Map<string, WhiffStats>();
  const frozenPlayers = new Map<string, WhiffStats>();

  return {
    applyFrame(frame: StatsFrame): void {
      const framePlayers = frame.players;
      if (frame.is_live_play) {
        if (players.size > 0) {
          for (const stats of players.values()) {
            advanceWhiffFrame(stats, frame.frame_number, frame.time);
          }
        }

        while (
          eventIndex < events.length &&
          events[eventIndex]!.resolved_frame <= frame.frame_number
        ) {
          const event = events[eventIndex] as WhiffEvent;
          const playerKey = remoteIdKey(event.player);
          let stats = players.get(playerKey);
          if (!stats) {
            stats = defaultWhiffStats();
            players.set(playerKey, stats);
          }
          applyWhiffEvent(stats, event, frame.frame_number, frame.time);
          if ((event.kind ?? "whiff") === "whiff") {
            lastWhiffPlayer = playerKey;
          }
          eventIndex += 1;
        }

        while (
          beatenToBallEventIndex < beatenToBallEvents.length &&
          beatenToBallEvents[beatenToBallEventIndex]!.frame <= frame.frame_number
        ) {
          const event = beatenToBallEvents[beatenToBallEventIndex] as BeatenToBallEvent;
          const playerKey = remoteIdKey(event.player);
          let stats = players.get(playerKey);
          if (!stats) {
            stats = defaultWhiffStats();
            players.set(playerKey, stats);
          }
          stats.beaten_to_ball_count += 1;
          beatenToBallEventIndex += 1;
        }

        if (lastWhiffPlayer != null) {
          const stats = players.get(lastWhiffPlayer);
          if (stats) {
            stats.is_last_whiff = true;
          }
        }

        if (players.size === 0) {
          for (let index = 0; index < framePlayers.length; index += 1) {
            framePlayers[index]!.whiff = EMPTY_WHIFF_STATS;
          }
        } else {
          for (let index = 0; index < framePlayers.length; index += 1) {
            const player = framePlayers[index]!;
            const playerKey = remoteIdKey(player.player_id);
            const stats = players.get(playerKey);
            if (stats) {
              const snapshot = snapshotWhiffStats(stats);
              player.whiff = snapshot;
              frozenPlayers.set(playerKey, snapshot);
            } else {
              player.whiff = EMPTY_WHIFF_STATS;
            }
          }
        }
      } else {
        if (frozenPlayers.size === 0) {
          for (let index = 0; index < framePlayers.length; index += 1) {
            framePlayers[index]!.whiff = EMPTY_WHIFF_STATS;
          }
        } else {
          for (let index = 0; index < framePlayers.length; index += 1) {
            const player = framePlayers[index]!;
            const frozen = frozenPlayers.get(remoteIdKey(player.player_id));
            player.whiff = frozen ? snapshotWhiffStats(frozen) : EMPTY_WHIFF_STATS;
          }
        }
        lastWhiffPlayer = null;
      }
    },
  };
}
