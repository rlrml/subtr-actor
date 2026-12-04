#pragma once

#include <stddef.h>
#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

typedef struct SaEngine SaEngine;
typedef struct SaReplayAnnotations SaReplayAnnotations;
typedef struct SaReplayStats SaReplayStats;

typedef struct SaVec3 {
  float x;
  float y;
  float z;
} SaVec3;

typedef struct SaQuat {
  float x;
  float y;
  float z;
  float w;
} SaQuat;

typedef struct SaRigidBody {
  SaVec3 location;
  SaQuat rotation;
  SaVec3 linear_velocity;
  SaVec3 angular_velocity;
  uint8_t has_linear_velocity;
  uint8_t has_angular_velocity;
  uint8_t sleeping;
} SaRigidBody;

typedef struct SaPlayerFrame {
  uint32_t player_index;
  const char *player_name;
  uint8_t is_team_0;
  uint8_t has_rigid_body;
  SaRigidBody rigid_body;
  float boost_amount;
  float last_boost_amount;
  uint8_t boost_active;
  uint8_t jump_active;
  uint8_t double_jump_active;
  uint8_t dodge_active;
  uint8_t powerslide_active;
  int32_t car_body_id;
  uint8_t has_car_body_id;
  uint8_t has_match_stats;
  int32_t match_goals;
  int32_t match_assists;
  int32_t match_saves;
  int32_t match_shots;
  int32_t match_score;
} SaPlayerFrame;

typedef struct SaEventTiming {
  uint64_t frame_number;
  float time;
  int32_t seconds_remaining;
  uint8_t has_timing;
  uint8_t has_seconds_remaining;
} SaEventTiming;

typedef struct SaTouchEvent {
  SaEventTiming timing;
  uint32_t player_index;
  uint8_t has_player;
  uint8_t is_team_0;
  float closest_approach_distance;
  uint8_t has_closest_approach_distance;
} SaTouchEvent;

/* What a dodge refresh's contacting wheels rested on. */
#define SA_WHEEL_CONTACT_BALL 0
#define SA_WHEEL_CONTACT_CAR 1
#define SA_WHEEL_CONTACT_UNKNOWN 2

/* wheel_contact is SA_WHEEL_CONTACT_*, read only by the *_contact_frame entry
   points. It occupies former trailing padding; the older entry points ignore it. */
typedef struct SaDodgeRefreshedEvent {
  SaEventTiming timing;
  uint32_t player_index;
  uint8_t is_team_0;
  int32_t counter_value;
  uint8_t wheel_contact;
} SaDodgeRefreshedEvent;

/* One sampled car's most recent dodge torque, exactly as
   DodgeComponentWrapper::GetDodgeTorque() reports it. Passed beside the frame
   to the *_torque_contact_frame entry points; a car without an entry has no
   torque reading. */
typedef struct SaPlayerDodgeTorque {
  uint32_t player_index;
  SaVec3 torque;
} SaPlayerDodgeTorque;

typedef enum SaBoostPadEventKind {
  SaBoostPadEventKindPickedUp = 1,
  SaBoostPadEventKindAvailable = 2,
} SaBoostPadEventKind;

typedef struct SaBoostPadEvent {
  SaEventTiming timing;
  uint32_t pad_id;
  SaBoostPadEventKind kind;
  uint8_t sequence;
  uint32_t player_index;
  uint8_t has_player;
} SaBoostPadEvent;

typedef struct SaGoalEvent {
  SaEventTiming timing;
  uint8_t scoring_team_is_team_0;
  uint32_t player_index;
  uint8_t has_player;
  int32_t team_zero_score;
  uint8_t has_team_zero_score;
  int32_t team_one_score;
  uint8_t has_team_one_score;
} SaGoalEvent;

typedef enum SaPlayerStatEventKind {
  SaPlayerStatEventKindShot = 1,
  SaPlayerStatEventKindSave = 2,
  SaPlayerStatEventKindAssist = 3,
} SaPlayerStatEventKind;

typedef struct SaPlayerStatEvent {
  SaEventTiming timing;
  uint32_t player_index;
  uint8_t is_team_0;
  SaPlayerStatEventKind kind;
  uint8_t has_shot_ball;
  SaRigidBody shot_ball;
  uint8_t has_shot_player;
  SaRigidBody shot_player;
} SaPlayerStatEvent;

typedef struct SaDemolishEvent {
  SaEventTiming timing;
  uint32_t attacker_index;
  uint32_t victim_index;
  SaVec3 attacker_velocity;
  SaVec3 victim_velocity;
  SaVec3 victim_location;
  float active_duration_seconds;
} SaDemolishEvent;

typedef struct SaLiveFrame {
  uint64_t frame_number;
  float time;
  float dt;
  int32_t seconds_remaining;
  uint8_t has_seconds_remaining;
  int32_t game_state;
  uint8_t has_game_state;
  int32_t kickoff_countdown_time;
  uint8_t has_kickoff_countdown_time;
  uint8_t ball_has_been_hit;
  uint8_t has_ball_has_been_hit;
  uint8_t has_replicated_car_components;
  int32_t team_zero_score;
  uint8_t has_team_zero_score;
  int32_t team_one_score;
  uint8_t has_team_one_score;
  uint8_t possession_team_is_team_0;
  uint8_t has_possession_team;
  uint8_t scored_on_team_is_team_0;
  uint8_t has_scored_on_team;
  uint8_t live_play;
  uint8_t has_live_play;
  uint8_t has_ball;
  SaRigidBody ball;
  const SaPlayerFrame *players;
  size_t player_count;
  const SaTouchEvent *touches;
  size_t touch_count;
  const SaDodgeRefreshedEvent *dodge_refreshes;
  size_t dodge_refresh_count;
  const SaBoostPadEvent *boost_pad_events;
  size_t boost_pad_event_count;
  const SaGoalEvent *goals;
  size_t goal_count;
  const SaPlayerStatEvent *player_stat_events;
  size_t player_stat_event_count;
  const SaDemolishEvent *demolishes;
  size_t demolish_count;
} SaLiveFrame;

typedef struct SaReplayScore {
  int32_t team_zero_score;
  uint8_t has_team_zero_score;
  int32_t team_one_score;
  uint8_t has_team_one_score;
} SaReplayScore;

typedef enum SaMechanicKind {
  SaMechanicKindSpeedFlip = 1,
  SaMechanicKindHalfFlip = 2,
  SaMechanicKindWavedash = 3,
  SaMechanicKindBallCarry = 4,
  SaMechanicKindAirDribble = 5,
  SaMechanicKindCeilingShot = 6,
  SaMechanicKindWallAerial = 7,
  SaMechanicKindWallAerialShot = 8,
  SaMechanicKindCenter = 9,
  SaMechanicKindFlipReset = 10,
  SaMechanicKindDoubleTap = 11,
  SaMechanicKindFlick = 12,
  SaMechanicKindOneTimer = 14,
  SaMechanicKindPass = 15,
  SaMechanicKindHalfVolley = 16,
  SaMechanicKindWhiff = 17,
  SaMechanicKindBump = 18,
  SaMechanicKindBackboard = 19,
  SaMechanicKindBoostPickup = 20,
  SaMechanicKindDemo = 21,
  SaMechanicKindFiftyFifty = 22,
  SaMechanicKindAerialGoal = 23,
  SaMechanicKindHighAerialGoal = 24,
  SaMechanicKindLongDistanceGoal = 25,
  SaMechanicKindOwnHalfGoal = 26,
  SaMechanicKindEmptyNetGoal = 27,
  SaMechanicKindCounterAttackGoal = 28,
  SaMechanicKindFlickGoal = 29,
  SaMechanicKindDoubleTapGoal = 30,
  SaMechanicKindOneTimerGoal = 31,
  SaMechanicKindAirDribbleGoal = 32,
  SaMechanicKindFlipResetGoal = 33,
  SaMechanicKindHalfVolleyGoal = 34,
  SaMechanicKindGoal = 35,
  SaMechanicKindShot = 36,
  SaMechanicKindSave = 37,
  SaMechanicKindAssist = 38,
  SaMechanicKindDeath = 39,
  SaMechanicKindPassingGoal = 40,
  SaMechanicKindBumpGoal = 41,
  SaMechanicKindDemoGoal = 42,
  SaMechanicKindCeilingShotGoal = 43,
  SaMechanicKindSustainedPressureGoal = 44,
  SaMechanicKindKickoffGoal = 45,
  SaMechanicKindFlipIntoBallGoal = 46,
  SaMechanicKindFlipResetUsed = 47,
  SaMechanicKindPinch = 48,
  SaMechanicKindPinchGoal = 49,
} SaMechanicKind;

#define SA_NO_PLAYER_INDEX 0xFFFFFFFFu

#define SA_PROCESS_FRAME_ACCEPTED_UNPUBLISHED 1
#define SA_PROCESS_FRAME_ENGINE_UNUSABLE -3

/* Must equal subtr_actor_bakkesmod_abi_version() of the loaded library. */
#define SA_ABI_VERSION 5

/* subtr_actor_bakkesmod_set_frame_history_limit's initial value. */
#define SA_DEFAULT_FRAME_HISTORY_LIMIT 150000

typedef struct SaMechanicEvent {
  SaMechanicKind kind;
  uint32_t player_index;
  uint8_t is_team_0;
  uint64_t frame_number;
  float time;
  float confidence;
} SaMechanicEvent;

typedef struct SaReplayAnnotation {
  SaMechanicKind kind;
  uint32_t player_index;
  uint8_t is_team_0;
  uint64_t start_frame;
  uint64_t end_frame;
  float start_time;
  float end_time;
  float confidence;
} SaReplayAnnotation;

typedef struct SaReplayPlayerInfo {
  uint32_t player_index;
  uint8_t is_team_0;
  const char *name;
} SaReplayPlayerInfo;

typedef enum SaTeamEventKind {
  SaTeamEventKindRush = 1,
} SaTeamEventKind;

typedef struct SaTeamEvent {
  SaTeamEventKind kind;
  uint8_t is_team_0;
  uint64_t start_frame;
  uint64_t end_frame;
  float start_time;
  float end_time;
  uint32_t attackers;
  uint32_t defenders;
  float confidence;
} SaTeamEvent;

typedef enum SaGoalBuildupKind {
  SaGoalBuildupKindCounterAttack = 1,
  SaGoalBuildupKindSustainedPressure = 2,
  SaGoalBuildupKindOther = 3,
} SaGoalBuildupKind;

typedef struct SaGoalContextEvent {
  uint64_t frame_number;
  float time;
  uint8_t scoring_team_is_team_0;
  uint8_t has_scorer;
  uint32_t scorer_index;
  uint8_t has_scoring_team_most_back_player;
  uint32_t scoring_team_most_back_player_index;
  uint8_t has_defending_team_most_back_player;
  uint32_t defending_team_most_back_player_index;
  uint8_t has_ball_position;
  SaVec3 ball_position;
  uint8_t has_ball_air_time_before_goal;
  float ball_air_time_before_goal;
  SaGoalBuildupKind goal_buildup;
} SaGoalContextEvent;

typedef struct SaAirDribbleSnapshot {
  uint64_t start_frame;
  uint32_t player_index;
  uint32_t touch_count;
  float duration;
  float ball_advance;
  float ball_distance;
  uint8_t is_team_0;
  uint8_t qualified;
} SaAirDribbleSnapshot;

typedef struct SaBoostStats {
  float tracked_seconds;
  float average_boost;
  float collected;
  float stolen;
  float used;
  float wasted;
  float collected_per_minute;
  float empty_seconds;
  float full_seconds;
  uint32_t small_pads;
  uint32_t large_pads;
  uint32_t small_steals;
  uint32_t large_steals;
} SaBoostStats;

typedef struct SaPlayerActivityStats {
  uint32_t touches;
  uint32_t first_touches;
  uint32_t control_touches;
  uint32_t ground_touches;
  uint32_t aerial_touches;
  uint32_t high_aerial_touches;
  uint32_t wall_touches;
  uint32_t possessions;
  float possession_seconds;
  float positioning_seconds;
  float defensive_seconds;
  float neutral_seconds;
  float attacking_seconds;
  float behind_ball_seconds;
  float ahead_of_ball_seconds;
} SaPlayerActivityStats;

typedef struct SaTeamActivityStats {
  float possession_tracked_seconds;
  float possession_seconds[3]; /* Blue, neutral, orange. */
  float ball_tracked_seconds;
  float ball_third_seconds[3]; /* Blue third, neutral third, orange third. */
} SaTeamActivityStats;

typedef enum SaFlickKind {
  SaFlickKindOther = 0,
  SaFlickKindForward = 1,
  SaFlickKindReverse = 2,
  SaFlickKindSide = 3,
  SaFlickKindMusty = 4,
  SaFlickKindBreezi = 5,
} SaFlickKind;

typedef enum SaFlickDirection {
  SaFlickDirectionCenter = 0,
  SaFlickDirectionLeft = 1,
  SaFlickDirectionRight = 2,
} SaFlickDirection;

typedef struct SaFlickDetail {
  uint64_t frame_number;
  uint32_t player_index;
  SaFlickKind kind;
  SaFlickDirection direction;
  float ball_speed_change;
  float setup_duration;
  float confidence;
} SaFlickDetail;

typedef struct SaFlickStats {
  uint32_t count;
  uint32_t forward_count;
  uint32_t reverse_count;
  uint32_t side_count;
  uint32_t musty_count;
  uint32_t breezi_count;
  uint32_t other_count;
  uint32_t left_count;
  uint32_t right_count;
  uint32_t center_count;
  float average_ball_speed_change;
  float best_ball_speed_change;
  float average_setup_duration;
} SaFlickStats;

typedef struct SaPinchStats {
  uint32_t count;
  uint32_t floor_count;
  uint32_t wall_count;
  uint32_t ceiling_count;
  uint32_t teammate_count; /* Team pinches count for both teammates. */
  float average_ball_speed;
  float fastest_ball_speed;
} SaPinchStats;

SaEngine *subtr_actor_bakkesmod_engine_create(void);
SaReplayAnnotations *subtr_actor_bakkesmod_replay_annotations_create(
    const char *replay_path);
void subtr_actor_bakkesmod_replay_annotations_destroy(
    SaReplayAnnotations *annotations);
size_t subtr_actor_bakkesmod_replay_annotation_count(
    const SaReplayAnnotations *annotations);
size_t subtr_actor_bakkesmod_write_replay_annotations(
    const SaReplayAnnotations *annotations,
    SaReplayAnnotation *out_annotations,
    size_t max_annotations);
size_t subtr_actor_bakkesmod_replay_annotation_player_count(
    const SaReplayAnnotations *annotations);
size_t subtr_actor_bakkesmod_write_replay_annotation_players(
    const SaReplayAnnotations *annotations,
    SaReplayPlayerInfo *out_players,
    size_t max_players);
size_t subtr_actor_bakkesmod_write_replay_annotation_frame_players(
    const SaReplayAnnotations *annotations,
    float replay_time,
    SaPlayerFrame *out_players,
    size_t max_players);
size_t subtr_actor_bakkesmod_replay_annotation_frame_json_len(
    const SaReplayAnnotations *annotations,
    float replay_time);
size_t subtr_actor_bakkesmod_write_replay_annotation_frame_json(
    const SaReplayAnnotations *annotations,
    float replay_time,
    uint8_t *out_bytes,
    size_t max_bytes);
int32_t subtr_actor_bakkesmod_replay_annotation_score_at_time(
    const SaReplayAnnotations *annotations,
    float replay_time,
    SaReplayScore *out_score);
size_t subtr_actor_bakkesmod_poll_replay_annotations(
    SaReplayAnnotations *annotations,
    float replay_time,
    SaMechanicEvent *out_events,
    size_t max_events);
void subtr_actor_bakkesmod_engine_destroy(SaEngine *engine);
uint32_t subtr_actor_bakkesmod_abi_version(void);
void subtr_actor_bakkesmod_engine_reset(SaEngine *engine);
void subtr_actor_bakkesmod_set_frame_history_limit(SaEngine *engine, size_t max_frames);
size_t subtr_actor_bakkesmod_engine_last_error(
    const SaEngine *engine,
    char *out_text,
    size_t max_bytes);
int32_t subtr_actor_bakkesmod_finish(SaEngine *engine);
int32_t subtr_actor_bakkesmod_process_frame(SaEngine *engine, const SaLiveFrame *frame);
/* The sampler reports every observed wheels-on-ball dodge refresh in dodge_refreshes. */
int32_t subtr_actor_bakkesmod_process_wheel_contact_frame(
    SaEngine *engine, const SaLiveFrame *frame);
/* Pass SA_NO_PLAYER_INDEX while spectating or waiting for a local car. */
int32_t subtr_actor_bakkesmod_process_client_frame(
    SaEngine *engine, const SaLiveFrame *frame, uint32_t local_player_index);
/* As process_wheel_contact_frame, but each refresh's wheel_contact says what
   its wheels rested on. A refresh from another car's roof is never a flip reset. */
int32_t subtr_actor_bakkesmod_process_contact_frame(
    SaEngine *engine, const SaLiveFrame *frame);
/* As process_client_frame, with wheel_contact read as in process_contact_frame. */
int32_t subtr_actor_bakkesmod_process_client_contact_frame(
    SaEngine *engine, const SaLiveFrame *frame, uint32_t local_player_index);
/* As process_contact_frame, with the dodge torque of each car listed in
   dodge_torques. Returns -1 for an unknown or repeated player_index or a
   non-finite torque. */
int32_t subtr_actor_bakkesmod_process_torque_contact_frame(
    SaEngine *engine,
    const SaLiveFrame *frame,
    const SaPlayerDodgeTorque *dodge_torques,
    size_t dodge_torque_count);
/* As process_client_contact_frame with dodge torques as in
   process_torque_contact_frame. Set has_replicated_car_components when the
   sampler reads remote activity and torque. */
int32_t subtr_actor_bakkesmod_process_client_torque_contact_frame(
    SaEngine *engine,
    const SaLiveFrame *frame,
    uint32_t local_player_index,
    const SaPlayerDodgeTorque *dodge_torques,
    size_t dodge_torque_count);
SaRigidBody subtr_actor_bakkesmod_rigid_body_from_unreal(
    SaVec3 location,
    int32_t pitch,
    int32_t yaw,
    int32_t roll,
    SaVec3 linear_velocity,
    SaVec3 angular_velocity);
size_t subtr_actor_bakkesmod_pending_event_count(const SaEngine *engine);
size_t subtr_actor_bakkesmod_pending_team_event_count(const SaEngine *engine);
size_t subtr_actor_bakkesmod_pending_goal_context_event_count(const SaEngine *engine);
size_t subtr_actor_bakkesmod_decoded_stats_player_config_json_len(
    const char *encoded_config);
size_t subtr_actor_bakkesmod_write_decoded_stats_player_config_json(
    const char *encoded_config,
    uint8_t *out_bytes,
    size_t max_bytes);
size_t subtr_actor_bakkesmod_encoded_stats_player_config_len(
    const char *json_config);
size_t subtr_actor_bakkesmod_write_encoded_stats_player_config(
    const char *json_config,
    uint8_t *out_bytes,
    size_t max_bytes);
size_t subtr_actor_bakkesmod_events_json_len(const SaEngine *engine);
size_t subtr_actor_bakkesmod_write_events_json(
    const SaEngine *engine,
    uint8_t *out_bytes,
    size_t max_bytes);
size_t subtr_actor_bakkesmod_frame_json_len(const SaEngine *engine);
size_t subtr_actor_bakkesmod_write_frame_json(
    const SaEngine *engine,
    uint8_t *out_bytes,
    size_t max_bytes);
size_t subtr_actor_bakkesmod_timeline_json_len(const SaEngine *engine);
size_t subtr_actor_bakkesmod_write_timeline_json(
    const SaEngine *engine,
    uint8_t *out_bytes,
    size_t max_bytes);
size_t subtr_actor_bakkesmod_stats_json_len(const SaEngine *engine);
size_t subtr_actor_bakkesmod_write_stats_json(
    const SaEngine *engine,
    uint8_t *out_bytes,
    size_t max_bytes);
size_t subtr_actor_bakkesmod_stats_module_json_len(
    const SaEngine *engine,
    const char *module_name);
size_t subtr_actor_bakkesmod_write_stats_module_json(
    const SaEngine *engine,
    const char *module_name,
    uint8_t *out_bytes,
    size_t max_bytes);
size_t subtr_actor_bakkesmod_stats_module_frame_json_len(
    const SaEngine *engine,
    const char *module_name);
size_t subtr_actor_bakkesmod_write_stats_module_frame_json(
    const SaEngine *engine,
    const char *module_name,
    uint8_t *out_bytes,
    size_t max_bytes);
size_t subtr_actor_bakkesmod_stats_module_config_json_len(
    const SaEngine *engine,
    const char *module_name);
size_t subtr_actor_bakkesmod_write_stats_module_config_json(
    const SaEngine *engine,
    const char *module_name,
    uint8_t *out_bytes,
    size_t max_bytes);
size_t subtr_actor_bakkesmod_graph_output_json_len(
    const SaEngine *engine,
    const char *output_name);
size_t subtr_actor_bakkesmod_write_graph_output_json(
    const SaEngine *engine,
    const char *output_name,
    uint8_t *out_bytes,
    size_t max_bytes);
size_t subtr_actor_bakkesmod_analysis_node_json_len(
    const SaEngine *engine,
    const char *node_name);
size_t subtr_actor_bakkesmod_write_analysis_node_json(
    const SaEngine *engine,
    const char *node_name,
    uint8_t *out_bytes,
    size_t max_bytes);
size_t subtr_actor_bakkesmod_analysis_node_names_json_len(
    const SaEngine *engine);
size_t subtr_actor_bakkesmod_write_analysis_node_names_json(
    const SaEngine *engine,
    uint8_t *out_bytes,
    size_t max_bytes);
size_t subtr_actor_bakkesmod_graph_info_json_len(const SaEngine *engine);
size_t subtr_actor_bakkesmod_write_graph_info_json(
    const SaEngine *engine,
    uint8_t *out_bytes,
    size_t max_bytes);
size_t subtr_actor_bakkesmod_drain_events(
    SaEngine *engine,
    SaMechanicEvent *out_events,
    size_t max_events);
size_t subtr_actor_bakkesmod_drain_annotations(
    SaEngine *engine,
    SaReplayAnnotation *out_annotations,
    size_t max_annotations);
size_t subtr_actor_bakkesmod_drain_team_events(
    SaEngine *engine,
    SaTeamEvent *out_events,
    size_t max_events);
size_t subtr_actor_bakkesmod_drain_goal_context_events(
    SaEngine *engine,
    SaGoalContextEvent *out_events,
    size_t max_events);
uint8_t subtr_actor_bakkesmod_read_active_air_dribble(
    const SaEngine *engine,
    SaAirDribbleSnapshot *out_snapshot);
uint8_t subtr_actor_bakkesmod_read_completed_air_dribble(
    const SaEngine *engine,
    uint64_t start_frame,
    SaAirDribbleSnapshot *out_snapshot);
uint8_t subtr_actor_bakkesmod_read_boost_stats(
    const SaEngine *engine, uint32_t player_index, SaBoostStats *out_stats);
uint8_t subtr_actor_bakkesmod_read_player_activity_stats(
    const SaEngine *engine, uint32_t player_index, SaPlayerActivityStats *out_stats);
uint8_t subtr_actor_bakkesmod_read_team_activity_stats(
    const SaEngine *engine, SaTeamActivityStats *out_stats);
/* Replay-time stats with the same meaning as the live engine readers above. */
SaReplayStats *subtr_actor_bakkesmod_replay_stats_create(const char *replay_path);
void subtr_actor_bakkesmod_replay_stats_destroy(SaReplayStats *stats);
uint8_t subtr_actor_bakkesmod_read_replay_player_activity_stats(
    const SaReplayStats *stats,
    float replay_time,
    uint32_t player_index,
    SaPlayerActivityStats *out_stats);
uint8_t subtr_actor_bakkesmod_read_replay_team_activity_stats(
    const SaReplayStats *stats, float replay_time, SaTeamActivityStats *out_stats);
uint8_t subtr_actor_bakkesmod_read_replay_boost_stats(
    const SaReplayStats *stats, float replay_time, uint32_t player_index, SaBoostStats *out_stats);
uint8_t subtr_actor_bakkesmod_read_flick_detail(
    const SaEngine *engine,
    uint64_t frame_number,
    uint32_t player_index,
    SaFlickDetail *out_detail);
uint8_t subtr_actor_bakkesmod_read_replay_flick_detail(
    const SaReplayAnnotations *annotations,
    uint64_t frame_number,
    uint32_t player_index,
    SaFlickDetail *out_detail);
uint8_t subtr_actor_bakkesmod_read_flick_stats(
    const SaEngine *engine, uint32_t player_index, SaFlickStats *out_stats);
uint8_t subtr_actor_bakkesmod_read_replay_flick_stats(
    const SaReplayStats *stats, float replay_time, uint32_t player_index, SaFlickStats *out_stats);
uint8_t subtr_actor_bakkesmod_read_pinch_stats(
    const SaEngine *engine, uint32_t player_index, SaPinchStats *out_stats);
uint8_t subtr_actor_bakkesmod_read_replay_pinch_stats(
    const SaReplayStats *stats, float replay_time, uint32_t player_index, SaPinchStats *out_stats);

#ifdef __cplusplus
}
#endif
