import type { LabeledCounts } from "./generated/LabeledCounts.ts";
import type { TouchBallMovement } from "./generated/TouchBallMovement.ts";
import type { TouchStats } from "./generated/TouchStats.ts";
import type { TouchClassificationEvent } from "./generated/TouchClassificationEvent.ts";
import type { StatsFrame, MaterializedStatsTimeline } from "./statsTimeline.ts";
import { statsEventPayloads } from "./statsTimeline.ts";
import {
  addF32,
  cloneLabeledCounts,
  compareStatLabels,
  incrementLabeledCounts,
  remoteIdKey,
  sortStatLabels,
  subF32,
} from "./derivationUtils.ts";

const TOUCH_KINDS = ["control", "hard_hit", "medium_hit"] as const;
const TOUCH_HEIGHT_BANDS = ["ground", "high_air", "low_air"] as const;
const TOUCH_SURFACES = ["air", "ground", "wall"] as const;
const TOUCH_DODGE_STATES = ["dodge", "no_dodge"] as const;
const TOUCH_ACTIONS = ["shot", "save", "clear", "boom", "pass"] as const;
const TOUCH_POSSESSIONS = ["control", "advance"] as const;
const TOUCH_RECEPTIONS = ["first_touch", "continuation"] as const;

const VALID_TOUCH_ACTIONS = new Set<string>(TOUCH_ACTIONS);
const VALID_TOUCH_POSSESSIONS = new Set<string>(TOUCH_POSSESSIONS);

interface TouchAccumulator {
  stats: TouchStats;
  labeledCountsVersion: number;
  labeledCountsSnapshot: TouchStats["labeled_touch_counts"];
  labeledActionCountsSnapshot: TouchStats["labeled_action_counts"];
  labeledPossessionCountsSnapshot: TouchStats["labeled_possession_counts"];
  touchCountsByRoleSnapshot: TouchStats["touch_counts_by_role"];
  touchCountsByPlayDepthSnapshot: TouchStats["touch_counts_by_play_depth"];
  labeledCountsSnapshotVersion: number;
}

interface TouchMovementCredit {
  player: TouchClassificationEvent["player"];
  movement: TouchBallMovement;
}

function emptyLabeledTouchCounts(): LabeledCounts {
  return {
    entries: TOUCH_DODGE_STATES.flatMap((dodgeState) =>
      TOUCH_HEIGHT_BANDS.flatMap((heightBand) =>
        TOUCH_KINDS.flatMap((kind) =>
          TOUCH_SURFACES.map((surface) => ({
            labels: sortStatLabels([
              { key: "dodge_state", value: dodgeState },
              { key: "height_band", value: heightBand },
              { key: "kind", value: kind },
              { key: "surface", value: surface },
            ]),
            count: 0,
          })),
        ),
      ),
    ).sort((left, right) => compareStatLabels(left.labels, right.labels)),
  };
}

function emptyCompleteAxisReceptionCounts(
  key: "action" | "possession",
  values: readonly string[],
): LabeledCounts {
  return {
    entries: values
      .flatMap((value) =>
        TOUCH_RECEPTIONS.map((reception) => ({
          labels: sortStatLabels([
            { key, value },
            { key: "reception", value: reception },
          ]),
          count: 0,
        })),
      )
      .sort((left, right) => compareStatLabels(left.labels, right.labels)),
  };
}

function defaultTouchStats(): TouchStats {
  return {
    touch_count: 0,
    control_touch_count: 0,
    medium_hit_count: 0,
    hard_hit_count: 0,
    aerial_touch_count: 0,
    high_aerial_touch_count: 0,
    wall_touch_count: 0,
    first_touch_count: 0,
    is_last_touch: false,
    last_touch_time: null,
    last_touch_frame: null,
    time_since_last_touch: null,
    frames_since_last_touch: null,
    last_ball_speed_change: null,
    max_ball_speed_change: 0,
    cumulative_ball_speed_change: 0,
    total_ball_travel_distance: 0,
    total_ball_advance_distance: 0,
    total_ball_retreat_distance: 0,
    labeled_touch_counts: emptyLabeledTouchCounts(),
    labeled_action_counts: emptyCompleteAxisReceptionCounts("action", TOUCH_ACTIONS),
    labeled_possession_counts: emptyCompleteAxisReceptionCounts("possession", TOUCH_POSSESSIONS),
  };
}

const DEFAULT_TOUCH_STATS = defaultTouchStats();

function createTouchAccumulator(): TouchAccumulator {
  return {
    stats: defaultTouchStats(),
    labeledCountsVersion: 0,
    labeledCountsSnapshot: undefined,
    labeledActionCountsSnapshot: undefined,
    labeledPossessionCountsSnapshot: undefined,
    touchCountsByRoleSnapshot: undefined,
    touchCountsByPlayDepthSnapshot: undefined,
    labeledCountsSnapshotVersion: -1,
  };
}

function sortBySample<
  T extends { time: number; frame: number; sample_time?: number; sample_frame?: number },
>(events: readonly T[]): T[] {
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

function touchTagValue(event: TouchClassificationEvent, group: string): string | null {
  return event.tags?.find((tag) => tag.group === group)?.value ?? null;
}

function applyTouchClassificationEvent(
  accumulator: TouchAccumulator,
  event: TouchClassificationEvent,
  frame: StatsFrame,
): void {
  const kind = touchTagValue(event, "kind") ?? "control";
  const heightBand = touchTagValue(event, "height_band") ?? "ground";
  const surface = touchTagValue(event, "surface") ?? "ground";
  const dodgeState = touchTagValue(event, "dodge_state") ?? "no_dodge";
  const action = touchTagValue(event, "action");
  const possession = touchTagValue(event, "possession");
  const isFirstTouch = touchTagValue(event, "reception") === "first_touch";
  const reception = isFirstTouch ? "first_touch" : "continuation";

  const stats = accumulator.stats;
  stats.touch_count += 1;
  if (kind === "control") {
    stats.control_touch_count += 1;
  } else if (kind === "medium_hit") {
    stats.medium_hit_count += 1;
  } else if (kind === "hard_hit") {
    stats.hard_hit_count += 1;
  }

  if (heightBand === "low_air") {
    stats.aerial_touch_count += 1;
  } else if (heightBand === "high_air") {
    stats.aerial_touch_count += 1;
    stats.high_aerial_touch_count += 1;
  }
  if (surface === "wall") {
    stats.wall_touch_count += 1;
  }
  if (isFirstTouch) {
    stats.first_touch_count += 1;
  }

  stats.labeled_touch_counts ??= emptyLabeledTouchCounts();
  incrementLabeledCounts(stats.labeled_touch_counts, [
    { key: "kind", value: kind },
    { key: "height_band", value: heightBand },
    { key: "surface", value: surface },
    { key: "dodge_state", value: dodgeState },
  ]);

  if (action && VALID_TOUCH_ACTIONS.has(action)) {
    stats.labeled_action_counts ??= emptyCompleteAxisReceptionCounts("action", TOUCH_ACTIONS);
    incrementLabeledCounts(stats.labeled_action_counts, [
      { key: "action", value: action },
      { key: "reception", value: reception },
    ]);
  }

  if (possession && VALID_TOUCH_POSSESSIONS.has(possession)) {
    stats.labeled_possession_counts ??= emptyCompleteAxisReceptionCounts(
      "possession",
      TOUCH_POSSESSIONS,
    );
    incrementLabeledCounts(stats.labeled_possession_counts, [
      { key: "possession", value: possession },
      { key: "reception", value: reception },
    ]);
  }

  stats.touch_counts_by_role ??= { entries: [] };
  incrementLabeledCounts(stats.touch_counts_by_role, [
    { key: "role", value: event.role ?? "unknown" },
  ]);

  stats.touch_counts_by_play_depth ??= { entries: [] };
  incrementLabeledCounts(stats.touch_counts_by_play_depth, [
    { key: "play_depth", value: event.play_depth ?? "unknown" },
  ]);

  accumulator.labeledCountsVersion += 1;
  stats.last_touch_time = event.time;
  stats.last_touch_frame = event.frame;
  stats.time_since_last_touch = Math.max(0, subF32(frame.time, event.time));
  stats.frames_since_last_touch = Math.max(0, frame.frame_number - event.frame);
  stats.last_ball_speed_change = event.ball_speed_change;
  stats.max_ball_speed_change = Math.max(stats.max_ball_speed_change, event.ball_speed_change);
  stats.cumulative_ball_speed_change = addF32(
    stats.cumulative_ball_speed_change,
    event.ball_speed_change,
  );
}

function syncLabeledSnapshots(accumulator: TouchAccumulator): void {
  if (accumulator.labeledCountsSnapshotVersion === accumulator.labeledCountsVersion) {
    return;
  }
  const { stats } = accumulator;
  accumulator.labeledCountsSnapshot = stats.labeled_touch_counts
    ? cloneLabeledCounts(stats.labeled_touch_counts)
    : undefined;
  accumulator.labeledActionCountsSnapshot = stats.labeled_action_counts
    ? cloneLabeledCounts(stats.labeled_action_counts)
    : undefined;
  accumulator.labeledPossessionCountsSnapshot = stats.labeled_possession_counts
    ? cloneLabeledCounts(stats.labeled_possession_counts)
    : undefined;
  accumulator.touchCountsByRoleSnapshot =
    stats.touch_counts_by_role && stats.touch_counts_by_role.entries.length > 0
      ? cloneLabeledCounts(stats.touch_counts_by_role)
      : undefined;
  accumulator.touchCountsByPlayDepthSnapshot =
    stats.touch_counts_by_play_depth && stats.touch_counts_by_play_depth.entries.length > 0
      ? cloneLabeledCounts(stats.touch_counts_by_play_depth)
      : undefined;
  accumulator.labeledCountsSnapshotVersion = accumulator.labeledCountsVersion;
}

const EMPTY_TOUCH_STATS: TouchStats = { ...DEFAULT_TOUCH_STATS };

function buildTouchStats(source: TouchAccumulator): TouchStats {
  syncLabeledSnapshots(source);
  const result: TouchStats = {
    ...source.stats,
    labeled_touch_counts: source.labeledCountsSnapshot,
    labeled_action_counts: source.labeledActionCountsSnapshot,
    labeled_possession_counts: source.labeledPossessionCountsSnapshot,
  };
  if (source.touchCountsByRoleSnapshot) {
    result.touch_counts_by_role = source.touchCountsByRoleSnapshot;
  } else {
    delete result.touch_counts_by_role;
  }
  if (source.touchCountsByPlayDepthSnapshot) {
    result.touch_counts_by_play_depth = source.touchCountsByPlayDepthSnapshot;
  } else {
    delete result.touch_counts_by_play_depth;
  }
  return result;
}

export function applyTouchEventDerivedStats(
  timeline: MaterializedStatsTimeline,
): MaterializedStatsTimeline {
  const accumulator = createTouchEventDerivedStatsAccumulator(timeline);

  for (const frame of timeline.frames) {
    accumulator.applyFrame(frame);
  }

  return timeline;
}

export function createTouchEventDerivedStatsAccumulator(timeline: MaterializedStatsTimeline): {
  applyFrame(frame: StatsFrame): void;
} {
  const touchEvents = sortBySample(statsEventPayloads(timeline, "touch"));
  const movementEvents = touchEvents
    .flatMap((event): TouchMovementCredit[] =>
      event.ball_movement ? [{ player: event.player, movement: event.ball_movement }] : [],
    )
    .sort((left, right) => {
      if (left.movement.end_frame !== right.movement.end_frame) {
        return left.movement.end_frame - right.movement.end_frame;
      }
      return left.movement.end_time - right.movement.end_time;
    });

  let touchEventIndex = 0;
  let movementEventIndex = 0;
  let currentLastTouchPlayerKey: string | null = null;
  const players = new Map<string, TouchAccumulator>();

  return {
    applyFrame(frame: StatsFrame): void {
      if (!frame.is_live_play) {
        currentLastTouchPlayerKey = null;
      } else {
        for (const accumulator of players.values()) {
          const stats = accumulator.stats;
          stats.is_last_touch = false;
          if (stats.last_touch_time != null) {
            stats.time_since_last_touch = Math.max(0, subF32(frame.time, stats.last_touch_time));
          }
          if (stats.last_touch_frame != null) {
            stats.frames_since_last_touch = Math.max(
              0,
              frame.frame_number - stats.last_touch_frame,
            );
          }
        }

        while (
          touchEventIndex < touchEvents.length &&
          (touchEvents[touchEventIndex]!.sample_frame ?? touchEvents[touchEventIndex]!.frame) <=
            frame.frame_number
        ) {
          const event = touchEvents[touchEventIndex] as TouchClassificationEvent;
          const playerKey = remoteIdKey(event.player);
          const accumulator = players.get(playerKey) ?? createTouchAccumulator();
          players.set(playerKey, accumulator);
          applyTouchClassificationEvent(accumulator, event, frame);
          currentLastTouchPlayerKey = playerKey;
          touchEventIndex += 1;
        }

        if (currentLastTouchPlayerKey != null) {
          const accumulator = players.get(currentLastTouchPlayerKey);
          if (accumulator) {
            accumulator.stats.is_last_touch = true;
          }
        }
      }

      while (
        movementEventIndex < movementEvents.length &&
        movementEvents[movementEventIndex]!.movement.end_frame <= frame.frame_number
      ) {
        const event = movementEvents[movementEventIndex] as TouchMovementCredit;
        const playerKey = remoteIdKey(event.player);
        const accumulator = players.get(playerKey) ?? createTouchAccumulator();
        players.set(playerKey, accumulator);
        const stats = accumulator.stats;
        stats.total_ball_travel_distance = addF32(
          stats.total_ball_travel_distance,
          event.movement.travel_distance,
        );
        stats.total_ball_advance_distance = addF32(
          stats.total_ball_advance_distance,
          event.movement.advance_distance,
        );
        stats.total_ball_retreat_distance = addF32(
          stats.total_ball_retreat_distance,
          event.movement.retreat_distance,
        );
        movementEventIndex += 1;
      }

      const framePlayers = frame.players;
      if (players.size === 0) {
        for (let index = 0; index < framePlayers.length; index += 1) {
          framePlayers[index]!.touch = EMPTY_TOUCH_STATS;
        }
        return;
      }
      for (let index = 0; index < framePlayers.length; index += 1) {
        const player = framePlayers[index]!;
        const acc = players.get(remoteIdKey(player.player_id));
        player.touch = acc ? buildTouchStats(acc) : EMPTY_TOUCH_STATS;
      }
    },
  };
}
