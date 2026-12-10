import type { ReplayLoadProgress } from "./replayLoadProgress.ts";

export interface ReplayLoadRequest {
  type: "load-replay";
  bytes: ArrayBuffer;
  reportEveryNFrames: number;
}

export interface ReplayProgressMessage {
  type: "progress";
  progress: ReplayLoadProgress;
}

export interface TransferableStatsTimelineParts {
  configBuffer: ArrayBuffer;
  replayMetaBuffer: ArrayBuffer;
  eventsBuffer: ArrayBuffer;
  activitySummaryBuffer: ArrayBuffer;
  positioningSummaryBuffer: ArrayBuffer;
  accumulationTracksBuffer: ArrayBuffer;
  expectedGoalsTracksBuffer: ArrayBuffer;
  frameChunkBuffers: ArrayBuffer[];
}

export interface ReplayDoneMessage {
  type: "done";
  /** Optional pre-normalized ReplayModel JSON (UTF-8). When omitted, the main
   * thread normalizes from `rawReplayBuffer` directly without an extra
   * stringify/parse round-trip. */
  replayBuffer?: ArrayBuffer;
  /** Raw subtr-actor ReplayData JSON (UTF-8) — parsed on the main thread for
   * consumers that need the unnormalized data (the @rlrml/player adapter). */
  rawReplayBuffer: ArrayBuffer;
  statsTimelineParts: TransferableStatsTimelineParts;
}

export interface ReplayErrorMessage {
  type: "error";
  error: string;
}

export type ReplayWorkerMessage = ReplayProgressMessage | ReplayDoneMessage | ReplayErrorMessage;
