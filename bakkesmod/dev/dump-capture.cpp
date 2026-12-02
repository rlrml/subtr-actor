// Build with the live ABI library; see README.md.
#include "../subtr-actor/plugin/live_capture.h"

#include <array>
#include <cmath>
#include <filesystem>
#include <fstream>
#include <iomanip>
#include <iostream>
#include <memory>
#include <optional>
#include <stdexcept>
#include <string>
#include <vector>

namespace {
struct Reader {
  std::istream &in;
  bool refreshContacts = false;
  bool replicatedCarComponents = false;
  template <class T> void value(T &v) {
    if constexpr (std::is_arithmetic_v<T> || std::is_enum_v<T>) {
      in.read(reinterpret_cast<char *>(&v), sizeof(v));
    } else {
      live_capture::fields(*this, v);
    }
  }
  template <class... T> void operator()(T &...v) { (value(v), ...); }

  size_t size(size_t limit) {
    uint64_t n{};
    value(n);
    if (n > limit) {
      throw std::runtime_error("invalid capture length");
    }
    return static_cast<size_t>(n);
  }
  template <class T> std::vector<T> array(const T *&ptr, size_t &count) {
    count = size(65536);
    std::vector<T> items(count);
    for (T &item : items) {
      value(item);
    }
    ptr = items.data();
    return items;
  }
};

std::string jsonString(const std::string &text) {
  std::string out = "\"";
  for (char c : text) {
    if (c == '"' || c == '\\') {
      out += '\\';
      out += c;
    } else if (static_cast<unsigned char>(c) < 0x20) {
      char buffer[8];
      std::snprintf(buffer, sizeof(buffer), "\\u%04x", c);
      out += buffer;
    } else {
      out += c;
    }
  }
  return out + "\"";
}

std::ostream &vec(std::ostream &out, const SaVec3 &v) {
  return out << '[' << v.x << ',' << v.y << ',' << v.z << ']';
}

void body(std::ostream &out, const SaRigidBody &b) {
  out << "\"loc\":";
  vec(out, b.location);
  out << ",\"rot\":[" << b.rotation.x << ',' << b.rotation.y << ',' << b.rotation.z << ','
      << b.rotation.w << "],\"vel\":";
  vec(out, b.linear_velocity);
  out << ",\"angvel\":";
  vec(out, b.angular_velocity);
}

void timing(std::ostream &out, const SaEventTiming &t) {
  out << "\"frame\":" << t.frame_number << ",\"time\":" << t.time;
}

// dodgeTorques is null for captures before SAFRAME5, which recorded none.
void writeFrame(std::ostream &out, const SaLiveFrame &f,
                const std::vector<SaPlayerDodgeTorque> *dodgeTorques) {
  out << "{\"frame\":" << f.frame_number << ",\"time\":" << f.time << ",\"dt\":" << f.dt;
  if (f.has_seconds_remaining)
    out << ",\"seconds_remaining\":" << f.seconds_remaining;
  if (f.has_game_state)
    out << ",\"game_state\":" << f.game_state;
  if (f.has_live_play)
    out << ",\"live_play\":" << int(f.live_play);
  if (f.has_ball_has_been_hit)
    out << ",\"ball_has_been_hit\":" << int(f.ball_has_been_hit);
  if (f.has_ball) {
    out << ",\"ball\":{";
    body(out, f.ball);
    out << '}';
  }
  out << ",\"players\":[";
  for (size_t i = 0; i < f.player_count; ++i) {
    const auto &p = f.players[i];
    out << (i ? "," : "") << "{\"index\":" << p.player_index << ",\"team0\":" << int(p.is_team_0);
    if (p.has_rigid_body) {
      out << ',';
      body(out, p.rigid_body);
    }
    out << ",\"boost\":" << p.boost_amount << ",\"boosting\":" << int(p.boost_active)
        << ",\"jump\":" << int(p.jump_active) << ",\"double_jump\":" << int(p.double_jump_active)
        << ",\"dodge\":" << int(p.dodge_active) << ",\"powerslide\":" << int(p.powerslide_active)
        << '}';
  }
  out << "],\"touches\":[";
  for (size_t i = 0; i < f.touch_count; ++i) {
    const auto &t = f.touches[i];
    out << (i ? "," : "") << '{';
    timing(out, t.timing);
    out << ",\"player\":" << (t.has_player ? int64_t(t.player_index) : -1)
        << ",\"team0\":" << int(t.is_team_0) << '}';
  }
  out << "],\"dodge_refreshes\":[";
  for (size_t i = 0; i < f.dodge_refresh_count; ++i) {
    const auto &d = f.dodge_refreshes[i];
    out << (i ? "," : "") << '{';
    timing(out, d.timing);
    out << ",\"player\":" << d.player_index << ",\"counter\":" << d.counter_value;
    if (d.wheel_contact == SA_WHEEL_CONTACT_CAR)
      out << ",\"contact\":\"car\"";
    else if (d.wheel_contact == SA_WHEEL_CONTACT_UNKNOWN)
      out << ",\"contact\":\"unknown\"";
    out << '}';
  }
  out << "],\"goals\":[";
  for (size_t i = 0; i < f.goal_count; ++i) {
    const auto &g = f.goals[i];
    out << (i ? "," : "") << '{';
    timing(out, g.timing);
    out << ",\"player\":" << (g.has_player ? int64_t(g.player_index) : -1)
        << ",\"scoring_team0\":" << int(g.scoring_team_is_team_0) << '}';
  }
  out << "],\"stat_events\":[";
  for (size_t i = 0; i < f.player_stat_event_count; ++i) {
    const auto &s = f.player_stat_events[i];
    out << (i ? "," : "") << '{';
    timing(out, s.timing);
    out << ",\"player\":" << s.player_index << ",\"kind\":" << int(s.kind) << '}';
  }
  out << "],\"demolishes\":[";
  for (size_t i = 0; i < f.demolish_count; ++i) {
    const auto &d = f.demolishes[i];
    out << (i ? "," : "") << '{';
    timing(out, d.timing);
    out << ",\"attacker\":" << d.attacker_index << ",\"victim\":" << d.victim_index << '}';
  }
  out << ']';
  if (dodgeTorques) {
    out << ",\"dodge_torques\":[";
    for (size_t i = 0; i < dodgeTorques->size(); ++i) {
      const auto &t = (*dodgeTorques)[i];
      out << (i ? "," : "") << "{\"player\":" << t.player_index << ",\"torque\":";
      vec(out, t.torque);
      out << '}';
    }
    out << ']';
  }
  out << "}\n";
}

void drainEvents(SaEngine *engine, std::ostream &out) {
  std::vector<SaMechanicEvent> batch(64);
  size_t n;
  do {
    n = subtr_actor_bakkesmod_drain_events(engine, batch.data(), batch.size());
    for (size_t i = 0; i < n; ++i) {
      const auto &e = batch[i];
      out << "{\"kind\":" << int(e.kind) << ",\"player\":"
          << (e.player_index == SA_NO_PLAYER_INDEX ? int64_t(-1) : int64_t(e.player_index))
          << ",\"team0\":" << int(e.is_team_0) << ",\"frame\":" << e.frame_number
          << ",\"time\":" << e.time << ",\"confidence\":" << e.confidence << "}\n";
    }
  } while (n == batch.size());
  std::vector<SaReplayAnnotation> annotations(64);
  do {
    n = subtr_actor_bakkesmod_drain_annotations(engine, annotations.data(), annotations.size());
  } while (n == annotations.size());
  std::vector<SaTeamEvent> team(64);
  do {
    n = subtr_actor_bakkesmod_drain_team_events(engine, team.data(), team.size());
  } while (n == team.size());
  std::vector<SaGoalContextEvent> goals(64);
  do {
    n = subtr_actor_bakkesmod_drain_goal_context_events(engine, goals.data(), goals.size());
  } while (n == goals.size());
}

template <class T> void keep(std::vector<T> &pending, const T *items, size_t count) {
  pending.insert(pending.end(), items, items + count);
}

template <class T>
void flush(std::vector<T> &pending, const T *&items, size_t &count, uint64_t frame) {
  for (T &item : pending) {
    item.timing.frame_number = frame;
  }
  items = pending.data();
  count = pending.size();
}

struct Options {
  size_t stride = 1;
  // Submit the first frame of each period by capture time, instead of a fixed stride.
  float period = 0;
  float phase = 0;
  // Treat a host capture as a client with this local player, as bench-capture --compare-client.
  std::optional<uint32_t> client;
  std::filesystem::path times;
};

void run(std::istream &in, const std::filesystem::path &outDir, const Options &options) {
  const auto format = live_capture::readFormat(in);
  Reader reader{in, format.refreshContacts, format.replicatedCarComponents};
  if (format.client() && options.client) {
    throw std::runtime_error("--client requires a host capture");
  }
  const bool client = format.client() || options.client;
  const size_t stride = options.stride;
  std::ofstream times;
  if (!options.times.empty()) {
    times.open(options.times);
    times << std::setprecision(9);
  }
  std::optional<float> firstTime;
  std::optional<int64_t> lastPeriod;
  std::unique_ptr<SaEngine, decltype(&subtr_actor_bakkesmod_engine_destroy)> engine(
      subtr_actor_bakkesmod_engine_create(), subtr_actor_bakkesmod_engine_destroy);
  const auto process = format.refreshContacts ? subtr_actor_bakkesmod_process_contact_frame
                       : format.wheelContacts ? subtr_actor_bakkesmod_process_wheel_contact_frame
                                              : subtr_actor_bakkesmod_process_frame;
  const auto processClient = format.refreshContacts
                                 ? subtr_actor_bakkesmod_process_client_contact_frame
                                 : subtr_actor_bakkesmod_process_client_frame;
  std::vector<SaPlayerDodgeTorque> torques;
  std::filesystem::create_directories(outDir);
  std::ofstream frames(outDir / "frames.jsonl");
  std::ofstream drained(outDir / "drained.jsonl");
  std::ofstream players(outDir / "players.jsonl");
  frames << std::setprecision(7);
  drained << std::setprecision(9);
  std::vector<std::string> knownNames;
  std::vector<SaTouchEvent> pendingTouches;
  std::vector<SaDodgeRefreshedEvent> pendingDodges;
  std::vector<SaBoostPadEvent> pendingPads;
  std::vector<SaGoalEvent> pendingGoals;
  std::vector<SaPlayerStatEvent> pendingStats;
  std::vector<SaDemolishEvent> pendingDemos;
  float pendingDt = 0;
  uint64_t inputFrames = 0, outputFrames = 0;
  while (in.peek() != EOF) {
    const auto offset = static_cast<int64_t>(in.tellg());
    uint32_t localIndex = SA_NO_PLAYER_INDEX;
    SaLiveFrame frame{};
    std::vector<SaPlayerFrame> playerFrames;
    std::vector<std::string> names;
    std::vector<SaTouchEvent> touches;
    std::vector<SaDodgeRefreshedEvent> dodges;
    std::vector<SaBoostPadEvent> pads;
    std::vector<SaGoalEvent> goals;
    std::vector<SaPlayerStatEvent> stats;
    std::vector<SaDemolishEvent> demos;
    try {
      if (format.client()) {
        reader.value(localIndex);
      }
      if (options.client) {
        localIndex = *options.client;
      }
      reader.value(frame);
      playerFrames.resize(reader.size(1024));
      names.resize(playerFrames.size());
      for (size_t i = 0; i < playerFrames.size(); ++i) {
        reader.value(playerFrames[i]);
        uint8_t hasName{};
        reader.value(hasName);
        if (hasName) {
          names[i].resize(reader.size(1 << 20));
          in.read(names[i].data(), names[i].size());
          const auto index = playerFrames[i].player_index;
          if (knownNames.size() <= index) {
            knownNames.resize(index + 1);
          }
          if (knownNames[index] != names[i]) {
            knownNames[index] = names[i];
            players << "{\"frame\":" << outputFrames << ",\"index\":" << index
                    << ",\"team0\":" << int(playerFrames[i].is_team_0)
                    << ",\"name\":" << jsonString(names[i]) << "}\n";
          }
        }
      }
      frame.players = playerFrames.data();
      frame.player_count = playerFrames.size();
      touches = reader.array(frame.touches, frame.touch_count);
      dodges = reader.array(frame.dodge_refreshes, frame.dodge_refresh_count);
      pads = reader.array(frame.boost_pad_events, frame.boost_pad_event_count);
      goals = reader.array(frame.goals, frame.goal_count);
      stats = reader.array(frame.player_stat_events, frame.player_stat_event_count);
      demos = reader.array(frame.demolishes, frame.demolish_count);
      if (format.dodgeTorques) {
        const SaPlayerDodgeTorque *items = nullptr;
        size_t count = 0;
        // Car state, like the players: the submitted frame's own sample is used.
        torques = reader.array(items, count);
      }
    } catch (const std::ios_base::failure &) {
      // A capture cut off by a crash ends inside a frame.
      if (!in.eof()) {
        throw;
      }
      std::cerr << "dump-capture: ignoring a truncated final frame\n";
      break;
    }
    ++inputFrames;
    if (times.is_open()) {
      times << frame.time << ' ' << frame.dt << ' '
            << (localIndex == SA_NO_PLAYER_INDEX ? int64_t(-1) : int64_t(localIndex)) << ' '
            << offset << '\n';
    }
    if (options.client) {
      // Host hooks and ticker demolitions are not available to a client.
      if (format.legacyHostBoost) {
        for (auto &player : playerFrames) {
          if (player.boost_amount == 0 && player.last_boost_amount == 0) {
            player.boost_amount = player.last_boost_amount = -1.0f;
          }
        }
      }
      frame.boost_pad_event_count = 0;
      frame.demolish_count = 0;
      if (frame.has_game_state && frame.game_state == 86) frame.game_state = 67;
      if (frame.has_game_state && frame.game_state == 55) frame.game_state = 53;
    }
    bool submit = true;
    if (options.period > 0) {
      firstTime = firstTime.value_or(frame.time);
      // Half the frame's own interval keeps frames on a period boundary in that period.
      const auto period = static_cast<int64_t>(
          std::floor((frame.time - *firstTime + 0.5f * frame.dt + options.phase) /
                     options.period));
      submit = !lastPeriod || period != *lastPeriod;
      if (submit) {
        lastPeriod = period;
      }
    } else if (stride > 1) {
      submit = inputFrames % stride == 0;
    }
    if (options.period > 0 || stride > 1) {
      keep(pendingTouches, frame.touches, frame.touch_count);
      keep(pendingDodges, frame.dodge_refreshes, frame.dodge_refresh_count);
      keep(pendingPads, frame.boost_pad_events, frame.boost_pad_event_count);
      keep(pendingGoals, frame.goals, frame.goal_count);
      keep(pendingStats, frame.player_stat_events, frame.player_stat_event_count);
      keep(pendingDemos, frame.demolishes, frame.demolish_count);
      pendingDt += frame.dt;
      if (!submit && in.rdbuf()->sgetc() != std::char_traits<char>::eof()) {
        continue;
      }
      frame.frame_number = outputFrames;
      frame.dt = pendingDt;
      flush(pendingTouches, frame.touches, frame.touch_count, frame.frame_number);
      flush(pendingDodges, frame.dodge_refreshes, frame.dodge_refresh_count, frame.frame_number);
      flush(pendingPads, frame.boost_pad_events, frame.boost_pad_event_count, frame.frame_number);
      flush(pendingGoals, frame.goals, frame.goal_count, frame.frame_number);
      flush(pendingStats, frame.player_stat_events, frame.player_stat_event_count,
            frame.frame_number);
      flush(pendingDemos, frame.demolishes, frame.demolish_count, frame.frame_number);
    }
    for (size_t i = 0; i < playerFrames.size(); ++i) {
      const auto index = playerFrames[i].player_index;
      playerFrames[i].player_name = index < knownNames.size() && !knownNames[index].empty()
                                        ? knownNames[index].c_str()
                                        : nullptr;
    }
    ++outputFrames;
    writeFrame(frames, frame, format.dodgeTorques ? &torques : nullptr);
    const int status =
        format.dodgeTorques
            ? client ? subtr_actor_bakkesmod_process_client_torque_contact_frame(
                           engine.get(), &frame, localIndex, torques.data(), torques.size())
                     : subtr_actor_bakkesmod_process_torque_contact_frame(
                           engine.get(), &frame, torques.data(), torques.size())
        : client ? processClient(engine.get(), &frame, localIndex)
                 : process(engine.get(), &frame);
    if (status < 0) {
      throw std::runtime_error("frame rejected at " + std::to_string(frame.frame_number));
    }
    drainEvents(engine.get(), drained);
    pendingTouches.clear();
    pendingDodges.clear();
    pendingPads.clear();
    pendingGoals.clear();
    pendingStats.clear();
    pendingDemos.clear();
    pendingDt = 0;
  }
  if (subtr_actor_bakkesmod_finish(engine.get()) != 0) {
    throw std::runtime_error("finish failed");
  }
  drainEvents(engine.get(), drained);
  std::vector<uint8_t> bytes(subtr_actor_bakkesmod_events_json_len(engine.get()));
  bytes.resize(subtr_actor_bakkesmod_write_events_json(engine.get(), bytes.data(), bytes.size()));
  std::ofstream(outDir / "events.json", std::ios::binary)
      .write(reinterpret_cast<const char *>(bytes.data()), std::streamsize(bytes.size()));
}
} // namespace

int main(int argc, char **argv) {
  try {
    const auto usage = std::runtime_error(
        "usage: dump-capture <frames.saf> <out-dir> [--stride N | --period SECONDS] "
        "[--phase SECONDS] [--client LOCAL_INDEX] [--times PATH]");
    if (argc < 3 || argc % 2 == 0) {
      throw usage;
    }
    Options options;
    for (int i = 3; i < argc; i += 2) {
      const std::string_view flag(argv[i]);
      if (flag == "--stride") {
        options.stride = std::stoul(argv[i + 1]);
      } else if (flag == "--period") {
        options.period = std::stof(argv[i + 1]);
      } else if (flag == "--phase") {
        options.phase = std::stof(argv[i + 1]);
      } else if (flag == "--client") {
        options.client = static_cast<uint32_t>(std::stoul(argv[i + 1]));
      } else if (flag == "--times") {
        options.times = argv[i + 1];
      } else {
        throw usage;
      }
    }
    if (options.stride == 0 || !std::isfinite(options.period) || !(options.period >= 0) ||
        (options.period > 0 && options.stride != 1)) {
      throw std::runtime_error("stride must be positive; period excludes stride");
    }
    if (!std::isfinite(options.phase) || options.phase < 0 ||
        (options.phase != 0 && options.phase >= options.period)) {
      throw std::runtime_error("phase must be zero or positive and less than period");
    }
    std::ifstream in(argv[1], std::ios::binary);
    in.exceptions(std::ios::badbit | std::ios::failbit);
    run(in, argv[2], options);
  } catch (const std::exception &error) {
    std::cerr << error.what() << '\n';
    return 1;
  }
}
