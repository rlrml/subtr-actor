// Included by SubtrActorPlugin.cpp; shares the plugin translation unit.
//
// Per-event HUD routing (feed, callout, or off), its presets, and their
// settings UI.
namespace {
using HudRoute = SubtrActorPlugin::HudRoute;
using HudTier = SubtrActorPlugin::HudTier;

constexpr auto HUD_ROUTABLE_KINDS = std::to_array<SaMechanicKind>({
    SaMechanicKindGoal,
    SaMechanicKindFlipReset,
    SaMechanicKindCeilingShot,
    SaMechanicKindDoubleTap,
    SaMechanicKindAirDribble,
    SaMechanicKindFlick,
    SaMechanicKindWallAerialShot,
    SaMechanicKindBallCarry,
    SaMechanicKindWallAerial,
    SaMechanicKindSpeedFlip,
    SaMechanicKindHalfFlip,
    SaMechanicKindWavedash,
    SaMechanicKindOneTimer,
    SaMechanicKindPass,
    SaMechanicKindHalfVolley,
    SaMechanicKindBackboard,
    SaMechanicKindBump,
    SaMechanicKindDemo,
    SaMechanicKindSave,
    SaMechanicKindAssist,
    SaMechanicKindBoostPickup,
    SaMechanicKindFiftyFifty,
    SaMechanicKindWhiff,
    SaMechanicKindCenter,
    SaMechanicKindShot,
    SaMechanicKindDeath,
});

struct HudBuiltinPreset {
  const char *name;
  // Indexed by HudTier: minor, standard, highlight.
  std::array<HudRoute, 3> routeByTier;
};

constexpr auto HUD_BUILTIN_PRESETS = std::to_array<HudBuiltinPreset>({
    {"standard", {HudRoute::Off, HudRoute::Feed, HudRoute::Callout}},
    {"feed", {HudRoute::Off, HudRoute::Feed, HudRoute::Feed}},
    {"callouts", {HudRoute::Off, HudRoute::Off, HudRoute::Callout}},
    {"everything", {HudRoute::Feed, HudRoute::Feed, HudRoute::Callout}},
    {"off", {HudRoute::Off, HudRoute::Off, HudRoute::Off}},
});

constexpr auto HUD_ROUTE_NAMES = std::to_array<const char *>({"off", "feed", "callout"});

using HudRouteTable = std::array<std::optional<HudRoute>, 64>;

const char *hudRouteName(HudRoute route) {
  return HUD_ROUTE_NAMES[static_cast<size_t>(route)];
}

std::optional<HudRoute> hudParseRoute(std::string_view text) {
  const std::string token = normalizeEventFilterToken(text);
  for (size_t index = 0; index < HUD_ROUTE_NAMES.size(); index += 1) {
    if (token == HUD_ROUTE_NAMES[index]) {
      return static_cast<HudRoute>(index);
    }
  }
  return std::nullopt;
}

std::optional<SaMechanicKind> hudRoutableKind(std::string_view text) {
  const std::string token = normalizeEventFilterToken(text);
  for (const SaMechanicKind kind : HUD_ROUTABLE_KINDS) {
    if (mechanicToken(kind) == token) {
      return kind;
    }
  }
  return std::nullopt;
}

HudRoute hudPresetRoute(const HudBuiltinPreset &preset, SaMechanicKind kind) {
  return preset.routeByTier[static_cast<size_t>(hudTierForKind(kind))];
}

HudRoute hudEffectiveRoute(const HudRouteTable &table, SaMechanicKind kind) {
  return table[static_cast<size_t>(kind)].value_or(hudPresetRoute(HUD_BUILTIN_PRESETS[0], kind));
}

// `event=route` entries separated by commas or newlines; unknown entries are
// ignored so a stale config never blocks the rest.
HudRouteTable hudParseRoutes(std::string_view text) {
  HudRouteTable table{};
  size_t begin = 0;
  while (begin <= text.size()) {
    const size_t end = std::min(text.find_first_of(",\n", begin), text.size());
    const std::string_view entry = text.substr(begin, end - begin);
    if (const size_t equals = entry.find('='); equals != std::string_view::npos) {
      const auto kind = hudRoutableKind(entry.substr(0, equals));
      const auto route = hudParseRoute(entry.substr(equals + 1));
      if (kind && route) {
        table[static_cast<size_t>(*kind)] = *route;
      }
    }
    begin = end + 1;
  }
  return table;
}

std::string hudFormatRoutes(const HudRouteTable &table, char separator) {
  std::string text;
  for (const SaMechanicKind kind : HUD_ROUTABLE_KINDS) {
    if (const auto route = table[static_cast<size_t>(kind)]) {
      if (!text.empty()) {
        text.push_back(separator);
      }
      text += std::format("{}={}", mechanicToken(kind), hudRouteName(*route));
    }
  }
  return text;
}

HudRouteTable hudExplicitRoutes(const HudRouteTable &table) {
  HudRouteTable full{};
  for (const SaMechanicKind kind : HUD_ROUTABLE_KINDS) {
    full[static_cast<size_t>(kind)] = hudEffectiveRoute(table, kind);
  }
  return full;
}

const HudBuiltinPreset *hudBuiltinPreset(std::string_view name) {
  const std::string token = normalizeEventFilterToken(name);
  for (const HudBuiltinPreset &preset : HUD_BUILTIN_PRESETS) {
    if (token == preset.name) {
      return &preset;
    }
  }
  return nullptr;
}

std::string hudSanitizePresetName(std::string_view name) {
  std::string sanitized;
  for (const char character : name) {
    if (std::isalnum(static_cast<unsigned char>(character)) != 0 || character == '_' ||
        character == '-') {
      sanitized.push_back(character);
    }
  }
  return sanitized;
}

std::optional<std::string> hudReadFile(const std::filesystem::path &path) {
  std::ifstream file(path, std::ios::binary);
  if (!file) {
    return std::nullopt;
  }
  std::ostringstream contents;
  contents << file.rdbuf();
  std::string text = contents.str();
  std::erase(text, '\r');
  return text;
}
} // namespace

void SubtrActorPlugin::registerHudRouting() {
  cvarManager->registerCvar(
      "subtr_actor_hud_routes",
      "",
      "Where each HUD event is shown, as event=feed|callout|off pairs separated by commas. "
      "Unlisted events use the standard preset.",
      true);
  cvarManager->registerCvar(
      "subtr_actor_hud_preset_name",
      "standard",
      "Name of the HUD preset last applied, or custom once a route was edited.",
      true);
  cvarManager->registerCvar(
      "subtr_actor_hud_callout_y",
      "0.104",
      "Top edge of the HUD callout as a fraction of the screen height.",
      true,
      true,
      0,
      true,
      1);
  hudPresetDirectory = gameWrapper->GetDataFolder() / "subtr-actor" / "presets";

  cvarManager->registerNotifier(
      "subtr_actor_hud_route",
      [this](std::vector<std::string> params) { setHudRouteCommand(std::move(params)); },
      "Routes one HUD event. Usage: subtr_actor_hud_route <event> <feed|callout|off>",
      PERMISSION_ALL);
  cvarManager->registerNotifier(
      "subtr_actor_hud_routes_list",
      [this](std::vector<std::string>) { logHudRoutes(); },
      "Logs where every HUD event is shown.",
      PERMISSION_ALL);
  cvarManager->registerNotifier(
      "subtr_actor_hud_preset",
      [this](std::vector<std::string> params) {
        if (params.size() < 2) {
          cvarManager->log("subtr-actor: usage: subtr_actor_hud_preset <name>");
          return;
        }
        applyHudPreset(params[1]);
      },
      "Applies a built-in or saved HUD routing preset. Usage: subtr_actor_hud_preset <name>",
      PERMISSION_ALL);
  cvarManager->registerNotifier(
      "subtr_actor_hud_preset_save",
      [this](std::vector<std::string> params) {
        if (params.size() < 2) {
          cvarManager->log("subtr-actor: usage: subtr_actor_hud_preset_save <name>");
          return;
        }
        saveHudPreset(params[1]);
      },
      "Saves the current HUD routing as a preset. Usage: subtr_actor_hud_preset_save <name>",
      PERMISSION_ALL);
  cvarManager->registerNotifier(
      "subtr_actor_hud_preset_delete",
      [this](std::vector<std::string> params) {
        if (params.size() < 2) {
          cvarManager->log("subtr-actor: usage: subtr_actor_hud_preset_delete <name>");
          return;
        }
        deleteHudPreset(params[1]);
      },
      "Deletes a saved HUD routing preset. Usage: subtr_actor_hud_preset_delete <name>",
      PERMISSION_ALL);
  cvarManager->registerNotifier(
      "subtr_actor_hud_presets",
      [this](std::vector<std::string>) {
        std::string builtIn;
        for (const HudBuiltinPreset &preset : HUD_BUILTIN_PRESETS) {
          builtIn += std::format("{}{}", builtIn.empty() ? "" : ", ", preset.name);
        }
        std::string custom;
        for (const std::string &name : hudCustomPresetNames()) {
          custom += std::format("{}{}", custom.empty() ? "" : ", ", name);
        }
        cvarManager->log(std::format("subtr-actor: built-in HUD presets: {}", builtIn));
        cvarManager->log(std::format(
            "subtr-actor: saved HUD presets ({}): {}",
            hudPresetDirectory.string(),
            custom.empty() ? "none" : custom));
      },
      "Logs the built-in and saved HUD routing presets.",
      PERMISSION_ALL);
  refreshHudRoutes();
}

void SubtrActorPlugin::refreshHudRoutes() {
  std::string source = cvarString("subtr_actor_hud_routes", "");
  if (source == hudRoutesSource) {
    return;
  }
  const HudRouteTable table = hudParseRoutes(source);
  hudRoutes.fill(HudRoute::Off);
  for (const SaMechanicKind kind : HUD_ROUTABLE_KINDS) {
    hudRoutes[kind] = hudEffectiveRoute(table, kind);
  }
  hudRoutesSource = std::move(source);
}

SubtrActorPlugin::HudRoute SubtrActorPlugin::hudRouteFor(SaMechanicKind kind) const {
  const auto index = static_cast<size_t>(kind);
  return index < hudRoutes.size() ? hudRoutes[index] : HudRoute::Off;
}

void SubtrActorPlugin::setHudRoutes(const std::string &routes, const std::string &presetName) {
  if (auto cvar = cvarManager->getCvar("subtr_actor_hud_routes"); static_cast<bool>(cvar)) {
    cvar.setValue(routes);
  }
  if (auto cvar = cvarManager->getCvar("subtr_actor_hud_preset_name"); static_cast<bool>(cvar)) {
    cvar.setValue(presetName);
  }
}

void SubtrActorPlugin::setHudRouteCommand(std::vector<std::string> params) {
  if (params.size() < 3) {
    cvarManager->log("subtr-actor: usage: subtr_actor_hud_route <event> <feed|callout|off>");
    return;
  }
  const auto kind = hudRoutableKind(params[1]);
  const auto route = hudParseRoute(params[2]);
  if (!kind || !route) {
    cvarManager->log(std::format(
        "subtr-actor: unknown HUD event or route: {} {} (see subtr_actor_hud_routes_list)",
        params[1],
        params[2]));
    return;
  }
  HudRouteTable table = hudParseRoutes(cvarString("subtr_actor_hud_routes", ""));
  table[static_cast<size_t>(*kind)] = *route;
  setHudRoutes(hudFormatRoutes(table, ','), "custom");
}

void SubtrActorPlugin::logHudRoutes() {
  const HudRouteTable table = hudParseRoutes(cvarString("subtr_actor_hud_routes", ""));
  cvarManager->log(std::format(
      "subtr-actor: HUD routes (preset {}):",
      cvarString("subtr_actor_hud_preset_name", "standard")));
  for (const SaMechanicKind kind : HUD_ROUTABLE_KINDS) {
    cvarManager->log(std::format(
        "subtr-actor:   {}={}", mechanicToken(kind), hudRouteName(hudEffectiveRoute(table, kind))));
  }
}

bool SubtrActorPlugin::applyHudPreset(std::string_view name) {
  if (const HudBuiltinPreset *preset = hudBuiltinPreset(name)) {
    HudRouteTable table{};
    for (const SaMechanicKind kind : HUD_ROUTABLE_KINDS) {
      table[static_cast<size_t>(kind)] = hudPresetRoute(*preset, kind);
    }
    setHudRoutes(hudFormatRoutes(table, ','), preset->name);
    return true;
  }
  const std::string fileName = hudSanitizePresetName(name);
  const auto text =
      fileName.empty() ? std::nullopt : hudReadFile(hudPresetDirectory / (fileName + ".cfg"));
  if (!text) {
    cvarManager->log(std::format(
        "subtr-actor: no HUD preset named {} (see subtr_actor_hud_presets)", name));
    return false;
  }
  setHudRoutes(hudFormatRoutes(hudExplicitRoutes(hudParseRoutes(*text)), ','), fileName);
  return true;
}

bool SubtrActorPlugin::saveHudPreset(std::string_view name) {
  const std::string fileName = hudSanitizePresetName(name);
  if (fileName.empty() || hudBuiltinPreset(fileName) ||
      normalizeEventFilterToken(fileName) == "custom") {
    cvarManager->log(std::format(
        "subtr-actor: cannot save a HUD preset as '{}': use letters, digits, _ or -, "
        "and not a built-in name",
        name));
    return false;
  }
  std::error_code error;
  std::filesystem::create_directories(hudPresetDirectory, error);
  const std::filesystem::path path = hudPresetDirectory / (fileName + ".cfg");
  std::ofstream file(path, std::ios::binary | std::ios::trunc);
  const std::string routes = cvarString("subtr_actor_hud_routes", "");
  file << hudFormatRoutes(hudExplicitRoutes(hudParseRoutes(routes)), '\n') << '\n';
  if (!file) {
    cvarManager->log(std::format("subtr-actor: failed to write {}", path.string()));
    return false;
  }
  setHudRoutes(routes, fileName);
  cvarManager->log(std::format("subtr-actor: saved HUD preset to {}", path.string()));
  return true;
}

void SubtrActorPlugin::deleteHudPreset(std::string_view name) {
  const std::string fileName = hudSanitizePresetName(name);
  std::error_code error;
  if (fileName.empty() ||
      !std::filesystem::remove(hudPresetDirectory / (fileName + ".cfg"), error)) {
    cvarManager->log(std::format("subtr-actor: no saved HUD preset named {}", name));
    return;
  }
  cvarManager->log(std::format("subtr-actor: deleted HUD preset {}", fileName));
}

std::vector<std::string> SubtrActorPlugin::hudCustomPresetNames() const {
  std::vector<std::string> names;
  std::error_code error;
  for (std::filesystem::directory_iterator entry(hudPresetDirectory, error), end;
       !error && entry != end;
       entry.increment(error)) {
    if (entry->is_regular_file(error) && entry->path().extension() == ".cfg") {
      names.push_back(entry->path().stem().string());
    }
  }
  std::sort(names.begin(), names.end());
  return names;
}

// Runs on the render thread from the F2 settings page: it reads and writes
// cvars and preset files only.
void SubtrActorPlugin::renderHudRouteSettings() {
  const std::string presetName = cvarString("subtr_actor_hud_preset_name", "standard");
  if (ImGui::BeginCombo("Preset", presetName.c_str())) {
    for (const HudBuiltinPreset &preset : HUD_BUILTIN_PRESETS) {
      if (ImGui::Selectable(preset.name, presetName == preset.name)) {
        applyHudPreset(preset.name);
      }
    }
    const std::vector<std::string> custom = hudCustomPresetNames();
    if (!custom.empty()) {
      ImGui::Separator();
    }
    for (const std::string &name : custom) {
      if (ImGui::Selectable(name.c_str(), presetName == name)) {
        applyHudPreset(name);
      }
    }
    ImGui::EndCombo();
  }
  ImGui::InputText("##hud-preset-name", hudPresetNameInput.data(), hudPresetNameInput.size());
  ImGui::SameLine();
  if (ImGui::Button("Save as preset") && saveHudPreset(hudPresetNameInput.data())) {
    hudPresetNameInput.fill('\0');
  }

  const HudRouteTable table = hudParseRoutes(cvarString("subtr_actor_hud_routes", ""));
  ImGui::Columns(4, "subtr-actor-hud-routes", false);
  for (const SaMechanicKind kind : HUD_ROUTABLE_KINDS) {
    const HudRoute current = hudEffectiveRoute(table, kind);
    ImGui::PushID(static_cast<int>(kind));
    ImGui::TextUnformatted(mechanicLabel(kind).c_str());
    ImGui::NextColumn();
    for (const HudRoute route : {HudRoute::Feed, HudRoute::Callout, HudRoute::Off}) {
      const char *label = route == HudRoute::Feed      ? "Feed"
                          : route == HudRoute::Callout ? "Callout"
                                                       : "Off";
      if (ImGui::RadioButton(label, current == route) && current != route) {
        setHudRouteCommand({"subtr_actor_hud_route", mechanicToken(kind), hudRouteName(route)});
      }
      ImGui::NextColumn();
    }
    ImGui::PopID();
  }
  ImGui::Columns(1);
}
