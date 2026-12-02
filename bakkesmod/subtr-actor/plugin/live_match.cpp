// Included by SubtrActorPlugin.cpp; shares the plugin translation unit.
SubtrActorPlugin::LiveMatch SubtrActorPlugin::liveMatch() {
  if (gameWrapper->IsInReplay()) {
    return {};
  }
  const bool online = gameWrapper->IsInOnlineGame();
  ServerWrapper game = online ? gameWrapper->GetOnlineGame() : gameWrapper->GetCurrentGameState();
  if (game.IsNull()) {
    game = online ? gameWrapper->GetCurrentGameState() : gameWrapper->GetOnlineGame();
  }
#ifdef SUBTR_ACTOR_TESTBED
  const bool simulate = cvarBool("subtr_actor_simulate_client", false);
#else
  constexpr bool simulate = false;
#endif
  const bool inGame = gameWrapper->IsInGame();
  if (game.IsNull() && inGame && !online && !simulate) {
    game = gameWrapper->GetGameEventAsServer();
  }
  if (game.IsNull()) {
    return {game, (inGame || online) ? LiveMode::Waiting : LiveMode::None};
  }
  if (!game.HasAuthority()) {
    return {game, LiveMode::Client};
  }
  if (!inGame && !online && !gameWrapper->IsInFreeplay() && !gameWrapper->IsInCustomTraining()) {
    return {};
  }
  return {game, simulate ? LiveMode::SimulatedClient : LiveMode::Host};
}

ReplayServerWrapper SubtrActorPlugin::replayForPlayback() {
  // The replay viewer also reports an online game; goal replays in a match,
  // host or client, do not report a replay.
  return gameWrapper->IsInReplay() ? gameWrapper->GetGameEventAsReplay()
                                   : ReplayServerWrapper(0, 0, 0);
}

bool SubtrActorPlugin::inputScriptAllowed() {
  const auto match = liveMatch();
  if (match.mode != LiveMode::Host || gameWrapper->IsInOnlineGame()) {
    return false;
  }
  const auto host = gameWrapper->GetGameEventAsServer();
  return !host.IsNull() && host.memory_address == match.game.memory_address;
}

float SubtrActorPlugin::sampleTime(ServerWrapper game) {
  if (game.IsNull()) {
    return lastTime;
  }
  if (!clientSampling()) {
    return game.GetSecondsElapsed();
  }
  auto world = game.GetWorldInfo();
  const auto wall = std::chrono::steady_clock::now();
  const float wallDelta = std::chrono::duration<float>(wall - clientClockWall).count();
  clientClockWall = wall;
  const float worldTime = world.IsNull() ? -1.0f : world.GetTimeSeconds();
  const bool valid = worldTime >= 0.0f && std::isfinite(worldTime);
  const bool continuous = valid && clientWorldTime && worldTime >= *clientWorldTime;
  const float delta = continuous ? worldTime - *clientWorldTime : wallDelta;
  clientWorldTime = valid ? std::optional<float>(worldTime) : std::nullopt;
  clientTime += delta;
  return clientTime;
}

bool SubtrActorPlugin::clientSoccar(ServerWrapper game) {
  // Private and LAN matches can use any rules.
  auto playlist = game.GetPlaylist();
  const int id = playlist.IsNull() ? -1 : playlist.GetPlaylistId();
  switch (static_cast<PlaylistIds>(id)) {
    case PlaylistIds::Duel:
    case PlaylistIds::Doubles:
    case PlaylistIds::Standard:
    case PlaylistIds::Chaos:
    case PlaylistIds::RankedSoloDuel:
    case PlaylistIds::RankedTeamDoubles:
    case PlaylistIds::RankedStandard:
      return true;
    case PlaylistIds::Training:
    case PlaylistIds::CoopVsAI:
    case PlaylistIds::Season:
    case PlaylistIds::PrivateMatch:
    case PlaylistIds::Tournament:
    case PlaylistIds::AutoTournament:
    case PlaylistIds::OfflineSplitscreen:
    case PlaylistIds::Casual:
    case PlaylistIds::Unknown:
    case static_cast<PlaylistIds>(-1):
      break;
    default:
      if (playlist.IsNull() || !playlist.IsLanMatch()) {
        return false;
      }
  }
  return activeMode == LiveMode::SimulatedClient || cvarBool("subtr_actor_client_soccar", false);
}

void SubtrActorPlugin::updateClientFeeds(const SaLiveFrame &frame, CarWrapper localCar) {
  ClientFeeds feeds{};
  feeds.pads = !sampledPadStates.empty();
  feeds.ball = frame.has_ball != 0;
  for (const auto &player : sampledPlayers) {
    feeds.boost |= player.has_rigid_body && player.boost_amount >= 0.0f;
    feeds.cars |= player.has_rigid_body != 0;
    feeds.scoreboard |= player.has_match_stats != 0;
    if (player.player_index == localSampleIndex && player.has_rigid_body && !localCar.IsNull()) {
      feeds.localCar = true;
      auto sim = localCar.GetVehicleSim();
      if (!sim.IsNull()) {
        auto wheels = sim.GetWheels();
        feeds.wheels = !wheels.IsNull() && wheels.Count() == 4;
      }
    }
  }
  clientFeeds = feeds;
  if (reportedFeeds.insert(feeds).second) {
    cvarManager->log(std::format(
        "subtr-actor: client feeds scoreboard={} touches={} localControls={} "
        "localWheelContacts={} readableBoost={} sampledPads={} demos=car-loss-or-ticker",
        feeds.scoreboard, feeds.ball && feeds.cars, feeds.localCar, feeds.wheels, feeds.boost, feeds.pads));
  }
}
