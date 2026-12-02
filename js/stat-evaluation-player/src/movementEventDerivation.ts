import type { LabeledFloatSums } from "./generated/LabeledFloatSums.ts";
import type { MovementEvent } from "./generated/MovementEvent.ts";
import type { MovementStats } from "./generated/MovementStats.ts";
import type { StatsFrame, MaterializedStatsTimeline } from "./statsTimeline.ts";
import { statsEventPayloads } from "./statsTimeline.ts";
import {
  addF32,
  addLabeledFloatSum,
  cloneLabeledFloatSums,
  compareStatLabels,
  f32,
  mulF32,
  remoteIdKey,
  sortStatLabels,
} from "./derivationUtils.ts";

const MOVEMENT_SPEED_BANDS = ["boost", "slow", "supersonic"] as const;
const MOVEMENT_HEIGHT_BANDS = ["ground", "high_air", "low_air"] as const;

function emptyLabeledTrackedTime(): LabeledFloatSums {
  return {
    entries: MOVEMENT_HEIGHT_BANDS.flatMap((heightBand) =>
      MOVEMENT_SPEED_BANDS.map((speedBand) => ({
        labels: sortStatLabels([
          { key: "height_band", value: heightBand },
          { key: "speed_band", value: speedBand },
        ]),
        value: 0,
      })),
    ).sort((left, right) => compareStatLabels(left.labels, right.labels)),
  };
}

function defaultMovementStats(completeLabeledTrackedTime = false): MovementStats {
  return {
    tracked_time: 0,
    total_distance: 0,
    speed_integral: 0,
    time_slow_speed: 0,
    time_boost_speed: 0,
    time_supersonic_speed: 0,
    time_on_ground: 0,
    time_low_air: 0,
    time_high_air: 0,
    labeled_tracked_time: completeLabeledTrackedTime ? emptyLabeledTrackedTime() : { entries: [] },
  };
}

function sortMovementEvents(events: readonly MovementEvent[]): MovementEvent[] {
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

interface ActiveMovementSpan {
  event: MovementEvent;
  playerKey: string;
  creditedDt: number;
}

function applyMovementContribution(
  stats: MovementStats,
  event: MovementEvent,
  dt: number,
  distance: number,
  speed: number,
): void {
  const sampleDt = f32(dt);
  stats.tracked_time = addF32(stats.tracked_time, sampleDt);
  stats.total_distance = addF32(stats.total_distance, distance);
  stats.speed_integral = addF32(stats.speed_integral, mulF32(speed, sampleDt));

  if (event.speed_band === "slow") {
    stats.time_slow_speed = addF32(stats.time_slow_speed, sampleDt);
  } else if (event.speed_band === "boost") {
    stats.time_boost_speed = addF32(stats.time_boost_speed, sampleDt);
  } else if (event.speed_band === "supersonic") {
    stats.time_supersonic_speed = addF32(stats.time_supersonic_speed, sampleDt);
  }

  if (event.height_band === "ground") {
    stats.time_on_ground = addF32(stats.time_on_ground, sampleDt);
  } else if (event.height_band === "low_air") {
    stats.time_low_air = addF32(stats.time_low_air, sampleDt);
  } else if (event.height_band === "high_air") {
    stats.time_high_air = addF32(stats.time_high_air, sampleDt);
  }

  const labeledTrackedTime = stats.labeled_tracked_time ?? { entries: [] };
  stats.labeled_tracked_time = labeledTrackedTime;
  addLabeledFloatSum(
    labeledTrackedTime,
    [
      { key: "speed_band", value: event.speed_band },
      { key: "height_band", value: event.height_band },
    ],
    sampleDt,
  );
}

function applyMovementEvent(stats: MovementStats, event: MovementEvent): void {
  applyMovementContribution(stats, event, event.dt, event.distance, event.speed);
}

function cloneMovementStats(
  source: MovementStats | undefined,
  completeLabeled: boolean,
): MovementStats {
  const stats = source ?? defaultMovementStats(completeLabeled);
  return {
    ...stats,
    labeled_tracked_time: stats.labeled_tracked_time
      ? cloneLabeledFloatSums(stats.labeled_tracked_time)
      : completeLabeled
        ? emptyLabeledTrackedTime()
        : { entries: [] },
  };
}

function assignMovementStats(target: MovementStats, source: MovementStats | undefined): void {
  const stats = source ?? defaultMovementStats(true);
  const labeledTrackedTime = stats.labeled_tracked_time;
  Object.assign(target, stats, {
    labeled_tracked_time: labeledTrackedTime
      ? cloneLabeledFloatSums(labeledTrackedTime)
      : undefined,
  });
  if (!labeledTrackedTime?.entries.length) {
    delete target.labeled_tracked_time;
  }
}

export function applyMovementEventDerivedStats(
  timeline: MaterializedStatsTimeline,
): MaterializedStatsTimeline {
  const accumulator = createMovementEventDerivedStatsAccumulator(timeline);

  for (const frame of timeline.frames) {
    accumulator.applyFrame(frame);
  }

  return timeline;
}

export function createMovementEventDerivedStatsAccumulator(timeline: MaterializedStatsTimeline): {
  applyFrame(frame: StatsFrame): void;
} {
  const events = sortMovementEvents(statsEventPayloads(timeline, "movement"));

  let eventIndex = 0;
  const active: ActiveMovementSpan[] = [];
  const players = new Map<string, MovementStats>();
  const teamZero = defaultMovementStats();
  const teamOne = defaultMovementStats();

  const commitEvent = (event: MovementEvent, playerKey: string): void => {
    const playerStats = players.get(playerKey) ?? defaultMovementStats(true);
    players.set(playerKey, playerStats);
    applyMovementEvent(playerStats, event);
    applyMovementEvent(event.is_team_0 ? teamZero : teamOne, event);
  };

  return {
    applyFrame(frame: StatsFrame): void {
      while (eventIndex < events.length && events[eventIndex]!.frame <= frame.frame_number) {
        const event = events[eventIndex] as MovementEvent;
        const playerKey = remoteIdKey(event.player);
        const endFrame = event.end_frame ?? event.frame;
        if (frame.frame_number >= endFrame) {
          commitEvent(event, playerKey);
        } else {
          active.push({ event, playerKey, creditedDt: 0 });
        }
        eventIndex += 1;
      }

      const overlayPlayers = new Map<string, MovementStats>();
      let overlayTeamZero: MovementStats | null = null;
      let overlayTeamOne: MovementStats | null = null;

      let writeIndex = 0;
      for (let index = 0; index < active.length; index += 1) {
        const entry = active[index]!;
        const endFrame = entry.event.end_frame ?? entry.event.frame;
        if (frame.frame_number >= endFrame) {
          commitEvent(entry.event, entry.playerKey);
          continue;
        }
        if (frame.dt > 0) {
          entry.creditedDt = Math.min(entry.event.dt, addF32(entry.creditedDt, frame.dt));
        }
        const ratio = entry.event.dt > 0 ? Math.min(1, entry.creditedDt / entry.event.dt) : 0;
        const partialDistance = f32(entry.event.distance * ratio);
        let playerSnapshot = overlayPlayers.get(entry.playerKey);
        if (!playerSnapshot) {
          playerSnapshot = cloneMovementStats(players.get(entry.playerKey), true);
          overlayPlayers.set(entry.playerKey, playerSnapshot);
        }
        applyMovementContribution(
          playerSnapshot,
          entry.event,
          entry.creditedDt,
          partialDistance,
          entry.event.speed,
        );
        if (entry.event.is_team_0) {
          overlayTeamZero = overlayTeamZero ?? cloneMovementStats(teamZero, false);
          applyMovementContribution(
            overlayTeamZero,
            entry.event,
            entry.creditedDt,
            partialDistance,
            entry.event.speed,
          );
        } else {
          overlayTeamOne = overlayTeamOne ?? cloneMovementStats(teamOne, false);
          applyMovementContribution(
            overlayTeamOne,
            entry.event,
            entry.creditedDt,
            partialDistance,
            entry.event.speed,
          );
        }
        active[writeIndex] = entry;
        writeIndex += 1;
      }
      active.length = writeIndex;

      assignMovementStats(frame.team_zero.movement, overlayTeamZero ?? teamZero);
      assignMovementStats(frame.team_one.movement, overlayTeamOne ?? teamOne);
      for (const player of frame.players) {
        const playerKey = remoteIdKey(player.player_id);
        assignMovementStats(
          player.movement,
          overlayPlayers.get(playerKey) ?? players.get(playerKey),
        );
      }
    },
  };
}
