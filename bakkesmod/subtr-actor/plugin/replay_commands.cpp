// Included by SubtrActorPlugin.cpp; shares the plugin translation unit.
void SubtrActorPlugin::playReplayCommand(std::vector<std::string> params) {
  if (params.size() < 2) {
    cvarManager->log("subtr-actor: usage: subtr_actor_play_replay <replay_path> [start_seconds]");
    return;
  }

  if (gameWrapper->IsInOnlineGame() || (liveMatch().mode != LiveMode::None && !inputScriptAllowed())) {
    cvarManager->log("subtr-actor: leave the live match before opening a replay");
    return;
  }
  const std::filesystem::path replayPath = std::filesystem::u8path(params[1]);
  std::error_code error;
  if (!std::filesystem::is_regular_file(replayPath, error)) {
    cvarManager->log(std::format("subtr-actor: replay file not found: {}", params[1]));
    return;
  }

  float startSeconds = 0.0f;
  if (params.size() > 2) {
    startSeconds = std::max(0.0f, static_cast<float>(std::atof(params[2].c_str())));
  }

  cvarManager->log(std::format(
      "subtr-actor: playing replay {} from {:.1f}s",
      replayPath.string(),
      startSeconds));
  if (startSeconds > 0.0f) {
    gameWrapper->PlayReplayFromTime(replayPath.wstring(), startSeconds);
  } else {
    gameWrapper->PlayReplay(replayPath.wstring());
  }
}

void SubtrActorPlugin::replaySeekCommand(std::vector<std::string> params) {
  if (params.size() < 2) {
    cvarManager->log("subtr-actor: usage: subtr_actor_replay_seek <seconds>");
    return;
  }
  if (!gameWrapper->IsInReplay()) {
    cvarManager->log("subtr-actor: replay seek requested outside replay playback");
    return;
  }
  ReplayServerWrapper replayServer = replayForPlayback();
  if (replayServer.IsNull()) {
    cvarManager->log("subtr-actor: replay seek requested but replay playback is unavailable");
    return;
  }
  const float seconds = std::max(0.0f, static_cast<float>(std::atof(params[1].c_str())));
  replayServer.StartPlaybackAtTime(seconds);
  cvarManager->log(std::format("subtr-actor: replay playback moved to {:.1f}s", seconds));
}

void SubtrActorPlugin::replayStatusCommand(std::vector<std::string>) {
  if (!gameWrapper->IsInReplay()) {
    cvarManager->log("subtr-actor: replay status: not in replay playback");
    return;
  }
  ReplayServerWrapper replayServer = replayForPlayback();
  if (replayServer.IsNull()) {
    cvarManager->log("subtr-actor: replay status: replay playback is unavailable");
    return;
  }
  const size_t annotationCount =
      replayAnnotations && replayAnnotationCount ? replayAnnotationCount(replayAnnotations) : 0;
  cvarManager->log(std::format(
      "subtr-actor: replay status: time={:.2f}s frame={} annotations={} loaded={} "
      "load_failed={} recent_events={} path={}",
      replayServer.GetReplayTimeElapsed(),
      replayServer.GetCurrentReplayFrame(),
      annotationCount,
      replayAnnotations != nullptr,
      replayAnnotationLoadFailed,
      recentUiEvents.size(),
      replayAnnotationPath));
}
