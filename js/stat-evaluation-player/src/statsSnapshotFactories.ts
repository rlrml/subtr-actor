import { createEmptyEventCountStats } from "./eventCountDerivation.ts";
import type { PlayerStatsSnapshot, TeamStatsSnapshot } from "./statsTimeline.ts";

export type DeepPartial<T> = {
  [K in keyof T]?: T[K] extends Array<infer U>
    ? Array<DeepPartial<U>>
    : T[K] extends object
      ? DeepPartial<T[K]>
      : T[K];
};

function hasOwnProperties(value: object): boolean {
  for (const key in value) {
    if (Object.prototype.hasOwnProperty.call(value, key)) {
      return true;
    }
  }
  return false;
}

export function merge<T>(base: T, overrides: DeepPartial<T> | undefined): T {
  if (!overrides || !hasOwnProperties(overrides)) {
    return base;
  }

  const result: Record<string, unknown> = { ...(base as Record<string, unknown>) };
  for (const [key, value] of Object.entries(overrides)) {
    if (key === "player_id") {
      result[key] = value;
      continue;
    }

    if (Array.isArray(value)) {
      result[key] = value;
      continue;
    }

    const baseValue = result[key];
    if (
      value &&
      typeof value === "object" &&
      baseValue &&
      typeof baseValue === "object" &&
      !Array.isArray(baseValue)
    ) {
      result[key] = merge(baseValue as Record<string, unknown>, value as Record<string, unknown>);
      continue;
    }

    result[key] = value;
  }

  return result as T;
}

function createDefaultBoostStats(): TeamStatsSnapshot["boost"] {
  return {
    tracked_time: 0,
    boost_integral: 0,
    time_zero_boost: 0,
    time_hundred_boost: 0,
    time_boost_0_25: 0,
    time_boost_25_50: 0,
    time_boost_50_75: 0,
    time_boost_75_100: 0,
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
  };
}

function createDefaultMovementStats(): TeamStatsSnapshot["movement"] {
  return {
    tracked_time: 0,
    total_distance: 0,
    speed_integral: 0,
    time_slow_speed: 0,
    time_boost_speed: 0,
    time_supersonic_speed: 0,
    time_on_ground: 0,
    time_low_air: 0,
    time_high_air: 0,
    labeled_tracked_time: { entries: [] },
  };
}

export function createEmptyTeamStatsSnapshot(): TeamStatsSnapshot {
  return {
    event_counts: createEmptyEventCountStats(),
    fifty_fifty: {
      count: 0,
      wins: 0,
      losses: 0,
      neutral_outcomes: 0,
      kickoff_count: 0,
      kickoff_wins: 0,
      kickoff_losses: 0,
      kickoff_neutral_outcomes: 0,
      possession_after_count: 0,
      opponent_possession_after_count: 0,
      neutral_possession_after_count: 0,
      kickoff_possession_after_count: 0,
      kickoff_opponent_possession_after_count: 0,
      kickoff_neutral_possession_after_count: 0,
    },
    possession: {
      tracked_time: 0,
      possession_time: 0,
      opponent_possession_time: 0,
      neutral_time: 0,
      labeled_time: { entries: [] },
    },
    ball_half: {
      tracked_time: 0,
      defensive_half_time: 0,
      offensive_half_time: 0,
      neutral_time: 0,
      labeled_time: { entries: [] },
    },
    ball_third: {
      tracked_time: 0,
      defensive_third_time: 0,
      neutral_third_time: 0,
      offensive_third_time: 0,
      labeled_time: { entries: [] },
    },
    territorial_pressure: {
      tracked_time: 0,
      session_count: 0,
      opponent_session_count: 0,
      session_time: 0,
      opponent_session_time: 0,
      offensive_half_time: 0,
      offensive_third_time: 0,
      longest_session_time: 0,
      opponent_longest_session_time: 0,
      average_session_time: 0,
    },
    rotation: {
      first_man_changes_for_team: 0,
      rotation_count: 0,
    },
    rush: {
      count: 0,
      two_v_one_count: 0,
      two_v_two_count: 0,
      two_v_three_count: 0,
      three_v_one_count: 0,
      three_v_two_count: 0,
      three_v_three_count: 0,
    },
    core: {
      score: 0,
      goals: 0,
      assists: 0,
      saves: 0,
      shots: 0,
      kickoff_goal_count: 0,
      short_goal_count: 0,
      medium_goal_count: 0,
      long_goal_count: 0,
      counter_attack_goal_count: 0,
      sustained_pressure_goal_count: 0,
      other_buildup_goal_count: 0,
      goal_ball_air_time_sample_count: 0,
      cumulative_goal_ball_air_time: 0,
      last_goal_ball_air_time: null,
    },
    backboard: { count: 0 },
    double_tap: { count: 0 },
    one_timer: {
      count: 0,
      total_ball_speed: 0,
      fastest_ball_speed: 0,
    },
    half_volley: {
      count: 0,
      total_ball_speed: 0,
      fastest_ball_speed: 0,
    },
    pinch: {
      count: 0,
      floor_count: 0,
      wall_count: 0,
      ceiling_count: 0,
      teammate_count: 0,
      total_ball_speed: 0,
      fastest_ball_speed: 0,
    },
    pass: {
      completed_pass_count: 0,
      total_pass_distance: 0,
      total_pass_advance: 0,
      longest_pass_distance: 0,
    },
    kickoff: {
      count: 0,
      wins: 0,
      losses: 0,
      neutral_outcomes: 0,
      kickoff_possessions: 0,
      opponent_kickoff_possessions: 0,
      kickoff_possession_advantages: 0,
      opponent_kickoff_possession_advantages: 0,
      contested_kickoff_possessions: 0,
      kickoff_goal_count: 0,
      kickoff_goals_for: 0,
      kickoff_goals_against: 0,
      win_strength_sample_count: 0,
      cumulative_win_strength: 0,
      boost_after_sample_count: 0,
      cumulative_boost_after: 0,
      fake_count: 0,
      missed_count: 0,
    },
    ball_carry: {
      carry_count: 0,
      total_carry_time: 0,
      total_straight_line_distance: 0,
      total_path_distance: 0,
      longest_carry_time: 0,
      furthest_carry_distance: 0,
      fastest_carry_speed: 0,
      carry_speed_sum: 0,
      average_horizontal_gap_sum: 0,
      average_vertical_gap_sum: 0,
    },
    controlled_play: {
      count: 0,
      total_time: 0,
      longest_time: 0,
      touch_count: 0,
      total_advance_distance: 0,
    },
    air_dribble: {
      count: 0,
      ground_to_air_count: 0,
      wall_to_air_count: 0,
      total_touch_count: 0,
      max_touch_count: 0,
      total_time: 0,
      total_straight_line_distance: 0,
      total_path_distance: 0,
      longest_time: 0,
      furthest_distance: 0,
      fastest_speed: 0,
      speed_sum: 0,
      average_horizontal_gap_sum: 0,
      average_vertical_gap_sum: 0,
    },
    boost: createDefaultBoostStats(),
    movement: createDefaultMovementStats(),
    positioning: {
      tracked_time: 0,
      time_closest_to_ball_team: 0,
      time_closest_to_ball_absolute: 0,
    },
    powerslide: {
      total_duration: 0,
      press_count: 0,
    },
    demo: {
      demos_inflicted: 0,
    },
    bump: {
      bumps_inflicted: 0,
      team_bumps_inflicted: 0,
    },
    expected_goals: {
      current_threat: null,
      evaluated_touch_count: 0,
      unavailable_touch_count: 0,
      threat_integral: 0,
      xg: 0,
      episode_count: 0,
      goal_episode_count: 0,
    },
  };
}

// The shallow empty snapshots share their nested module objects across every
// frame, so freeze them: a derivation that writes into a module in place
// instead of replacing it throws rather than corrupting all frames.
function deepFreeze<T>(value: T): T {
  if (value && typeof value === "object" && !Object.isFrozen(value)) {
    Object.freeze(value);
    for (const child of Object.values(value)) {
      deepFreeze(child);
    }
  }
  return value;
}

let shallowEmptyTeamTemplate: TeamStatsSnapshot | null = null;

export function createShallowEmptyTeamStatsSnapshot(): TeamStatsSnapshot {
  if (!shallowEmptyTeamTemplate) {
    shallowEmptyTeamTemplate = deepFreeze(createEmptyTeamStatsSnapshot());
  }
  return { ...shallowEmptyTeamTemplate };
}

export function createTeamStatsSnapshot(
  overrides?: DeepPartial<TeamStatsSnapshot>,
): TeamStatsSnapshot {
  const base = createEmptyTeamStatsSnapshot();
  return overrides ? merge<TeamStatsSnapshot>(base, overrides) : base;
}

export function createEmptyPlayerStatsSnapshot(
  playerId: PlayerStatsSnapshot["player_id"] = { Steam: "test-player" },
  name = "Test Player",
  isTeam0 = true,
): PlayerStatsSnapshot {
  return {
    event_counts: createEmptyEventCountStats(),
    player_id: playerId,
    name,
    is_team_0: isTeam0,
    core: {
      score: 0,
      goals: 0,
      assists: 0,
      saves: 0,
      shots: 0,
      goals_conceded_while_last_defender: 0,
      goals_for_while_most_back: 0,
      goals_against_while_most_back: 0,
      caught_ahead_of_play_on_conceded_goals: 0,
      goal_against_boost_sample_count: 0,
      cumulative_boost_on_goals_against: 0,
      last_boost_on_goal_against: null,
      goal_against_boost_leadup_sample_count: 0,
      cumulative_average_boost_in_goal_against_leadup: 0,
      cumulative_min_boost_in_goal_against_leadup: 0,
      last_average_boost_in_goal_against_leadup: null,
      last_min_boost_in_goal_against_leadup: null,
      goal_against_position_sample_count: 0,
      cumulative_goal_against_position_x: 0,
      cumulative_goal_against_position_y: 0,
      cumulative_goal_against_position_z: 0,
      last_goal_against_position: null,
      scoring_goal_last_touch_position_sample_count: 0,
      cumulative_scoring_goal_last_touch_position_x: 0,
      cumulative_scoring_goal_last_touch_position_y: 0,
      cumulative_scoring_goal_last_touch_position_z: 0,
      last_scoring_goal_last_touch_position: null,
      kickoff_goal_count: 0,
      short_goal_count: 0,
      medium_goal_count: 0,
      long_goal_count: 0,
      counter_attack_goal_count: 0,
      sustained_pressure_goal_count: 0,
      other_buildup_goal_count: 0,
      goal_ball_air_time_sample_count: 0,
      cumulative_goal_ball_air_time: 0,
      last_goal_ball_air_time: null,
    },
    backboard: {
      count: 0,
      is_last_backboard: false,
      last_backboard_time: null,
      last_backboard_frame: null,
      time_since_last_backboard: null,
      frames_since_last_backboard: null,
    },
    ceiling_shot: {
      count: 0,
      high_confidence_count: 0,
      is_last_ceiling_shot: false,
      last_ceiling_shot_time: null,
      last_ceiling_shot_frame: null,
      time_since_last_ceiling_shot: null,
      frames_since_last_ceiling_shot: null,
      last_confidence: null,
      best_confidence: 0,
      cumulative_confidence: 0,
    },
    wall_aerial: {
      count: 0,
      high_confidence_count: 0,
      is_last_wall_aerial: false,
      last_wall_aerial_time: null,
      last_wall_aerial_frame: null,
      time_since_last_wall_aerial: null,
      frames_since_last_wall_aerial: null,
      last_confidence: null,
      best_confidence: 0,
      cumulative_confidence: 0,
      cumulative_setup_duration: 0,
      cumulative_takeoff_to_touch_time: 0,
      cumulative_touch_height: 0,
    },
    wall_aerial_shot: {
      count: 0,
      high_confidence_count: 0,
      is_last_wall_aerial_shot: false,
      last_wall_aerial_shot_time: null,
      last_wall_aerial_shot_frame: null,
      time_since_last_wall_aerial_shot: null,
      frames_since_last_wall_aerial_shot: null,
      last_confidence: null,
      best_confidence: 0,
      cumulative_confidence: 0,
      cumulative_takeoff_to_shot_time: 0,
      cumulative_shot_height: 0,
    },
    double_tap: {
      count: 0,
      is_last_double_tap: false,
      last_double_tap_time: null,
      last_double_tap_frame: null,
      time_since_last_double_tap: null,
      frames_since_last_double_tap: null,
    },
    one_timer: {
      count: 0,
      total_ball_speed: 0,
      fastest_ball_speed: 0,
      total_pass_distance: 0,
      is_last_one_timer: false,
      last_one_timer_time: null,
      last_one_timer_frame: null,
      time_since_last_one_timer: null,
      frames_since_last_one_timer: null,
    },
    pass: {
      completed_pass_count: 0,
      received_pass_count: 0,
      total_pass_distance: 0,
      total_pass_advance: 0,
      longest_pass_distance: 0,
      is_last_completed_pass: false,
      last_completed_pass_time: null,
      last_completed_pass_frame: null,
      time_since_last_completed_pass: null,
      frames_since_last_completed_pass: null,
    },
    fifty_fifty: {
      count: 0,
      wins: 0,
      losses: 0,
      neutral_outcomes: 0,
      kickoff_count: 0,
      kickoff_wins: 0,
      kickoff_losses: 0,
      kickoff_neutral_outcomes: 0,
      possession_after_count: 0,
      kickoff_possession_after_count: 0,
    },
    kickoff: {
      count: 0,
      touches: 0,
      fakes: 0,
      misses: 0,
      support_go_for_boosts: 0,
      support_cheats: 0,
      support_other: 0,
      support_distance_sample_count: 0,
      cumulative_support_distance_from_center: 0,
      kickoff_goal_count: 0,
      boost_after_sample_count: 0,
      cumulative_boost_after: 0,
    },
    speed_flip: {
      count: 0,
      high_confidence_count: 0,
      is_last_speed_flip: false,
      last_speed_flip_time: null,
      last_speed_flip_frame: null,
      time_since_last_speed_flip: null,
      frames_since_last_speed_flip: null,
      last_quality: null,
      best_quality: 0,
      cumulative_quality: 0,
      clean_count: 0,
      elite_quality_count: 0,
      solid_quality_count: 0,
      rough_quality_count: 0,
      boosted_count: 0,
      boostless_count: 0,
      kickoff_count: 0,
      supersonic_count: 0,
      nose_scrape_count: 0,
      last_cancel_onset_ms: null,
      best_cancel_onset_ms: null,
      cumulative_cancel_onset_ms: 0,
      cancel_onset_sample_count: 0,
      last_dodge_angle_degrees: null,
      cumulative_dodge_angle_degrees: 0,
      dodge_angle_sample_count: 0,
      quality_sample_count: 0,
      cumulative_cancel_timing_score: 0,
      cumulative_cancel_hold_score: 0,
      cumulative_dodge_angle_score: 0,
      cumulative_jump_crispness_score: 0,
      cumulative_recovery_score: 0,
      cumulative_boost_efficiency_score: 0,
      boost_efficiency_sample_count: 0,
      cumulative_pre_turn_angle_degrees: 0,
      cumulative_max_height: 0,
      cumulative_first_jump_delay_seconds: 0,
      first_jump_delay_sample_count: 0,
      last_primary_flaw: null,
    },
    half_flip: {
      count: 0,
      high_confidence_count: 0,
      is_last_half_flip: false,
      last_half_flip_time: null,
      last_half_flip_frame: null,
      time_since_last_half_flip: null,
      frames_since_last_half_flip: null,
      last_quality: null,
      best_quality: 0,
      cumulative_quality: 0,
    },
    half_volley: {
      count: 0,
      total_ball_speed: 0,
      fastest_ball_speed: 0,
      is_last_half_volley: false,
      last_half_volley_time: null,
      last_half_volley_frame: null,
      time_since_last_half_volley: null,
      frames_since_last_half_volley: null,
    },
    pinch: {
      count: 0,
      floor_count: 0,
      wall_count: 0,
      ceiling_count: 0,
      teammate_count: 0,
      total_ball_speed: 0,
      fastest_ball_speed: 0,
      is_last_pinch: false,
      last_pinch_time: null,
      last_pinch_frame: null,
      time_since_last_pinch: null,
      frames_since_last_pinch: null,
    },
    wavedash: {
      count: 0,
      high_confidence_count: 0,
      is_last_wavedash: false,
      last_wavedash_time: null,
      last_wavedash_frame: null,
      time_since_last_wavedash: null,
      frames_since_last_wavedash: null,
      last_quality: null,
      best_quality: 0,
      cumulative_quality: 0,
    },
    touch: {
      touch_count: 0,
      control_touch_count: 0,
      medium_hit_count: 0,
      hard_hit_count: 0,
      aerial_touch_count: 0,
      high_aerial_touch_count: 0,
      wall_touch_count: 0,
      first_touch_count: 0,
      is_last_touch: false,
      last_touch_time: null,
      last_touch_frame: null,
      time_since_last_touch: null,
      frames_since_last_touch: null,
      last_ball_speed_change: null,
      max_ball_speed_change: 0,
      cumulative_ball_speed_change: 0,
      total_ball_travel_distance: 0,
      total_ball_advance_distance: 0,
      total_ball_retreat_distance: 0,
      labeled_touch_counts: { entries: [] },
    },
    whiff: {
      whiff_count: 0,
      beaten_to_ball_count: 0,
      disrupted_attempt_count: 0,
      aerial_disrupted_attempt_count: 0,
      grounded_whiff_count: 0,
      aerial_whiff_count: 0,
      dodge_whiff_count: 0,
      is_last_whiff: false,
      last_whiff_time: null,
      last_whiff_frame: null,
      time_since_last_whiff: null,
      frames_since_last_whiff: null,
      last_closest_approach_distance: null,
      best_closest_approach_distance: null,
      cumulative_closest_approach_distance: 0,
    },
    flick: {
      count: 0,
      high_confidence_count: 0,
      is_last_flick: false,
      last_flick_time: null,
      last_flick_frame: null,
      time_since_last_flick: null,
      frames_since_last_flick: null,
      last_confidence: null,
      best_confidence: 0,
      cumulative_confidence: 0,
      cumulative_setup_duration: 0,
      cumulative_ball_speed_change: 0,
    },
    dodge_reset: {
      count: 0,
      on_ball_count: 0,
      flip_reset_used_count: 0,
      flip_reset_unused_count: 0,
      flip_reset_total_time_to_use: 0,
      flip_reset_min_time_to_use: null,
    },
    flip_reset: {
      count: 0,
      total_time_to_use: 0,
      min_time_to_use: null,
    },
    ball_carry: {
      carry_count: 0,
      total_carry_time: 0,
      total_straight_line_distance: 0,
      total_path_distance: 0,
      longest_carry_time: 0,
      furthest_carry_distance: 0,
      fastest_carry_speed: 0,
      carry_speed_sum: 0,
      average_horizontal_gap_sum: 0,
      average_vertical_gap_sum: 0,
    },
    controlled_play: {
      count: 0,
      total_time: 0,
      longest_time: 0,
      touch_count: 0,
      total_advance_distance: 0,
    },
    air_dribble: {
      count: 0,
      ground_to_air_count: 0,
      wall_to_air_count: 0,
      total_touch_count: 0,
      max_touch_count: 0,
      total_time: 0,
      total_straight_line_distance: 0,
      total_path_distance: 0,
      longest_time: 0,
      furthest_distance: 0,
      fastest_speed: 0,
      speed_sum: 0,
      average_horizontal_gap_sum: 0,
      average_vertical_gap_sum: 0,
    },
    boost: createDefaultBoostStats(),
    movement: createDefaultMovementStats(),
    positioning: {
      active_game_time: 0,
      tracked_time: 0,
      sum_distance_to_teammates: 0,
      sum_distance_to_ball: 0,
      sum_distance_to_ball_has_possession: 0,
      time_has_possession: 0,
      sum_distance_to_ball_no_possession: 0,
      time_no_possession: 0,
      time_demolished: 0,
      time_no_teammates: 0,
      time_most_back: 0,
      time_most_forward: 0,
      time_mid_role: 0,
      time_other_role: 0,
      time_defensive_third: 0,
      time_neutral_third: 0,
      time_offensive_third: 0,
      time_defensive_half: 0,
      time_offensive_half: 0,
      time_closest_to_ball_team: 0,
      time_closest_to_ball_absolute: 0,
      time_farthest_from_ball: 0,
      time_shadow_defense: 0,
      time_behind_ball: 0,
      time_level_with_ball: 0,
      time_in_front_of_ball: 0,
    },
    rotation: {
      active_game_time: 0,
      time_first_man: 0,
      time_second_man: 0,
      time_third_man: 0,
      time_ambiguous_role: 0,
      longest_first_man_stint_time: 0,
      first_man_stint_count: 0,
      became_first_man_count: 0,
      lost_first_man_count: 0,
      current_role_state: "unknown",
    },
    powerslide: {
      total_duration: 0,
      press_count: 0,
    },
    demo: {
      demos_inflicted: 0,
      demos_taken: 0,
    },
    bump: {
      bumps_inflicted: 0,
      bumps_taken: 0,
      team_bumps_inflicted: 0,
      team_bumps_taken: 0,
      last_bump_time: null,
      last_bump_frame: null,
      last_bump_strength: null,
      max_bump_strength: 0,
      cumulative_bump_strength: 0,
    },
    expected_goals: {
      threat_added: 0,
      xg: 0,
      threat_integral: 0,
      credited_episode_count: 0,
      credited_goal_episode_count: 0,
    },
  };
}

let shallowEmptyPlayerTemplate: PlayerStatsSnapshot | null = null;

export function createShallowEmptyPlayerStatsSnapshot(
  playerId: PlayerStatsSnapshot["player_id"] = { Steam: "test-player" },
  name = "Test Player",
  isTeam0 = true,
): PlayerStatsSnapshot {
  if (!shallowEmptyPlayerTemplate) {
    shallowEmptyPlayerTemplate = deepFreeze(createEmptyPlayerStatsSnapshot());
  }
  return {
    ...shallowEmptyPlayerTemplate,
    player_id: playerId,
    name,
    is_team_0: isTeam0,
  };
}

export function createPlayerStatsSnapshot(
  overrides?: DeepPartial<PlayerStatsSnapshot>,
): PlayerStatsSnapshot {
  const base = createEmptyPlayerStatsSnapshot();
  return overrides ? merge<PlayerStatsSnapshot>(base, overrides) : base;
}
