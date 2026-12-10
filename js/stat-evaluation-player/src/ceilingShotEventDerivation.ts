import type { CeilingShotEvent } from "./generated/CeilingShotEvent.ts";
import type { CeilingShotStats } from "./generated/CeilingShotStats.ts";
import type { LabeledCounts } from "./generated/LabeledCounts.ts";
import type { StatLabel } from "./generated/StatLabel.ts";
import type { StatsFrame, MaterializedStatsTimeline } from "./statsTimeline.ts";
import { statsEventPayloads } from "./statsTimeline.ts";
import {
  addF32,
  cloneLabeledCounts,
  incrementLabeledCounts,
  remoteIdKey,
  subF32,
} from "./derivationUtils.ts";

const CEILING_SHOT_HIGH_CONFIDENCE = 0.78;

type CeilingShotStatsWithLabels = CeilingShotStats & {
  labeled_event_counts?: LabeledCounts;
};

function defaultCeilingShotStats(): CeilingShotStatsWithLabels {
  return {
    count: 0,
    high_confidence_count: 0,
    is_last_ceiling_shot: false,
    last_ceiling_shot_time: null,
    last_ceiling_shot_frame: null,
    time_since_last_ceiling_shot: null,
    frames_since_last_ceiling_shot: null,
    last_confidence: null,
    best_confidence: 0,
    cumulative_confidence: 0,
  };
}

function sortCeilingShotEvents(events: readonly CeilingShotEvent[]): CeilingShotEvent[] {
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

function incrementLabels(stats: CeilingShotStatsWithLabels, labels: readonly StatLabel[]): void {
  const labeledCounts = (stats.labeled_event_counts ??= { entries: [] });
  incrementLabeledCounts(labeledCounts, labels);
}

function countWithLabel(stats: CeilingShotStatsWithLabels, value: "standard" | "high"): number {
  return (
    stats.labeled_event_counts?.entries
      .filter((entry) =>
        entry.labels.some((label) => label.key === "confidence_band" && label.value === value),
      )
      .reduce((total, entry) => total + entry.count, 0) ?? 0
  );
}

function totalLabeledCount(stats: CeilingShotStatsWithLabels): number {
  return stats.labeled_event_counts?.entries.reduce((total, entry) => total + entry.count, 0) ?? 0;
}

function advanceCeilingShotStats(
  stats: CeilingShotStatsWithLabels,
  frameNumber: number,
  frameTime: number,
): void {
  stats.is_last_ceiling_shot = false;
  stats.time_since_last_ceiling_shot =
    stats.last_ceiling_shot_time == null
      ? null
      : Math.max(0, subF32(frameTime, stats.last_ceiling_shot_time));
  stats.frames_since_last_ceiling_shot =
    stats.last_ceiling_shot_frame == null
      ? null
      : Math.max(0, frameNumber - stats.last_ceiling_shot_frame);
}

function applyCeilingShotEvent(
  stats: CeilingShotStatsWithLabels,
  event: CeilingShotEvent,
  frameNumber: number,
  frameTime: number,
): void {
  incrementLabels(stats, [
    {
      key: "confidence_band",
      value: event.confidence >= CEILING_SHOT_HIGH_CONFIDENCE ? "high" : "standard",
    },
  ]);
  stats.count = totalLabeledCount(stats);
  stats.high_confidence_count = countWithLabel(stats, "high");
  stats.last_ceiling_shot_time = event.time;
  stats.last_ceiling_shot_frame = event.frame;
  stats.time_since_last_ceiling_shot = Math.max(0, subF32(frameTime, event.time));
  stats.frames_since_last_ceiling_shot = Math.max(0, frameNumber - event.frame);
  stats.last_confidence = event.confidence;
  stats.best_confidence = Math.max(stats.best_confidence, event.confidence);
  stats.cumulative_confidence = addF32(stats.cumulative_confidence, event.confidence);
}

const EMPTY_CEILING_SHOT_STATS: CeilingShotStats = defaultCeilingShotStats();

function snapshotCeilingShotStats(
  source: CeilingShotStatsWithLabels,
  labeledSnapshot?: LabeledCounts,
): CeilingShotStats {
  if (labeledSnapshot) {
    return { ...source, labeled_event_counts: labeledSnapshot } as CeilingShotStats;
  }
  return { ...source };
}

export function applyCeilingShotEventDerivedStats(
  timeline: MaterializedStatsTimeline,
): MaterializedStatsTimeline {
  const accumulator = createCeilingShotEventDerivedStatsAccumulator(timeline);

  for (const frame of timeline.frames) {
    accumulator.applyFrame(frame);
  }

  return timeline;
}

export function createCeilingShotEventDerivedStatsAccumulator(
  timeline: MaterializedStatsTimeline,
): {
  applyFrame(frame: StatsFrame): void;
} {
  const events = sortCeilingShotEvents(statsEventPayloads(timeline, "ceiling_shot"));

  let eventIndex = 0;
  let lastCeilingShotPlayer: string | null = null;
  const players = new Map<string, CeilingShotStatsWithLabels>();
  const playerLabeledSnapshots = new Map<string, LabeledCounts>();
  const frozenSnapshots = new Map<string, CeilingShotStats>();

  return {
    applyFrame(frame: StatsFrame): void {
      const framePlayers = frame.players;
      if (frame.is_live_play) {
        if (players.size > 0) {
          for (const stats of players.values()) {
            advanceCeilingShotStats(stats, frame.frame_number, frame.time);
          }
        }

        while (eventIndex < events.length && events[eventIndex]!.frame <= frame.frame_number) {
          const event = events[eventIndex] as CeilingShotEvent;
          const playerKey = remoteIdKey(event.player);
          let stats = players.get(playerKey);
          if (!stats) {
            stats = defaultCeilingShotStats();
            players.set(playerKey, stats);
          }
          applyCeilingShotEvent(stats, event, frame.frame_number, frame.time);
          if (stats.labeled_event_counts) {
            playerLabeledSnapshots.set(playerKey, cloneLabeledCounts(stats.labeled_event_counts));
          }
          lastCeilingShotPlayer = playerKey;
          eventIndex += 1;
        }

        if (lastCeilingShotPlayer != null) {
          const stats = players.get(lastCeilingShotPlayer);
          if (stats) {
            stats.is_last_ceiling_shot = true;
          }
        }

        if (players.size === 0) {
          for (let index = 0; index < framePlayers.length; index += 1) {
            framePlayers[index]!.ceiling_shot = EMPTY_CEILING_SHOT_STATS;
          }
          return;
        }
        for (let index = 0; index < framePlayers.length; index += 1) {
          const player = framePlayers[index]!;
          const playerKey = remoteIdKey(player.player_id);
          const stats = players.get(playerKey);
          if (stats) {
            const snapshot = snapshotCeilingShotStats(stats, playerLabeledSnapshots.get(playerKey));
            player.ceiling_shot = snapshot;
            frozenSnapshots.set(playerKey, snapshot);
          } else {
            player.ceiling_shot = EMPTY_CEILING_SHOT_STATS;
          }
        }
      } else {
        lastCeilingShotPlayer = null;
        if (players.size === 0) {
          for (let index = 0; index < framePlayers.length; index += 1) {
            framePlayers[index]!.ceiling_shot = EMPTY_CEILING_SHOT_STATS;
          }
          return;
        }
        for (let index = 0; index < framePlayers.length; index += 1) {
          const player = framePlayers[index]!;
          const playerKey = remoteIdKey(player.player_id);
          const frozen = frozenSnapshots.get(playerKey);
          if (frozen) {
            player.ceiling_shot = frozen;
          } else {
            const stats = players.get(playerKey);
            if (stats) {
              const snapshot = snapshotCeilingShotStats(
                stats,
                playerLabeledSnapshots.get(playerKey),
              );
              frozenSnapshots.set(playerKey, snapshot);
              player.ceiling_shot = snapshot;
            } else {
              player.ceiling_shot = EMPTY_CEILING_SHOT_STATS;
            }
          }
        }
      }
    },
  };
}
