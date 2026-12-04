import type { Object3D } from "three";
import {
  formatCollectedWithRespawnBound,
  formatBoostDisplayAmount,
  toBoostDisplayUnits,
} from "../boostFormatting.ts";
import { createZoneBoundaryLines, fieldExtentForReplay } from "../overlays.ts";
import type { PlayerStatsSnapshot } from "../statsTimeline.ts";
import type { StatModuleContext } from "./types.ts";

function disposeIfPossible(value: unknown): void {
  if (
    value &&
    typeof value === "object" &&
    "dispose" in value &&
    typeof value.dispose === "function"
  ) {
    value.dispose();
  }
}

function disposeZoneBoundaryLines(
  zoneBoundaryLines: ReturnType<typeof createZoneBoundaryLines> | null,
): void {
  if (!zoneBoundaryLines) {
    return;
  }

  zoneBoundaryLines.removeFromParent();
  zoneBoundaryLines.traverse((node: Object3D) => {
    const geometry = "geometry" in node ? node.geometry : null;
    disposeIfPossible(geometry);

    const material = "material" in node ? node.material : null;
    if (Array.isArray(material)) {
      for (const entry of material) {
        disposeIfPossible(entry);
      }
    } else {
      disposeIfPossible(material);
    }
  });
}

function createSharedZoneBoundaryOverlayManager() {
  let refCount = 0;
  let zoneBoundaryLines: ReturnType<typeof createZoneBoundaryLines> | null = null;

  return {
    acquire(ctx: StatModuleContext): void {
      if (!zoneBoundaryLines) {
        zoneBoundaryLines = createZoneBoundaryLines(
          ctx.player.sceneState.replayRoot,
          ctx.fieldScale,
          fieldExtentForReplay(ctx.replay),
        );
      }
      refCount += 1;
    },

    release(): void {
      if (refCount <= 0) {
        return;
      }

      refCount -= 1;
      if (refCount === 0) {
        disposeZoneBoundaryLines(zoneBoundaryLines);
        zoneBoundaryLines = null;
      }
    },
  };
}

export const zoneBoundaryOverlayManager = createSharedZoneBoundaryOverlayManager();

function formatInteger(value: number | undefined): string {
  return value === undefined || Number.isNaN(value) ? "?" : `${Math.round(value)}`;
}

function formatNumber(value: number | undefined, digits = 1, suffix = ""): string {
  return value === undefined || Number.isNaN(value) ? "?" : `${value.toFixed(digits)}${suffix}`;
}

function formatPercentage(value: number | undefined, digits = 0): string {
  return formatNumber(value, digits, "%");
}

function formatTimeShare(
  value: number | undefined,
  percentage: number | undefined,
  timeDigits = 1,
  percentageDigits = 0,
): string {
  if (value === undefined || Number.isNaN(value)) {
    return formatPercentage(percentage, percentageDigits);
  }

  const timeDisplay = formatNumber(value, timeDigits, "s");
  if (percentage === undefined || Number.isNaN(percentage)) {
    return timeDisplay;
  }

  return `${timeDisplay} (${formatPercentage(percentage, percentageDigits)})`;
}

function formatTimeShareFromTrackedTime(
  value: number | undefined,
  trackedTime: number | undefined,
  timeDigits = 1,
  percentageDigits = 0,
): string {
  const percentage =
    value !== undefined &&
    trackedTime !== undefined &&
    !Number.isNaN(value) &&
    !Number.isNaN(trackedTime) &&
    trackedTime > 0
      ? (value * 100) / trackedTime
      : undefined;

  return formatTimeShare(value, percentage, timeDigits, percentageDigits);
}

function asNumber(value: unknown): number | undefined {
  return typeof value === "number" && Number.isFinite(value) ? value : undefined;
}

function percentageFromUnit(value: unknown): number | undefined {
  const number = asNumber(value);
  return number === undefined ? undefined : number * 100;
}

function getPositioningTrackedTime(
  positioning: PlayerStatsSnapshot["positioning"] | undefined,
): number | undefined {
  return asNumber(positioning?.tracked_time);
}

function getPositioningPercentage(
  positioning: PlayerStatsSnapshot["positioning"] | undefined,
  percentFieldName: string,
  timeFieldName: string,
): number | undefined {
  const serializedPercentage = asNumber(
    positioning?.[percentFieldName as keyof NonNullable<typeof positioning>],
  );
  if (serializedPercentage !== undefined) {
    return serializedPercentage;
  }

  const trackedTime = getPositioningTrackedTime(positioning);
  const timeValue = asNumber(positioning?.[timeFieldName as keyof NonNullable<typeof positioning>]);
  if (trackedTime === undefined || trackedTime <= 0 || timeValue === undefined) {
    return undefined;
  }

  return (timeValue * 100) / trackedTime;
}

function formatPositioningTimeShare(
  positioning: PlayerStatsSnapshot["positioning"] | undefined,
  percentFieldName: string,
  timeFieldName: string,
): string {
  return formatTimeShare(
    asNumber(positioning?.[timeFieldName as keyof NonNullable<typeof positioning>]),
    getPositioningPercentage(positioning, percentFieldName, timeFieldName),
  );
}

function getPositioningAverage(
  positioning: PlayerStatsSnapshot["positioning"] | undefined,
  averageFieldName: string,
  sumFieldName: string,
): number | undefined {
  const serializedAverage = asNumber(
    positioning?.[averageFieldName as keyof NonNullable<typeof positioning>],
  );
  if (serializedAverage !== undefined) {
    return serializedAverage;
  }

  const trackedTime = getPositioningTrackedTime(positioning);
  const sumValue = asNumber(positioning?.[sumFieldName as keyof NonNullable<typeof positioning>]);
  if (trackedTime === undefined || trackedTime <= 0 || sumValue === undefined) {
    return undefined;
  }

  return sumValue / trackedTime;
}

export function renderRelativePositioningStats(
  positioning: PlayerStatsSnapshot["positioning"] | undefined,
): string {
  return `
    <div class="stat-row"><span class="label">Most back</span><span class="value">${formatPositioningTimeShare(positioning, "percent_most_back", "time_most_back")}</span></div>
    <div class="stat-row"><span class="label">Most forward</span><span class="value">${formatPositioningTimeShare(positioning, "percent_most_forward", "time_most_forward")}</span></div>
    <div class="stat-row"><span class="label">Mid role</span><span class="value">${formatPositioningTimeShare(positioning, "percent_mid_role", "time_mid_role")}</span></div>
    <div class="stat-row"><span class="label">Other role</span><span class="value">${formatPositioningTimeShare(positioning, "percent_other_role", "time_other_role")}</span></div>
    <div class="stat-row"><span class="label">Closest on team</span><span class="value">${formatPositioningTimeShare(positioning, "percent_closest_to_ball_team", "time_closest_to_ball_team")}</span></div>
    <div class="stat-row"><span class="label">Closest overall</span><span class="value">${formatPositioningTimeShare(positioning, "percent_closest_to_ball_absolute", "time_closest_to_ball_absolute")}</span></div>
    <div class="stat-row"><span class="label">Farthest from ball</span><span class="value">${formatPositioningTimeShare(positioning, "percent_farthest_from_ball", "time_farthest_from_ball")}</span></div>
    <div class="stat-row"><span class="label">Shadow defense</span><span class="value">${formatPositioningTimeShare(positioning, "percent_shadow_defense", "time_shadow_defense")}</span></div>
    <div class="stat-row"><span class="label">Behind ball</span><span class="value">${formatPositioningTimeShare(positioning, "percent_behind_ball", "time_behind_ball")}</span></div>
    <div class="stat-row"><span class="label">Level with ball</span><span class="value">${formatPositioningTimeShare(positioning, "percent_level_with_ball", "time_level_with_ball")}</span></div>
    <div class="stat-row"><span class="label">In front of ball</span><span class="value">${formatPositioningTimeShare(positioning, "percent_in_front_of_ball", "time_in_front_of_ball")}</span></div>
  `;
}

export function renderAbsolutePositioningStats(
  positioning: PlayerStatsSnapshot["positioning"] | undefined,
): string {
  return `
    <div class="stat-row"><span class="label">Defensive zone</span><span class="value">${formatPositioningTimeShare(positioning, "percent_defensive_third", "time_defensive_third")}</span></div>
    <div class="stat-row"><span class="label">Neutral zone</span><span class="value">${formatPositioningTimeShare(positioning, "percent_neutral_third", "time_neutral_third")}</span></div>
    <div class="stat-row"><span class="label">Offensive zone</span><span class="value">${formatPositioningTimeShare(positioning, "percent_offensive_third", "time_offensive_third")}</span></div>
    <div class="stat-row"><span class="label">Defensive half</span><span class="value">${formatPositioningTimeShare(positioning, "percent_defensive_half", "time_defensive_half")}</span></div>
    <div class="stat-row"><span class="label">Offensive half</span><span class="value">${formatPositioningTimeShare(positioning, "percent_offensive_half", "time_offensive_half")}</span></div>
    <div class="stat-row"><span class="label">To teammates</span><span class="value">${formatNumber(getPositioningAverage(positioning, "average_distance_to_teammates", "sum_distance_to_teammates"), 0)}</span></div>
    <div class="stat-row"><span class="label">To ball</span><span class="value">${formatNumber(getPositioningAverage(positioning, "average_distance_to_ball", "sum_distance_to_ball"), 0)}</span></div>
  `;
}

function formatRotationTimeShare(
  rotation: PlayerStatsSnapshot["rotation"] | undefined,
  timeFieldName: keyof NonNullable<PlayerStatsSnapshot["rotation"]>,
): string {
  return formatTimeShareFromTrackedTime(
    asNumber(rotation?.[timeFieldName]),
    asNumber(rotation?.active_game_time),
  );
}

function formatStateLabel(value: string | undefined): string {
  if (!value) {
    return "?";
  }
  return value
    .split("_")
    .map((part) => part.charAt(0).toUpperCase() + part.slice(1))
    .join(" ");
}

export function renderRotationStats(rotation: PlayerStatsSnapshot["rotation"] | undefined): string {
  const averageFirstManStint =
    rotation && rotation.first_man_stint_count > 0
      ? rotation.time_first_man / rotation.first_man_stint_count
      : undefined;
  return `
    <div class="stat-row"><span class="label">Current role</span><span class="value">${formatStateLabel(rotation?.current_role_state)}</span></div>
    <div class="stat-row"><span class="label">First man</span><span class="value">${formatRotationTimeShare(rotation, "time_first_man")}</span></div>
    <div class="stat-row"><span class="label">First stints</span><span class="value">${formatInteger(rotation?.first_man_stint_count)}</span></div>
    <div class="stat-row"><span class="label">Avg first stint</span><span class="value">${formatNumber(averageFirstManStint, 2, "s")}</span></div>
    <div class="stat-row"><span class="label">Longest first stint</span><span class="value">${formatNumber(rotation?.longest_first_man_stint_time, 2, "s")}</span></div>
    <div class="stat-row"><span class="label">Second man</span><span class="value">${formatRotationTimeShare(rotation, "time_second_man")}</span></div>
    <div class="stat-row"><span class="label">Third man</span><span class="value">${formatRotationTimeShare(rotation, "time_third_man")}</span></div>
    <div class="stat-row"><span class="label">Ambiguous</span><span class="value">${formatRotationTimeShare(rotation, "time_ambiguous_role")}</span></div>
    <div class="stat-row"><span class="label">Became first</span><span class="value">${formatInteger(rotation?.became_first_man_count)}</span></div>
    <div class="stat-row"><span class="label">Lost first</span><span class="value">${formatInteger(rotation?.lost_first_man_count)}</span></div>
  `;
}

export function renderCoreStats(core: PlayerStatsSnapshot["core"] | undefined): string {
  const shootingPercentage = core && core.shots > 0 ? (core.goals * 100) / core.shots : undefined;
  return `
    <div class="stat-row"><span class="label">Score</span><span class="value">${formatInteger(core?.score)}</span></div>
    <div class="stat-row"><span class="label">Goals</span><span class="value">${formatInteger(core?.goals)}</span></div>
    <div class="stat-row"><span class="label">Assists</span><span class="value">${formatInteger(core?.assists)}</span></div>
    <div class="stat-row"><span class="label">Saves</span><span class="value">${formatInteger(core?.saves)}</span></div>
    <div class="stat-row"><span class="label">Shots</span><span class="value">${formatInteger(core?.shots)}</span></div>
    <div class="stat-row"><span class="label">Shooting %</span><span class="value">${formatPercentage(shootingPercentage)}</span></div>
  `;
}

export function renderBackboardStats(
  backboard: PlayerStatsSnapshot["backboard"] | undefined,
): string {
  return `
    <div class="stat-row"><span class="label">Hits</span><span class="value">${formatInteger(backboard?.count)}</span></div>
    <div class="stat-row"><span class="label">Since last</span><span class="value">${formatNumber(asNumber(backboard?.time_since_last_backboard), 2, "s")}</span></div>
  `;
}

export function renderDoubleTapStats(
  doubleTap: PlayerStatsSnapshot["double_tap"] | undefined,
): string {
  return `
    <div class="stat-row"><span class="label">Count</span><span class="value">${formatInteger(doubleTap?.count)}</span></div>
    <div class="stat-row"><span class="label">Since last</span><span class="value">${formatNumber(asNumber(doubleTap?.time_since_last_double_tap), 2, "s")}</span></div>
  `;
}

export function renderPassStats(pass: PlayerStatsSnapshot["pass"] | undefined): string {
  const averageDistance =
    pass && pass.completed_pass_count > 0
      ? pass.total_pass_distance / pass.completed_pass_count
      : undefined;
  const averageAdvance =
    pass && pass.completed_pass_count > 0
      ? pass.total_pass_advance / pass.completed_pass_count
      : undefined;
  return `
    <div class="stat-row"><span class="label">Completed</span><span class="value">${formatInteger(pass?.completed_pass_count)}</span></div>
    <div class="stat-row"><span class="label">Received</span><span class="value">${formatInteger(pass?.received_pass_count)}</span></div>
    <div class="stat-row"><span class="label">Avg distance</span><span class="value">${formatNumber(averageDistance, 0)}</span></div>
    <div class="stat-row"><span class="label">Avg advance</span><span class="value">${formatNumber(averageAdvance, 0)}</span></div>
    <div class="stat-row"><span class="label">Longest</span><span class="value">${formatNumber(pass?.longest_pass_distance, 0)}</span></div>
    <div class="stat-row"><span class="label">Since last</span><span class="value">${formatNumber(asNumber(pass?.time_since_last_completed_pass), 2, "s")}</span></div>
  `;
}

export function renderOneTimerStats(
  oneTimer: PlayerStatsSnapshot["one_timer"] | undefined,
): string {
  const averageBallSpeed =
    oneTimer && oneTimer.count > 0 ? oneTimer.total_ball_speed / oneTimer.count : undefined;
  const averagePassDistance =
    oneTimer && oneTimer.count > 0 ? oneTimer.total_pass_distance / oneTimer.count : undefined;
  return `
    <div class="stat-row"><span class="label">Attempts</span><span class="value">${formatInteger(oneTimer?.count)}</span></div>
    <div class="stat-row"><span class="label">Avg speed</span><span class="value">${formatNumber(averageBallSpeed, 0)}</span></div>
    <div class="stat-row"><span class="label">Fastest</span><span class="value">${formatNumber(oneTimer?.fastest_ball_speed, 0)}</span></div>
    <div class="stat-row"><span class="label">Avg pass distance</span><span class="value">${formatNumber(averagePassDistance, 0)}</span></div>
    <div class="stat-row"><span class="label">Since last</span><span class="value">${formatNumber(asNumber(oneTimer?.time_since_last_one_timer), 2, "s")}</span></div>
  `;
}

export function renderPinchStats(pinch: PlayerStatsSnapshot["pinch"] | undefined): string {
  const averageBallSpeed =
    pinch && pinch.count > 0 ? pinch.total_ball_speed / pinch.count : undefined;
  return `
    <div class="stat-row"><span class="label">Pinches</span><span class="value">${formatInteger(pinch?.count)}</span></div>
    <div class="stat-row"><span class="label">Floor</span><span class="value">${formatInteger(pinch?.floor_count)}</span></div>
    <div class="stat-row"><span class="label">Wall</span><span class="value">${formatInteger(pinch?.wall_count)}</span></div>
    <div class="stat-row"><span class="label">Ceiling</span><span class="value">${formatInteger(pinch?.ceiling_count)}</span></div>
    <div class="stat-row"><span class="label">Team</span><span class="value">${formatInteger(pinch?.teammate_count)}</span></div>
    <div class="stat-row"><span class="label">Avg speed</span><span class="value">${formatNumber(averageBallSpeed, 0)}</span></div>
    <div class="stat-row"><span class="label">Fastest</span><span class="value">${formatNumber(pinch?.fastest_ball_speed, 0)}</span></div>
    <div class="stat-row"><span class="label">Since last</span><span class="value">${formatNumber(asNumber(pinch?.time_since_last_pinch), 2, "s")}</span></div>
  `;
}

export function renderCeilingShotStats(
  ceilingShot: PlayerStatsSnapshot["ceiling_shot"] | undefined,
): string {
  const averageConfidence =
    ceilingShot && ceilingShot.count > 0
      ? ceilingShot.cumulative_confidence / ceilingShot.count
      : undefined;
  return `
    <div class="stat-row"><span class="label">Attempts</span><span class="value">${formatInteger(ceilingShot?.count)}</span></div>
    <div class="stat-row"><span class="label">High conf</span><span class="value">${formatInteger(ceilingShot?.high_confidence_count)}</span></div>
    <div class="stat-row"><span class="label">Last quality</span><span class="value">${formatNumber(asNumber(ceilingShot?.last_confidence), 0, "%")}</span></div>
    <div class="stat-row"><span class="label">Avg quality</span><span class="value">${formatNumber(averageConfidence, 0, "%")}</span></div>
    <div class="stat-row"><span class="label">Best quality</span><span class="value">${formatNumber(asNumber(ceilingShot?.best_confidence), 0, "%")}</span></div>
    <div class="stat-row"><span class="label">Since last</span><span class="value">${formatNumber(asNumber(ceilingShot?.time_since_last_ceiling_shot), 2, "s")}</span></div>
  `;
}

export function renderWallAerialStats(
  wallAerial: PlayerStatsSnapshot["wall_aerial"] | undefined,
): string {
  const averageConfidence =
    wallAerial && wallAerial.count > 0
      ? wallAerial.cumulative_confidence / wallAerial.count
      : undefined;
  const averageConfidencePercent = percentageFromUnit(averageConfidence);
  const averageSetup =
    wallAerial && wallAerial.count > 0
      ? wallAerial.cumulative_setup_duration / wallAerial.count
      : undefined;
  const averageTakeoffToTouch =
    wallAerial && wallAerial.count > 0
      ? wallAerial.cumulative_takeoff_to_touch_time / wallAerial.count
      : undefined;
  const averageTouchHeight =
    wallAerial && wallAerial.count > 0
      ? wallAerial.cumulative_touch_height / wallAerial.count
      : undefined;

  return `
    <div class="stat-row"><span class="label">Plays</span><span class="value">${formatInteger(wallAerial?.count)}</span></div>
    <div class="stat-row"><span class="label">High conf</span><span class="value">${formatInteger(wallAerial?.high_confidence_count)}</span></div>
    <div class="stat-row"><span class="label">Last quality</span><span class="value">${formatNumber(percentageFromUnit(wallAerial?.last_confidence), 0, "%")}</span></div>
    <div class="stat-row"><span class="label">Avg quality</span><span class="value">${formatNumber(averageConfidencePercent, 0, "%")}</span></div>
    <div class="stat-row"><span class="label">Avg setup</span><span class="value">${formatNumber(averageSetup, 2, "s")}</span></div>
    <div class="stat-row"><span class="label">Avg takeoff</span><span class="value">${formatNumber(averageTakeoffToTouch, 2, "s")}</span></div>
    <div class="stat-row"><span class="label">Avg height</span><span class="value">${formatNumber(averageTouchHeight, 0)}</span></div>
    <div class="stat-row"><span class="label">Since last</span><span class="value">${formatNumber(asNumber(wallAerial?.time_since_last_wall_aerial), 2, "s")}</span></div>
  `;
}

export function renderWallAerialShotStats(
  wallAerialShot: PlayerStatsSnapshot["wall_aerial_shot"] | undefined,
): string {
  const averageConfidence =
    wallAerialShot && wallAerialShot.count > 0
      ? wallAerialShot.cumulative_confidence / wallAerialShot.count
      : undefined;
  const averageTakeoffToShot =
    wallAerialShot && wallAerialShot.count > 0
      ? wallAerialShot.cumulative_takeoff_to_shot_time / wallAerialShot.count
      : undefined;
  const averageShotHeight =
    wallAerialShot && wallAerialShot.count > 0
      ? wallAerialShot.cumulative_shot_height / wallAerialShot.count
      : undefined;

  return `
    <div class="stat-row"><span class="label">Shots</span><span class="value">${formatInteger(wallAerialShot?.count)}</span></div>
    <div class="stat-row"><span class="label">High conf</span><span class="value">${formatInteger(wallAerialShot?.high_confidence_count)}</span></div>
    <div class="stat-row"><span class="label">Last quality</span><span class="value">${formatNumber(percentageFromUnit(wallAerialShot?.last_confidence), 0, "%")}</span></div>
    <div class="stat-row"><span class="label">Avg quality</span><span class="value">${formatNumber(percentageFromUnit(averageConfidence), 0, "%")}</span></div>
    <div class="stat-row"><span class="label">Avg takeoff</span><span class="value">${formatNumber(averageTakeoffToShot, 2, "s")}</span></div>
    <div class="stat-row"><span class="label">Avg height</span><span class="value">${formatNumber(averageShotHeight, 0)}</span></div>
    <div class="stat-row"><span class="label">Since last</span><span class="value">${formatNumber(asNumber(wallAerialShot?.time_since_last_wall_aerial_shot), 2, "s")}</span></div>
  `;
}

export function renderBallCarryStats(
  ballCarry: PlayerStatsSnapshot["ball_carry"] | undefined,
): string {
  const averageHorizontalGap =
    ballCarry && ballCarry.carry_count > 0
      ? ballCarry.average_horizontal_gap_sum / ballCarry.carry_count
      : undefined;
  return `
    <div class="stat-row"><span class="label">Carries</span><span class="value">${formatInteger(ballCarry?.carry_count)}</span></div>
    <div class="stat-row"><span class="label">Total time</span><span class="value">${formatNumber(ballCarry?.total_carry_time, 1, "s")}</span></div>
    <div class="stat-row"><span class="label">Longest</span><span class="value">${formatNumber(ballCarry?.longest_carry_time, 1, "s")}</span></div>
    <div class="stat-row"><span class="label">Furthest</span><span class="value">${formatNumber(ballCarry?.furthest_carry_distance, 0)}</span></div>
    <div class="stat-row"><span class="label">Avg gap</span><span class="value">${formatNumber(averageHorizontalGap, 0)}</span></div>
  `;
}

export function renderAirDribbleStats(
  airDribble: PlayerStatsSnapshot["air_dribble"] | undefined,
): string {
  const averageHorizontalGap =
    airDribble && airDribble.count > 0
      ? airDribble.average_horizontal_gap_sum / airDribble.count
      : undefined;
  const averageTouchCount =
    airDribble && airDribble.count > 0
      ? airDribble.total_touch_count / airDribble.count
      : undefined;
  return `
    <div class="stat-row"><span class="label">Air dribbles</span><span class="value">${formatInteger(airDribble?.count)}</span></div>
    <div class="stat-row"><span class="label">Ground to air</span><span class="value">${formatInteger(airDribble?.ground_to_air_count)}</span></div>
    <div class="stat-row"><span class="label">Wall to air</span><span class="value">${formatInteger(airDribble?.wall_to_air_count)}</span></div>
    <div class="stat-row"><span class="label">Avg touches</span><span class="value">${formatNumber(averageTouchCount, 1)}</span></div>
    <div class="stat-row"><span class="label">Max touches</span><span class="value">${formatInteger(airDribble?.max_touch_count)}</span></div>
    <div class="stat-row"><span class="label">Total time</span><span class="value">${formatNumber(airDribble?.total_time, 1, "s")}</span></div>
    <div class="stat-row"><span class="label">Longest</span><span class="value">${formatNumber(airDribble?.longest_time, 1, "s")}</span></div>
    <div class="stat-row"><span class="label">Furthest</span><span class="value">${formatNumber(airDribble?.furthest_distance, 0)}</span></div>
    <div class="stat-row"><span class="label">Avg gap</span><span class="value">${formatNumber(averageHorizontalGap, 0)}</span></div>
  `;
}

export function renderPowerslideStats(
  powerslide: PlayerStatsSnapshot["powerslide"] | undefined,
): string {
  const averageDuration =
    powerslide && powerslide.press_count > 0
      ? powerslide.total_duration / powerslide.press_count
      : undefined;
  return `
    <div class="stat-row"><span class="label">Presses</span><span class="value">${formatInteger(powerslide?.press_count)}</span></div>
    <div class="stat-row"><span class="label">Total time</span><span class="value">${formatNumber(powerslide?.total_duration, 1, "s")}</span></div>
    <div class="stat-row"><span class="label">Avg duration</span><span class="value">${formatNumber(averageDuration, 2, "s")}</span></div>
  `;
}

export function renderWhiffStats(whiff: PlayerStatsSnapshot["whiff"] | undefined): string {
  const averageClosestApproach =
    whiff && whiff.whiff_count > 0
      ? whiff.cumulative_closest_approach_distance / whiff.whiff_count
      : undefined;
  return `
    <div class="stat-row"><span class="label">Whiffs</span><span class="value">${formatInteger(whiff?.whiff_count)}</span></div>
    <div class="stat-row"><span class="label">Disrupted attempts</span><span class="value">${formatInteger(whiff?.disrupted_attempt_count)}</span></div>
    <div class="stat-row"><span class="label">Beaten to ball</span><span class="value">${formatInteger(whiff?.beaten_to_ball_count)}</span></div>
    <div class="stat-row"><span class="label">Grounded</span><span class="value">${formatInteger(whiff?.grounded_whiff_count)}</span></div>
    <div class="stat-row"><span class="label">Aerial</span><span class="value">${formatInteger(whiff?.aerial_whiff_count)}</span></div>
    <div class="stat-row"><span class="label">Dodge</span><span class="value">${formatInteger(whiff?.dodge_whiff_count)}</span></div>
    <div class="stat-row"><span class="label">Last closest</span><span class="value">${formatNumber(asNumber(whiff?.last_closest_approach_distance), 0)}</span></div>
    <div class="stat-row"><span class="label">Best closest</span><span class="value">${formatNumber(asNumber(whiff?.best_closest_approach_distance), 0)}</span></div>
    <div class="stat-row"><span class="label">Avg closest</span><span class="value">${formatNumber(averageClosestApproach, 0)}</span></div>
    <div class="stat-row"><span class="label">Since last</span><span class="value">${formatNumber(asNumber(whiff?.time_since_last_whiff), 2, "s")}</span></div>
  `;
}

export function renderDemoStats(demo: PlayerStatsSnapshot["demo"] | undefined): string {
  return `
    <div class="stat-row"><span class="label">Inflicted</span><span class="value">${formatInteger(demo?.demos_inflicted)}</span></div>
    <div class="stat-row"><span class="label">Taken</span><span class="value">${formatInteger(demo?.demos_taken)}</span></div>
  `;
}

export function renderBumpStats(bump: PlayerStatsSnapshot["bump"] | undefined): string {
  const averageStrength =
    bump && bump.bumps_inflicted > 0
      ? bump.cumulative_bump_strength / bump.bumps_inflicted
      : undefined;
  return `
    <div class="stat-row"><span class="label">Inflicted</span><span class="value">${formatInteger(bump?.bumps_inflicted)}</span></div>
    <div class="stat-row"><span class="label">Taken</span><span class="value">${formatInteger(bump?.bumps_taken)}</span></div>
    <div class="stat-row"><span class="label">Team inflicted</span><span class="value">${formatInteger(bump?.team_bumps_inflicted)}</span></div>
    <div class="stat-row"><span class="label">Team taken</span><span class="value">${formatInteger(bump?.team_bumps_taken)}</span></div>
    <div class="stat-row"><span class="label">Last strength</span><span class="value">${formatNumber(asNumber(bump?.last_bump_strength), 0)}</span></div>
    <div class="stat-row"><span class="label">Max strength</span><span class="value">${formatNumber(asNumber(bump?.max_bump_strength), 0)}</span></div>
    <div class="stat-row"><span class="label">Avg strength</span><span class="value">${formatNumber(averageStrength, 0)}</span></div>
  `;
}

export function renderDodgeResetStats(
  dodgeReset: PlayerStatsSnapshot["dodge_reset"] | undefined,
): string {
  return `
    <div class="stat-row"><span class="label">Refreshes</span><span class="value">${formatInteger(dodgeReset?.count)}</span></div>
    <div class="stat-row"><span class="label">On ball</span><span class="value">${formatInteger(dodgeReset?.on_ball_count)}</span></div>
  `;
}

export function renderFlipResetStats(
  flipReset: PlayerStatsSnapshot["flip_reset"] | undefined,
): string {
  const averageTimeToUse =
    flipReset && flipReset.count > 0 ? flipReset.total_time_to_use / flipReset.count : undefined;
  return `
    <div class="stat-row"><span class="label">Confirmed</span><span class="value">${formatInteger(flipReset?.count)}</span></div>
    <div class="stat-row"><span class="label">Avg use</span><span class="value">${formatNumber(averageTimeToUse, 2, "s")}</span></div>
    <div class="stat-row"><span class="label">Fastest use</span><span class="value">${formatNumber(asNumber(flipReset?.min_time_to_use), 2, "s")}</span></div>
  `;
}

export function renderFlickStats(flick: PlayerStatsSnapshot["flick"] | undefined): string {
  const averageConfidence =
    flick && flick.count > 0 ? flick.cumulative_confidence / flick.count : undefined;
  const averageSetupDuration =
    flick && flick.count > 0 ? flick.cumulative_setup_duration / flick.count : undefined;
  const averageBallSpeedChange =
    flick && flick.count > 0 ? flick.cumulative_ball_speed_change / flick.count : undefined;
  return `
    <div class="stat-row"><span class="label">Attempts</span><span class="value">${formatInteger(flick?.count)}</span></div>
    <div class="stat-row"><span class="label">High conf</span><span class="value">${formatInteger(flick?.high_confidence_count)}</span></div>
    <div class="stat-row"><span class="label">Last quality</span><span class="value">${formatNumber(asNumber(flick?.last_confidence), 0, "%")}</span></div>
    <div class="stat-row"><span class="label">Avg quality</span><span class="value">${formatNumber(averageConfidence, 0, "%")}</span></div>
    <div class="stat-row"><span class="label">Avg setup</span><span class="value">${formatNumber(averageSetupDuration, 2, "s")}</span></div>
    <div class="stat-row"><span class="label">Avg impulse</span><span class="value">${formatNumber(averageBallSpeedChange, 0, "uu/s")}</span></div>
    <div class="stat-row"><span class="label">Since last</span><span class="value">${formatNumber(asNumber(flick?.time_since_last_flick), 2, "s")}</span></div>
  `;
}

function formatSpeedFlipFlaw(flaw: string | null | undefined): string {
  if (!flaw) {
    return "—";
  }
  return flaw.replaceAll("_", " ");
}

function formatSpeedFlipFlawDistribution(
  speedFlip: PlayerStatsSnapshot["speed_flip"] | undefined,
): string {
  const entries = speedFlip?.labeled_event_counts?.entries;
  if (!entries?.length) {
    return "—";
  }
  const flawTotals = new Map<string, number>();
  for (const entry of entries) {
    const flawLabel = entry.labels.find((label) => label.key === "primary_flaw")?.value;
    if (!flawLabel || flawLabel === "clean") {
      continue;
    }
    flawTotals.set(flawLabel, (flawTotals.get(flawLabel) ?? 0) + entry.count);
  }
  if (flawTotals.size === 0) {
    return "none";
  }
  return [...flawTotals.entries()]
    .sort((left, right) => right[1] - left[1] || left[0].localeCompare(right[0]))
    .slice(0, 3)
    .map(([flaw, count]) => `${flaw.replaceAll("_", " ")} (${count})`)
    .join(", ");
}

export function renderSpeedFlipStats(
  speedFlip: PlayerStatsSnapshot["speed_flip"] | undefined,
): string {
  const count = speedFlip?.count ?? 0;
  const averageQuality = speedFlip && count > 0 ? speedFlip.cumulative_quality / count : undefined;
  const cleanRate = speedFlip && count > 0 ? (speedFlip.clean_count * 100) / count : undefined;
  const lastQualityPercent = percentageFromUnit(speedFlip?.last_quality);
  const averageQualityPercent = percentageFromUnit(averageQuality);
  const bestQualityPercent = percentageFromUnit(speedFlip?.best_quality);
  const avgCancelMs =
    speedFlip && speedFlip.cancel_onset_sample_count > 0
      ? speedFlip.cumulative_cancel_onset_ms / speedFlip.cancel_onset_sample_count
      : undefined;
  const avgDodgeAngle =
    speedFlip && speedFlip.dodge_angle_sample_count > 0
      ? speedFlip.cumulative_dodge_angle_degrees / speedFlip.dodge_angle_sample_count
      : undefined;
  const qualitySamples = speedFlip?.quality_sample_count ?? 0;
  const avgCancelTimingPercent =
    speedFlip && qualitySamples > 0
      ? percentageFromUnit(speedFlip.cumulative_cancel_timing_score / qualitySamples)
      : undefined;
  const avgCancelHoldPercent =
    speedFlip && qualitySamples > 0
      ? percentageFromUnit(speedFlip.cumulative_cancel_hold_score / qualitySamples)
      : undefined;
  const avgDodgeAngleScorePercent =
    speedFlip && qualitySamples > 0
      ? percentageFromUnit(speedFlip.cumulative_dodge_angle_score / qualitySamples)
      : undefined;
  const avgJumpCrispnessPercent =
    speedFlip && qualitySamples > 0
      ? percentageFromUnit(speedFlip.cumulative_jump_crispness_score / qualitySamples)
      : undefined;
  const avgRecoveryPercent =
    speedFlip && qualitySamples > 0
      ? percentageFromUnit(speedFlip.cumulative_recovery_score / qualitySamples)
      : undefined;
  const avgBoostEffPercent =
    speedFlip && speedFlip.boost_efficiency_sample_count > 0
      ? percentageFromUnit(
          speedFlip.cumulative_boost_efficiency_score / speedFlip.boost_efficiency_sample_count,
        )
      : undefined;
  const avgPreTurn =
    speedFlip && qualitySamples > 0
      ? speedFlip.cumulative_pre_turn_angle_degrees / qualitySamples
      : undefined;
  const avgMaxHeight =
    speedFlip && qualitySamples > 0 ? speedFlip.cumulative_max_height / qualitySamples : undefined;
  const avgJumpDelayMs =
    speedFlip && speedFlip.first_jump_delay_sample_count > 0
      ? (speedFlip.cumulative_first_jump_delay_seconds / speedFlip.first_jump_delay_sample_count) *
        1000
      : undefined;
  const qualityBandSummary =
    speedFlip && count > 0
      ? `${speedFlip.elite_quality_count} / ${speedFlip.solid_quality_count} / ${speedFlip.rough_quality_count}`
      : "—";
  const cleanSummary =
    speedFlip && count > 0
      ? `${speedFlip.clean_count} (${formatPercentage(cleanRate)})`
      : formatInteger(speedFlip?.clean_count);

  return `
    <div class="stat-row"><span class="label">Attempts</span><span class="value">${formatInteger(speedFlip?.count)}</span></div>
    <div class="stat-row"><span class="label">Clean</span><span class="value">${cleanSummary}</span></div>
    <div class="stat-row"><span class="label">Elite / Solid / Rough</span><span class="value">${qualityBandSummary}</span></div>
    <div class="stat-row"><span class="label">Boosted / boostless</span><span class="value">${formatInteger(speedFlip?.boosted_count)} / ${formatInteger(speedFlip?.boostless_count)}</span></div>
    <div class="stat-row"><span class="label">Kickoff / supersonic</span><span class="value">${formatInteger(speedFlip?.kickoff_count)} / ${formatInteger(speedFlip?.supersonic_count)}</span></div>
    <div class="stat-row"><span class="label">Last / Avg / Best</span><span class="value">${formatNumber(lastQualityPercent, 0, "%")} / ${formatNumber(averageQualityPercent, 0, "%")} / ${formatNumber(bestQualityPercent, 0, "%")}</span></div>
    <div class="stat-row"><span class="label">Cancel avg / best</span><span class="value">${formatNumber(avgCancelMs, 0, "ms")} / ${formatNumber(asNumber(speedFlip?.best_cancel_onset_ms), 0, "ms")}</span></div>
    <div class="stat-row"><span class="label">Avg angle / pre-turn</span><span class="value">${formatNumber(avgDodgeAngle, 1, "°")} / ${formatNumber(avgPreTurn, 1, "°")}</span></div>
    <div class="stat-row"><span class="label">Jump delay / height</span><span class="value">${formatNumber(avgJumpDelayMs, 0, "ms")} / ${formatNumber(avgMaxHeight, 0, "uu")}</span></div>
    <div class="stat-row"><span class="label">Sub: timing / hold</span><span class="value">${formatNumber(avgCancelTimingPercent, 0, "%")} / ${formatNumber(avgCancelHoldPercent, 0, "%")}</span></div>
    <div class="stat-row"><span class="label">Sub: angle / jump</span><span class="value">${formatNumber(avgDodgeAngleScorePercent, 0, "%")} / ${formatNumber(avgJumpCrispnessPercent, 0, "%")}</span></div>
    <div class="stat-row"><span class="label">Sub: recov / boost</span><span class="value">${formatNumber(avgRecoveryPercent, 0, "%")} / ${formatNumber(avgBoostEffPercent, 0, "%")}</span></div>
    <div class="stat-row"><span class="label">Top flaws</span><span class="value">${formatSpeedFlipFlawDistribution(speedFlip)}</span></div>
    <div class="stat-row"><span class="label">Last feedback</span><span class="value">${formatSpeedFlipFlaw(speedFlip?.last_primary_flaw)}</span></div>
    <div class="stat-row"><span class="label">Since last</span><span class="value">${formatNumber(asNumber(speedFlip?.time_since_last_speed_flip), 2, "s")}</span></div>
  `;
}

export function renderHalfFlipStats(
  halfFlip: PlayerStatsSnapshot["half_flip"] | undefined,
): string {
  const averageQuality =
    halfFlip && halfFlip.count > 0 ? halfFlip.cumulative_quality / halfFlip.count : undefined;
  const lastQualityPercent = percentageFromUnit(halfFlip?.last_quality);
  const averageQualityPercent = percentageFromUnit(averageQuality);
  const bestQualityPercent = percentageFromUnit(halfFlip?.best_quality);
  return `
    <div class="stat-row"><span class="label">Attempts</span><span class="value">${formatInteger(halfFlip?.count)}</span></div>
    <div class="stat-row"><span class="label">High conf</span><span class="value">${formatInteger(halfFlip?.high_confidence_count)}</span></div>
    <div class="stat-row"><span class="label">Last quality</span><span class="value">${formatNumber(lastQualityPercent, 0, "%")}</span></div>
    <div class="stat-row"><span class="label">Avg quality</span><span class="value">${formatNumber(averageQualityPercent, 0, "%")}</span></div>
    <div class="stat-row"><span class="label">Best quality</span><span class="value">${formatNumber(bestQualityPercent, 0, "%")}</span></div>
    <div class="stat-row"><span class="label">Since last</span><span class="value">${formatNumber(asNumber(halfFlip?.time_since_last_half_flip), 2, "s")}</span></div>
  `;
}

export function renderWavedashStats(wavedash: PlayerStatsSnapshot["wavedash"] | undefined): string {
  const averageQuality =
    wavedash && wavedash.count > 0 ? wavedash.cumulative_quality / wavedash.count : undefined;
  const lastQualityPercent = percentageFromUnit(wavedash?.last_quality);
  const averageQualityPercent = percentageFromUnit(averageQuality);
  const bestQualityPercent = percentageFromUnit(wavedash?.best_quality);
  return `
    <div class="stat-row"><span class="label">Attempts</span><span class="value">${formatInteger(wavedash?.count)}</span></div>
    <div class="stat-row"><span class="label">High conf</span><span class="value">${formatInteger(wavedash?.high_confidence_count)}</span></div>
    <div class="stat-row"><span class="label">Last quality</span><span class="value">${formatNumber(lastQualityPercent, 0, "%")}</span></div>
    <div class="stat-row"><span class="label">Avg quality</span><span class="value">${formatNumber(averageQualityPercent, 0, "%")}</span></div>
    <div class="stat-row"><span class="label">Best quality</span><span class="value">${formatNumber(bestQualityPercent, 0, "%")}</span></div>
    <div class="stat-row"><span class="label">Since last</span><span class="value">${formatNumber(asNumber(wavedash?.time_since_last_wavedash), 2, "s")}</span></div>
  `;
}

export function renderBoostStats(boost: PlayerStatsSnapshot["boost"] | undefined): string {
  const avgBoost =
    boost && boost.tracked_time > 0
      ? toBoostDisplayUnits(boost.boost_integral / boost.tracked_time).toFixed(0)
      : "?";
  const trackedTime = asNumber(boost?.tracked_time);

  return `
    <div class="stat-row"><span class="label">Collected</span><span class="value">${formatCollectedWithRespawnBound(boost?.amount_collected, boost?.amount_respawned)}</span></div>
    <div class="stat-row"><span class="label">Inactive collected</span><span class="value">${formatBoostDisplayAmount(boost?.amount_collected_inactive)}</span></div>
    <div class="stat-row"><span class="label">Big pads amt</span><span class="value">${formatBoostDisplayAmount(boost?.amount_collected_big)}</span></div>
    <div class="stat-row"><span class="label">Small pads amt</span><span class="value">${formatBoostDisplayAmount(boost?.amount_collected_small)}</span></div>
    <div class="stat-row"><span class="label">Respawns</span><span class="value">${formatBoostDisplayAmount(boost?.amount_respawned)}</span></div>
    <div class="stat-row"><span class="label">Overfill</span><span class="value">${formatBoostDisplayAmount(boost?.overfill_total)}</span></div>
    <div class="stat-row"><span class="label">Used</span><span class="value">${formatBoostDisplayAmount(boost?.amount_used)}</span></div>
    <div class="stat-row"><span class="label">Used ground</span><span class="value">${formatBoostDisplayAmount(boost?.amount_used_while_grounded)}</span></div>
    <div class="stat-row"><span class="label">Used air</span><span class="value">${formatBoostDisplayAmount(boost?.amount_used_while_airborne)}</span></div>
    <div class="stat-row"><span class="label">Big pads</span><span class="value">${boost?.big_pads_collected ?? "?"}</span></div>
    <div class="stat-row"><span class="label">Small pads</span><span class="value">${boost?.small_pads_collected ?? "?"}</span></div>
    <div class="stat-row"><span class="label">Inactive big pads</span><span class="value">${boost?.big_pads_collected_inactive ?? "?"}</span></div>
    <div class="stat-row"><span class="label">Inactive small pads</span><span class="value">${boost?.small_pads_collected_inactive ?? "?"}</span></div>
    <div class="stat-row"><span class="label">Stolen</span><span class="value">${formatBoostDisplayAmount(boost?.amount_stolen)}</span></div>
    <div class="stat-row"><span class="label">Avg boost</span><span class="value">${avgBoost}</span></div>
    <div class="stat-row"><span class="label">Time @ 0</span><span class="value">${formatTimeShareFromTrackedTime(asNumber(boost?.time_zero_boost), trackedTime)}</span></div>
    <div class="stat-row"><span class="label">Time 0-25</span><span class="value">${formatTimeShareFromTrackedTime(asNumber(boost?.time_boost_0_25), trackedTime)}</span></div>
    <div class="stat-row"><span class="label">Time 25-50</span><span class="value">${formatTimeShareFromTrackedTime(asNumber(boost?.time_boost_25_50), trackedTime)}</span></div>
    <div class="stat-row"><span class="label">Time 50-75</span><span class="value">${formatTimeShareFromTrackedTime(asNumber(boost?.time_boost_50_75), trackedTime)}</span></div>
    <div class="stat-row"><span class="label">Time 75-100</span><span class="value">${formatTimeShareFromTrackedTime(asNumber(boost?.time_boost_75_100), trackedTime)}</span></div>
    <div class="stat-row"><span class="label">Time @ 100</span><span class="value">${formatTimeShareFromTrackedTime(asNumber(boost?.time_hundred_boost), trackedTime)}</span></div>
  `;
}
