// Included by SubtrActorPlugin.cpp; shares the plugin translation unit.
bool SubtrActorPlugin::finishAndDrainPendingEvents(std::string_view context) {
  if (!engine || !engineFinish || liveEngineUnusable) {
    return false;
  }

  const int32_t finishResult = engineFinish(engine);
  if (finishResult != 0) {
    cvarManager->log(std::format(
        "subtr-actor: live graph finalization failed during {}: {}",
        context,
        engineLastErrorText()));
    return false;
  }

  drainPendingEvents();
  return true;
}

void SubtrActorPlugin::drainPendingEvents() {
  if (!engine || !drainEvents || !drainAnnotations || !drainTeamEvents ||
      !drainGoalContextEvents) {
    return;
  }

  SaMechanicEvent events[16];
  size_t count = 0;
  do {
    count = drainEvents(engine, events, 16);
    for (size_t i = 0; i < count; i += 1) {
      pushEventMessage(events[i]);
    }
  } while (count == 16);

  const float now = hudLiveSeconds();
  SaReplayAnnotation annotations[16];
  do {
    count = drainAnnotations(engine, annotations, 16);
    for (size_t i = 0; i < count; i += 1) {
      appendLiveHudEvent(annotations[i], now);
    }
  } while (count == 16);

  SaTeamEvent teamEvents[16];
  do {
    count = drainTeamEvents(engine, teamEvents, 16);
    for (size_t i = 0; i < count; i += 1) {
      pushTeamEventMessage(teamEvents[i]);
    }
  } while (count == 16);

  SaGoalContextEvent goalContextEvents[16];
  do {
    count = drainGoalContextEvents(engine, goalContextEvents, 16);
    for (size_t i = 0; i < count; i += 1) {
      pushGoalContextEventMessage(goalContextEvents[i]);
    }
  } while (count == 16);

  refreshLiveAirDribblePreview(now);
}

std::string SubtrActorPlugin::teamLabel(uint8_t isTeam0) const {
  return isTeam0 != 0 ? "Blue" : "Orange";
}

std::string SubtrActorPlugin::playerLabel(uint32_t playerIndex, uint8_t isTeam0) const {
  if (playerIndex == SA_NO_PLAYER_INDEX) {
    return teamLabel(isTeam0);
  }
  const auto name = playerNamesByIndex.find(playerIndex);
  if (name != playerNamesByIndex.end() && !name->second.empty()) {
    return name->second;
  }
  const auto team = playerTeamsByIndex.find(playerIndex);
  const uint8_t labelTeam = team == playerTeamsByIndex.end() ? isTeam0 : team->second;
  return std::format("{} #{}", teamLabel(labelTeam), playerIndex + 1);
}

void SubtrActorPlugin::appendUiEvent(UiEventRecord event) {
  recentUiEvents.push_front(std::move(event));
  while (recentUiEvents.size() > MAX_RECENT_UI_EVENTS) {
    mechanicsReviewDecisions.erase(mechanicsReviewKey(recentUiEvents.back()));
    recentUiEvents.pop_back();
  }
}

bool SubtrActorPlugin::uiEventVisible(const UiEventRecord &event) {
  if (event.category == "mechanics" &&
      !cvarBool("subtr_actor_overlay_mechanics_enabled", true)) {
    return false;
  }
  if (event.category == "team" && !cvarBool("subtr_actor_overlay_team_events_enabled", true)) {
    return false;
  }
  if (event.category == "goal_context" &&
      !cvarBool("subtr_actor_overlay_goal_context_enabled", true)) {
    return false;
  }
  return eventFilterAllows(cvarString("subtr_actor_overlay_event_types", "all"), event.category, event.type);
}

void SubtrActorPlugin::pushGoalEventMessage(const SaGoalEvent &event) {
  const bool isBlue = event.scoring_team_is_team_0 != 0;
  const std::string actor =
      event.has_player != 0 ? playerLabel(event.player_index, event.scoring_team_is_team_0)
                            : teamLabel(event.scoring_team_is_team_0);
  std::string details = teamLabel(event.scoring_team_is_team_0);
  if (event.has_team_zero_score != 0 && event.has_team_one_score != 0) {
    details = std::format("Blue {} - {} Orange", event.team_zero_score, event.team_one_score);
  }
  appendUiEvent(UiEventRecord{
      "goal",
      "goal",
      actor,
      std::format("{} goal", actor),
      details,
      isBlue ? LinearColor{80, 190, 255, 255} : LinearColor{255, 175, 80, 255},
      event.timing.frame_number,
      event.timing.time,
      event.has_player,
      event.player_index,
  });
}

void SubtrActorPlugin::pushEventMessage(const SaMechanicEvent &event) {
  const bool isBlue = event.is_team_0 != 0;
  const bool isCorePlayerStat = corePlayerStatMechanicKind(event.kind);
  std::optional<hud_flick::Metrics> flickMetrics;
  if (event.kind == SaMechanicKindFlick) {
    SaFlickDetail detail{};
    const bool found =
        (hudEventsAreReplay && replayAnnotations && readReplayFlickDetail &&
         readReplayFlickDetail(replayAnnotations, event.frame_number, event.player_index, &detail) !=
             0) ||
        (!hudEventsAreReplay && engine && readFlickDetail &&
         readFlickDetail(engine, event.frame_number, event.player_index, &detail) != 0);
    if (found) {
      flickMetrics = hud_flick::metricsFromDetail(detail);
    }
  }
  const std::string baseLabel =
      flickMetrics ? hud_flick::formatTitleLabel(*flickMetrics) : mechanicLabel(event.kind);
  const std::string action = event.confidence < 0.999f
                                 ? std::format(
                                       "{} ({:.0f}%)",
                                       baseLabel,
                                       event.confidence * 100.0f)
                                 : baseLabel;
  const std::string label =
      std::format("{} {}", playerLabel(event.player_index, event.is_team_0), action);
  std::string details = isCorePlayerStat
                            ? "Shots, saves, assists"
                            : event.confidence < 0.999f
                                  ? std::format("{:.0f}% confidence", event.confidence * 100.0f)
                                  : "high confidence";
  if (flickMetrics) {
    const std::string flickDetail = hud_flick::formatDetail(*flickMetrics);
    if (!flickDetail.empty()) {
      details = std::format("{} \xC2\xB7 {}", flickDetail, details);
    }
  }
  appendUiEvent(UiEventRecord{
      isCorePlayerStat ? "core" : "mechanics",
      mechanicToken(event.kind),
      playerLabel(event.player_index, event.is_team_0),
      label,
      std::move(details),
      isBlue ? LinearColor{80, 190, 255, 255} : LinearColor{255, 175, 80, 255},
      event.frame_number,
      event.time,
      1,
      event.player_index,
  });


}

void SubtrActorPlugin::pushTeamEventMessage(const SaTeamEvent &event) {
  const bool isBlue = event.is_team_0 != 0;
  const std::string title = event.kind == SaTeamEventKindRush
                                ? std::format(
                                      "{} rush {}v{}",
                                      teamLabel(event.is_team_0),
                                      event.attackers,
                                      event.defenders)
                                : std::format(
                                      "{} {}",
                                      teamLabel(event.is_team_0),
                                      teamEventLabel(event));
  const std::string action = event.confidence < 0.999f
                                 ? std::format("{} ({:.0f}%)", title, event.confidence * 100.0f)
                                 : title;
  appendUiEvent(UiEventRecord{
      "team",
      "rush",
      teamLabel(event.is_team_0),
      title,
      std::format("{:.1f}s - {:.1f}s", event.start_time, event.end_time),
      isBlue ? LinearColor{80, 190, 255, 255} : LinearColor{255, 175, 80, 255},
      event.start_frame,
      event.start_time,
      0,
      0,
  });

}

void SubtrActorPlugin::pushGoalContextEventMessage(const SaGoalContextEvent &event) {
  const bool isBlue = event.scoring_team_is_team_0 != 0;
  const std::string actor =
      event.has_scorer != 0
          ? playerLabel(event.scorer_index, event.scoring_team_is_team_0)
          : teamLabel(event.scoring_team_is_team_0);
  appendUiEvent(UiEventRecord{
      "goal_context",
      "goal_context",
      actor,
      std::format("{} {}", actor, goalContextLabel(event)),
      teamLabel(event.scoring_team_is_team_0),
      isBlue ? LinearColor{80, 190, 255, 255} : LinearColor{255, 175, 80, 255},
      event.frame_number,
      event.time,
      event.has_scorer,
      event.scorer_index,
  });

}

void SubtrActorPlugin::pushPlayerStatEventMessage(const SaPlayerStatEvent &event) {
  const bool isBlue = event.is_team_0 != 0;
  const std::string actor = playerLabel(event.player_index, event.is_team_0);
  const std::string label =
      std::format("{} {}", actor, playerStatEventLabel(event.kind));
  appendUiEvent(UiEventRecord{
      "core",
      std::string{playerStatEventType(event.kind)},
      actor,
      label,
      "Shots, saves, assists",
      isBlue ? LinearColor{80, 190, 255, 255} : LinearColor{255, 175, 80, 255},
      event.timing.frame_number,
      event.timing.time,
      1,
      event.player_index,
  });
}
