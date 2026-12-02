import test from "node:test";
import assert from "node:assert/strict";

import {
  renderBoostStats,
  renderAbsolutePositioningStats,
  renderHalfFlipStats,
  renderRelativePositioningStats,
  renderSpeedFlipStats,
  renderWavedashStats,
  renderWhiffStats,
} from "./stat-modules/renderers.ts";
import { createPlayerStatsSnapshot, createPositioningStats } from "./testStatsTimeline.ts";

test("relative positioning renderer shows times and derives percentages from accumulated times", () => {
  const positioning = createPositioningStats({
    active_game_time: 4,
    tracked_time: 4,
    time_defensive_half: 0,
    time_offensive_half: 0,
    time_demolished: 0,
    time_no_teammates: 0,
    time_most_back: 1,
    time_most_forward: 2,
    time_mid_role: 1,
    time_other_role: 0,
    time_closest_to_ball_team: 3,
    time_closest_to_ball_absolute: 1,
    time_farthest_from_ball: 1,
    time_behind_ball: 1,
    time_level_with_ball: 1,
    time_in_front_of_ball: 2,
  });

  const html = renderRelativePositioningStats(positioning);

  assert.match(html, /Most back.*1\.0s \(25%\)/s);
  assert.match(html, /Most forward.*2\.0s \(50%\)/s);
  assert.match(html, /Mid role.*1\.0s \(25%\)/s);
  assert.match(html, /Other role.*0\.0s \(0%\)/s);
  assert.match(html, /Closest on team.*3\.0s \(75%\)/s);
  assert.match(html, /Closest overall.*1\.0s \(25%\)/s);
  assert.match(html, /Farthest from ball.*1\.0s \(25%\)/s);
  assert.match(html, /Behind ball.*1\.0s \(25%\)/s);
  assert.match(html, /Level with ball.*1\.0s \(25%\)/s);
  assert.match(html, /In front of ball.*2\.0s \(50%\)/s);
});

test("absolute positioning renderer shows time shares and derives averages from accumulated sums", () => {
  const positioning = createPositioningStats({
    active_game_time: 4,
    tracked_time: 4,
    time_demolished: 0,
    time_no_teammates: 0,
    time_most_back: 0,
    time_most_forward: 0,
    time_mid_role: 0,
    time_other_role: 0,
    time_defensive_third: 1.5,
    time_neutral_third: 1,
    time_offensive_third: 1.5,
    time_defensive_half: 2.5,
    time_offensive_half: 1.5,
    sum_distance_to_teammates: 420,
    sum_distance_to_ball: 820,
  });

  const html = renderAbsolutePositioningStats(positioning);

  assert.match(html, /Defensive zone.*1\.5s \(38%\)/s);
  assert.match(html, /Neutral zone.*1\.0s \(25%\)/s);
  assert.match(html, /Offensive zone.*1\.5s \(38%\)/s);
  assert.match(html, /Defensive half.*2\.5s \(63%\)/s);
  assert.match(html, /Offensive half.*1\.5s \(38%\)/s);
  assert.match(html, /To teammates.*105/s);
  assert.match(html, /To ball.*205/s);
});

test("boost renderer shows tracked-time shares for all boost time buckets", () => {
  const boost = createPlayerStatsSnapshot({
    boost: {
      tracked_time: 8,
      boost_integral: 0,
      time_zero_boost: 1,
      time_hundred_boost: 2,
      time_boost_0_25: 1.5,
      time_boost_25_50: 2,
      time_boost_50_75: 1,
      time_boost_75_100: 0.5,
      amount_collected: 0,
      amount_collected_inactive: 0,
      big_pads_collected_inactive: 0,
      small_pads_collected_inactive: 0,
      amount_stolen: 0,
      big_pads_collected: 0,
      small_pads_collected: 0,
      big_pads_stolen: 0,
      small_pads_stolen: 0,
      amount_collected_big: 0,
      amount_stolen_big: 0,
      amount_collected_small: 0,
      amount_stolen_small: 0,
      amount_respawned: 0,
      overfill_total: 0,
      overfill_from_stolen: 0,
      amount_used: 0,
      amount_used_while_grounded: 0,
      amount_used_while_airborne: 0,
      amount_used_while_supersonic: 0,
    },
  }).boost;

  const html = renderBoostStats(boost);

  assert.match(html, /Time @ 0.*1\.0s \(13%\)/s);
  assert.match(html, /Time 0-25.*1\.5s \(19%\)/s);
  assert.match(html, /Time 25-50.*2\.0s \(25%\)/s);
  assert.match(html, /Time 50-75.*1\.0s \(13%\)/s);
  assert.match(html, /Time 75-100.*0\.5s \(6%\)/s);
  assert.match(html, /Time @ 100.*2\.0s \(25%\)/s);
  assert.doesNotMatch(html, /Inferred .*pads/s);
  assert.doesNotMatch(html, /Ghost pickups/s);
  assert.doesNotMatch(html, /Missed pickups/s);
});

test("whiff renderer shows counts and derives average closest approach", () => {
  const whiff = createPlayerStatsSnapshot({
    whiff: {
      whiff_count: 2,
      beaten_to_ball_count: 1,
      grounded_whiff_count: 1,
      aerial_whiff_count: 1,
      dodge_whiff_count: 1,
      last_closest_approach_distance: 96,
      best_closest_approach_distance: 72,
      cumulative_closest_approach_distance: 200,
      time_since_last_whiff: 1.25,
    },
  }).whiff;

  const html = renderWhiffStats(whiff);

  assert.match(html, /Whiffs.*2/s);
  assert.match(html, /Beaten to ball.*1/s);
  assert.match(html, /Grounded.*1/s);
  assert.match(html, /Aerial.*1/s);
  assert.match(html, /Dodge.*1/s);
  assert.match(html, /Last closest.*96/s);
  assert.match(html, /Best closest.*72/s);
  assert.match(html, /Avg closest.*100/s);
  assert.match(html, /Since last.*1\.25s/s);
});

test("wavedash renderer shows quality counts and derives average quality", () => {
  const wavedash = createPlayerStatsSnapshot({
    wavedash: {
      count: 2,
      high_confidence_count: 1,
      last_quality: 0.74,
      best_quality: 0.86,
      cumulative_quality: 1.5,
      time_since_last_wavedash: 0.9,
    },
  }).wavedash;

  const html = renderWavedashStats(wavedash);

  assert.match(html, /Attempts.*2/s);
  assert.match(html, /High conf.*1/s);
  assert.match(html, /Last quality.*74%/s);
  assert.match(html, /Avg quality.*75%/s);
  assert.match(html, /Best quality.*86%/s);
  assert.match(html, /Since last.*0\.90s/s);
});

test("half flip renderer shows quality counts and derives average quality", () => {
  const halfFlip = createPlayerStatsSnapshot({
    half_flip: {
      count: 2,
      high_confidence_count: 1,
      last_quality: 0.72,
      best_quality: 0.88,
      cumulative_quality: 1.4,
      time_since_last_half_flip: 0.75,
    },
  }).half_flip;

  const html = renderHalfFlipStats(halfFlip);

  assert.match(html, /Attempts.*2/s);
  assert.match(html, /High conf.*1/s);
  assert.match(html, /Last quality.*72%/s);
  assert.match(html, /Avg quality.*70%/s);
  assert.match(html, /Best quality.*88%/s);
  assert.match(html, /Since last.*0\.75s/s);
});

test("speed flip renderer shows quality distributions, averages, sub-scores, and top flaws", () => {
  const speedFlip = createPlayerStatsSnapshot({
    speed_flip: {
      count: 4,
      high_confidence_count: 3,
      clean_count: 2,
      elite_quality_count: 2,
      solid_quality_count: 1,
      rough_quality_count: 1,
      boosted_count: 3,
      boostless_count: 1,
      kickoff_count: 2,
      supersonic_count: 3,
      last_quality: 0.88,
      best_quality: 0.94,
      cumulative_quality: 3.2,
      last_cancel_onset_ms: 48,
      best_cancel_onset_ms: 35,
      cumulative_cancel_onset_ms: 240,
      cancel_onset_sample_count: 4,
      last_dodge_angle_degrees: 34,
      cumulative_dodge_angle_degrees: 144,
      dodge_angle_sample_count: 4,
      quality_sample_count: 4,
      cumulative_cancel_timing_score: 3.4,
      cumulative_cancel_hold_score: 3.2,
      cumulative_dodge_angle_score: 3.6,
      cumulative_jump_crispness_score: 3.0,
      cumulative_recovery_score: 3.2,
      cumulative_boost_efficiency_score: 2.7,
      boost_efficiency_sample_count: 3,
      cumulative_pre_turn_angle_degrees: 24,
      cumulative_max_height: 340,
      cumulative_first_jump_delay_seconds: 0.44,
      first_jump_delay_sample_count: 4,
      last_primary_flaw: "late_cancel",
      time_since_last_speed_flip: 1.5,
      labeled_event_counts: {
        entries: [
          {
            labels: [{ key: "primary_flaw", value: "clean" }],
            count: 2,
          },
          {
            labels: [{ key: "primary_flaw", value: "late_cancel" }],
            count: 2,
          },
        ],
      },
    },
  }).speed_flip;

  const html = renderSpeedFlipStats(speedFlip);

  assert.match(html, /Attempts.*4/s);
  assert.match(html, /Clean.*2 \(50\.0%\)/s);
  assert.match(html, /Elite \/ Solid \/ Rough.*2 \/ 1 \/ 1/s);
  assert.match(html, /Boosted \/ boostless.*3 \/ 1/s);
  assert.match(html, /Last \/ Avg \/ Best.*88% \/ 80% \/ 94%/s);
  assert.match(html, /Cancel avg \/ best.*60ms \/ 35ms/s);
  assert.match(html, /Top flaws.*late cancel \(2\)/s);
  assert.match(html, /Last feedback.*late cancel/s);
});
