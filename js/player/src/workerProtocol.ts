import type { ReplayLoadProgress } from "./types";

export interface ReplayLoadRequest {
  type: "load-replay";
  bytes: ArrayBuffer;
  reportEveryNFrames: number;
  motionSmoothing?: boolean;
  smoothingBlendFactor?: number;
  smoothingAnchorInterval?: number;
}

export interface ReplayProgressMessage {
  type: "progress";
  progress: ReplayLoadProgress;
}

export interface ReplayDoneMessage {
  type: "done";
  rawBuffer: ArrayBuffer;
  replayBuffer?: ArrayBuffer;
}

export interface ReplayErrorMessage {
  type: "error";
  error: string;
}

export type ReplayWorkerMessage = ReplayProgressMessage | ReplayDoneMessage | ReplayErrorMessage;
