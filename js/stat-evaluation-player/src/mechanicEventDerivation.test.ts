import test from "node:test";
import assert from "node:assert/strict";

import { applyMechanicEventDerivedStats } from "./mechanicEventDerivation.ts";
import { createStatsFrame, createStatsTimeline } from "./testStatsTimeline.ts";

const playerId = { Steam: "mechanic-player" } as Record<string, unknown>;

test("mechanic event derivation can populate compacted half-flip and wavedash stats", () => {
  const timeline = createStatsTimeline({
    events: {
      speed_flip: [
        {
          time: 2,
          frame: 20,
          resolved_time: 3.5,
          resolved_frame: 35,
          player: playerId,
          is_team_0: true,
          time_since_kickoff_start: 0.1,
          start_position: [0, 0, 0],
          end_position: [1, 0, 0],
          start_speed: 900,
          max_speed: 1800,
          forward_speed_gain: 600,
          min_travel_alignment: 0.9,
          max_forward_deviation_degrees: 24,
          roll_sweep_degrees: 160,
          dodge_side_component: 0.8,
          confidence: 0.76,
        },
      ],
      half_flip: [
        {
          time: 2,
          frame: 20,
          player: playerId,
          is_team_0: true,
          start_position: [0, 0, 0],
          end_position: [1, 0, 0],
          start_speed: 300,
          end_speed: 600,
          start_backward_alignment: 0.8,
          best_reorientation_alignment: 0.9,
          best_forward_reversal: 0.85,
          max_forward_vertical: 0.4,
          confidence: 0.8,
        },
      ],
      wavedash: [
        {
          time: 3,
          frame: 30,
          player: playerId,
          is_team_0: true,
          dodge_time: 2.8,
          dodge_frame: 28,
          time_since_dodge: 0.2,
          dodge_position: [0, 0, 30],
          landing_position: [1, 0, 17],
          start_speed: 500,
          landing_speed: 900,
          horizontal_speed_gain: 400,
          landing_uprightness: 0.9,
          confidence: 0.7,
        },
      ],
    },
    frames: [
      createStatsFrame({
        frame_number: 20,
        time: 2,
        gameplay_phase: "active_play",
        players: [{ player_id: playerId, is_team_0: true }],
      }),
      createStatsFrame({
        frame_number: 25,
        time: 2.5,
        gameplay_phase: "post_goal",
        is_live_play: false,
        players: [{ player_id: playerId, is_team_0: true }],
      }),
      createStatsFrame({
        frame_number: 35,
        time: 3.5,
        gameplay_phase: "active_play",
        players: [{ player_id: playerId, is_team_0: true }],
      }),
    ],
  });

  for (const frame of timeline.frames) {
    for (const player of frame.players) {
      for (const key of Object.keys(player.half_flip)) {
        delete (player.half_flip as Record<string, unknown>)[key];
      }
      for (const key of Object.keys(player.speed_flip)) {
        delete (player.speed_flip as Record<string, unknown>)[key];
      }
      for (const key of Object.keys(player.wavedash)) {
        delete (player.wavedash as Record<string, unknown>)[key];
      }
    }
  }

  applyMechanicEventDerivedStats(timeline);

  assert.equal(timeline.frames[0]?.players[0]?.half_flip.count, 1);
  assert.equal(timeline.frames[0]?.players[0]?.half_flip.high_confidence_count, 1);
  assert.equal(timeline.frames[0]?.players[0]?.half_flip.is_last_half_flip, true);
  assert.equal(timeline.frames[1]?.players[0]?.half_flip.frames_since_last_half_flip, 0);
  assert.equal(timeline.frames[1]?.players[0]?.half_flip.time_since_last_half_flip, 0);
  assert.equal(timeline.frames[1]?.players[0]?.half_flip.is_last_half_flip, true);
  assert.equal(timeline.frames[2]?.players[0]?.half_flip.frames_since_last_half_flip, 15);
  assert.equal(timeline.frames[2]?.players[0]?.half_flip.time_since_last_half_flip, 1.5);
  assert.equal(timeline.frames[2]?.players[0]?.half_flip.is_last_half_flip, false);

  assert.equal(timeline.frames[0]?.players[0]?.speed_flip.count, 0);
  assert.equal(timeline.frames[1]?.players[0]?.speed_flip.count, 0);
  assert.equal(timeline.frames[2]?.players[0]?.speed_flip.count, 1);
  assert.equal(timeline.frames[2]?.players[0]?.speed_flip.high_confidence_count, 1);
  assert.equal(timeline.frames[2]?.players[0]?.speed_flip.last_speed_flip_frame, 20);
  assert.equal(timeline.frames[2]?.players[0]?.speed_flip.frames_since_last_speed_flip, 0);
  assert.equal(timeline.frames[2]?.players[0]?.speed_flip.is_last_speed_flip, true);

  assert.equal(timeline.frames[0]?.players[0]?.wavedash.count, 0);
  assert.equal(timeline.frames[1]?.players[0]?.wavedash.count, 0);
  assert.equal(timeline.frames[2]?.players[0]?.wavedash.count, 1);
  assert.equal(timeline.frames[2]?.players[0]?.wavedash.high_confidence_count, 0);
  assert.equal(timeline.frames[2]?.players[0]?.wavedash.last_quality, 0.7);
  assert.equal(timeline.frames[2]?.players[0]?.wavedash.is_last_wavedash, true);
});

test("mechanic event derivation aggregates speed flip quality diagnostics", () => {
  const timeline = createStatsTimeline({
    events: {
      speed_flip: [
        {
          time: 2,
          frame: 20,
          resolved_time: 2.6,
          resolved_frame: 26,
          player: playerId,
          is_team_0: true,
          time_since_kickoff_start: 0.35,
          start_position: [0, 0, 0],
          end_position: [1, 0, 0],
          start_speed: 900,
          max_speed: 2250,
          forward_speed_gain: 900,
          min_travel_alignment: 0.92,
          max_forward_deviation_degrees: 22,
          roll_sweep_degrees: 165,
          dodge_side_component: 1.45,
          confidence: 0.88,
          quality: {
            overall_score: 0.91,
            cancel_timing_score: 0.95,
            cancel_hold_score: 0.92,
            dodge_angle_score: 1,
            jump_crispness_score: 0.85,
            recovery_score: 0.88,
            boost_efficiency_score: 0.94,
            cancel_onset_ms: 42,
            dodge_angle_off_forward_degrees: 33,
            pre_turn_angle_degrees: 8,
            first_jump_to_dodge_seconds: 0.1,
            max_height_during_dodge: 82,
            end_uprightness: -0.5,
            end_heading_alignment_degrees: 10,
            boost_mode: "boosted",
            boost_active_duration_seconds: 0.4,
            reached_supersonic: true,
            nose_scrape_detected: false,
            primary_flaw: "clean",
          },
        },
      ],
    },
    frames: [
      createStatsFrame({
        frame_number: 26,
        time: 2.6,
        gameplay_phase: "active_play",
        players: [{ player_id: playerId, is_team_0: true }],
      }),
    ],
  });

  applyMechanicEventDerivedStats(timeline);

  const stats = timeline.frames[0]?.players[0]?.speed_flip;
  assert.equal(stats?.count, 1);
  assert.equal(stats?.clean_count, 1);
  assert.equal(stats?.elite_quality_count, 1);
  assert.equal(stats?.solid_quality_count, 0);
  assert.equal(stats?.rough_quality_count, 0);
  assert.equal(stats?.boosted_count, 1);
  assert.equal(stats?.boostless_count, 0);
  assert.equal(stats?.kickoff_count, 1);
  assert.equal(stats?.supersonic_count, 1);
  assert.equal(stats?.quality_sample_count, 1);
  assert.equal(stats?.last_quality, 0.91);
  assert.equal(stats?.last_cancel_onset_ms, 42);
  assert.equal(stats?.best_cancel_onset_ms, 42);
  assert.equal(stats?.last_dodge_angle_degrees, 33);
  assert.equal(stats?.last_primary_flaw, "clean");
});

test("mechanic event derivation advances half-flip stats during kickoff_waiting_for_touch", () => {
  const timeline = createStatsTimeline({
    events: {
      half_flip: [
        {
          time: 1.5,
          frame: 15,
          player: playerId,
          is_team_0: true,
          start_position: [0, 0, 70],
          end_position: [400, 400, 90],
          start_speed: 800,
          end_speed: 1300,
          start_backward_alignment: 0.99,
          best_reorientation_alignment: 0.99,
          best_forward_reversal: 0.99,
          max_forward_vertical: 0.99,
          confidence: 1.0,
        },
      ],
    },
    frames: [
      createStatsFrame({
        frame_number: 10,
        time: 1.0,
        gameplay_phase: "kickoff_countdown",
        is_live_play: false,
        players: [{ player_id: playerId, is_team_0: true }],
      }),
      createStatsFrame({
        frame_number: 15,
        time: 1.5,
        gameplay_phase: "kickoff_waiting_for_touch",
        is_live_play: false,
        players: [{ player_id: playerId, is_team_0: true }],
      }),
      createStatsFrame({
        frame_number: 25,
        time: 2.5,
        gameplay_phase: "active_play",
        is_live_play: true,
        players: [{ player_id: playerId, is_team_0: true }],
      }),
    ],
  });

  applyMechanicEventDerivedStats(timeline);

  assert.equal(timeline.frames[0]?.players[0]?.half_flip.count, 0);
  assert.equal(timeline.frames[1]?.players[0]?.half_flip.count, 1);
  assert.equal(timeline.frames[1]?.players[0]?.half_flip.is_last_half_flip, true);
  assert.equal(timeline.frames[1]?.players[0]?.half_flip.frames_since_last_half_flip, 0);
  assert.equal(timeline.frames[2]?.players[0]?.half_flip.count, 1);
  assert.equal(timeline.frames[2]?.players[0]?.half_flip.is_last_half_flip, true);
  assert.equal(timeline.frames[2]?.players[0]?.half_flip.frames_since_last_half_flip, 10);
});
