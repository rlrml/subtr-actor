// Build with the live ABI library; see README.md.
#include "../subtr-actor/plugin/live_capture.h"

#include <algorithm>
#include <array>
#include <chrono>
#include <cmath>
#include <fstream>
#include <iostream>
#include <iomanip>
#include <memory>
#include <optional>
#include <stdexcept>
#include <string>
#include <thread>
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

struct Fingerprint {
  uint64_t hash = 14695981039346656037ull;
  uint64_t count = 0;

  template <class... T> void operator()(const T &...values) { (value(values), ...); }
  template <class T> void value(T v) {
    if constexpr (std::is_arithmetic_v<T> || std::is_enum_v<T>) {
      for (auto byte : std::bit_cast<std::array<uint8_t, sizeof(T)>>(v)) {
        hash = (hash ^ byte) * 1099511628211ull;
      }
    } else {
      using live_capture::fields;
      fields(*this, v);
    }
  }
};

void fields(Fingerprint &out, SaMechanicEvent &v) {
  out(v.kind, v.player_index, v.is_team_0, v.frame_number, v.time, v.confidence);
}

void fields(Fingerprint &out, SaReplayAnnotation &v) {
  out(v.kind, v.player_index, v.is_team_0, v.start_frame, v.end_frame, v.start_time, v.end_time,
      v.confidence);
}

void fields(Fingerprint &out, SaTeamEvent &v) {
  out(v.kind, v.is_team_0, v.start_frame, v.end_frame, v.start_time, v.end_time, v.attackers,
      v.defenders, v.confidence);
}

void fields(Fingerprint &out, SaGoalContextEvent &v) {
  out(v.frame_number, v.time, v.scoring_team_is_team_0, v.has_scorer, v.scorer_index,
      v.has_scoring_team_most_back_player, v.scoring_team_most_back_player_index,
      v.has_defending_team_most_back_player, v.defending_team_most_back_player_index,
      v.has_ball_position, v.ball_position, v.has_ball_air_time_before_goal,
      v.ball_air_time_before_goal, v.goal_buildup);
}

template <class T>
void drain(SaEngine *engine, size_t (*read)(SaEngine *, T *, size_t), Fingerprint &digest,
           uint8_t stream, uint64_t frame) {
  std::array<T, 64> batch;
  size_t n;
  do {
    n = read(engine, batch.data(), batch.size());
    for (size_t i = 0; i < n; ++i) {
      digest(stream, frame, batch[i]);
      ++digest.count;
    }
  } while (n == batch.size());
}

void drainAll(SaEngine *engine, Fingerprint &digest, uint64_t frame) {
  drain(engine, subtr_actor_bakkesmod_drain_events, digest, 1, frame);
  drain(engine, subtr_actor_bakkesmod_drain_annotations, digest, 2, frame);
  drain(engine, subtr_actor_bakkesmod_drain_team_events, digest, 3, frame);
  drain(engine, subtr_actor_bakkesmod_drain_goal_context_events, digest, 4, frame);
}

struct Comparison {
  uint32_t localIndex;
  std::string prefix;
  std::ofstream reference;
};

void run(std::istream &in, bool paced, bool regulation, Comparison *comparison) {
  const auto format = live_capture::readFormat(in);
  Reader reader{in, format.refreshContacts, format.replicatedCarComponents};
  if (format.client() && comparison) {
    throw std::runtime_error("comparison requires a host capture");
  }
  std::unique_ptr<SaEngine, decltype(&subtr_actor_bakkesmod_engine_destroy)> engine(
      subtr_actor_bakkesmod_engine_create(), subtr_actor_bakkesmod_engine_destroy);
  const auto process = format.refreshContacts ? subtr_actor_bakkesmod_process_contact_frame
                       : format.wheelContacts ? subtr_actor_bakkesmod_process_wheel_contact_frame
                                              : subtr_actor_bakkesmod_process_frame;
  const auto processClient = format.refreshContacts
                                 ? subtr_actor_bakkesmod_process_client_contact_frame
                                 : subtr_actor_bakkesmod_process_client_frame;
  Fingerprint digest;
  const auto wallStart = std::chrono::steady_clock::now();
  std::optional<float> start;
  size_t bucket = 0, count = 0;
  double ms = 0;
  auto report = [&] {
    if (count) {
      std::cout << bucket + 1 << ',' << count << ',' << ms / count << '\n';
    }
  };
  std::cout << "minute,frames,mean_process_ms\n";
  while (in.peek() != EOF) {
    uint32_t localIndex = SA_NO_PLAYER_INDEX;
    if (format.client()) {
      reader.value(localIndex);
    }
    SaLiveFrame frame{};
    reader.value(frame);
    std::vector<SaPlayerFrame> players(reader.size(1024));
    std::vector<std::string> names(players.size());
    for (size_t i = 0; i < players.size(); ++i) {
      reader.value(players[i]);
      uint8_t hasName{};
      reader.value(hasName);
      if (hasName) {
        names[i].resize(reader.size(1 << 20));
        in.read(names[i].data(), names[i].size());
        players[i].player_name = names[i].c_str();
      }
    }
    frame.players = players.data();
    frame.player_count = players.size();
    auto touches = reader.array(frame.touches, frame.touch_count);
    auto dodges = reader.array(frame.dodge_refreshes, frame.dodge_refresh_count);
    auto pads = reader.array(frame.boost_pad_events, frame.boost_pad_event_count);
    auto goals = reader.array(frame.goals, frame.goal_count);
    auto stats = reader.array(frame.player_stat_events, frame.player_stat_event_count);
    auto demos = reader.array(frame.demolishes, frame.demolish_count);
    std::vector<SaPlayerDodgeTorque> torques;
    if (format.dodgeTorques) {
      const SaPlayerDodgeTorque *items = nullptr;
      size_t torqueCount = 0;
      torques = reader.array(items, torqueCount);
    }
    if (!start) {
      start = frame.time;
    }
    const float elapsed = frame.time - *start;
    if (!std::isfinite(elapsed) || elapsed < 0 || elapsed > 86400.0f) {
      throw std::runtime_error("invalid capture time");
    }
    if (paced) {
      std::this_thread::sleep_until(wallStart + std::chrono::duration<double>(elapsed));
    }
    size_t minute = static_cast<size_t>(elapsed / 60);
    if (regulation) {
      if (!frame.has_seconds_remaining) {
        throw std::runtime_error("missing regulation clock");
      }
      minute = std::max(
          bucket, static_cast<size_t>((300 - std::clamp(frame.seconds_remaining, 1, 300)) / 60));
    }
    if (minute != bucket) {
      report();
      bucket = minute;
      count = 0;
      ms = 0;
    }
    if (comparison) {
      localIndex = comparison->localIndex;
      auto &out = comparison->reference;
      auto reference = [&](const char *kind, const SaEventTiming &timing, uint32_t a, uint32_t b = 0) {
        out << kind << '\t' << (timing.has_timing ? timing.time : frame.time)
            << '\t' << a << '\t' << b << '\n';
      };
      for (const auto &e : touches) reference("touch", e.timing, e.has_player ? e.player_index : SA_NO_PLAYER_INDEX);
      for (const auto &e : dodges) reference(e.wheel_contact == SA_WHEEL_CONTACT_CAR ? "car_wheel" : "wheel", e.timing, e.player_index);
      for (const auto &e : pads) reference(e.kind == SaBoostPadEventKindPickedUp ? "pickup" : "spawn", e.timing,
                                          e.has_player ? e.player_index : SA_NO_PLAYER_INDEX, e.pad_id);
      for (const auto &e : goals) reference("goal", e.timing, e.scoring_team_is_team_0, e.has_player ? e.player_index : SA_NO_PLAYER_INDEX);
      for (const auto &e : stats) reference("stat", e.timing, e.player_index, e.kind);
      for (const auto &e : demos) reference("demo", e.timing, e.attacker_index, e.victim_index);
      // SAF1/2 stored the host's replication byte. Zero cannot establish an empty tank.
      if (format.legacyHostBoost) {
        for (auto &player : players) {
          if (player.boost_amount == 0 && player.last_boost_amount == 0) {
            player.boost_amount = player.last_boost_amount = -1.0f;
          }
        }
      }
      frame.boost_pad_event_count = 0; // Host hooks are independent reference labels.
      frame.demolish_count = 0; // Ticker messages are not in host captures.
      // Old captures used the plugin's legacy replay phase identifiers.
      if (frame.has_game_state && frame.game_state == 86) frame.game_state = 67;
      if (frame.has_game_state && frame.game_state == 55) frame.game_state = 53;
    }
    const auto before = std::chrono::steady_clock::now();
    const bool client = format.client() || comparison;
    const int result =
        format.dodgeTorques
            ? client ? subtr_actor_bakkesmod_process_client_torque_contact_frame(
                           engine.get(), &frame, localIndex, torques.data(), torques.size())
                     : subtr_actor_bakkesmod_process_torque_contact_frame(
                           engine.get(), &frame, torques.data(), torques.size())
        : client ? processClient(engine.get(), &frame, localIndex)
                 : process(engine.get(), &frame);
    ms += std::chrono::duration<double, std::milli>(std::chrono::steady_clock::now() - before)
              .count();
    if (result != 0) {
      throw std::runtime_error("frame rejected at " + std::to_string(frame.frame_number));
    }
    ++count;
    drainAll(engine.get(), digest, frame.frame_number);
  }
  report();
  if (subtr_actor_bakkesmod_finish(engine.get()) != 0) {
    throw std::runtime_error("finish failed");
  }
  drainAll(engine.get(), digest, UINT64_MAX);
  if (comparison) {
    const auto n = subtr_actor_bakkesmod_graph_output_json_len(engine.get(), "event_history");
    std::vector<uint8_t> json(n);
    if (!n || subtr_actor_bakkesmod_write_graph_output_json(engine.get(), "event_history", json.data(), n) != n) {
      throw std::runtime_error("failed to export client history");
    }
    std::ofstream output;
    output.exceptions(std::ios::badbit | std::ios::failbit);
    output.open(comparison->prefix + ".json");
    output.write(reinterpret_cast<const char *>(json.data()), n);
  }
  std::cerr << "drained=" << digest.count << " fingerprint=" << std::hex << digest.hash << '\n';
}
} // namespace

int main(int argc, char **argv) {
  try {
    if (argc < 2) {
      throw std::runtime_error("usage: bench-capture <frames.saf> [--paced] [--regulation] [--compare-client <local-index> <output-prefix>]");
    }
    bool paced = false, regulation = false;
    std::optional<Comparison> comparison;
    for (int i = 2; i < argc; ++i) {
      const std::string_view flag(argv[i]);
      if (flag == "--paced") {
        paced = true;
      } else if (flag == "--regulation") {
        regulation = true;
      } else if (flag == "--compare-client" && i + 2 < argc) {
        comparison.emplace();
        comparison->localIndex = std::stoul(argv[++i]);
        comparison->prefix = argv[++i];
        comparison->reference.exceptions(std::ios::badbit | std::ios::failbit);
        comparison->reference.open(comparison->prefix + ".tsv");
        comparison->reference << std::setprecision(9);
      } else {
        throw std::runtime_error("unknown option: " + std::string(flag));
      }
    }
    std::ifstream in(argv[1], std::ios::binary);
    in.exceptions(std::ios::badbit | std::ios::failbit);
    run(in, paced, regulation, comparison ? &*comparison : nullptr);
  } catch (const std::exception &error) {
    std::cerr << error.what() << '\n';
    return 1;
  }
}
