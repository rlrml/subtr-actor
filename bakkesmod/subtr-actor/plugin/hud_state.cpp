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
constexpr float HUD_LIVE_EVENT_RETENTION_SECONDS = 30.0f;
constexpr float HUD_EVENT_LOOKBACK_SECONDS = 90.0f;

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

SubtrActorPlugin::HudTier hudTierForKind(SaMechanicKind kind) {
  switch (kind) {
  case SaMechanicKindFlipReset:
  case SaMechanicKindCeilingShot:
  case SaMechanicKindDoubleTap:
  case SaMechanicKindAirDribble:
  case SaMechanicKindFlick:
  case SaMechanicKindWallAerialShot:
  case SaMechanicKindGoal:
    return SubtrActorPlugin::HudTier::Highlight;
  case SaMechanicKindBoostPickup:
  case SaMechanicKindFiftyFifty:
  case SaMechanicKindWhiff:
  case SaMechanicKindCenter:
  case SaMechanicKindShot:
  case SaMechanicKindDeath:
    return SubtrActorPlugin::HudTier::Minor;
  default:
    return SubtrActorPlugin::HudTier::Standard;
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

bool hudIsSpan(const SaReplayAnnotation &event) {
  return event.end_time - event.start_time > HUD_SPAN_MIN_SECONDS;
}

// Every other span stream (flick, double tap, pass, ceiling shot, ...) covers
// the setup and ends at the moment the mechanic is actually achieved, so it
// is announced at its end.
void hudNormalizeEvents(std::vector<SaReplayAnnotation> &events) {
  for (SaReplayAnnotation &event : events) {
    if (!hudKindHasTimer(event.kind)) {
      event.start_time = event.end_time;
      event.start_frame = event.end_frame;
    }
  }
  std::stable_sort(
      events.begin(),
      events.end(),
      [](const SaReplayAnnotation &left, const SaReplayAnnotation &right) {
        return left.start_time < right.start_time;
      });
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
} // namespace

float SubtrActorPlugin::hudLiveSeconds() const {
  return std::chrono::duration<float>(std::chrono::steady_clock::now() - hudClockOrigin).count();
}

std::optional<float> SubtrActorPlugin::hudNowSeconds() {
  if (hudEventsAreReplay) {
    if (!gameWrapper->IsInReplay()) {
      return std::nullopt;
    }
    ReplayServerWrapper replayServer = gameWrapper->GetGameEventAsReplay();
    if (replayServer.IsNull()) {
      return std::nullopt;
    }
    return replayServer.GetReplayTimeElapsed();
  }
  return hudLiveSeconds();
}

bool SubtrActorPlugin::hudKindEnabled(SaMechanicKind kind) {
  if (hudTierForKind(kind) == HudTier::Minor && !cvarBool("subtr_actor_hud_minor_events", false)) {
    return false;
  }
  if (corePlayerStatMechanicKind(kind) || kind == SaMechanicKindGoal || hudGoalTagKind(kind)) {
    return eventFilterAllows(
        cvarString("subtr_actor_overlay_event_types", "all"),
        "core",
        mechanicToken(kind));
  }
  return overlayMechanicEnabled(kind);
}

void SubtrActorPlugin::setHudStatus(std::string text, bool busy, float holdSeconds) {
  hudStatusText = std::move(text);
  hudStatusBusy = busy;
  hudStatusHoldSeconds = holdSeconds;
  hudStatusSince = std::chrono::steady_clock::now();
}

void SubtrActorPlugin::appendLiveHudEvent(const SaMechanicEvent &event) {
  if (hudEventsAreReplay) {
    return;
  }
  const float now = hudLiveSeconds();
  SaReplayAnnotation annotation{};
  annotation.kind = event.kind;
  annotation.player_index = event.player_index;
  annotation.is_team_0 = event.is_team_0;
  annotation.start_frame = event.frame_number;
  annotation.end_frame = event.frame_number;
  annotation.start_time = now;
  annotation.end_time = now;
  annotation.confidence = event.confidence;
  hudEvents.push_back(annotation);

  const float cutoff = now - HUD_LIVE_EVENT_RETENTION_SECONDS;
  const auto firstRetained = std::find_if(
      hudEvents.begin(),
      hudEvents.end(),
      [cutoff](const SaReplayAnnotation &retained) { return retained.end_time >= cutoff; });
  hudEvents.erase(hudEvents.begin(), firstRetained);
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
  hudEvents.assign(annotationCount, SaReplayAnnotation{});
  hudEvents.resize(
      writeReplayAnnotations(replayAnnotations, hudEvents.data(), hudEvents.size()));
  hudNormalizeEvents(hudEvents);
  hudEventsAreReplay = true;

  const size_t shownCount = static_cast<size_t>(std::count_if(
      hudEvents.begin(),
      hudEvents.end(),
      [this](const SaReplayAnnotation &event) {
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
  const int labelPixels = std::clamp(static_cast<int>(std::lround(23.0f * pixelScale)), 12, 80);
  frame.labelFont = std::format("subtr-actor-label-{}", labelPixels);
  frame.nameFont = std::format("subtr-actor-name-{}", labelPixels);
  frame.smallFont = std::format("subtr-actor-small-{}", labelPixels);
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
  gui.LoadFont(
      frame.smallFont,
      "subtr-actor/BarlowCondensed-SemiBold.ttf",
      static_cast<int>(std::lround(static_cast<float>(labelPixels) * 0.65f)));
}

void SubtrActorPlugin::publishHudFrame(HudFrame frame) {
  std::lock_guard lock(hudMutex);
  hudFrame = std::move(frame);
}

void SubtrActorPlugin::buildHudToasts(HudFrame &frame, float now) {
  const float standardHold = overlayMessageSeconds();
  auto holdSeconds = [standardHold](HudTier tier) {
    switch (tier) {
    case HudTier::Highlight:
      return standardHold + 1.5f;
    case HudTier::Minor:
      return std::max(1.0f, standardHold - 1.0f);
    default:
      return standardHold;
    }
  };

  const auto windowBegin = std::lower_bound(
      hudEvents.begin(),
      hudEvents.end(),
      now - HUD_EVENT_LOOKBACK_SECONDS,
      [](const SaReplayAnnotation &event, float time) { return event.start_time < time; });
  const auto windowEnd = std::upper_bound(
      windowBegin,
      hudEvents.end(),
      now,
      [](float time, const SaReplayAnnotation &event) { return time < event.start_time; });

  for (auto event = windowBegin; event != windowEnd; ++event) {
    if (hudGoalTagKind(event->kind) || !hudKindEnabled(event->kind)) {
      continue;
    }
    const HudTier tier = hudTierForKind(event->kind);
    const float visibleUntil = event->end_time + holdSeconds(tier);
    if (now >= visibleUntil) {
      continue;
    }

    HudToast toast;
    toast.label = hudLabel(event->kind);
    toast.player = playerLabel(event->player_index, event->is_team_0);
    toast.isTeam0 = event->is_team_0 != 0;
    toast.tier = tier;
    toast.enter = hudEaseOut((now - event->start_time) / HUD_ENTER_SECONDS);
    toast.presence =
        toast.enter * (1.0f - hudEaseIn(1.0f - (visibleUntil - now) / HUD_EXIT_SECONDS));

    if (hudIsSpan(*event)) {
      toast.span = true;
      toast.live = now < event->end_time;
      toast.detail = hudDurationText(std::min(now, event->end_time) - event->start_time);
      if (event->kind == SaMechanicKindFlipReset && !toast.live) {
        toast.detail = "USED " + toast.detail;
      }
    } else if (event->kind == SaMechanicKindGoal) {
      for (auto tag = windowBegin; tag != windowEnd; ++tag) {
        if (hudGoalTagKind(tag->kind) && tag->player_index == event->player_index &&
            std::abs(tag->start_time - event->start_time) <= HUD_GOAL_TAG_WINDOW_SECONDS) {
          if (!toast.detail.empty()) {
            toast.detail += "  \xC2\xB7  ";
          }
          toast.detail += hudGoalTagLabel(tag->kind);
        }
      }
    }
    frame.toasts.push_back(std::move(toast));
  }

  const size_t maxToasts = static_cast<size_t>(overlayMaxMessages());
  if (frame.toasts.size() > maxToasts) {
    frame.toasts.erase(frame.toasts.begin(), frame.toasts.end() - maxToasts);
  }
}

void SubtrActorPlugin::buildHudWorldTags(HudFrame &frame, float now, CanvasWrapper canvas) {
  if (!cvarBool("subtr_actor_hud_world_tags", true)) {
    return;
  }

  ServerWrapper server = gameWrapper->IsInReplay()
                             ? static_cast<ServerWrapper>(gameWrapper->GetGameEventAsReplay())
                             : gameWrapper->GetCurrentGameState();
  if (server.IsNull()) {
    return;
  }

  std::unordered_map<std::string, Vector> carLocations;
  ArrayWrapper<CarWrapper> cars = server.GetCars();
  for (int index = 0; index < cars.Count(); index += 1) {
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

  const auto windowBegin = std::lower_bound(
      hudEvents.begin(),
      hudEvents.end(),
      now - HUD_EVENT_LOOKBACK_SECONDS,
      [](const SaReplayAnnotation &event, float time) { return event.start_time < time; });
  for (auto event = windowBegin; event != hudEvents.end() && event->start_time <= now; ++event) {
    if (!hudKindHasWorldTag(event->kind) || !hudKindEnabled(event->kind)) {
      continue;
    }
    const float visibleUntil = event->end_time + HUD_WORLD_TAG_HOLD_SECONDS;
    if (now >= visibleUntil) {
      continue;
    }
    const std::string player = playerLabel(event->player_index, event->is_team_0);
    const auto location = carLocations.find(player);
    if (location == carLocations.end()) {
      continue;
    }
    Vector anchor = location->second;
    if (hasCamera) {
      const Vector toCar = anchor - cameraLocation;
      if (toCar.X * cameraForward.X + toCar.Y * cameraForward.Y + toCar.Z * cameraForward.Z <
          50.0f) {
        continue;
      }
    }
    anchor.Z += HUD_WORLD_TAG_HEIGHT;
    const Vector2F projected = canvas.ProjectF(anchor);
    if (projected.X < 0.0f || projected.Y < 0.0f ||
        projected.X > static_cast<float>(canvasSize.X) ||
        projected.Y > static_cast<float>(canvasSize.Y)) {
      continue;
    }

    HudWorldTag tag;
    tag.label = hudLabel(event->kind);
    tag.isTeam0 = event->is_team_0 != 0;
    tag.tier = hudTierForKind(event->kind);
    const float enter = hudEaseOut((now - event->start_time) / HUD_ENTER_SECONDS);
    tag.alpha = enter * (1.0f - hudEaseIn(1.0f - (visibleUntil - now) / HUD_EXIT_SECONDS));
    if (hudIsSpan(*event)) {
      tag.span = true;
      tag.live = now < event->end_time;
      tag.detail = hudDurationText(std::min(now, event->end_time) - event->start_time);
      if (event->kind == SaMechanicKindFlipReset && !tag.live) {
        tag.detail = "USED " + tag.detail;
      }
    }
    tag.stack = tagsPerCar[player]++;
    tag.x = projected.X / static_cast<float>(canvasSize.X);
    tag.y = projected.Y / static_cast<float>(canvasSize.Y);
    tag.alpha = std::clamp(tag.alpha, 0.0f, 1.0f);
    frame.tags.push_back(std::move(tag));
  }
}

void SubtrActorPlugin::render(CanvasWrapper canvas) {
  HudFrame frame;
  const Vector2 canvasSize = canvas.GetSize();
  const bool overlayEnabled = cvarBool("subtr_actor_overlay_enabled", true);
  const bool inSession = gameWrapper->IsInReplay() || gameWrapper->IsInGame();
  if (!overlayEnabled || !inSession || canvasSize.Y <= 0) {
    publishHudFrame(std::move(frame));
    return;
  }

  frame.visible = true;
  frame.scale = overlayScale();
  auto xCvar = cvarManager->getCvar("subtr_actor_hud_x");
  auto yCvar = cvarManager->getCvar("subtr_actor_hud_y");
  frame.anchorX =
      std::clamp(static_cast<bool>(xCvar) ? xCvar.getFloatValue() : 0.985f, 0.0f, 1.0f);
  frame.anchorY =
      std::clamp(static_cast<bool>(yCvar) ? yCvar.getFloatValue() : 0.15f, 0.0f, 1.0f);
  ensureHudFonts(frame, frame.scale * static_cast<float>(canvasSize.Y) / 1080.0f);

  if (const std::optional<float> now = hudNowSeconds()) {
    buildHudToasts(frame, *now);
    buildHudWorldTags(frame, *now, canvas);
  }

  if (cvarBool("subtr_actor_status_overlay_enabled", true) && !hudStatusText.empty()) {
    const float statusAge =
        std::chrono::duration<float>(std::chrono::steady_clock::now() - hudStatusSince).count();
    frame.status = hudStatusText;
    frame.statusBusy = hudStatusBusy;
    frame.statusAlpha =
        hudStatusBusy ? 1.0f : std::clamp((hudStatusHoldSeconds - statusAge) / 0.6f, 0.0f, 1.0f);
  }

  publishHudFrame(std::move(frame));
}
