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

const COMPLETE_MOVEMENT_LABELS = MOVEMENT_HEIGHT_BANDS.flatMap((heightBand) =>
  MOVEMENT_SPEED_BANDS.map((speedBand) =>
    sortStatLabels([
      { key: "height_band", value: heightBand },
      { key: "speed_band", value: speedBand },
    ]),
  ),
).sort((left, right) => compareStatLabels(left, right));

function completeMovementBucketIndex(heightBand: string, speedBand: string): number {
  const heightIdx =
    heightBand === "ground" ? 0 : heightBand === "high_air" ? 1 : heightBand === "low_air" ? 2 : -1;
  const speedIdx =
    speedBand === "boost" ? 0 : speedBand === "slow" ? 1 : speedBand === "supersonic" ? 2 : -1;
  return heightIdx >= 0 && speedIdx >= 0 ? heightIdx * 3 + speedIdx : -1;
}

function emptyLabeledTrackedTime(): LabeledFloatSums {
  const entries = new Array(COMPLETE_MOVEMENT_LABELS.length);
  for (let index = 0; index < COMPLETE_MOVEMENT_LABELS.length; index += 1) {
    entries[index] = {
      labels: COMPLETE_MOVEMENT_LABELS[index]!,
      value: 0,
    };
  }
  return { entries };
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

const DEFAULT_COMPLETE_MOVEMENT_STATS = defaultMovementStats(true);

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
  const bucketIndex =
    labeledTrackedTime.entries.length === COMPLETE_MOVEMENT_LABELS.length
      ? completeMovementBucketIndex(event.height_band, event.speed_band)
      : -1;
  if (
    bucketIndex >= 0 &&
    labeledTrackedTime.entries[bucketIndex]!.labels === COMPLETE_MOVEMENT_LABELS[bucketIndex]
  ) {
    const entry = labeledTrackedTime.entries[bucketIndex]!;
    entry.value = addF32(entry.value, sampleDt);
  } else {
    addLabeledFloatSum(
      labeledTrackedTime,
      [
        { key: "height_band", value: event.height_band },
        { key: "speed_band", value: event.speed_band },
      ],
      sampleDt,
    );
  }
}

function applyMovementEvent(stats: MovementStats, event: MovementEvent): void {
  applyMovementContribution(stats, event, event.dt, event.distance, event.speed);
}

function cloneMovementStats(
  source: MovementStats | undefined,
  completeLabeled: boolean,
): MovementStats {
  const stats = source ?? (completeLabeled ? DEFAULT_COMPLETE_MOVEMENT_STATS : undefined);
  if (!stats) {
    return defaultMovementStats(false);
  }
  return {
    tracked_time: stats.tracked_time,
    total_distance: stats.total_distance,
    speed_integral: stats.speed_integral,
    time_slow_speed: stats.time_slow_speed,
    time_boost_speed: stats.time_boost_speed,
    time_supersonic_speed: stats.time_supersonic_speed,
    time_on_ground: stats.time_on_ground,
    time_low_air: stats.time_low_air,
    time_high_air: stats.time_high_air,
    labeled_tracked_time: stats.labeled_tracked_time
      ? cloneLabeledFloatSums(stats.labeled_tracked_time)
      : completeLabeled
        ? emptyLabeledTrackedTime()
        : { entries: [] },
  };
}

function snapshotMovementStats(stats: MovementStats): MovementStats {
  const result: MovementStats = {
    tracked_time: stats.tracked_time,
    total_distance: stats.total_distance,
    speed_integral: stats.speed_integral,
    time_slow_speed: stats.time_slow_speed,
    time_boost_speed: stats.time_boost_speed,
    time_supersonic_speed: stats.time_supersonic_speed,
    time_on_ground: stats.time_on_ground,
    time_low_air: stats.time_low_air,
    time_high_air: stats.time_high_air,
  };
  if (stats.labeled_tracked_time?.entries.length) {
    result.labeled_tracked_time = cloneLabeledFloatSums(stats.labeled_tracked_time);
  }
  return result;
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

const EMPTY_TEAM_MOVEMENT_STATS: MovementStats = snapshotMovementStats(defaultMovementStats(false));
const EMPTY_PLAYER_MOVEMENT_STATS: MovementStats = defaultMovementStats(true);

export function createMovementEventDerivedStatsAccumulator(timeline: MaterializedStatsTimeline): {
  applyFrame(frame: StatsFrame): void;
} {
  const events = sortMovementEvents(statsEventPayloads(timeline, "movement"));

  let eventIndex = 0;
  const active: ActiveMovementSpan[] = [];
  const players = new Map<string, MovementStats>();
  const playerSnapshots = new Map<string, MovementStats>();
  const teamZero = defaultMovementStats();
  const teamOne = defaultMovementStats();
  let teamZeroSnapshot: MovementStats = EMPTY_TEAM_MOVEMENT_STATS;
  let teamOneSnapshot: MovementStats = EMPTY_TEAM_MOVEMENT_STATS;
  let teamZeroDirty = false;
  let teamOneDirty = false;
  const dirtyPlayerKeys = new Set<string>();
  const overlayPlayers = new Map<string, MovementStats>();

  const commitEvent = (event: MovementEvent, playerKey: string): void => {
    let playerStats = players.get(playerKey);
    if (!playerStats) {
      playerStats = defaultMovementStats(true);
      players.set(playerKey, playerStats);
    }
    applyMovementEvent(playerStats, event);
    dirtyPlayerKeys.add(playerKey);
    if (event.is_team_0) {
      applyMovementEvent(teamZero, event);
      teamZeroDirty = true;
    } else {
      applyMovementEvent(teamOne, event);
      teamOneDirty = true;
    }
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

      overlayPlayers.clear();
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

      if (teamZeroDirty) {
        teamZeroSnapshot = snapshotMovementStats(teamZero);
        teamZeroDirty = false;
      }
      if (teamOneDirty) {
        teamOneSnapshot = snapshotMovementStats(teamOne);
        teamOneDirty = false;
      }
      if (dirtyPlayerKeys.size > 0) {
        for (const playerKey of dirtyPlayerKeys) {
          const committed = players.get(playerKey);
          if (committed) {
            playerSnapshots.set(playerKey, snapshotMovementStats(committed));
          }
        }
        dirtyPlayerKeys.clear();
      }

      frame.team_zero.movement = overlayTeamZero ?? teamZeroSnapshot;
      frame.team_one.movement = overlayTeamOne ?? teamOneSnapshot;
      const framePlayers = frame.players;
      for (let index = 0; index < framePlayers.length; index += 1) {
        const player = framePlayers[index]!;
        const playerKey = remoteIdKey(player.player_id);
        player.movement =
          overlayPlayers.get(playerKey) ??
          playerSnapshots.get(playerKey) ??
          EMPTY_PLAYER_MOVEMENT_STATS;
      }
    },
  };
}
