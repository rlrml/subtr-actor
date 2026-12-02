/// <reference lib="webworker" />

import * as subtrActor from "@rlrml/subtr-actor";
import { normalizeReplayData } from "@rlrml/player";
import type { RawReplayFramesData } from "@rlrml/player";
import type { ReplayLoadProgress } from "./replayLoadProgress.ts";
import type {
  ReplayDoneMessage,
  ReplayLoadRequest,
  ReplayWorkerMessage,
  TransferableStatsTimelineParts,
} from "./replayLoaderProtocol.ts";

let bindingsReady: Promise<unknown> | null = null;

function toPlainData<T>(value: T): T {
  if (value instanceof Map) {
    return Object.fromEntries(
      Array.from(value.entries()).map(([key, entry]) => [key, toPlainData(entry)]),
    ) as T;
  }

  if (Array.isArray(value)) {
    return value.map((entry) => toPlainData(entry)) as T;
  }

  if (value && typeof value === "object") {
    const result: Record<string, unknown> = {};
    for (const [key, entry] of Object.entries(value as Record<string, unknown>)) {
      result[key] = toPlainData(entry);
    }
    return result as T;
  }

  return value;
}

async function ensureBindingsReady(): Promise<void> {
  if (!bindingsReady) {
    const maybeInit = (
      subtrActor as typeof subtrActor & {
        default?: () => Promise<unknown>;
      }
    ).default;
    const readyPromise = (typeof maybeInit === "function" ? maybeInit() : Promise.resolve()).catch(
      (error) => {
        if (bindingsReady === readyPromise) {
          bindingsReady = null;
        }
        throw error;
      },
    );
    bindingsReady = readyPromise;
  }
  await bindingsReady;
}

function postMessageToMain(message: ReplayWorkerMessage): void {
  self.postMessage(message);
}

self.onmessage = async (event: MessageEvent<ReplayLoadRequest>) => {
  if (event.data.type !== "load-replay") {
    return;
  }

  try {
    await ensureBindingsReady();

    const bytes = new Uint8Array(event.data.bytes);
    postMessageToMain({
      type: "progress",
      progress: { stage: "validating", progress: 0 },
    });

    const replayBundle = subtrActor.get_replay_bundle_json_parts_with_progress(
      bytes,
      (progress: unknown) => {
        postMessageToMain({
          type: "progress",
          progress: toPlainData(progress) as ReplayLoadProgress,
        });
      },
      event.data.reportEveryNFrames,
      32 * 1024 * 1024,
      true,
    );

    postMessageToMain({
      type: "progress",
      progress: { stage: "normalizing", progress: 0 },
    });
    const rawReplayData = JSON.parse(
      new TextDecoder().decode(replayBundle.rawReplayData),
    ) as RawReplayFramesData;
    const replay = normalizeReplayData(rawReplayData, {
      progressReportFrameInterval: event.data.reportEveryNFrames,
      onProgress(progress) {
        postMessageToMain({
          type: "progress",
          progress: { stage: "normalizing", progress },
        });
      },
    });
    const replayBuffer = new TextEncoder().encode(JSON.stringify(replay));

    // Convert each typed-array view into an owned, tightly-sized ArrayBuffer
    // before transferring across postMessage.
    const toOwnedArrayBuffer = (view: Uint8Array): ArrayBuffer =>
      view.byteOffset === 0 && view.byteLength === view.buffer.byteLength
        ? (view.buffer as ArrayBuffer)
        : view.slice().buffer;

    const rawReplayBuffer = toOwnedArrayBuffer(replayBundle.rawReplayData as Uint8Array);

    const frameChunkBuffers = Array.from(
      replayBundle.statsTimelineParts.frameChunks,
      toOwnedArrayBuffer,
    );

    const statsTimelineParts: TransferableStatsTimelineParts = {
      configBuffer: toOwnedArrayBuffer(replayBundle.statsTimelineParts.config),
      replayMetaBuffer: toOwnedArrayBuffer(replayBundle.statsTimelineParts.replayMeta),
      eventsBuffer: toOwnedArrayBuffer(replayBundle.statsTimelineParts.events),
      activitySummaryBuffer: toOwnedArrayBuffer(replayBundle.statsTimelineParts.activitySummary),
      positioningSummaryBuffer: toOwnedArrayBuffer(
        replayBundle.statsTimelineParts.positioningSummary,
      ),
      accumulationTracksBuffer: toOwnedArrayBuffer(
        replayBundle.statsTimelineParts.accumulationTracks,
      ),
      expectedGoalsTracksBuffer: toOwnedArrayBuffer(
        replayBundle.statsTimelineParts.expectedGoalsTracks,
      ),
      frameChunkBuffers,
    };

    const doneMessage: ReplayDoneMessage = {
      type: "done",
      replayBuffer: replayBuffer.buffer,
      rawReplayBuffer,
      statsTimelineParts,
    };

    self.postMessage(doneMessage, [
      replayBuffer.buffer,
      rawReplayBuffer,
      statsTimelineParts.configBuffer,
      statsTimelineParts.replayMetaBuffer,
      statsTimelineParts.eventsBuffer,
      statsTimelineParts.activitySummaryBuffer,
      statsTimelineParts.positioningSummaryBuffer,
      statsTimelineParts.accumulationTracksBuffer,
      statsTimelineParts.expectedGoalsTracksBuffer,
      ...frameChunkBuffers,
    ]);
  } catch (error: unknown) {
    postMessageToMain({
      type: "error",
      error: error instanceof Error ? error.message : String(error),
    });
  }
};
