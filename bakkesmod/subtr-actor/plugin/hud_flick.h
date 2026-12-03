#pragma once

#include "subtr_actor_bakkesmod.h"

#include <algorithm>
#include <cmath>
#include <format>
#include <string>

namespace hud_flick {

struct Metrics {
  SaFlickKind kind = SaFlickKindOther;
  SaFlickDirection direction = SaFlickDirectionCenter;
  float ballSpeedChange = 0.0f;
  float setupDuration = 0.0f;
  float confidence = 0.0f;
};

inline Metrics metricsFromDetail(const SaFlickDetail &detail) {
  return Metrics{
      detail.kind,
      detail.direction,
      std::isfinite(detail.ball_speed_change) ? std::max(0.0f, detail.ball_speed_change) : 0.0f,
      std::isfinite(detail.setup_duration) ? std::max(0.0f, detail.setup_duration) : 0.0f,
      std::isfinite(detail.confidence) ? std::clamp(detail.confidence, 0.0f, 1.0f) : 0.0f,
  };
}

inline std::string formatLabel(const Metrics &metrics) {
  switch (metrics.kind) {
  case SaFlickKindForward:
    return "FORWARD FLICK";
  case SaFlickKindReverse:
    return "REVERSE FLICK";
  case SaFlickKindSide:
    return "SIDE FLICK";
  case SaFlickKindMusty:
    return "MUSTY FLICK";
  case SaFlickKindBreezi:
    return "BREEZI FLICK";
  case SaFlickKindOther:
  default:
    return "FLICK";
  }
}

inline std::string formatTitleLabel(const Metrics &metrics) {
  switch (metrics.kind) {
  case SaFlickKindForward:
    return "Forward flick";
  case SaFlickKindReverse:
    return "Reverse flick";
  case SaFlickKindSide:
    return "Side flick";
  case SaFlickKindMusty:
    return "Musty flick";
  case SaFlickKindBreezi:
    return "Breezi flick";
  case SaFlickKindOther:
  default:
    return "Flick";
  }
}

inline std::string formatDirection(SaFlickDirection direction) {
  switch (direction) {
  case SaFlickDirectionLeft:
    return "LEFT";
  case SaFlickDirectionRight:
    return "RIGHT";
  case SaFlickDirectionCenter:
  default:
    return {};
  }
}

inline std::string formatDetail(const Metrics &metrics) {
  std::string out = formatDirection(metrics.direction);
  auto appendPart = [&](std::string part) {
    if (part.empty()) {
      return;
    }
    if (!out.empty()) {
      out += " \xC2\xB7 ";
    }
    out += std::move(part);
  };
  const int speedChange = static_cast<int>(
      std::lround(std::isfinite(metrics.ballSpeedChange) ? std::max(0.0f, metrics.ballSpeedChange) : 0.0f));
  if (speedChange > 0) {
    appendPart(std::format("+{}uu/s", speedChange));
  }
  const float setup =
      std::isfinite(metrics.setupDuration) ? std::max(0.0f, metrics.setupDuration) : 0.0f;
  if (setup > 0.05f) {
    appendPart(std::format("{:.1f}s", setup));
  }
  return out;
}

inline std::string formatTagDetail(const Metrics &metrics) {
  std::string out = formatDirection(metrics.direction);
  const int speedChange = static_cast<int>(
      std::lround(std::isfinite(metrics.ballSpeedChange) ? std::max(0.0f, metrics.ballSpeedChange) : 0.0f));
  if (speedChange > 0) {
    if (!out.empty()) {
      out += " \xC2\xB7 ";
    }
    out += std::format("+{}uu/s", speedChange);
  }
  return out;
}

} // namespace hud_flick
