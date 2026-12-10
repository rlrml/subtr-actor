import type { FlickEvent } from "./generated/FlickEvent.ts";
import type { FlickStats } from "./generated/FlickStats.ts";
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

const FLICK_HIGH_CONFIDENCE = 0.8;

type FlickStatsWithLabels = FlickStats & {
  labeled_event_counts?: LabeledCounts;
};

function defaultFlickStats(): FlickStatsWithLabels {
  return {
    count: 0,
    high_confidence_count: 0,
    is_last_flick: false,
    last_flick_time: null,
    last_flick_frame: null,
    time_since_last_flick: null,
    frames_since_last_flick: null,
    last_confidence: null,
    best_confidence: 0,
    cumulative_confidence: 0,
    cumulative_setup_duration: 0,
    cumulative_ball_speed_change: 0,
  };
}

function sortFlickEvents(events: readonly FlickEvent[]): FlickEvent[] {
  return events
    .map((event, index) => ({ event, index }))
    .sort((left, right) => {
      const leftSampleFrame = left.event.sample_frame ?? left.event.frame;
      const rightSampleFrame = right.event.sample_frame ?? right.event.frame;
      if (leftSampleFrame !== rightSampleFrame) {
        return leftSampleFrame - rightSampleFrame;
      }
      const leftSampleTime = left.event.sample_time ?? left.event.time;
      const rightSampleTime = right.event.sample_time ?? right.event.time;
      if (leftSampleTime !== rightSampleTime) {
        return leftSampleTime - rightSampleTime;
      }
      if (left.event.time !== right.event.time) {
        return left.event.time - right.event.time;
      }
      return left.index - right.index;
    })
    .map(({ event }) => event);
}

function incrementLabels(stats: FlickStatsWithLabels, labels: readonly StatLabel[]): void {
  const labeledCounts = (stats.labeled_event_counts ??= { entries: [] });
  incrementLabeledCounts(labeledCounts, labels);
}

function countWithConfidenceLabel(stats: FlickStatsWithLabels, value: "standard" | "high"): number {
  return (
    stats.labeled_event_counts?.entries
      .filter((entry) =>
        entry.labels.some((label) => label.key === "confidence_band" && label.value === value),
      )
      .reduce((total, entry) => total + entry.count, 0) ?? 0
  );
}

function flickKindLabelValue(
  value: unknown,
): "other" | "forward" | "reverse" | "side" | "musty" | "breezi" {
  return value === "forward" ||
    value === "reverse" ||
    value === "side" ||
    value === "musty" ||
    value === "breezi"
    ? value
    : "other";
}

function flickDirectionLabelValue(value: unknown): "center" | "left" | "right" {
  return value === "left" || value === "right" ? value : "center";
}

function totalLabeledCount(stats: FlickStatsWithLabels): number {
  return stats.labeled_event_counts?.entries.reduce((total, entry) => total + entry.count, 0) ?? 0;
}

function advanceFlickStats(
  stats: FlickStatsWithLabels,
  frameNumber: number,
  frameTime: number,
): void {
  stats.is_last_flick = false;
  stats.time_since_last_flick =
    stats.last_flick_time == null ? null : Math.max(0, subF32(frameTime, stats.last_flick_time));
  stats.frames_since_last_flick =
    stats.last_flick_frame == null ? null : Math.max(0, frameNumber - stats.last_flick_frame);
}

function applyFlickEvent(
  stats: FlickStatsWithLabels,
  event: FlickEvent,
  frameNumber: number,
  frameTime: number,
): void {
  incrementLabels(stats, [
    {
      key: "confidence_band",
      value: event.confidence >= FLICK_HIGH_CONFIDENCE ? "high" : "standard",
    },
    {
      key: "kind",
      value: flickKindLabelValue(event.kind),
    },
    {
      key: "direction",
      value: flickDirectionLabelValue(event.direction),
    },
  ]);
  stats.count = totalLabeledCount(stats);
  stats.high_confidence_count = countWithConfidenceLabel(stats, "high");
  stats.last_flick_time = event.time;
  stats.last_flick_frame = event.frame;
  stats.time_since_last_flick = Math.max(0, subF32(frameTime, event.time));
  stats.frames_since_last_flick = Math.max(0, frameNumber - event.frame);
  stats.last_confidence = event.confidence;
  stats.best_confidence = Math.max(stats.best_confidence, event.confidence);
  stats.cumulative_confidence = addF32(stats.cumulative_confidence, event.confidence);
  stats.cumulative_setup_duration = addF32(stats.cumulative_setup_duration, event.setup_duration);
  stats.cumulative_ball_speed_change = addF32(
    stats.cumulative_ball_speed_change,
    event.ball_speed_change,
  );
}

const EMPTY_FLICK_STATS: FlickStats = defaultFlickStats();

function snapshotFlickStats(
  source: FlickStatsWithLabels,
  labeledSnapshot?: LabeledCounts,
): FlickStats {
  if (labeledSnapshot) {
    return { ...source, labeled_event_counts: labeledSnapshot } as FlickStats;
  }
  return { ...source };
}

export function applyFlickEventDerivedStats(
  timeline: MaterializedStatsTimeline,
): MaterializedStatsTimeline {
  const accumulator = createFlickEventDerivedStatsAccumulator(timeline);

  for (const frame of timeline.frames) {
    accumulator.applyFrame(frame);
  }

  return timeline;
}

export function createFlickEventDerivedStatsAccumulator(timeline: MaterializedStatsTimeline): {
  applyFrame(frame: StatsFrame): void;
} {
  const events = sortFlickEvents(statsEventPayloads(timeline, "flick"));

  let eventIndex = 0;
  let lastFlickPlayer: string | null = null;
  const players = new Map<string, FlickStatsWithLabels>();
  const playerLabeledSnapshots = new Map<string, LabeledCounts>();
  const frozenSnapshots = new Map<string, FlickStats>();

  return {
    applyFrame(frame: StatsFrame): void {
      if (frame.is_live_play) {
        if (players.size > 0) {
          for (const stats of players.values()) {
            advanceFlickStats(stats, frame.frame_number, frame.time);
          }
        }

        while (
          eventIndex < events.length &&
          (events[eventIndex]!.sample_frame ?? events[eventIndex]!.frame) <= frame.frame_number
        ) {
          const event = events[eventIndex] as FlickEvent;
          const playerKey = remoteIdKey(event.player);
          let stats = players.get(playerKey);
          if (!stats) {
            stats = defaultFlickStats();
            players.set(playerKey, stats);
          }
          applyFlickEvent(stats, event, frame.frame_number, frame.time);
          if (stats.labeled_event_counts) {
            playerLabeledSnapshots.set(playerKey, cloneLabeledCounts(stats.labeled_event_counts));
          }
          lastFlickPlayer = playerKey;
          eventIndex += 1;
        }
        if (lastFlickPlayer != null) {
          const stats = players.get(lastFlickPlayer);
          if (stats) {
            stats.is_last_flick = true;
          }
        }

        const framePlayers = frame.players;
        if (players.size === 0) {
          for (let index = 0; index < framePlayers.length; index += 1) {
            framePlayers[index]!.flick = EMPTY_FLICK_STATS;
          }
          return;
        }
        for (let index = 0; index < framePlayers.length; index += 1) {
          const player = framePlayers[index]!;
          const playerKey = remoteIdKey(player.player_id);
          const stats = players.get(playerKey);
          if (stats) {
            const snapshot = snapshotFlickStats(stats, playerLabeledSnapshots.get(playerKey));
            player.flick = snapshot;
            frozenSnapshots.set(playerKey, snapshot);
          } else {
            player.flick = EMPTY_FLICK_STATS;
          }
        }
      } else {
        lastFlickPlayer = null;
        const framePlayers = frame.players;
        if (players.size === 0) {
          for (let index = 0; index < framePlayers.length; index += 1) {
            framePlayers[index]!.flick = EMPTY_FLICK_STATS;
          }
          return;
        }
        for (let index = 0; index < framePlayers.length; index += 1) {
          const player = framePlayers[index]!;
          const playerKey = remoteIdKey(player.player_id);
          const frozen = frozenSnapshots.get(playerKey);
          if (frozen) {
            player.flick = frozen;
          } else {
            const stats = players.get(playerKey);
            if (stats) {
              const snapshot = snapshotFlickStats(stats, playerLabeledSnapshots.get(playerKey));
              frozenSnapshots.set(playerKey, snapshot);
              player.flick = snapshot;
            } else {
              player.flick = EMPTY_FLICK_STATS;
            }
          }
        }
      }
    },
  };
}
