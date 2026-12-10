import type { BackboardBounceEvent } from "./generated/BackboardBounceEvent.ts";
import type { BallCarryEvent } from "./generated/BallCarryEvent.ts";
import type { BoostPickupEvent } from "./generated/BoostPickupEvent.ts";
import type { RespawnEvent } from "./generated/RespawnEvent.ts";
import type { BumpEvent } from "./generated/BumpEvent.ts";
import type { CeilingShotEvent } from "./generated/CeilingShotEvent.ts";
import type { CorePlayerScoreboardEvent } from "./generated/CorePlayerScoreboardEvent.ts";
import type { DodgeResetEvent } from "./generated/DodgeResetEvent.ts";
import type { DoubleTapEvent } from "./generated/DoubleTapEvent.ts";
import type { FiftyFiftyEvent } from "./generated/FiftyFiftyEvent.ts";
import type { FlickEvent } from "./generated/FlickEvent.ts";
import type { DodgeEvent } from "./generated/DodgeEvent.ts";
import type { LabeledCountEntry } from "./generated/LabeledCountEntry.ts";
import type { LabeledCounts } from "./generated/LabeledCounts.ts";
import type { LabeledFloatSumEntry } from "./generated/LabeledFloatSumEntry.ts";
import type { LabeledFloatSums } from "./generated/LabeledFloatSums.ts";
import type { Event } from "./generated/Event.ts";
import type { EventMeta } from "./generated/EventMeta.ts";
import type { EventPayload } from "./generated/EventPayload.ts";
import type { EventProperty } from "./generated/EventProperty.ts";
import type { EventPropertyValue } from "./generated/EventPropertyValue.ts";
import type { EventTiming } from "./generated/EventTiming.ts";
import type { MovementEvent } from "./generated/MovementEvent.ts";
import type { OneTimerEvent } from "./generated/OneTimerEvent.ts";
import type { PassEvent } from "./generated/PassEvent.ts";
import type { PlayerStatsSnapshot as GeneratedPlayerStatsSnapshot } from "./generated/PlayerStatsSnapshot.ts";
import type { PossessionEvent } from "./generated/PossessionEvent.ts";
import type { PlayerStateSpan } from "./generated/PlayerStateSpan.ts";
import type { ActivityState } from "./generated/ActivityState.ts";
import type { FieldThirdState } from "./generated/FieldThirdState.ts";
import type { FieldHalfState } from "./generated/FieldHalfState.ts";
import type { BallDepthState } from "./generated/BallDepthState.ts";
import type { DepthRoleState } from "./generated/DepthRoleState.ts";
import type { BallProximityState } from "./generated/BallProximityState.ts";
import type { ShadowDefenseState } from "./generated/ShadowDefenseState.ts";
import type { RoleState } from "./generated/RoleState.ts";
import type { FirstManChangeEvent } from "./generated/FirstManChangeEvent.ts";
import type { BallHalfEvent } from "./generated/BallHalfEvent.ts";
import type { BallThirdEvent } from "./generated/BallThirdEvent.ts";
import type { PowerslideEvent } from "./generated/PowerslideEvent.ts";
import type { ReplayMeta } from "./generated/ReplayMeta.ts";
import type { ReplayStatsFrame } from "./generated/ReplayStatsFrame.ts";
import type { ReplayStatsFrameScaffold } from "./generated/ReplayStatsFrameScaffold.ts";
import type { ReplayStatsTimeline } from "./generated/ReplayStatsTimeline.ts";
import type { ReplayStatsTimelineScaffold } from "./generated/ReplayStatsTimelineScaffold.ts";
import type { ReplayStatsTimelineEvents } from "./generated/ReplayStatsTimelineEvents.ts";
import type { RushEvent } from "./generated/RushEvent.ts";
import type { SpeedFlipEvent } from "./generated/SpeedFlipEvent.ts";
import type { StatLabel } from "./generated/StatLabel.ts";
import type { StatsTimelineConfig } from "./generated/StatsTimelineConfig.ts";
import type { TeamStatsSnapshot as GeneratedTeamStatsSnapshot } from "./generated/TeamStatsSnapshot.ts";
import type { TimelineEvent } from "./generated/TimelineEvent.ts";
import type { TouchBallMovement } from "./generated/TouchBallMovement.ts";
import type { TouchClassificationEvent } from "./generated/TouchClassificationEvent.ts";
import type { HalfFlipEvent } from "./generated/HalfFlipEvent.ts";
import type { HalfVolleyEvent } from "./generated/HalfVolleyEvent.ts";
import type { PinchEvent } from "./generated/PinchEvent.ts";
import type { PinchSurface } from "./generated/PinchSurface.ts";
import type { WavedashEvent } from "./generated/WavedashEvent.ts";
import type { WallAerialEvent } from "./generated/WallAerialEvent.ts";
import type { WallAerialShotEvent } from "./generated/WallAerialShotEvent.ts";
import type { WhiffEvent } from "./generated/WhiffEvent.ts";
import { applyEventCountDerivedStats, type EventCountStats } from "./eventCountDerivation.ts";
import type { ReplayLoadProgress } from "./replayLoadProgress.ts";
import { createEventDerivedStatsFrameLookup } from "./statsTimelineDerivation.ts";

export type MaterializedStatsTimeline = ReplayStatsTimeline;
export type CompactStatsTimeline = ReplayStatsTimelineScaffold;
export type StatsTimeline = MaterializedStatsTimeline | CompactStatsTimeline;
export type StatsFrame = ReplayStatsFrame;
export type StatsFrameScaffold = ReplayStatsFrameScaffold;
export type StatsEvents = ReplayStatsTimelineEvents;
export type StatsEventPayloadKind = EventPayload["kind"];
export type StatsEventPayload<K extends StatsEventPayloadKind> = Extract<
  EventPayload,
  { kind: K }
>["payload"];
export type TeamStatsSnapshot = GeneratedTeamStatsSnapshot & { event_counts?: EventCountStats };
export type PlayerStatsSnapshot = GeneratedPlayerStatsSnapshot & { event_counts?: EventCountStats };
export type BackboardEvent = BackboardBounceEvent;
export type RushTimelineEvent = RushEvent;
export type PlayerActivityEvent = PlayerStateSpan<ActivityState>;
export type FieldThirdEvent = PlayerStateSpan<FieldThirdState>;
export type FieldHalfEvent = PlayerStateSpan<FieldHalfState>;
export type BallDepthEvent = PlayerStateSpan<BallDepthState>;
export type DepthRoleEvent = PlayerStateSpan<DepthRoleState>;
export type BallProximityEvent = PlayerStateSpan<BallProximityState>;
export type ShadowDefenseEvent = PlayerStateSpan<ShadowDefenseState>;
export type RotationRoleEvent = PlayerStateSpan<RoleState>;
export interface StatsFrameLookup {
  get(frameNumber: number): StatsFrame | undefined;
  /**
   * Eagerly materialize the next chunk of stats frames, reusing the same
   * chunking/accumulator state as lazy {@link StatsFrameLookup.get} access.
   * Returns `true` while more frames remain to be materialized and `false`
   * once every frame has been materialized. Callers can drive this in a loop
   * (yielding to the event loop between chunks) to fill a progress bar with
   * real incremental progress during load without deferring the work to
   * playback.
   */
  materializeNextChunk(): boolean;
}
export type {
  CeilingShotEvent,
  DoubleTapEvent,
  FiftyFiftyEvent,
  FlickEvent,
  DodgeEvent,
  LabeledCountEntry,
  LabeledCounts,
  LabeledFloatSumEntry,
  LabeledFloatSums,
  BallCarryEvent,
  Event,
  EventMeta,
  EventPayload,
  EventProperty,
  EventPropertyValue,
  EventTiming,
  MovementEvent,
  OneTimerEvent,
  PassEvent,
  PossessionEvent,
  PlayerStateSpan,
  ActivityState,
  FieldThirdState,
  FieldHalfState,
  BallDepthState,
  DepthRoleState,
  BallProximityState,
  ShadowDefenseState,
  RoleState,
  FirstManChangeEvent,
  BallHalfEvent,
  BallThirdEvent,
  PowerslideEvent,
  ReplayMeta,
  RushEvent,
  SpeedFlipEvent,
  StatLabel,
  StatsTimelineConfig,
  TimelineEvent,
  TouchBallMovement,
  TouchClassificationEvent,
  HalfFlipEvent,
  HalfVolleyEvent,
  PinchEvent,
  PinchSurface,
  WavedashEvent,
  WallAerialEvent,
  WallAerialShotEvent,
  WhiffEvent,
  BoostPickupEvent,
  RespawnEvent,
  BumpEvent,
  CorePlayerScoreboardEvent,
  DodgeResetEvent,
};

export function statsEventEnvelopes(statsTimeline: StatsTimeline): Event[] {
  return statsTimeline.events?.events ?? [];
}

interface IndexedEventPayloads {
  sourceLength: number;
  byKind: Map<StatsEventPayloadKind, unknown[]>;
}

const indexedEventPayloadsCache = new WeakMap<Event[], IndexedEventPayloads>();

function getIndexedEventPayloads(events: Event[]): Map<StatsEventPayloadKind, unknown[]> {
  const cached = indexedEventPayloadsCache.get(events);
  if (cached && cached.sourceLength === events.length) {
    return cached.byKind;
  }
  const byKind = new Map<StatsEventPayloadKind, unknown[]>();
  for (let index = 0; index < events.length; index += 1) {
    const event = events[index]!;
    const kind = event.payload.kind;
    let list = byKind.get(kind);
    if (!list) {
      list = [];
      byKind.set(kind, list);
    }
    list.push(event.payload.payload);
  }
  indexedEventPayloadsCache.set(events, { sourceLength: events.length, byKind });
  return byKind;
}

export function statsEventsByStream(statsTimeline: StatsTimeline, stream: string): Event[] {
  return statsEventEnvelopes(statsTimeline).filter((event) => event.meta.stream === stream);
}

export function statsEventPayloads<K extends StatsEventPayloadKind>(
  statsTimeline: StatsTimeline,
  kind: K,
): Array<StatsEventPayload<K>> {
  const events = statsEventEnvelopes(statsTimeline);
  if (events.length === 0) {
    return [];
  }
  const list = getIndexedEventPayloads(events).get(kind);
  return list ? (list.slice() as Array<StatsEventPayload<K>>) : [];
}

export function statsEventPayloadsByStream<K extends StatsEventPayloadKind>(
  statsTimeline: StatsTimeline,
  stream: string,
  kind: K,
): Array<StatsEventPayload<K>> {
  return statsEventEnvelopes(statsTimeline)
    .filter((event): event is Event & { payload: Extract<EventPayload, { kind: K }> } => {
      return event.meta.stream === stream && event.payload.kind === kind;
    })
    .map((event) => event.payload.payload) as Array<StatsEventPayload<K>>;
}

function isEmptyRecord(value: unknown): boolean {
  if (!value || typeof value !== "object" || Array.isArray(value)) {
    return false;
  }
  for (const key in value as Record<string, unknown>) {
    if (Object.prototype.hasOwnProperty.call(value, key)) {
      return false;
    }
  }
  return true;
}

function isCompactPlayerIdentity(player: unknown): boolean {
  if (!player || typeof player !== "object" || Array.isArray(player)) {
    return false;
  }
  for (const key in player as Record<string, unknown>) {
    if (
      Object.prototype.hasOwnProperty.call(player, key) &&
      key !== "is_team_0" &&
      key !== "name" &&
      key !== "player_id"
    ) {
      return false;
    }
  }
  return true;
}

function isCompactStatsFrame(frame: StatsFrame | StatsFrameScaffold): boolean {
  if (!isEmptyRecord(frame.team_zero) || !isEmptyRecord(frame.team_one)) {
    return false;
  }
  const players = frame.players;
  for (let index = 0; index < players.length; index += 1) {
    if (!isCompactPlayerIdentity(players[index])) {
      return false;
    }
  }
  return true;
}

export function isCompactStatsTimeline(statsTimeline: StatsTimeline): boolean {
  const frames = statsTimeline.frames;
  for (let index = 0; index < frames.length; index += 1) {
    if (!isCompactStatsFrame(frames[index]!)) {
      return false;
    }
  }
  return true;
}

export function createMaterializedStatsFrameLookup(
  statsTimeline: MaterializedStatsTimeline,
): Map<number, StatsFrame> {
  return new Map(
    applyEventCountDerivedStats(statsTimeline).frames.map((frame) => [frame.frame_number, frame]),
  );
}

/**
 * Build a frame lookup for either full legacy timelines or compact event-backed
 * timelines. Compact timelines are materialized lazily from event streams so
 * callers do not need transferred partial-sum snapshots.
 */
export function createStatsFrameLookup(
  statsTimeline: StatsTimeline,
  onProgress?: (progress: ReplayLoadProgress) => void,
  options?: { materializationChunkSize?: number; maxMaterializationChunkSize?: number },
): StatsFrameLookup {
  const compactFrameCount = statsTimeline.frames.filter((frame) =>
    isCompactStatsFrame(frame),
  ).length;
  if (compactFrameCount === statsTimeline.frames.length) {
    return createEventDerivedStatsFrameLookup(statsTimeline, onProgress, options);
  }
  if (compactFrameCount > 0) {
    throw new Error(
      "stats timeline frames must be either all compact scaffolds or all materialized snapshots",
    );
  }
  const materializedFrames = createMaterializedStatsFrameLookup(
    statsTimeline as MaterializedStatsTimeline,
  );
  // Non-compact timelines are already fully materialized, so there is no
  // incremental work to drive. Report immediate completion so the eager-drive
  // loop in the loader finishes in a single step.
  let reportedComplete = false;
  return {
    get(frameNumber: number) {
      return materializedFrames.get(frameNumber);
    },
    materializeNextChunk() {
      if (reportedComplete) {
        return false;
      }
      reportedComplete = true;
      onProgress?.({
        stage: "deriving-stats",
        processedFrames: statsTimeline.frames.length,
        totalFrames: statsTimeline.frames.length,
        progress: 1,
      });
      return false;
    },
  };
}

export function getStatsFrameForReplayFrame(
  statsFrameLookup: StatsFrameLookup,
  replayFrameNumber: number,
): StatsFrame | null {
  return statsFrameLookup.get(replayFrameNumber) ?? null;
}
