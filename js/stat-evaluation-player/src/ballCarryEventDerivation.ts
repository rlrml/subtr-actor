import type { AirDribbleOrigin } from "./generated/AirDribbleOrigin.ts";
import type { AirDribbleStats } from "./generated/AirDribbleStats.ts";
import type { BallCarryEvent } from "./generated/BallCarryEvent.ts";
import type { BallCarryStats } from "./generated/BallCarryStats.ts";
import type { LabeledCounts } from "./generated/LabeledCounts.ts";
import type { StatLabel } from "./generated/StatLabel.ts";
import type { StatsFrame, MaterializedStatsTimeline } from "./statsTimeline.ts";
import { statsEventPayloads } from "./statsTimeline.ts";
import { cloneLabeledCounts, incrementLabeledCounts, remoteIdKey } from "./derivationUtils.ts";

type BallCarryStatsWithLabels = BallCarryStats & {
  labeled_event_counts?: LabeledCounts;
};

type AirDribbleStatsWithLabels = AirDribbleStats & {
  labeled_event_counts?: LabeledCounts;
};

function defaultBallCarryStats(): BallCarryStatsWithLabels {
  return {
    carry_count: 0,
    total_carry_time: 0,
    total_straight_line_distance: 0,
    total_path_distance: 0,
    longest_carry_time: 0,
    furthest_carry_distance: 0,
    fastest_carry_speed: 0,
    carry_speed_sum: 0,
    average_horizontal_gap_sum: 0,
    average_vertical_gap_sum: 0,
  };
}

function defaultAirDribbleStats(): AirDribbleStatsWithLabels {
  return {
    count: 0,
    ground_to_air_count: 0,
    wall_to_air_count: 0,
    total_touch_count: 0,
    max_touch_count: 0,
    total_time: 0,
    total_straight_line_distance: 0,
    total_path_distance: 0,
    longest_time: 0,
    furthest_distance: 0,
    fastest_speed: 0,
    speed_sum: 0,
    average_horizontal_gap_sum: 0,
    average_vertical_gap_sum: 0,
  };
}

function sortBallCarryEvents(events: readonly BallCarryEvent[]): BallCarryEvent[] {
  return events
    .map((event, index) => ({ event, index }))
    .sort((left, right) => {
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

function incrementLabels(
  stats: { labeled_event_counts?: LabeledCounts },
  labels: readonly StatLabel[],
): void {
  const labeledCounts = (stats.labeled_event_counts ??= { entries: [] });
  incrementLabeledCounts(labeledCounts, labels);
}

function countWithLabel(stats: AirDribbleStatsWithLabels, value: AirDribbleOrigin): number {
  return (
    stats.labeled_event_counts?.entries
      .filter((entry) =>
        entry.labels.some((label) => label.key === "origin" && label.value === value),
      )
      .reduce((total, entry) => total + entry.count, 0) ?? 0
  );
}

function totalLabeledCount(stats: { labeled_event_counts?: LabeledCounts }): number {
  return stats.labeled_event_counts?.entries.reduce((total, entry) => total + entry.count, 0) ?? 0;
}

function applyBallCarryEvent(stats: BallCarryStatsWithLabels, event: BallCarryEvent): void {
  incrementLabels(stats, [{ key: "kind", value: "carry" }]);
  stats.carry_count = totalLabeledCount(stats);
  stats.total_carry_time += event.duration;
  stats.total_straight_line_distance += event.straight_line_distance;
  stats.total_path_distance += event.path_distance;
  stats.longest_carry_time = Math.max(stats.longest_carry_time, event.duration);
  stats.furthest_carry_distance = Math.max(
    stats.furthest_carry_distance,
    event.straight_line_distance,
  );
  stats.fastest_carry_speed = Math.max(stats.fastest_carry_speed, event.average_speed);
  stats.carry_speed_sum += event.average_speed;
  stats.average_horizontal_gap_sum += event.average_horizontal_gap;
  stats.average_vertical_gap_sum += event.average_vertical_gap;
}

function applyAirDribbleEvent(stats: AirDribbleStatsWithLabels, event: BallCarryEvent): void {
  if (event.air_dribble_origin != null) {
    incrementLabels(stats, [{ key: "origin", value: event.air_dribble_origin }]);
  }
  stats.count = totalLabeledCount(stats);
  stats.ground_to_air_count = countWithLabel(stats, "ground_to_air");
  stats.wall_to_air_count = countWithLabel(stats, "wall_to_air");
  stats.total_time += event.duration;
  stats.total_straight_line_distance += event.straight_line_distance;
  stats.total_path_distance += event.path_distance;
  stats.longest_time = Math.max(stats.longest_time, event.duration);
  stats.furthest_distance = Math.max(stats.furthest_distance, event.straight_line_distance);
  stats.fastest_speed = Math.max(stats.fastest_speed, event.average_speed);
  stats.speed_sum += event.average_speed;
  stats.average_horizontal_gap_sum += event.average_horizontal_gap;
  stats.average_vertical_gap_sum += event.average_vertical_gap;
  stats.total_touch_count += event.touch_count;
  stats.max_touch_count = Math.max(stats.max_touch_count, event.touch_count);
}

const EMPTY_BALL_CARRY_STATS: BallCarryStats = defaultBallCarryStats();
const EMPTY_AIR_DRIBBLE_STATS: AirDribbleStats = defaultAirDribbleStats();

function snapshotBallCarryStats(source: BallCarryStatsWithLabels): BallCarryStats {
  const copy: BallCarryStatsWithLabels = { ...source };
  if (source.labeled_event_counts) {
    copy.labeled_event_counts = cloneLabeledCounts(source.labeled_event_counts);
  }
  return copy;
}

function snapshotAirDribbleStats(source: AirDribbleStatsWithLabels): AirDribbleStats {
  const copy: AirDribbleStatsWithLabels = { ...source };
  if (source.labeled_event_counts) {
    copy.labeled_event_counts = cloneLabeledCounts(source.labeled_event_counts);
  }
  return copy;
}

export function applyBallCarryEventDerivedStats(
  timeline: MaterializedStatsTimeline,
): MaterializedStatsTimeline {
  const accumulator = createBallCarryEventDerivedStatsAccumulator(timeline);

  for (const frame of timeline.frames) {
    accumulator.applyFrame(frame);
  }

  return timeline;
}

export function createBallCarryEventDerivedStatsAccumulator(timeline: MaterializedStatsTimeline): {
  applyFrame(frame: StatsFrame): void;
} {
  const events = sortBallCarryEvents(statsEventPayloads(timeline, "ball_carry"));

  let eventIndex = 0;
  const ballCarryPlayers = new Map<string, BallCarryStatsWithLabels>();
  const ballCarryPlayerSnapshots = new Map<string, BallCarryStats>();
  const airDribblePlayers = new Map<string, AirDribbleStatsWithLabels>();
  const airDribblePlayerSnapshots = new Map<string, AirDribbleStats>();
  const teamZeroBallCarry = defaultBallCarryStats();
  const teamOneBallCarry = defaultBallCarryStats();
  const teamZeroAirDribble = defaultAirDribbleStats();
  const teamOneAirDribble = defaultAirDribbleStats();
  let teamZeroBallCarrySnapshot: BallCarryStats = EMPTY_BALL_CARRY_STATS;
  let teamOneBallCarrySnapshot: BallCarryStats = EMPTY_BALL_CARRY_STATS;
  let teamZeroAirDribbleSnapshot: AirDribbleStats = EMPTY_AIR_DRIBBLE_STATS;
  let teamOneAirDribbleSnapshot: AirDribbleStats = EMPTY_AIR_DRIBBLE_STATS;

  return {
    applyFrame(frame: StatsFrame): void {
      while (eventIndex < events.length && events[eventIndex]!.end_frame < frame.frame_number) {
        const event = events[eventIndex] as BallCarryEvent;
        const playerKey = remoteIdKey(event.player_id);
        if (event.kind === "carry") {
          let playerStats = ballCarryPlayers.get(playerKey);
          if (!playerStats) {
            playerStats = defaultBallCarryStats();
            ballCarryPlayers.set(playerKey, playerStats);
          }
          applyBallCarryEvent(playerStats, event);
          ballCarryPlayerSnapshots.set(playerKey, snapshotBallCarryStats(playerStats));
          if (event.is_team_0) {
            applyBallCarryEvent(teamZeroBallCarry, event);
            teamZeroBallCarrySnapshot = snapshotBallCarryStats(teamZeroBallCarry);
          } else {
            applyBallCarryEvent(teamOneBallCarry, event);
            teamOneBallCarrySnapshot = snapshotBallCarryStats(teamOneBallCarry);
          }
        } else {
          let playerStats = airDribblePlayers.get(playerKey);
          if (!playerStats) {
            playerStats = defaultAirDribbleStats();
            airDribblePlayers.set(playerKey, playerStats);
          }
          applyAirDribbleEvent(playerStats, event);
          airDribblePlayerSnapshots.set(playerKey, snapshotAirDribbleStats(playerStats));
          if (event.is_team_0) {
            applyAirDribbleEvent(teamZeroAirDribble, event);
            teamZeroAirDribbleSnapshot = snapshotAirDribbleStats(teamZeroAirDribble);
          } else {
            applyAirDribbleEvent(teamOneAirDribble, event);
            teamOneAirDribbleSnapshot = snapshotAirDribbleStats(teamOneAirDribble);
          }
        }
        eventIndex += 1;
      }

      frame.team_zero.ball_carry = teamZeroBallCarrySnapshot;
      frame.team_one.ball_carry = teamOneBallCarrySnapshot;
      frame.team_zero.air_dribble = teamZeroAirDribbleSnapshot;
      frame.team_one.air_dribble = teamOneAirDribbleSnapshot;
      const framePlayers = frame.players;
      if (ballCarryPlayerSnapshots.size === 0 && airDribblePlayerSnapshots.size === 0) {
        for (let index = 0; index < framePlayers.length; index += 1) {
          const player = framePlayers[index]!;
          player.ball_carry = EMPTY_BALL_CARRY_STATS;
          player.air_dribble = EMPTY_AIR_DRIBBLE_STATS;
        }
        return;
      }
      for (let index = 0; index < framePlayers.length; index += 1) {
        const player = framePlayers[index]!;
        const playerKey = remoteIdKey(player.player_id);
        player.ball_carry = ballCarryPlayerSnapshots.get(playerKey) ?? EMPTY_BALL_CARRY_STATS;
        player.air_dribble = airDribblePlayerSnapshots.get(playerKey) ?? EMPTY_AIR_DRIBBLE_STATS;
      }
    },
  };
}
