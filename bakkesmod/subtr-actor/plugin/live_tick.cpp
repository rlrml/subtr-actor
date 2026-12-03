// Included by SubtrActorPlugin.cpp; shares the plugin translation unit.
void SubtrActorPlugin::renderLayoutConfigControls(const char *idSuffix, bool fullWidth) {
  ImGui::PushID(idSuffix);
  auto buttonSize = [fullWidth]() {
    return ImVec2{fullWidth ? ImGui::GetContentRegionAvail().x : 0.0f, 0.0f};
  };
  if (ImGui::Button("Save layout", buttonSize())) {
    saveUiConfig();
  }
  if (!fullWidth) {
    ImGui::SameLine();
  }
  if (ImGui::Button("Reload layout", buttonSize())) {
    loadUiConfig();
  }
  if (ImGui::Button("Copy layout JSON", buttonSize())) {
    const std::string json = uiConfigJson();
    ImGui::SetClipboardText(json.c_str());
    cvarManager->log(std::format("subtr-actor: copied {} UI config bytes", json.size()));
  }
  if (!fullWidth) {
    ImGui::SameLine();
  }
  if (ImGui::Button("Copy layout cfg", buttonSize())) {
    const std::string json = uiConfigJson();
    const std::optional<std::string> encodedCfg = statsPlayerCfgFromJson(json);
    const std::string cfg = encodedCfg.value_or(std::format("#cfg={}", urlEncode(json)));
    ImGui::SetClipboardText(cfg.c_str());
    cvarManager->log(std::format("subtr-actor: copied {} UI config hash bytes", cfg.size()));
  }
  if (!fullWidth) {
    ImGui::SameLine();
  }
  if (ImGui::Button("Paste layout", buttonSize())) {
    const char *clipboardText = ImGui::GetClipboardText();
    if (clipboardText == nullptr || clipboardText[0] == '\0') {
      cvarManager->log("subtr-actor: clipboard does not contain UI config JSON or cfg");
    } else if (const std::optional<std::string> configJson =
                   statsPlayerCfgJsonFromClipboard(clipboardText)) {
      applyUiConfigJson(*configJson, "clipboard");
    } else {
      cvarManager->log(
          "subtr-actor: clipboard does not contain UI config JSON or a stats-player cfg value");
    }
  }
  ImGui::PopID();
}

float SubtrActorPlugin::sampleIntervalSeconds() {
  auto intervalCvar = cvarManager->getCvar("subtr_actor_sample_interval_ms");
  const float intervalMs =
      std::clamp(static_cast<bool>(intervalCvar) ? intervalCvar.getFloatValue() : 50.0f,
                 1.0f,
                 1000.0f);
  return intervalMs / 1000.0f;
}

float SubtrActorPlugin::overlayScale() {
  auto cvar = cvarManager->getCvar("subtr_actor_overlay_scale");
  return std::clamp(static_cast<bool>(cvar) ? cvar.getFloatValue() : 1.0f, 0.5f, 3.0f);
}

float SubtrActorPlugin::overlayMessageSeconds() {
  auto cvar = cvarManager->getCvar("subtr_actor_overlay_message_seconds");
  return std::clamp(static_cast<bool>(cvar) ? cvar.getFloatValue() : 3.0f, 0.5f, 30.0f);
}

int SubtrActorPlugin::overlayMaxMessages() {
  auto cvar = cvarManager->getCvar("subtr_actor_overlay_max_messages");
  return std::clamp(static_cast<bool>(cvar) ? cvar.getIntValue() : 8, 1, 30);
}

bool SubtrActorPlugin::profileTimingEnabled() {
  auto profileCvar = cvarManager->getCvar("subtr_actor_profile_enabled");
  return static_cast<bool>(profileCvar) && profileCvar.getBoolValue();
}

uint64_t SubtrActorPlugin::profileLogEvery() {
  auto logEveryCvar = cvarManager->getCvar("subtr_actor_profile_log_every");
  return static_cast<uint64_t>(
      std::max(1, static_cast<bool>(logEveryCvar) ? logEveryCvar.getIntValue() : 120));
}

void SubtrActorPlugin::recordProfileTiming(
    double samplingMs,
    double processingMs,
    double drainMs) {
  profileSampleCount += 1;
  profileSamplingMs += samplingMs;
  profileProcessingMs += processingMs;
  profileDrainMs += drainMs;

  const uint64_t logEvery = profileLogEvery();
  if (profileSampleCount < logEvery) {
    return;
  }

  const double divisor = static_cast<double>(profileSampleCount);
  cvarManager->log(std::format(
      "subtr-actor: live profile over {} samples: sample={:.3f}ms process={:.3f}ms "
      "drain={:.3f}ms total={:.3f}ms",
      profileSampleCount,
      profileSamplingMs / divisor,
      profileProcessingMs / divisor,
      profileDrainMs / divisor,
      (profileSamplingMs + profileProcessingMs + profileDrainMs) / divisor));
  resetProfileTiming();
}

void SubtrActorPlugin::resetProfileTiming() {
  profileSampleCount = 0;
  profileSamplingMs = 0.0;
  profileProcessingMs = 0.0;
  profileDrainMs = 0.0;
}

void SubtrActorPlugin::recordHudProfileTiming(double buildMs) {
  if (!profileTimingEnabled()) {
    hudProfileFrames = 0;
    hudProfileBuildMs = 0.0;
    hudProfileBuildMaxMs = 0.0;
    return;
  }
  hudProfileFrames += 1;
  hudProfileBuildMs += buildMs;
  hudProfileBuildMaxMs = std::max(hudProfileBuildMaxMs, buildMs);
  if (hudProfileFrames < profileLogEvery()) {
    return;
  }
  const uint64_t drawFrames = hudProfileDrawFrames.exchange(0);
  const uint64_t drawNanos = hudProfileDrawNanos.exchange(0);
  cvarManager->log(std::format(
      "subtr-actor: hud profile over {} frames: build={:.3f}ms max={:.3f}ms draw={:.3f}ms "
      "events={}",
      hudProfileFrames,
      hudProfileBuildMs / static_cast<double>(hudProfileFrames),
      hudProfileBuildMaxMs,
      drawFrames == 0 ? 0.0 : static_cast<double>(drawNanos) / 1e6 / static_cast<double>(drawFrames),
      hudEvents.size()));
  hudProfileFrames = 0;
  hudProfileBuildMs = 0.0;
  hudProfileBuildMaxMs = 0.0;
}

void SubtrActorPlugin::resetReplayAnnotations() {
  if (replayAnnotationJob) {
    // Never block the game thread on a running analysis; reap it later.
    abandonedReplayAnnotationJobs.push_back(std::move(*replayAnnotationJob));
    replayAnnotationJob.reset();
  }
  if (replayStatsJob) {
    abandonedReplayStatsJobs.push_back(std::move(*replayStatsJob));
    replayStatsJob.reset();
  }
  if (replayAnnotations && replayAnnotationsDestroy) {
    replayAnnotationsDestroy(replayAnnotations);
  }
  if (replayStats && replayStatsDestroy) {
    replayStatsDestroy(replayStats);
  }
  replayStats = nullptr;
  replayStatsLoadFailed = false;
  if (hudEventsAreReplay) {
    hudEvents.clear();
    hudEventsAreReplay = false;
  }
  if (hudStatusBusy) {
    setHudStatus("", false, 0.0f);
  }
  replayAnnotations = nullptr;
  replayAnnotationPath.clear();
  replayAnnotationLoadFailed = false;
  cachedReplayFrameJson.clear();
  cachedReplayFrameJsonTime = -1.0f;
  if (gameWrapper && gameWrapper->IsInReplay()) {
    sampledPlayers.clear();
    sampledPlayerNames.clear();
    playerNamesByIndex.clear();
    playerTeamsByIndex.clear();
  }
}

void SubtrActorPlugin::importReplayAnnotationPlayers(float replayTime) {
  if (!replayAnnotations || !replayAnnotationPlayerCount || !writeReplayAnnotationPlayers) {
    return;
  }

  const size_t playerCount = replayAnnotationPlayerCount(replayAnnotations);
  if (playerCount == 0) {
    return;
  }

  // Per-frame player stats make the Rust side build its full stats timeline
  // (seconds of work); only the workbench windows show them.
  if (workbenchRequested && writeReplayAnnotationFramePlayers) {
    std::vector<SaPlayerFrame> framePlayers(playerCount);
    const size_t copiedFramePlayers = writeReplayAnnotationFramePlayers(
        replayAnnotations,
        replayTime,
        framePlayers.data(),
        framePlayers.size());
    if (copiedFramePlayers > 0) {
      sampledPlayers.assign(framePlayers.begin(), framePlayers.begin() + copiedFramePlayers);
      sampledPlayerNames.clear();
      for (const SaPlayerFrame &player : sampledPlayers) {
        if (player.player_name != nullptr && player.player_name[0] != '\0') {
          playerNamesByIndex[player.player_index] = player.player_name;
        }
        playerTeamsByIndex[player.player_index] = player.is_team_0;
      }
      return;
    }
  }

  std::vector<SaReplayPlayerInfo> players(playerCount);
  const size_t copied =
      writeReplayAnnotationPlayers(replayAnnotations, players.data(), players.size());
  sampledPlayers.clear();
  sampledPlayerNames.clear();
  for (size_t i = 0; i < copied; i += 1) {
    const SaReplayPlayerInfo &player = players[i];
    if (player.name != nullptr && player.name[0] != '\0') {
      playerNamesByIndex[player.player_index] = player.name;
    }
    playerTeamsByIndex[player.player_index] = player.is_team_0;
    SaPlayerFrame frame{};
    frame.player_index = player.player_index;
    frame.player_name = player.name;
    frame.is_team_0 = player.is_team_0;
    sampledPlayers.push_back(frame);
  }
}

std::optional<std::string> SubtrActorPlugin::currentReplayPath(ReplayServerWrapper replayServer) {
  if (replayServer.IsNull()) {
    return std::nullopt;
  }
  ReplayWrapper replay = replayServer.GetReplay();
  if (replay.IsNull()) {
    return std::nullopt;
  }
  // ToString() is UTF-8. ToWideString() dereferences an empty string's null data.
  std::string replayPath = replay.GetFilePath().ToString();
  if (replayPath.empty()) {
    return std::nullopt;
  }

  if (isAbsoluteWindowsPath(replayPath)) {
    return normalizedReplayPathString(utf8Path(replayPath));
  }

  if (const auto path = existingReplayPathCandidate(utf8Path(replayPath))) {
    return pathUtf8(*path);
  }

  const wchar_t *userProfile = _wgetenv(L"USERPROFILE");
  if (userProfile != nullptr && *userProfile != L'\0') {
    const std::filesystem::path rocketLeagueDocuments =
        std::filesystem::path(userProfile) / "Documents" / "My Games" / "Rocket League";
    for (const auto &base : {
             rocketLeagueDocuments / "TAGame" / "Logs",
             rocketLeagueDocuments / "TAGame" / "Cache" / "WebCache",
             rocketLeagueDocuments,
         }) {
      if (const auto path = existingReplayPathCandidate(base / utf8Path(replayPath))) {
        return pathUtf8(*path);
      }
    }
  }

  return replayPath;
}

void SubtrActorPlugin::tickReplayAnnotations() {
  reapAbandonedReplayAnnotationJobs(false);
  if (!replayAnnotationsEnabled() || !replayAnnotationsCreate || !pollReplayAnnotations ||
      !gameWrapper->IsInReplay()) {
    if (replayAnnotations || replayAnnotationJob || !replayAnnotationPath.empty()) {
      resetReplayAnnotations();
    }
    return;
  }

  ReplayServerWrapper replayServer = replayForPlayback();
  if (replayServer.IsNull()) {
    return;
  }
  auto replayPath = currentReplayPath(replayServer);
  if (!replayPath) {
    return;
  }

  if (replayAnnotationPath != *replayPath) {
    resetReplayAnnotations();
    replayAnnotationPath = *replayPath;
  }
  if (!replayAnnotations) {
    if (replayAnnotationLoadFailed) {
      return;
    }
    if (!replayAnnotationJob) {
      startReplayAnnotationJob(replayAnnotationPath);
      return;
    }
    finishReplayAnnotationJob();
    if (!replayAnnotations) {
      return;
    }
  }

  tickReplayStatsJob();
  importReplayAnnotationPlayers(replayServer.GetReplayTimeElapsed());
  std::array<SaMechanicEvent, 64> replayEvents{};
  const size_t eventCount = pollReplayAnnotations(
      replayAnnotations,
      replayServer.GetReplayTimeElapsed(),
      replayEvents.data(),
      replayEvents.size());
  for (size_t i = 0; i < eventCount; i += 1) {
    pushEventMessage(replayEvents[i]);
  }
}

void SubtrActorPlugin::tickMechanicsReviewClipBoundary() {
  if (!mechanicsReviewClipActive) {
    return;
  }
  if (!gameWrapper->IsInReplay()) {
    mechanicsReviewClipActive = false;
    playbackPlaying = false;
    mechanicsReviewStatus = "Clip stopped because Rocket League left replay mode";
    return;
  }

  ReplayServerWrapper replayServer = replayForPlayback();
  if (replayServer.IsNull()) {
    mechanicsReviewClipActive = false;
    playbackPlaying = false;
    mechanicsReviewStatus = "Clip stopped because replay playback is unavailable";
    return;
  }

  const float currentTime = replayServer.GetReplayTimeElapsed();
  playbackCurrentTime = currentTime;
  if (currentTime < mechanicsReviewClipStartSeconds - 0.25f) {
    replayServer.StartPlaybackAtTime(mechanicsReviewClipStartSeconds);
    playbackCurrentTime = mechanicsReviewClipStartSeconds;
    playbackPlaying = true;
    mechanicsReviewStatus = std::format(
        "Returned to clip start at {:.2f}s",
        mechanicsReviewClipStartSeconds);
    return;
  }
  if (currentTime < mechanicsReviewClipEndSeconds - 0.025f) {
    return;
  }

  ReplayWrapper replay = replayServer.GetReplay();
  if (!replay.IsNull()) {
    replay.StopPlayback();
  }
  playbackCurrentTime = mechanicsReviewClipEndSeconds;
  playbackPlaying = false;
  mechanicsReviewClipActive = false;
  mechanicsReviewStatus =
      std::format("Finished clip at {:.2f}s", mechanicsReviewClipEndSeconds);
}

void SubtrActorPlugin::tickPostGameStatsPanel(ServerWrapper game) {
  const bool matchEnded = !game.IsNull() &&
      (game.GetbMatchEnded() != 0 || (!game.HasAuthority() && !game.GetMatchWinner().IsNull()));
  // The winners' podium comes first. The game's scoreboard appears together
  // with its next-match countdown, which is this state timer.
  const bool scoreboardShown =
      matchEnded && std::max(
                        game.GetGameStateTimeRemaining(),
                        game.GetReplicatedGameStateTimeRemaining()) > 0;
  if (scoreboardShown && !statsPanelBeforeAutoShow && liveProcessingEnabled() &&
      cvarBool("subtr_actor_stats_auto_show", true)) {
    statsPanelBeforeAutoShow = StatsPanelView{statsPanelOpen, statsPanelFullMatch, statsPanelPage};
    statsPanelOpen = true;
    statsPanelFullMatch = true;
    statsPanelPage = statsPanelScoringPage();
  } else if (!matchEnded && statsPanelBeforeAutoShow) {
    statsPanelOpen = statsPanelBeforeAutoShow->open;
    statsPanelFullMatch = statsPanelBeforeAutoShow->fullMatch;
    statsPanelPage = statsPanelBeforeAutoShow->page;
    statsPanelBeforeAutoShow.reset();
  }
  liveMatchEnded = matchEnded;
}

bool SubtrActorPlugin::processLiveSample(ServerWrapper game) {
  inputTickNumber += 1;
  const auto sampleStarted = std::chrono::steady_clock::now();
  SaLiveFrame frame = sampleFrame(game);
#ifdef SUBTR_ACTOR_TESTBED
  if (std::exchange(rejectNextLiveFrame, false) && inputScriptAllowed()) {
    frame.dt = -std::numeric_limits<float>::infinity();
  }
#endif
  const auto sampled = std::chrono::steady_clock::now();
#ifdef SUBTR_ACTOR_TESTBED
  auto record = cvarManager->getCvar("subtr_actor_record_frames");
  if (record.getBoolValue()) {
    if (!liveCapture.is_open()) {
      const auto path = gameWrapper->GetDataFolder() / "subtr-actor" /
          std::format("frames-{}.saf", std::chrono::system_clock::now().time_since_epoch().count());
      liveCapture.open(path, std::ios::binary);
      liveCapture.write(live_capture::magic, sizeof(live_capture::magic) - 1);
      using live_capture::Mode;
      const Mode mode = activeMode == LiveMode::SimulatedClient ? Mode::SimulatedClient
                        : clientSampling() ? Mode::Client : Mode::Host;
      live_capture::Writer{liveCapture}.value(mode);
      cvarManager->log(std::format("subtr-actor: recording live frames to {}", pathUtf8(path)));
    }
    if (clientSampling()) {
      live_capture::Writer{liveCapture}.value(localSampleIndex);
    }
    live_capture::Writer{liveCapture}.frame(frame, sampledDodgeTorques);
    if (!liveCapture) {
      cvarManager->log("subtr-actor: could not write live frame capture");
      liveCapture.close();
      record.setValue(0);
    }
  } else if (liveCapture.is_open()) {
    liveCapture.close();
  }
  const auto processStarted = std::chrono::steady_clock::now();
#else
  const auto processStarted = sampled;
#endif
  const SaPlayerDodgeTorque *torques =
      sampledDodgeTorques.empty() ? nullptr : sampledDodgeTorques.data();
  const int32_t processResult = clientSampling()
      ? processClientTorqueContactFrame(engine, &frame, localSampleIndex, torques,
                                        sampledDodgeTorques.size())
      : processTorqueContactFrame(engine, &frame, torques, sampledDodgeTorques.size());
  const auto drainStarted = std::chrono::steady_clock::now();
  if (processResult < 0) {
    // Only the first failure of a match is logged; a failing engine would
    // otherwise log every sample.
    if (!liveFrameFailureLogged) {
      liveFrameFailureLogged = true;
      auto error = engineLastErrorText();
      std::ranges::replace_if(error, [](char c) { return c == '\r' || c == '\n'; }, ' ');
      cvarManager->log(std::format(
          "subtr-actor: live frame {} rejected ({}): {}",
          frame.frame_number,
          processResult,
          error));
    }
    if (processResult == SA_PROCESS_FRAME_ENGINE_UNUSABLE) {
      cvarManager->log("subtr-actor: live analysis stopped until the next match");
      liveEngineUnusable = true;
      clearLiveAirDribblePreview();
      clearPendingFrameEvents();
    } else {
      // A rejected frame's hook events are sent again with the next sample.
      trimPendingFrameEvents();
    }
    return false;
  }
  if (processResult > 0 && !livePublishFailureLogged) {
    livePublishFailureLogged = true;
    cvarManager->log(std::format(
        "subtr-actor: publishing live events failed at frame {}, retrying with backoff: {}",
        frame.frame_number,
        engineLastErrorText()));
  }
  cachedStatsJson.clear();
  cachedStatsJsonFrameNumber = std::numeric_limits<uint64_t>::max();

  commitPendingFrameEvents();
  clearPendingFrameEvents();
  drainPendingEvents();
  const auto drainFinished = std::chrono::steady_clock::now();

  if (profileTimingEnabled()) {
    const double samplingMs =
        std::chrono::duration<double, std::milli>(sampled - sampleStarted).count();
    const double processingMs =
        std::chrono::duration<double, std::milli>(drainStarted - processStarted).count();
    const double drainMs =
        std::chrono::duration<double, std::milli>(drainFinished - drainStarted).count();
    recordProfileTiming(samplingMs, processingMs, drainMs);
  } else {
    resetProfileTiming();
  }
  return true;
}

std::string SubtrActorPlugin::engineLastErrorText() const {
  if (!engine || !engineLastError) {
    return "no description";
  }
  std::array<char, 512> text{};
  return engineLastError(engine, text.data(), text.size()) == 0 ? "no description"
                                                                : std::string(text.data());
}

void SubtrActorPlugin::trimPendingFrameEvents() {
  constexpr size_t limit = 512;
  auto trim = [](auto &events) {
    if (events.size() > limit) {
      events.erase(events.begin(), events.end() - static_cast<std::ptrdiff_t>(limit));
    }
  };
  trim(pendingTouches);
  trim(pendingDodgeRefreshes);
  trim(pendingBoostPadEvents);
  trim(pendingGoals);
  trim(pendingPlayerStatEvents);
  trim(pendingDemolishes);
}

bool SubtrActorPlugin::liveHookEventsAccepted(bool goal) {
  if (!liveProcessingEnabled() || liveMatchFinished || liveEngineUnusable) {
    return false;
  }
  auto match = liveMatch();
  return match.mode == LiveMode::Host && (goal || match.game.GetbMatchEnded() == 0);
}

void SubtrActorPlugin::startLiveMatch() {
  // Practice sessions have no match to export and can run for hours.
  const bool practice = gameWrapper->IsInFreeplay() || gameWrapper->IsInCustomTraining();
  setFrameHistoryLimit(engine, practice ? 0 : SA_DEFAULT_FRAME_HISTORY_LIMIT);
}

void SubtrActorPlugin::tick(std::string) {
  std::lock_guard<std::recursive_mutex> lock(stateMutex);
  if (!loaded || !engine) {
    return;
  }

  // A clip's boundary is checked from the tick after its seek.
  const bool seeked = applyPendingReplaySeek();
  tickReplayAnnotations();
  if (!seeked) {
    tickMechanicsReviewClipBoundary();
  }
  auto match = liveMatch();
  if (match.mode != LiveMode::Waiting) {
    tickPostGameStatsPanel(match.game);
  }
  if (match.mode == LiveMode::None && !gameWrapper->IsInReplay()) {
    lastSamplingDiagnostic.clear();
  } else if (match.mode == LiveMode::None || match.mode == LiveMode::Waiting || !liveProcessingEnabled()) {
    const std::string mode = gameWrapper->IsInReplay() ? "replay" :
        match.mode == LiveMode::Waiting ? "waiting" : match.mode == LiveMode::Host ? "host" :
        match.mode == LiveMode::SimulatedClient ? "simulated-client" : "client";
    const std::string reason = gameWrapper->IsInReplay() ? "replay playback" :
        match.mode == LiveMode::Waiting ? "waiting for match wrapper" : "disabled";
    const auto diagnostic = mode + " " + reason;
    if (lastSamplingDiagnostic != diagnostic) {
      cvarManager->log(std::format(
          "subtr-actor: live session mode={} sampling=inactive inGame={} online={} freeplay={} replay={} "
          "serverWrapper={} currentWrapper={} onlineWrapper={} capabilities=none reason={}",
          mode, gameWrapper->IsInGame(), gameWrapper->IsInOnlineGame(), gameWrapper->IsInFreeplay(),
          gameWrapper->IsInReplay(), !gameWrapper->GetGameEventAsServer().IsNull(),
          !gameWrapper->GetCurrentGameState().IsNull(), !gameWrapper->GetOnlineGame().IsNull(), reason));
      lastSamplingDiagnostic = diagnostic;
    }
  }

  if (!liveProcessingEnabled()) {
    if (wasInGame && engineReset) {
      finishAndDrainPendingEvents("live processing disabled");
      engineReset(engine);
      resetLiveState();
    }
    clearLiveAirDribblePreview();
    wasInGame = false;
    clearPendingFrameEvents();
    return;
  }

  if (match.mode == LiveMode::None) {
    if (wasInGame && engineReset) {
      if (!liveMatchFinished) {
        finishAndDrainPendingEvents("game exit");
      }
      engineReset(engine);
      resetLiveState();
    }
    clearLiveAirDribblePreview();
    wasInGame = false;
    return;
  }
  // A new match can load without IsInGame ever turning false (the next
  // match after a post-game screen, or `start` from inside a match). The
  // wrapper can also be briefly unavailable mid-match; that is not a new one.
  ServerWrapper gameEvent = match.game;
  if (gameEvent.IsNull()) {
    clearLiveAirDribblePreview();
    return;
  }
  const uintptr_t gameEventAddress = gameEvent.memory_address;
  const bool newMatch = !wasInGame || activeMode != match.mode || gameEventAddress != liveGameEventAddress ||
                        (liveMatchFinished && !liveMatchEnded);
  if (newMatch && engineReset) {
    if (wasInGame && clientSampling() && !liveMatchFinished) {
      finishAndDrainPendingEvents("client match replaced");
    }
    engineReset(engine);
    resetLiveState();
    startLiveMatch();
  }
  activeMode = match.mode;
  const bool mechanics = clientSampling() && clientSoccar(gameEvent);
  const bool capabilityChange = mechanics != clientMechanics;
  clientMechanics = mechanics;
  if (newMatch || capabilityChange || lastSamplingDiagnostic != "active") {
    const bool client = clientSampling();
    auto playlist = gameEvent.GetPlaylist();
    cvarManager->log(std::format(
        "subtr-actor: live session mode={} sampling=active inGame={} online={} freeplay={} replay={} authority={} "
        "serverWrapper={} currentWrapper={} onlineWrapper={} localCar={} ball={} cars={} pris={} "
        "worldClock={} playlist={} capabilities={}",
        client ? (activeMode == LiveMode::SimulatedClient ? "simulated-client" : "client") : "host",
        gameWrapper->IsInGame(), gameWrapper->IsInOnlineGame(), gameWrapper->IsInFreeplay(), gameWrapper->IsInReplay(), gameEvent.HasAuthority(),
        activeMode == LiveMode::SimulatedClient ? "ignored" : gameWrapper->GetGameEventAsServer().IsNull() ? "null" : "present",
        !gameWrapper->GetCurrentGameState().IsNull(), !gameWrapper->GetOnlineGame().IsNull(),
        !gameWrapper->GetLocalCar().IsNull(), !gameEvent.GetBall().IsNull(),
        !gameEvent.GetCars().IsNull(), !gameEvent.GetPRIs().IsNull(), !gameEvent.GetWorldInfo().IsNull(),
        playlist.IsNull() ? -1 : playlist.GetPlaylistId(),
        !client ? "hooks,all-car-controls,wheels,scoreboard" :
        clientMechanics ? "sampled-touches,local-wheels/controls,replicated-car-components,pad-state/boost-gain/pad-crossing,scoreboard,car-loss-or-ticker-demos" :
                          "scoreboard,ticker-demos-if-delivered; soccar mechanics unavailable"));
    lastSamplingDiagnostic = "active";
  }
  wasInGame = true;
  liveGameEventAddress = gameEventAddress;

  if (liveEngineUnusable) {
    clearLiveAirDribblePreview();
    return;
  }

  // Bots keep driving on the post-game screen; that is not match play. One
  // last sample delivers the hook events and scoreboard since the previous one.
  if (liveMatchEnded) {
    if (!liveMatchFinished) {
      processLiveSample(gameEvent);
      finishAndDrainPendingEvents("match end");
      if (liveCapture.is_open()) {
        liveCapture.close();
      }
      liveMatchFinished = true;
      clearPendingFrameEvents();
    }
    clearLiveAirDribblePreview();
    return;
  }

  {
    const float now = sampleTime(gameEvent);
    if (lastProcessedGameTime && now >= *lastProcessedGameTime &&
        now - *lastProcessedGameTime < sampleIntervalSeconds()) {
      return;
    }
    lastProcessedGameTime = now;
  }

  processLiveSample(gameEvent);
}
