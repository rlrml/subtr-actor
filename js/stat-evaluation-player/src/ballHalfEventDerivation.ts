import type { LabeledFloatSums } from "./generated/LabeledFloatSums.ts";
import type { BallHalfEvent } from "./generated/BallHalfEvent.ts";
import type { BallHalfTeamStats } from "./generated/BallHalfTeamStats.ts";
import type { StatLabel } from "./generated/StatLabel.ts";
import type { StatsFrame, MaterializedStatsTimeline } from "./statsTimeline.ts";
import { statsEventPayloads } from "./statsTimeline.ts";
import { addF32, addLabeledFloatSum, f32 } from "./derivationUtils.ts";

interface RawBallHalfStats {
  tracked_time: number;
  team_zero_side_time: number;
  team_one_side_time: number;
  neutral_time: number;
  labeled_time: LabeledFloatSums;
}

interface BallHalfState {
  active: boolean;
  fieldHalf: string;
}

function defaultRawBallHalfStats(): RawBallHalfStats {
  return {
    tracked_time: 0,
    team_zero_side_time: 0,
    team_one_side_time: 0,
    neutral_time: 0,
    labeled_time: { entries: [] },
  };
}

function defaultBallHalfTeamStats(): BallHalfTeamStats {
  return {
    tracked_time: 0,
    defensive_half_time: 0,
    offensive_half_time: 0,
    neutral_time: 0,
  };
}

function sortBallHalfEvents(events: readonly BallHalfEvent[]): BallHalfEvent[] {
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

function relativeBallHalfLabel(label: StatLabel, isTeamZero: boolean): StatLabel {
  if (label.key === "field_half" && label.value === "team_zero_side") {
    return { key: "field_half", value: isTeamZero ? "defensive_half" : "offensive_half" };
  }
  if (label.key === "field_half" && label.value === "team_one_side") {
    return { key: "field_half", value: isTeamZero ? "offensive_half" : "defensive_half" };
  }
  return { ...label };
}

const EMPTY_BALL_HALF_TEAM_STATS: BallHalfTeamStats = defaultBallHalfTeamStats();
const DEFENSIVE_HALF_LABELS: StatLabel[] = [{ key: "field_half", value: "defensive_half" }];
const OFFENSIVE_HALF_LABELS: StatLabel[] = [{ key: "field_half", value: "offensive_half" }];
const NEUTRAL_HALF_LABELS: StatLabel[] = [{ key: "field_half", value: "neutral" }];
const CUSTOM_HALF_LABEL_CACHE = new Map<string, StatLabel[]>();

function relativeBallHalfLabels(fieldHalf: string, isTeamZero: boolean): StatLabel[] {
  if (fieldHalf === "team_zero_side") {
    return isTeamZero ? DEFENSIVE_HALF_LABELS : OFFENSIVE_HALF_LABELS;
  }
  if (fieldHalf === "team_one_side") {
    return isTeamZero ? OFFENSIVE_HALF_LABELS : DEFENSIVE_HALF_LABELS;
  }
  if (fieldHalf === "neutral") {
    return NEUTRAL_HALF_LABELS;
  }
  let cached = CUSTOM_HALF_LABEL_CACHE.get(fieldHalf);
  if (!cached) {
    cached = [{ key: "field_half", value: fieldHalf }];
    CUSTOM_HALF_LABEL_CACHE.set(fieldHalf, cached);
  }
  return cached;
}

function buildBallHalfTeamStats(
  raw: RawBallHalfStats,
  isTeamZero: boolean,
  extraFieldHalf: string | null,
  extraDt: number,
): BallHalfTeamStats {
  const dt = extraFieldHalf !== null && extraDt > 0 ? f32(extraDt) : 0;
  let tracked = raw.tracked_time;
  let defensive = isTeamZero ? raw.team_zero_side_time : raw.team_one_side_time;
  let offensive = isTeamZero ? raw.team_one_side_time : raw.team_zero_side_time;
  let neutral = raw.neutral_time;
  const rawEntries = raw.labeled_time.entries;
  const labeled_time: LabeledFloatSums = { entries: [] };

  for (let index = 0; index < rawEntries.length; index += 1) {
    const entry = rawEntries[index]!;
    const labelValue = entry.labels[0]?.value ?? "";
    addLabeledFloatSum(
      labeled_time,
      entry.labels.length === 1 && entry.labels[0]?.key === "field_half"
        ? relativeBallHalfLabels(labelValue, isTeamZero)
        : entry.labels.map((label) => relativeBallHalfLabel(label, isTeamZero)),
      entry.value,
    );
  }

  if (extraFieldHalf !== null && dt > 0) {
    tracked = addF32(tracked, dt);
    if (extraFieldHalf === "team_zero_side") {
      if (isTeamZero) {
        defensive = addF32(defensive, dt);
      } else {
        offensive = addF32(offensive, dt);
      }
    } else if (extraFieldHalf === "team_one_side") {
      if (isTeamZero) {
        offensive = addF32(offensive, dt);
      } else {
        defensive = addF32(defensive, dt);
      }
    } else {
      neutral = addF32(neutral, dt);
    }
    addLabeledFloatSum(labeled_time, relativeBallHalfLabels(extraFieldHalf, isTeamZero), dt);
  }

  const stats: BallHalfTeamStats = {
    tracked_time: tracked,
    defensive_half_time: defensive,
    offensive_half_time: offensive,
    neutral_time: neutral,
  };
  if (labeled_time.entries.length > 0) {
    stats.labeled_time = labeled_time;
  }
  return stats;
}

function applyBallHalfEvent(state: BallHalfState, event: BallHalfEvent): void {
  state.active = event.active;
  state.fieldHalf = event.field_half;
}

function applyBallHalfDuration(raw: RawBallHalfStats, fieldHalf: string, duration: number): void {
  const dt = f32(duration);
  raw.tracked_time = addF32(raw.tracked_time, dt);
  if (fieldHalf === "team_zero_side") {
    raw.team_zero_side_time = addF32(raw.team_zero_side_time, dt);
  } else if (fieldHalf === "team_one_side") {
    raw.team_one_side_time = addF32(raw.team_one_side_time, dt);
  } else {
    raw.neutral_time = addF32(raw.neutral_time, dt);
  }
  addLabeledFloatSum(raw.labeled_time, [{ key: "field_half", value: fieldHalf }], dt);
}

export function applyBallHalfEventDerivedStats(
  timeline: MaterializedStatsTimeline,
): MaterializedStatsTimeline {
  const accumulator = createBallHalfEventDerivedStatsAccumulator(timeline);

  for (const frame of timeline.frames) {
    accumulator.applyFrame(frame);
  }

  return timeline;
}

export function createBallHalfEventDerivedStatsAccumulator(timeline: MaterializedStatsTimeline): {
  applyFrame(frame: StatsFrame): void;
} {
  const events = sortBallHalfEvents(statsEventPayloads(timeline, "ball_half"));

  let eventIndex = 0;
  const committedRaw = defaultRawBallHalfStats();
  const state: BallHalfState = {
    active: false,
    fieldHalf: "neutral",
  };
  let activeEvent: BallHalfEvent | null = null;
  let activeSpanDt = 0;
  let committedDirty = false;
  let committedTeamZero: BallHalfTeamStats = EMPTY_BALL_HALF_TEAM_STATS;
  let committedTeamOne: BallHalfTeamStats = EMPTY_BALL_HALF_TEAM_STATS;

  const commitActiveSpan = (): void => {
    if (!state.active) {
      activeSpanDt = 0;
      return;
    }
    const spanDuration = activeEvent?.duration != null ? activeEvent.duration : activeSpanDt;
    if (spanDuration > 0) {
      applyBallHalfDuration(committedRaw, state.fieldHalf, spanDuration);
      committedDirty = true;
    }
    activeSpanDt = 0;
  };

  return {
    applyFrame(frame: StatsFrame): void {
      while (eventIndex < events.length && events[eventIndex]!.frame <= frame.frame_number) {
        commitActiveSpan();
        const event = events[eventIndex] as BallHalfEvent;
        activeEvent = event;
        applyBallHalfEvent(state, event);
        eventIndex += 1;
      }

      if (state.active) {
        activeSpanDt = addF32(activeSpanDt, frame.dt);
      }

      if (state.active && activeSpanDt > 0) {
        frame.team_zero.ball_half = buildBallHalfTeamStats(
          committedRaw,
          true,
          state.fieldHalf,
          activeSpanDt,
        );
        frame.team_one.ball_half = buildBallHalfTeamStats(
          committedRaw,
          false,
          state.fieldHalf,
          activeSpanDt,
        );
      } else {
        if (committedDirty) {
          committedTeamZero = buildBallHalfTeamStats(committedRaw, true, null, 0);
          committedTeamOne = buildBallHalfTeamStats(committedRaw, false, null, 0);
          committedDirty = false;
        }
        frame.team_zero.ball_half = committedTeamZero;
        frame.team_one.ball_half = committedTeamOne;
      }
    },
  };
}
