import type { BallHalfEvent } from "./generated/BallHalfEvent.ts";
import type { BallThirdEvent } from "./generated/BallThirdEvent.ts";
import type { TerritorialPressureEvent } from "./generated/TerritorialPressureEvent.ts";
import type { TerritorialPressureTeamStats } from "./generated/TerritorialPressureTeamStats.ts";
import type { StatsFrame, MaterializedStatsTimeline } from "./statsTimeline.ts";
import { statsEventPayloads } from "./statsTimeline.ts";
import { addF32, f32 } from "./derivationUtils.ts";

interface InFlightSession {
  event: TerritorialPressureEvent;
  duration: number;
  offensive_half_time: number;
  offensive_third_time: number;
  established: boolean;
}

function defaultTerritorialPressureTeamStats(): TerritorialPressureTeamStats {
  return {
    tracked_time: 0,
    session_count: 0,
    opponent_session_count: 0,
    session_time: 0,
    opponent_session_time: 0,
    offensive_half_time: 0,
    offensive_third_time: 0,
    longest_session_time: 0,
    opponent_longest_session_time: 0,
    average_session_time: 0,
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

function sortTerritorialPressureEvents(
  events: readonly TerritorialPressureEvent[],
): TerritorialPressureEvent[] {
  return events
    .map((event, index) => ({ event, index }))
    .sort((left, right) => {
      if (left.event.start_frame !== right.event.start_frame) {
        return left.event.start_frame - right.event.start_frame;
      }
      if (left.event.end_frame !== right.event.end_frame) {
        return left.event.end_frame - right.event.end_frame;
      }
      if (left.event.end_time !== right.event.end_time) {
        return left.event.end_time - right.event.end_time;
      }
      return left.index - right.index;
    })
    .map(({ event }) => event);
}

function applySessionTotals(
  own: TerritorialPressureTeamStats,
  opponent: TerritorialPressureTeamStats,
  duration: number,
  offensiveHalfTime: number,
  offensiveThirdTime: number,
): void {
  own.session_count += 1;
  own.session_time = addF32(own.session_time, duration);
  own.offensive_half_time = addF32(own.offensive_half_time, offensiveHalfTime);
  own.offensive_third_time = addF32(own.offensive_third_time, offensiveThirdTime);
  own.longest_session_time = Math.max(own.longest_session_time, duration);
  own.average_session_time =
    own.session_count === 0 ? 0 : f32(own.session_time / own.session_count);

  opponent.opponent_session_count += 1;
  opponent.opponent_session_time = addF32(opponent.opponent_session_time, duration);
  opponent.opponent_longest_session_time = Math.max(
    opponent.opponent_longest_session_time,
    duration,
  );
}

function assignTerritorialPressureStats(
  target: TerritorialPressureTeamStats,
  source: TerritorialPressureTeamStats,
): void {
  Object.assign(target, source);
}

export function applyTerritorialPressureEventDerivedStats(
  timeline: MaterializedStatsTimeline,
): MaterializedStatsTimeline {
  const accumulator = createTerritorialPressureEventDerivedStatsAccumulator(timeline);

  for (const frame of timeline.frames) {
    accumulator.applyFrame(frame);
  }

  return timeline;
}

export function createTerritorialPressureEventDerivedStatsAccumulator(
  timeline: MaterializedStatsTimeline,
): { applyFrame(frame: StatsFrame): void } {
  const events = sortTerritorialPressureEvents(
    statsEventPayloads(timeline, "territorial_pressure"),
  );
  const ballHalfEvents = sortByFrameTime<BallHalfEvent>(statsEventPayloads(timeline, "ball_half"));
  const ballThirdEvents = sortByFrameTime<BallThirdEvent>(
    statsEventPayloads(timeline, "ball_third"),
  );
  const hasBallHalfStream = ballHalfEvents.length > 0;
  const hasBallThirdStream = ballThirdEvents.length > 0;

  const minEstablishSeconds = timeline.config.territorial_pressure_min_establish_seconds;
  const minEstablishThirdSeconds = timeline.config.territorial_pressure_min_establish_third_seconds;

  let eventIndex = 0;
  let ballHalfIndex = 0;
  let ballThirdIndex = 0;
  let ballHalfActive = false;
  let ballHalfState = "neutral";
  let ballThirdActive = false;
  let ballThirdState = "neutral_third";

  let trackedTime = 0;
  let inFlight: InFlightSession | null = null;
  const completedTeamZero = defaultTerritorialPressureTeamStats();
  const completedTeamOne = defaultTerritorialPressureTeamStats();

  return {
    applyFrame(frame: StatsFrame): void {
      while (
        ballHalfIndex < ballHalfEvents.length &&
        ballHalfEvents[ballHalfIndex]!.frame <= frame.frame_number
      ) {
        const event = ballHalfEvents[ballHalfIndex]!;
        ballHalfActive = event.active;
        ballHalfState = event.field_half;
        ballHalfIndex += 1;
      }

      while (
        ballThirdIndex < ballThirdEvents.length &&
        ballThirdEvents[ballThirdIndex]!.frame <= frame.frame_number
      ) {
        const event = ballThirdEvents[ballThirdIndex]!;
        ballThirdActive = event.active;
        ballThirdState = event.field_third;
        ballThirdIndex += 1;
      }

      const dt = f32(frame.dt);
      if (frame.is_live_play) {
        trackedTime = addF32(trackedTime, dt);
      }

      if (inFlight && frame.frame_number >= inFlight.event.end_frame) {
        const event = inFlight.event;
        applySessionTotals(
          event.team_is_team_0 ? completedTeamZero : completedTeamOne,
          event.team_is_team_0 ? completedTeamOne : completedTeamZero,
          event.duration,
          event.offensive_half_time,
          event.offensive_third_time,
        );
        inFlight = null;
      }

      while (eventIndex < events.length && events[eventIndex]!.end_frame <= frame.frame_number) {
        const event = events[eventIndex]!;
        applySessionTotals(
          event.team_is_team_0 ? completedTeamZero : completedTeamOne,
          event.team_is_team_0 ? completedTeamOne : completedTeamZero,
          event.duration,
          event.offensive_half_time,
          event.offensive_third_time,
        );
        eventIndex += 1;
      }

      if (
        !inFlight &&
        eventIndex < events.length &&
        events[eventIndex]!.start_frame <= frame.frame_number &&
        frame.frame_number < events[eventIndex]!.end_frame
      ) {
        inFlight = {
          event: events[eventIndex]!,
          duration: 0,
          offensive_half_time: 0,
          offensive_third_time: 0,
          established: false,
        };
        eventIndex += 1;
      }

      if (inFlight && frame.is_live_play) {
        const event = inFlight.event;
        inFlight.duration = addF32(inFlight.duration, dt);
        const offensiveThirdValue = event.team_is_team_0 ? "team_one_third" : "team_zero_third";
        const offensiveHalfValue = event.team_is_team_0 ? "team_one_side" : "team_zero_side";

        if (hasBallThirdStream) {
          if (ballThirdActive && ballThirdState === offensiveThirdValue) {
            inFlight.offensive_third_time = addF32(inFlight.offensive_third_time, dt);
          }
        } else if (event.duration > 0) {
          inFlight.offensive_third_time = Math.min(
            event.offensive_third_time,
            f32((event.offensive_third_time * inFlight.duration) / event.duration),
          );
        }

        if (!inFlight.established) {
          inFlight.offensive_half_time = addF32(inFlight.offensive_half_time, dt);
        } else if (hasBallHalfStream) {
          if (ballHalfActive && ballHalfState === offensiveHalfValue) {
            inFlight.offensive_half_time = addF32(inFlight.offensive_half_time, dt);
          }
        } else if (event.duration > 0) {
          inFlight.offensive_half_time = Math.min(
            event.offensive_half_time,
            f32((event.offensive_half_time * inFlight.duration) / event.duration),
          );
        }

        if (
          !inFlight.established &&
          (inFlight.duration >= minEstablishSeconds ||
            inFlight.offensive_third_time >= minEstablishThirdSeconds)
        ) {
          inFlight.established = true;
        }
      }

      const teamZero: TerritorialPressureTeamStats = {
        ...completedTeamZero,
        tracked_time: trackedTime,
      };
      const teamOne: TerritorialPressureTeamStats = {
        ...completedTeamOne,
        tracked_time: trackedTime,
      };

      if (inFlight?.established) {
        applySessionTotals(
          inFlight.event.team_is_team_0 ? teamZero : teamOne,
          inFlight.event.team_is_team_0 ? teamOne : teamZero,
          inFlight.duration,
          inFlight.offensive_half_time,
          inFlight.offensive_third_time,
        );
      }

      assignTerritorialPressureStats(frame.team_zero.territorial_pressure, teamZero);
      assignTerritorialPressureStats(frame.team_one.territorial_pressure, teamOne);
    },
  };
}
