import { spawnSync } from "node:child_process";
import fs from "node:fs/promises";
import os from "node:os";
import path from "node:path";
import process from "node:process";
import { fileURLToPath } from "node:url";

const scriptDir = fileURLToPath(new URL(".", import.meta.url));
const repoRoot = path.resolve(scriptDir, "../..");

const TARGETS = {
  raw: {
    outputDir: path.join(repoRoot, "js/player/src/generated"),
    cargoRuns: [
      {
        manifestPath: path.join(repoRoot, "Cargo.toml"),
        filters: [
          "collector::replay_data::export_bindings",
          "replay_model::export_bindings",
          "stats::calculators::flip_reset::export_bindings",
          "interop::player::playlist_manifest::export_bindings",
          "interop::ts_bindings::export_bindings",
        ],
      },
      {
        manifestPath: path.join(repoRoot, "crates/subtr-actor-training/Cargo.toml"),
        filters: ["export_bindings"],
      },
    ],
    reexports: [],
  },
  stats: {
    outputDir: path.join(repoRoot, "js/stat-evaluation-player/src/generated"),
    cargoRuns: [
      {
        manifestPath: path.join(repoRoot, "Cargo.toml"),
        filters: [
          "stats::timeline::types::export_bindings",
          "stats::calculators::backboard::export_bindings",
          "stats::calculators::backboard_bounce::export_bindings",
          "stats::calculators::ball_carry::export_bindings",
          "stats::calculators::boost::export_bindings",
          "stats::calculators::bump::export_bindings",
          "stats::calculators::ceiling_shot::export_bindings",
          "stats::calculators::wall_aerial::export_bindings",
          "stats::calculators::wall_aerial_shot::export_bindings",
          "stats::calculators::center::export_bindings",
          "stats::calculators::demo::export_bindings",
          "stats::calculators::dodge_physics::export_bindings",
          "stats::calculators::dodge_reset::export_bindings",
          "stats::calculators::flip_reset::export_bindings",
          "stats::calculators::double_tap::export_bindings",
          "stats::calculators::fifty_fifty::export_bindings",
          "stats::calculators::kickoff::export_bindings",
          "stats::calculators::flick::export_bindings",
          "stats::calculators::flip_impulse::export_bindings",
          "stats::calculators::half_flip::export_bindings",
          "stats::calculators::half_volley::export_bindings",
          "stats::calculators::live_play::export_bindings",
          "stats::calculators::match_stats::export_bindings",
          "stats::calculators::movement::export_bindings",
          "stats::calculators::one_timer::export_bindings",
          "stats::calculators::pass::export_bindings",
          "stats::calculators::pinch::export_bindings",
          "stats::calculators::positioning::export_bindings",
          "stats::calculators::possession::export_bindings",
          "stats::calculators::loose_possession::export_bindings",
          "stats::calculators::player_possession::export_bindings",
          "stats::calculators::powerslide::export_bindings",
          "stats::calculators::ball_half::export_bindings",
          "stats::calculators::ball_third::export_bindings",
          "stats::calculators::territorial_pressure::export_bindings",
          "stats::calculators::rotation::export_bindings",
          "stats::calculators::player_state_span::export_bindings",
          "stats::calculators::rush::export_bindings",
          "stats::calculators::speed_flip::export_bindings",
          "stats::calculators::wavedash::export_bindings",
          "stats::calculators::touch::export_bindings",
          "stats::calculators::whiff::export_bindings",
          "stats::labels::export_bindings",
          "stats::calculators::event_definition::export_bindings",
        ],
      },
    ],
    reexports: [
      "HeaderPropTs",
      "PlayerInfo",
      "Ps4IdTs",
      "PsyNetIdTs",
      "RemoteIdTs",
      "ReplayData",
      "ReplayMeta",
      "SwitchIdTs",
      "TouchEvent",
    ],
  },
};

function runCargoExport(manifestPath, filters, exportDir) {
  const result = spawnSync(
    "cargo",
    ["test", "--manifest-path", manifestPath, "--lib", "--", ...filters],
    {
      cwd: repoRoot,
      env: {
        ...process.env,
        TS_RS_EXPORT_DIR: exportDir,
        TS_RS_IMPORT_EXTENSION: "ts",
      },
      stdio: "inherit",
    },
  );
  if (result.error) {
    throw result.error;
  }
  if (result.status !== 0) {
    throw new Error(
      `cargo test binding export failed for ${path.relative(repoRoot, manifestPath)} (exit ${result.status})`,
    );
  }
}

async function listFilesRecursive(dir, baseDir = dir) {
  let entries;
  try {
    entries = await fs.readdir(dir, { withFileTypes: true });
  } catch (error) {
    if (error && typeof error === "object" && "code" in error && error.code === "ENOENT") {
      return [];
    }
    throw error;
  }

  const files = [];
  for (const entry of entries) {
    const fullPath = path.join(dir, entry.name);
    if (entry.isDirectory()) {
      files.push(...(await listFilesRecursive(fullPath, baseDir)));
    } else if (entry.isFile()) {
      files.push(path.relative(baseDir, fullPath));
    }
  }
  files.sort((left, right) => (left < right ? -1 : left > right ? 1 : 0));
  return files;
}

async function stripTrailingWhitespace(dir) {
  const files = await listFilesRecursive(dir);
  for (const relativePath of files) {
    if (!relativePath.endsWith(".ts")) {
      continue;
    }
    const fullPath = path.join(dir, relativePath);
    const original = await fs.readFile(fullPath, "utf8");
    const cleaned = original.replace(/[ \t]+$/gm, "");
    if (cleaned !== original) {
      await fs.writeFile(fullPath, cleaned, "utf8");
    }
  }
}

async function generateInto(target, outputDir) {
  await fs.mkdir(outputDir, { recursive: true });
  for (const run of target.cargoRuns) {
    runCargoExport(run.manifestPath, run.filters, outputDir);
  }
  await stripTrailingWhitespace(outputDir);
  for (const typeName of target.reexports) {
    const shim = `export type { ${typeName} } from "@rlrml/player/generated/${typeName}";\n`;
    await fs.writeFile(path.join(outputDir, `${typeName}.ts`), shim, "utf8");
  }
}

async function compareDirectories(expectedDir, actualDir) {
  const [expectedFiles, actualFiles] = await Promise.all([
    listFilesRecursive(expectedDir),
    listFilesRecursive(actualDir),
  ]);
  const expectedSet = new Set(expectedFiles);
  const actualSet = new Set(actualFiles);
  const differences = [];

  for (const file of expectedFiles) {
    if (!actualSet.has(file)) {
      differences.push(`stale file in tracked directory: ${file}`);
    }
  }
  for (const file of actualFiles) {
    if (!expectedSet.has(file)) {
      differences.push(`missing file in tracked directory: ${file}`);
    }
  }
  for (const file of expectedFiles) {
    if (!actualSet.has(file)) {
      continue;
    }
    const [expectedContent, actualContent] = await Promise.all([
      fs.readFile(path.join(expectedDir, file), "utf8"),
      fs.readFile(path.join(actualDir, file), "utf8"),
    ]);
    if (expectedContent !== actualContent) {
      differences.push(`content mismatch: ${file}`);
    }
  }

  return differences;
}

async function main() {
  const args = process.argv.slice(2);
  const verify = args.includes("--verify");
  const targetName = args.find((arg) => !arg.startsWith("--"));
  const target = targetName ? TARGETS[targetName] : undefined;

  if (!target) {
    console.error("Usage: node generate-ts-types.mjs <raw|stats> [--verify]");
    process.exit(1);
  }

  if (!verify) {
    await generateInto(target, target.outputDir);
    return;
  }

  const tempDir = await fs.mkdtemp(path.join(os.tmpdir(), `subtr-actor-ts-types-${targetName}-`));
  try {
    try {
      await fs.cp(target.outputDir, tempDir, { recursive: true });
    } catch (error) {
      if (!(error && typeof error === "object" && "code" in error && error.code === "ENOENT")) {
        throw error;
      }
    }
    await generateInto(target, tempDir);
    const differences = await compareDirectories(target.outputDir, tempDir);
    if (differences.length > 0) {
      const relativeOutputDir = path.relative(repoRoot, target.outputDir);
      console.error(`Generated TypeScript bindings in ${relativeOutputDir} are out of date:`);
      for (const difference of differences) {
        console.error(`  - ${difference}`);
      }
      process.exit(1);
    }
  } finally {
    await fs.rm(tempDir, { recursive: true, force: true });
  }
}

await main();
