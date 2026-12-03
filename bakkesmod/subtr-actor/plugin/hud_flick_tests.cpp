#include "subtr_actor_bakkesmod.h"

#include <cassert>
#include <cmath>
#include <cstddef>
#include <cstdint>
#include <iostream>
#include <limits>
#include <string>
#include <type_traits>

#include "abi_asserts.cpp"
#include "hud_flick.h"

namespace {

SaFlickDetail makeDetail(
    uint64_t frameNumber,
    uint32_t playerIndex,
    SaFlickKind kind,
    SaFlickDirection direction,
    float ballSpeedChange,
    float setupDuration,
    float confidence) {
  SaFlickDetail detail{};
  detail.frame_number = frameNumber;
  detail.player_index = playerIndex;
  detail.kind = kind;
  detail.direction = direction;
  detail.ball_speed_change = ballSpeedChange;
  detail.setup_duration = setupDuration;
  detail.confidence = confidence;
  return detail;
}

void testFormatting() {
  const auto reverseLeft = hud_flick::metricsFromDetail(
      makeDetail(4630, 0, SaFlickKindReverse, SaFlickDirectionLeft, 868.4f, 1.37f, 0.81f));
  assert(hud_flick::formatLabel(reverseLeft) == "REVERSE FLICK");
  assert(hud_flick::formatTitleLabel(reverseLeft) == "Reverse flick");
  assert(hud_flick::formatDetail(reverseLeft) == "LEFT \xC2\xB7 +868uu/s \xC2\xB7 1.4s");
  assert(hud_flick::formatTagDetail(reverseLeft) == "LEFT \xC2\xB7 +868uu/s");

  const auto forwardCenter = hud_flick::metricsFromDetail(
      makeDetail(1200, 1, SaFlickKindForward, SaFlickDirectionCenter, 740.6f, 0.52f, 0.72f));
  assert(hud_flick::formatLabel(forwardCenter) == "FORWARD FLICK");
  assert(hud_flick::formatTitleLabel(forwardCenter) == "Forward flick");
  assert(hud_flick::formatDetail(forwardCenter) == "+741uu/s \xC2\xB7 0.5s");
  assert(hud_flick::formatTagDetail(forwardCenter) == "+741uu/s");

  const auto sideRight = hud_flick::metricsFromDetail(
      makeDetail(2400, 2, SaFlickKindSide, SaFlickDirectionRight, 1118.5f, 0.0f, 0.77f));
  assert(hud_flick::formatLabel(sideRight) == "SIDE FLICK");
  assert(hud_flick::formatTitleLabel(sideRight) == "Side flick");
  assert(hud_flick::formatDetail(sideRight) == "RIGHT \xC2\xB7 +1119uu/s");
  assert(hud_flick::formatTagDetail(sideRight) == "RIGHT \xC2\xB7 +1119uu/s");

  const auto mustyCenter = hud_flick::metricsFromDetail(
      makeDetail(5709, 0, SaFlickKindMusty, SaFlickDirectionCenter, 916.2f, 2.38f, 0.81f));
  assert(hud_flick::formatLabel(mustyCenter) == "MUSTY FLICK");
  assert(hud_flick::formatTitleLabel(mustyCenter) == "Musty flick");
  assert(hud_flick::formatDetail(mustyCenter) == "+916uu/s \xC2\xB7 2.4s");
  assert(hud_flick::formatTagDetail(mustyCenter) == "+916uu/s");

  const auto breeziRight = hud_flick::metricsFromDetail(
      makeDetail(5025, 1, SaFlickKindBreezi, SaFlickDirectionRight, 818.0f, 1.67f, 0.74f));
  assert(hud_flick::formatLabel(breeziRight) == "BREEZI FLICK");
  assert(hud_flick::formatTitleLabel(breeziRight) == "Breezi flick");
  assert(hud_flick::formatDetail(breeziRight) == "RIGHT \xC2\xB7 +818uu/s \xC2\xB7 1.7s");
  assert(hud_flick::formatTagDetail(breeziRight) == "RIGHT \xC2\xB7 +818uu/s");

  const auto otherNonFinite = hud_flick::metricsFromDetail(makeDetail(
      3000,
      3,
      SaFlickKindOther,
      SaFlickDirectionCenter,
      std::numeric_limits<float>::quiet_NaN(),
      -1.0f,
      2.5f));
  assert(hud_flick::formatLabel(otherNonFinite) == "FLICK");
  assert(hud_flick::formatTitleLabel(otherNonFinite) == "Flick");
  assert(hud_flick::formatDetail(otherNonFinite).empty());
  assert(hud_flick::formatTagDetail(otherNonFinite).empty());
  assert(otherNonFinite.ballSpeedChange == 0.0f);
  assert(otherNonFinite.setupDuration == 0.0f);
  assert(otherNonFinite.confidence == 1.0f);
}

} // namespace

int main() {
  testFormatting();
  std::cout << "hud_flick_tests passed\n";
  return 0;
}
