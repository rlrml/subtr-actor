import test from "node:test";
import assert from "node:assert/strict";
import { createRequire } from "node:module";

import { loadReplayFromBytes } from "../src/wasm";

const require = createRequire(import.meta.url);
const nodeBindings = require("../../pkg-node/rl_replay_subtr_actor.js") as {
  get_ndarray_with_info: (
    data: Uint8Array,
    globalFeatureAdders?: string[] | null,
    playerFeatureAdders?: string[] | null,
    fps?: number | null,
  ) => unknown;
};

test("loadReplayFromBytes worker rejects and terminates on messageerror", async () => {
  const originalWorker = globalThis.Worker;
  let terminated = 0;

  class MessageErrorWorker {
    onmessage: ((event: MessageEvent<unknown>) => void) | null = null;
    onerror: ((event: ErrorEvent) => void) | null = null;
    onmessageerror: ((event: MessageEvent<unknown>) => void) | null = null;

    constructor(_url: URL, _options: WorkerOptions) {}

    postMessage(): void {
      queueMicrotask(() => {
        this.onmessageerror?.({} as MessageEvent<unknown>);
      });
    }

    terminate(): void {
      terminated += 1;
    }
  }

  Object.defineProperty(globalThis, "Worker", {
    configurable: true,
    value: MessageErrorWorker,
  });

  try {
    await assert.rejects(
      () => loadReplayFromBytes(new Uint8Array([1, 2, 3]), { useWorker: true }),
      /unreadable message/i,
    );
    assert.equal(terminated, 1);
  } finally {
    Object.defineProperty(globalThis, "Worker", {
      configurable: true,
      value: originalWorker,
    });
  }
});

test("loadReplayFromBytes worker survives throwing onProgress callbacks without leaking workers", async () => {
  const originalWorker = globalThis.Worker;
  let terminated = 0;
  const encoder = new TextEncoder();

  class ProgressThenDoneWorker {
    onmessage: ((event: MessageEvent<unknown>) => void) | null = null;
    onerror: ((event: ErrorEvent) => void) | null = null;
    onmessageerror: ((event: MessageEvent<unknown>) => void) | null = null;

    constructor(_url: URL, _options: WorkerOptions) {}

    postMessage(): void {
      queueMicrotask(() => {
        this.onmessage?.({
          data: {
            type: "progress",
            progress: { stage: "processing", progress: 0.5 },
          },
        } as MessageEvent<unknown>);
        this.onmessage?.({
          data: {
            type: "done",
            rawBuffer: encoder.encode(JSON.stringify({ meta: {} })).buffer,
            replayBuffer: encoder.encode(JSON.stringify({ frames: [] })).buffer,
          },
        } as MessageEvent<unknown>);
      });
    }

    terminate(): void {
      terminated += 1;
    }
  }

  Object.defineProperty(globalThis, "Worker", {
    configurable: true,
    value: ProgressThenDoneWorker,
  });

  try {
    const result = await loadReplayFromBytes(new Uint8Array([1, 2, 3]), {
      useWorker: true,
      onProgress() {
        throw new Error("boom in progress callback");
      },
    });
    assert.deepEqual(result.replay, { frames: [] });
    assert.equal(terminated, 1);
  } finally {
    Object.defineProperty(globalThis, "Worker", {
      configurable: true,
      value: originalWorker,
    });
  }
});

test("WASM get_ndarray_with_info validates fps before parsing", () => {
  for (const invalidFps of [0, -10, Number.NaN, Number.POSITIVE_INFINITY]) {
    assert.throws(
      () => nodeBindings.get_ndarray_with_info(new Uint8Array([1, 2, 3]), null, null, invalidFps),
      /fps must be a finite value greater than 0/,
    );
  }
});
