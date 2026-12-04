// Included by SubtrActorPlugin.cpp; shares the plugin translation unit.
std::optional<std::string> SubtrActorPlugin::statsPlayerCfgJsonFromClipboard(
    std::string_view clipboardText) {
  const std::optional<std::string> value = statsPlayerCfgValueFromClipboard(clipboardText);
  if (!value) {
    return std::nullopt;
  }

  const size_t firstByte = value->find_first_not_of(" \t\r\n");
  if (firstByte == std::string::npos) {
    return std::nullopt;
  }
  if ((*value)[firstByte] == '{') {
    return value->substr(firstByte);
  }

  if (!decodedStatsPlayerConfigJsonLen || !writeDecodedStatsPlayerConfigJson) {
    return std::nullopt;
  }

  const std::string encoded = value->substr(firstByte);
  if (encoded.find('\0') != std::string::npos) {
    return std::nullopt;
  }
  const size_t byteCount = decodedStatsPlayerConfigJsonLen(encoded.c_str());
  if (byteCount == 0) {
    return std::nullopt;
  }

  std::string json(byteCount, '\0');
  const size_t written = writeDecodedStatsPlayerConfigJson(
      encoded.c_str(),
      reinterpret_cast<uint8_t *>(json.data()),
      json.size());
  if (written == 0 || written > json.size()) {
    return std::nullopt;
  }
  json.resize(written);
  const size_t jsonFirstByte = json.find_first_not_of(" \t\r\n");
  if (jsonFirstByte == std::string::npos || json[jsonFirstByte] != '{') {
    return std::nullopt;
  }
  return json.substr(jsonFirstByte);
}

std::optional<std::string> SubtrActorPlugin::statsPlayerCfgFromJson(const std::string &json) {
  if (!encodedStatsPlayerConfigLen || !writeEncodedStatsPlayerConfig ||
      json.find('\0') != std::string::npos) {
    return std::nullopt;
  }

  const size_t byteCount = encodedStatsPlayerConfigLen(json.c_str());
  if (byteCount == 0) {
    return std::nullopt;
  }

  std::string encoded(byteCount, '\0');
  const size_t written = writeEncodedStatsPlayerConfig(
      json.c_str(),
      reinterpret_cast<uint8_t *>(encoded.data()),
      encoded.size());
  if (written == 0 || written > encoded.size()) {
    return std::nullopt;
  }
  encoded.resize(written);
  return std::format("#cfg={}", encoded);
}

std::string SubtrActorPlugin::webUiStatIdForWindow(
    const UiStatsWindow &window,
    const UiStatsWindow::Entry &entry) const {
  const std::string localStatId = normalizeUiStatId(entry.stat_id);
  const auto coreField = coreStatsPlayerField(localStatId);
  if (!coreField) {
    return localStatId;
  }

  const UiStatDefinition *definition = localUiStatDefinition(localStatId);
  if (!definition) {
    return localStatId;
  }

  bool preferTeamScope = false;
  switch (window.kind) {
  case UiStatsWindowKind::Team:
  case UiStatsWindowKind::AllTeams:
    preferTeamScope = true;
    break;
  case UiStatsWindowKind::AdHoc:
    preferTeamScope = entry.target_id == "blue" || entry.target_id == "orange";
    break;
  default:
    preferTeamScope = false;
    break;
  }

  if (preferTeamScope && definition->team) {
    return std::format("team:core.{}", *coreField);
  }
  if (definition->player) {
    return std::format("player:core.{}", *coreField);
  }
  if (definition->team) {
    return std::format("team:core.{}", *coreField);
  }
  return localStatId;
}

std::optional<uint32_t> SubtrActorPlugin::playerIndexForTargetId(
    std::string_view targetId) const {
  if (const auto parsedPlayerIndex = parseUnsignedIntegerString(targetId)) {
    return *parsedPlayerIndex;
  }
  if (const auto uniquePlayerIndex = uniqueIdPlayerIndices.find(std::string{targetId});
      uniquePlayerIndex != uniqueIdPlayerIndices.end()) {
    return uniquePlayerIndex->second;
  }
  return std::nullopt;
}

std::string SubtrActorPlugin::webPlayerIdForIndex(uint32_t playerIndex) const {
  const auto uniqueId = playerUniqueIdsByIndex.find(playerIndex);
  if (uniqueId != playerUniqueIdsByIndex.end() && !uniqueId->second.empty()) {
    return uniqueId->second;
  }
  return std::to_string(playerIndex);
}

std::optional<std::string> SubtrActorPlugin::webPlayerIdForIndexIfKnown(
    uint32_t playerIndex) const {
  const auto uniqueId = playerUniqueIdsByIndex.find(playerIndex);
  if (uniqueId != playerUniqueIdsByIndex.end() && !uniqueId->second.empty()) {
    return uniqueId->second;
  }
  const auto sampledPlayer = std::find_if(
      sampledPlayers.begin(),
      sampledPlayers.end(),
      [playerIndex](const SaPlayerFrame &player) {
        return player.player_index == playerIndex;
      });
  if (sampledPlayer != sampledPlayers.end()) {
    return std::to_string(playerIndex);
  }
  return std::nullopt;
}

std::string SubtrActorPlugin::webPlayerIdForWindow(const UiStatsWindow &window) const {
  if (!window.selected_player_id.empty() &&
      !parseUnsignedIntegerString(window.selected_player_id)) {
    return window.selected_player_id;
  }
  return webPlayerIdForIndex(window.selected_player_index);
}

std::optional<std::string> SubtrActorPlugin::webPlayerIdForWindowConfig(
    const UiStatsWindow &window) const {
  if (!window.selected_player_id.empty()) {
    return window.selected_player_id;
  }
  return webPlayerIdForIndexIfKnown(window.selected_player_index);
}

void SubtrActorPlugin::resolveStatsWindowPlayerSelection(UiStatsWindow &window) {
  if (window.selected_player_id.empty()) {
    if (const auto playerId = webPlayerIdForIndexIfKnown(window.selected_player_index)) {
      window.selected_player_id = *playerId;
    }
    return;
  }
  if (const auto parsedPlayerIndex = parseUnsignedIntegerString(window.selected_player_id)) {
    window.selected_player_index = *parsedPlayerIndex;
    return;
  }
  if (const auto uniquePlayerIndex = uniqueIdPlayerIndices.find(window.selected_player_id);
      uniquePlayerIndex != uniqueIdPlayerIndices.end()) {
    window.selected_player_index = uniquePlayerIndex->second;
  }
}

void SubtrActorPlugin::onLoad() {
  cvarManager->registerCvar(
      "subtr_actor_enabled",
      "0",
      "Enable live subtr-actor frame processing and analysis graph evaluation.",
      true,
      true,
      0,
      true,
      1);
  cvarManager->registerCvar(
      "subtr_actor_overlay_enabled",
      "1",
      "Draw subtr-actor mechanic overlay messages.",
      true,
      true,
      0,
      true,
      1);
  cvarManager->registerCvar(
      "subtr_actor_replay_annotations_enabled",
      "1",
      "Draw annotations from normal replay processing while watching Rocket League replays.",
      true,
      true,
      0,
      true,
      1);
  cvarManager->registerCvar(
      "subtr_actor_status_overlay_enabled",
      "1",
      "Draw subtr-actor live processing status.",
      true,
      true,
      0,
      true,
      1);
  cvarManager->registerCvar(
      "subtr_actor_ui_enabled",
      "1",
      "Enable the interactive subtr-actor BakkesMod window interface.",
      true,
      true,
      0,
      true,
      1);
  cvarManager->registerCvar(
      "subtr_actor_hud_x",
      "0.985",
      "Horizontal HUD anchor as a fraction of the screen. Values below 0.5 left-align the feed.",
      true,
      true,
      0,
      true,
      1);
  cvarManager->registerCvar(
      "subtr_actor_hud_y",
      "0.24",
      "Vertical HUD anchor (top of the event feed) as a fraction of the screen.",
      true,
      true,
      0,
      true,
      1);
  cvarManager->registerCvar(
      "subtr_actor_hud_world_tags",
      "1",
      "Float a mechanic label over the car that performed it.",
      true,
      true,
      0,
      true,
      1);
  registerHudRouting();
  cvarManager->registerCvar(
      "subtr_actor_overlay_scale",
      "1",
      "Subtr-actor overlay text scale.",
      true,
      true,
      0.5,
      true,
      3);
  cvarManager->registerCvar(
      "subtr_actor_overlay_message_seconds",
      "3",
      "Seconds to keep subtr-actor event messages visible.",
      true,
      true,
      0.5,
      true,
      30);
  cvarManager->registerCvar(
      "subtr_actor_overlay_max_messages",
      "8",
      "Maximum subtr-actor event messages to keep on screen.",
      true,
      true,
      1,
      true,
      30);
  cvarManager->registerCvar(
      "subtr_actor_overlay_mechanics_enabled",
      "1",
      "Show individual mechanic events in the subtr-actor overlay.",
      true,
      true,
      0,
      true,
      1);
  cvarManager->registerCvar(
      "subtr_actor_overlay_team_events_enabled",
      "1",
      "Show team-level events in the subtr-actor overlay.",
      true,
      true,
      0,
      true,
      1);
  cvarManager->registerCvar(
      "subtr_actor_overlay_goal_context_enabled",
      "1",
      "Show goal-context events in the subtr-actor overlay.",
      true,
      true,
      0,
      true,
      1);
  cvarManager->registerCvar(
      "subtr_actor_overlay_event_types",
      "all",
      "Comma-separated overlay filter: all, mechanics, team, goal_context, or mechanic "
      "tokens like speed_flip,wavedash,half_flip.",
      true);
  cvarManager->registerCvar(
      "subtr_actor_stats_auto_show",
      "1",
      "Open the advanced stats panel with full-match totals when a live match ends.",
      true,
      true,
      0,
      true,
      1);
  cvarManager->registerCvar(
      "subtr_actor_stats_replace_scoreboard",
      "1",
      "Show the advanced stats panel while holding the in-match scoreboard binding.",
      true, true, 0, true, 1);
  cvarManager->registerCvar(
      "subtr_actor_client_soccar", "0", "Confirm standard soccar rules in a private or unclassified client match.",
      true, true, 0, true, 1);
  cvarManager->registerCvar(
      "subtr_actor_sample_interval_ms",
      "8",
      "Minimum elapsed game time between live frame samples.",
      true,
      true,
      1,
      true,
      1000);
#ifdef SUBTR_ACTOR_TESTBED
  cvarManager->registerCvar(
      "subtr_actor_simulate_client", "0", "Use client sampling on an authoritative game.",
      true, true, 0, true, 1, false);
  cvarManager->registerCvar(
      "subtr_actor_record_frames", "0", "Capture offline live frames for benchmarking.", true,
      true, 0, true, 1, false);
#endif
  cvarManager->registerCvar(
      "subtr_actor_profile_enabled",
      "0",
      "Log average live sampling, graph processing, and event drain timings.",
      true,
      true,
      0,
      true,
      1);
  cvarManager->registerCvar(
      "subtr_actor_profile_log_every",
      "120",
      "Number of processed live samples per profiling log line.",
      true,
      true,
      1,
      true,
      10000);

  loadUiConfig();

  loaded = loadRustLibrary();
  if (!loaded) {
    cvarManager->log("subtr-actor: failed to load subtr_actor_bakkesmod.dll");
    return;
  }

  gameWrapper->RegisterDrawable([this](CanvasWrapper canvas) { render(canvas); });
  cvarManager->registerNotifier(
      "subtr_actor_dump_graph",
      [this](std::vector<std::string> params) { dumpGraphJson(params); },
      "Writes graph metadata, timeline, events, frame, stats, and analysis node JSON. "
      "Pass 'finish' to flush delayed graph events first.",
      PERMISSION_ALL);
  cvarManager->registerNotifier(
      "subtr_actor_dump_stats_module",
      [this](std::vector<std::string> params) { dumpStatsModuleJson(params); },
      "Writes one named graph-backed stats module JSON. Usage: "
      "subtr_actor_dump_stats_module <module_name> [finish]",
      PERMISSION_ALL);
  cvarManager->registerNotifier(
      "subtr_actor_dump_stats_module_frame",
      [this](std::vector<std::string> params) { dumpStatsModuleFrameJson(params); },
      "Writes one named graph-backed stats module frame JSON. Usage: "
      "subtr_actor_dump_stats_module_frame <module_name> [finish]",
      PERMISSION_ALL);
  cvarManager->registerNotifier(
      "subtr_actor_dump_stats_module_config",
      [this](std::vector<std::string> params) { dumpStatsModuleConfigJson(params); },
      "Writes one named graph-backed stats module config JSON. Usage: "
      "subtr_actor_dump_stats_module_config <module_name> [finish]",
      PERMISSION_ALL);
  cvarManager->registerNotifier(
      "subtr_actor_dump_graph_output",
      [this](std::vector<std::string> params) { dumpGraphOutputJson(params); },
      std::string("Writes one named graph output JSON. Usage: ") + GRAPH_OUTPUT_USAGE,
      PERMISSION_ALL);
  cvarManager->registerNotifier(
      "subtr_actor_dump_analysis_node",
      [this](std::vector<std::string> params) { dumpAnalysisNodeJson(params); },
      "Writes one named graph-backed analysis node JSON. Usage: "
      "subtr_actor_dump_analysis_node <node_name> [finish]",
      PERMISSION_ALL);
  cvarManager->registerNotifier(
      "subtr_actor_dump_products",
      [this](std::vector<std::string> params) { dumpProductsJson(params); },
      "Writes Rocket League product metadata JSON from BakkesMod's item database. "
      "Defaults to body products only; pass 'all' to include every slot.",
      PERMISSION_ALL);
  cvarManager->registerNotifier(
      "subtr_actor_verify_graph",
      [this](std::vector<std::string> params) { verifyGraphRuntime(params); },
      "Calls the live graph outputs and every callable analysis node, logging byte sizes. "
      "Pass 'finish' to flush delayed graph events first; pass 'require_graph_events' "
      "or 'require_event_history' for strict event checks.",
      PERMISSION_ALL);
  cvarManager->registerNotifier(
      "subtr_actor_self_test_graph",
      [this](std::vector<std::string> params) { selfTestGraphRuntime(params); },
      "Feeds a synthetic live frame with every required event family, then runs "
      "strict graph verification against a temporary Rust engine. Pass 'dump' "
      "to also write synthetic graph JSON snapshots.",
      PERMISSION_ALL);
  cvarManager->registerNotifier(
      "subtr_actor_overlay_options",
      [this](std::vector<std::string>) {
        cvarManager->log(
            "subtr-actor overlay filters: all, mechanics, team, goal_context, speed_flip, "
            "half_flip, wavedash, ball_carry, air_dribble, ceiling_shot, wall_aerial, "
            "wall_aerial_shot, center, flip_reset, double_tap, flick, "
            "one_timer, pass, half_volley, pinch, whiff, bump, backboard, boost_pickup, demo, "
            "shot, save, assist, goal");
      },
      "Logs supported values for subtr_actor_overlay_event_types.",
      PERMISSION_ALL);
  cvarManager->registerNotifier(
      "subtr_actor_open_ui",
      [this](std::vector<std::string>) {
        {
          std::lock_guard<std::recursive_mutex> lock(stateMutex);
          workbenchRequested = true;
          uiWindowOpen = true;
          showLauncherWindow();
        }
        cvarManager->executeCommand("openmenu " + GetMenuName(), false);
      },
      "Opens the subtr-actor in-game launcher window.",
      PERMISSION_ALL);
  cvarManager->registerNotifier(
      "subtr_actor_toggle_ui",
      [this](std::vector<std::string>) {
        {
          std::lock_guard<std::recursive_mutex> lock(stateMutex);
          workbenchRequested = true;
          uiWindowOpen = true;
          if (uiLauncherOpen) {
            hideLauncherWindow();
          } else {
            showLauncherWindow();
          }
        }
        cvarManager->executeCommand("openmenu " + GetMenuName(), false);
      },
      "Toggles the subtr-actor in-game launcher window.",
      PERMISSION_ALL);
  cvarManager->registerNotifier(
      "subtr_actor_close_ui",
      [this](std::vector<std::string>) { closeWorkbench(); },
      "Closes the subtr-actor workbench windows; the passive HUD stays.",
      PERMISSION_ALL);
  cvarManager->registerNotifier(
      "subtr_actor_apply_ui_config",
      [this](std::vector<std::string> params) { applyUiConfigParams(std::move(params)); },
      "Applies a subtr-actor UI config. Usage: subtr_actor_apply_ui_config <json|cfg|url>",
      PERMISSION_ALL);
  cvarManager->registerNotifier(
      "subtr_actor_stats_toggle",
      [this](std::vector<std::string>) { statsPanelOpen = !statsPanelOpen; },
      "Shows or hides the advanced stats panel. Bind it to a key or controller button.",
      PERMISSION_ALL);
  cvarManager->registerNotifier(
      "subtr_actor_stats_next",
      [this](std::vector<std::string>) { stepStatsPanelPage(1); },
      "Advanced stats panel: next page (also PageDown / D-pad right while open).",
      PERMISSION_ALL);
  cvarManager->registerNotifier(
      "subtr_actor_stats_prev",
      [this](std::vector<std::string>) { stepStatsPanelPage(-1); },
      "Advanced stats panel: previous page (also PageUp / D-pad left while open).",
      PERMISSION_ALL);
  cvarManager->registerNotifier(
      "subtr_actor_stats_scope",
      [this](std::vector<std::string>) { statsPanelFullMatch = !statsPanelFullMatch; },
      "Advanced stats panel: switch between totals so far and full-match totals.",
      PERMISSION_ALL);
  cvarManager->registerCvar(
      "subtr_actor_stats_style",
      "table",
      "Advanced stats panel style: table or bars.",
      true);
  cvarManager->registerCvar(
      "subtr_actor_stats_timeline_events",
      "",
      "Events shown on the stats timeline, as event=on|off pairs separated by commas. "
      "Unlisted events are shown unless they are routed off.",
      true);
  cvarManager->registerNotifier(
      "subtr_actor_stats_timeline_next",
      [this](std::vector<std::string>) { stepStatsTimelineCursor(1); },
      "Stats timeline: select the next event in the key (also Down / D-pad down while open).",
      PERMISSION_ALL);
  cvarManager->registerNotifier(
      "subtr_actor_stats_timeline_prev",
      [this](std::vector<std::string>) { stepStatsTimelineCursor(-1); },
      "Stats timeline: select the previous event in the key (also Up / D-pad up while open).",
      PERMISSION_ALL);
  cvarManager->registerNotifier(
      "subtr_actor_stats_timeline_toggle",
      [this](std::vector<std::string>) { toggleStatsTimelineCursor(); },
      "Stats timeline: show or hide the selected event (also Enter / right stick click while open).",
      PERMISSION_ALL);
  cvarManager->registerNotifier(
      "subtr_actor_stats_timeline_event",
      [this](std::vector<std::string> params) { setHudTimelineEventCommand(std::move(params)); },
      "Shows or hides one event on the stats timeline. "
      "Usage: subtr_actor_stats_timeline_event <event> <on|off|default>",
      PERMISSION_ALL);
#ifdef SUBTR_ACTOR_TESTBED
  cvarManager->registerNotifier(
      "subtr_actor_lan_host", [this](std::vector<std::string> params) {
        if (params.size() != 3 || gameWrapper->IsInOnlineGame()) {
          return;
        }
        auto matchmaking = gameWrapper->GetMatchmakingWrapper();
        if (matchmaking.IsNull() || params[1].size() != 1 ||
            params[1][0] < '1' || params[1][0] > '4') {
          return;
        }
        CustomMatchSettings settings{};
        settings.MapName = params[2];
        settings.GameTags = "BotsHard";
        settings.MaxPlayerCount = 2 * (params[1][0] - '0');
        settings.ServerName = "Subtr Actor Test";
        matchmaking.CreateLanMatch(Region::USW, settings);
      }, "Host a LAN soccar match. Usage: subtr_actor_lan_host <team size> <map>", PERMISSION_ALL);
  cvarManager->registerNotifier(
      "subtr_actor_lan_join", [this](std::vector<std::string> params) {
        if (params.size() != 2 || gameWrapper->IsInOnlineGame()) {
          return;
        }
        auto matchmaking = gameWrapper->GetMatchmakingWrapper();
        if (!matchmaking.IsNull()) {
          matchmaking.JoinLanMatch(params[1], "");
        }
      }, "Join a test-bed LAN match. Usage: subtr_actor_lan_join <host:port>", PERMISSION_ALL);
  cvarManager->registerNotifier(
      "subtr_actor_offline_join", [this](auto params) { offlineJoinCommand(std::move(params)); },
      "Request or confirm the blue team in a new locally hosted bot match.", PERMISSION_ALL);
  cvarManager->registerNotifier(
      "subtr_actor_offline_clock", [this](std::vector<std::string> params) {
        if (params.size() != 2 || !inputScriptAllowed()) {
          return;
        }
        auto server = gameWrapper->GetGameEventAsServer();
        const int seconds = std::atoi(params[1].c_str());
        if (!server.IsNull() && seconds > 0 && seconds <= 300) {
          server.SetGameTimeRemaining(static_cast<float>(seconds));
          server.SetSecondsRemaining(seconds);
        }
      }, "Set remaining regulation seconds in a locally hosted match.", PERMISSION_ALL);
  cvarManager->registerNotifier(
      "subtr_actor_offline_reject", [this](auto) {
        if (inputScriptAllowed() && wasInGame) {
          rejectNextLiveFrame = true;
        }
      }, "Exercise the fatal engine error path on the next offline sample.", PERMISSION_ALL);
#endif
  cvarManager->registerNotifier(
      "subtr_actor_hud_status", [this](auto) { logHudStatus(); },
      "Log stats panel scope, clock, timeline selection and visible marks.", PERMISSION_ALL);
  cvarManager->registerNotifier(
      "subtr_actor_run_script",
      [this](std::vector<std::string> params) { runInputScriptCommand(std::move(params)); },
      "Freeplay or an offline match: places the car and ball and plays scripted controller inputs. "
      "Usage: subtr_actor_run_script <script_path>",
      PERMISSION_ALL);
  cvarManager->registerNotifier(
      "subtr_actor_hud_events",
      [this](std::vector<std::string> params) { logHudEventsCommand(std::move(params)); },
      "Logs the most recent events the HUD knows about. Usage: subtr_actor_hud_events [count]",
      PERMISSION_ALL);
  cvarManager->registerNotifier(
      "subtr_actor_play_replay",
      [this](std::vector<std::string> params) { playReplayCommand(std::move(params)); },
      "Plays a replay file. Usage: subtr_actor_play_replay <replay_path> [start_seconds]",
      PERMISSION_ALL);
  cvarManager->registerNotifier(
      "subtr_actor_replay_seek",
      [this](std::vector<std::string> params) { replaySeekCommand(std::move(params)); },
      "Moves replay playback. Usage: subtr_actor_replay_seek <seconds>",
      PERMISSION_ALL);
  cvarManager->registerNotifier(
      "subtr_actor_replay_status",
      [this](std::vector<std::string> params) { replayStatusCommand(std::move(params)); },
      "Logs replay playback time and replay annotation state.",
      PERMISSION_ALL);
  hookGameEvents();

  cvarManager->log("subtr-actor: mechanic overlay loaded");
}

void SubtrActorPlugin::onUnload() {
  {
    std::lock_guard<std::recursive_mutex> lock(stateMutex);
    statsKeyWindowClosed = true;
  }
  detachStatsKeyWindow();
  {
    std::lock_guard<std::recursive_mutex> lock(stateMutex);
    saveUiConfig();
    // The analysis threads run code from the Rust DLL, so they must finish
    // before it is unloaded.
    resetReplayAnnotations();
    reapAbandonedReplayAnnotationJobs(true);
  }
  publishHudFrame(HudFrame{});
  gameWrapper->UnregisterDrawables();
  unhookGameEvents();
  {
    std::lock_guard<std::recursive_mutex> lock(stateMutex);
    unloadRustLibrary();
  }
}

void SubtrActorPlugin::SetImGuiContext(uintptr_t ctx) {
  imguiContext = ctx;
  ImGui::SetCurrentContext(reinterpret_cast<ImGuiContext *>(ctx));
}

std::string SubtrActorPlugin::GetMenuName() {
  return "subtr-actor";
}

std::string SubtrActorPlugin::GetMenuTitle() {
  return "subtr-actor";
}

std::string SubtrActorPlugin::GetPluginName() {
  return "subtr-actor";
}

bool SubtrActorPlugin::ShouldBlockInput() {
  // The HUD is passive; only the opt-in workbench windows take input.
  if (!workbenchRequested) {
    return false;
  }
  const ImGuiIO &io = ImGui::GetIO();
  return io.WantCaptureMouse || io.WantCaptureKeyboard;
}

bool SubtrActorPlugin::IsActiveOverlay() {
  return false;
}

void SubtrActorPlugin::OnOpen() {
  std::lock_guard<std::recursive_mutex> lock(stateMutex);
  hudMenuOpen = true;
  uiWindowOpen = true;
  if (workbenchRequested) {
    showLauncherWindow();
  }
}

void SubtrActorPlugin::OnClose() {
  std::lock_guard<std::recursive_mutex> lock(stateMutex);
  hudMenuOpen = false;
  uiWindowOpen = false;
  // The passive HUD reopens the menu by itself; that must not bring the
  // workbench back.
  closeWorkbench();
}

void SubtrActorPlugin::closeWorkbench() {
  std::lock_guard<std::recursive_mutex> lock(stateMutex);
  if (!workbenchRequested) {
    return;
  }
  hideLauncherWindow();
  workbenchRequested = false;
  saveUiConfig();
}

namespace {

constexpr char SCOREBOARD_OPEN_EVENT[] = "Function TAGame.GFxData_GameEvent_TA.OnOpenScoreboard";
constexpr char SCOREBOARD_CLOSE_EVENT[] = "Function TAGame.GFxHUD_TA.CloseScoreboard";

}  // namespace

void SubtrActorPlugin::hookGameEvents() {
  gameWrapper->HookEvent(SCOREBOARD_OPEN_EVENT, [this](std::string) {
    std::lock_guard lock(stateMutex);
    auto game = liveMatch().game;
    statsScoreboardGame = statsScoreboardAvailable(game) ? game.memory_address : 0;
  });
  gameWrapper->HookEvent(SCOREBOARD_CLOSE_EVENT, [this](std::string) {
    std::lock_guard lock(stateMutex);
    statsScoreboardGame = 0;
  });
  // A frame hook rather than a SetTimeout loop: a pending timeout would call
  // into this DLL after `plugin unload` has unmapped it.
  gameWrapper->HookEventWithCaller<ActorWrapper>(
      "Function TAGame.GameViewportClient_TA.HandleKeyPress",
      [this](ActorWrapper, void *params, std::string) {
        std::lock_guard<std::recursive_mutex> lock(stateMutex);
        handleStatsPanelKey(params);
      });
  gameWrapper->HookEvent(VIEWPORT_TICK_EVENT, [this](std::string) { frameTick(); });
  gameWrapper->HookEvent(GOAL_REPLAY_BEGIN_EVENT, [this](std::string) {
    std::lock_guard<std::recursive_mutex> lock(stateMutex);
#ifdef SUBTR_ACTOR_TESTBED
    ++observedHooks[6];
#endif
    goalReplayActive = liveMatch().mode != LiveMode::SimulatedClient;
    expireLiveAirDribblePreview();
  });
  gameWrapper->HookEvent(GOAL_REPLAY_END_EVENT, [this](std::string) {
    std::lock_guard<std::recursive_mutex> lock(stateMutex);
#ifdef SUBTR_ACTOR_TESTBED
    ++observedHooks[7];
#endif
    goalReplayActive = false;
  });

  for (const char *event : PAD_STATE_EVENTS) {
    auto poll = [this](ActorWrapper actor, void *, std::string) {
      std::lock_guard<std::recursive_mutex> lock(stateMutex);
      samplePadState(actor);
    };
    gameWrapper->HookEventWithCaller<ActorWrapper>(event, poll);
    gameWrapper->HookEventWithCallerPost<ActorWrapper>(event, poll);
  }

  gameWrapper->HookEventWithCallerPost<ActorWrapper>(
      STAT_TICKER_EVENT, [this](ActorWrapper, void *params, std::string) {
        std::lock_guard<std::recursive_mutex> lock(stateMutex);
#ifdef SUBTR_ACTOR_TESTBED
        ++observedHooks[5];
#endif
        if (!params || activeMode != LiveMode::Client || !wasInGame || !liveProcessingEnabled() ||
            liveMatchFinished || liveEngineUnusable) {
          return;
        }
        auto match = liveMatch();
        if (match.mode != LiveMode::Client || match.game.memory_address != liveGameEventAddress) {
          return;
        }
        struct Ticker { uintptr_t receiver, victim, stat; };
        const auto &ticker = *static_cast<const Ticker *>(params);
        StatEventWrapper stat(ticker.stat);
        PriWrapper receiver(ticker.receiver), victim(ticker.victim);
        if (!stat.IsNull() && !receiver.IsNull() && !victim.IsNull() && stat.GetEventName() == "Demolish") {
          recordTickerDemolish(receiver, victim);
        }
      });

  gameWrapper->HookEventWithCallerPost<BallWrapper>(
      BALL_TOUCH_EVENT,
      [this](BallWrapper, void *params, std::string) {
        std::lock_guard<std::recursive_mutex> lock(stateMutex);
#ifdef SUBTR_ACTOR_TESTBED
        ++observedHooks[0];
#endif
        if (!liveHookEventsAccepted(false)) {
          return;
        }
        if (!params) {
          return;
        }
        const auto *touchParams = static_cast<const BallTouchParams *>(params);
        recordTouch(CarWrapper(touchParams->hitCar));
      });

#ifdef SUBTR_ACTOR_TESTBED
  // Probe: which car the game hands Pickup(Car), and how that call is ordered
  // against EventPickedUp. Logged only while subtr_actor_pad_probe is 1.
  padProbe = [this](const char *stage, ActorWrapper pickup, void *params, bool carParam) {
    if (!cvarBool("subtr_actor_pad_probe", false) || pickup.IsNull()) {
      return;
    }
    LARGE_INTEGER counter{};
    QueryPerformanceCounter(&counter);
    auto server = gameWrapper->GetCurrentGameState();
    const uintptr_t first = params ? *static_cast<const uintptr_t *>(params) : 0;
    std::string car = "-";
    if (carParam && first != 0) {
      CarWrapper paramCar(first);
      auto pri = paramCar.GetPRI();
      car = std::format("{:#x}:{}", first, pri.IsNull() ? "?" : pri.GetPlayerName().ToString());
    }
    std::string nearest = "-";
    if (auto index = playerIndexForNearestCar(pickup, BOOST_PICKUP_ATTRIBUTION_RADIUS)) {
      nearest = playerLabel(*index, true);
    }
    const Vector location = pickup.GetLocation();
    cvarManager->log(std::format(
        "subtr-actor: pad probe {} qpc={} time={:.5f} frame={} pad={:#x} at=({:.0f},{:.0f}) "
        "param0={:#x} car={} nearest={} goalReplay={} round={}",
        stage, counter.QuadPart, server.IsNull() ? -1.0f : server.GetSecondsElapsed(), frameNumber,
        pickup.memory_address, location.X, location.Y, first, car, nearest, goalReplayActive,
        !server.IsNull() && server.GetbRoundActive()));
  };
  cvarManager->registerCvar("subtr_actor_pad_probe", "0", "Log boost pad pickup hooks.", true, true, 0, true, 1);
#endif
  // ReplicatedEvent receives the property's FName. Cache its game-wide index.
  const auto propertyMatches = [this](void *params, int &index, const char *name) {
    if (!params || activeMode != LiveMode::Client || !clientMechanics ||
        !liveProcessingEnabled() || liveMatchFinished || liveEngineUnusable) {
      return false;
    }
    int incoming;
    std::memcpy(&incoming, params, sizeof(incoming));
    if (index < 0 && gameWrapper->GetFNameByIndex(incoming) == name) {
      index = incoming;
    }
    return index >= 0 && index == incoming;
  };
  gameWrapper->HookEventWithCallerPost<BallWrapper>(
      BALL_REPLICATED_EVENT, [this, propertyMatches, index = -1](BallWrapper ball, void *params, std::string) mutable {
        std::lock_guard<std::recursive_mutex> lock(stateMutex);
        if (ball.IsNull() || goalReplayActive || !propertyMatches(params, index, "HitTeamNum")) {
          return;
        }
        auto match = liveMatch();
        if (match.game.IsNull() || match.game.memory_address != liveGameEventAddress ||
            match.game.GetBall().memory_address != ball.memory_address) {
          return;
        }
        const auto team = ball.GetHitTeamNum();
        if (team <= 1) {
          SaTouchEvent touch{};
          touch.timing = currentEventTiming();
          touch.is_team_0 = team == 0;
          pendingTouches.push_back(touch);
        }
      });
  gameWrapper->HookEventWithCallerPost<CarWrapper>(
      CAR_REPLICATED_EVENT, [this, propertyMatches, index = -1](CarWrapper car, void *params, std::string) mutable {
        std::lock_guard<std::recursive_mutex> lock(stateMutex);
        if (!car.IsNull() && propertyMatches(params, index, "DodgesRefreshedCounter")) {
          recordReplicatedDodgeRefresh(car);
        }
      });
  // On the host, Pickup(Car) wraps the EventPickedUp it causes on the same pad.
  // One hook per function and phase: a second registration would replace this one.
  gameWrapper->HookEventWithCaller<ActorWrapper>(
      BOOST_PICKUP_EVENT, [this](ActorWrapper pickup, void *params, std::string) {
        std::lock_guard<std::recursive_mutex> lock(stateMutex);
#ifdef SUBTR_ACTOR_TESTBED
        padProbe("Pickup:pre", pickup, params, true);
#endif
        if (!pickup.IsNull()) {
          const uintptr_t car = params ? static_cast<const VehiclePickupParams *>(params)->car : 0;
          activePadPickups.emplace_back(pickup.memory_address, car);
        }
      });
  gameWrapper->HookEventWithCallerPost<ActorWrapper>(
      BOOST_PICKUP_EVENT, [this](ActorWrapper pickup, void *params, std::string) {
        std::lock_guard<std::recursive_mutex> lock(stateMutex);
#ifdef SUBTR_ACTOR_TESTBED
        padProbe("Pickup:post", pickup, params, true);
#endif
        const auto active = std::find_if(activePadPickups.rbegin(), activePadPickups.rend(),
                                         [&](const auto &entry) { return entry.first == pickup.memory_address; });
        if (active != activePadPickups.rend()) {
          activePadPickups.erase(std::next(active).base());
        }
      });
  gameWrapper->HookEventWithCallerPost<ActorWrapper>(
      BOOST_PICKED_UP_EVENT,
      [this](ActorWrapper pickup, void *params, std::string) {
        std::lock_guard<std::recursive_mutex> lock(stateMutex);
#ifdef SUBTR_ACTOR_TESTBED
        ++observedHooks[1];
        // A second hook on this function would replace this one.
        padProbe("EventPickedUp:post", pickup, params, false);
#endif
        if (activeMode == LiveMode::Client) {
          if (!goalReplayActive && clientBoostPadId(pickup)) {
            recordBoostPadEvent(pickup, SaBoostPadEventKindPickedUp);
          }
          return;
        }
        if (!liveHookEventsAccepted(false)) {
          return;
        }
        const auto active = std::find_if(activePadPickups.rbegin(), activePadPickups.rend(),
                                         [&](const auto &entry) { return entry.first == pickup.memory_address; });
        recordBoostPadEvent(pickup, SaBoostPadEventKindPickedUp,
                            active == activePadPickups.rend() ? 0 : active->second);
      });
  gameWrapper->HookEventWithCallerPost<ActorWrapper>(
      BOOST_SPAWNED_EVENT,
      [this](ActorWrapper pickup, void *, std::string) {
        std::lock_guard<std::recursive_mutex> lock(stateMutex);
#ifdef SUBTR_ACTOR_TESTBED
        ++observedHooks[2];
#endif
        if (!liveHookEventsAccepted(false)) {
          return;
        }
        recordBoostPadEvent(pickup, SaBoostPadEventKindAvailable);
      });

  gameWrapper->HookEventWithCallerPost<ServerWrapper>(
      GOAL_SCORED_EVENT,
      [this](ServerWrapper server, void *params, std::string) {
        std::lock_guard<std::recursive_mutex> lock(stateMutex);
#ifdef SUBTR_ACTOR_TESTBED
        ++observedHooks[3];
#endif
        if (!liveHookEventsAccepted(true)) {
          return;
        }
        auto goal = GoalWrapper(0);
        if (params) {
          const auto *goalParams = static_cast<const GoalScoredParams *>(params);
          goal = GoalWrapper(goalParams->goal);
        }
        recordGoal(server, goal);
      });

  gameWrapper->HookEventWithCallerPost<CarWrapper>(
      CAR_DEMOLISHED_EVENT,
      [this](CarWrapper victim, void *params, std::string) {
        std::lock_guard<std::recursive_mutex> lock(stateMutex);
#ifdef SUBTR_ACTOR_TESTBED
        ++observedHooks[4];
#endif
        if (!liveHookEventsAccepted(false)) {
          return;
        }
        if (!params) {
          return;
        }
        const auto *demolishParams = static_cast<const CarDemolishedParams *>(params);
        recordDemolish(victim, ActorWrapper(demolishParams->demolisher));
      });
}

void SubtrActorPlugin::unhookGameEvents() {
  gameWrapper->UnhookEvent(SCOREBOARD_OPEN_EVENT);
  gameWrapper->UnhookEvent(SCOREBOARD_CLOSE_EVENT);
  stopInputScript();
  gameWrapper->UnhookEvent("Function TAGame.GameViewportClient_TA.HandleKeyPress");
  gameWrapper->UnhookEvent(VIEWPORT_TICK_EVENT);
  gameWrapper->UnhookEvent(GOAL_REPLAY_BEGIN_EVENT);
  gameWrapper->UnhookEvent(GOAL_REPLAY_END_EVENT);
  for (const char *event : PAD_STATE_EVENTS) {
    gameWrapper->UnhookEvent(event);
    gameWrapper->UnhookEventPost(event);
  }
  gameWrapper->UnhookEventPost(STAT_TICKER_EVENT);
  gameWrapper->UnhookEventPost(BALL_TOUCH_EVENT);
  gameWrapper->UnhookEvent(BOOST_PICKUP_EVENT);
  gameWrapper->UnhookEventPost(BOOST_PICKUP_EVENT);
  gameWrapper->UnhookEventPost(BOOST_PICKED_UP_EVENT);
  gameWrapper->UnhookEventPost(BOOST_SPAWNED_EVENT);
  gameWrapper->UnhookEventPost(GOAL_SCORED_EVENT);
  gameWrapper->UnhookEventPost(CAR_DEMOLISHED_EVENT);
  gameWrapper->UnhookEventPost(CAR_REPLICATED_EVENT);
  gameWrapper->UnhookEventPost(BALL_REPLICATED_EVENT);
}

bool SubtrActorPlugin::loadRustLibrary() {
  // A stale DLL earlier in the search order must not hide a matching one.
  bool opened = false;
  DWORD loadError = 0;
  for (const auto &dllPath : rustLibrarySearchPaths(gameWrapper.get())) {
    rustLibrary = LoadLibraryW(dllPath.c_str());
    if (!rustLibrary) {
      loadError = GetLastError();
      continue;
    }
    opened = true;
    if (bindRustLibrary(dllPath)) {
      cvarManager->log(std::format("subtr-actor: loaded Rust ABI from {}", pathUtf8(dllPath)));
      engine = engineCreate();
      return engine != nullptr;
    }
    unloadRustLibrary();
  }
  if (!opened) {
    cvarManager->log(std::format("subtr-actor: LoadLibrary failed with error {}", loadError));
  }
  return false;
}

bool SubtrActorPlugin::bindRustLibrary(const std::filesystem::path &dllPath) {
  std::vector<std::string_view> missingSymbols;
  const auto resolveRustSymbol = [&](const char *symbol) {
    const FARPROC address = GetProcAddress(rustLibrary, symbol);
    if (!address) {
      missingSymbols.emplace_back(symbol);
    }
    return address;
  };
  abiVersion = reinterpret_cast<AbiVersion>(resolveRustSymbol("subtr_actor_bakkesmod_abi_version"));
  if (!abiVersion) {
    cvarManager->log(std::format(
        "subtr-actor: {} has no ABI version export; this plugin needs ABI version {}",
        pathUtf8(dllPath), SA_ABI_VERSION));
    return false;
  }
  if (const uint32_t version = abiVersion(); version != SA_ABI_VERSION) {
    cvarManager->log(std::format(
        "subtr-actor: {} has ABI version {}; this plugin needs ABI version {}",
        pathUtf8(dllPath), version, SA_ABI_VERSION));
    return false;
  }

  setFrameHistoryLimit = reinterpret_cast<SetFrameHistoryLimit>(
      resolveRustSymbol("subtr_actor_bakkesmod_set_frame_history_limit"));
  engineCreate = reinterpret_cast<EngineCreate>(
      resolveRustSymbol("subtr_actor_bakkesmod_engine_create"));
  engineDestroy = reinterpret_cast<EngineDestroy>(
      resolveRustSymbol("subtr_actor_bakkesmod_engine_destroy"));
  engineReset = reinterpret_cast<EngineReset>(
      resolveRustSymbol("subtr_actor_bakkesmod_engine_reset"));
  engineLastError = reinterpret_cast<EngineLastError>(
      resolveRustSymbol("subtr_actor_bakkesmod_engine_last_error"));
  engineFinish = reinterpret_cast<EngineFinish>(
      resolveRustSymbol("subtr_actor_bakkesmod_finish"));
  processFrame = reinterpret_cast<ProcessFrame>(
      resolveRustSymbol("subtr_actor_bakkesmod_process_frame"));
  processClientTorqueContactFrame = reinterpret_cast<ProcessClientFrame>(
      resolveRustSymbol("subtr_actor_bakkesmod_process_client_torque_contact_frame"));
  processTorqueContactFrame = reinterpret_cast<ProcessTorqueFrame>(
      resolveRustSymbol("subtr_actor_bakkesmod_process_torque_contact_frame"));
  rigidBodyFromUnreal = reinterpret_cast<RigidBodyFromUnreal>(
      resolveRustSymbol("subtr_actor_bakkesmod_rigid_body_from_unreal"));
  eventsJsonLen = reinterpret_cast<EventsJsonLen>(
      resolveRustSymbol("subtr_actor_bakkesmod_events_json_len"));
  writeEventsJson = reinterpret_cast<WriteEventsJson>(
      resolveRustSymbol("subtr_actor_bakkesmod_write_events_json"));
  frameJsonLen = reinterpret_cast<FrameJsonLen>(
      resolveRustSymbol("subtr_actor_bakkesmod_frame_json_len"));
  writeFrameJson = reinterpret_cast<WriteFrameJson>(
      resolveRustSymbol("subtr_actor_bakkesmod_write_frame_json"));
  timelineJsonLen = reinterpret_cast<TimelineJsonLen>(
      resolveRustSymbol("subtr_actor_bakkesmod_timeline_json_len"));
  writeTimelineJson = reinterpret_cast<WriteTimelineJson>(
      resolveRustSymbol("subtr_actor_bakkesmod_write_timeline_json"));
  statsJsonLen = reinterpret_cast<StatsJsonLen>(
      resolveRustSymbol("subtr_actor_bakkesmod_stats_json_len"));
  writeStatsJson = reinterpret_cast<WriteStatsJson>(
      resolveRustSymbol("subtr_actor_bakkesmod_write_stats_json"));
  statsModuleJsonLen = reinterpret_cast<StatsModuleJsonLen>(
      resolveRustSymbol("subtr_actor_bakkesmod_stats_module_json_len"));
  writeStatsModuleJson = reinterpret_cast<WriteStatsModuleJson>(
      resolveRustSymbol("subtr_actor_bakkesmod_write_stats_module_json"));
  statsModuleFrameJsonLen = reinterpret_cast<StatsModuleFrameJsonLen>(
      resolveRustSymbol("subtr_actor_bakkesmod_stats_module_frame_json_len"));
  writeStatsModuleFrameJson = reinterpret_cast<WriteStatsModuleFrameJson>(
      resolveRustSymbol("subtr_actor_bakkesmod_write_stats_module_frame_json"));
  statsModuleConfigJsonLen = reinterpret_cast<StatsModuleConfigJsonLen>(
      resolveRustSymbol("subtr_actor_bakkesmod_stats_module_config_json_len"));
  writeStatsModuleConfigJson = reinterpret_cast<WriteStatsModuleConfigJson>(
      resolveRustSymbol("subtr_actor_bakkesmod_write_stats_module_config_json"));
  graphOutputJsonLen = reinterpret_cast<GraphOutputJsonLen>(
      resolveRustSymbol("subtr_actor_bakkesmod_graph_output_json_len"));
  writeGraphOutputJson = reinterpret_cast<WriteGraphOutputJson>(
      resolveRustSymbol("subtr_actor_bakkesmod_write_graph_output_json"));
  analysisNodeJsonLen = reinterpret_cast<AnalysisNodeJsonLen>(
      resolveRustSymbol("subtr_actor_bakkesmod_analysis_node_json_len"));
  writeAnalysisNodeJson = reinterpret_cast<WriteAnalysisNodeJson>(
      resolveRustSymbol("subtr_actor_bakkesmod_write_analysis_node_json"));
  analysisNodeNamesJsonLen = reinterpret_cast<AnalysisNodeNamesJsonLen>(
      resolveRustSymbol("subtr_actor_bakkesmod_analysis_node_names_json_len"));
  writeAnalysisNodeNamesJson = reinterpret_cast<WriteAnalysisNodeNamesJson>(
      resolveRustSymbol("subtr_actor_bakkesmod_write_analysis_node_names_json"));
  graphInfoJsonLen = reinterpret_cast<GraphInfoJsonLen>(
      resolveRustSymbol("subtr_actor_bakkesmod_graph_info_json_len"));
  writeGraphInfoJson = reinterpret_cast<WriteGraphInfoJson>(
      resolveRustSymbol("subtr_actor_bakkesmod_write_graph_info_json"));
  decodedStatsPlayerConfigJsonLen = reinterpret_cast<DecodedStatsPlayerConfigJsonLen>(
      resolveRustSymbol("subtr_actor_bakkesmod_decoded_stats_player_config_json_len"));
  writeDecodedStatsPlayerConfigJson = reinterpret_cast<WriteDecodedStatsPlayerConfigJson>(
      resolveRustSymbol("subtr_actor_bakkesmod_write_decoded_stats_player_config_json"));
  encodedStatsPlayerConfigLen = reinterpret_cast<EncodedStatsPlayerConfigLen>(
      resolveRustSymbol("subtr_actor_bakkesmod_encoded_stats_player_config_len"));
  writeEncodedStatsPlayerConfig = reinterpret_cast<WriteEncodedStatsPlayerConfig>(
      resolveRustSymbol("subtr_actor_bakkesmod_write_encoded_stats_player_config"));
  drainEvents = reinterpret_cast<DrainEvents>(
      resolveRustSymbol("subtr_actor_bakkesmod_drain_events"));
  drainAnnotations = reinterpret_cast<DrainAnnotations>(
      resolveRustSymbol("subtr_actor_bakkesmod_drain_annotations"));
  drainTeamEvents = reinterpret_cast<DrainTeamEvents>(
      resolveRustSymbol("subtr_actor_bakkesmod_drain_team_events"));
  drainGoalContextEvents = reinterpret_cast<DrainGoalContextEvents>(
      resolveRustSymbol("subtr_actor_bakkesmod_drain_goal_context_events"));
  readActiveAirDribble = reinterpret_cast<ReadActiveAirDribble>(
      resolveRustSymbol("subtr_actor_bakkesmod_read_active_air_dribble"));
  readCompletedAirDribble = reinterpret_cast<ReadCompletedAirDribble>(
      resolveRustSymbol("subtr_actor_bakkesmod_read_completed_air_dribble"));
  readBoostStats = reinterpret_cast<decltype(readBoostStats)>(
      resolveRustSymbol("subtr_actor_bakkesmod_read_boost_stats"));
  readPlayerActivityStats = reinterpret_cast<decltype(readPlayerActivityStats)>(
      resolveRustSymbol("subtr_actor_bakkesmod_read_player_activity_stats"));
  readTeamActivityStats = reinterpret_cast<decltype(readTeamActivityStats)>(
      resolveRustSymbol("subtr_actor_bakkesmod_read_team_activity_stats"));
  replayStatsCreate = reinterpret_cast<decltype(replayStatsCreate)>(
      resolveRustSymbol("subtr_actor_bakkesmod_replay_stats_create"));
  replayStatsDestroy = reinterpret_cast<decltype(replayStatsDestroy)>(
      resolveRustSymbol("subtr_actor_bakkesmod_replay_stats_destroy"));
  readReplayPlayerActivityStats = reinterpret_cast<decltype(readReplayPlayerActivityStats)>(
      resolveRustSymbol("subtr_actor_bakkesmod_read_replay_player_activity_stats"));
  readReplayTeamActivityStats = reinterpret_cast<decltype(readReplayTeamActivityStats)>(
      resolveRustSymbol("subtr_actor_bakkesmod_read_replay_team_activity_stats"));
  readReplayBoostStats = reinterpret_cast<decltype(readReplayBoostStats)>(
      resolveRustSymbol("subtr_actor_bakkesmod_read_replay_boost_stats"));
  readFlickDetail = reinterpret_cast<decltype(readFlickDetail)>(
      resolveRustSymbol("subtr_actor_bakkesmod_read_flick_detail"));
  readReplayFlickDetail = reinterpret_cast<decltype(readReplayFlickDetail)>(
      resolveRustSymbol("subtr_actor_bakkesmod_read_replay_flick_detail"));
  readFlickStats = reinterpret_cast<decltype(readFlickStats)>(
      resolveRustSymbol("subtr_actor_bakkesmod_read_flick_stats"));
  readReplayFlickStats = reinterpret_cast<decltype(readReplayFlickStats)>(
      resolveRustSymbol("subtr_actor_bakkesmod_read_replay_flick_stats"));
  readPinchStats = reinterpret_cast<decltype(readPinchStats)>(
      resolveRustSymbol("subtr_actor_bakkesmod_read_pinch_stats"));
  readReplayPinchStats = reinterpret_cast<decltype(readReplayPinchStats)>(
      resolveRustSymbol("subtr_actor_bakkesmod_read_replay_pinch_stats"));
  replayAnnotationsCreate = reinterpret_cast<ReplayAnnotationsCreate>(
      resolveRustSymbol("subtr_actor_bakkesmod_replay_annotations_create"));
  replayAnnotationsDestroy = reinterpret_cast<ReplayAnnotationsDestroy>(
      resolveRustSymbol("subtr_actor_bakkesmod_replay_annotations_destroy"));
  replayAnnotationCount = reinterpret_cast<ReplayAnnotationCount>(
      resolveRustSymbol("subtr_actor_bakkesmod_replay_annotation_count"));
  writeReplayAnnotations = reinterpret_cast<WriteReplayAnnotations>(
      resolveRustSymbol("subtr_actor_bakkesmod_write_replay_annotations"));
  replayAnnotationPlayerCount = reinterpret_cast<ReplayAnnotationPlayerCount>(
      resolveRustSymbol("subtr_actor_bakkesmod_replay_annotation_player_count"));
  writeReplayAnnotationPlayers = reinterpret_cast<WriteReplayAnnotationPlayers>(
      resolveRustSymbol("subtr_actor_bakkesmod_write_replay_annotation_players"));
  writeReplayAnnotationFramePlayers = reinterpret_cast<WriteReplayAnnotationFramePlayers>(
      resolveRustSymbol("subtr_actor_bakkesmod_write_replay_annotation_frame_players"));
  replayAnnotationFrameJsonLen = reinterpret_cast<ReplayAnnotationFrameJsonLen>(
      resolveRustSymbol("subtr_actor_bakkesmod_replay_annotation_frame_json_len"));
  writeReplayAnnotationFrameJson = reinterpret_cast<WriteReplayAnnotationFrameJson>(
      resolveRustSymbol("subtr_actor_bakkesmod_write_replay_annotation_frame_json"));
  replayAnnotationScoreAtTime = reinterpret_cast<ReplayAnnotationScoreAtTime>(
      resolveRustSymbol("subtr_actor_bakkesmod_replay_annotation_score_at_time"));
  pollReplayAnnotations = reinterpret_cast<PollReplayAnnotations>(
      resolveRustSymbol("subtr_actor_bakkesmod_poll_replay_annotations"));

  if (!engineCreate || !engineDestroy || !engineReset || !engineLastError || !engineFinish ||
      !processClientTorqueContactFrame || !processFrame || !processTorqueContactFrame ||
      !rigidBodyFromUnreal ||
      !eventsJsonLen || !writeEventsJson || !frameJsonLen || !writeFrameJson ||
      !timelineJsonLen || !writeTimelineJson || !statsJsonLen || !writeStatsJson ||
      !statsModuleJsonLen || !writeStatsModuleJson || !statsModuleFrameJsonLen ||
      !writeStatsModuleFrameJson || !statsModuleConfigJsonLen ||
      !writeStatsModuleConfigJson || !graphOutputJsonLen || !writeGraphOutputJson ||
      !analysisNodeJsonLen || !writeAnalysisNodeJson || !analysisNodeNamesJsonLen ||
      !writeAnalysisNodeNamesJson || !graphInfoJsonLen || !writeGraphInfoJson ||
      !decodedStatsPlayerConfigJsonLen || !writeDecodedStatsPlayerConfigJson ||
      !encodedStatsPlayerConfigLen || !writeEncodedStatsPlayerConfig ||
      !drainEvents || !drainAnnotations || !drainTeamEvents || !drainGoalContextEvents ||
      !readActiveAirDribble || !readCompletedAirDribble || !readBoostStats ||
      !readPlayerActivityStats || !readTeamActivityStats || !replayStatsCreate ||
      !replayStatsDestroy || !readReplayPlayerActivityStats || !readReplayTeamActivityStats ||
      !readReplayBoostStats || !readFlickDetail || !readReplayFlickDetail || !readFlickStats ||
      !readReplayFlickStats || !readPinchStats || !readReplayPinchStats ||
      !replayAnnotationsCreate || !replayAnnotationsDestroy || !replayAnnotationCount ||
      !writeReplayAnnotations || !replayAnnotationPlayerCount ||
      !writeReplayAnnotationPlayers ||
      !writeReplayAnnotationFramePlayers || !replayAnnotationFrameJsonLen ||
      !writeReplayAnnotationFrameJson || !replayAnnotationScoreAtTime || !pollReplayAnnotations ||
      !setFrameHistoryLimit) {
    std::string names;
    for (const std::string_view symbol : missingSymbols) {
      names += names.empty() ? "" : ", ";
      names += symbol;
    }
    cvarManager->log(
        std::format("subtr-actor: {} lacks Rust ABI exports: {}", pathUtf8(dllPath), names));
    return false;
  }
  return true;
}

void SubtrActorPlugin::unloadRustLibrary() {
  resetReplayAnnotations();
  clearLiveAirDribblePreview();
  if (engine && engineFinish) {
    finishAndDrainPendingEvents("plugin unload");
  }
  if (engine && engineDestroy) {
    engineDestroy(engine);
  }
  engine = nullptr;

  if (rustLibrary) {
    FreeLibrary(rustLibrary);
  }
  rustLibrary = nullptr;
  abiVersion = nullptr;
  setFrameHistoryLimit = nullptr;
  engineCreate = nullptr;
  engineDestroy = nullptr;
  engineReset = nullptr;
  engineLastError = nullptr;
  engineFinish = nullptr;
  processFrame = nullptr;
  processClientTorqueContactFrame = nullptr;
  processTorqueContactFrame = nullptr;
  rigidBodyFromUnreal = nullptr;
  eventsJsonLen = nullptr;
  writeEventsJson = nullptr;
  frameJsonLen = nullptr;
  writeFrameJson = nullptr;
  timelineJsonLen = nullptr;
  writeTimelineJson = nullptr;
  statsJsonLen = nullptr;
  writeStatsJson = nullptr;
  statsModuleJsonLen = nullptr;
  writeStatsModuleJson = nullptr;
  statsModuleFrameJsonLen = nullptr;
  writeStatsModuleFrameJson = nullptr;
  statsModuleConfigJsonLen = nullptr;
  writeStatsModuleConfigJson = nullptr;
  graphOutputJsonLen = nullptr;
  writeGraphOutputJson = nullptr;
  analysisNodeJsonLen = nullptr;
  writeAnalysisNodeJson = nullptr;
  analysisNodeNamesJsonLen = nullptr;
  writeAnalysisNodeNamesJson = nullptr;
  graphInfoJsonLen = nullptr;
  writeGraphInfoJson = nullptr;
  decodedStatsPlayerConfigJsonLen = nullptr;
  writeDecodedStatsPlayerConfigJson = nullptr;
  encodedStatsPlayerConfigLen = nullptr;
  writeEncodedStatsPlayerConfig = nullptr;
  drainEvents = nullptr;
  drainAnnotations = nullptr;
  drainTeamEvents = nullptr;
  drainGoalContextEvents = nullptr;
  readActiveAirDribble = nullptr;
  readCompletedAirDribble = nullptr;
  readBoostStats = nullptr;
  readPlayerActivityStats = nullptr;
  readTeamActivityStats = nullptr;
  replayStatsCreate = nullptr;
  replayStatsDestroy = nullptr;
  readReplayPlayerActivityStats = nullptr;
  readReplayTeamActivityStats = nullptr;
  readReplayBoostStats = nullptr;
  readFlickDetail = nullptr;
  readReplayFlickDetail = nullptr;
  readFlickStats = nullptr;
  readReplayFlickStats = nullptr;
  readPinchStats = nullptr;
  readReplayPinchStats = nullptr;
  replayAnnotationsCreate = nullptr;
  replayAnnotationsDestroy = nullptr;
  replayAnnotationCount = nullptr;
  writeReplayAnnotations = nullptr;
  replayAnnotationPlayerCount = nullptr;
  writeReplayAnnotationPlayers = nullptr;
  writeReplayAnnotationFramePlayers = nullptr;
  replayAnnotationFrameJsonLen = nullptr;
  writeReplayAnnotationFrameJson = nullptr;
  replayAnnotationScoreAtTime = nullptr;
  pollReplayAnnotations = nullptr;
}

void SubtrActorPlugin::frameTick() {
  const auto now = std::chrono::steady_clock::now();
  if (now < nextFrameTickAt) {
    return;
  }
  ensureHudMenuOpen();
  if (inputScriptSessionChanged()) {
    cvarManager->log("subtr-actor: input script cancelled; the game session changed");
    stopInputScript();
  }
  if (inputScriptFinished) {
    stopInputScript();
  }
  tick("");
  const bool replayPolling = replayAnnotationsEnabled() && gameWrapper->IsInReplay();
  const float nextDelay =
      liveProcessingEnabled() ? sampleIntervalSeconds() : replayPolling ? 0.05f : 0.25f;
  nextFrameTickAt = now + std::chrono::duration_cast<std::chrono::steady_clock::duration>(
                              std::chrono::duration<float>(nextDelay));
}

bool SubtrActorPlugin::liveProcessingEnabled() {
  auto enabledCvar = cvarManager->getCvar("subtr_actor_enabled");
  return static_cast<bool>(enabledCvar) && enabledCvar.getBoolValue();
}

bool SubtrActorPlugin::replayAnnotationsEnabled() {
  auto enabledCvar = cvarManager->getCvar("subtr_actor_replay_annotations_enabled");
  return !static_cast<bool>(enabledCvar) || enabledCvar.getBoolValue();
}

bool SubtrActorPlugin::uiEnabled() {
  return cvarBool("subtr_actor_ui_enabled", true);
}

bool SubtrActorPlugin::cvarBool(const char *name, bool defaultValue) const {
  auto cvar = cvarManager->getCvar(name);
  return static_cast<bool>(cvar) ? cvar.getBoolValue() : defaultValue;
}

void SubtrActorPlugin::setCvarBool(const char *name, bool value) {
  auto cvar = cvarManager->getCvar(name);
  if (static_cast<bool>(cvar)) {
    const bool changed = cvar.getBoolValue() != value;
    cvar.setValue(value ? 1 : 0);
    if (changed) {
      scheduleUiConfigAutosave();
    }
  }
}

std::string SubtrActorPlugin::cvarString(const char *name, std::string_view defaultValue) const {
  auto cvar = cvarManager->getCvar(name);
  return static_cast<bool>(cvar) ? cvar.getStringValue() : std::string(defaultValue);
}

void SubtrActorPlugin::setCvarString(const char *name, std::string_view value) {
  auto cvar = cvarManager->getCvar(name);
  if (static_cast<bool>(cvar)) {
    const bool changed = cvar.getStringValue() != value;
    cvar.setValue(std::string(value));
    if (changed) {
      scheduleUiConfigAutosave();
    }
  }
}

std::filesystem::path SubtrActorPlugin::uiConfigPath() const {
  if (gameWrapper) {
    return gameWrapper->GetDataFolder() / "subtr-actor" / "ui-config.json";
  }
  const auto moduleDirectory = currentModuleDirectory();
  return moduleDirectory.empty() ? std::filesystem::path{"ui-config.json"}
                                 : moduleDirectory / "ui-config.json";
}

void SubtrActorPlugin::loadUiConfig() {
  const auto path = uiConfigPath();
  std::ifstream file(path, std::ios::binary);
  if (!file) {
    return;
  }

  const std::string json((std::istreambuf_iterator<char>(file)), std::istreambuf_iterator<char>());
  applyUiConfigJson(json, pathUtf8(path));
}

void SubtrActorPlugin::applyUiConfigParams(std::vector<std::string> params) {
  if (params.size() < 2) {
    cvarManager->log(
        "subtr-actor: usage: subtr_actor_apply_ui_config <json|cfg|stats-player-url>");
    return;
  }

  std::vector<std::string> configParts(params.begin() + 1, params.end());
  const std::string configText = joinStrings(configParts, " ");
  if (const std::optional<std::string> configJson =
          statsPlayerCfgJsonFromClipboard(configText)) {
    {
      std::lock_guard<std::recursive_mutex> lock(stateMutex);
      applyUiConfigJson(*configJson, "console");
      saveUiConfig();
    }
    cvarManager->log("subtr-actor: applied UI config from console");
    return;
  }

  cvarManager->log(
      "subtr-actor: console argument does not contain UI config JSON or a stats-player cfg value");
}
