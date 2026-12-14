import assert from "node:assert/strict";
import fs from "node:fs";
import path from "node:path";
import { test } from "node:test";
import { fileURLToPath } from "node:url";

import {
  FREE_TO_PLAY_SEASON_COUNT,
  LATEST_SEASON,
  LATEST_SEASON_CODE,
  LEGACY_SEASON_COUNT,
  SEASON_BOUNDARIES,
  seasonCode,
} from "../src/seasons";

const replayModelPath = path.resolve(
  path.dirname(fileURLToPath(import.meta.url)),
  "../../../src/domain/replay_model.rs",
);

function parseRustSeasonBoundaries(source: string) {
  const tableMatch = source.match(/pub const SEASON_BOUNDARIES:[^=]*=\s*&\[([\s\S]*?)\n\];/);
  assert.ok(tableMatch, "expected SEASON_BOUNDARIES table in src/domain/replay_model.rs");

  const entryPattern =
    /SeasonStart::new\(\s*(\d+),\s*(\d+),\s*(\d+),\s*(\d+),\s*(\d+)\s*\)\s*,\s*ReplaySeason::new\(\s*SeasonEra::(Legacy|FreeToPlay),\s*(\d+)\s*\)/g;
  const entries = [];
  for (const match of tableMatch[1].matchAll(entryPattern)) {
    entries.push({
      start: {
        year: Number(match[1]),
        month: Number(match[2]),
        day: Number(match[3]),
        hour: Number(match[4]),
        minute: Number(match[5]),
      },
      season: {
        era: match[6],
        number: Number(match[7]),
      },
    });
  }
  return entries;
}

test("SEASON_BOUNDARIES matches Rust src/domain/replay_model.rs exactly", () => {
  const rustSource = fs.readFileSync(replayModelPath, "utf8");
  const rustEntries = parseRustSeasonBoundaries(rustSource);
  assert.deepEqual(SEASON_BOUNDARIES, rustEntries);
});

test("derives season counts, latest season, and canonical codes", () => {
  assert.equal(LEGACY_SEASON_COUNT, 12);
  assert.equal(FREE_TO_PLAY_SEASON_COUNT, 25);
  assert.deepEqual(LATEST_SEASON, { era: "FreeToPlay", number: 25 });
  assert.equal(LATEST_SEASON_CODE, "f25");
  assert.equal(seasonCode({ era: "Legacy", number: 12 }), "s12");
  assert.equal(seasonCode({ era: "FreeToPlay", number: 24 }), "f24");
});
