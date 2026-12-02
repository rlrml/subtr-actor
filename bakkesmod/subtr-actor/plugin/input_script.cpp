// Included by SubtrActorPlugin.cpp; shares the plugin translation unit.
//
// Scripted inputs ("TAS") used to exercise live detection
// without a human driver. A script places the car and ball, then sets
// controller inputs on exact physics ticks, so a run is repeatable and fires
// the game's real touch, jump, and boost events. See bakkesmod/dev/scripts.
namespace {
constexpr char SET_VEHICLE_INPUT_EVENT[] = "Function TAGame.Car_TA.SetVehicleInput";
constexpr float SCRIPT_DEGREES_TO_UNREAL = 32768.0f / 180.0f;

std::vector<std::string> scriptWords(const std::string &line) {
  std::istringstream stream(line.substr(0, line.find('#')));
  std::vector<std::string> words;
  for (std::string word; stream >> word;) {
    words.push_back(word);
  }
  return words;
}

bool scriptFloats(const std::vector<std::string> &words, size_t first, size_t count, float *out) {
  if (words.size() < first + count) {
    return false;
  }
  for (size_t index = 0; index < count; index += 1) {
    out[index] = static_cast<float>(std::atof(words[first + index].c_str()));
  }
  return true;
}
} // namespace

void SubtrActorPlugin::runInputScriptCommand(std::vector<std::string> params) {
  if (params.size() < 2) {
    cvarManager->log("subtr-actor: usage: subtr_actor_run_script <script_path>");
    return;
  }
  if (!inputScriptAllowed()) {
    cvarManager->log("subtr-actor: input scripts only run in freeplay or an offline match");
    return;
  }
  std::ifstream file(std::filesystem::u8path(params[1]));
  if (!file) {
    cvarManager->log(std::format("subtr-actor: could not open input script {}", params[1]));
    return;
  }

  stopInputScript();
  InputScript script;
  int lineNumber = 0;
  for (std::string line; std::getline(file, line);) {
    lineNumber += 1;
    std::vector<std::string> words = scriptWords(line);
    if (words.empty()) {
      continue;
    }

    InputScriptStep step;
    size_t firstAction = 0;
    if (words[0].ends_with(':')) {
      step.tick = std::atoi(words[0].c_str());
      firstAction = 1;
    }
    bool valid = words.size() > firstAction;
    for (size_t index = firstAction; valid && index < words.size(); index += 1) {
      const std::string &word = words[index];
      const size_t equals = word.find('=');
      if (equals != std::string::npos) {
        step.inputs.emplace_back(
            word.substr(0, equals),
            static_cast<float>(std::atof(word.c_str() + equals + 1)));
        continue;
      }
      float values[9]{};
      if ((word == "car" || word == "bot") && scriptFloats(words, index + 1, 6, values)) {
        auto &state = word == "car" ? step.car : step.bot;
        state = std::array<float, 9>{};
        std::copy_n(values, 6, state->begin());
        index += 6;
        if (scriptFloats(words, index + 1, 3, values)) {
          std::copy_n(values, 3, state->begin() + 6);
          index += 3;
        }
      } else if (word == "ball" && scriptFloats(words, index + 1, 3, values)) {
        step.ball = std::array<float, 6>{};
        std::copy_n(values, 3, step.ball->begin());
        index += 3;
        if (scriptFloats(words, index + 1, 3, values)) {
          std::copy_n(values, 3, step.ball->begin() + 3);
          index += 3;
        }
      } else if (word == "follow" && scriptFloats(words, index + 1, 3, values)) {
        step.follow = std::array<float, 3>{values[0], values[1], values[2]};
        index += 3;
      } else if (word == "release") {
        step.release = true;
      } else if (word == "end") {
        step.end = true;
      } else {
        valid = false;
      }
    }
    if (!valid) {
      cvarManager->log(std::format(
          "subtr-actor: input script {} line {} is not understood: {}",
          params[1],
          lineNumber,
          line));
      return;
    }
    script.steps.push_back(std::move(step));
  }
  if (script.steps.empty()) {
    cvarManager->log(std::format("subtr-actor: input script {} is empty", params[1]));
    return;
  }
  std::stable_sort(
      script.steps.begin(),
      script.steps.end(),
      [](const InputScriptStep &left, const InputScriptStep &right) {
        return left.tick < right.tick;
      });

  ServerWrapper gameEvent = gameWrapper->GetCurrentGameState();
  if (gameEvent.IsNull()) {
    cvarManager->log("subtr-actor: input scripts need a running game");
    return;
  }
  script.gameEventAddress = gameEvent.memory_address;
  inputScript = std::move(script);
  gameWrapper->HookEventWithCaller<CarWrapper>(
      SET_VEHICLE_INPUT_EVENT,
      [this](CarWrapper car, void *eventParams, std::string) {
        tickInputScript(car, static_cast<ControllerInput *>(eventParams));
      });
  cvarManager->log(std::format(
      "subtr-actor: running input script {} ({} steps)",
      params[1],
      inputScript->steps.size()));
}

void SubtrActorPlugin::stopInputScript() {
  inputScriptFinished = false;
  if (!inputScript) {
    return;
  }
  inputScript.reset();
  gameWrapper->UnhookEvent(SET_VEHICLE_INPUT_EVENT);
}

bool SubtrActorPlugin::inputScriptSessionChanged() {
  if (!inputScript) {
    return false;
  }
  if (!gameWrapper->IsInGame() && !gameWrapper->IsInFreeplay()) {
    return true;
  }
  // A briefly missing wrapper is not a new session.
  ServerWrapper gameEvent = gameWrapper->GetCurrentGameState();
  return !gameEvent.IsNull() && gameEvent.memory_address != inputScript->gameEventAddress;
}

void SubtrActorPlugin::tickInputScript(CarWrapper car, ControllerInput *input) {
  if (!inputScript || inputScriptFinished || !input || car.IsNull() || !inputScriptAllowed()) {
    return;
  }
  if (inputScriptSessionChanged()) {
    // Unhooking from inside the hook is not safe; frameTick stops it.
    inputScriptFinished = true;
    return;
  }
  CarWrapper localCar = gameWrapper->GetLocalCar();
  if (localCar.IsNull() || localCar.memory_address != car.memory_address) {
    return;
  }
  ServerWrapper server = gameWrapper->GetCurrentGameState();
  BallWrapper ball = server.IsNull() ? BallWrapper(0) : server.GetBall();

  InputScript &script = *inputScript;
  const auto place = [](CarWrapper target, const std::array<float, 9> &state) {
    target.SetLocation(Vector{state[0], state[1], state[2]});
    target.SetCarRotation(Rotator{
        static_cast<int>(state[3] * SCRIPT_DEGREES_TO_UNREAL),
        static_cast<int>(state[4] * SCRIPT_DEGREES_TO_UNREAL),
        static_cast<int>(state[5] * SCRIPT_DEGREES_TO_UNREAL),
    });
    target.SetVelocity(Vector{state[6], state[7], state[8]});
    target.SetAngularVelocity(Vector{0.0f, 0.0f, 0.0f}, false);
  };
  const auto firstBot = [&server]() {
    if (server.IsNull()) {
      return CarWrapper(0);
    }
    auto cars = server.GetCars();
    for (int i = 0; !cars.IsNull() && i < cars.Count(); ++i) {
      auto other = cars.Get(i);
      auto pri = other.IsNull() ? PriWrapper(0) : other.GetPRI();
      if (!pri.IsNull() && pri.GetbBot()) {
        return other;
      }
    }
    return CarWrapper(0);
  };
  bool finished = false;
  while (script.nextStep < script.steps.size() &&
         script.steps[script.nextStep].tick <= script.tick) {
    const InputScriptStep &step = script.steps[script.nextStep++];
    if (step.car) {
      place(car, *step.car);
    }
    if (step.bot) {
      script.bot = step.bot;
      if (auto bot = firstBot(); !bot.IsNull()) {
        place(bot, *step.bot);
      }
    }
    if (step.ball && !ball.IsNull()) {
      const std::array<float, 6> &state = *step.ball;
      ball.SetLocation(Vector{state[0], state[1], state[2]});
      ball.SetVelocity(Vector{state[3], state[4], state[5]});
      ball.SetAngularVelocity(Vector{0.0f, 0.0f, 0.0f}, false);
    }
    if (step.follow) {
      script.follow = step.follow;
    }
    if (step.release) {
      script.follow.reset();
    }
    for (const auto &[name, value] : step.inputs) {
      if (name == "throttle") {
        script.input.Throttle = value;
      } else if (name == "steer") {
        script.input.Steer = value;
      } else if (name == "pitch") {
        script.input.Pitch = value;
      } else if (name == "yaw") {
        script.input.Yaw = value;
      } else if (name == "roll") {
        script.input.Roll = value;
      } else if (name == "jump") {
        script.input.Jump = value != 0.0f;
      } else if (name == "boost") {
        script.input.ActivateBoost = value != 0.0f;
        script.input.HoldingBoost = value != 0.0f;
      } else if (name == "handbrake") {
        script.input.Handbrake = value != 0.0f;
      } else if (name == "trace" && value != 0.0f) {
        const Vector position = car.GetLocation();
        const Vector velocity = car.GetVelocity();
        const Vector spin = car.GetAngularVelocity();
        const Rotator rotation = car.GetRotation();
        const SaQuat quat = sampleRigidBody(car).rotation;
        auto dodge = car.GetDodgeComponent();
        const float time = server.IsNull() ? 0.0f : server.GetSecondsElapsed();
        auto sim = car.GetVehicleSim();
        auto wheels = sim.IsNull() ? ArrayWrapper<WheelWrapper>(0) : sim.GetWheels();
        int wheelContacts = 0;
        int ballWheels = 0;
        for (int index = 0; !wheels.IsNull() && index < wheels.Count(); ++index) {
          const auto contact = wheels.Get(index).GetContact();
          wheelContacts += contact.bHasContact ? 1 : 0;
          ballWheels += contact.bHasContact && !ball.IsNull() &&
                                reinterpret_cast<uintptr_t>(contact.Actor) == ball.memory_address
                            ? 1
                            : 0;
        }
        cvarManager->log(std::format(
            "subtr-actor: script trace tick={} time={:.4f} "
            "car=({:.1f},{:.1f},{:.1f}) velocity=({:.1f},{:.1f},{:.1f}) "
            "angles=({:.1f},{:.1f},{:.1f}) quat=({:.4f},{:.4f},{:.4f},{:.4f}) "
            "spin=({:.2f},{:.2f},{:.2f}) dodge={} ground={} flip={} jumped={} doubleJumped={} "
            "wheels={} ballWheels={}",
            script.tick, time,
            position.X, position.Y, position.Z, velocity.X, velocity.Y, velocity.Z,
            rotation.Pitch / SCRIPT_DEGREES_TO_UNREAL, rotation.Yaw / SCRIPT_DEGREES_TO_UNREAL,
            rotation.Roll / SCRIPT_DEGREES_TO_UNREAL, quat.x, quat.y, quat.z, quat.w, spin.X, spin.Y, spin.Z,
            !dodge.IsNull() && dodge.GetbActive() != 0, car.IsOnGround(), car.HasFlip(),
            car.GetbJumped() != 0, car.GetbDoubleJumped() != 0, wheelContacts, ballWheels));
        if (!ball.IsNull()) {
          const Vector position = ball.GetLocation();
          const Vector velocity = ball.GetVelocity();
          cvarManager->log(std::format(
              "subtr-actor: script trace tick={} time={:.4f} "
              "ball=({:.1f},{:.1f},{:.1f}) velocity=({:.1f},{:.1f},{:.1f})",
              script.tick, time,
              position.X, position.Y, position.Z, velocity.X, velocity.Y, velocity.Z));
        }
      } else if (name == "clear_bots" && value != 0.0f && !server.IsNull()) {
        auto cars = server.GetCars();
        for (int i = 0; !cars.IsNull() && i < cars.Count(); ++i) {
          auto other = cars.Get(i);
          auto pri = other.IsNull() ? PriWrapper(0) : other.GetPRI();
          if (!pri.IsNull() && pri.GetbBot()) {
            other.SetLocation(Vector{-3000.0f + 500.0f * (i % 12), -4200.0f, 25.0f});
            other.SetVelocity(Vector{0, 0, 0});
            other.SetAngularVelocity(Vector{0, 0, 0}, false);
          }
        }
      } else if (name == "hold_bot") {
        script.holdBot = value != 0.0f;
      } else if (name == "boost_amount") {
        BoostWrapper boost = car.GetBoostComponent();
        if (!boost.IsNull()) {
          boost.SetBoostAmount(value / 100.0f);
        }
      }
    }
    finished = finished || step.end;
  }

  if (script.holdBot && script.bot) {
    // Pin the bot as a platform; its own inputs would drive it away.
    if (auto bot = firstBot(); !bot.IsNull()) {
      std::array<float, 9> state = *script.bot;
      std::fill(state.begin() + 6, state.end(), 0.0f);
      place(bot, state);
    }
  }

  if (script.follow && !ball.IsNull()) {
    // Carry the ball at a fixed offset in the car's heading frame; a real
    // balanced carry is too unstable to script open-loop.
    constexpr float unrealToRadians = 3.14159265358979f / 32768.0f;
    const float yaw = static_cast<float>(car.GetRotation().Yaw) * unrealToRadians;
    const Vector carLocation = car.GetLocation();
    const std::array<float, 3> &offset = *script.follow;
    ball.SetLocation(Vector{
        carLocation.X + offset[0] * std::cos(yaw) - offset[1] * std::sin(yaw),
        carLocation.Y + offset[0] * std::sin(yaw) + offset[1] * std::cos(yaw),
        carLocation.Z + offset[2],
    });
    ball.SetVelocity(car.GetVelocity());
    ball.SetAngularVelocity(Vector{0.0f, 0.0f, 0.0f}, false);
  }

  // The game derives the dodge direction from these at the second jump.
  script.input.DodgeForward = -script.input.Pitch;
  script.input.DodgeStrafe = script.input.Yaw;
  script.input.Jumped = script.input.Jump && !script.jumpWasDown;
  script.jumpWasDown = script.input.Jump;
  *input = script.input;
  script.tick += 1;

  if (finished || script.nextStep >= script.steps.size()) {
    cvarManager->log(std::format("subtr-actor: input script finished after {} ticks", script.tick));
    // Unhooking from inside the hook is not safe; defer it one frame.
    inputScriptFinished = true;
  }
}

void SubtrActorPlugin::logHudEventsCommand(std::vector<std::string> params) {
  const size_t count =
      params.size() > 1 ? static_cast<size_t>(std::max(1, std::atoi(params[1].c_str()))) : 20;
  const size_t first = hudEvents.size() > count ? hudEvents.size() - count : 0;
  cvarManager->log(std::format(
      "subtr-actor: hud events: {} total, source={}",
      hudEvents.size(),
      hudEventsAreReplay ? "replay" : "live"));
  for (size_t index = first; index < hudEvents.size(); index += 1) {
    const SaReplayAnnotation &event = hudEvents[index];
    cvarManager->log(std::format(
        "subtr-actor: hud event: kind={} player={} start={:.2f} end={:.2f} confidence={:.2f}",
        mechanicToken(event.kind),
        playerLabel(event.player_index, event.is_team_0),
        event.start_time,
        event.end_time,
        event.confidence));
  }
}

void SubtrActorPlugin::offlineJoinCommand(std::vector<std::string> params) {
  const auto match = liveMatch();
  if (params.size() != 3 || gameWrapper->IsInOnlineGame() ||
      (match.mode != LiveMode::None && !inputScriptAllowed())) {
    return;
  }
  auto server = gameWrapper->GetGameEventAsServer();
  if (params[1] == "prepare") {
    joinPreviousServer = server.memory_address;
    joinPreviousGuid = server.IsNull() ? "" : server.GetMatchGUID();
    joinRequest = params[2];
    cvarManager->log("subtr-actor: join " + params[2] + " prepared");
    return;
  }
  if (!inputScriptAllowed() || params[1] != "blue" || params[2] != joinRequest || gameWrapper->IsInReplay() ||
      gameWrapper->IsInFreeplay() || server.IsNull() || server.GetbMatchEnded() ||
      (server.memory_address == joinPreviousServer && server.GetMatchGUID() == joinPreviousGuid)) {
    return;
  }
  auto controller = gameWrapper->GetPlayerController();
  if (controller.IsNull()) {
    return;
  }
  auto car = gameWrapper->GetLocalCar();
  auto pri = car.IsNull() ? PriWrapper(0) : car.GetPRI();
  if (!pri.IsNull() && pri.GetTeamNum() == 0 && !pri.IsSpectator()) {
    cvarManager->log("subtr-actor: join " + params[2] + " confirmed blue");
    joinRequest.clear();
  } else {
    controller.ChangeTeam(0);
  }
}

void SubtrActorPlugin::logHudStatus() {
  std::lock_guard lock(hudMutex);
#ifdef SUBTR_ACTOR_TESTBED
  cvarManager->log(std::format(
      "subtr-actor: observed hooks touch={} pickup={} spawn={} goal={} demo={} ticker={} replayBegin={} replayEnd={}",
      observedHooks[0], observedHooks[1], observedHooks[2], observedHooks[3], observedHooks[4],
      observedHooks[5], observedHooks[6], observedHooks[7]));
  auto game = liveMatch().game;
  if (!game.IsNull()) {
    cvarManager->log(std::format(
        "subtr-actor: match type={} state={} wait={} countdown={} round={} replay={} "
        "seconds={} overtime={} overtimeSeconds={} ended={} winner={}",
        game.GetMatchTypeName(), game.GetReplicatedStateIndex(), game.GetWaitTimeRemaining(),
        game.GetReplicatedGameStateTimeRemaining(), game.GetbRoundActive(), goalReplayActive,
        game.GetSecondsRemaining(), game.GetbOverTime(), game.GetOvertimeTimePlayed(),
        game.GetbMatchEnded(), !game.GetMatchWinner().IsNull()));
  }
#endif
  const auto &panel = hudFrame.stats;
  const auto &timeline = panel.timeline;
  size_t marks = 0;
  for (const auto &lane : timeline.lanes) {
    marks += lane.markTotal;
  }
  const auto kind = statsTimelineCursorKind();
  cvarManager->log(std::format(
      "subtr-actor: hud status open={} full={} page={} ended={} frame={} unusable={} "
      "now={:.3f} end={:.3f} selected={} kinds={} marks={}",
      statsPanelOpen, statsPanelFullMatch, statsPanelPage, liveMatchEnded, frameNumber,
      liveEngineUnusable, timeline.nowSeconds, timeline.durationSeconds,
      kind ? mechanicToken(*kind) : "-", timeline.key.size(), marks));
}
