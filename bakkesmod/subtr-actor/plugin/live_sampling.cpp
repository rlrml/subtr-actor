// Included by SubtrActorPlugin.cpp; shares the plugin translation unit.
SaLiveFrame SubtrActorPlugin::sampleFrame(ServerWrapper server) {
  CarWrapper car = gameWrapper->GetLocalCar();

  const float now = sampleTime(server);
  const float dt = frameNumber == 0 ? 0.0f : std::max(0.0f, now - lastTime);
  lastTime = now;

  samplePlayers(server, car);
  const auto local = carPlayerIndices.find(car.memory_address);
  localSampleIndex = local == carPlayerIndices.end() ? SA_NO_PLAYER_INDEX : local->second;

  SaLiveFrame frame{};
  frame.has_replicated_car_components = activeMode == LiveMode::Client && clientMechanics;
  frame.frame_number = frameNumber++;
  frame.time = now;
  frame.dt = dt;
  // Freeplay and training have no kickoffs, so the phase tracker would stay
  // in "post goal" forever after the first goal there.
  const bool practice = gameWrapper->IsInFreeplay() || gameWrapper->IsInCustomTraining();
  frame.live_play = practice ? 1 : 0;
  frame.has_live_play = practice ? 1 : 0;
  frame.ball_has_been_hit =
      server.IsNull() ? 1 : static_cast<uint8_t>(server.GetbBallHasBeenHit() != 0);
  frame.has_ball_has_been_hit = 1;
  frame.players = sampledPlayers.empty() ? nullptr : sampledPlayers.data();
  frame.player_count = sampledPlayers.size();
  if (!server.IsNull()) {
    if (clientSampling() && !frame.ball_has_been_hit && server.GetWaitTimeRemaining() > 0) {
      frame.has_live_play = 1;
      frame.live_play = 0;
    }
    frame.seconds_remaining = server.GetSecondsRemaining();
    frame.has_seconds_remaining = 1;
    frame.kickoff_countdown_time = server.GetReplicatedGameStateTimeRemaining();
    frame.has_kickoff_countdown_time = 1;
    // bPlayReplays is the "goal replays are enabled" setting, not "a goal
    // replay is playing"; using it marked every frame as dead time.
    if (goalReplayActive) {
      frame.game_state = clientSampling() ? CLIENT_GOAL_REPLAY : GAME_STATE_GOAL_SCORED_REPLAY;
      frame.has_game_state = 1;
    } else if (frame.kickoff_countdown_time > 0) {
      frame.game_state = clientSampling() ? CLIENT_KICKOFF_COUNTDOWN : GAME_STATE_KICKOFF_COUNTDOWN;
      frame.has_game_state = 1;
    }
    sampleTeamScores(server, frame);
    rememberTeamScores(frame);
    const unsigned char scoredOnTeam = server.GetReplicatedScoredOnTeam();
    if (scoredOnTeam == 0 || scoredOnTeam == 1) {
      frame.scored_on_team_is_team_0 = scoredOnTeam == 0 ? 1 : 0;
      frame.has_scored_on_team = 1;
    }
  }

  if (!server.IsNull()) {
    BallWrapper ball = server.GetBall();
    if (!ball.IsNull() && (!clientSampling() || clientMechanics)) {
      frame.has_ball = 1;
      frame.ball = sampleRigidBody(ball, activeMode == LiveMode::Client);
      const unsigned char hitTeam = ball.GetHitTeamNum();
      if (hitTeam == 0 || hitTeam == 1) {
        frame.possession_team_is_team_0 = hitTeam == 0 ? 1 : 0;
        frame.has_possession_team = 1;
      }
    }
  }

  if (clientSampling()) {
    updateClientFeeds(frame, car);
  }
  attachPendingFrameEvents(frame);
  return frame;
}

void SubtrActorPlugin::samplePlayers(ServerWrapper server, CarWrapper localCar) {
  sampledPlayers.clear();
  sampledDodgeTorques.clear();
  sampledPlayerNames.clear();
  carPlayerIndices.clear();
  priPlayerIndices.clear();

  if (!server.IsNull()) {
    ArrayWrapper<CarWrapper> cars = server.GetCars();
    ArrayWrapper<PriWrapper> pris = server.GetPRIs();
    const int carCount = cars.IsNull() ? 0 : cars.Count();
    const int priCount = pris.IsNull() ? 0 : pris.Count();
    const auto reserveCount = static_cast<size_t>(std::max(0, carCount + priCount));
    sampledPlayers.reserve(reserveCount);
    sampledPlayerNames.reserve(reserveCount);

    if (!cars.IsNull()) {
      for (int i = 0; i < carCount; i += 1) {
        CarWrapper car = cars.Get(i);
        if (!car.IsNull()) {
          auto pri = car.GetPRI();
          if (!pri.IsNull() && priPlayerIndices.contains(pri.memory_address)) {
            continue;
          }
          if (clientSampling() && (pri.IsNull() || pri.IsSpectator() || pri.GetTeamNum() > 1)) {
            continue;
          }
          sampledPlayers.push_back(samplePlayer(car, static_cast<uint32_t>(i)));
        }
      }
    }

    if (!pris.IsNull()) {
      for (int i = 0; i < priCount; i += 1) {
        PriWrapper pri = pris.Get(i);
        if (pri.IsNull() || priPlayerIndices.contains(pri.memory_address) ||
            (clientSampling() && (pri.IsSpectator() || pri.GetTeamNum() > 1))) {
          continue;
        }
        sampledPlayers.push_back(
            samplePlayer(pri, static_cast<uint32_t>(sampledPlayers.size())));
      }
    }
  }

  auto localPri = !clientSampling() || localCar.IsNull() ? PriWrapper(0) : localCar.GetPRI();
  if (sampledPlayers.empty() && !localCar.IsNull() &&
      (!clientSampling() || (!localPri.IsNull() && !localPri.IsSpectator() && localPri.GetTeamNum() <= 1))) {
    sampledPlayers.reserve(1);
    sampledPlayerNames.reserve(1);
    sampledPlayers.push_back(samplePlayer(localCar, 0));
  }
  if (clientSampling()) {
    std::erase_if(lastBoostAmounts, [this](const auto &entry) {
      return std::ranges::none_of(sampledPlayers, [&](const auto &p) {
        return p.player_index == entry.first && p.has_rigid_body;
      });
    });
    std::erase_if(clientRoster, [this](const auto &entry) {
      return !priPlayerIndices.contains(entry.first);
    });
  }
  // The server's car list is rebuilt in a new order at respawns; a stable
  // order keeps the engine's roster from being re-announced.
  std::sort(sampledPlayers.begin(), sampledPlayers.end(), [](const auto &left, const auto &right) {
    return left.player_index < right.player_index;
  });
}

SaRigidBody SubtrActorPlugin::sampleRigidBody(RBActorWrapper actor, bool replicated) {
  SaRigidBody body{};
  if (actor.IsNull()) {
    body.sleeping = 1;
    return body;
  }

  if (replicated) {
    const auto state = actor.GetReplicatedRBState();
    const auto &q = state.Quaternion;
    // Replicated positions precede the smoothed actor transform during corrections.
    if (state.Time > 0.0f) {
      return {toSaVec3(state.Location), {q.X, q.Y, q.Z, q.W}, toSaVec3(state.LinearVelocity),
              toSaVec3(state.AngularVelocity * 100.0f), 1, 1, static_cast<uint8_t>(state.bSleeping)};
    }
  }

  const Rotator rotation = actor.GetRotation();
  return rigidBodyFromUnreal(
      toSaVec3(actor.GetLocation()),
      rotation.Pitch,
      rotation.Yaw,
      rotation.Roll,
      toSaVec3(actor.GetVelocity()),
      toSaVec3(actor.GetAngularVelocity()));
}

SaPlayerFrame SubtrActorPlugin::samplePlayer(PriWrapper pri, uint32_t playerIndex) {
  SaPlayerFrame player{};
  player.player_index = playerIndex;
  player.is_team_0 = 1;
  player.boost_amount = player.last_boost_amount = -1.0f;
  populatePlayerFromPri(player, pri, playerIndex);
  return player;
}

void SubtrActorPlugin::populatePlayerFromPri(
    SaPlayerFrame &player,
    PriWrapper pri,
    uint32_t fallbackIndex) {
  if (pri.IsNull()) {
    return;
  }

  const uint32_t playerIndex = stablePlayerIndexForPri(pri, fallbackIndex);
  player.player_index = playerIndex;
  sampledPlayerNames.push_back(pri.GetPlayerName().ToString());
  player.player_name = sampledPlayerNames.back().c_str();
  player.is_team_0 = pri.GetTeamNum() == 0 ? 1 : 0;
  if (!sampledPlayerNames.back().empty()) {
    playerNamesByIndex[playerIndex] = sampledPlayerNames.back();
  }
  playerTeamsByIndex[playerIndex] = player.is_team_0;
  player.has_match_stats = 1;
  player.match_goals = pri.GetMatchGoals();
  player.match_assists = pri.GetMatchAssists();
  player.match_saves = pri.GetMatchSaves();
  player.match_shots = pri.GetMatchShots();
  player.match_score = pri.GetMatchScore();
  priPlayerIndices[pri.memory_address] = playerIndex;
  if (!clientSampling()) {
    recordPlayerStatDeltas(pri, playerIndex, player.is_team_0);
  }
}

SaPlayerFrame SubtrActorPlugin::samplePlayer(CarWrapper car, uint32_t playerIndex) {
  SaPlayerFrame player{};
  player.player_index = playerIndex;
  player.is_team_0 = 1;
  if (car.IsNull()) {
    player.has_rigid_body = 0;
    return player;
  }

  PriWrapper pri = car.GetPRI();
  if (!pri.IsNull()) {
    populatePlayerFromPri(player, pri, playerIndex);
    playerIndex = player.player_index;
  } else {
    // Its position in the car list may be another player's index.
    const auto [entry, added] =
        stableCarPlayerIndices.try_emplace(car.memory_address, nextPlayerIndex);
    nextPlayerIndex += added ? 1 : 0;
    playerIndex = player.player_index = entry->second;
    playerNamesByIndex.try_emplace(playerIndex, std::format("Player {}", playerIndex + 1));
    playerTeamsByIndex.try_emplace(playerIndex, player.is_team_0);
  }
  carPlayerIndices[car.memory_address] = playerIndex;

  if (clientSampling() && (!clientMechanics || car.GetbDeleteMe())) {
    player.boost_amount = player.last_boost_amount = -1.0f;
    return player;
  }
  player.has_rigid_body = 1;
  const bool simulatedHere = !clientSampling() ||
      car.memory_address == gameWrapper->GetLocalCar().memory_address;
  player.rigid_body = sampleRigidBody(car, activeMode == LiveMode::Client && !simulatedHere);
  auto dodge = car.GetDodgeComponent();
  if (simulatedHere) {
    player.jump_active = car.GetbJumped() != 0;
    player.double_jump_active = car.GetbDoubleJumped() != 0;
    recordWheelDodgeRefresh(car, player);
    player.dodge_active = dodge.IsNull() ? 0 : dodge.GetbActive();
  } else if (activeMode == LiveMode::Client) {
    if (frameNumber == 0) {
      replicatedRefreshCars.try_emplace(car.memory_address, car.GetCreationTime());
    }
    auto jump = car.GetJumpComponent();
    auto doubleJump = car.GetDoubleJumpComponent();
    player.jump_active = jump.IsNull() ? 0 : jump.GetReplicatedActive();
    player.double_jump_active = doubleJump.IsNull() ? 0 : doubleJump.GetReplicatedActive();
    player.dodge_active = dodge.IsNull() ? 0 : dodge.GetReplicatedActive();
  }
  if (!dodge.IsNull() && (simulatedHere || activeMode == LiveMode::Client)) {
    const Vector torque = dodge.GetDodgeTorque();
    if (std::isfinite(torque.X) && std::isfinite(torque.Y) && std::isfinite(torque.Z)) {
      sampledDodgeTorques.push_back({playerIndex, {torque.X, torque.Y, torque.Z}});
    }
  }
  player.powerslide_active = car.GetbReplicatedHandbrake() != 0;
  const int loadoutBody = car.GetLoadoutBody();
  if (loadoutBody > 0) {
    player.car_body_id = loadoutBody;
    player.has_car_body_id = 1;
  }

  player.boost_amount = player.last_boost_amount = -1.0f;
  auto boost = car.GetBoostComponent();
  if (boost.IsNull()) {
    lastBoostAmounts.erase(playerIndex);
    return player;
  }
  const auto previous = lastBoostAmounts.find(playerIndex);
  player.boost_active = simulatedHere ? boost.GetbActive() != 0 : (boost.GetReplicatedActive() & 1u) != 0;
  const float amount = boost.GetCurrentBoostAmount();
  const float maximum = boost.GetMaxBoostAmount();
  if (!std::isfinite(amount) || !std::isfinite(maximum) || maximum <= 0.0f) {
    lastBoostAmounts.erase(playerIndex);
    return player;
  }
  player.boost_amount = 255.0f * std::clamp(amount / maximum, 0.0f, 1.0f);
  player.last_boost_amount = previous == lastBoostAmounts.end() ? player.boost_amount : previous->second;
  if (!simulatedHere) {
    player.boost_active |= player.boost_amount < player.last_boost_amount;
  }
  lastBoostAmounts[playerIndex] = player.boost_amount;
  return player;
}

void SubtrActorPlugin::resetLiveState() {
  statsPanelHeldKeys.clear();
  statsScoreboardGame = 0;
  activeMode = LiveMode::None;
  clientFeeds = {};
  reportedFeeds.clear();
  clientTime = 0.0f;
  clientClockWall = std::chrono::steady_clock::now();
  clientWorldTime.reset();
  localSampleIndex = SA_NO_PLAYER_INDEX;
  rejectNextLiveFrame = false;
  if (liveCapture.is_open()) {
    liveCapture.close();
  }
  stopInputScript();
  frameNumber = 0;
  inputTickNumber = 0;
  lastTime = 0.0f;
  lastProcessedGameTime.reset();
  resetProfileTiming();
  sampledPlayers.clear();
  sampledPlayerNames.clear();
  clearPendingFrameEvents();
  lastBoostAmounts.clear();
  carPlayerIndices.clear();
  priPlayerIndices.clear();
  uniqueIdPlayerIndices.clear();
  playerUniqueIdsByIndex.clear();
  stablePriPlayerIndices.clear();
  stableCarPlayerIndices.clear();
  clientRoster.clear();
  playerNamesByIndex.clear();
  playerTeamsByIndex.clear();
  lastPlayerStats.clear();
  airborneDodges.clear();
  replicatedRefreshCars.clear();
  wheelsFreeSamples.clear();
  dodgeRefreshCounters.clear();
  statsPanelHeldKeys.clear();
  boostPadIds.clear();
  boostPadSequences.clear();
  activePadPickups.clear();
  lastTeamScores.reset();
  lastGoalEvent.reset();
  sampledPadStates.clear();
  nextPlayerIndex = 0;
  nextBoostPadId = 1;
  goalReplayActive = false;
#ifdef SUBTR_ACTOR_TESTBED
  observedHooks.fill(0);
#endif
  liveMatchFinished = false;
  liveEngineUnusable = false;
  liveFrameFailureLogged = false;
  livePublishFailureLogged = false;
  if (!hudEventsAreReplay) {
    hudEvents.clear();
  }
  clearLiveAirDribblePreview();
  nextHudEventArrivalOrder = 1;
  recentUiEvents.clear();
  eventPlaylistLastActiveKey.clear();
  mechanicsReviewDecisions.clear();
  mechanicsReviewIndex = 0;
  cachedStatsJson.clear();
  cachedStatsJsonFrameNumber = std::numeric_limits<uint64_t>::max();
  cachedReplayFrameJson.clear();
  cachedReplayFrameJsonTime = -1.0f;
}

void SubtrActorPlugin::clearPendingFrameEvents() {
  pendingTouches.clear();
  pendingDodgeRefreshes.clear();
  pendingBoostPadEvents.clear();
  pendingGoals.clear();
  pendingPlayerStatEvents.clear();
  pendingDemolishes.clear();
}

void SubtrActorPlugin::commitPendingFrameEvents() {
  if (!pendingGoals.empty()) {
    lastGoalEvent = pendingGoals.back();
  }
}

void SubtrActorPlugin::attachPendingFrameEvents(SaLiveFrame &frame) {
  frame.touches = pendingTouches.empty() ? nullptr : pendingTouches.data();
  frame.touch_count = pendingTouches.size();
  frame.dodge_refreshes = pendingDodgeRefreshes.empty() ? nullptr : pendingDodgeRefreshes.data();
  frame.dodge_refresh_count = pendingDodgeRefreshes.size();
  frame.boost_pad_events =
      pendingBoostPadEvents.empty() ? nullptr : pendingBoostPadEvents.data();
  frame.boost_pad_event_count = pendingBoostPadEvents.size();
  frame.goals = pendingGoals.empty() ? nullptr : pendingGoals.data();
  frame.goal_count = pendingGoals.size();
  frame.player_stat_events =
      pendingPlayerStatEvents.empty() ? nullptr : pendingPlayerStatEvents.data();
  frame.player_stat_event_count = pendingPlayerStatEvents.size();
  frame.demolishes = pendingDemolishes.empty() ? nullptr : pendingDemolishes.data();
  frame.demolish_count = pendingDemolishes.size();
}

SaEventTiming SubtrActorPlugin::currentEventTiming() {
  SaEventTiming timing{};
  timing.frame_number = frameNumber;
  ServerWrapper server = liveMatch().game;
  timing.time = sampleTime(server);
  if (!server.IsNull()) {
    timing.seconds_remaining = server.GetSecondsRemaining();
    timing.has_seconds_remaining = 1;
  }
  timing.has_timing = 1;
  return timing;
}

void SubtrActorPlugin::recordTouch(CarWrapper car) {
  if (car.IsNull()) {
    return;
  }

  SaTouchEvent event{};
  event.timing = currentEventTiming();
  if (auto playerIndex = playerIndexForCar(car)) {
    event.player_index = *playerIndex;
    event.has_player = 1;
  }

  bool hasHitTeam = false;
  ServerWrapper server = liveMatch().game;
  if (!server.IsNull()) {
    BallWrapper ball = server.GetBall();
    if (!ball.IsNull()) {
      const unsigned char hitTeam = ball.GetHitTeamNum();
      if (hitTeam == 0 || hitTeam == 1) {
        event.is_team_0 = hitTeam == 0 ? 1 : 0;
        hasHitTeam = true;
      }
    }
  }
  if (!hasHitTeam) {
    PriWrapper pri = car.GetPRI();
    event.is_team_0 = pri.IsNull() || pri.GetTeamNum() == 0 ? 1 : 0;
  }
  pendingTouches.push_back(event);
}

void SubtrActorPlugin::recordReplicatedDodgeRefresh(CarWrapper car) {
  auto match = liveMatch();
  if (match.mode != LiveMode::Client || match.game.memory_address != liveGameEventAddress ||
      liveMatchFinished || liveEngineUnusable || car.GetbDeleteMe() ||
      car.GetWorldInfo().memory_address != match.game.GetWorldInfo().memory_address ||
      car.memory_address == gameWrapper->GetLocalCar().memory_address) {
    return;
  }
  // Initial replication announces the current counter, including zero at spawn.
  const auto created = car.GetCreationTime();
  const auto [it, first] = replicatedRefreshCars.try_emplace(car.memory_address, created);
  if (first || std::exchange(it->second, created) != created || goalReplayActive) {
    return;
  }
  auto pri = car.GetPRI();
  const auto index = playerIndexForCar(car);
  if (!index || pri.IsNull() || pri.IsSpectator() || pri.GetTeamNum() > 1) {
    return;
  }
  SaDodgeRefreshedEvent event{};
  event.timing = currentEventTiming();
  event.player_index = *index;
  event.is_team_0 = pri.GetTeamNum() == 0;
  event.counter_value = ++dodgeRefreshCounters[*index];
  event.wheel_contact = SA_WHEEL_CONTACT_UNKNOWN;
  pendingDodgeRefreshes.push_back(event);
}

void SubtrActorPlugin::recordWheelDodgeRefresh(CarWrapper car, const SaPlayerFrame &player) {
  const auto playerIndex = player.player_index;
  auto server = liveMatch().game;
  auto ball = server.IsNull() ? BallWrapper(0) : server.GetBall();
  auto cars = server.IsNull() ? ArrayWrapper<CarWrapper>(0) : server.GetCars();
  auto sim = car.GetVehicleSim();
  auto wheels = sim.IsNull() ? ArrayWrapper<WheelWrapper>(0) : sim.GetWheels();
  // Another car only when the contact actor is one of the match's cars other than this one.
  auto isOtherCar = [&](uintptr_t actor) {
    if (actor == 0 || actor == car.memory_address || cars.IsNull()) {
      return false;
    }
    for (int index = 0; index < cars.Count(); ++index) {
      auto other = cars.Get(index);
      if (!other.IsNull() && other.memory_address == actor) {
        return true;
      }
    }
    return false;
  };
  // Contacting wheels, those on the ball or another car, and whether any is on something else.
  int contactWheels = 0;
  int ballWheels = 0;
  int carWheels = 0;
  bool otherContact = false;
  bool wheelsRead = !ball.IsNull() && !wheels.IsNull() && wheels.Count() == 4;
  for (int index = 0; wheelsRead && index < wheels.Count(); ++index) {
    auto wheel = wheels.Get(index);
    if (wheel.IsNull()) {
      wheelsRead = false;
      break;
    }
    const auto contact = wheel.GetContact();
    if (contact.bHasContact) {
      ++contactWheels;
      const auto actor = reinterpret_cast<uintptr_t>(contact.Actor);
      if (contact.bHasContactWithWorldGeometry) {
        otherContact = true;
      } else if (actor == ball.memory_address) {
        ++ballWheels;
      } else if (isOtherCar(actor)) {
        ++carWheels;
      } else {
        otherContact = true;
      }
    }
  }
  // Arm while the dodge is spent, or once the wheels have touched nothing for
  // two samples in a row: landing on the ball again while still holding a
  // reset refreshes it, but a wheel flickering off a carried ball does not.
  // The game also reports "on ground" when the wheels rest on the ball or a car.
  bool wheelsLeftEverything = false;
  if (wheelsRead && contactWheels == 0) {
    const auto previous = wheelsFreeSamples.find(playerIndex);
    wheelsLeftEverything = previous != wheelsFreeSamples.end() &&
                           previous->second.car == car.memory_address &&
                           previous->second.frame + 1 == frameNumber;
    wheelsFreeSamples[playerIndex] = {car.memory_address, frameNumber};
  }
  if (!car.HasFlip() || player.jump_active || player.double_jump_active ||
      wheelsLeftEverything) {
    airborneDodges[playerIndex] = {car.memory_address, frameNumber};
    return;
  }
  const auto pending = airborneDodges.find(playerIndex);
  if (pending == airborneDodges.end()) {
    return;
  }
  // The jump flags can clear one physics tick before the last wheel reports contact.
  // Wheels split between the ball and a car say neither surface granted the dodge.
  if (pending->second.car != car.memory_address || frameNumber - pending->second.frame > 2 ||
      car.GetNumWheelWorldContacts() != 0 || otherContact || (ballWheels && carWheels)) {
    airborneDodges.erase(pending);
    return;
  }
  // The game counts a car with three wheels in contact as grounded. Wheels
  // settle onto a surface over several ticks, so stay armed while they do.
  if (!wheelsRead || std::max(ballWheels, carWheels) < 3) {
    if (contactWheels > 0) {
      pending->second.frame = frameNumber;
    }
    return;
  }
  airborneDodges.erase(pending);

  SaDodgeRefreshedEvent event{};
  event.timing = currentEventTiming();
  event.player_index = playerIndex;
  event.is_team_0 = player.is_team_0;
  event.counter_value = ++dodgeRefreshCounters[playerIndex];
  event.wheel_contact = carWheels ? SA_WHEEL_CONTACT_CAR : SA_WHEEL_CONTACT_BALL;
  pendingDodgeRefreshes.push_back(event);
}

std::optional<uint32_t> SubtrActorPlugin::clientBoostPadId(ActorWrapper actor) {
  if (!clientSampling() || !clientMechanics || !liveProcessingEnabled() ||
      liveMatchFinished || liveEngineUnusable || actor.IsNull()) {
    return std::nullopt;
  }
  auto match = liveMatch();
  if (match.game.IsNull() || match.mode != activeMode || match.game.memory_address != liveGameEventAddress ||
      actor.GetWorldInfo().IsNull() || actor.GetWorldInfo().memory_address != match.game.GetWorldInfo().memory_address) {
    return std::nullopt;
  }
  return nearestStandardBoostPadId(actor.GetLocation());
}

void SubtrActorPlugin::samplePadState(ActorWrapper actor) {
  const auto pad = clientBoostPadId(actor);
  if (!pad) {
    return;
  }
  // Poll while the game owns the caller. SDK wrappers do not keep actors alive.
  const bool pickedUp = VehiclePickupWrapper(actor.memory_address).GetbPickedUp() != 0;
  const auto [it, inserted] = sampledPadStates.try_emplace(*pad, pickedUp);
  if (!inserted && std::exchange(it->second, pickedUp) != pickedUp) {
    recordBoostPadEvent(actor, pickedUp ? SaBoostPadEventKindPickedUp : SaBoostPadEventKindAvailable);
  }
}

void SubtrActorPlugin::recordBoostPadEvent(ActorWrapper pickup, SaBoostPadEventKind kind,
                                           uintptr_t picker) {
  if (pickup.IsNull()) {
    return;
  }

  SaBoostPadEvent event{};
  event.timing = currentEventTiming();
  event.pad_id = boostPadId(pickup);
  event.kind = kind;
  if (kind == SaBoostPadEventKindPickedUp) {
    event.sequence = ++boostPadSequences[pickup.memory_address];
    std::optional<uint32_t> playerIndex;
    if (picker != 0) {
      playerIndex = playerIndexForCar(CarWrapper(picker));
    }
    if (!playerIndex) {
      playerIndex = playerIndexForNearestCar(pickup, BOOST_PICKUP_ATTRIBUTION_RADIUS);
    }
    if (playerIndex) {
      event.player_index = *playerIndex;
      event.has_player = 1;
    }
  }
  pendingBoostPadEvents.push_back(event);
}

void SubtrActorPlugin::recordGoal(ServerWrapper server, GoalWrapper goal) {
  SaGoalEvent event{};
  event.timing = currentEventTiming();
  sampleTeamScores(server, event);
  if (auto scoringTeam = scoringTeamFromScoreDelta(event)) {
    event.scoring_team_is_team_0 = *scoringTeam ? 1 : 0;
  } else if (!goal.IsNull()) {
    event.scoring_team_is_team_0 = goal.GetTeamNum() == 0 ? 0 : 1;
  } else if (!server.IsNull()) {
    const unsigned char scoredOnTeam = server.GetReplicatedScoredOnTeam();
    if (scoredOnTeam == 0 || scoredOnTeam == 1) {
      event.scoring_team_is_team_0 = scoredOnTeam == 0 ? 0 : 1;
    }
  }
  // The hook's score index identifies the team. Only a player counter credits a scorer.
  if (!server.IsNull()) {
    auto pris = server.GetPRIs();
    for (int i = 0; !pris.IsNull() && i < pris.Count(); ++i) {
      auto pri = pris.Get(i);
      if (pri.IsNull() || pri.GetTeamNum() != (event.scoring_team_is_team_0 ? 0 : 1)) {
        continue;
      }
      const auto prior = lastPlayerStats.find(pri.memory_address);
      if (prior != lastPlayerStats.end() && pri.GetMatchGoals() - prior->second.goals == 1) {
        if (event.has_player) {
          event.has_player = 0;
          break;
        }
        if (auto scorer = playerIndexForPri(pri)) {
          event.player_index = *scorer;
          event.has_player = 1;
        }
      }
    }
  }
  if (goalEventIsDuplicate(event)) {
    return;
  }
  expireLiveAirDribblePreview();
  rememberTeamScores(event);
  pushGoalEventMessage(event);
  pendingGoals.push_back(event);
}

void SubtrActorPlugin::recordTickerDemolish(PriWrapper receiver, PriWrapper victim) {
  const auto attackerIndex = playerIndexForPri(receiver);
  const auto victimIndex = playerIndexForPri(victim);
  if (!attackerIndex || !victimIndex || attackerIndex == victimIndex) {
    return;
  }
  auto timing = currentEventTiming();
  auto body = [&](PriWrapper pri, uint32_t index) -> std::optional<SaRigidBody> {
    auto car = pri.GetCar();
    if (!car.IsNull()) {
      return sampleRigidBody(car);
    }
    if (timing.time - lastTime <= 0.25f) {
      for (const auto &player : sampledPlayers) {
        if (player.player_index == index && player.has_rigid_body) {
          return player.rigid_body;
        }
      }
    }
    return std::nullopt;
  };
  const auto attacker = body(receiver, *attackerIndex);
  const auto target = body(victim, *victimIndex);
  if (attacker && target) {
    SaDemolishEvent event{};
    event.timing = timing;
    event.attacker_index = *attackerIndex;
    event.victim_index = *victimIndex;
    event.attacker_velocity = attacker->linear_velocity;
    event.victim_velocity = target->linear_velocity;
    event.victim_location = target->location;
    event.active_duration_seconds = DEMO_ACTIVE_DURATION_SECONDS;
    pendingDemolishes.push_back(event);
  }
}

void SubtrActorPlugin::recordDemolish(CarWrapper victim, ActorWrapper demolisher) {
  if (victim.IsNull() || demolisher.IsNull()) {
    return;
  }

  // Car_TA.Demolish takes any rigid-body actor, such as a map's kill volume.
  ServerWrapper server = liveMatch().game;
  if (server.IsNull()) {
    return;
  }
  ArrayWrapper<CarWrapper> cars = server.GetCars();
  bool demolisherIsCar = false;
  for (int i = 0; !cars.IsNull() && i < cars.Count() && !demolisherIsCar; i += 1) {
    demolisherIsCar = cars.Get(i).memory_address == demolisher.memory_address;
  }
  if (!demolisherIsCar) {
    return;
  }
  CarWrapper attacker(demolisher.memory_address);
  const auto victimIndex = playerIndexForCar(victim);
  const auto attackerIndex = playerIndexForCar(attacker);
  if (!victimIndex || !attackerIndex) {
    return;
  }

  SaDemolishEvent event{};
  event.timing = currentEventTiming();
  event.attacker_index = *attackerIndex;
  event.victim_index = *victimIndex;
  event.attacker_velocity = toSaVec3(attacker.GetVelocity());
  event.victim_velocity = toSaVec3(victim.GetVelocity());
  event.victim_location = toSaVec3(victim.GetLocation());
  event.active_duration_seconds = DEMO_ACTIVE_DURATION_SECONDS;
  pendingDemolishes.push_back(event);
}

void SubtrActorPlugin::recordPlayerStatDeltas(
    PriWrapper pri,
    uint32_t playerIndex,
    uint8_t isTeam0) {
  if (pri.IsNull()) {
    return;
  }

  const PlayerStatSnapshot current{
      pri.GetMatchShots(),
      pri.GetMatchSaves(),
      pri.GetMatchAssists(),
      pri.GetMatchDemolishes(),
      pri.GetMatchGoals(),
  };
  auto [it, inserted] = lastPlayerStats.emplace(pri.memory_address, current);
  if (inserted) {
    return;
  }

  auto pushStats = [&](int previous, int next, SaPlayerStatEventKind kind) {
    const int count = next - previous;
    for (int i = 0; i < count; i += 1) {
      SaPlayerStatEvent event{};
      event.timing = currentEventTiming();
      event.player_index = playerIndex;
      event.is_team_0 = isTeam0;
      event.kind = kind;
      if (kind == SaPlayerStatEventKindShot) {
        ServerWrapper server = liveMatch().game;
        if (!server.IsNull()) {
          BallWrapper ball = server.GetBall();
          if (!ball.IsNull()) {
            event.has_shot_ball = 1;
            event.shot_ball = sampleRigidBody(ball);
          }
        }

        CarWrapper car = pri.GetCar();
        if (!car.IsNull()) {
          event.has_shot_player = 1;
          event.shot_player = sampleRigidBody(car);
        }
      }
      pushPlayerStatEventMessage(event);
      pendingPlayerStatEvents.push_back(event);
    }
  };
  pushStats(it->second.shots, current.shots, SaPlayerStatEventKindShot);
  pushStats(it->second.saves, current.saves, SaPlayerStatEventKindSave);
  pushStats(it->second.assists, current.assists, SaPlayerStatEventKindAssist);
  it->second = current;
}

std::optional<uint32_t> SubtrActorPlugin::playerIndexForCar(CarWrapper car) {
  if (car.IsNull()) {
    return std::nullopt;
  }

  const auto carMatch = carPlayerIndices.find(car.memory_address);
  if (carMatch != carPlayerIndices.end()) {
    return carMatch->second;
  }

  PriWrapper pri = car.GetPRI();
  if (!pri.IsNull()) {
    return playerIndexForPri(pri);
  }
  return std::nullopt;
}

std::optional<uint32_t> SubtrActorPlugin::playerIndexForPri(PriWrapper pri) {
  if (pri.IsNull()) {
    return std::nullopt;
  }

  const auto priMatch = priPlayerIndices.find(pri.memory_address);
  if (priMatch != priPlayerIndices.end()) {
    return priMatch->second;
  }

  const uint32_t playerIndex = stablePlayerIndexForPri(pri, nextPlayerIndex);
  priPlayerIndices[pri.memory_address] = playerIndex;
  return playerIndex;
}

std::optional<uint32_t> SubtrActorPlugin::playerIndexForNearestCar(
    ActorWrapper actor,
    float maxDistance) {
  if (actor.IsNull()) {
    return std::nullopt;
  }

  ServerWrapper server = liveMatch().game;
  if (server.IsNull()) {
    return std::nullopt;
  }

  ArrayWrapper<CarWrapper> cars = server.GetCars();
  if (cars.IsNull()) {
    return std::nullopt;
  }

  const Vector actorLocation = actor.GetLocation();
  const int carCount = cars.Count();
  std::optional<uint32_t> bestIndex;
  float bestDistance = maxDistance;
  for (int i = 0; i < carCount; i += 1) {
    CarWrapper car = cars.Get(i);
    if (car.IsNull()) {
      continue;
    }

    const float distance = (car.GetLocation() - actorLocation).magnitude();
    if (distance <= bestDistance) {
      if (auto playerIndex = playerIndexForCar(car)) {
        bestDistance = distance;
        bestIndex = *playerIndex;
      }
    }
  }

  return bestIndex;
}

uint32_t SubtrActorPlugin::stablePlayerIndexForPri(PriWrapper pri, uint32_t fallbackIndex) {
  if (pri.IsNull()) {
    return fallbackIndex;
  }

  const bool bot = pri.GetbBot() != 0;
  const std::string uniqueId = bot ? "" : pri.GetUniqueIdWrapper().GetIdString();
  if (clientSampling()) {
    // Two participants can share an offline account. A match PRI owns one slot.
    const int matchPlayerId = pri.GetPlayerID();
    const auto existing = clientRoster.find(pri.memory_address);
    if (existing != clientRoster.end() && existing->second.matchPlayerId == matchPlayerId &&
        existing->second.account == uniqueId && existing->second.bot == bot) {
      return existing->second.index;
    }
    const uint32_t index = nextPlayerIndex++;
    clientRoster.insert_or_assign(pri.memory_address, ClientRosterEntry{matchPlayerId, uniqueId, bot, index});
    if (!uniqueId.empty()) {
      uniqueIdPlayerIndices[uniqueId] = index;
      playerUniqueIdsByIndex[index] = uniqueId;
    }
    return index;
  }
  const auto owned = stablePriPlayerIndices.find(pri.memory_address);
  if (owned != stablePriPlayerIndices.end() && owned->second.first == uniqueId) {
    return owned->second.second;
  }
  // A rejoining account gets its index back, unless another PRI on the same
  // account holds it.
  const auto account =
      uniqueId.empty() ? uniqueIdPlayerIndices.end() : uniqueIdPlayerIndices.find(uniqueId);
  const bool accountIndexFree = account != uniqueIdPlayerIndices.end() &&
      std::ranges::none_of(priPlayerIndices, [&](const auto &held) {
        return held.first != pri.memory_address && held.second == account->second;
      });
  const uint32_t playerIndex = accountIndexFree ? account->second : nextPlayerIndex++;
  if (!uniqueId.empty() && account == uniqueIdPlayerIndices.end()) {
    uniqueIdPlayerIndices[uniqueId] = playerIndex;
    playerUniqueIdsByIndex[playerIndex] = uniqueId;
  }
  stablePriPlayerIndices.insert_or_assign(pri.memory_address, std::pair{uniqueId, playerIndex});
  return playerIndex;
}

uint32_t SubtrActorPlugin::boostPadId(ActorWrapper pickup) {
  if (!pickup.IsNull()) {
    if (auto standardPadId = nearestStandardBoostPadId(pickup.GetLocation())) {
      return *standardPadId;
    }
  }

  const uintptr_t pickupAddress = pickup.memory_address;
  const auto existing = boostPadIds.find(pickupAddress);
  if (existing != boostPadIds.end()) {
    return existing->second;
  }

  const uint32_t id = NON_STANDARD_BOOST_PAD_ID_START + nextBoostPadId++;
  boostPadIds[pickupAddress] = id;
  return id;
}

void SubtrActorPlugin::sampleTeamScores(ServerWrapper server, SaLiveFrame &frame) {
  if (server.IsNull()) {
    return;
  }

  ArrayWrapper<TeamWrapper> teams = server.GetTeams();
  if (teams.IsNull()) {
    return;
  }

  const int teamCount = teams.Count();
  for (int i = 0; i < teamCount; i += 1) {
    TeamWrapper team = teams.Get(i);
    if (team.IsNull()) {
      continue;
    }
    const int teamIndex = team.GetTeamIndex();
    if (teamIndex == 0) {
      frame.team_zero_score = team.GetScore();
      frame.has_team_zero_score = 1;
    } else if (teamIndex == 1) {
      frame.team_one_score = team.GetScore();
      frame.has_team_one_score = 1;
    }
  }
}

void SubtrActorPlugin::sampleTeamScores(ServerWrapper server, SaGoalEvent &goal) {
  if (server.IsNull()) {
    return;
  }

  ArrayWrapper<TeamWrapper> teams = server.GetTeams();
  if (teams.IsNull()) {
    return;
  }

  const int teamCount = teams.Count();
  for (int i = 0; i < teamCount; i += 1) {
    TeamWrapper team = teams.Get(i);
    if (team.IsNull()) {
      continue;
    }
    const int teamIndex = team.GetTeamIndex();
    if (teamIndex == 0) {
      goal.team_zero_score = team.GetScore();
      goal.has_team_zero_score = 1;
    } else if (teamIndex == 1) {
      goal.team_one_score = team.GetScore();
      goal.has_team_one_score = 1;
    }
  }
}

std::optional<bool> SubtrActorPlugin::scoringTeamFromScoreDelta(
    const SaGoalEvent &goal) const {
  if (!lastTeamScores || goal.has_team_zero_score == 0 || goal.has_team_one_score == 0) {
    return std::nullopt;
  }

  const bool teamZeroScored = goal.team_zero_score > lastTeamScores->first;
  const bool teamOneScored = goal.team_one_score > lastTeamScores->second;
  if (teamZeroScored == teamOneScored) {
    return std::nullopt;
  }
  return teamZeroScored;
}

void SubtrActorPlugin::rememberTeamScores(const SaLiveFrame &frame) {
  if (frame.has_team_zero_score != 0 && frame.has_team_one_score != 0) {
    lastTeamScores = std::make_pair(frame.team_zero_score, frame.team_one_score);
  }
}

void SubtrActorPlugin::rememberTeamScores(const SaGoalEvent &goal) {
  if (goal.has_team_zero_score != 0 && goal.has_team_one_score != 0) {
    lastTeamScores = std::make_pair(goal.team_zero_score, goal.team_one_score);
  }
}

bool SubtrActorPlugin::goalEventIsDuplicate(const SaGoalEvent &goal) const {
  const SaGoalEvent *previous = nullptr;
  if (!pendingGoals.empty()) {
    previous = &pendingGoals.back();
  } else if (lastGoalEvent) {
    previous = &*lastGoalEvent;
  }
  if (!previous) {
    return false;
  }

  if (goal.has_team_zero_score != 0 && goal.has_team_one_score != 0 &&
      previous->has_team_zero_score != 0 && previous->has_team_one_score != 0) {
    return goal.team_zero_score == previous->team_zero_score &&
           goal.team_one_score == previous->team_one_score;
  }

  return goal.scoring_team_is_team_0 == previous->scoring_team_is_team_0 &&
         std::abs(goal.timing.time - previous->timing.time) <=
             GOAL_EVENT_DEDUPE_WINDOW_SECONDS;
}

std::string SubtrActorPlugin::readJsonBuffer(JsonLen len, WriteJson write) const {
  if (!engine || !len || !write) {
    return {};
  }

  const size_t byteCount = len(engine);
  if (byteCount == 0) {
    return {};
  }

  std::string buffer(byteCount, '\0');
  const size_t written =
      write(engine, reinterpret_cast<uint8_t *>(buffer.data()), buffer.size());
  buffer.resize(written);
  return buffer;
}
