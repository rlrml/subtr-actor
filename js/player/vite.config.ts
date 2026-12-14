import { defineConfig } from "vite";
import path from "node:path";
import { fileURLToPath } from "node:url";
import wasm from "vite-plugin-wasm";

const rootDir = fileURLToPath(new URL(".", import.meta.url));
const srcDir = path.resolve(rootDir, "src");
const distDir = path.resolve(rootDir, "dist");

export default defineConfig({
  base: "./",
  plugins: [wasm()],
  resolve: {
    alias: {
      "@": srcDir,
    },
  },
  worker: {
    rollupOptions: {
      // The player library keeps the wasm package external so consumers resolve it.
      external: ["@rlrml/subtr-actor"],
    },
  },
  server: {
    fs: {
      allow: [path.resolve(rootDir, "..")],
    },
  },
  build: {
    outDir: distDir,
    emptyOutDir: true,
    lib: {
      // `boost-units` and `seasons` are dependency-free entries so consumers
      // can rescale boost or read season metadata without pulling in the full
      // player (three.js / wasm).
      entry: {
        index: path.resolve(srcDir, "lib.ts"),
        "boost-units": path.resolve(srcDir, "boost-units.ts"),
        seasons: path.resolve(srcDir, "seasons.ts"),
      },
      formats: ["es"],
    },
    rollupOptions: {
      external: ["@rlrml/subtr-actor", "camera-controls", "three", /^three\//],
    },
  },
});
