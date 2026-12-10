import {
  normalizeReplayDataAsync,
  type RawReplayFramesData,
  type ReplayModel,
} from "@rlrml/player";
import {
  createStatsFrameLookup,
  type CompactStatsTimeline,
  type StatsFrameLookup,
  type StatsTimeline,
} from "./statsTimeline";
export type { ReplayLoadProgress, ReplayLoadStage } from "./replayLoadProgress.ts";
export {
  formatReplayLoadProgress,
  getReplayLoadCompletion,
  getReplayLoadPhase,
  getReplayLoadPhaseStates,
  listReplayLoadPhases,
} from "./replayLoadProgress.ts";
import type { ReplayLoadProgress } from "./replayLoadProgress.ts";
import type {
  ReplayLoadRequest,
  ReplayWorkerMessage,
  TransferableStatsTimelineParts,
} from "./replayLoaderProtocol.ts";

export interface ReplayLoadBundle {
  replay: ReplayModel;
  /** Raw (unnormalized) subtr-actor ReplayData — feeds the @rlrml/player
   * adapter so the bytes aren't parsed twice. */
  raw: RawReplayFramesData;
  statsTimeline: StatsTimeline;
  statsFrameLookup: StatsFrameLookup;
}

function errorFromUnknown(error: unknown): Error {
  return error instanceof Error ? error : new Error(String(error));
}

function notifyProgress(
  onProgress: ((progress: ReplayLoadProgress) => void) | undefined,
  progress: ReplayLoadProgress,
): void {
  if (!onProgress) {
    return;
  }
  try {
    onProgress(progress);
  } catch (error) {
    console.warn("Replay load progress callback failed:", error);
  }
}

function parseJsonBuffer<T>(decoder: TextDecoder, buffer: ArrayBuffer): T {
  return JSON.parse(decoder.decode(new Uint8Array(buffer))) as T;
}

async function parseStatsTimelineParts(
  decoder: TextDecoder,
  parts: TransferableStatsTimelineParts,
  onProgress?: (progress: ReplayLoadProgress) => void,
): Promise<StatsTimeline> {
  notifyProgress(onProgress, { stage: "decoding-stats", progress: 0 });
  const config = parseJsonBuffer<StatsTimeline["config"]>(decoder, parts.configBuffer);
  notifyProgress(onProgress, { stage: "decoding-stats", progress: 0.05 });
  await waitForNextPaint();
  const replayMeta = parseJsonBuffer<StatsTimeline["replay_meta"]>(decoder, parts.replayMetaBuffer);
  notifyProgress(onProgress, { stage: "decoding-stats", progress: 0.1 });
  await waitForNextPaint();
  const events = parseJsonBuffer<StatsTimeline["events"]>(decoder, parts.eventsBuffer);
  const activitySummary = parseJsonBuffer<CompactStatsTimeline["activity_summary"]>(
    decoder,
    parts.activitySummaryBuffer,
  );
  const positioningSummary = parseJsonBuffer<CompactStatsTimeline["positioning_summary"]>(
    decoder,
    parts.positioningSummaryBuffer,
  );
  const accumulationTracks = parseJsonBuffer<CompactStatsTimeline["accumulation_tracks"]>(
    decoder,
    parts.accumulationTracksBuffer,
  );
  const expectedGoalsTracks = parseJsonBuffer<CompactStatsTimeline["expected_goals_tracks"]>(
    decoder,
    parts.expectedGoalsTracksBuffer,
  );
  notifyProgress(onProgress, { stage: "decoding-stats", progress: 0.15 });
  await waitForNextPaint();

  const frames: Array<StatsTimeline["frames"][number]> = [];
  const totalChunks = parts.frameChunkBuffers.length;
  for (let index = 0; index < totalChunks; index += 1) {
    const buffer = parts.frameChunkBuffers[index]!;
    frames.push(...parseJsonBuffer<Array<StatsTimeline["frames"][number]>>(decoder, buffer));
    notifyProgress(onProgress, {
      stage: "decoding-stats",
      processedChunks: index + 1,
      totalChunks,
      progress: 0.15 + ((index + 1) / Math.max(1, totalChunks)) * 0.85,
    });
    await waitForNextPaint();
  }

  if (totalChunks === 0) {
    notifyProgress(onProgress, { stage: "decoding-stats", progress: 1 });
  }

  return {
    config,
    replay_meta: replayMeta,
    events,
    activity_summary: activitySummary,
    frames,
    positioning_summary: positioningSummary,
    accumulation_tracks: accumulationTracks,
    expected_goals_tracks: expectedGoalsTracks,
  };
}

export function waitForNextPaint(timeoutMs = 100): Promise<void> {
  if (typeof requestAnimationFrame !== "function") {
    return Promise.resolve();
  }
  return new Promise((done) => {
    let finished = false;
    let timeoutId: ReturnType<typeof setTimeout> | null = null;
    const finish = () => {
      if (finished) {
        return;
      }
      finished = true;
      if (timeoutId !== null) {
        clearTimeout(timeoutId);
      }
      done();
    };

    timeoutId = setTimeout(finish, timeoutMs);
    requestAnimationFrame(() => finish());
  });
}

export async function loadReplayBundleInWorker(
  bytes: Uint8Array,
  options: {
    onProgress?: (progress: ReplayLoadProgress) => void;
    reportEveryNFrames?: number;
  } = {},
): Promise<ReplayLoadBundle> {
  if (typeof Worker === "undefined") {
    throw new Error("Replay loading worker is not available in this environment");
  }

  const worker = new Worker(new URL("./replayLoader.worker.ts", import.meta.url), {
    type: "module",
  });
  const workerBytes = bytes.slice();
  const reportEveryNFrames = options.reportEveryNFrames ?? 100;
  const safeOnProgress = options.onProgress
    ? (progress: ReplayLoadProgress) => notifyProgress(options.onProgress, progress)
    : undefined;

  return new Promise<ReplayLoadBundle>((resolve, reject) => {
    let settled = false;
    const cleanup = () => {
      worker.terminate();
    };
    const fail = (error: unknown) => {
      if (settled) {
        return;
      }
      settled = true;
      cleanup();
      reject(errorFromUnknown(error));
    };
    const succeed = (bundle: ReplayLoadBundle) => {
      if (settled) {
        return;
      }
      settled = true;
      resolve(bundle);
    };

    worker.onmessage = async (event: MessageEvent<ReplayWorkerMessage>) => {
      if (settled) {
        return;
      }
      const message = event.data;

      if (message.type === "progress") {
        safeOnProgress?.(message.progress);
        return;
      }

      if (message.type === "error") {
        fail(new Error(message.error));
        return;
      }

      cleanup();
      try {
        const decoder = new TextDecoder();
        let replay: ReplayModel;
        let raw: RawReplayFramesData;
        if (message.replayBuffer) {
          safeOnProgress?.({ stage: "decoding-replay", progress: 0 });
          await waitForNextPaint();
          replay = parseJsonBuffer<ReplayModel>(decoder, message.replayBuffer);
          safeOnProgress?.({ stage: "decoding-replay", progress: 0.5 });
          await waitForNextPaint();
          raw = parseJsonBuffer<RawReplayFramesData>(decoder, message.rawReplayBuffer);
          safeOnProgress?.({ stage: "decoding-replay", progress: 1 });
          await waitForNextPaint();
        } else {
          safeOnProgress?.({ stage: "normalizing", progress: 0 });
          await waitForNextPaint();
          raw = parseJsonBuffer<RawReplayFramesData>(decoder, message.rawReplayBuffer);
          replay = await normalizeReplayDataAsync(raw, {
            progressReportMinDelta: 0.1,
            onProgress(progress) {
              safeOnProgress?.({ stage: "normalizing", progress });
            },
          });
          safeOnProgress?.({ stage: "decoding-replay", progress: 1 });
          await waitForNextPaint();
        }
        const statsTimeline = await parseStatsTimelineParts(
          decoder,
          message.statsTimelineParts,
          safeOnProgress,
        );
        const statsFrameLookup = createStatsFrameLookup(statsTimeline, safeOnProgress);
        while (statsFrameLookup.materializeNextChunk()) {
          await waitForNextPaint();
        }
        succeed({
          replay,
          raw,
          statsTimeline,
          statsFrameLookup,
        });
      } catch (error) {
        fail(error);
      }
    };

    worker.onerror = (event) => {
      fail(new Error(event.message || "Replay loading worker failed"));
    };

    worker.onmessageerror = () => {
      fail(new Error("Replay loading worker sent an unreadable message"));
    };

    const request: ReplayLoadRequest = {
      type: "load-replay",
      bytes: workerBytes.buffer,
      reportEveryNFrames,
    };
    try {
      worker.postMessage(request, [workerBytes.buffer]);
    } catch (error) {
      fail(error);
    }
  });
}
