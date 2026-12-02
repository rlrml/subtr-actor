import path from "node:path";
import { defineConfig } from "../stat-evaluation-player/node_modules/vite/dist/node/index.js";
import {
  ensureWasmPackageFresh,
  getWasmWatchTargets,
  isWasmSourcePath,
} from "../scripts/ensure-wasm-package.mjs";

function ensureWasmBindingsPlugin() {
  let rebuild = Promise.resolve();

  const queueRebuild = (force = false) => {
    const next = rebuild
      .catch(() => {})
      .then(() =>
        ensureWasmPackageFresh({
          force,
          log: (message: string) => console.log(message),
        }),
      );
    rebuild = next.catch(() => {});
    return next;
  };

  return {
    name: "ensure-wasm-bindings",
    async buildStart() {
      await queueRebuild();
    },
    async configureServer(server: any) {
      await queueRebuild();
      server.watcher.add(getWasmWatchTargets());

      const rebuildOnChange = async (filePath: string) => {
        if (!isWasmSourcePath(filePath)) {
          return;
        }
        try {
          await queueRebuild(true);
          server.ws.send({ type: "full-reload" });
        } catch (error: unknown) {
          server.config.logger.error(error instanceof Error ? error.message : String(error));
        }
      };

      server.watcher.on("change", rebuildOnChange);
      server.watcher.on("add", rebuildOnChange);
      server.watcher.on("unlink", rebuildOnChange);
    },
  };
}

export default defineConfig({
  base: "./",
  plugins: [ensureWasmBindingsPlugin()],
  publicDir: path.resolve(import.meta.dirname, "../player/public"),
  resolve: {
    alias: {
      "@rlrml/subtr-actor": path.resolve(import.meta.dirname, "../pkg/rl_replay_subtr_actor.js"),
      "@rlrml/player": path.resolve(import.meta.dirname, "../player/src/lib.ts"),
      "camera-controls": path.resolve(
        import.meta.dirname,
        "../stat-evaluation-player/node_modules/camera-controls",
      ),
      three: path.resolve(import.meta.dirname, "../stat-evaluation-player/node_modules/three"),
    },
  },
  server: {
    fs: {
      allow: [path.resolve(import.meta.dirname, "..")],
    },
  },
  worker: {
    rollupOptions: {
      external: [],
    },
  },
  optimizeDeps: {
    exclude: ["@rlrml/subtr-actor", "@rlrml/player"],
  },
  build: {
    outDir: path.resolve(import.meta.dirname, "dist"),
    emptyOutDir: true,
  },
});
