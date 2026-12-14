// Canonical Rocket League competitive-season catalog for JavaScript/TypeScript
// consumers of subtr-actor.
//
// Mirrors `SEASON_BOUNDARIES` and `ReplaySeason::code` in
// `src/domain/replay_model.rs` (checked for exact parity by
// `test/seasons.test.ts`), so downstream apps can import season boundaries and
// counts from `@rlrml/player/seasons` without pulling in three.js or WASM.

import type { ReplaySeason } from "./generated/ReplaySeason";
import type { SeasonEra } from "./generated/SeasonEra";
import type { SeasonStart } from "./generated/SeasonStart";

export type { ReplaySeason, SeasonEra, SeasonStart };

export interface SeasonBoundary {
  readonly start: Readonly<SeasonStart>;
  readonly season: Readonly<ReplaySeason>;
}

/** Competitive-season start instants (UTC), ascending by date. */
export const SEASON_BOUNDARIES: readonly SeasonBoundary[] = [
  // Pre-free-to-play numbered competitive seasons.
  {
    start: { year: 2016, month: 2, day: 10, hour: 17, minute: 0 },
    season: { era: "Legacy", number: 1 },
  },
  {
    start: { year: 2016, month: 6, day: 20, hour: 16, minute: 0 },
    season: { era: "Legacy", number: 2 },
  },
  {
    start: { year: 2016, month: 9, day: 8, hour: 16, minute: 0 },
    season: { era: "Legacy", number: 3 },
  },
  {
    start: { year: 2017, month: 3, day: 22, hour: 16, minute: 0 },
    season: { era: "Legacy", number: 4 },
  },
  {
    start: { year: 2017, month: 9, day: 13, hour: 16, minute: 0 },
    season: { era: "Legacy", number: 5 },
  },
  {
    start: { year: 2018, month: 3, day: 7, hour: 17, minute: 0 },
    season: { era: "Legacy", number: 6 },
  },
  {
    start: { year: 2018, month: 9, day: 25, hour: 16, minute: 0 },
    season: { era: "Legacy", number: 7 },
  },
  {
    start: { year: 2019, month: 3, day: 27, hour: 16, minute: 0 },
    season: { era: "Legacy", number: 8 },
  },
  {
    start: { year: 2019, month: 8, day: 22, hour: 16, minute: 0 },
    season: { era: "Legacy", number: 9 },
  },
  {
    start: { year: 2019, month: 12, day: 4, hour: 17, minute: 0 },
    season: { era: "Legacy", number: 10 },
  },
  {
    start: { year: 2020, month: 4, day: 8, hour: 16, minute: 0 },
    season: { era: "Legacy", number: 11 },
  },
  {
    start: { year: 2020, month: 7, day: 8, hour: 16, minute: 0 },
    season: { era: "Legacy", number: 12 },
  },
  // Free-to-play era.
  {
    start: { year: 2020, month: 9, day: 23, hour: 16, minute: 0 },
    season: { era: "FreeToPlay", number: 1 },
  },
  {
    start: { year: 2020, month: 12, day: 9, hour: 17, minute: 0 },
    season: { era: "FreeToPlay", number: 2 },
  },
  {
    start: { year: 2021, month: 4, day: 7, hour: 15, minute: 0 },
    season: { era: "FreeToPlay", number: 3 },
  },
  {
    start: { year: 2021, month: 8, day: 11, hour: 16, minute: 0 },
    season: { era: "FreeToPlay", number: 4 },
  },
  {
    start: { year: 2021, month: 11, day: 17, hour: 17, minute: 0 },
    season: { era: "FreeToPlay", number: 5 },
  },
  {
    start: { year: 2022, month: 3, day: 9, hour: 17, minute: 0 },
    season: { era: "FreeToPlay", number: 6 },
  },
  {
    start: { year: 2022, month: 6, day: 15, hour: 16, minute: 0 },
    season: { era: "FreeToPlay", number: 7 },
  },
  {
    start: { year: 2022, month: 9, day: 7, hour: 16, minute: 0 },
    season: { era: "FreeToPlay", number: 8 },
  },
  {
    start: { year: 2022, month: 12, day: 7, hour: 17, minute: 0 },
    season: { era: "FreeToPlay", number: 9 },
  },
  {
    start: { year: 2023, month: 3, day: 8, hour: 17, minute: 0 },
    season: { era: "FreeToPlay", number: 10 },
  },
  {
    start: { year: 2023, month: 6, day: 7, hour: 16, minute: 0 },
    season: { era: "FreeToPlay", number: 11 },
  },
  {
    start: { year: 2023, month: 9, day: 6, hour: 16, minute: 0 },
    season: { era: "FreeToPlay", number: 12 },
  },
  {
    start: { year: 2023, month: 12, day: 6, hour: 17, minute: 0 },
    season: { era: "FreeToPlay", number: 13 },
  },
  {
    start: { year: 2024, month: 3, day: 6, hour: 17, minute: 0 },
    season: { era: "FreeToPlay", number: 14 },
  },
  {
    start: { year: 2024, month: 6, day: 5, hour: 16, minute: 0 },
    season: { era: "FreeToPlay", number: 15 },
  },
  {
    start: { year: 2024, month: 9, day: 4, hour: 16, minute: 0 },
    season: { era: "FreeToPlay", number: 16 },
  },
  {
    start: { year: 2024, month: 12, day: 4, hour: 17, minute: 0 },
    season: { era: "FreeToPlay", number: 17 },
  },
  {
    start: { year: 2025, month: 3, day: 14, hour: 16, minute: 0 },
    season: { era: "FreeToPlay", number: 18 },
  },
  {
    start: { year: 2025, month: 6, day: 18, hour: 15, minute: 0 },
    season: { era: "FreeToPlay", number: 19 },
  },
  {
    start: { year: 2025, month: 9, day: 17, hour: 16, minute: 0 },
    season: { era: "FreeToPlay", number: 20 },
  },
  {
    start: { year: 2025, month: 12, day: 10, hour: 17, minute: 0 },
    season: { era: "FreeToPlay", number: 21 },
  },
  {
    start: { year: 2026, month: 3, day: 11, hour: 16, minute: 0 },
    season: { era: "FreeToPlay", number: 22 },
  },
  {
    start: { year: 2026, month: 6, day: 10, hour: 16, minute: 0 },
    season: { era: "FreeToPlay", number: 23 },
  },
  {
    start: { year: 2026, month: 9, day: 23, hour: 16, minute: 0 },
    season: { era: "FreeToPlay", number: 24 },
  },
  {
    start: { year: 2026, month: 12, day: 14, hour: 17, minute: 0 },
    season: { era: "FreeToPlay", number: 25 },
  },
];

/** Canonical short code for a season, e.g. `"f25"` or `"s12"`. */
export function seasonCode(season: Readonly<ReplaySeason>): string {
  return `${season.era === "Legacy" ? "s" : "f"}${season.number}`;
}

/** Number of legacy (pre-free-to-play) seasons in `SEASON_BOUNDARIES`. */
export const LEGACY_SEASON_COUNT: number = SEASON_BOUNDARIES.filter(
  (entry) => entry.season.era === "Legacy",
).length;

/** Number of free-to-play seasons in `SEASON_BOUNDARIES`. */
export const FREE_TO_PLAY_SEASON_COUNT: number = SEASON_BOUNDARIES.filter(
  (entry) => entry.season.era === "FreeToPlay",
).length;

/** Most recent competitive season in `SEASON_BOUNDARIES`. */
export const LATEST_SEASON: Readonly<ReplaySeason> =
  SEASON_BOUNDARIES[SEASON_BOUNDARIES.length - 1].season;

/** Canonical short code for `LATEST_SEASON` (e.g. `"f25"`). */
export const LATEST_SEASON_CODE: string = seasonCode(LATEST_SEASON);
