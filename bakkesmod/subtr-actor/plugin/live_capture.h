#pragma once

#include "subtr_actor_bakkesmod.h"
#include <array>
#include <bit>
#include <cstdint>
#include <cstring>
#include <istream>
#include <ostream>
#include <span>
#include <stdexcept>
#include <string_view>
#include <type_traits>

// All versions store little-endian scalar fields, without ABI padding or pointers.
namespace live_capture {
constexpr char legacyMagic[] = "SAFRAME1";
constexpr char wheelMagic[] = "SAFRAME2";
constexpr char modeMagic[] = "SAFRAME3";
constexpr char refreshContactMagic[] = "SAFRAME4";
constexpr char torqueMagic[] = "SAFRAME5";
constexpr char magic[] = "SAFRAME6";
static_assert(std::endian::native == std::endian::little);

enum class Mode : uint8_t { Host, Client, SimulatedClient };

struct Format {
  Mode mode;
  bool wheelContacts;
  bool legacyHostBoost = false;
  // SAFRAME4 dodge refreshes carry what their wheels rested on.
  bool refreshContacts = false;
  // SAFRAME5 frames end with the sampled cars' dodge torques.
  bool dodgeTorques = false;
  bool replicatedCarComponents = false;
  bool client() const { return mode != Mode::Host; }
};

inline Format readFormat(std::istream &in) {
  std::array<char, sizeof(magic) - 1> header{};
  in.read(header.data(), header.size());
  const std::string_view version(header.data(), header.size());
  if (version == legacyMagic || version == wheelMagic) {
    return {Mode::Host, version == wheelMagic, true};
  }
  if (version != modeMagic && version != refreshContactMagic && version != torqueMagic && version != magic) {
    throw std::runtime_error("unknown capture version");
  }
  const int mode = in.get();
  if (mode < 0 || mode > static_cast<int>(Mode::SimulatedClient)) {
    throw std::runtime_error("unknown capture mode");
  }
  return {static_cast<Mode>(mode), true, false, version != modeMagic,
          version == torqueMagic || version == magic, version == magic};
}

template <class Archive> void fields(Archive &archive, SaVec3 &v) { archive(v.x, v.y, v.z); }

template <class Archive> void fields(Archive &archive, SaQuat &v) { archive(v.x, v.y, v.z, v.w); }

template <class Archive> void fields(Archive &archive, SaRigidBody &v) {
  archive(v.location, v.rotation, v.linear_velocity, v.angular_velocity, v.has_linear_velocity,
          v.has_angular_velocity, v.sleeping);
}

template <class Archive> void fields(Archive &archive, SaPlayerFrame &v) {
  archive(v.player_index, v.is_team_0, v.has_rigid_body, v.rigid_body, v.boost_amount,
          v.last_boost_amount, v.boost_active, v.jump_active, v.double_jump_active, v.dodge_active,
          v.powerslide_active, v.car_body_id, v.has_car_body_id, v.has_match_stats, v.match_goals,
          v.match_assists, v.match_saves, v.match_shots, v.match_score);
}

template <class Archive> void fields(Archive &archive, SaEventTiming &v) {
  archive(v.frame_number, v.time, v.seconds_remaining, v.has_timing, v.has_seconds_remaining);
}

template <class Archive> void fields(Archive &archive, SaTouchEvent &v) {
  archive(v.timing, v.player_index, v.has_player, v.is_team_0, v.closest_approach_distance,
          v.has_closest_approach_distance);
}

// Archives set refreshContacts for SAFRAME4, which adds wheel_contact.
template <class Archive> void fields(Archive &archive, SaDodgeRefreshedEvent &v) {
  archive(v.timing, v.player_index, v.is_team_0, v.counter_value);
  if (archive.refreshContacts) {
    archive(v.wheel_contact);
  }
}

template <class Archive> void fields(Archive &archive, SaPlayerDodgeTorque &v) {
  archive(v.player_index, v.torque);
}

template <class Archive> void fields(Archive &archive, SaBoostPadEvent &v) {
  archive(v.timing, v.pad_id, v.kind, v.sequence, v.player_index, v.has_player);
}

template <class Archive> void fields(Archive &archive, SaGoalEvent &v) {
  archive(v.timing, v.scoring_team_is_team_0, v.player_index, v.has_player, v.team_zero_score,
          v.has_team_zero_score, v.team_one_score, v.has_team_one_score);
}

template <class Archive> void fields(Archive &archive, SaPlayerStatEvent &v) {
  archive(v.timing, v.player_index, v.is_team_0, v.kind, v.has_shot_ball, v.shot_ball,
          v.has_shot_player, v.shot_player);
}

template <class Archive> void fields(Archive &archive, SaDemolishEvent &v) {
  archive(v.timing, v.attacker_index, v.victim_index, v.attacker_velocity, v.victim_velocity,
          v.victim_location, v.active_duration_seconds);
}

template <class Archive> void fields(Archive &archive, SaLiveFrame &v) {
  archive(v.frame_number, v.time, v.dt, v.seconds_remaining, v.has_seconds_remaining, v.game_state,
          v.has_game_state, v.kickoff_countdown_time, v.has_kickoff_countdown_time,
          v.ball_has_been_hit, v.has_ball_has_been_hit, v.team_zero_score, v.has_team_zero_score,
          v.team_one_score, v.has_team_one_score, v.possession_team_is_team_0,
          v.has_possession_team, v.scored_on_team_is_team_0, v.has_scored_on_team, v.live_play,
          v.has_live_play, v.has_ball, v.ball);
  if (archive.replicatedCarComponents) {
    archive(v.has_replicated_car_components);
  }
}

struct Writer {
  std::ostream &out;
  static constexpr bool refreshContacts = true;
  static constexpr bool replicatedCarComponents = true;

  template <class T> void value(T v) {
    if constexpr (std::is_arithmetic_v<T> || std::is_enum_v<T>) {
      out.write(reinterpret_cast<const char *>(&v), sizeof(v));
    } else {
      fields(*this, v);
    }
  }
  template <class... T> void operator()(const T &...v) { (value(v), ...); }

  template <class T> void array(const T *items, size_t count) {
    value(static_cast<uint64_t>(count));
    for (size_t i = 0; i < count; ++i) {
      value(items[i]);
    }
  }

  void frame(const SaLiveFrame &f, std::span<const SaPlayerDodgeTorque> dodgeTorques) {
    value(f);
    value(static_cast<uint64_t>(f.player_count));
    for (size_t i = 0; i < f.player_count; ++i) {
      const auto &player = f.players[i];
      value(player);
      const char *name = player.player_name;
      value(static_cast<uint8_t>(name != nullptr));
      if (name) {
        const auto size = std::strlen(name);
        value(static_cast<uint64_t>(size));
        out.write(name, static_cast<std::streamsize>(size));
      }
    }
    array(f.touches, f.touch_count);
    array(f.dodge_refreshes, f.dodge_refresh_count);
    array(f.boost_pad_events, f.boost_pad_event_count);
    array(f.goals, f.goal_count);
    array(f.player_stat_events, f.player_stat_event_count);
    array(f.demolishes, f.demolish_count);
    array(dodgeTorques.data(), dodgeTorques.size());
  }
};
} // namespace live_capture
