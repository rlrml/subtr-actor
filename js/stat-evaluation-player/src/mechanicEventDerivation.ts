import type { HalfFlipEvent } from "./generated/HalfFlipEvent.ts";
import type { HalfFlipStats } from "./generated/HalfFlipStats.ts";
import type { LabeledCounts } from "./generated/LabeledCounts.ts";
import type { SpeedFlipEvent } from "./generated/SpeedFlipEvent.ts";
import type { SpeedFlipFlaw } from "./generated/SpeedFlipFlaw.ts";
import type { SpeedFlipStats } from "./generated/SpeedFlipStats.ts";
import type { StatLabel } from "./generated/StatLabel.ts";
import type { WavedashEvent } from "./generated/WavedashEvent.ts";
import type { WavedashStats } from "./generated/WavedashStats.ts";
import type { StatsFrame, MaterializedStatsTimeline } from "./statsTimeline.ts";
import { statsEventPayloads } from "./statsTimeline.ts";
import {
  addF32,
  cloneLabeledCounts,
  compareAscii,
  f32,
  incrementLabeledCounts,
  remoteIdKey,
} from "./derivationUtils.ts";

const SPEED_FLIP_HIGH_CONFIDENCE = 0.75;
const HALF_FLIP_HIGH_CONFIDENCE = 0.78;
const WAVEDASH_HIGH_CONFIDENCE = 0.75;

type PlayerEvent = { frame: number; time: number; player: unknown; confidence: number };
type ResolvedPlayerEvent = PlayerEvent & { resolved_frame: number; resolved_time: number };

function sortEvents<T extends PlayerEvent>(events: readonly T[]): T[] {
  return [...events].sort((left, right) => {
    if (left.frame !== right.frame) {
      return left.frame - right.frame;
    }
    if (left.time !== right.time) {
      return left.time - right.time;
    }
    return compareAscii(remoteIdKey(left.player), remoteIdKey(right.player));
  });
}

function sortResolvedEvents<T extends ResolvedPlayerEvent>(events: readonly T[]): T[] {
  return [...events].sort((left, right) => {
    if (left.resolved_frame !== right.resolved_frame) {
      return left.resolved_frame - right.resolved_frame;
    }
    if (left.resolved_time !== right.resolved_time) {
      return left.resolved_time - right.resolved_time;
    }
    if (left.frame !== right.frame) {
      return left.frame - right.frame;
    }
    if (left.time !== right.time) {
      return left.time - right.time;
    }
    return compareAscii(remoteIdKey(left.player), remoteIdKey(right.player));
  });
}

interface QualityMechanicAccumulator {
  count: number;
  highConfidenceCount: number;
  lastTime: number | null;
  lastFrame: number | null;
  lastResolvedTime: number | null;
  lastResolvedFrame: number | null;
  lastQuality: number | null;
  bestQuality: number;
  cumulativeQuality: number;
  labeledCounts: LabeledCounts;
  labeledCountsVersion: number;
  labeledCountsSnapshotVersion: number;
  labeledCountsSnapshot: LabeledCounts | undefined;
}

function createQualityMechanicAccumulator(): QualityMechanicAccumulator {
  return {
    count: 0,
    highConfidenceCount: 0,
    lastTime: null,
    lastFrame: null,
    lastResolvedTime: null,
    lastResolvedFrame: null,
    lastQuality: null,
    bestQuality: 0,
    cumulativeQuality: 0,
    labeledCounts: { entries: [] },
    labeledCountsVersion: 0,
    labeledCountsSnapshotVersion: -1,
    labeledCountsSnapshot: undefined,
  };
}

function getLabeledCountsSnapshot(
  accumulator: QualityMechanicAccumulator | undefined,
): LabeledCounts | undefined {
  if (!accumulator || accumulator.labeledCounts.entries.length === 0) {
    return undefined;
  }
  if (accumulator.labeledCountsSnapshotVersion !== accumulator.labeledCountsVersion) {
    accumulator.labeledCountsSnapshot = cloneLabeledCounts(accumulator.labeledCounts);
    accumulator.labeledCountsSnapshotVersion = accumulator.labeledCountsVersion;
  }
  return accumulator.labeledCountsSnapshot;
}

function confidenceBandLabel(confidence: number, highConfidenceThreshold: number): StatLabel {
  return {
    key: "confidence_band",
    value: confidence >= highConfidenceThreshold ? "high" : "standard",
  };
}

function incrementLabeledCount(counts: LabeledCounts, labels: readonly StatLabel[]): void {
  incrementLabeledCounts(counts, labels);
}

function applyQualityMechanicEvent(
  accumulator: QualityMechanicAccumulator,
  event: PlayerEvent,
  resolvedFrame: number,
  resolvedTime: number,
  highConfidenceThreshold: number,
): void {
  accumulator.count += 1;
  if (event.confidence >= highConfidenceThreshold) {
    accumulator.highConfidenceCount += 1;
  }
  incrementLabeledCount(accumulator.labeledCounts, [
    confidenceBandLabel(event.confidence, highConfidenceThreshold),
  ]);
  accumulator.labeledCountsVersion += 1;
  accumulator.lastTime = event.time;
  accumulator.lastFrame = event.frame;
  accumulator.lastResolvedTime = resolvedTime;
  accumulator.lastResolvedFrame = resolvedFrame;
  accumulator.lastQuality = event.confidence;
  accumulator.bestQuality = Math.max(accumulator.bestQuality, event.confidence);
  accumulator.cumulativeQuality = addF32(accumulator.cumulativeQuality, event.confidence);
}

function timeSinceLast(
  accumulator: QualityMechanicAccumulator | undefined,
  frame: StatsFrame,
): number | null {
  if (accumulator?.lastTime == null) {
    return null;
  }
  if (accumulator.lastResolvedFrame === frame.frame_number) {
    return 0;
  }
  return Math.max(0, f32(f32(frame.time) - f32(accumulator.lastTime)));
}

function framesSinceLast(
  accumulator: QualityMechanicAccumulator | undefined,
  frame: StatsFrame,
): number | null {
  if (accumulator?.lastFrame == null) {
    return null;
  }
  if (accumulator.lastResolvedFrame === frame.frame_number) {
    return 0;
  }
  return Math.max(0, frame.frame_number - accumulator.lastFrame);
}

const SPEED_FLIP_ELITE_QUALITY = 0.85;
const SPEED_FLIP_SOLID_QUALITY = 0.7;
const RL_SUPERSONIC_SPEED = 2200;

interface SpeedFlipAccumulator extends QualityMechanicAccumulator {
  cleanCount: number;
  eliteQualityCount: number;
  solidQualityCount: number;
  roughQualityCount: number;
  boostedCount: number;
  boostlessCount: number;
  kickoffCount: number;
  supersonicCount: number;
  noseScrapeCount: number;
  lastCancelOnsetMs: number | null;
  bestCancelOnsetMs: number | null;
  cumulativeCancelOnsetMs: number;
  cancelOnsetSampleCount: number;
  lastDodgeAngleDegrees: number | null;
  cumulativeDodgeAngleDegrees: number;
  dodgeAngleSampleCount: number;
  qualitySampleCount: number;
  cumulativeCancelTimingScore: number;
  cumulativeCancelHoldScore: number;
  cumulativeDodgeAngleScore: number;
  cumulativeJumpCrispnessScore: number;
  cumulativeRecoveryScore: number;
  cumulativeBoostEfficiencyScore: number;
  boostEfficiencySampleCount: number;
  cumulativePreTurnAngleDegrees: number;
  cumulativeMaxHeight: number;
  cumulativeFirstJumpDelaySeconds: number;
  firstJumpDelaySampleCount: number;
  lastPrimaryFlaw: SpeedFlipFlaw | null;
}

function createSpeedFlipAccumulator(): SpeedFlipAccumulator {
  return {
    ...createQualityMechanicAccumulator(),
    cleanCount: 0,
    eliteQualityCount: 0,
    solidQualityCount: 0,
    roughQualityCount: 0,
    boostedCount: 0,
    boostlessCount: 0,
    kickoffCount: 0,
    supersonicCount: 0,
    noseScrapeCount: 0,
    lastCancelOnsetMs: null,
    bestCancelOnsetMs: null,
    cumulativeCancelOnsetMs: 0,
    cancelOnsetSampleCount: 0,
    lastDodgeAngleDegrees: null,
    cumulativeDodgeAngleDegrees: 0,
    dodgeAngleSampleCount: 0,
    qualitySampleCount: 0,
    cumulativeCancelTimingScore: 0,
    cumulativeCancelHoldScore: 0,
    cumulativeDodgeAngleScore: 0,
    cumulativeJumpCrispnessScore: 0,
    cumulativeRecoveryScore: 0,
    cumulativeBoostEfficiencyScore: 0,
    boostEfficiencySampleCount: 0,
    cumulativePreTurnAngleDegrees: 0,
    cumulativeMaxHeight: 0,
    cumulativeFirstJumpDelaySeconds: 0,
    firstJumpDelaySampleCount: 0,
    lastPrimaryFlaw: null,
  };
}

function speedFlipQualityBandLabel(score: number): StatLabel {
  return {
    key: "quality_band",
    value:
      score >= SPEED_FLIP_ELITE_QUALITY
        ? "elite"
        : score >= SPEED_FLIP_SOLID_QUALITY
          ? "solid"
          : "rough",
  };
}

function applySpeedFlipEvent(accumulator: SpeedFlipAccumulator, event: SpeedFlipEvent): void {
  const qualityScore = event.quality?.overall_score ?? event.confidence;
  const boostMode = event.quality?.boost_mode ?? "boostless";
  const primaryFlaw: SpeedFlipFlaw =
    event.quality?.primary_flaw ??
    (event.confidence >= SPEED_FLIP_HIGH_CONFIDENCE ? "clean" : "weak_cancel");
  accumulator.count += 1;
  if (event.confidence >= SPEED_FLIP_HIGH_CONFIDENCE) {
    accumulator.highConfidenceCount += 1;
  }
  incrementLabeledCount(accumulator.labeledCounts, [
    confidenceBandLabel(event.confidence, SPEED_FLIP_HIGH_CONFIDENCE),
    speedFlipQualityBandLabel(qualityScore),
    { key: "boost_mode", value: boostMode },
    { key: "primary_flaw", value: primaryFlaw },
  ]);
  accumulator.labeledCountsVersion += 1;
  accumulator.lastTime = event.time;
  accumulator.lastFrame = event.frame;
  accumulator.lastResolvedTime = event.resolved_time;
  accumulator.lastResolvedFrame = event.resolved_frame;
  accumulator.lastQuality = qualityScore;
  accumulator.bestQuality = Math.max(accumulator.bestQuality, qualityScore);
  accumulator.cumulativeQuality = addF32(accumulator.cumulativeQuality, qualityScore);
  if (qualityScore >= SPEED_FLIP_ELITE_QUALITY) {
    accumulator.eliteQualityCount += 1;
  } else if (qualityScore >= SPEED_FLIP_SOLID_QUALITY) {
    accumulator.solidQualityCount += 1;
  } else {
    accumulator.roughQualityCount += 1;
  }
  if (event.time_since_kickoff_start > 0) {
    accumulator.kickoffCount += 1;
  }
  if (event.quality) {
    accumulator.qualitySampleCount += 1;
    accumulator.cumulativeCancelTimingScore = addF32(
      accumulator.cumulativeCancelTimingScore,
      event.quality.cancel_timing_score,
    );
    accumulator.cumulativeCancelHoldScore = addF32(
      accumulator.cumulativeCancelHoldScore,
      event.quality.cancel_hold_score,
    );
    accumulator.cumulativeDodgeAngleScore = addF32(
      accumulator.cumulativeDodgeAngleScore,
      event.quality.dodge_angle_score,
    );
    accumulator.cumulativeJumpCrispnessScore = addF32(
      accumulator.cumulativeJumpCrispnessScore,
      event.quality.jump_crispness_score,
    );
    accumulator.cumulativeRecoveryScore = addF32(
      accumulator.cumulativeRecoveryScore,
      event.quality.recovery_score,
    );
    accumulator.cumulativePreTurnAngleDegrees = addF32(
      accumulator.cumulativePreTurnAngleDegrees,
      event.quality.pre_turn_angle_degrees,
    );
    accumulator.cumulativeMaxHeight = addF32(
      accumulator.cumulativeMaxHeight,
      event.quality.max_height_during_dodge,
    );
    if (event.quality.boost_efficiency_score != null) {
      accumulator.cumulativeBoostEfficiencyScore = addF32(
        accumulator.cumulativeBoostEfficiencyScore,
        event.quality.boost_efficiency_score,
      );
      accumulator.boostEfficiencySampleCount += 1;
    }
    if (event.quality.first_jump_to_dodge_seconds != null) {
      accumulator.cumulativeFirstJumpDelaySeconds = addF32(
        accumulator.cumulativeFirstJumpDelaySeconds,
        event.quality.first_jump_to_dodge_seconds,
      );
      accumulator.firstJumpDelaySampleCount += 1;
    }
    if (event.quality.reached_supersonic) {
      accumulator.supersonicCount += 1;
    }
    if (event.quality.nose_scrape_detected) {
      accumulator.noseScrapeCount += 1;
    }
    if (event.quality.primary_flaw === "clean") {
      accumulator.cleanCount += 1;
    }
    if (event.quality.boost_mode === "boosted") {
      accumulator.boostedCount += 1;
    } else {
      accumulator.boostlessCount += 1;
    }
    if (event.quality.cancel_onset_ms != null) {
      accumulator.lastCancelOnsetMs = event.quality.cancel_onset_ms;
      accumulator.bestCancelOnsetMs =
        accumulator.bestCancelOnsetMs == null
          ? event.quality.cancel_onset_ms
          : Math.min(accumulator.bestCancelOnsetMs, event.quality.cancel_onset_ms);
      accumulator.cumulativeCancelOnsetMs = addF32(
        accumulator.cumulativeCancelOnsetMs,
        event.quality.cancel_onset_ms,
      );
      accumulator.cancelOnsetSampleCount += 1;
    }
    if (event.quality.dodge_angle_off_forward_degrees != null) {
      accumulator.lastDodgeAngleDegrees = event.quality.dodge_angle_off_forward_degrees;
      accumulator.cumulativeDodgeAngleDegrees = addF32(
        accumulator.cumulativeDodgeAngleDegrees,
        event.quality.dodge_angle_off_forward_degrees,
      );
      accumulator.dodgeAngleSampleCount += 1;
    }
    accumulator.lastPrimaryFlaw = event.quality.primary_flaw;
  } else {
    if (event.confidence >= SPEED_FLIP_HIGH_CONFIDENCE) {
      accumulator.cleanCount += 1;
    }
    accumulator.boostlessCount += 1;
    if (event.max_speed >= RL_SUPERSONIC_SPEED) {
      accumulator.supersonicCount += 1;
    }
  }
}

function buildSpeedFlipStats(
  accumulator: SpeedFlipAccumulator | undefined,
  frame: StatsFrame,
  isLastPlayer: boolean,
): SpeedFlipStats {
  const speedFlipLabeledCounts = getLabeledCountsSnapshot(accumulator);
  const result: SpeedFlipStats = {
    count: accumulator?.count ?? 0,
    high_confidence_count: accumulator?.highConfidenceCount ?? 0,
    is_last_speed_flip: isLastPlayer,
    last_speed_flip_time: accumulator?.lastTime ?? null,
    last_speed_flip_frame: accumulator?.lastFrame ?? null,
    time_since_last_speed_flip: timeSinceLast(accumulator, frame),
    frames_since_last_speed_flip: framesSinceLast(accumulator, frame),
    last_quality: accumulator?.lastQuality ?? null,
    best_quality: accumulator?.bestQuality ?? 0,
    cumulative_quality: accumulator?.cumulativeQuality ?? 0,
    clean_count: accumulator?.cleanCount ?? 0,
    elite_quality_count: accumulator?.eliteQualityCount ?? 0,
    solid_quality_count: accumulator?.solidQualityCount ?? 0,
    rough_quality_count: accumulator?.roughQualityCount ?? 0,
    boosted_count: accumulator?.boostedCount ?? 0,
    boostless_count: accumulator?.boostlessCount ?? 0,
    kickoff_count: accumulator?.kickoffCount ?? 0,
    supersonic_count: accumulator?.supersonicCount ?? 0,
    nose_scrape_count: accumulator?.noseScrapeCount ?? 0,
    last_cancel_onset_ms: accumulator?.lastCancelOnsetMs ?? null,
    best_cancel_onset_ms: accumulator?.bestCancelOnsetMs ?? null,
    cumulative_cancel_onset_ms: accumulator?.cumulativeCancelOnsetMs ?? 0,
    cancel_onset_sample_count: accumulator?.cancelOnsetSampleCount ?? 0,
    last_dodge_angle_degrees: accumulator?.lastDodgeAngleDegrees ?? null,
    cumulative_dodge_angle_degrees: accumulator?.cumulativeDodgeAngleDegrees ?? 0,
    dodge_angle_sample_count: accumulator?.dodgeAngleSampleCount ?? 0,
    quality_sample_count: accumulator?.qualitySampleCount ?? 0,
    cumulative_cancel_timing_score: accumulator?.cumulativeCancelTimingScore ?? 0,
    cumulative_cancel_hold_score: accumulator?.cumulativeCancelHoldScore ?? 0,
    cumulative_dodge_angle_score: accumulator?.cumulativeDodgeAngleScore ?? 0,
    cumulative_jump_crispness_score: accumulator?.cumulativeJumpCrispnessScore ?? 0,
    cumulative_recovery_score: accumulator?.cumulativeRecoveryScore ?? 0,
    cumulative_boost_efficiency_score: accumulator?.cumulativeBoostEfficiencyScore ?? 0,
    boost_efficiency_sample_count: accumulator?.boostEfficiencySampleCount ?? 0,
    cumulative_pre_turn_angle_degrees: accumulator?.cumulativePreTurnAngleDegrees ?? 0,
    cumulative_max_height: accumulator?.cumulativeMaxHeight ?? 0,
    cumulative_first_jump_delay_seconds: accumulator?.cumulativeFirstJumpDelaySeconds ?? 0,
    first_jump_delay_sample_count: accumulator?.firstJumpDelaySampleCount ?? 0,
    last_primary_flaw: accumulator?.lastPrimaryFlaw ?? null,
  };
  if (speedFlipLabeledCounts) {
    result.labeled_event_counts = speedFlipLabeledCounts;
  }
  return result;
}

function buildHalfFlipStats(
  accumulator: QualityMechanicAccumulator | undefined,
  frame: StatsFrame,
  isLastPlayer: boolean,
): HalfFlipStats {
  const halfFlipLabeledCounts = getLabeledCountsSnapshot(accumulator);
  const result: HalfFlipStats = {
    count: accumulator?.count ?? 0,
    high_confidence_count: accumulator?.highConfidenceCount ?? 0,
    is_last_half_flip: isLastPlayer,
    last_half_flip_time: accumulator?.lastTime ?? null,
    last_half_flip_frame: accumulator?.lastFrame ?? null,
    time_since_last_half_flip: timeSinceLast(accumulator, frame),
    frames_since_last_half_flip: framesSinceLast(accumulator, frame),
    last_quality: accumulator?.lastQuality ?? null,
    best_quality: accumulator?.bestQuality ?? 0,
    cumulative_quality: accumulator?.cumulativeQuality ?? 0,
  };
  if (halfFlipLabeledCounts) {
    result.labeled_event_counts = halfFlipLabeledCounts;
  }
  return result;
}

function buildWavedashStats(
  accumulator: QualityMechanicAccumulator | undefined,
  frame: StatsFrame,
  isLastPlayer: boolean,
): WavedashStats {
  const wavedashLabeledCounts = getLabeledCountsSnapshot(accumulator);
  const result: WavedashStats = {
    count: accumulator?.count ?? 0,
    high_confidence_count: accumulator?.highConfidenceCount ?? 0,
    is_last_wavedash: isLastPlayer,
    last_wavedash_time: accumulator?.lastTime ?? null,
    last_wavedash_frame: accumulator?.lastFrame ?? null,
    time_since_last_wavedash: timeSinceLast(accumulator, frame),
    frames_since_last_wavedash: framesSinceLast(accumulator, frame),
    last_quality: accumulator?.lastQuality ?? null,
    best_quality: accumulator?.bestQuality ?? 0,
    cumulative_quality: accumulator?.cumulativeQuality ?? 0,
  };
  if (wavedashLabeledCounts) {
    result.labeled_event_counts = wavedashLabeledCounts;
  }
  return result;
}

const ZERO_FRAME = { frame_number: 0, time: 0 } as StatsFrame;
const EMPTY_SPEED_FLIP_STATS: SpeedFlipStats = buildSpeedFlipStats(undefined, ZERO_FRAME, false);
const EMPTY_HALF_FLIP_STATS: HalfFlipStats = buildHalfFlipStats(undefined, ZERO_FRAME, false);
const EMPTY_WAVEDASH_STATS: WavedashStats = buildWavedashStats(undefined, ZERO_FRAME, false);

function frameAdvancesSpeedFlipStats(frame: StatsFrame): boolean {
  return frame.is_live_play || frame.ball_has_been_hit === false;
}

function frameAdvancesHalfFlipStats(frame: StatsFrame): boolean {
  if (frame.gameplay_phase != null) {
    return (
      frame.gameplay_phase === "active_play" || frame.gameplay_phase === "kickoff_waiting_for_touch"
    );
  }
  return frame.is_live_play;
}

export function applyMechanicEventDerivedStats(
  timeline: MaterializedStatsTimeline,
): MaterializedStatsTimeline {
  const accumulator = createMechanicEventDerivedStatsAccumulator(timeline);

  for (const frame of timeline.frames) {
    accumulator.applyFrame(frame);
  }

  return timeline;
}

export function createMechanicEventDerivedStatsAccumulator(timeline: MaterializedStatsTimeline): {
  applyFrame(frame: StatsFrame): void;
} {
  const speedFlipEvents = sortResolvedEvents(statsEventPayloads(timeline, "speed_flip"));
  const halfFlipEvents = sortEvents(statsEventPayloads(timeline, "half_flip"));
  const wavedashEvents = sortEvents(statsEventPayloads(timeline, "wavedash"));

  let speedFlipIndex = 0;
  let halfFlipIndex = 0;
  let wavedashIndex = 0;
  let lastSpeedFlipPlayer: string | null = null;
  let lastHalfFlipPlayer: string | null = null;
  let lastWavedashPlayer: string | null = null;
  const speedFlipPlayers = new Map<string, SpeedFlipAccumulator>();
  const halfFlipPlayers = new Map<string, QualityMechanicAccumulator>();
  const wavedashPlayers = new Map<string, QualityMechanicAccumulator>();
  const speedFlipFrameStats = new Map<string, SpeedFlipStats>();
  const halfFlipFrameStats = new Map<string, HalfFlipStats>();
  const wavedashFrameStats = new Map<string, WavedashStats>();

  return {
    applyFrame(frame: StatsFrame): void {
      const framePlayers = frame.players;
      if (frameAdvancesSpeedFlipStats(frame)) {
        while (
          speedFlipIndex < speedFlipEvents.length &&
          speedFlipEvents[speedFlipIndex]!.resolved_frame <= frame.frame_number
        ) {
          const event = speedFlipEvents[speedFlipIndex] as SpeedFlipEvent;
          const playerKey = remoteIdKey(event.player);
          let accumulator = speedFlipPlayers.get(playerKey);
          if (!accumulator) {
            accumulator = createSpeedFlipAccumulator();
            speedFlipPlayers.set(playerKey, accumulator);
          }
          applySpeedFlipEvent(accumulator, event);
          lastSpeedFlipPlayer = playerKey;
          speedFlipIndex += 1;
        }

        if (speedFlipPlayers.size === 0) {
          for (let index = 0; index < framePlayers.length; index += 1) {
            framePlayers[index]!.speed_flip = EMPTY_SPEED_FLIP_STATS;
          }
        } else {
          for (let index = 0; index < framePlayers.length; index += 1) {
            const player = framePlayers[index]!;
            const playerKey = remoteIdKey(player.player_id);
            const acc = speedFlipPlayers.get(playerKey);
            if (acc) {
              const snapshot = buildSpeedFlipStats(acc, frame, playerKey === lastSpeedFlipPlayer);
              player.speed_flip = snapshot;
              speedFlipFrameStats.set(playerKey, snapshot);
            } else {
              player.speed_flip = EMPTY_SPEED_FLIP_STATS;
            }
          }
        }
      } else if (speedFlipFrameStats.size === 0) {
        for (let index = 0; index < framePlayers.length; index += 1) {
          framePlayers[index]!.speed_flip = EMPTY_SPEED_FLIP_STATS;
        }
      } else {
        for (let index = 0; index < framePlayers.length; index += 1) {
          const player = framePlayers[index]!;
          player.speed_flip =
            speedFlipFrameStats.get(remoteIdKey(player.player_id)) ?? EMPTY_SPEED_FLIP_STATS;
        }
      }

      if (frameAdvancesHalfFlipStats(frame)) {
        while (
          halfFlipIndex < halfFlipEvents.length &&
          halfFlipEvents[halfFlipIndex]!.frame <= frame.frame_number
        ) {
          const event = halfFlipEvents[halfFlipIndex] as HalfFlipEvent;
          const playerKey = remoteIdKey(event.player);
          let accumulator = halfFlipPlayers.get(playerKey);
          if (!accumulator) {
            accumulator = createQualityMechanicAccumulator();
            halfFlipPlayers.set(playerKey, accumulator);
          }
          applyQualityMechanicEvent(
            accumulator,
            event,
            event.frame,
            event.time,
            HALF_FLIP_HIGH_CONFIDENCE,
          );
          lastHalfFlipPlayer = playerKey;
          halfFlipIndex += 1;
        }

        if (halfFlipPlayers.size === 0) {
          for (let index = 0; index < framePlayers.length; index += 1) {
            framePlayers[index]!.half_flip = EMPTY_HALF_FLIP_STATS;
          }
        } else {
          for (let index = 0; index < framePlayers.length; index += 1) {
            const player = framePlayers[index]!;
            const playerKey = remoteIdKey(player.player_id);
            const acc = halfFlipPlayers.get(playerKey);
            if (acc) {
              const snapshot = buildHalfFlipStats(acc, frame, playerKey === lastHalfFlipPlayer);
              player.half_flip = snapshot;
              halfFlipFrameStats.set(playerKey, snapshot);
            } else {
              player.half_flip = EMPTY_HALF_FLIP_STATS;
            }
          }
        }
      } else {
        if (halfFlipFrameStats.size === 0) {
          for (let index = 0; index < framePlayers.length; index += 1) {
            framePlayers[index]!.half_flip = EMPTY_HALF_FLIP_STATS;
          }
        } else {
          for (let index = 0; index < framePlayers.length; index += 1) {
            const player = framePlayers[index]!;
            player.half_flip =
              halfFlipFrameStats.get(remoteIdKey(player.player_id)) ?? EMPTY_HALF_FLIP_STATS;
          }
        }
        lastHalfFlipPlayer = null;
      }

      if (frame.is_live_play) {
        while (
          wavedashIndex < wavedashEvents.length &&
          wavedashEvents[wavedashIndex]!.frame <= frame.frame_number
        ) {
          const event = wavedashEvents[wavedashIndex] as WavedashEvent;
          const playerKey = remoteIdKey(event.player);
          let accumulator = wavedashPlayers.get(playerKey);
          if (!accumulator) {
            accumulator = createQualityMechanicAccumulator();
            wavedashPlayers.set(playerKey, accumulator);
          }
          applyQualityMechanicEvent(
            accumulator,
            event,
            event.frame,
            event.time,
            WAVEDASH_HIGH_CONFIDENCE,
          );
          lastWavedashPlayer = playerKey;
          wavedashIndex += 1;
        }

        if (wavedashPlayers.size === 0) {
          for (let index = 0; index < framePlayers.length; index += 1) {
            framePlayers[index]!.wavedash = EMPTY_WAVEDASH_STATS;
          }
        } else {
          for (let index = 0; index < framePlayers.length; index += 1) {
            const player = framePlayers[index]!;
            const playerKey = remoteIdKey(player.player_id);
            const acc = wavedashPlayers.get(playerKey);
            if (acc) {
              const snapshot = buildWavedashStats(acc, frame, playerKey === lastWavedashPlayer);
              player.wavedash = snapshot;
              wavedashFrameStats.set(playerKey, snapshot);
            } else {
              player.wavedash = EMPTY_WAVEDASH_STATS;
            }
          }
        }
      } else {
        if (wavedashFrameStats.size === 0) {
          for (let index = 0; index < framePlayers.length; index += 1) {
            framePlayers[index]!.wavedash = EMPTY_WAVEDASH_STATS;
          }
        } else {
          for (let index = 0; index < framePlayers.length; index += 1) {
            const player = framePlayers[index]!;
            player.wavedash =
              wavedashFrameStats.get(remoteIdKey(player.player_id)) ?? EMPTY_WAVEDASH_STATS;
          }
        }
        lastWavedashPlayer = null;
      }
    },
  };
}
