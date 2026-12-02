import type { LabeledFloatSums } from "./generated/LabeledFloatSums.ts";
import type { BallHalfEvent } from "./generated/BallHalfEvent.ts";
import type { BallHalfTeamStats } from "./generated/BallHalfTeamStats.ts";
import type { StatLabel } from "./generated/StatLabel.ts";
import type { StatsFrame, MaterializedStatsTimeline } from "./statsTimeline.ts";
import { statsEventPayloads } from "./statsTimeline.ts";
import { addF32, addLabeledFloatSum, cloneLabeledFloatSums, f32 } from "./derivationUtils.ts";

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

function ballHalfTeamStats(raw: RawBallHalfStats, isTeamZero: boolean): BallHalfTeamStats {
  const labeled_time: LabeledFloatSums = { entries: [] };
  for (const entry of raw.labeled_time.entries) {
    addLabeledFloatSum(
      labeled_time,
      entry.labels.map((label) => relativeBallHalfLabel(label, isTeamZero)),
      entry.value,
    );
  }
  const stats: BallHalfTeamStats = {
    tracked_time: raw.tracked_time,
    defensive_half_time: isTeamZero ? raw.team_zero_side_time : raw.team_one_side_time,
    offensive_half_time: isTeamZero ? raw.team_one_side_time : raw.team_zero_side_time,
    neutral_time: raw.neutral_time,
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

function cloneRawBallHalfStats(source: RawBallHalfStats): RawBallHalfStats {
  return {
    ...source,
    labeled_time: cloneLabeledFloatSums(source.labeled_time),
  };
}

function assignBallHalfStats(
  target: BallHalfTeamStats,
  source: BallHalfTeamStats | undefined,
): void {
  const resolved = source ?? defaultBallHalfTeamStats();
  Object.assign(target, resolved);
  if (!resolved.labeled_time?.entries.length) {
    delete target.labeled_time;
  }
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

  const commitActiveSpan = (): void => {
    if (!state.active) {
      activeSpanDt = 0;
      return;
    }
    const spanDuration = activeEvent?.duration != null ? activeEvent.duration : activeSpanDt;
    if (spanDuration > 0) {
      applyBallHalfDuration(committedRaw, state.fieldHalf, spanDuration);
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

      const snapshotRaw =
        state.active && activeSpanDt > 0 ? cloneRawBallHalfStats(committedRaw) : committedRaw;
      if (state.active && activeSpanDt > 0) {
        applyBallHalfDuration(snapshotRaw, state.fieldHalf, activeSpanDt);
      }
      assignBallHalfStats(frame.team_zero.ball_half, ballHalfTeamStats(snapshotRaw, true));
      assignBallHalfStats(frame.team_one.ball_half, ballHalfTeamStats(snapshotRaw, false));
    },
  };
}
