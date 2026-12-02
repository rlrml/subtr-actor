import type { BallHalfEvent } from "./generated/BallHalfEvent.ts";
import type { BallThirdEvent } from "./generated/BallThirdEvent.ts";
import type { LabeledFloatSums } from "./generated/LabeledFloatSums.ts";
import type { PossessionEvent } from "./generated/PossessionEvent.ts";
import type { PossessionTeamStats } from "./generated/PossessionTeamStats.ts";
import type { StatLabel } from "./generated/StatLabel.ts";
import type { StatsFrame, MaterializedStatsTimeline } from "./statsTimeline.ts";
import { statsEventPayloads } from "./statsTimeline.ts";
import { addF32, addLabeledFloatSum, f32 } from "./derivationUtils.ts";

interface RawPossessionStats {
  tracked_time: number;
  team_zero_time: number;
  team_one_time: number;
  neutral_time: number;
  labeled_time: LabeledFloatSums;
}

interface PossessionState {
  active: boolean;
  possessionState: string;
  fieldThird: string | null;
  fieldHalf: string | null;
}

function defaultRawPossessionStats(): RawPossessionStats {
  return {
    tracked_time: 0,
    team_zero_time: 0,
    team_one_time: 0,
    neutral_time: 0,
    labeled_time: { entries: [] },
  };
}

function defaultPossessionTeamStats(): PossessionTeamStats {
  return {
    tracked_time: 0,
    possession_time: 0,
    opponent_possession_time: 0,
    neutral_time: 0,
  };
}

function sortByFrameTime<T extends { frame: number; time: number }>(events: readonly T[]): T[] {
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

function sortPossessionEvents(events: readonly PossessionEvent[]): PossessionEvent[] {
  return sortByFrameTime(events);
}

function relativePossessionLabel(label: StatLabel, isTeamZero: boolean): StatLabel {
  if (label.key === "possession_state" && label.value === "team_zero") {
    return { key: "possession_state", value: isTeamZero ? "own" : "opponent" };
  }
  if (label.key === "possession_state" && label.value === "team_one") {
    return { key: "possession_state", value: isTeamZero ? "opponent" : "own" };
  }
  if (label.key === "field_third" && label.value === "team_zero_third") {
    return { key: "field_third", value: isTeamZero ? "defensive_third" : "offensive_third" };
  }
  if (label.key === "field_third" && label.value === "team_one_third") {
    return { key: "field_third", value: isTeamZero ? "offensive_third" : "defensive_third" };
  }
  if (label.key === "field_half" && label.value === "team_zero_side") {
    return { key: "field_half", value: isTeamZero ? "defensive_half" : "offensive_half" };
  }
  if (label.key === "field_half" && label.value === "team_one_side") {
    return { key: "field_half", value: isTeamZero ? "offensive_half" : "defensive_half" };
  }
  return { ...label };
}

function possessionTeamStats(raw: RawPossessionStats, isTeamZero: boolean): PossessionTeamStats {
  const labeled_time: LabeledFloatSums = { entries: [] };
  for (const entry of raw.labeled_time.entries) {
    addLabeledFloatSum(
      labeled_time,
      entry.labels.map((label) => relativePossessionLabel(label, isTeamZero)),
      entry.value,
    );
  }
  const stats: PossessionTeamStats = {
    tracked_time: raw.tracked_time,
    possession_time: isTeamZero ? raw.team_zero_time : raw.team_one_time,
    opponent_possession_time: isTeamZero ? raw.team_one_time : raw.team_zero_time,
    neutral_time: raw.neutral_time,
  };
  if (labeled_time.entries.length > 0) {
    stats.labeled_time = labeled_time;
  }
  return stats;
}

function applyPossessionEvent(state: PossessionState, event: PossessionEvent): void {
  state.active = event.active;
  state.possessionState = event.possession_state;
}

function accumulatePossessionFrame(
  raw: RawPossessionStats,
  state: PossessionState,
  frame: StatsFrame,
): void {
  if (!state.active || !frame.is_live_play) {
    return;
  }

  const dt = f32(frame.dt);
  raw.tracked_time = addF32(raw.tracked_time, dt);
  if (state.possessionState === "team_zero") {
    raw.team_zero_time = addF32(raw.team_zero_time, dt);
  } else if (state.possessionState === "team_one") {
    raw.team_one_time = addF32(raw.team_one_time, dt);
  } else {
    raw.neutral_time = addF32(raw.neutral_time, dt);
  }

  const labels: StatLabel[] = [{ key: "possession_state", value: state.possessionState }];
  if (state.fieldThird != null) {
    labels.push({ key: "field_third", value: state.fieldThird });
  }
  if (state.fieldHalf != null) {
    labels.push({ key: "field_half", value: state.fieldHalf });
  }
  addLabeledFloatSum(raw.labeled_time, labels, dt);
}

function assignPossessionStats(
  target: PossessionTeamStats,
  source: PossessionTeamStats | undefined,
): void {
  const resolved = source ?? defaultPossessionTeamStats();
  Object.assign(target, resolved);
  if (!resolved.labeled_time?.entries.length) {
    delete target.labeled_time;
  }
}

export function applyPossessionEventDerivedStats(
  timeline: MaterializedStatsTimeline,
): MaterializedStatsTimeline {
  const accumulator = createPossessionEventDerivedStatsAccumulator(timeline);

  for (const frame of timeline.frames) {
    accumulator.applyFrame(frame);
  }

  return timeline;
}

export function createPossessionEventDerivedStatsAccumulator(timeline: MaterializedStatsTimeline): {
  applyFrame(frame: StatsFrame): void;
} {
  const events = sortPossessionEvents(statsEventPayloads(timeline, "possession"));
  // The ball's third/half come from the canonical ball_third / ball_half
  // streams, joined with possession per frame — possession events carry no zone.
  const ballThirdEvents = sortByFrameTime(statsEventPayloads(timeline, "ball_third"));
  const ballHalfEvents = sortByFrameTime(statsEventPayloads(timeline, "ball_half"));

  let eventIndex = 0;
  let currentEvent: PossessionEvent | null = null;
  let ballThirdIndex = 0;
  let ballHalfIndex = 0;
  const raw = defaultRawPossessionStats();
  const state: PossessionState = {
    active: false,
    possessionState: "neutral",
    fieldThird: null,
    fieldHalf: null,
  };

  return {
    applyFrame(frame: StatsFrame): void {
      while (eventIndex < events.length) {
        const nextEvent = events[eventIndex]!;
        if (nextEvent.frame > frame.frame_number) {
          break;
        }
        // Adjacent resolved possession segments share their boundary frame
        // (`prev.end_frame === next.frame`), and Rust's
        // `drain_possession_buffer_through(segment.end_frame, ...)` attributes
        // that boundary frame to the ending segment rather than the next one.
        if (
          currentEvent?.active &&
          currentEvent.end_frame != null &&
          frame.frame_number <= currentEvent.end_frame
        ) {
          break;
        }
        currentEvent = nextEvent;
        applyPossessionEvent(state, nextEvent);
        eventIndex += 1;
      }
      if (
        currentEvent?.active &&
        currentEvent.end_frame != null &&
        frame.frame_number > currentEvent.end_frame
      ) {
        state.active = frame.is_live_play;
        state.possessionState = "neutral";
      }
      while (
        ballThirdIndex < ballThirdEvents.length &&
        ballThirdEvents[ballThirdIndex]!.frame <= frame.frame_number
      ) {
        const event = ballThirdEvents[ballThirdIndex] as BallThirdEvent;
        state.fieldThird = event.active ? event.field_third : null;
        ballThirdIndex += 1;
      }
      while (
        ballHalfIndex < ballHalfEvents.length &&
        ballHalfEvents[ballHalfIndex]!.frame <= frame.frame_number
      ) {
        const event = ballHalfEvents[ballHalfIndex] as BallHalfEvent;
        state.fieldHalf = event.active ? event.field_half : null;
        ballHalfIndex += 1;
      }

      accumulatePossessionFrame(raw, state, frame);
      assignPossessionStats(frame.team_zero.possession, possessionTeamStats(raw, true));
      assignPossessionStats(frame.team_one.possession, possessionTeamStats(raw, false));
    },
  };
}
