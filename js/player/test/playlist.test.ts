import test from "node:test";
import assert from "node:assert/strict";

import {
  PlaylistLoadCache,
  PlaylistSession,
  ReplayPlaylistPlayer,
  createFullReplayPlaylistItem,
  createReplaySource,
  parsePlaylistManifest,
  resolvePlaylistItem,
} from "../src/lib";
import type { LoadedReplay, ReplayModel, ReplayPlayerState } from "../src/lib";

test("playlist manifests preserve generic playback policy", () => {
  const manifest = parsePlaylistManifest({
    playback: {
      advanceMode: "manual",
      endMode: "loop",
    },
    replays: [
      {
        id: "replay-a",
        path: "a.replay",
      },
    ],
    items: [
      {
        replay: "replay-a",
        start: { kind: "time", value: 10 },
        end: { kind: "time", value: 20 },
      },
    ],
  });

  assert.deepEqual(manifest.playback, {
    advanceMode: "manual",
    endMode: "loop",
  });
});

test("playlist manifests preserve optional page metadata", () => {
  const manifest = parsePlaylistManifest({
    page: {
      next: "/api/playlists/example?page=2",
      previous: null,
      total: 250,
      count: 100,
      limit: 100,
      offset: 0,
    },
    items: [],
  });

  assert.deepEqual(manifest.page, {
    next: "/api/playlists/example?page=2",
    previous: undefined,
    total: 250,
    count: 100,
    limit: 100,
    offset: 0,
  });
});

test("playlist manifests reject invalid page metadata", () => {
  assert.throws(
    () =>
      parsePlaylistManifest({
        page: {
          total: -1,
        },
        items: [],
      }),
    /manifest\.page\.total/,
  );

  assert.throws(
    () =>
      parsePlaylistManifest({
        page: {
          next: 1,
        },
        items: [],
      }),
    /manifest\.page\.next/,
  );
});

test("playlist manifests reject invalid playback policies", () => {
  assert.throws(
    () =>
      parsePlaylistManifest({
        playback: {
          advanceMode: "sometimes",
        },
        items: [],
      }),
    /manifest\.playback\.advanceMode/,
  );

  assert.throws(
    () =>
      parsePlaylistManifest({
        playback: {
          endMode: "shuffle",
        },
        items: [],
      }),
    /manifest\.playback\.endMode/,
  );
});

test("playlist load cache supports custom loaded result types", async () => {
  const cache = new PlaylistLoadCache<{ replay: string; stats: string }>();
  let loadCount = 0;
  const source = {
    id: "bundle",
    async load() {
      loadCount += 1;
      return {
        replay: "normalized replay",
        stats: "stats timeline",
      };
    },
  };

  assert.deepEqual(await cache.load(source), {
    replay: "normalized replay",
    stats: "stats timeline",
  });
  assert.deepEqual(await cache.load(source), {
    replay: "normalized replay",
    stats: "stats timeline",
  });
  assert.equal(loadCount, 1);
});

test("playlist load cache exposes loading progress and loaded state", async () => {
  const cache = new PlaylistLoadCache<{ replay: string }>();
  const observed: string[] = [];
  cache.subscribe(() => {
    observed.push(cache.getState("tracked").status);
  });

  const loaded = await cache.load({
    id: "tracked",
    async load(context) {
      context?.updateProgress({
        stage: "fetching",
        processedBytes: 4,
        totalBytes: 8,
        progress: 0.5,
      });
      return { replay: "normalized replay" };
    },
  });

  assert.deepEqual(loaded, { replay: "normalized replay" });
  assert.equal(cache.getState("tracked").status, "loaded");
  assert.deepEqual(observed, ["loading", "loading", "loaded"]);
});

test("playlist load cache records preload failures without unhandled rejections", async () => {
  const cache = new PlaylistLoadCache<{ replay: string }>();
  cache.preload([
    {
      id: "missing",
      async load() {
        throw new Error("not found");
      },
    },
  ]);

  await new Promise((resolve) => setTimeout(resolve, 0));
  assert.equal(cache.getState("missing").status, "error");
  assert.equal(cache.getState("missing").error, "not found");
});

test("headless playlist session advances and loops custom loaded bundles", async () => {
  const items = ["first", "second"].map((id) => ({
    replay: {
      id,
      async load() {
        return { bundleId: id };
      },
    },
    start: { kind: "time" as const, value: 0 },
    end: { kind: "time" as const, value: 1 },
  }));
  const session = new PlaylistSession(items, {
    advanceMode: "auto",
    endMode: "loop",
  });

  await session.waitForCurrentItem();
  assert.equal(session.getState().itemIndex, 0);
  assert.deepEqual(session.getState().loaded, { bundleId: "first" });

  assert.equal(await session.completeCurrentItem(), true);
  assert.equal(session.getState().itemIndex, 1);
  assert.deepEqual(session.getState().loaded, { bundleId: "second" });

  assert.equal(await session.completeCurrentItem(), true);
  assert.equal(session.getState().itemIndex, 0);
  assert.deepEqual(session.getState().loaded, { bundleId: "first" });
});

function emptyReplay(duration: number): ReplayModel {
  return {
    frameCount: 2,
    duration,
    frames: [
      {
        time: 0,
        secondsRemaining: 300,
        gameState: 0,
        kickoffCountdown: 0,
      },
      {
        time: duration,
        secondsRemaining: 300 - duration,
        gameState: 0,
        kickoffCountdown: 0,
      },
    ],
    ballFrames: [],
    boostPads: [],
    players: [],
    tickMarks: [],
    timelineEvents: [],
    teamZeroNames: [],
    teamOneNames: [],
  };
}

function replayWithFrames(times: number[]): ReplayModel {
  return {
    frameCount: times.length,
    duration: times.at(-1) ?? 0,
    frames: times.map((time) => ({
      time,
      secondsRemaining: 300 - time,
      gameState: 0,
      kickoffCountdown: 0,
    })),
    ballFrames: [],
    boostPads: [],
    players: [],
    tickMarks: [],
    timelineEvents: [],
    teamZeroNames: [],
    teamOneNames: [],
  };
}

test("full replay playlist item represents the natural one-replay playlist", () => {
  const loaded: LoadedReplay = { replay: emptyReplay(123) };
  const source = createReplaySource("single", async () => loaded);
  const item = createFullReplayPlaylistItem(source, {
    label: "Full replay",
  });

  assert.equal(item.replay.id, "single");
  assert.deepEqual(item.start, { kind: "time", value: 0 });
  assert.equal(item.end.kind, "time");
  assert.equal(item.end.value, Number.POSITIVE_INFINITY);
  assert.equal(item.label, "Full replay");
});

test("playlist clip time bounds resolve to replay time and duration", () => {
  const loaded: LoadedReplay = { replay: replayWithFrames([0, 1, 2, 3, 4, 5]) };
  const source = createReplaySource("clip-replay", async () => loaded);
  const item = {
    replay: source,
    start: { kind: "time" as const, value: 1.25 },
    end: { kind: "time" as const, value: 3.75 },
    label: "Time clip",
  };

  const resolved = resolvePlaylistItem(item, loaded);

  assert.equal(resolved.start.time, 1.25);
  assert.equal(resolved.start.frameIndex, 1);
  assert.equal(resolved.end.time, 3.75);
  assert.equal(resolved.end.frameIndex, 3);
  assert.equal(resolved.duration, 2.5);
});

test("playlist clip frame bounds resolve through replay frame times", () => {
  const loaded: LoadedReplay = { replay: replayWithFrames([0, 0.25, 1.5, 2.25, 4]) };
  const source = createReplaySource("frame-clip-replay", async () => loaded);
  const item = {
    replay: source,
    start: { kind: "frame" as const, value: 2 },
    end: { kind: "frame" as const, value: 4 },
  };

  const resolved = resolvePlaylistItem(item, loaded);

  assert.deepEqual(resolved.start, { frameIndex: 2, time: 1.5 });
  assert.deepEqual(resolved.end, { frameIndex: 4, time: 4 });
  assert.equal(resolved.duration, 2.5);
});

test("playlist clip bounds reject clips that end before they start", () => {
  const loaded: LoadedReplay = { replay: replayWithFrames([0, 1, 2, 3]) };
  const source = createReplaySource("bad-clip-replay", async () => loaded);

  assert.throws(
    () =>
      resolvePlaylistItem(
        {
          replay: source,
          start: { kind: "time", value: 3 },
          end: { kind: "time", value: 1 },
          label: "Backwards clip",
        },
        loaded,
      ),
    /Backwards clip.*ends before it starts/,
  );
});

test("playlist cache evicts least recently used replays while retaining active and prefetched sources", async () => {
  const cache = new PlaylistLoadCache<number>();
  let loads = 0;
  const source = (id: string) => ({ id, load: async () => ++loads });
  await cache.load(source("active"));
  await cache.load(source("next"));
  cache.protect(["active", "next"]);
  for (const id of ["a", "b", "c"]) await cache.load(source(id));
  await cache.load(source("a"));
  await cache.load(source("d"));
  assert.equal(cache.has("b"), false);
  assert.equal(cache.getState("b").status, "idle");
  assert.equal(cache.getStates().length, 5);
  assert.equal(cache.has("active"), true);
  assert.equal(cache.has("next"), true);
  assert.equal(await cache.load(source("a")), 3);
  assert.equal(await cache.load(source("b")), 7);
});

test("evicted in-flight loads cannot overwrite or delete a replacement", async () => {
  const cache = new PlaylistLoadCache<string>(1);
  let rejectOld: (error: Error) => void = () => {};
  let reportOld: () => void = () => {};
  const old = cache.load({
    id: "a",
    load: (context) =>
      new Promise<string>((_resolve, reject) => {
        rejectOld = reject;
        reportOld = () => context?.updateProgress({ progress: 0.5 });
      }),
  });
  await Promise.resolve();
  await cache.load({ id: "b", load: async () => "b" });
  const replacement = cache.load({ id: "a", load: async () => "new" });
  await replacement;
  reportOld();
  rejectOld(new Error("obsolete"));
  await assert.rejects(old, /obsolete/);
  assert.equal(await cache.load({ id: "a", load: async () => "wrong" }), "new");
  assert.equal(cache.getState("a").status, "loaded");
  assert.equal(cache.getState("a").progress, null);
});

test("cleared in-flight loads do not restore cached replay state", async () => {
  const cache = new PlaylistLoadCache<string>();
  let finish: (value: string) => void = () => {};
  const pending = cache.load({
    id: "a",
    load: () =>
      new Promise<string>((resolve) => {
        finish = resolve;
      }),
  });
  await Promise.resolve();
  cache.clear();
  finish("loaded");
  assert.equal(await pending, "loaded");
  assert.equal(cache.has("a"), false);
  assert.deepEqual(cache.getStates(), []);
});

test("PlaylistSession and ReplayPlaylistPlayer constructors handle failing initial loads without unhandled rejections", async () => {
  const unhandled: unknown[] = [];
  const onUnhandled = (reason: unknown) => {
    unhandled.push(reason);
  };
  process.on("unhandledRejection", onUnhandled);
  try {
    const failingSession = new PlaylistSession([
      {
        replay: {
          id: "broken-session",
          async load() {
            throw new Error("session load failed");
          },
        },
        start: { kind: "time", value: 0 },
        end: { kind: "time", value: 1 },
      },
    ]);
    const failingPlayer = new ReplayPlaylistPlayer({} as HTMLElement, [
      {
        replay: {
          id: "broken-player",
          async load() {
            throw new Error("player load failed");
          },
        },
        start: { kind: "time", value: 0 },
        end: { kind: "time", value: 1 },
      },
    ]);

    await new Promise((resolve) => setTimeout(resolve, 10));
    assert.deepEqual(unhandled, []);
    assert.equal(failingSession.getState().error, "session load failed");
    assert.equal(failingPlayer.getState().error, "player load failed");

    await assert.rejects(() => failingSession.waitForCurrentItem(), /session load failed/);
    await assert.rejects(() => failingPlayer.waitForCurrentItem(), /player load failed/);

    failingSession.destroy();
    failingPlayer.destroy();
  } finally {
    process.off("unhandledRejection", onUnhandled);
  }
});

test("ReplayPlaylistPlayer auto-advance pauses active playback and avoids livelock or unhandled rejections", async () => {
  const unhandled: unknown[] = [];
  const onUnhandled = (reason: unknown) => {
    unhandled.push(reason);
  };
  process.on("unhandledRejection", onUnhandled);
  try {
    const playlist = new ReplayPlaylistPlayer(
      {} as HTMLElement,
      [
        {
          replay: {
            id: "clip-1",
            async load() {
              throw new Error("unused");
            },
          },
          start: { kind: "time", value: 0 },
          end: { kind: "time", value: 10 },
        },
        {
          replay: {
            id: "clip-2",
            async load() {
              throw new Error("next item failed");
            },
          },
          start: { kind: "time", value: 0 },
          end: { kind: "time", value: 10 },
        },
      ],
      { autoplay: true, advanceMode: "auto", preloadPolicy: { kind: "none" } },
    );
    await playlist.waitForCurrentItem().catch(() => {});

    let loadCalls = 0;
    let resolveNextLoad!: () => void;
    let rejectNextLoad!: (error: Error) => void;
    const setStateCalls: Array<Partial<ReplayPlayerState>> = [];

    const internals = playlist as unknown as {
      currentItemIndex: number;
      currentResolvedItem: {
        start: { time: number; frameIndex: number };
        end: { time: number; frameIndex: number };
        duration: number;
      };
      playbackIntent: boolean;
      player: {
        setState(patch: Partial<ReplayPlayerState>): void;
        getState(): ReplayPlayerState;
        destroy(): void;
      };
      setCurrentItemIndex(index: number): Promise<void>;
      handlePlayerState(state: ReplayPlayerState): void;
    };

    const basePlayerState = {
      currentTime: 10,
      duration: 10,
      frameIndex: 10,
      playing: true,
      speed: 1,
      cameraDistanceScale: 1,
      customCameraSettings: null,
      cameraViewMode: "free",
      attachedPlayerId: null,
      ballCamEnabled: false,
      boostPickupAnimationEnabled: true,
      hitboxWireframesEnabled: false,
      hitboxOnlyModeEnabled: false,
      skipPostGoalTransitionsEnabled: true,
      skipKickoffsEnabled: false,
      activeMetadata: null,
    } as unknown as ReplayPlayerState;

    internals.currentItemIndex = 0;
    internals.playbackIntent = true;
    internals.currentResolvedItem = {
      start: { time: 0, frameIndex: 0 },
      end: { time: 10, frameIndex: 10 },
      duration: 10,
    };
    internals.player = {
      setState(patch) {
        setStateCalls.push(patch);
        // Simulate ReplayPlayer notifying subscribers synchronously on setState.
        internals.handlePlayerState({ ...basePlayerState, ...patch });
      },
      getState: () => basePlayerState,
      destroy() {},
    };
    internals.setCurrentItemIndex = () => {
      loadCalls += 1;
      return new Promise<void>((resolve, reject) => {
        resolveNextLoad = resolve;
        rejectNextLoad = reject;
      });
    };

    // Simulate multiple animation-frame ticks at endTime while the next item is still loading.
    internals.handlePlayerState(basePlayerState);
    internals.handlePlayerState(basePlayerState);
    internals.handlePlayerState(basePlayerState);

    assert.equal(loadCalls, 1, "auto-advance must not livelock by restarting load on each tick");
    assert.deepEqual(setStateCalls, [{ currentTime: 10, playing: false }]);
    assert.equal(
      internals.playbackIntent,
      true,
      "playbackIntent must stay true across auto-advance",
    );

    // Rejecting the fire-and-forget auto-advance must not trigger an unhandledRejection.
    rejectNextLoad(new Error("next item failed"));
    await new Promise((resolve) => setTimeout(resolve, 10));
    assert.deepEqual(unhandled, []);

    // After settlement, a subsequent auto-advance is allowed again.
    internals.handlePlayerState(basePlayerState);
    assert.equal(loadCalls, 2);
    resolveNextLoad();
    await new Promise((resolve) => setTimeout(resolve, 10));

    playlist.destroy();
  } finally {
    process.off("unhandledRejection", onUnhandled);
  }
});
