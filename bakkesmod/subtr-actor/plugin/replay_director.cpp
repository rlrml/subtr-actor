// Included by SubtrActorPlugin.cpp; shares the plugin translation unit.
// Test-bed replay director: scripted camera, speed and viewer HUD control for
// video captures. Cues fire on replay frames, so a shot plays back the same
// way every time it is recorded.
#ifdef SUBTR_ACTOR_TESTBED
namespace {

// The sync strip encodes the replay frame in the top-left corner of the
// picture: a white and a black guard cell, then DIRECTOR_SYNC_BITS cells, most
// significant bit first, then a white guard cell.
constexpr int DIRECTOR_SYNC_BITS = 20;
constexpr float DIRECTOR_SYNC_CELL_WIDTH = 6.0f;
constexpr float DIRECTOR_SYNC_CELL_HEIGHT = 4.0f;

std::vector<float> directorNumbers(const std::string &text) {
  std::vector<float> numbers;
  size_t start = 0;
  while (start <= text.size()) {
    const size_t end = std::min(text.find(',', start), text.size());
    numbers.push_back(static_cast<float>(std::atof(text.substr(start, end - start).c_str())));
    start = end + 1;
  }
  return numbers;
}

} // namespace

void SubtrActorPlugin::directorTick() {
  if (!gameWrapper->IsInReplay()) {
    director.syncFrame = -1;
    return;
  }
  ReplayServerWrapper replayServer = replayForPlayback();
  if (replayServer.IsNull()) {
    return;
  }
  const int frame = replayServer.GetCurrentReplayFrame();
  director.syncFrame = director.sync ? frame : -1;

  // A seek lands on a keyframe and plays forward, so cues only arm once
  // playback has reached the frame the shot starts on.
  while (director.nextCue < director.cues.size() &&
         director.cues[director.nextCue].frame <= frame) {
    const auto cue = director.cues[director.nextCue++];
    directorApply(cue.key, cue.value, cue.rampFrames);
  }

  if (director.slomoRampFrames > 0.0f) {
    const float progress = std::clamp(
        static_cast<float>(frame - director.slomoRampStartFrame) / director.slomoRampFrames, 0.0f,
        1.0f);
    const float eased = progress * progress * (3.0f - 2.0f * progress);
    auto viewer = gameWrapper->GetPlayerController().GetSpectatorHud().GetViewerData();
    if (!viewer.IsNull()) {
      viewer.SetSlomo(director.slomoRampFrom +
                      (director.slomoRampTo - director.slomoRampFrom) * eased);
    }
    if (progress >= 1.0f) {
      director.slomoRampFrames = 0.0f;
    }
  }

  if (director.cameraLocked) {
    CameraWrapper camera = gameWrapper->GetCamera();
    if (!camera.IsNull()) {
      camera.SetLocation(director.cameraLocation);
      camera.SetRotation(director.cameraRotation);
      if (director.cameraFov > 0.0f) {
        camera.SetFOV(director.cameraFov);
      }
    }
  }
}

void SubtrActorPlugin::directorApply(const std::string &key, const std::string &value,
                                     float rampFrames) {
  ReplayServerWrapper replayServer = replayForPlayback();
  PlayerControllerWrapper controller = gameWrapper->GetPlayerController();
  if (replayServer.IsNull() || controller.IsNull()) {
    return;
  }
  SpectatorHUDWrapper hud = controller.GetSpectatorHud();
  if (hud.IsNull()) {
    return;
  }
  auto viewer = hud.GetViewerData();
  if (viewer.IsNull()) {
    return;
  }
  const float number = static_cast<float>(std::atof(value.c_str()));
  const unsigned int flag = number != 0.0f ? 1 : 0;
  if (key == "slomo") {
    if (rampFrames > 0.0f) {
      director.slomoRampFrom = viewer.GetSlomo();
      director.slomoRampTo = number;
      director.slomoRampStartFrame = replayServer.GetCurrentReplayFrame();
      director.slomoRampFrames = rampFrames;
    } else {
      director.slomoRampFrames = 0.0f;
      viewer.SetSlomo(number);
    }
  } else if (key == "paused") {
    viewer.SetPausedForScrub(flag);
  } else if (key == "replay_hud") {
    viewer.SetShowReplayHUD(flag);
  } else if (key == "match_hud") {
    viewer.SetShowMatchInfoHUD(flag);
  } else if (key == "names") {
    viewer.SetShowPlayerNames(flag);
  } else if (key == "fov") {
    viewer.SetFOV(number);
  } else if (key == "camera") {
    viewer.SetCameraMode(value);
  } else if (key == "focus") {
    viewer.SetFocusActorString(value);
    hud.SetFocusActorString(value);
  } else if (key == "player") {
    // Focus by display name; the viewer addresses players by platform id.
    auto pris = replayServer.GetPRIs();
    for (int index = 0; index < pris.Count(); ++index) {
      PriWrapper pri = pris.Get(index);
      if (pri.IsNull() || pri.GetPlayerName().ToString() != value) {
        continue;
      }
      const std::string focus = "Player_" + pri.GetUniqueIdWrapper().GetIdString();
      viewer.SetFocusActorString(focus);
      hud.SetFocusActorString(focus);
      return;
    }
    cvarManager->log("subtr-actor: director: no player named " + value);
  } else if (key == "frame") {
    replayServer.SkipToFrame(static_cast<int>(number));
  } else if (key == "play_from") {
    replayServer.StartPlaybackAtFrame(static_cast<int>(number));
  } else if (key == "cam_lock") {
    const auto numbers = directorNumbers(value);
    director.cameraLocked = numbers.size() >= 6;
    if (director.cameraLocked) {
      director.cameraLocation = Vector{numbers[0], numbers[1], numbers[2]};
      director.cameraRotation = Rotator{static_cast<int>(numbers[3]), static_cast<int>(numbers[4]),
                                        static_cast<int>(numbers[5])};
      director.cameraFov = numbers.size() > 6 ? numbers[6] : 0.0f;
    }
  } else if (key == "sync") {
    director.sync = flag != 0;
  } else if (key == "exec") {
    cvarManager->executeCommand(value, false);
  } else if (key == "mark") {
    cvarManager->log(std::format(
        "subtr-actor: director: mark {} frame={} time={:.3f}", value,
        replayServer.GetCurrentReplayFrame(), replayServer.GetReplayTimeElapsed()));
  } else {
    cvarManager->log("subtr-actor: director: unknown key " + key);
  }
}

void SubtrActorPlugin::directorCommand(std::vector<std::string> params) {
  const std::string usage =
      "subtr-actor: usage: subtr_actor_director status | clear | set <key> <value> [ramp_frames] | "
      "cue <frame> <key> <value> [ramp_frames]";
  if (params.size() < 2) {
    cvarManager->log(usage);
    return;
  }
  if (!gameWrapper->IsInReplay()) {
    cvarManager->log("subtr-actor: director: not in replay playback");
    return;
  }
  const std::string &action = params[1];
  if (action == "clear") {
    director.cues.clear();
    director.nextCue = 0;
    director.slomoRampFrames = 0.0f;
    director.cameraLocked = false;
  } else if (action == "set" && params.size() >= 4) {
    directorApply(params[2], params[3],
                  params.size() > 4 ? static_cast<float>(std::atof(params[4].c_str())) : 0.0f);
  } else if (action == "cue" && params.size() >= 5) {
    director.cues.push_back(DirectorCue{
        std::atoi(params[2].c_str()), params[3], params[4],
        params.size() > 5 ? static_cast<float>(std::atof(params[5].c_str())) : 0.0f});
    std::stable_sort(
        director.cues.begin() + static_cast<std::ptrdiff_t>(director.nextCue), director.cues.end(),
        [](const DirectorCue &left, const DirectorCue &right) { return left.frame < right.frame; });
  } else if (action == "status") {
    ReplayServerWrapper replayServer = replayForPlayback();
    PlayerControllerWrapper controller = gameWrapper->GetPlayerController();
    if (replayServer.IsNull() || controller.IsNull()) {
      return;
    }
    SpectatorHUDWrapper hud = controller.GetSpectatorHud();
    auto viewer = hud.IsNull() ? ReplayViewerDataWrapper(0) : hud.GetViewerData();
    if (viewer.IsNull()) {
      cvarManager->log("subtr-actor: director: no replay viewer");
      return;
    }
    std::string modes;
    for (const auto &mode : viewer.GetCameraModes()) {
      modes += std::format("{}{}{}", modes.empty() ? "" : "|", mode.name, mode.disabled ? "!" : "");
    }
    CameraWrapper camera = gameWrapper->GetCamera();
    const Vector location = camera.IsNull() ? Vector{} : camera.GetLocation();
    const Rotator rotation = camera.IsNull() ? Rotator{} : camera.GetRotation();
    cvarManager->log(std::format(
        "subtr-actor: director: frame={} time={:.3f} fps={} slomo={:.2f} paused={} camera={} "
        "focus={} fov={:.1f} hud={}{}{} cues={}/{} cam={:.0f},{:.0f},{:.0f},{},{},{},{:.1f} "
        "state={} modes={}",
        replayServer.GetCurrentReplayFrame(), replayServer.GetReplayTimeElapsed(),
        replayServer.GetReplayFPS(), viewer.GetSlomo(), viewer.GetbPausedForScrub(),
        viewer.GetCameraMode(), viewer.GetFocusActorString(), viewer.GetFOV(),
        viewer.GetbShowReplayHUD(), viewer.GetbShowMatchInfoHUD(), viewer.GetbShowPlayerNames(),
        director.nextCue, director.cues.size(), location.X, location.Y, location.Z, rotation.Pitch,
        rotation.Yaw, rotation.Roll, camera.IsNull() ? 0.0f : camera.GetFOV(),
        camera.IsNull() ? "" : camera.GetCameraState(), modes));
    auto pris = replayServer.GetPRIs();
    for (int index = 0; index < pris.Count(); ++index) {
      PriWrapper pri = pris.Get(index);
      if (pri.IsNull()) {
        continue;
      }
      cvarManager->log(std::format(
          "subtr-actor: director: player team={} name={} id={}", pri.GetTeamNum(),
          pri.GetPlayerName().ToString(), pri.GetUniqueIdWrapper().GetIdString()));
    }
  } else {
    cvarManager->log(usage);
  }
}

// Render thread.
void SubtrActorPlugin::renderDirectorSync() {
  const int frame = director.syncFrame;
  if (frame < 0) {
    return;
  }
  ImDrawList *drawList = ImGui::GetForegroundDrawList();
  const ImU32 white = IM_COL32(255, 255, 255, 255);
  const ImU32 black = IM_COL32(0, 0, 0, 255);
  auto cell = [&](int index, bool lit) {
    const float left = static_cast<float>(index) * DIRECTOR_SYNC_CELL_WIDTH;
    drawList->AddRectFilled(
        ImVec2(left, 0.0f), ImVec2(left + DIRECTOR_SYNC_CELL_WIDTH, DIRECTOR_SYNC_CELL_HEIGHT),
        lit ? white : black);
  };
  cell(0, true);
  cell(1, false);
  for (int bit = 0; bit < DIRECTOR_SYNC_BITS; ++bit) {
    cell(2 + bit, ((frame >> (DIRECTOR_SYNC_BITS - 1 - bit)) & 1) != 0);
  }
  cell(2 + DIRECTOR_SYNC_BITS, true);
}
#endif
