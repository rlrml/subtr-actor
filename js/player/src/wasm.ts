import * as subtrActor from "@rlrml/subtr-actor";
import type {
  RawReplayFramesData,
  ReplayLoadOptions,
  ReplayLoadProgress,
  ReplayLoadResult,
} from "./types";
import { normalizeReplayDataAsync } from "./replay-data";
import type { ReplayLoadRequest, ReplayWorkerMessage } from "./workerProtocol";

let bindingsReady: Promise<unknown> | null = null;

type ReplayValidation = {
  valid: boolean;
  message?: string;
  error?: string;
};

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

export async function ensureBindingsReady(): Promise<void> {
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

function shouldUseWorker(options: ReplayLoadOptions): boolean {
  if (options.useWorker !== undefined) {
    return options.useWorker && typeof Worker !== "undefined";
  }

  return typeof Worker !== "undefined";
}

function errorFromUnknown(error: unknown): Error {
  return error instanceof Error ? error : new Error(String(error));
}

function notifyProgress(
  onProgress: ReplayLoadOptions["onProgress"],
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

function waitForNextPaint(timeoutMs = 100): Promise<void> {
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

async function loadReplayFromBytesWithWorker(
  data: Uint8Array,
  options: ReplayLoadOptions,
): Promise<ReplayLoadResult> {
  const worker = new Worker(new URL("./wasm.worker.ts", import.meta.url), {
    type: "module",
  });
  const workerBytes = data.slice();

  return new Promise<ReplayLoadResult>((resolve, reject) => {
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
    const succeed = (result: ReplayLoadResult) => {
      if (settled) {
        return;
      }
      settled = true;
      resolve(result);
    };

    worker.onmessage = async (event: MessageEvent<ReplayWorkerMessage>) => {
      if (settled) {
        return;
      }
      const message = event.data;
      if (message.type === "progress") {
        notifyProgress(options.onProgress, message.progress);
        return;
      }

      if (message.type === "error") {
        fail(new Error(message.error));
        return;
      }

      cleanup();
      try {
        const decoder = new TextDecoder();
        let raw: RawReplayFramesData;
        let replay: ReplayLoadResult["replay"];
        if (message.replayBuffer) {
          notifyProgress(options.onProgress, { stage: "decoding-replay", progress: 0 });
          await waitForNextPaint();
          raw = JSON.parse(
            decoder.decode(new Uint8Array(message.rawBuffer)),
          ) as RawReplayFramesData;
          notifyProgress(options.onProgress, { stage: "decoding-replay", progress: 0.5 });
          replay = JSON.parse(
            decoder.decode(new Uint8Array(message.replayBuffer)),
          ) as ReplayLoadResult["replay"];
          notifyProgress(options.onProgress, { stage: "decoding-replay", progress: 1 });
        } else {
          notifyProgress(options.onProgress, { stage: "normalizing", progress: 0 });
          await waitForNextPaint();
          raw = JSON.parse(
            decoder.decode(new Uint8Array(message.rawBuffer)),
          ) as RawReplayFramesData;
          replay = await normalizeReplayDataAsync(raw, {
            motionSmoothing: options.motionSmoothing,
            smoothingBlendFactor: options.smoothingBlendFactor,
            smoothingAnchorInterval: options.smoothingAnchorInterval,
            progressReportMinDelta: 0.1,
            onProgress(progress) {
              notifyProgress(options.onProgress, { stage: "normalizing", progress });
            },
          });
          notifyProgress(options.onProgress, { stage: "decoding-replay", progress: 1 });
        }
        succeed({
          raw,
          replay,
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
      reportEveryNFrames: options.reportEveryNFrames ?? 1000,
      motionSmoothing: options.motionSmoothing,
      smoothingBlendFactor: options.smoothingBlendFactor,
      smoothingAnchorInterval: options.smoothingAnchorInterval,
    };
    try {
      worker.postMessage(request, [workerBytes.buffer]);
    } catch (error) {
      fail(error);
    }
  });
}

export async function loadReplayFromBytes(
  data: Uint8Array,
  options: ReplayLoadOptions = {},
): Promise<ReplayLoadResult> {
  if (shouldUseWorker(options)) {
    return loadReplayFromBytesWithWorker(data, options);
  }

  await ensureBindingsReady();

  notifyProgress(options.onProgress, { stage: "validating", progress: 0 });

  let raw: RawReplayFramesData;
  try {
    raw = toPlainData(
      options.onProgress
        ? subtrActor.get_replay_frames_data_with_progress(
            data,
            (progress: unknown) => {
              notifyProgress(options.onProgress, progress as ReplayLoadProgress);
            },
            options.reportEveryNFrames ?? 1000,
          )
        : subtrActor.get_replay_frames_data(data),
    ) as RawReplayFramesData;
  } catch (error) {
    throw errorFromUnknown(error);
  }
  notifyProgress(options.onProgress, { stage: "normalizing", progress: 0 });
  const replay = await normalizeReplayDataAsync(raw, {
    motionSmoothing: options.motionSmoothing,
    smoothingBlendFactor: options.smoothingBlendFactor,
    smoothingAnchorInterval: options.smoothingAnchorInterval,
    onProgress(progress) {
      notifyProgress(options.onProgress, { stage: "normalizing", progress });
    },
  });
  return {
    raw,
    replay,
  };
}

export function validateReplayBytes(data: Uint8Array): ReplayValidation {
  const result = toPlainData(
    subtrActor.validate_replay(data) as ReplayValidation | Map<string, unknown>,
  );
  return result as ReplayValidation;
}
