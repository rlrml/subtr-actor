import type { LabeledFloatSums } from "./generated/LabeledFloatSums.ts";
import type { BallThirdEvent } from "./generated/BallThirdEvent.ts";
import type { BallThirdTeamStats } from "./generated/BallThirdTeamStats.ts";
import type { StatLabel } from "./generated/StatLabel.ts";
import type { StatsFrame, MaterializedStatsTimeline } from "./statsTimeline.ts";
import { statsEventPayloads } from "./statsTimeline.ts";
import { addF32, addLabeledFloatSum, cloneLabeledFloatSums, f32 } from "./derivationUtils.ts";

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

function ballThirdTeamStats(raw: RawBallThirdStats, isTeamZero: boolean): BallThirdTeamStats {
  const labeled_time: LabeledFloatSums = { entries: [] };
  for (const entry of raw.labeled_time.entries) {
    addLabeledFloatSum(
      labeled_time,
      entry.labels.map((label) => relativeBallThirdLabel(label, isTeamZero)),
      entry.value,
    );
  }
  const stats: BallThirdTeamStats = {
    tracked_time: raw.tracked_time,
    defensive_third_time: isTeamZero ? raw.team_zero_third_time : raw.team_one_third_time,
    neutral_third_time: raw.neutral_third_time,
    offensive_third_time: isTeamZero ? raw.team_one_third_time : raw.team_zero_third_time,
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

function cloneRawBallThirdStats(source: RawBallThirdStats): RawBallThirdStats {
  return {
    ...source,
    labeled_time: cloneLabeledFloatSums(source.labeled_time),
  };
}

function assignBallThirdStats(
  target: BallThirdTeamStats,
  source: BallThirdTeamStats | undefined,
): void {
  const resolved = source ?? defaultBallThirdTeamStats();
  Object.assign(target, resolved);
  if (!resolved.labeled_time?.entries.length) {
    delete target.labeled_time;
  }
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

  const commitActiveSpan = (): void => {
    if (!state.active) {
      activeSpanDt = 0;
      return;
    }
    const spanDuration = activeEvent?.duration != null ? activeEvent.duration : activeSpanDt;
    if (spanDuration > 0) {
      applyBallThirdDuration(committedRaw, state.fieldThird, spanDuration);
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

      const snapshotRaw =
        state.active && activeSpanDt > 0 ? cloneRawBallThirdStats(committedRaw) : committedRaw;
      if (state.active && activeSpanDt > 0) {
        applyBallThirdDuration(snapshotRaw, state.fieldThird, activeSpanDt);
      }
      assignBallThirdStats(frame.team_zero.ball_third, ballThirdTeamStats(snapshotRaw, true));
      assignBallThirdStats(frame.team_one.ball_third, ballThirdTeamStats(snapshotRaw, false));
    },
  };
}
