import type { LabeledFloatSums } from "./generated/LabeledFloatSums.ts";
import type { BallThirdEvent } from "./generated/BallThirdEvent.ts";
import type { BallThirdTeamStats } from "./generated/BallThirdTeamStats.ts";
import type { StatLabel } from "./generated/StatLabel.ts";
import type { StatsFrame, MaterializedStatsTimeline } from "./statsTimeline.ts";
import { statsEventPayloads } from "./statsTimeline.ts";
import { addF32, addLabeledFloatSum, f32 } from "./derivationUtils.ts";

interface RawBallThirdStats {
  tracked_time: number;
  team_zero_third_time: number;
  team_one_third_time: number;
  neutral_third_time: number;
  labeled_time: LabeledFloatSums;
}

interface BallThirdState {
  active: boolean;
  fieldThird: string;
}

function defaultRawBallThirdStats(): RawBallThirdStats {
  return {
    tracked_time: 0,
    team_zero_third_time: 0,
    team_one_third_time: 0,
    neutral_third_time: 0,
    labeled_time: { entries: [] },
  };
}

function defaultBallThirdTeamStats(): BallThirdTeamStats {
  return {
    tracked_time: 0,
    defensive_third_time: 0,
    neutral_third_time: 0,
    offensive_third_time: 0,
  };
}

function sortBallThirdEvents(events: readonly BallThirdEvent[]): BallThirdEvent[] {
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

function relativeBallThirdLabel(label: StatLabel, isTeamZero: boolean): StatLabel {
  if (label.key === "field_third" && label.value === "team_zero_third") {
    return { key: "field_third", value: isTeamZero ? "defensive_third" : "offensive_third" };
  }
  if (label.key === "field_third" && label.value === "team_one_third") {
    return { key: "field_third", value: isTeamZero ? "offensive_third" : "defensive_third" };
  }
  return { ...label };
}

const EMPTY_BALL_THIRD_TEAM_STATS: BallThirdTeamStats = defaultBallThirdTeamStats();
const DEFENSIVE_THIRD_LABELS: StatLabel[] = [{ key: "field_third", value: "defensive_third" }];
const NEUTRAL_THIRD_LABELS: StatLabel[] = [{ key: "field_third", value: "neutral_third" }];
const OFFENSIVE_THIRD_LABELS: StatLabel[] = [{ key: "field_third", value: "offensive_third" }];
const CUSTOM_THIRD_LABEL_CACHE = new Map<string, StatLabel[]>();

function relativeBallThirdLabels(fieldThird: string, isTeamZero: boolean): StatLabel[] {
  if (fieldThird === "team_zero_third") {
    return isTeamZero ? DEFENSIVE_THIRD_LABELS : OFFENSIVE_THIRD_LABELS;
  }
  if (fieldThird === "team_one_third") {
    return isTeamZero ? OFFENSIVE_THIRD_LABELS : DEFENSIVE_THIRD_LABELS;
  }
  if (fieldThird === "neutral_third") {
    return NEUTRAL_THIRD_LABELS;
  }
  let cached = CUSTOM_THIRD_LABEL_CACHE.get(fieldThird);
  if (!cached) {
    cached = [{ key: "field_third", value: fieldThird }];
    CUSTOM_THIRD_LABEL_CACHE.set(fieldThird, cached);
  }
  return cached;
}

function buildBallThirdTeamStats(
  raw: RawBallThirdStats,
  isTeamZero: boolean,
  extraFieldThird: string | null,
  extraDt: number,
): BallThirdTeamStats {
  const dt = extraFieldThird !== null && extraDt > 0 ? f32(extraDt) : 0;
  let tracked = raw.tracked_time;
  let defensive = isTeamZero ? raw.team_zero_third_time : raw.team_one_third_time;
  let neutral = raw.neutral_third_time;
  let offensive = isTeamZero ? raw.team_one_third_time : raw.team_zero_third_time;
  const rawEntries = raw.labeled_time.entries;
  const labeled_time: LabeledFloatSums = { entries: [] };

  for (let index = 0; index < rawEntries.length; index += 1) {
    const entry = rawEntries[index]!;
    const labelValue = entry.labels[0]?.value ?? "";
    addLabeledFloatSum(
      labeled_time,
      entry.labels.length === 1 && entry.labels[0]?.key === "field_third"
        ? relativeBallThirdLabels(labelValue, isTeamZero)
        : entry.labels.map((label) => relativeBallThirdLabel(label, isTeamZero)),
      entry.value,
    );
  }

  if (extraFieldThird !== null && dt > 0) {
    tracked = addF32(tracked, dt);
    if (extraFieldThird === "team_zero_third") {
      if (isTeamZero) {
        defensive = addF32(defensive, dt);
      } else {
        offensive = addF32(offensive, dt);
      }
    } else if (extraFieldThird === "team_one_third") {
      if (isTeamZero) {
        offensive = addF32(offensive, dt);
      } else {
        defensive = addF32(defensive, dt);
      }
    } else {
      neutral = addF32(neutral, dt);
    }
    addLabeledFloatSum(labeled_time, relativeBallThirdLabels(extraFieldThird, isTeamZero), dt);
  }

  const stats: BallThirdTeamStats = {
    tracked_time: tracked,
    defensive_third_time: defensive,
    neutral_third_time: neutral,
    offensive_third_time: offensive,
  };
  if (labeled_time.entries.length > 0) {
    stats.labeled_time = labeled_time;
  }
  return stats;
}

function applyBallThirdEvent(state: BallThirdState, event: BallThirdEvent): void {
  state.active = event.active;
  state.fieldThird = event.field_third;
}

function applyBallThirdDuration(
  raw: RawBallThirdStats,
  fieldThird: string,
  duration: number,
): void {
  const dt = f32(duration);
  raw.tracked_time = addF32(raw.tracked_time, dt);
  if (fieldThird === "team_zero_third") {
    raw.team_zero_third_time = addF32(raw.team_zero_third_time, dt);
  } else if (fieldThird === "team_one_third") {
    raw.team_one_third_time = addF32(raw.team_one_third_time, dt);
  } else {
    raw.neutral_third_time = addF32(raw.neutral_third_time, dt);
  }
  addLabeledFloatSum(raw.labeled_time, [{ key: "field_third", value: fieldThird }], dt);
}

export function applyBallThirdEventDerivedStats(
  timeline: MaterializedStatsTimeline,
): MaterializedStatsTimeline {
  const accumulator = createBallThirdEventDerivedStatsAccumulator(timeline);

  for (const frame of timeline.frames) {
    accumulator.applyFrame(frame);
  }

  return timeline;
}

export function createBallThirdEventDerivedStatsAccumulator(timeline: MaterializedStatsTimeline): {
  applyFrame(frame: StatsFrame): void;
} {
  const events = sortBallThirdEvents(statsEventPayloads(timeline, "ball_third"));

  let eventIndex = 0;
  const committedRaw = defaultRawBallThirdStats();
  const state: BallThirdState = {
    active: false,
    fieldThird: "neutral_third",
  };
  let activeEvent: BallThirdEvent | null = null;
  let activeSpanDt = 0;
  let committedDirty = false;
  let committedTeamZero: BallThirdTeamStats = EMPTY_BALL_THIRD_TEAM_STATS;
  let committedTeamOne: BallThirdTeamStats = EMPTY_BALL_THIRD_TEAM_STATS;

  const commitActiveSpan = (): void => {
    if (!state.active) {
      activeSpanDt = 0;
      return;
    }
    const spanDuration = activeEvent?.duration != null ? activeEvent.duration : activeSpanDt;
    if (spanDuration > 0) {
      applyBallThirdDuration(committedRaw, state.fieldThird, spanDuration);
      committedDirty = true;
    }
    activeSpanDt = 0;
  };

  return {
    applyFrame(frame: StatsFrame): void {
      while (eventIndex < events.length && events[eventIndex]!.frame <= frame.frame_number) {
        commitActiveSpan();
        const event = events[eventIndex] as BallThirdEvent;
        activeEvent = event;
        applyBallThirdEvent(state, event);
        eventIndex += 1;
      }

      if (state.active) {
        activeSpanDt = addF32(activeSpanDt, frame.dt);
      }

      if (state.active && activeSpanDt > 0) {
        frame.team_zero.ball_third = buildBallThirdTeamStats(
          committedRaw,
          true,
          state.fieldThird,
          activeSpanDt,
        );
        frame.team_one.ball_third = buildBallThirdTeamStats(
          committedRaw,
          false,
          state.fieldThird,
          activeSpanDt,
        );
      } else {
        if (committedDirty) {
          committedTeamZero = buildBallThirdTeamStats(committedRaw, true, null, 0);
          committedTeamOne = buildBallThirdTeamStats(committedRaw, false, null, 0);
          committedDirty = false;
        }
        frame.team_zero.ball_third = committedTeamZero;
        frame.team_one.ball_third = committedTeamOne;
      }
    },
  };
}
