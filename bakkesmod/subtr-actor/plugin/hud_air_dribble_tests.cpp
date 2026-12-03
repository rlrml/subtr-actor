#include "subtr_actor_bakkesmod.h"

#include <algorithm>
#include <cassert>
#include <cmath>
#include <cstddef>
#include <cstdint>
#include <iostream>
#include <optional>
#include <string>
#include <type_traits>
#include <vector>

#include "abi_asserts.cpp"
#include "hud_air_dribble.h"

namespace {

struct TestHudEvent : SaReplayAnnotation {
  float shownStart = 0.0f;
  float shownEnd = 0.0f;
  float arrivedAt = 0.0f;
  uint64_t arrivalOrder = 0;
  std::optional<hud_air_dribble::Metrics> airDribble = std::nullopt;
};

SaAirDribbleSnapshot makeSnapshot(
    uint64_t startFrame,
    uint32_t playerIndex,
    uint32_t touchCount,
    float duration,
    float ballAdvance,
    float ballDistance,
    uint8_t isTeam0,
    uint8_t qualified) {
  SaAirDribbleSnapshot snapshot{};
  snapshot.start_frame = startFrame;
  snapshot.player_index = playerIndex;
  snapshot.touch_count = touchCount;
  snapshot.duration = duration;
  snapshot.ball_advance = ballAdvance;
  snapshot.ball_distance = ballDistance;
  snapshot.is_team_0 = isTeam0;
  snapshot.qualified = qualified;
  return snapshot;
}

void insertOrderedByShownStart(std::vector<TestHudEvent> &events, const TestHudEvent &event) {
  events.insert(
      std::upper_bound(
          events.begin(),
          events.end(),
          event.shownStart,
          [](float time, const TestHudEvent &other) { return time < other.shownStart; }),
      event);
}

void testFormatting() {
  const auto matchAdvance = hud_air_dribble::metricsFromSnapshot(
      makeSnapshot(100, 0, 4, 1.43f, 1240.6f, 1400.0f, 1, 1), false);
  assert(hud_air_dribble::formatDetail(matchAdvance) == "1.4s \xC2\xB7 4 TOUCHES \xC2\xB7 +1241uu ADVANCE");

  const auto matchRetreat = hud_air_dribble::metricsFromSnapshot(
      makeSnapshot(100, 0, 3, 0.80f, -320.4f, 512.0f, 1, 1), false);
  assert(hud_air_dribble::formatDetail(matchRetreat) == "0.8s \xC2\xB7 3 TOUCHES \xC2\xB7 -320uu ADVANCE");

  const auto matchZero = hud_air_dribble::metricsFromSnapshot(
      makeSnapshot(100, 0, 2, 0.40f, -0.1f, 200.0f, 1, 0), false);
  assert(hud_air_dribble::formatDetail(matchZero) == "0.4s \xC2\xB7 2 TOUCHES \xC2\xB7 +0uu ADVANCE");

  // Free Play ignores signed advance (either net can be target) and labels
  // unsigned horizontal displacement as DISTANCE.
  const auto freeplay = hud_air_dribble::metricsFromSnapshot(
      makeSnapshot(100, 0, 4, 1.43f, -1240.6f, 1350.2f, 1, 1), true);
  assert(hud_air_dribble::formatDetail(freeplay) == "1.4s \xC2\xB7 4 TOUCHES \xC2\xB7 1350uu DISTANCE");

  const auto singular = hud_air_dribble::metricsFromSnapshot(
      makeSnapshot(100, 0, 1, 0.0f, 0.0f, 0.0f, 1, 0), true);
  assert(hud_air_dribble::formatDetail(singular) == "0.0s \xC2\xB7 1 TOUCH \xC2\xB7 0uu DISTANCE");
}

void testPreviewCalloutRule() {
  const auto provisional = makeSnapshot(10, 0, 2, 0.325f, 300.0f, 320.0f, 1, 0);
  const float provisionalRule = hud_air_dribble::previewCalloutRule(provisional);
  assert(provisionalRule > 0.49f && provisionalRule < 0.51f);

  const auto longProvisional = makeSnapshot(10, 0, 2, 1.0f, 600.0f, 650.0f, 1, 0);
  const float touchLimitedRule = hud_air_dribble::previewCalloutRule(longProvisional);
  assert(touchLimitedRule > 0.65f && touchLimitedRule < 0.68f);

  const auto qualified = makeSnapshot(10, 0, 3, 0.70f, 700.0f, 750.0f, 1, 1);
  assert(hud_air_dribble::previewCalloutRule(qualified) == 1.0f);
}

void testPreviewLifecycleHandoffAndExpiry() {
  hud_air_dribble::PreviewState state;
  assert(!state.active.has_value());
  assert(!state.isVisible(false, true, false));

  // Provisional preview appears after 2 qualifying air touches.
  const auto s1 = makeSnapshot(500, 1, 2, 0.35f, 400.0f, 420.0f, 1, 0);
  state.update(s1, false, 10.4f);
  assert(state.active.has_value());
  assert(state.active->shownStart == 10.4f);
  assert(state.active->lastActivityAt == 10.4f);
  assert(state.isVisible(false, true, false));
  // Never visible in replay, inactive live session, or mismatched Free Play mode.
  assert(!state.isVisible(true, true, false));
  assert(!state.isVisible(false, false, false));
  assert(!state.isVisible(false, true, true));

  // Passive ball drift between touches updates metrics but does not bump lastActivityAt.
  const auto s1Drift = makeSnapshot(500, 1, 2, 0.35f, 520.0f, 550.0f, 1, 0);
  state.update(s1Drift, false, 10.6f);
  assert(state.active.has_value());
  assert(state.active->shownStart == 10.4f);
  assert(state.active->lastActivityAt == 10.4f);
  assert(state.active->snapshot.ball_advance == 520.0f);

  // Third touch advances duration and qualifies: shownStart stays fixed, lastActivityAt bumps.
  const auto s2 = makeSnapshot(500, 1, 3, 0.80f, 900.0f, 940.0f, 1, 1);
  state.update(s2, false, 10.9f);
  assert(state.active->shownStart == 10.4f);
  assert(state.active->lastActivityAt == 10.9f);
  assert(state.active->snapshot.qualified == 1);

  // Completion hands off cleanly and suppresses duplicates for start_frame 500.
  const auto handoff = state.onCompleted(500, 1);
  assert(!state.active.has_value());
  assert(handoff.handoffShownStart && *handoff.handoffShownStart == 10.4f);
  assert(handoff.fallbackMetrics && handoff.fallbackMetrics->touchCount == 3);
  state.update(s2, false, 10.95f);
  assert(!state.active.has_value());

  // A new attempt with a different start_frame clears suppression.
  const auto s3 = makeSnapshot(800, 1, 2, 0.40f, 300.0f, 350.0f, 1, 0);
  state.update(s3, true, 20.0f);
  assert(state.active.has_value());
  assert(state.isVisible(false, true, true));

  // Goal expires preview immediately so the same start_frame cannot reappear,
  // while preserving handoff if the completed annotation arrives next tick.
  state.expire();
  assert(!state.active.has_value());
  state.update(s3, true, 20.05f);
  assert(!state.active.has_value());
  const auto goalHandoff = state.onCompleted(800, 1);
  assert(goalHandoff.handoffShownStart && *goalHandoff.handoffShownStart == 20.0f);
  assert(goalHandoff.fallbackMetrics && goalHandoff.fallbackMetrics->freeplay);

  // Provisional attempt that falls short disappears on empty active read.
  const auto s4 = makeSnapshot(900, 1, 2, 0.30f, 200.0f, 210.0f, 1, 0);
  state.update(s4, false, 30.0f);
  assert(state.active.has_value());
  state.update(std::nullopt, false, 30.5f);
  assert(!state.active.has_value());

  // Full reset/mode change clears everything.
  state.update(s4, false, 31.0f);
  state.clear();
  assert(!state.active.has_value());
  assert(!state.handoff.has_value());
  assert(!state.suppressedStartFrame.has_value());
}

void testLiveAndReplayCalloutPriority() {
  auto isCallout = [](const TestHudEvent &event) {
    return event.kind == SaMechanicKindGoal || event.kind == SaMechanicKindFlipReset ||
           event.kind == SaMechanicKindAirDribble;
  };
  constexpr float hold = 2.6f;

  // Live mode: flip reset arrived at 11.0s; air dribble finished at 12.0s with
  // backdated shownStart = 10.0s (inserted BEFORE flip reset in shownStart order).
  std::vector<TestHudEvent> liveEvents;
  TestHudEvent flipReset{SaReplayAnnotation{
      SaMechanicKindFlipReset, 0, 1, 110, 110, 11.0f, 11.0f, 1.0f}};
  flipReset.shownStart = 11.0f;
  flipReset.shownEnd = 11.0f;
  flipReset.arrivedAt = 11.0f;
  flipReset.arrivalOrder = 1;
  insertOrderedByShownStart(liveEvents, flipReset);

  TestHudEvent airDribble{SaReplayAnnotation{
      SaMechanicKindAirDribble, 0, 1, 100, 120, 10.0f, 12.0f, 1.0f}};
  airDribble.shownStart = 10.0f;
  airDribble.shownEnd = 12.0f;
  airDribble.arrivedAt = 12.0f;
  airDribble.arrivalOrder = 2;
  insertOrderedByShownStart(liveEvents, airDribble);

  assert(liveEvents[0].kind == SaMechanicKindAirDribble);
  assert(liveEvents[1].kind == SaMechanicKindFlipReset);

  // Live selection prioritizes arrival (air dribble at 12.0s beats flip reset at 11.0s).
  const auto livePick = hud_air_dribble::selectCallout(
      liveEvents.begin(), liveEvents.end(), false, 12.1f, hold, isCallout, nullptr);
  assert(livePick.source == hud_air_dribble::CalloutSource::Event);
  assert(livePick.event->kind == SaMechanicKindAirDribble);

  // Same-tick Goal arriving after AirDribble wins by arrivalOrder, while keeping
  // goal tag in the same window.
  TestHudEvent goal{SaReplayAnnotation{
      SaMechanicKindGoal, 0, 1, 120, 120, 12.0f, 12.0f, 1.0f}};
  goal.shownStart = 12.0f;
  goal.shownEnd = 12.0f;
  goal.arrivedAt = 12.0f;
  goal.arrivalOrder = 3;
  insertOrderedByShownStart(liveEvents, goal);

  TestHudEvent goalTag{SaReplayAnnotation{
      SaMechanicKindAirDribbleGoal, 0, 1, 120, 120, 12.0f, 12.0f, 1.0f}};
  goalTag.shownStart = 12.0f;
  goalTag.shownEnd = 12.0f;
  goalTag.arrivedAt = 12.0f;
  goalTag.arrivalOrder = 4;
  insertOrderedByShownStart(liveEvents, goalTag);

  const auto goalPick = hud_air_dribble::selectCallout(
      liveEvents.begin(), liveEvents.end(), false, 12.1f, hold, isCallout, nullptr);
  assert(goalPick.source == hud_air_dribble::CalloutSource::Event);
  assert(goalPick.event->kind == SaMechanicKindGoal);
  const bool foundMatchingGoalTag = std::any_of(
      liveEvents.begin(), liveEvents.end(), [&](const TestHudEvent &candidate) {
        return candidate.kind == SaMechanicKindAirDribbleGoal &&
               candidate.is_team_0 == goalPick.event->is_team_0 &&
               std::abs(candidate.start_time - goalPick.event->start_time) <= 0.15f;
      });
  assert(foundMatchingGoalTag);

  // Active preview vs mid-dribble flip reset: same-tick flip reset wins,
  // subsequent air dribble touch wins.
  std::vector<TestHudEvent> resetOnly{flipReset};
  hud_air_dribble::ActivePreview preview{
      makeSnapshot(100, 0, 2, 0.5f, 500.0f, 520.0f, 1, 0), false, 10.4f, 11.0f};
  const auto tiedWithReset = hud_air_dribble::selectCallout(
      resetOnly.begin(), resetOnly.end(), false, 11.1f, hold, isCallout, &preview);
  assert(tiedWithReset.source == hud_air_dribble::CalloutSource::Event);
  assert(tiedWithReset.event->kind == SaMechanicKindFlipReset);

  preview.lastActivityAt = 11.4f;
  const auto afterNextTouch = hud_air_dribble::selectCallout(
      resetOnly.begin(), resetOnly.end(), false, 11.5f, hold, isCallout, &preview);
  assert(afterNextTouch.source == hud_air_dribble::CalloutSource::ActiveAirDribblePreview);

  // Replay mode preserves shownStart reverse-scan priority and ignores active preview.
  std::vector<TestHudEvent> replayEvents;
  TestHudEvent replayDribble = airDribble;
  replayDribble.arrivedAt = 0.0f;
  replayDribble.arrivalOrder = 0;
  TestHudEvent replayReset = flipReset;
  replayReset.arrivedAt = 0.0f;
  replayReset.arrivalOrder = 0;
  insertOrderedByShownStart(replayEvents, replayDribble);
  insertOrderedByShownStart(replayEvents, replayReset);

  const auto replayPick = hud_air_dribble::selectCallout(
      replayEvents.begin(), replayEvents.end(), true, 11.5f, hold, isCallout, &preview);
  assert(replayPick.source == hud_air_dribble::CalloutSource::Event);
  assert(replayPick.event->kind == SaMechanicKindFlipReset);
}

} // namespace

int main() {
  testFormatting();
  testPreviewCalloutRule();
  testPreviewLifecycleHandoffAndExpiry();
  testLiveAndReplayCalloutPriority();
  std::cout << "hud_air_dribble_tests passed\n";
  return 0;
}
