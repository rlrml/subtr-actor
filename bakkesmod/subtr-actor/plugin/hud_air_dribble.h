#pragma once

#include "subtr_actor_bakkesmod.h"

#include <algorithm>
#include <cmath>
#include <cstddef>
#include <cstdint>
#include <format>
#include <optional>
#include <string>
#include <tuple>

namespace hud_air_dribble {

constexpr float MIN_QUALIFYING_DURATION_SECONDS = 0.65f;
constexpr float MIN_QUALIFYING_TOUCHES = 3.0f;

struct Metrics {
  uint32_t touchCount = 0;
  float duration = 0.0f;
  float ballAdvance = 0.0f;
  float ballDistance = 0.0f;
  bool freeplay = false;
};

struct ActivePreview {
  SaAirDribbleSnapshot snapshot{};
  bool freeplay = false;
  // Plugin HUD clock when this attempt first appeared as a preview.
  float shownStart = 0.0f;
  // Plugin HUD clock when this attempt first appeared or advanced (new touch,
  // longer last-touch duration, or qualification transition).
  float lastActivityAt = 0.0f;
};

struct Handoff {
  uint64_t startFrame = 0;
  uint32_t playerIndex = SA_NO_PLAYER_INDEX;
  float shownStart = 0.0f;
  Metrics metrics{};
};

struct CompletedHandoffResult {
  std::optional<float> handoffShownStart;
  std::optional<Metrics> fallbackMetrics;
};

inline Metrics metricsFromSnapshot(const SaAirDribbleSnapshot &snapshot, bool freeplay) {
  return Metrics{
      snapshot.touch_count,
      std::isfinite(snapshot.duration) ? std::max(0.0f, snapshot.duration) : 0.0f,
      std::isfinite(snapshot.ball_advance) ? snapshot.ball_advance : 0.0f,
      std::isfinite(snapshot.ball_distance) ? std::max(0.0f, snapshot.ball_distance) : 0.0f,
      freeplay,
  };
}

inline std::string formatDetail(const Metrics &metrics) {
  const float duration =
      std::isfinite(metrics.duration) ? std::max(0.0f, metrics.duration) : 0.0f;
  const char *touchUnit = metrics.touchCount == 1 ? "TOUCH" : "TOUCHES";
  if (metrics.freeplay) {
    const int distance = std::max(
        0,
        static_cast<int>(
            std::lround(std::isfinite(metrics.ballDistance) ? metrics.ballDistance : 0.0f)));
    return std::format(
        "{:.1f}s \xC2\xB7 {} {} \xC2\xB7 {}uu DISTANCE",
        duration,
        metrics.touchCount,
        touchUnit,
        distance);
  }
  const int advance = static_cast<int>(
      std::lround(std::isfinite(metrics.ballAdvance) ? metrics.ballAdvance : 0.0f));
  return std::format(
      "{:.1f}s \xC2\xB7 {} {} \xC2\xB7 {:+d}uu ADVANCE",
      duration,
      metrics.touchCount,
      touchUnit,
      advance);
}

inline float previewCalloutRule(const SaAirDribbleSnapshot &snapshot) {
  if (snapshot.qualified != 0) {
    return 1.0f;
  }
  const float duration =
      std::isfinite(snapshot.duration) ? std::max(0.0f, snapshot.duration) : 0.0f;
  const float durationProgress = duration / MIN_QUALIFYING_DURATION_SECONDS;
  const float touchProgress = static_cast<float>(snapshot.touch_count) / MIN_QUALIFYING_TOUCHES;
  return std::clamp(std::min(durationProgress, touchProgress), 0.0f, 0.95f);
}

// Separate per-game live state for in-progress air dribble previews so
// provisional attempts never enter hudEvents, stats tables, timeline, or replay.
struct PreviewState {
  std::optional<ActivePreview> active;
  std::optional<Handoff> handoff;
  std::optional<uint64_t> suppressedStartFrame;

  void clear() {
    active.reset();
    handoff.reset();
    suppressedStartFrame.reset();
  }

  // Expires the currently displayed preview (e.g. on goal) without allowing
  // the same start_frame to reappear, while keeping handoff state in case the
  // completed annotation drains on the next sample.
  void expire() {
    if (active) {
      suppressedStartFrame = active->snapshot.start_frame;
      active.reset();
    }
  }

  void update(const std::optional<SaAirDribbleSnapshot> &snapshot, bool freeplay, float now) {
    if (!snapshot) {
      active.reset();
      return;
    }
    if (suppressedStartFrame && *suppressedStartFrame == snapshot->start_frame) {
      active.reset();
      return;
    }
    if (suppressedStartFrame && *suppressedStartFrame != snapshot->start_frame) {
      suppressedStartFrame.reset();
    }
    if (active && active->snapshot.start_frame == snapshot->start_frame &&
        active->snapshot.player_index == snapshot->player_index) {
      const SaAirDribbleSnapshot &previous = active->snapshot;
      const bool advanced =
          snapshot->touch_count != previous.touch_count ||
          (std::isfinite(snapshot->duration) && std::isfinite(previous.duration) &&
           snapshot->duration > previous.duration + 1e-4f) ||
          (previous.qualified == 0 && snapshot->qualified != 0);
      if (advanced) {
        active->lastActivityAt = now;
      }
      active->snapshot = *snapshot;
      active->freeplay = freeplay;
    } else {
      active = ActivePreview{*snapshot, freeplay, now, now};
    }
    handoff = Handoff{
        snapshot->start_frame,
        snapshot->player_index,
        active->shownStart,
        metricsFromSnapshot(*snapshot, freeplay),
    };
  }

  // Hands off a matching active/recent preview when a completed AirDribble
  // annotation arrives, suppressing any duplicate preview for the same start_frame.
  CompletedHandoffResult onCompleted(uint64_t startFrame, uint32_t playerIndex) {
    suppressedStartFrame = startFrame;
    CompletedHandoffResult result;
    if (active && active->snapshot.start_frame == startFrame &&
        active->snapshot.player_index == playerIndex) {
      result.handoffShownStart = active->shownStart;
      result.fallbackMetrics = metricsFromSnapshot(active->snapshot, active->freeplay);
      active.reset();
    }
    if (handoff && handoff->startFrame == startFrame && handoff->playerIndex == playerIndex) {
      if (!result.handoffShownStart) {
        result.handoffShownStart = handoff->shownStart;
      }
      if (!result.fallbackMetrics) {
        result.fallbackMetrics = handoff->metrics;
      }
      handoff.reset();
    }
    return result;
  }

  bool isVisible(bool isReplay, bool liveSessionActive, bool currentFreeplay) const {
    return active.has_value() && !isReplay && liveSessionActive &&
           active->freeplay == currentFreeplay;
  }
};

enum class CalloutSource : uint8_t {
  None,
  Event,
  ActiveAirDribblePreview,
};

template <typename Iterator>
struct CalloutSelection {
  CalloutSource source = CalloutSource::None;
  Iterator event{};
};

template <typename Iterator, typename EligibleFn>
CalloutSelection<Iterator> selectCallout(
    Iterator windowBegin,
    Iterator windowEnd,
    bool isReplay,
    float now,
    float holdSeconds,
    EligibleFn &&isEligible,
    const ActivePreview *activePreview) {
  CalloutSelection<Iterator> selection;
  selection.event = windowEnd;

  if (isReplay) {
    for (auto event = windowEnd; event != windowBegin;) {
      --event;
      if (!isEligible(*event)) {
        continue;
      }
      if (now >= event->shownEnd + holdSeconds) {
        continue;
      }
      selection.source = CalloutSource::Event;
      selection.event = event;
      return selection;
    }
    return selection;
  }

  // Live play orders callouts by actual arrival rather than backdated
  // shownStart so an earlier instant event (such as a flip reset mid-dribble)
  // does not mask a newly completed timed span.
  for (auto event = windowBegin; event != windowEnd; ++event) {
    if (!isEligible(*event)) {
      continue;
    }
    if (now >= event->shownEnd + holdSeconds) {
      continue;
    }
    if (selection.source == CalloutSource::None ||
        std::tie(event->arrivedAt, event->arrivalOrder) >
            std::tie(selection.event->arrivedAt, selection.event->arrivalOrder)) {
      selection.source = CalloutSource::Event;
      selection.event = event;
    }
  }

  if (activePreview != nullptr) {
    if (selection.source == CalloutSource::None ||
        activePreview->lastActivityAt > selection.event->arrivedAt) {
      selection.source = CalloutSource::ActiveAirDribblePreview;
    }
  }

  return selection;
}

} // namespace hud_air_dribble
