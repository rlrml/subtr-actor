// Included by SubtrActorPlugin.cpp; shares the plugin translation unit.
//
// Game-thread half of the passive HUD. It turns time-indexed events into a
// HudFrame each rendered frame; hud_render.cpp draws that frame on the render
// thread. The frame is a pure function of the event list and the current
// playback time, so pausing, slow motion, and seeking need no bookkeeping.
namespace {
constexpr float HUD_ENTER_SECONDS = 0.22f;
constexpr float HUD_EXIT_SECONDS = 0.45f;
constexpr float HUD_GOAL_TAG_WINDOW_SECONDS = 0.15f;
constexpr float HUD_SPAN_MIN_SECONDS = 0.05f;
constexpr float HUD_WORLD_TAG_HOLD_SECONDS = 1.6f;
constexpr float HUD_WORLD_TAG_HEIGHT = 135.0f;
constexpr float HUD_OWN_CAR_TAG_HEIGHT = 55.0f;
constexpr float HUD_EVENT_LOOKBACK_SECONDS = 90.0f;
constexpr size_t HUD_TIMELINE_MAX_MARKS_PER_LANE = 400;
constexpr float HUD_CALLOUT_HOLD_SECONDS = 2.6f;
constexpr auto HUD_FONT_SETTLE = std::chrono::milliseconds(500);

bool hudGoalTagKind(SaMechanicKind kind) {
  switch (kind) {
  case SaMechanicKindAerialGoal:
  case SaMechanicKindHighAerialGoal:
  case SaMechanicKindLongDistanceGoal:
  case SaMechanicKindOwnHalfGoal:
  case SaMechanicKindEmptyNetGoal:
  case SaMechanicKindCounterAttackGoal:
  case SaMechanicKindFlickGoal:
  case SaMechanicKindDoubleTapGoal:
  case SaMechanicKindOneTimerGoal:
  case SaMechanicKindAirDribbleGoal:
  case SaMechanicKindFlipResetGoal:
  case SaMechanicKindHalfVolleyGoal:
  case SaMechanicKindPinchGoal:
  case SaMechanicKindPassingGoal:
  case SaMechanicKindBumpGoal:
  case SaMechanicKindDemoGoal:
  case SaMechanicKindCeilingShotGoal:
  case SaMechanicKindSustainedPressureGoal:
  case SaMechanicKindKickoffGoal:
  case SaMechanicKindFlipIntoBallGoal:
    return true;
  default:
    return false;
  }
}

// Events that describe a scoreboard outcome rather than something a car is
// doing, so a label floating over the car adds nothing.
bool hudKindHasWorldTag(SaMechanicKind kind) {
  switch (kind) {
  case SaMechanicKindGoal:
  case SaMechanicKindAssist:
  case SaMechanicKindShot:
  case SaMechanicKindDeath:
    return false;
  default:
    return !hudGoalTagKind(kind);
  }
}

std::string hudUpper(std::string text) {
  std::transform(text.begin(), text.end(), text.begin(), [](unsigned char character) {
    return static_cast<char>(std::toupper(character));
  });
  return text;
}

std::string hudLabel(SaMechanicKind kind) {
  return hudUpper(mechanicLabel(kind));
}

std::string hudGoalTagLabel(SaMechanicKind kind) {
  std::string label = hudLabel(kind);
  constexpr std::string_view suffix = " GOAL";
  if (label.size() > suffix.size() && label.ends_with(suffix)) {
    label.resize(label.size() - suffix.size());
  }
  return label;
}

// Spans whose length is the interesting part: they are shown from their
// start with a running clock. A flip reset's span runs from the reset to the
// touch that uses it.
bool hudKindHasTimer(SaMechanicKind kind) {
  switch (kind) {
  case SaMechanicKindBallCarry:
  case SaMechanicKindAirDribble:
  case SaMechanicKindFlipReset:
    return true;
  default:
    return false;
  }
}

bool hudIsSpan(SaMechanicKind kind, float start, float end) {
  // A used flip reset is a span however soon it was used.
  return kind == SaMechanicKindFlipReset ? end > start : end - start > HUD_SPAN_MIN_SECONDS;
}

bool hudShownIsSpan(const SubtrActorPlugin::HudEvent &event) {
  return hudIsSpan(event.kind, event.shownStart, event.shownEnd);
}

bool hudMatchIsSpan(const SubtrActorPlugin::HudEvent &event) {
  return hudIsSpan(event.kind, event.start_time, event.end_time);
}

// Every other span stream (flick, double tap, pass, ceiling shot, ...) covers
// the setup and ends at the moment the mechanic is actually achieved, so it
// is placed at its end. So is a flip reset's use.
void hudPlaceAtEnd(SaReplayAnnotation &event) {
  if (!hudKindHasTimer(event.kind)) {
    event.start_time = event.end_time;
    event.start_frame = event.end_frame;
  }
}

std::vector<SubtrActorPlugin::HudEvent>
hudReplayEvents(const std::vector<SaReplayAnnotation> &annotations) {
  std::vector<SubtrActorPlugin::HudEvent> events;
  events.reserve(annotations.size());
  for (const SaReplayAnnotation &annotation : annotations) {
    SubtrActorPlugin::HudEvent event{annotation};
    hudPlaceAtEnd(event);
    event.shownStart = event.start_time;
    event.shownEnd = event.end_time;
    events.push_back(event);
  }
  std::stable_sort(
      events.begin(),
      events.end(),
      [](const SubtrActorPlugin::HudEvent &left, const SubtrActorPlugin::HudEvent &right) {
        return left.shownStart < right.shownStart;
      });
  return events;
}

float hudEaseOut(float value) {
  const float inverse = 1.0f - std::clamp(value, 0.0f, 1.0f);
  return 1.0f - inverse * inverse * inverse;
}

float hudEaseIn(float value) {
  const float clamped = std::clamp(value, 0.0f, 1.0f);
  return clamped * clamped * clamped;
}

std::string hudDurationText(float seconds) {
  return std::format("{:.1f}s", std::max(0.0f, seconds));
}

std::string hudSpanDetail(const SubtrActorPlugin::HudEvent &event, float now) {
  const std::string duration =
      hudDurationText(std::min(now, event.shownEnd) - event.shownStart);
  return event.kind == SaMechanicKindFlipReset && now >= event.shownEnd ? "USED " + duration
                                                                       : duration;
}

// Tags share their goal's match time and team, whenever each was published.
template <typename Iterator>
std::string hudGoalDetail(const SubtrActorPlugin::HudEvent &goal, Iterator begin, Iterator end) {
  std::string detail;
  for (auto tag = begin; tag != end; ++tag) {
    if (hudGoalTagKind(tag->kind) && tag->is_team_0 == goal.is_team_0 &&
        std::abs(tag->start_time - goal.start_time) <= HUD_GOAL_TAG_WINDOW_SECONDS) {
      if (!detail.empty()) {
        detail += "  \xC2\xB7  ";
      }
      detail += hudGoalTagLabel(tag->kind);
    }
  }
  return detail;
}

enum class HudStatMetric {
  // Events of the kind that have started.
  Count,
  TotalSeconds,
  LongestSeconds,
  // The game's scoreboard points; live only.
  MatchScore,
};

struct HudStatRowSpec {
  const char *label;
  SaMechanicKind kind;
  HudStatMetric metric = HudStatMetric::Count;
  // Rows for rare outcomes are dropped while nobody has one.
  bool hideWhenEmpty = false;
};

using HudStatsPageData = SubtrActorPlugin::HudStatsPageData;

struct HudStatPageSpec {
  const char *title;
  std::vector<HudStatRowSpec> rows;
  HudStatsPageData data = HudStatsPageData::Events;
};

const std::vector<HudStatPageSpec> &hudStatPages() {
  static const std::vector<HudStatPageSpec> pages{
      {"MECHANICS",
       {
           {"Flip resets", SaMechanicKindFlipReset},
           {"Flip resets used", SaMechanicKindFlipResetUsed},
           {"Flicks", SaMechanicKindFlick},
           {"Double taps", SaMechanicKindDoubleTap},
           {"Pinches", SaMechanicKindPinch},
           {"Ceiling shots", SaMechanicKindCeilingShot},
           {"Wall aerials", SaMechanicKindWallAerial},
           {"Wall aerial shots", SaMechanicKindWallAerialShot},
           {"Speed flips", SaMechanicKindSpeedFlip},
           {"Half flips", SaMechanicKindHalfFlip},
           {"Wavedashes", SaMechanicKindWavedash},
       }},
      {"BALL CONTROL",
       {
           {"Ball carries", SaMechanicKindBallCarry},
           {"Carry time", SaMechanicKindBallCarry, HudStatMetric::TotalSeconds},
           {"Longest carry", SaMechanicKindBallCarry, HudStatMetric::LongestSeconds},
           {"Air dribbles", SaMechanicKindAirDribble},
           {"Air dribble time", SaMechanicKindAirDribble, HudStatMetric::TotalSeconds},
           {"Longest air dribble", SaMechanicKindAirDribble, HudStatMetric::LongestSeconds},
       }},
      {"FLICKS", {}, HudStatsPageData::Flicks},
      {"PINCHES", {}, HudStatsPageData::Pinches},
      {"TOUCHES", {}, HudStatsPageData::Touches},
      {"POSSESSION", {}, HudStatsPageData::Possession},
      {"POSITIONING", {}, HudStatsPageData::Positioning},
      {"PLAYMAKING",
       {
           {"Passes", SaMechanicKindPass},
           {"Centers", SaMechanicKindCenter},
           {"One-timers", SaMechanicKindOneTimer},
           {"Half volleys", SaMechanicKindHalfVolley},
           {"Backboard reads", SaMechanicKindBackboard},
           {"50/50s won", SaMechanicKindFiftyFifty},
           {"Whiffs", SaMechanicKindWhiff},
       }},
      {"PHYSICAL",
       {
           {"Bumps", SaMechanicKindBump},
           {"Demos", SaMechanicKindDemo},
           {"Demolished", SaMechanicKindDeath},
       }},
      {"BOOST", {{"Boost pickups", SaMechanicKindBoostPickup}}, HudStatsPageData::Boost},
      {"SCORING",
       {
           {"Score", SaMechanicKindGoal, HudStatMetric::MatchScore, true},
           {"Goals", SaMechanicKindGoal},
           {"Assists", SaMechanicKindAssist},
           {"Saves", SaMechanicKindSave},
           {"Shots", SaMechanicKindShot},
           {"Aerial goals", SaMechanicKindAerialGoal, HudStatMetric::Count, true},
           {"High aerial goals", SaMechanicKindHighAerialGoal, HudStatMetric::Count, true},
           {"Long distance goals", SaMechanicKindLongDistanceGoal, HudStatMetric::Count, true},
           {"Own half goals", SaMechanicKindOwnHalfGoal, HudStatMetric::Count, true},
           {"Empty net goals", SaMechanicKindEmptyNetGoal, HudStatMetric::Count, true},
           {"Counter attack goals", SaMechanicKindCounterAttackGoal, HudStatMetric::Count, true},
           {"Sustained pressure goals",
            SaMechanicKindSustainedPressureGoal,
            HudStatMetric::Count,
            true},
           {"Kickoff goals", SaMechanicKindKickoffGoal, HudStatMetric::Count, true},
           {"Passing goals", SaMechanicKindPassingGoal, HudStatMetric::Count, true},
           {"One-timer goals", SaMechanicKindOneTimerGoal, HudStatMetric::Count, true},
           {"Half volley goals", SaMechanicKindHalfVolleyGoal, HudStatMetric::Count, true},
           {"Pinch goals", SaMechanicKindPinchGoal, HudStatMetric::Count, true},
           {"Flick goals", SaMechanicKindFlickGoal, HudStatMetric::Count, true},
           {"Double tap goals", SaMechanicKindDoubleTapGoal, HudStatMetric::Count, true},
           {"Air dribble goals", SaMechanicKindAirDribbleGoal, HudStatMetric::Count, true},
           {"Flip reset goals", SaMechanicKindFlipResetGoal, HudStatMetric::Count, true},
           {"Ceiling shot goals", SaMechanicKindCeilingShotGoal, HudStatMetric::Count, true},
           {"Flip into ball goals", SaMechanicKindFlipIntoBallGoal, HudStatMetric::Count, true},
           {"Bump goals", SaMechanicKindBumpGoal, HudStatMetric::Count, true},
           {"Demo goals", SaMechanicKindDemoGoal, HudStatMetric::Count, true},
       }},
  };
  return pages;
}

size_t hudStatsPageCount() {
  return hudStatPages().size() + 1;
}
} // namespace

size_t SubtrActorPlugin::statsPanelScoringPage() const {
  const auto &pages = hudStatPages();
  const auto scoring = std::find_if(pages.begin(), pages.end(), [](const HudStatPageSpec &page) {
    return std::string_view(page.title) == "SCORING";
  });
  return scoring == pages.end() ? 0 : static_cast<size_t>(scoring - pages.begin());
}

float SubtrActorPlugin::hudLiveSeconds() const {
  return std::chrono::duration<float>(std::chrono::steady_clock::now() - hudClockOrigin).count();
}

std::optional<SubtrActorPlugin::HudClock> SubtrActorPlugin::hudNowSeconds() {
  if (hudEventsAreReplay) {
    if (!gameWrapper->IsInReplay()) {
      return std::nullopt;
    }
    ReplayServerWrapper replayServer = gameWrapper->GetGameEventAsReplay();
    if (replayServer.IsNull()) {
      return std::nullopt;
    }
    const float replayTime = replayServer.GetReplayTimeElapsed();
    return HudClock{replayTime, replayTime};
  }
  // The last sampled match time stops advancing when sampling stops at the
  // end of the match.
  return HudClock{hudLiveSeconds(), lastTime};
}

bool SubtrActorPlugin::hudKindEnabled(SaMechanicKind kind) {
  // Routing alone decides the passive HUD; the legacy overlay filters only
  // apply to the workbench windows.
  return hudGoalTagKind(kind) || hudRouteFor(kind) != HudRoute::Off;
}

void SubtrActorPlugin::setHudStatus(std::string text, bool busy, float holdSeconds) {
  hudStatusText = std::move(text);
  hudStatusBusy = busy;
  hudStatusHoldSeconds = holdSeconds;
  hudStatusSince = std::chrono::steady_clock::now();
}

void SubtrActorPlugin::appendLiveHudEvent(
    const SaReplayAnnotation &annotation, std::optional<float> arrivedNow) {
  if (hudEventsAreReplay) {
    return;
  }
  // Live events arrive once they are detected, i.e. at their end. The feed
  // shows them ending on arrival, keeping the duration of timed spans; the
  // stats panel and timeline keep their match times.
  const float now = arrivedNow.value_or(hudLiveSeconds());
  if (annotation.kind == SaMechanicKindFlipResetUsed) {
    completeLiveFlipReset(annotation, now);
  }
  if (annotation.kind == SaMechanicKindGoal) {
    expireLiveAirDribblePreview();
  }
  HudEvent event{annotation};
  hudPlaceAtEnd(event);
  event.shownEnd = now;
  event.arrivedAt = now;
  event.arrivalOrder = nextHudEventArrivalOrder++;
  event.shownStart = hudKindHasTimer(event.kind)
                         ? now - std::max(0.0f, event.end_time - event.start_time)
                         : now;
  if (annotation.kind == SaMechanicKindAirDribble) {
    const hud_air_dribble::CompletedHandoffResult handoff =
        liveAirDribblePreview.onCompleted(annotation.start_frame, annotation.player_index);
    const bool freeplay = gameWrapper && gameWrapper->IsInFreeplay();
    const bool metricsFreeplay =
        handoff.fallbackMetrics ? handoff.fallbackMetrics->freeplay : freeplay;
    SaAirDribbleSnapshot completed{};
    if (engine && readCompletedAirDribble &&
        readCompletedAirDribble(engine, annotation.start_frame, &completed) != 0) {
      event.airDribble = hud_air_dribble::metricsFromSnapshot(completed, metricsFreeplay);
    } else if (handoff.fallbackMetrics) {
      event.airDribble = handoff.fallbackMetrics;
    }
    if (handoff.handoffShownStart) {
      event.shownStart = std::max(
          now - HUD_EVENT_LOOKBACK_SECONDS,
          std::min(event.shownStart, *handoff.handoffShownStart));
    }
  } else if (annotation.kind == SaMechanicKindFlick) {
    SaFlickDetail detail{};
    if (engine && readFlickDetail &&
        readFlickDetail(engine, annotation.end_frame, annotation.player_index, &detail) != 0) {
      event.flick = hud_flick::metricsFromDetail(detail);
    }
  }
  hudEvents.insert(
      std::upper_bound(
          hudEvents.begin(),
          hudEvents.end(),
          event.shownStart,
          [](float time, const HudEvent &other) { return time < other.shownStart; }),
      event);
}

void SubtrActorPlugin::refreshLiveAirDribblePreview(float now) {
  if (hudEventsAreReplay || !engine || !readActiveAirDribble || liveEngineUnusable ||
      liveMatchEnded || liveMatchFinished || goalReplayActive ||
      (gameWrapper && gameWrapper->IsInReplay()) || (clientSampling() && !clientMechanics)) {
    liveAirDribblePreview.active.reset();
    return;
  }
  SaAirDribbleSnapshot snapshot{};
  if (readActiveAirDribble(engine, &snapshot) != 0) {
    liveAirDribblePreview.update(snapshot, gameWrapper && gameWrapper->IsInFreeplay(), now);
  } else {
    liveAirDribblePreview.update(std::nullopt, false, now);
  }
}

void SubtrActorPlugin::expireLiveAirDribblePreview() {
  liveAirDribblePreview.expire();
}

void SubtrActorPlugin::clearLiveAirDribblePreview() {
  liveAirDribblePreview.clear();
}

bool SubtrActorPlugin::liveAirDribblePreviewVisible(LiveMode mode) {
  const bool liveSessionActive =
      liveProcessingEnabled() && mode != LiveMode::None && mode != LiveMode::Waiting &&
      mode == activeMode && !liveEngineUnusable && !liveMatchEnded && !liveMatchFinished &&
      !goalReplayActive && (!clientSampling() || clientMechanics);
  return liveAirDribblePreview.isVisible(
      hudEventsAreReplay || gameWrapper->IsInReplay(),
      liveSessionActive,
      gameWrapper->IsInFreeplay());
}

void SubtrActorPlugin::completeLiveFlipReset(const SaReplayAnnotation &used, float now) {
  const auto reset = std::find_if(hudEvents.rbegin(), hudEvents.rend(), [&](const HudEvent &event) {
    return event.kind == SaMechanicKindFlipReset && event.player_index == used.player_index &&
           event.start_frame == used.start_frame;
  });
  if (reset == hudEvents.rend()) {
    return;
  }
  reset->end_frame = used.end_frame;
  reset->end_time = used.end_time;
  // Still on screen: show how long it was held. A reset that has already
  // left the screen is not announced again.
  const float hold = std::max(overlayMessageSeconds(), HUD_CALLOUT_HOLD_SECONDS);
  if (now < reset->shownEnd + hold) {
    reset->shownEnd =
        std::max(reset->shownEnd, reset->shownStart + (reset->end_time - reset->start_time));
  }
}

void SubtrActorPlugin::startReplayAnnotationJob(const std::string &replayPath) {
  // Replay analysis takes seconds; run it off the game thread so playback
  // never freezes while it works.
  const ReplayAnnotationsCreate create = replayAnnotationsCreate;
  replayAnnotationJob = ReplayAnnotationJob{
      replayPath,
      std::async(std::launch::async, [create, replayPath]() { return create(replayPath.c_str()); }),
  };
  setHudStatus("ANALYZING REPLAY", true, 0.0f);
}

void SubtrActorPlugin::finishReplayAnnotationJob() {
  if (!replayAnnotationJob ||
      replayAnnotationJob->result.wait_for(std::chrono::seconds(0)) != std::future_status::ready) {
    return;
  }
  SaReplayAnnotations *result = replayAnnotationJob->result.get();
  const std::string jobPath = std::move(replayAnnotationJob->path);
  replayAnnotationJob.reset();

  if (!result) {
    replayAnnotationLoadFailed = true;
    setHudStatus("REPLAY ANALYSIS FAILED", false, 6.0f);
    cvarManager->log(
        std::format("subtr-actor: failed to process replay annotations for {}", jobPath));
    return;
  }

  replayAnnotations = result;
  replayAnnotationLoadFailed = false;
  const size_t annotationCount = replayAnnotationCount(replayAnnotations);
  std::vector<SaReplayAnnotation> annotations(annotationCount);
  annotations.resize(
      writeReplayAnnotations(replayAnnotations, annotations.data(), annotations.size()));
  hudEvents = hudReplayEvents(annotations);
  if (readReplayFlickDetail) {
    for (HudEvent &event : hudEvents) {
      if (event.kind != SaMechanicKindFlick) {
        continue;
      }
      SaFlickDetail detail{};
      if (readReplayFlickDetail(replayAnnotations, event.end_frame, event.player_index, &detail) !=
          0) {
        event.flick = hud_flick::metricsFromDetail(detail);
      }
    }
  }
  hudEventsAreReplay = true;
  clearLiveAirDribblePreview();

  const size_t shownCount = static_cast<size_t>(std::count_if(
      hudEvents.begin(),
      hudEvents.end(),
      [this](const HudEvent &event) {
        return !hudGoalTagKind(event.kind) && hudKindEnabled(event.kind);
      }));
  setHudStatus(std::format("{} EVENTS", shownCount), false, 4.0f);
  cvarManager->log(std::format(
      "subtr-actor: loaded {} replay annotations from normal replay processor for {}",
      annotationCount,
      jobPath));
}

void SubtrActorPlugin::reapAbandonedReplayAnnotationJobs(bool wait) {
  std::erase_if(abandonedReplayAnnotationJobs, [this, wait](ReplayAnnotationJob &job) {
    if (!wait &&
        job.result.wait_for(std::chrono::seconds(0)) != std::future_status::ready) {
      return false;
    }
    if (SaReplayAnnotations *result = job.result.get(); result && replayAnnotationsDestroy) {
      replayAnnotationsDestroy(result);
    }
    return true;
  });
  std::erase_if(abandonedReplayStatsJobs, [this, wait](ReplayStatsJob &job) {
    if (!wait &&
        job.result.wait_for(std::chrono::seconds(0)) != std::future_status::ready) {
      return false;
    }
    if (SaReplayStats *result = job.result.get(); result && replayStatsDestroy) {
      replayStatsDestroy(result);
    }
    return true;
  });
}

void SubtrActorPlugin::tickReplayStatsJob() {
  if (replayStats || replayStatsLoadFailed || replayAnnotationPath.empty()) {
    return;
  }
  if (!replayStatsJob) {
    const auto create = replayStatsCreate;
    const std::string path = replayAnnotationPath;
    replayStatsJob = ReplayStatsJob{
        path,
        std::async(std::launch::async, [create, path]() { return create(path.c_str()); }),
    };
    return;
  }
  if (replayStatsJob->result.wait_for(std::chrono::seconds(0)) != std::future_status::ready) {
    return;
  }
  replayStats = replayStatsJob->result.get();
  replayStatsLoadFailed = replayStats == nullptr;
  if (replayStatsLoadFailed) {
    cvarManager->log(
        std::format("subtr-actor: failed to process replay stats for {}", replayStatsJob->path));
  }
  replayStatsJob.reset();
}

void SubtrActorPlugin::ensureHudMenuOpen() {
  // ImGui only renders plugin windows that are "open"; the HUD is a passive
  // (non-blocking) window, so keep it open while the overlay is enabled.
  if (hudMenuOpen || !cvarBool("subtr_actor_overlay_enabled", true)) {
    return;
  }
  const auto now = std::chrono::steady_clock::now();
  if (now < nextHudMenuOpenAttempt) {
    return;
  }
  nextHudMenuOpenAttempt = now + std::chrono::seconds(2);
  cvarManager->executeCommand("openmenu " + GetMenuName(), false);
}

void SubtrActorPlugin::ensureHudFonts(HudFrame &frame, float pixelScale) {
  // Loaded fonts stay in BakkesMod's shared atlas until the game exits, so a
  // size is loaded only once it stops changing: dragging the scale slider or
  // resizing the window would otherwise load every size it passes through.
  const int wantedPixels = std::clamp(static_cast<int>(std::lround(23.0f * pixelScale)), 12, 80);
  const auto now = std::chrono::steady_clock::now();
  if (wantedPixels != hudFontPendingPixels) {
    hudFontPendingPixels = wantedPixels;
    hudFontPendingSince = now;
  }
  const bool settled = now - hudFontPendingSince >= HUD_FONT_SETTLE;
  const int labelPixels =
      hudFontPixelHeight == 0 || settled ? wantedPixels : hudFontPixelHeight;
  frame.labelFont = std::format("subtr-actor-label-{}", labelPixels);
  frame.nameFont = std::format("subtr-actor-name-{}", labelPixels);
  frame.smallFont = std::format("subtr-actor-small-{}", labelPixels);
  frame.valueFont = std::format("subtr-actor-value-{}", labelPixels);
  frame.monoFont = std::format("subtr-actor-mono-{}", labelPixels);
  frame.calloutFont = std::format("subtr-actor-callout-{}", labelPixels);
  frame.calloutSubFont = std::format("subtr-actor-callout-sub-{}", labelPixels);
  if (hudFontPixelHeight == labelPixels) {
    return;
  }
  hudFontPixelHeight = labelPixels;
  GuiManagerWrapper gui = gameWrapper->GetGUIManager();
  gui.LoadFont(frame.labelFont, "subtr-actor/BarlowCondensed-SemiBoldItalic.ttf", labelPixels);
  gui.LoadFont(
      frame.nameFont,
      "subtr-actor/BarlowCondensed-Medium.ttf",
      static_cast<int>(std::lround(static_cast<float>(labelPixels) * 0.78f)));
  gui.LoadFont(frame.valueFont, "subtr-actor/BarlowCondensed-SemiBold.ttf", labelPixels);
  // Floors keep the smallest text legible at 720p.
  gui.LoadFont(
      frame.smallFont,
      "subtr-actor/BarlowCondensed-SemiBold.ttf",
      std::max(11, static_cast<int>(std::lround(static_cast<float>(labelPixels) * 0.65f))));
  gui.LoadFont(
      frame.monoFont,
      "subtr-actor/JetBrainsMono-Medium.ttf",
      std::max(11, static_cast<int>(std::lround(static_cast<float>(labelPixels) * 0.60f))));
  gui.LoadFont(
      frame.calloutFont,
      "subtr-actor/BarlowCondensed-SemiBoldItalic.ttf",
      static_cast<int>(std::lround(static_cast<float>(labelPixels) * 60.0f / 23.0f)));
  gui.LoadFont(
      frame.calloutSubFont,
      "subtr-actor/BarlowCondensed-Medium.ttf",
      static_cast<int>(std::lround(static_cast<float>(labelPixels) * 21.0f / 23.0f)));
}

void SubtrActorPlugin::publishHudFrame(HudFrame frame) {
  std::lock_guard lock(hudMutex);
  hudFrame = std::move(frame);
  hudFramePublishedAt = std::chrono::steady_clock::now();
}

void SubtrActorPlugin::buildHudToasts(
    HudFrame &frame, float now, bool showAirDribblePreview, const HudEvent *highlight) {
  const float holdSeconds = overlayMessageSeconds();
  std::optional<size_t> highlightIndex;

  const auto windowBegin = std::lower_bound(
      hudEvents.begin(),
      hudEvents.end(),
      now - HUD_EVENT_LOOKBACK_SECONDS,
      [](const HudEvent &event, float time) { return event.shownStart < time; });
  const auto windowEnd = std::upper_bound(
      windowBegin,
      hudEvents.end(),
      now,
      [](float time, const HudEvent &event) { return time < event.shownStart; });

  for (auto event = windowBegin; event != windowEnd; ++event) {
    if (hudGoalTagKind(event->kind) || !hudKindEnabled(event->kind)) {
      continue;
    }
    const float eventHold = hudRouteFor(event->kind) == HudRoute::Callout
                                ? std::max(holdSeconds, HUD_CALLOUT_HOLD_SECONDS)
                                : holdSeconds;
    const float visibleUntil = event->shownEnd + eventHold;
    if (now >= visibleUntil) {
      continue;
    }

    HudToast toast;
    toast.label = event->flick ? hud_flick::formatLabel(*event->flick) : hudLabel(event->kind);
    toast.player = playerLabel(event->player_index, event->is_team_0);
    toast.isTeam0 = event->is_team_0 != 0;
    toast.enter = hudEaseOut((now - event->shownStart) / HUD_ENTER_SECONDS);
    toast.presence =
        toast.enter * (1.0f - hudEaseIn(1.0f - (visibleUntil - now) / HUD_EXIT_SECONDS));

    if (event->airDribble) {
      toast.span = true;
      toast.live = false;
      toast.detail = hud_air_dribble::formatDetail(*event->airDribble);
    } else if (event->flick) {
      toast.detail = hud_flick::formatDetail(*event->flick);
    } else if (hudShownIsSpan(*event)) {
      toast.span = true;
      toast.live = now < event->shownEnd;
      toast.detail = hudSpanDetail(*event, now);
    } else if (event->kind == SaMechanicKindGoal) {
      toast.detail = hudGoalDetail(*event, windowBegin, windowEnd);
    }
    if (&*event == highlight) {
      highlightIndex = frame.toasts.size();
    }
    frame.toasts.push_back(std::move(toast));
  }

  if (showAirDribblePreview && liveAirDribblePreview.active &&
      hudKindEnabled(SaMechanicKindAirDribble)) {
    const hud_air_dribble::ActivePreview &preview = *liveAirDribblePreview.active;
    HudToast toast;
    toast.label = hudLabel(SaMechanicKindAirDribble);
    toast.player = playerLabel(preview.snapshot.player_index, preview.snapshot.is_team_0);
    toast.isTeam0 = preview.snapshot.is_team_0 != 0;
    toast.enter = hudEaseOut((now - preview.shownStart) / HUD_ENTER_SECONDS);
    toast.presence = toast.enter;
    toast.span = true;
    toast.live = true;
    toast.detail = hud_air_dribble::formatDetail(
        hud_air_dribble::metricsFromSnapshot(preview.snapshot, preview.freeplay));
    frame.toasts.push_back(std::move(toast));
  }

  const size_t maxToasts = static_cast<size_t>(overlayMaxMessages());
  if (frame.toasts.size() > maxToasts) {
    const size_t overflow = frame.toasts.size() - maxToasts;
    auto firstKept = frame.toasts.begin() + overflow;
    if (highlightIndex && *highlightIndex < overflow) {
      // A timed highlight can finish after its feed slot would be trimmed.
      auto highlighted = frame.toasts.begin() + *highlightIndex;
      std::rotate(highlighted, highlighted + 1, firstKept + 1);
    }
    frame.toasts.erase(frame.toasts.begin(), firstKept);
  }
}

const SubtrActorPlugin::HudEvent *SubtrActorPlugin::buildHudCallout(
    HudFrame &frame, float now, bool showAirDribblePreview) {
  const auto windowBegin = std::lower_bound(
      hudEvents.begin(),
      hudEvents.end(),
      now - HUD_EVENT_LOOKBACK_SECONDS,
      [](const HudEvent &event, float time) { return event.shownStart < time; });
  const auto windowEnd = std::upper_bound(
      windowBegin,
      hudEvents.end(),
      now,
      [](float time, const HudEvent &event) { return time < event.shownStart; });

  const hud_air_dribble::ActivePreview *activePreview =
      showAirDribblePreview && liveAirDribblePreview.active &&
              hudRouteFor(SaMechanicKindAirDribble) == HudRoute::Callout
          ? &*liveAirDribblePreview.active
          : nullptr;
  const auto selection = hud_air_dribble::selectCallout(
      windowBegin,
      windowEnd,
      hudEventsAreReplay,
      now,
      HUD_CALLOUT_HOLD_SECONDS,
      [this](const HudEvent &event) {
        return !hudGoalTagKind(event.kind) && hudRouteFor(event.kind) == HudRoute::Callout &&
               hudKindEnabled(event.kind);
      },
      activePreview);

  if (selection.source == hud_air_dribble::CalloutSource::ActiveAirDribblePreview &&
      activePreview != nullptr) {
    HudCallout &callout = frame.callout;
    callout.visible = true;
    callout.label = hudLabel(SaMechanicKindAirDribble);
    callout.player =
        playerLabel(activePreview->snapshot.player_index, activePreview->snapshot.is_team_0);
    callout.isTeam0 = activePreview->snapshot.is_team_0 != 0;
    callout.enter = hudEaseOut((now - activePreview->shownStart) / HUD_ENTER_SECONDS);
    callout.presence = callout.enter;
    callout.live = true;
    callout.rule = hud_air_dribble::previewCalloutRule(activePreview->snapshot);
    callout.detail = hud_air_dribble::formatDetail(
        hud_air_dribble::metricsFromSnapshot(activePreview->snapshot, activePreview->freeplay));
    return nullptr;
  }

  if (selection.source != hud_air_dribble::CalloutSource::Event) {
    return nullptr;
  }

  const HudEvent &event = *selection.event;
  const float visibleUntil = event.shownEnd + HUD_CALLOUT_HOLD_SECONDS;
  HudCallout &callout = frame.callout;
  callout.visible = true;
  callout.label = event.flick ? hud_flick::formatLabel(*event.flick) : hudLabel(event.kind);
  callout.player = playerLabel(event.player_index, event.is_team_0);
  callout.isTeam0 = event.is_team_0 != 0;
  callout.enter = hudEaseOut((now - event.shownStart) / HUD_ENTER_SECONDS);
  callout.presence =
      callout.enter * (1.0f - hudEaseIn(1.0f - (visibleUntil - now) / HUD_EXIT_SECONDS));
  callout.live = hudKindHasTimer(event.kind) && now < event.shownEnd;
  // While a timed span runs the rule fills with it; afterwards it drains
  // over the hold.
  callout.rule = callout.live ? (now - event.shownStart) /
                                    std::max(event.shownEnd - event.shownStart, 0.001f)
                              : (visibleUntil - now) / HUD_CALLOUT_HOLD_SECONDS;
  callout.rule = std::clamp(callout.rule, 0.0f, 1.0f);
  if (event.airDribble) {
    callout.detail = hud_air_dribble::formatDetail(*event.airDribble);
  } else if (event.flick) {
    callout.detail = hud_flick::formatDetail(*event.flick);
  } else if (hudShownIsSpan(event)) {
    callout.detail = hudSpanDetail(event, now);
  } else if (event.kind == SaMechanicKindGoal) {
    callout.detail = hudGoalDetail(event, windowBegin, windowEnd);
  }
  return &event;
}

void SubtrActorPlugin::buildHudWorldTags(
    HudFrame &frame, float now, CanvasWrapper canvas, bool showAirDribblePreview) {
  if (!cvarBool("subtr_actor_hud_world_tags", true)) {
    return;
  }

  ServerWrapper server = gameWrapper->IsInReplay()
                             ? static_cast<ServerWrapper>(gameWrapper->GetGameEventAsReplay())
                             : liveMatch().game;
  if (server.IsNull()) {
    return;
  }

  std::unordered_map<std::string, Vector> carLocations;
  ArrayWrapper<CarWrapper> cars = server.GetCars();
  const int carCount = cars.IsNull() ? 0 : cars.Count();
  for (int index = 0; index < carCount; index += 1) {
    CarWrapper car = cars.Get(index);
    if (car.IsNull()) {
      continue;
    }
    PriWrapper pri = car.GetPRI();
    if (pri.IsNull()) {
      continue;
    }
    carLocations[pri.GetPlayerName().ToString()] = car.GetLocation();
  }
  if (carLocations.empty()) {
    return;
  }
  std::string ownCarPlayer;
  if (!gameWrapper->IsInReplay()) {
    CarWrapper localCar = gameWrapper->GetLocalCar();
    if (!localCar.IsNull()) {
      PriWrapper localPri = localCar.GetPRI();
      if (!localPri.IsNull()) {
        ownCarPlayer = localPri.GetPlayerName().ToString();
      }
    }
  }

  CameraWrapper camera = gameWrapper->GetCamera();
  const bool hasCamera = !camera.IsNull();
  Vector cameraLocation{};
  Vector cameraForward{1.0f, 0.0f, 0.0f};
  if (hasCamera) {
    cameraLocation = camera.GetLocation();
    const Rotator rotation = camera.GetRotation();
    constexpr float unrealToRadians = 3.14159265358979f / 32768.0f;
    const float pitch = static_cast<float>(rotation.Pitch) * unrealToRadians;
    const float yaw = static_cast<float>(rotation.Yaw) * unrealToRadians;
    cameraForward = Vector{
        std::cos(pitch) * std::cos(yaw),
        std::cos(pitch) * std::sin(yaw),
        std::sin(pitch),
    };
  }

  const Vector2 canvasSize = canvas.GetSize();
  std::unordered_map<std::string, int> tagsPerCar;
  auto pushWorldTag = [&](const std::string &player,
                          bool isTeam0,
                          std::string label,
                          std::string detail,
                          bool span,
                          bool live,
                          float alpha) {
    const auto location = carLocations.find(player);
    if (location == carLocations.end()) {
      return;
    }
    Vector anchor = location->second;
    if (hasCamera) {
      const Vector toCar = anchor - cameraLocation;
      if (toCar.X * cameraForward.X + toCar.Y * cameraForward.Y + toCar.Z * cameraForward.Z <
          50.0f) {
        return;
      }
    }
    // The camera sits right behind the viewer's own car, where the usual
    // height would project far above it.
    const bool ownCar = player == ownCarPlayer;
    anchor.Z += ownCar ? HUD_OWN_CAR_TAG_HEIGHT : HUD_WORLD_TAG_HEIGHT;
    const Vector2F projected = canvas.ProjectF(anchor);
    if (projected.X < 0.0f || projected.Y < 0.0f ||
        projected.X > static_cast<float>(canvasSize.X) ||
        projected.Y > static_cast<float>(canvasSize.Y)) {
      return;
    }

    HudWorldTag tag;
    tag.ownCar = ownCar;
    tag.label = std::move(label);
    tag.detail = std::move(detail);
    tag.isTeam0 = isTeam0;
    tag.span = span;
    tag.live = live;
    tag.stack = tagsPerCar[player]++;
    tag.x = projected.X / static_cast<float>(canvasSize.X);
    tag.y = projected.Y / static_cast<float>(canvasSize.Y);
    tag.alpha = std::clamp(alpha, 0.0f, 1.0f);
    frame.tags.push_back(std::move(tag));
  };

  const auto windowBegin = std::lower_bound(
      hudEvents.begin(),
      hudEvents.end(),
      now - HUD_EVENT_LOOKBACK_SECONDS,
      [](const HudEvent &event, float time) { return event.shownStart < time; });
  for (auto event = windowBegin; event != hudEvents.end() && event->shownStart <= now; ++event) {
    if (!hudKindHasWorldTag(event->kind) || !hudKindEnabled(event->kind)) {
      continue;
    }
    const float visibleUntil = event->shownEnd + HUD_WORLD_TAG_HOLD_SECONDS;
    if (now >= visibleUntil) {
      continue;
    }
    const std::string player = playerLabel(event->player_index, event->is_team_0);
    const float enter = hudEaseOut((now - event->shownStart) / HUD_ENTER_SECONDS);
    const float alpha =
        enter * (1.0f - hudEaseIn(1.0f - (visibleUntil - now) / HUD_EXIT_SECONDS));
    std::string label = event->flick ? hud_flick::formatLabel(*event->flick) : hudLabel(event->kind);
    std::string detail;
    bool span = false;
    bool live = false;
    if (event->airDribble) {
      span = true;
      live = false;
      detail = hud_air_dribble::formatDetail(*event->airDribble);
    } else if (event->flick) {
      detail = hud_flick::formatTagDetail(*event->flick);
    } else if (hudShownIsSpan(*event)) {
      span = true;
      live = now < event->shownEnd;
      detail = hudSpanDetail(*event, now);
    }
    pushWorldTag(
        player,
        event->is_team_0 != 0,
        std::move(label),
        std::move(detail),
        span,
        live,
        alpha);
  }

  if (showAirDribblePreview && liveAirDribblePreview.active &&
      hudKindHasWorldTag(SaMechanicKindAirDribble) && hudKindEnabled(SaMechanicKindAirDribble)) {
    const hud_air_dribble::ActivePreview &preview = *liveAirDribblePreview.active;
    const std::string player =
        playerLabel(preview.snapshot.player_index, preview.snapshot.is_team_0);
    const float alpha = hudEaseOut((now - preview.shownStart) / HUD_ENTER_SECONDS);
    pushWorldTag(
        player,
        preview.snapshot.is_team_0 != 0,
        hudLabel(SaMechanicKindAirDribble),
        hud_air_dribble::formatDetail(
            hud_air_dribble::metricsFromSnapshot(preview.snapshot, preview.freeplay)),
        true,
        true,
        alpha);
  }
}

void SubtrActorPlugin::stepStatsPanelPage(int direction) {
  const int pageCount = static_cast<int>(hudStatsPageCount());
  statsPanelPage = static_cast<size_t>(
      (static_cast<int>(statsPanelPage) + direction % pageCount + pageCount) % pageCount);
}

std::optional<SaMechanicKind> SubtrActorPlugin::statsTimelineCursorKind() const {
  if (statsTimelineKeyKinds.empty()) {
    return std::nullopt;
  }
  if (statsTimelineCursor &&
      std::ranges::find(statsTimelineKeyKinds, *statsTimelineCursor) !=
          statsTimelineKeyKinds.end()) {
    return statsTimelineCursor;
  }
  return statsTimelineKeyKinds.front();
}

void SubtrActorPlugin::stepStatsTimelineCursor(int direction) {
  const std::optional<SaMechanicKind> current = statsTimelineCursorKind();
  if (!current) {
    return;
  }
  const int count = static_cast<int>(statsTimelineKeyKinds.size());
  const int index = static_cast<int>(
      std::ranges::find(statsTimelineKeyKinds, *current) - statsTimelineKeyKinds.begin());
  statsTimelineCursor =
      statsTimelineKeyKinds[static_cast<size_t>((index + direction % count + count) % count)];
}

void SubtrActorPlugin::toggleStatsTimelineCursor() {
  const std::optional<SaMechanicKind> kind = statsTimelineCursorKind();
  if (!kind) {
    return;
  }
  refreshHudRoutes();
  refreshHudTimelineEvents();
  setHudTimelineEvent(*kind, !hudTimelineShows(*kind));
}

void SubtrActorPlugin::handleStatsPanelKey(void *params) {
  if (!params) {
    return;
  }
  struct KeyPrefix {
    int32_t controller;
    int32_t nameIndex;
    int32_t nameNumber;
  };
  struct KeyEvent {
    KeyPrefix key;
    uint8_t type;
  };
  const auto &event = *static_cast<const KeyEvent *>(params);
  const auto key = gameWrapper->GetFNameByIndex(event.key.nameIndex);
  if (routeStatsKey(key, event.type)) {
    KeyPrefix consumed{event.key.controller, 0, 0};
    gameWrapper->OverrideParams(&consumed, sizeof(consumed));
  }
}

bool SubtrActorPlugin::statsScoreboardAvailable(ServerWrapper game) {
  return loaded && !liveMatchEnded && !liveEngineUnusable && liveProcessingEnabled() &&
      !game.IsNull() && !game.GetbMatchEnded() &&
      (game.HasAuthority() || game.GetMatchWinner().IsNull()) &&
      !gameWrapper->IsInFreeplay() && !gameWrapper->IsInCustomTraining() &&
      !workbenchRequested && gameWrapper->IsCursorVisible() == 0 &&
      cvarBool("subtr_actor_overlay_enabled", true) &&
      cvarBool("subtr_actor_stats_replace_scoreboard", true);
}

bool SubtrActorPlugin::statsScoreboardReplacing(ServerWrapper game) {
  return statsScoreboardGame && statsScoreboardGame == game.memory_address &&
      statsScoreboardAvailable(game);
}

SubtrActorPlugin::StatsPanelKeys SubtrActorPlugin::statsPanelSessionKeys(LiveMode mode) const {
  if (gameWrapper->IsInReplay() || mode == LiveMode::Host) {
    return StatsPanelKeys::All;
  }
  if (mode == LiveMode::Client || mode == LiveMode::SimulatedClient) {
    return liveMatchEnded ? StatsPanelKeys::PagingOnly : StatsPanelKeys::All;
  }
  return StatsPanelKeys::None;
}

SubtrActorPlugin::StatsPanelKeys SubtrActorPlugin::statsPanelKeysAccepted(bool open) {
  if (workbenchRequested || !cvarBool("subtr_actor_overlay_enabled", true)) {
    return StatsPanelKeys::None;
  }
  // 2: BakkesMod's console or menus (ImGui) own the keyboard.
  const int cursor = gameWrapper->IsCursorVisible();
  const StatsPanelKeys session = statsPanelSessionKeys(liveMatch().mode);
  if (session == StatsPanelKeys::None || cursor == 2 ||
      (imguiContext != 0 && ImGui::GetCurrentContext() && ImGui::GetIO().WantTextInput)) {
    return StatsPanelKeys::None;
  }
  const bool replay = gameWrapper->IsInReplay();
  if (!open && (liveMatchEnded || replay || !liveProcessingEnabled())) {
    return StatsPanelKeys::None;
  }
  // 1: a game menu. Let stats paging work while the game is paused.
  if (cursor == 1) {
    return StatsPanelKeys::PagingOnly;
  }
  return session;
}

bool SubtrActorPlugin::routeStatsKey(std::string_view key, unsigned type) {
  // Two input paths can report the same press; a press long after the recorded
  // one means its release was lost.
  constexpr auto duplicatePressWindow = std::chrono::milliseconds(100);
  const auto now = std::chrono::steady_clock::now();
  auto heldKey = statsPanelHeldKeys.find(key);
  if (heldKey != statsPanelHeldKeys.end() && type == 0 &&
      now - heldKey->second > duplicatePressWindow) {
    statsPanelHeldKeys.erase(heldKey);
    heldKey = statsPanelHeldKeys.end();
  }
  if (heldKey != statsPanelHeldKeys.end()) {
    if (type == 1) {
      statsPanelHeldKeys.erase(heldKey);
    }
    return true;
  }
  const bool keyboardPage = key == "PageUp" || key == "PageDown";
  if (type != 0) {
    return false;
  }
  const bool open =
      statsPanelOpen || (statsScoreboardGame && statsScoreboardReplacing(liveMatch().game));
  if (!open && !keyboardPage) {
    return false;
  }
  const StatsPanelKeys accepted = statsPanelKeysAccepted(open);
  if (accepted == StatsPanelKeys::None) {
    return false;
  }
  if (!open) {
    statsPanelOpen = true;
  } else if (key == "Escape" && statsPanelOpen && accepted == StatsPanelKeys::All &&
             !liveMatchEnded && !gameWrapper->IsInReplay()) {
    statsPanelOpen = false;
  } else if (key == "PageDown" || key == "XboxTypeS_DPad_Right") {
    stepStatsPanelPage(1);
  } else if (key == "PageUp" || key == "XboxTypeS_DPad_Left") {
    stepStatsPanelPage(-1);
  } else if (accepted != StatsPanelKeys::All || statsPanelPage != hudStatPages().size()) {
    return false;
  } else if (key == "Up" || key == "XboxTypeS_DPad_Up") {
    stepStatsTimelineCursor(-1);
  } else if (key == "Down" || key == "XboxTypeS_DPad_Down") {
    stepStatsTimelineCursor(1);
  } else if (key == "Enter" || key == "XboxTypeS_RightThumbStick") {
    toggleStatsTimelineCursor();
  } else {
    return false;
  }
  statsPanelHeldKeys.emplace(key, now);
  return true;
}

namespace {

UINT statsKeyDetachMessage() {
  static const UINT message = RegisterWindowMessageW(L"SubtrActorPlugin.DetachStatsKeys");
  return message;
}

// A subclass whose removal failed at unload; its proc removes itself on the
// window's thread without touching the destroyed plugin.
std::atomic<UINT_PTR> orphanedStatsKeySubclass{0};

}  // namespace

bool SubtrActorPlugin::routeStatsClick(HWND window, UINT message, LPARAM position) {
  const bool released = message == WM_LBUTTONUP;
  const auto pressed = released ? std::exchange(hudStatsMousePress, std::nullopt) : std::nullopt;
  if ((released && !pressed) || !statsPanelOpen || workbenchRequested ||
      gameWrapper->IsCursorVisible() != 1) {
    return pressed.has_value();
  }

  RECT client{};
  if (!GetClientRect(window, &client) || client.right <= 0 || client.bottom <= 0) {
    return pressed.has_value();
  }
  const float x = static_cast<float>(static_cast<int16_t>(LOWORD(position))) / client.right;
  const float y = static_cast<float>(static_cast<int16_t>(HIWORD(position))) / client.bottom;
  std::optional<HudStatsAction> target;
  {
    std::lock_guard lock(hudMutex);
    if (hudFrame.stats.clickable && hudFrame.stats.page == statsPanelPage &&
        hudStatsControlsPage == statsPanelPage &&
        std::chrono::steady_clock::now() - hudStatsControlsRenderedAt <=
            std::chrono::milliseconds(250)) {
      const auto found = std::ranges::find_if(hudStatsControls, [&](const HudStatsControl &control) {
        return x >= control.left && x < control.right && y >= control.top && y < control.bottom;
      });
      if (found != hudStatsControls.end()) {
        target = found->action;
      }
    }
  }
  if (!released) {
    hudStatsMousePress = target;
    return target.has_value();
  }
  if (target != pressed) {
    return true;
  }
  switch (pressed->kind) {
  case HudStatsAction::Kind::Page:
    statsPanelPage = pressed->value;
    break;
  case HudStatsAction::Kind::TimelineEvent: {
    const auto kind = static_cast<SaMechanicKind>(pressed->value);
    if (std::ranges::find(statsTimelineKeyKinds, kind) != statsTimelineKeyKinds.end()) {
      statsTimelineCursor = kind;
      toggleStatsTimelineCursor();
    }
    break;
  }
  case HudStatsAction::Kind::Close:
    statsPanelOpen = false;
    break;
  }
  return true;
}

void SubtrActorPlugin::syncStatsKeyWindow(bool wanted) {
  if (!wanted) {
    statsPanelHeldKeys.clear();
    statsScoreboardGame = 0;
    hudStatsMousePress.reset();
    detachStatsKeyWindow();
    return;
  }
  if (statsKeyWindow || statsKeyWindowClosed || orphanedStatsKeySubclass != 0) {
    return;
  }
  // The game also handles keyboard bindings outside its viewport notification.
  HWND window = GetActiveWindow();
  if (window && SetWindowSubclass(window, statsKeyMessage, reinterpret_cast<UINT_PTR>(this),
                                   reinterpret_cast<DWORD_PTR>(this))) {
    statsKeyWindow = window;
  }
}

void SubtrActorPlugin::detachStatsKeyWindow() {
  HWND window = nullptr;
  {
    std::lock_guard<std::recursive_mutex> lock(stateMutex);
    window = std::exchange(statsKeyWindow, nullptr);
  }
  if (!window) {
    return;
  }
  const auto id = reinterpret_cast<UINT_PTR>(this);
  bool removed = false;
  if (GetWindowThreadProcessId(window, nullptr) == GetCurrentThreadId()) {
    removed = RemoveWindowSubclass(window, statsKeyMessage, id) != FALSE;
  } else {
    // comctl32 only removes a subclass on the window's own thread. The caller
    // must not hold stateMutex, which that thread may be waiting for.
    DWORD_PTR result = 0;
    removed = SendMessageTimeoutW(window, statsKeyDetachMessage(), 0, id, SMTO_ABORTIFHUNG,
                                  1000, &result) != 0 &&
              result == 1;
  }
  if (removed || !IsWindow(window)) {
    return;
  }
  const DWORD error = GetLastError();
  HMODULE module = nullptr;
  GetModuleHandleExW(
      GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS | GET_MODULE_HANDLE_EX_FLAG_PIN,
      reinterpret_cast<LPCWSTR>(&statsKeyMessage), &module);
  orphanedStatsKeySubclass = id;
  cvarManager->log(std::format(
      "subtr-actor: could not remove the stats key hook (error {}); the plugin DLL stays loaded "
      "until the game exits",
      error));
}

LRESULT CALLBACK SubtrActorPlugin::statsKeyMessage(
    HWND window, UINT message, WPARAM key, LPARAM flags, UINT_PTR id, DWORD_PTR instance) {
  if (message == statsKeyDetachMessage() && static_cast<UINT_PTR>(flags) == id) {
    return RemoveWindowSubclass(window, statsKeyMessage, id) ? 1 : 0;
  }
  if (UINT_PTR orphan = id; orphanedStatsKeySubclass.compare_exchange_strong(orphan, 0)) {
    RemoveWindowSubclass(window, statsKeyMessage, id);
    return DefSubclassProc(window, message, key, flags);
  }
  auto &plugin = *reinterpret_cast<SubtrActorPlugin *>(instance);
  if (message == WM_NCDESTROY) {
    RemoveWindowSubclass(window, statsKeyMessage, id);
    std::lock_guard<std::recursive_mutex> lock(plugin.stateMutex);
    plugin.statsKeyWindow = nullptr;
  } else if (message == WM_KILLFOCUS) {
    std::lock_guard<std::recursive_mutex> lock(plugin.stateMutex);
    plugin.statsPanelHeldKeys.clear();
    plugin.statsScoreboardGame = 0;
    plugin.hudStatsMousePress.reset();
  } else if (message == WM_LBUTTONDOWN || message == WM_LBUTTONUP || message == WM_LBUTTONDBLCLK) {
    std::lock_guard<std::recursive_mutex> lock(plugin.stateMutex);
    if (plugin.routeStatsClick(window, message, flags)) {
      return 0;
    }
  } else if (message == WM_CHAR && (key == VK_RETURN || key == VK_ESCAPE)) {
    std::lock_guard<std::recursive_mutex> lock(plugin.stateMutex);
    if (plugin.statsPanelHeldKeys.contains(key == VK_RETURN ? "Enter" : "Escape")) {
      return 0;
    }
  } else if (message == WM_KEYDOWN || message == WM_KEYUP) {
    std::string_view name;
    switch (key) {
    case VK_PRIOR: name = "PageUp"; break;
    case VK_NEXT: name = "PageDown"; break;
    case VK_UP: name = "Up"; break;
    case VK_DOWN: name = "Down"; break;
    case VK_RETURN: name = "Enter"; break;
    case VK_ESCAPE: name = "Escape"; break;
    case VK_GAMEPAD_DPAD_LEFT: name = "XboxTypeS_DPad_Left"; break;
    case VK_GAMEPAD_DPAD_RIGHT: name = "XboxTypeS_DPad_Right"; break;
    case VK_GAMEPAD_DPAD_UP: name = "XboxTypeS_DPad_Up"; break;
    case VK_GAMEPAD_DPAD_DOWN: name = "XboxTypeS_DPad_Down"; break;
    case VK_GAMEPAD_RIGHT_THUMBSTICK_BUTTON: name = "XboxTypeS_RightThumbStick"; break;
    default: break;
    }
    if (!name.empty()) {
      std::lock_guard<std::recursive_mutex> lock(plugin.stateMutex);
      const unsigned type = message == WM_KEYUP ? 1 : (flags & (1u << 30)) ? 2 : 0;
      if (plugin.routeStatsKey(name, type)) {
        return 0;
      }
    }
  }
  return DefSubclassProc(window, message, key, flags);
}

void SubtrActorPlugin::buildHudStatsPanel(HudFrame &frame, float now, ServerWrapper game) {
  const bool replacingScoreboard = statsScoreboardReplacing(game);
  if (!statsPanelOpen && !replacingScoreboard) {
    return;
  }
  const std::vector<HudStatPageSpec> &pages = hudStatPages();
  const size_t timelinePage = pages.size();
  statsPanelPage = std::min(statsPanelPage, timelinePage);

  HudStatsPanel &panel = frame.stats;
  panel.open = true;
  panel.replacingScoreboard = replacingScoreboard;
  panel.clickable = gameWrapper->IsCursorVisible() == 1 && !workbenchRequested;
  panel.postGame = statsPanelBeforeAutoShow.has_value();
  if (panel.postGame && !game.IsNull()) {
    std::array<std::optional<int>, 2> scores;
    ArrayWrapper<TeamWrapper> teams = game.GetTeams();
    for (int index = 0; !teams.IsNull() && index < teams.Count(); index += 1) {
      TeamWrapper team = teams.Get(index);
      if (!team.IsNull() && (team.GetTeamIndex() == 0 || team.GetTeamIndex() == 1)) {
        scores[static_cast<size_t>(team.GetTeamIndex())] = team.GetScore();
      }
    }
    if (scores[0] && scores[1]) {
      panel.finalScore = std::pair{*scores[0], *scores[1]};
    }
  }
  panel.style = hudUpper(cvarString("subtr_actor_stats_style", "table")) == "BARS"
                    ? HudStatsStyle::Bars
                    : HudStatsStyle::Table;
  panel.isTimeline = statsPanelPage == timelinePage;
  panel.page = statsPanelPage;
  const bool fullMatch = statsPanelFullMatch && (hudEventsAreReplay || liveMatchEnded);
  panel.scope = fullMatch ? "FULL MATCH" : "SO FAR";
  if (clientSampling()) {
    panel.scope = statsPanelPage == statsPanelScoringPage() ? "MATCH SCORE | TAGS SINCE JOIN" : "SINCE JOIN";
  }
  for (const HudStatPageSpec &page : pages) {
    panel.pages.emplace_back(page.title);
  }
  panel.pages.emplace_back("TIMELINE");

  // Blue players first, then orange, each in scoreboard order.
  std::vector<uint32_t> playerIndices;
  if ((replacingScoreboard || clientSampling()) && !panel.isTimeline) {
    for (const auto &player : sampledPlayers) {
      playerIndices.push_back(player.player_index);
    }
  } else {
    for (const auto &[playerIndex, isTeam0] : playerTeamsByIndex) {
      playerIndices.push_back(playerIndex);
    }
  }
  std::sort(playerIndices.begin(), playerIndices.end(), [this](uint32_t left, uint32_t right) {
    const uint8_t leftTeam = playerTeamsByIndex.at(left);
    const uint8_t rightTeam = playerTeamsByIndex.at(right);
    return leftTeam != rightTeam ? leftTeam > rightTeam : left < right;
  });
  std::unordered_map<uint32_t, size_t> columnForPlayer;
  for (const uint32_t playerIndex : playerIndices) {
    columnForPlayer[playerIndex] = panel.columns.size();
    const uint8_t isTeam0 = playerTeamsByIndex.at(playerIndex);
    panel.columns.push_back(HudStatsColumn{playerLabel(playerIndex, isTeam0), isTeam0 != 0, {}});
  }
  if (panel.columns.empty()) {
    return;
  }
  if (!game.IsNull()) {
    auto pris = game.GetPRIs();
    for (int i = 0; !pris.IsNull() && i < pris.Count(); ++i) {
      auto pri = pris.Get(i);
      if (pri.IsNull()) {
        continue;
      }
      const auto index = priPlayerIndices.find(pri.memory_address);
      if (index == priPlayerIndices.end()) {
        continue;
      }
      const auto column = columnForPlayer.find(index->second);
      if (column == columnForPlayer.end()) {
        continue;
      }
      // ExactPing is not replicated. The fallback byte uses 4 ms units.
      const float exactSeconds = pri.GetExactPing();
      panel.columns[column->second].pingMs = exactSeconds > 0.0f && exactSeconds <= 5.0f
          ? static_cast<int>(std::lround(exactSeconds * 1000.0f))
          : 4 * pri.GetPing();
    }
  }

  const float horizon = fullMatch ? std::numeric_limits<float>::max() : now;
  if (panel.isTimeline) {
    HudStatsTimeline &timeline = panel.timeline;
    timeline.isReplay = hudEventsAreReplay;
    timeline.lanes.reserve(panel.columns.size());
    for (const HudStatsColumn &column : panel.columns) {
      timeline.lanes.push_back(HudTimelineLane{column.name, column.isTeam0, {}, 0, column.pingMs});
    }
    if (hudEvents.empty()) {
      statsTimelineKeyKinds.clear();
      return;
    }

    float rangeStart = std::numeric_limits<float>::max();
    for (const HudEvent &event : hudEvents) {
      rangeStart = std::min(rangeStart, event.start_time);
    }
    float rangeEnd = hudEventsAreReplay ? rangeStart : std::max(now, rangeStart);
    for (const HudEvent &event : hudEvents) {
      rangeEnd = std::max(rangeEnd, event.end_time);
    }
    const float span = rangeEnd - rangeStart;
    auto toFraction = [&](float time) {
      if (span <= 1e-3f) {
        return hudEventsAreReplay ? 0.5f : 1.0f;
      }
      return std::clamp((time - rangeStart) / span, 0.0f, 1.0f);
    };
    timeline.playhead = toFraction(now);
    timeline.durationSeconds = std::max(0.0f, span);
    timeline.nowSeconds = std::clamp(now - rangeStart, 0.0f, timeline.durationSeconds);

    std::array<size_t, 64> kindCounts{};
    for (const HudEvent &event : hudEvents) {
      if (event.start_time > horizon || !columnForPlayer.contains(event.player_index)) {
        continue;
      }
      if (const auto index = static_cast<size_t>(event.kind); index < kindCounts.size()) {
        kindCounts[index] += 1;
      }
    }
    statsTimelineKeyKinds.clear();
    std::array<bool, 64> shownKind{};
    for (const SaMechanicKind kind : HUD_ROUTABLE_KINDS) {
      if (kindCounts[static_cast<size_t>(kind)] > 0) {
        statsTimelineKeyKinds.push_back(kind);
        shownKind[static_cast<size_t>(kind)] = hudTimelineShows(kind);
      }
    }
    const std::optional<SaMechanicKind> cursorKind = statsTimelineCursorKind();
    auto markKindFor = [this](SaMechanicKind kind) {
      if (kind == SaMechanicKindGoal) {
        return HudTimelineMarkKind::Goal;
      }
      return hudRouteFor(kind) == HudRoute::Callout ? HudTimelineMarkKind::Diamond
                                                    : HudTimelineMarkKind::Tick;
    };
    for (const SaMechanicKind kind : statsTimelineKeyKinds) {
      timeline.key.push_back(HudTimelineKeyEntry{
          mechanicLabel(kind),
          kind,
          markKindFor(kind),
          kindCounts[static_cast<size_t>(kind)],
          shownKind[static_cast<size_t>(kind)],
          kind == cursorKind,
      });
    }
    timeline.hasEvents = !timeline.key.empty();

    for (const HudEvent &event : hudEvents) {
      const auto kindIndex = static_cast<size_t>(event.kind);
      if (event.start_time > horizon || kindIndex >= shownKind.size() || !shownKind[kindIndex]) {
        continue;
      }
      const auto column = columnForPlayer.find(event.player_index);
      if (column == columnForPlayer.end()) {
        continue;
      }

      HudTimelineMark mark;
      mark.kind = markKindFor(event.kind);
      mark.emphasis = event.kind == cursorKind;
      mark.start = toFraction(event.start_time);
      const float clippedEnd = std::min(horizon, event.end_time);
      mark.hasSpan = hudMatchIsSpan(event) && clippedEnd > event.start_time;
      mark.end = mark.hasSpan ? toFraction(clippedEnd) : mark.start;
      timeline.lanes[column->second].marks.push_back(mark);
    }
    for (HudTimelineLane &lane : timeline.lanes) {
      lane.markTotal = lane.marks.size();
      if (lane.marks.size() > HUD_TIMELINE_MAX_MARKS_PER_LANE) {
        lane.marks.erase(
            lane.marks.begin(),
            lane.marks.end() - static_cast<std::ptrdiff_t>(HUD_TIMELINE_MAX_MARKS_PER_LANE));
      }
    }
    return;
  }

  const auto data = pages[statsPanelPage].data;
  if (data != HudStatsPageData::Events) {
    std::optional<float> replayTime;
    if (hudEventsAreReplay || gameWrapper->IsInReplay()) {
      if (!replayStats || !hudEventsAreReplay) {
        panel.emptyText = replayStatsLoadFailed || replayAnnotationLoadFailed
                              ? "Replay analysis failed"
                              : "Analyzing replay...";
        return;
      }
      replayTime = horizon;
    }
    if (data == HudStatsPageData::Boost) {
      buildBoostRows(panel, playerIndices, replayTime);
    } else if (data == HudStatsPageData::Flicks) {
      buildFlickRows(panel, playerIndices, replayTime);
    } else if (data == HudStatsPageData::Pinches) {
      buildPinchRows(panel, playerIndices, replayTime);
    } else {
      buildActivityRows(panel, playerIndices, data, replayTime);
    }
    return;
  }

  for (const HudStatRowSpec &spec : pages[statsPanelPage].rows) {
    std::vector<float> totals(panel.columns.size(), 0.0f);
    if (spec.metric == HudStatMetric::MatchScore && !game.IsNull()) {
      ArrayWrapper<PriWrapper> pris = game.GetPRIs();
      for (int index = 0; !pris.IsNull() && index < pris.Count(); index += 1) {
        PriWrapper pri = pris.Get(index);
        if (pri.IsNull()) {
          continue;
        }
        const auto player = priPlayerIndices.find(pri.memory_address);
        if (player == priPlayerIndices.end()) {
          continue;
        }
        if (const auto column = columnForPlayer.find(player->second);
            column != columnForPlayer.end()) {
          totals[column->second] = static_cast<float>(pri.GetMatchScore());
        }
      }
    }
    for (const HudEvent &event : hudEvents) {
      if (event.start_time > horizon || spec.metric == HudStatMetric::MatchScore) {
        continue;
      }
      if (event.kind != spec.kind) {
        continue;
      }
      const auto column = columnForPlayer.find(event.player_index);
      if (column == columnForPlayer.end()) {
        continue;
      }
      const float seconds = std::min(horizon, event.end_time) - event.start_time;
      float &total = totals[column->second];
      switch (spec.metric) {
      case HudStatMetric::Count:
        total += 1.0f;
        break;
      case HudStatMetric::TotalSeconds:
        total += seconds;
        break;
      case HudStatMetric::LongestSeconds:
        total = std::max(total, seconds);
        break;
      case HudStatMetric::MatchScore:
        break;
      }
    }

    if (clientSampling() && statsPanelPage == statsPanelScoringPage()) {
      for (const auto &player : sampledPlayers) {
        const auto column = columnForPlayer.find(player.player_index);
        if (!player.has_match_stats || column == columnForPlayer.end()) {
          continue;
        }
        auto &total = totals[column->second];
        if (spec.metric == HudStatMetric::MatchScore) {
          total = static_cast<float>(player.match_score);
        } else if (spec.metric == HudStatMetric::Count) {
          switch (spec.kind) {
            case SaMechanicKindGoal: total = static_cast<float>(player.match_goals); break;
            case SaMechanicKindAssist: total = static_cast<float>(player.match_assists); break;
            case SaMechanicKindSave: total = static_cast<float>(player.match_saves); break;
            case SaMechanicKindShot: total = static_cast<float>(player.match_shots); break;
            default: break;
          }
        }
      }
    }
    const float best = *std::max_element(totals.begin(), totals.end());
    if (spec.hideWhenEmpty && best <= 0.0f) {
      continue;
    }
    HudStatsRow row;
    row.label = spec.label;
    const bool seconds = spec.metric == HudStatMetric::TotalSeconds ||
                         spec.metric == HudStatMetric::LongestSeconds;
    for (size_t column = 0; column < totals.size(); ++column) {
      const float total = totals[column];
      const bool needsWheels = spec.kind == SaMechanicKindFlipReset ||
          spec.kind == SaMechanicKindFlipResetUsed || spec.kind == SaMechanicKindFlipResetGoal;
      const bool needsBoost = spec.kind == SaMechanicKindBoostPickup;
      const bool localOnly = needsWheels || spec.kind == SaMechanicKindSpeedFlip ||
          spec.kind == SaMechanicKindHalfFlip || spec.kind == SaMechanicKindWavedash ||
          spec.kind == SaMechanicKindFlick || spec.kind == SaMechanicKindFlickGoal ||
          spec.kind == SaMechanicKindFlipIntoBallGoal;
      if (clientSampling() &&
          ((!clientMechanics && statsPanelPage != statsPanelScoringPage() &&
            spec.kind != SaMechanicKindDeath && spec.kind != SaMechanicKindDemo) ||
           (needsWheels && !clientFeeds.wheels) || (needsBoost && !clientFeeds.pads && !clientFeeds.cars && total <= 0.0f) ||
           (localOnly && playerIndices[column] != localSampleIndex))) {
        row.values.emplace_back("N/A");
        row.fractions.push_back(0.0f);
        row.best.push_back(false);
        continue;
      }
      row.values.push_back(
          total <= 0.0f ? "-"
                        : seconds ? hudDurationText(total)
                                  : std::format("{}", static_cast<int>(std::lround(total))));
      row.fractions.push_back(
          best > 0.0f && total > 0.0f ? std::clamp(total / best, 0.0f, 1.0f) : 0.0f);
      row.best.push_back(best > 0.0f && total >= best);
    }
    panel.rows.push_back(std::move(row));
  }
}

namespace {
template <class ValueAt>
void appendHudNumericRow(
    SubtrActorPlugin::HudStatsPanel &panel,
    const char *label,
    size_t count,
    const char *format,
    ValueAt valueAt) {
  float best = 0.0f;
  std::vector<std::optional<float>> values;
  values.reserve(count);
  for (size_t index = 0; index < count; ++index) {
    const auto value = valueAt(index);
    best = std::max(best, value.value_or(0.0f));
    values.push_back(value);
  }
  SubtrActorPlugin::HudStatsRow row;
  row.label = label;
  for (const auto value : values) {
    row.values.push_back(value ? std::vformat(format, std::make_format_args(*value)) : "N/A");
    row.fractions.push_back(value && best > 0.0f ? *value / best : 0.0f);
    row.best.push_back(best > 0.0f && value == best);
  }
  panel.rows.push_back(std::move(row));
}
} // namespace

void SubtrActorPlugin::buildBoostRows(
    HudStatsPanel &panel, const std::vector<uint32_t> &players, std::optional<float> replayTime) {
  std::vector<std::optional<SaBoostStats>> snapshots;
  snapshots.reserve(players.size());
  for (const uint32_t player : players) {
    SaBoostStats stats{};
    const bool read = replayTime ? readReplayBoostStats(replayStats, *replayTime, player, &stats)
                                 : readBoostStats(engine, player, &stats);
    snapshots.push_back(read ? std::optional{stats} : std::nullopt);
  }

  const bool padData = replayTime || !clientSampling() || clientFeeds.pads || clientFeeds.cars;
  auto addRow = [&](const char *label, auto field, const char *format, bool needsMeter) {
    appendHudNumericRow(panel, label, snapshots.size(), format, [&](size_t index) -> std::optional<float> {
      const auto &stats = snapshots[index];
      if (stats && (needsMeter ? stats->tracked_seconds > 0.0f : padData)) {
        return static_cast<float>((*stats).*field);
      }
      return std::nullopt;
    });
  };

  addRow("Avg. tank", &SaBoostStats::average_boost, "{:.0f}%", true);
  addRow("Boost used", &SaBoostStats::used, "{:.0f}", true);
  addRow("Collected", &SaBoostStats::collected, "{:.0f}", false);
  addRow("Collected / min", &SaBoostStats::collected_per_minute, "{:.0f}", true);
  addRow("Stolen", &SaBoostStats::stolen, "{:.0f}", false);
  addRow("Wasted on pickups", &SaBoostStats::wasted, "{:.0f}", false);
  addRow("Small pads", &SaBoostStats::small_pads, "{:.0f}", false);
  addRow("Large pads", &SaBoostStats::large_pads, "{:.0f}", false);
  addRow("Small pads stolen", &SaBoostStats::small_steals, "{:.0f}", false);
  addRow("Large pads stolen", &SaBoostStats::large_steals, "{:.0f}", false);
  addRow("Time empty", &SaBoostStats::empty_seconds, "{:.1f}s", true);
  addRow("Time full", &SaBoostStats::full_seconds, "{:.1f}s", true);
}

void SubtrActorPlugin::buildFlickRows(
    HudStatsPanel &panel, const std::vector<uint32_t> &players, std::optional<float> replayTime) {
  std::vector<std::optional<SaFlickStats>> snapshots;
  snapshots.reserve(players.size());
  for (const uint32_t player : players) {
    if (!replayTime && clientSampling() && (!clientMechanics || player != localSampleIndex)) {
      snapshots.push_back(std::nullopt);
      continue;
    }
    SaFlickStats stats{};
    const bool read = replayTime
                          ? (replayStats && readReplayFlickStats &&
                             readReplayFlickStats(replayStats, *replayTime, player, &stats) != 0)
                          : (engine && readFlickStats &&
                             readFlickStats(engine, player, &stats) != 0);
    snapshots.push_back(read ? std::optional{stats} : std::nullopt);
  }

  auto addRow = [&](const char *label, auto field, const char *format, bool requireCount) {
    float best = 0.0f;
    std::vector<std::optional<float>> values;
    values.reserve(snapshots.size());
    for (const auto &stats : snapshots) {
      if (!stats) {
        values.push_back(std::nullopt);
      } else if (requireCount && stats->count == 0) {
        values.push_back(0.0f);
      } else {
        const float value = static_cast<float>((*stats).*field);
        best = std::max(best, value);
        values.push_back(value);
      }
    }
    HudStatsRow row;
    row.label = label;
    for (size_t index = 0; index < values.size(); ++index) {
      const auto &stats = snapshots[index];
      const auto value = values[index];
      if (!stats || !value) {
        row.values.emplace_back("N/A");
        row.fractions.push_back(0.0f);
        row.best.push_back(false);
        continue;
      }
      if (*value <= 0.0f || (requireCount && stats->count == 0)) {
        row.values.emplace_back("-");
        row.fractions.push_back(0.0f);
        row.best.push_back(false);
        continue;
      }
      row.values.push_back(std::vformat(format, std::make_format_args(*value)));
      row.fractions.push_back(best > 0.0f ? std::clamp(*value / best, 0.0f, 1.0f) : 0.0f);
      row.best.push_back(best > 0.0f && *value >= best);
    }
    panel.rows.push_back(std::move(row));
  };

  addRow("Flicks", &SaFlickStats::count, "{:.0f}", false);
  addRow("Forward", &SaFlickStats::forward_count, "{:.0f}", false);
  addRow("Reverse", &SaFlickStats::reverse_count, "{:.0f}", false);
  addRow("Side", &SaFlickStats::side_count, "{:.0f}", false);
  addRow("Musty", &SaFlickStats::musty_count, "{:.0f}", false);
  addRow("Breezi", &SaFlickStats::breezi_count, "{:.0f}", false);
  addRow("Left", &SaFlickStats::left_count, "{:.0f}", false);
  addRow("Right", &SaFlickStats::right_count, "{:.0f}", false);
  addRow("Avg. impulse", &SaFlickStats::average_ball_speed_change, "{:.0f}uu/s", true);
  addRow("Best impulse", &SaFlickStats::best_ball_speed_change, "{:.0f}uu/s", true);
  addRow("Avg. setup", &SaFlickStats::average_setup_duration, "{:.1f}s", true);
}

void SubtrActorPlugin::buildPinchRows(
    HudStatsPanel &panel, const std::vector<uint32_t> &players, std::optional<float> replayTime) {
  std::vector<std::optional<SaPinchStats>> snapshots;
  snapshots.reserve(players.size());
  for (const uint32_t player : players) {
    if (!replayTime && clientSampling() && (!clientMechanics || player != localSampleIndex)) {
      snapshots.push_back(std::nullopt);
      continue;
    }
    SaPinchStats stats{};
    const bool read = replayTime
                          ? (replayStats && readReplayPinchStats &&
                             readReplayPinchStats(replayStats, *replayTime, player, &stats) != 0)
                          : (engine && readPinchStats &&
                             readPinchStats(engine, player, &stats) != 0);
    snapshots.push_back(read ? std::optional{stats} : std::nullopt);
  }

  auto addRow = [&](const char *label, auto field, const char *format, bool requireCount) {
    float best = 0.0f;
    std::vector<std::optional<float>> values;
    values.reserve(snapshots.size());
    for (const auto &stats : snapshots) {
      if (!stats) {
        values.push_back(std::nullopt);
      } else if (requireCount && stats->count == 0) {
        values.push_back(0.0f);
      } else {
        const float value = static_cast<float>((*stats).*field);
        best = std::max(best, value);
        values.push_back(value);
      }
    }
    HudStatsRow row;
    row.label = label;
    for (size_t index = 0; index < values.size(); ++index) {
      const auto &stats = snapshots[index];
      const auto value = values[index];
      if (!stats || !value) {
        row.values.emplace_back("N/A");
        row.fractions.push_back(0.0f);
        row.best.push_back(false);
        continue;
      }
      if (*value <= 0.0f || (requireCount && stats->count == 0)) {
        row.values.emplace_back("-");
        row.fractions.push_back(0.0f);
        row.best.push_back(false);
        continue;
      }
      row.values.push_back(std::vformat(format, std::make_format_args(*value)));
      row.fractions.push_back(best > 0.0f ? std::clamp(*value / best, 0.0f, 1.0f) : 0.0f);
      row.best.push_back(best > 0.0f && *value >= best);
    }
    panel.rows.push_back(std::move(row));
  };

  addRow("Pinches", &SaPinchStats::count, "{:.0f}", false);
  addRow("Floor", &SaPinchStats::floor_count, "{:.0f}", false);
  addRow("Wall", &SaPinchStats::wall_count, "{:.0f}", false);
  addRow("Ceiling", &SaPinchStats::ceiling_count, "{:.0f}", false);
  addRow("Team", &SaPinchStats::teammate_count, "{:.0f}", false);
  addRow("Avg. exit speed", &SaPinchStats::average_ball_speed, "{:.0f}uu/s", true);
  addRow("Fastest", &SaPinchStats::fastest_ball_speed, "{:.0f}uu/s", true);
}

void SubtrActorPlugin::buildActivityRows(
    HudStatsPanel &panel,
    const std::vector<uint32_t> &players,
    HudStatsPageData data,
    std::optional<float> replayTime) {
  std::vector<std::optional<SaPlayerActivityStats>> snapshots;
  snapshots.reserve(players.size());
  for (const uint32_t player : players) {
    SaPlayerActivityStats stats{};
    const bool read = replayTime
                          ? readReplayPlayerActivityStats(replayStats, *replayTime, player, &stats)
                          : readPlayerActivityStats(engine, player, &stats);
    snapshots.push_back(read ? std::optional{stats} : std::nullopt);
  }

  const bool ballData =
      replayTime || !clientSampling() || (clientMechanics && clientFeeds.ball && clientFeeds.cars);
  const bool positioning = data == HudStatsPageData::Positioning;
  auto addRow = [&](const char *label, auto field, const char *format = "{:.0f}") {
    appendHudNumericRow(panel, label, snapshots.size(), format, [&](size_t index) -> std::optional<float> {
      const auto &stats = snapshots[index];
      if (stats && (positioning ? stats->positioning_seconds > 0.0f : ballData)) {
        return static_cast<float>((*stats).*field);
      }
      return std::nullopt;
    });
  };
  if (positioning) {
    addRow("Defensive third", &SaPlayerActivityStats::defensive_seconds, "{:.1f}s");
    addRow("Midfield", &SaPlayerActivityStats::neutral_seconds, "{:.1f}s");
    addRow("Attacking third", &SaPlayerActivityStats::attacking_seconds, "{:.1f}s");
    addRow("Behind the ball", &SaPlayerActivityStats::behind_ball_seconds, "{:.1f}s");
    addRow("Ahead of the ball", &SaPlayerActivityStats::ahead_of_ball_seconds, "{:.1f}s");
    return;
  }
  if (data == HudStatsPageData::Touches) {
    addRow("Touches", &SaPlayerActivityStats::touches);
    addRow("First touches", &SaPlayerActivityStats::first_touches);
    addRow("Control touches", &SaPlayerActivityStats::control_touches);
    addRow("Ground touches", &SaPlayerActivityStats::ground_touches);
    addRow("Aerial touches", &SaPlayerActivityStats::aerial_touches);
    addRow("High aerial touches", &SaPlayerActivityStats::high_aerial_touches);
    addRow("Wall touches", &SaPlayerActivityStats::wall_touches);
    return;
  }

  SaTeamActivityStats team{};
  if (replayTime) {
    readReplayTeamActivityStats(replayStats, *replayTime, &team);
  } else {
    readTeamActivityStats(engine, &team);
  }
  auto addTeamRow = [&](const char *label, const float (&values)[3], float seconds, bool available) {
    constexpr std::array names{"Blue", "Neutral", "Orange"};
    HudStatsTeamRow row;
    row.label = label;
    for (size_t index = 0; index < names.size(); ++index) {
      row.values[index] = available && seconds > 0.0f
                              ? std::format("{} {:.0f}% ({:.1f}s)", names[index],
                                            values[index] * 100.0f / seconds, values[index])
                              : std::format("{} N/A", names[index]);
    }
    panel.teamRows.push_back(std::move(row));
  };
  addTeamRow("Confirmed team possession", team.possession_seconds,
             team.possession_tracked_seconds, ballData);
  addTeamRow("Ball time by third", team.ball_third_seconds,
             team.ball_tracked_seconds, replayTime || !clientSampling() || clientFeeds.ball);
  addRow("Player possessions", &SaPlayerActivityStats::possessions);
  addRow("Player possession time", &SaPlayerActivityStats::possession_seconds, "{:.1f}s");
}

void SubtrActorPlugin::render(CanvasWrapper canvas) {
  const auto started = std::chrono::steady_clock::now();
  HudFrame frame;
  {
    std::lock_guard<std::recursive_mutex> lock(stateMutex);
    const Vector2 canvasSize = canvas.GetSize();
    const bool overlayEnabled = cvarBool("subtr_actor_overlay_enabled", true);
    const auto match = liveMatch();
    const auto mode = match.mode;
    const bool inSession = gameWrapper->IsInReplay() || mode != LiveMode::None;
    const bool livePageToOpen = mode != LiveMode::None && !liveMatchEnded && liveProcessingEnabled();
    syncStatsKeyWindow(overlayEnabled && (statsPanelOpen || livePageToOpen) && !workbenchRequested &&
                       statsPanelSessionKeys(mode) != StatsPanelKeys::None);
    if (!overlayEnabled || !inSession || canvasSize.Y <= 0) {
      // Publish empty frame after releasing stateMutex to avoid lock nesting.
    } else {
      frame.visible = true;
      frame.scale = overlayScale();
      auto xCvar = cvarManager->getCvar("subtr_actor_hud_x");
      auto yCvar = cvarManager->getCvar("subtr_actor_hud_y");
      frame.anchorX =
          std::clamp(static_cast<bool>(xCvar) ? xCvar.getFloatValue() : 0.985f, 0.0f, 1.0f);
      frame.anchorY =
          std::clamp(static_cast<bool>(yCvar) ? yCvar.getFloatValue() : 0.24f, 0.0f, 1.0f);
      auto calloutYCvar = cvarManager->getCvar("subtr_actor_hud_callout_y");
      frame.calloutY = std::clamp(
          static_cast<bool>(calloutYCvar) ? calloutYCvar.getFloatValue() : 0.090f, 0.0f, 1.0f);
      ensureHudFonts(frame, frame.scale * static_cast<float>(canvasSize.Y) / 1080.0f);
      refreshHudRoutes();
      refreshHudTimelineEvents();

      const bool showAirDribblePreview = liveAirDribblePreviewVisible(mode);
      if (liveAirDribblePreview.active && !showAirDribblePreview) {
        clearLiveAirDribblePreview();
      }
      if (const std::optional<HudClock> now = hudNowSeconds()) {
        const HudEvent *highlight = buildHudCallout(frame, now->shown, showAirDribblePreview);
        buildHudToasts(frame, now->shown, showAirDribblePreview, highlight);
        buildHudWorldTags(frame, now->shown, canvas, showAirDribblePreview);
        buildHudStatsPanel(frame, now->match, match.game);
      }

      if (mode == LiveMode::Waiting && cvarBool("subtr_actor_status_overlay_enabled", true)) {
        frame.status = "WAITING FOR MATCH STATE";
        frame.statusAlpha = 1.0f;
      } else if (clientSampling() && wasInGame && !gameWrapper->IsInReplay() &&
                 cvarBool("subtr_actor_status_overlay_enabled", true)) {
        if (liveEngineUnusable) {
          frame.status = "CLIENT ANALYSIS STOPPED";
        } else if (!clientMechanics) {
          frame.status = "CLIENT SCOREBOARD | SOCCAR MECHANICS UNAVAILABLE";
        } else if (!clientFeeds.ball || !clientFeeds.cars) {
          frame.status = "CLIENT ESTIMATES | WAITING FOR BALL AND CARS";
        } else if (!clientFeeds.localCar) {
          frame.status = "CLIENT ESTIMATES | NO LOCAL CAR FOR DODGES OR RESETS";
        } else {
          frame.status = "CLIENT ESTIMATES | LOCAL CAR DODGES AND RESETS ONLY";
        }
        frame.statusAlpha = 1.0f;
      } else if (cvarBool("subtr_actor_status_overlay_enabled", true) && !hudStatusText.empty()) {
        const float statusAge =
            std::chrono::duration<float>(std::chrono::steady_clock::now() - hudStatusSince)
                .count();
        frame.status = hudStatusText;
        frame.statusBusy = hudStatusBusy;
        frame.statusAlpha =
            hudStatusBusy ? 1.0f : std::clamp((hudStatusHoldSeconds - statusAge) / 0.6f, 0.0f, 1.0f);
      }
    }
  }

  const bool visible = frame.visible;
  publishHudFrame(std::move(frame));
  if (visible) {
    std::lock_guard<std::recursive_mutex> lock(stateMutex);
    recordHudProfileTiming(
        std::chrono::duration<double, std::milli>(std::chrono::steady_clock::now() - started)
            .count());
  }
}
