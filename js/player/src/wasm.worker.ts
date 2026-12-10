/// <reference lib="webworker" />

import * as subtrActor from "@rlrml/subtr-actor";
import type { ReplayLoadProgress } from "./types";
import type { ReplayLoadRequest, ReplayWorkerMessage } from "./workerProtocol";

let bindingsReady: Promise<unknown> | null = null;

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

    const rawBuffer = subtrActor.get_replay_frames_data_json_with_progress(
      bytes,
      (progress: unknown) => {
        postMessageToMain({
          type: "progress",
          progress: progress as ReplayLoadProgress,
        });
      },
      event.data.reportEveryNFrames,
    );

    const rawArrayBuffer =
      rawBuffer.byteOffset === 0 && rawBuffer.byteLength === rawBuffer.buffer.byteLength
        ? (rawBuffer.buffer as ArrayBuffer)
        : rawBuffer.slice().buffer;
    const doneMessage: ReplayWorkerMessage = {
      type: "done",
      rawBuffer: rawArrayBuffer,
    };
    self.postMessage(doneMessage, [rawArrayBuffer]);
  } catch (error: unknown) {
    postMessageToMain({
      type: "error",
      error: error instanceof Error ? error.message : String(error),
    });
  }
};
