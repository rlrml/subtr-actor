// Included by SubtrActorPlugin.cpp; shares the plugin translation unit.
//
// Per-event HUD routing (feed, callout, or off), its presets, the stats
// timeline's per-event filter, and their settings UI.
namespace {
using HudRoute = SubtrActorPlugin::HudRoute;

struct HudKindRoute {
  SaMechanicKind kind;
  HudRoute route;
};

// Every routable kind, in settings order, with the route the standard preset
// (and an empty subtr_actor_hud_routes) gives it.
constexpr auto HUD_DEFAULT_ROUTES = std::to_array<HudKindRoute>({
    {SaMechanicKindGoal, HudRoute::Callout},
    {SaMechanicKindFlipReset, HudRoute::Callout},
    {SaMechanicKindCeilingShot, HudRoute::Callout},
    {SaMechanicKindDoubleTap, HudRoute::Callout},
    {SaMechanicKindAirDribble, HudRoute::Callout},
    {SaMechanicKindFlick, HudRoute::Callout},
    {SaMechanicKindPinch, HudRoute::Callout},
    {SaMechanicKindWallAerialShot, HudRoute::Callout},
    {SaMechanicKindBallCarry, HudRoute::Feed},
    {SaMechanicKindWallAerial, HudRoute::Feed},
    {SaMechanicKindSpeedFlip, HudRoute::Feed},
    {SaMechanicKindHalfFlip, HudRoute::Feed},
    {SaMechanicKindWavedash, HudRoute::Feed},
    {SaMechanicKindOneTimer, HudRoute::Feed},
    {SaMechanicKindPass, HudRoute::Feed},
    {SaMechanicKindHalfVolley, HudRoute::Feed},
    {SaMechanicKindBackboard, HudRoute::Feed},
    {SaMechanicKindBump, HudRoute::Feed},
    {SaMechanicKindDemo, HudRoute::Feed},
    {SaMechanicKindSave, HudRoute::Feed},
    {SaMechanicKindAssist, HudRoute::Feed},
    {SaMechanicKindBoostPickup, HudRoute::Off},
    {SaMechanicKindFiftyFifty, HudRoute::Off},
    {SaMechanicKindWhiff, HudRoute::Off},
    {SaMechanicKindCenter, HudRoute::Off},
    {SaMechanicKindShot, HudRoute::Off},
    {SaMechanicKindDeath, HudRoute::Off},
});

constexpr auto HUD_ROUTABLE_KINDS = [] {
  std::array<SaMechanicKind, HUD_DEFAULT_ROUTES.size()> kinds{};
  for (size_t index = 0; index < kinds.size(); index += 1) {
    kinds[index] = HUD_DEFAULT_ROUTES[index].kind;
  }
  return kinds;
}();

struct HudBuiltinPreset {
  const char *name;
  // The route for a kind, looked up by its default route (off, feed, callout).
  std::array<HudRoute, 3> routeForDefault;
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

HudRoute hudDefaultRoute(SaMechanicKind kind) {
  for (const HudKindRoute &entry : HUD_DEFAULT_ROUTES) {
    if (entry.kind == kind) {
      return entry.route;
    }
  }
  return HudRoute::Off;
}

HudRoute hudPresetRoute(const HudBuiltinPreset &preset, SaMechanicKind kind) {
  return preset.routeForDefault[static_cast<size_t>(hudDefaultRoute(kind))];
}

HudRoute hudEffectiveRoute(const HudRouteTable &table, SaMechanicKind kind) {
  return table[static_cast<size_t>(kind)].value_or(hudDefaultRoute(kind));
}

// `event=value` entries separated by commas or newlines; unknown entries are
// ignored so a stale config never blocks the rest.
template <typename Visit>
void hudForEachEventEntry(std::string_view text, Visit &&visit) {
  size_t begin = 0;
  while (begin <= text.size()) {
    const size_t end = std::min(text.find_first_of(",\n", begin), text.size());
    const std::string_view entry = text.substr(begin, end - begin);
    if (const size_t equals = entry.find('='); equals != std::string_view::npos) {
      if (const auto kind = hudRoutableKind(entry.substr(0, equals))) {
        visit(*kind, entry.substr(equals + 1));
      }
    }
    begin = end + 1;
  }
}

HudRouteTable hudParseRoutes(std::string_view text) {
  HudRouteTable table{};
  hudForEachEventEntry(text, [&table](SaMechanicKind kind, std::string_view value) {
    if (const auto route = hudParseRoute(value)) {
      table[static_cast<size_t>(kind)] = *route;
    }
  });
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

using HudTimelineTable = std::array<std::optional<bool>, 64>;

HudTimelineTable hudParseTimelineEvents(std::string_view text) {
  HudTimelineTable table{};
  hudForEachEventEntry(text, [&table](SaMechanicKind kind, std::string_view value) {
    const std::string token = normalizeEventFilterToken(value);
    if (token == "on" || token == "off") {
      table[static_cast<size_t>(kind)] = token == "on";
    }
  });
  return table;
}

std::string hudFormatTimelineEvents(const HudTimelineTable &table) {
  std::string text;
  for (const SaMechanicKind kind : HUD_ROUTABLE_KINDS) {
    if (const auto shown = table[static_cast<size_t>(kind)]) {
      if (!text.empty()) {
        text.push_back(',');
      }
      text += std::format("{}={}", mechanicToken(kind), *shown ? "on" : "off");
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

// A saved preset's name is its file name, so it must already be one.
bool hudValidPresetName(std::string_view name) {
  if (name.empty() || name.size() > 48) {
    return false;
  }
  return std::all_of(name.begin(), name.end(), [](char character) {
    return std::isalnum(static_cast<unsigned char>(character)) != 0 || character == '_' ||
           character == '-';
  });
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
      "Callout events also appear in the feed. Unlisted events use the standard preset.",
      true);
  cvarManager->registerCvar(
      "subtr_actor_hud_preset_name",
      "standard",
      "Name of the HUD preset last applied, or custom once a route was edited.",
      true);
  cvarManager->registerCvar(
      "subtr_actor_hud_callout_y",
      "0.090",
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
            pathUtf8(hudPresetDirectory),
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

void SubtrActorPlugin::refreshHudTimelineEvents() {
  std::string source = cvarString("subtr_actor_stats_timeline_events", "");
  if (source == hudTimelineEventsSource) {
    return;
  }
  hudTimelineOverrides = hudParseTimelineEvents(source);
  hudTimelineEventsSource = std::move(source);
}

bool SubtrActorPlugin::hudTimelineShows(SaMechanicKind kind) const {
  const auto index = static_cast<size_t>(kind);
  return index < hudTimelineOverrides.size() && hudTimelineOverrides[index]
             ? *hudTimelineOverrides[index]
             : hudRouteFor(kind) != HudRoute::Off;
}

void SubtrActorPlugin::setHudTimelineEvent(SaMechanicKind kind, std::optional<bool> shown) {
  auto cvar = cvarManager->getCvar("subtr_actor_stats_timeline_events");
  if (!static_cast<bool>(cvar)) {
    return;
  }
  HudTimelineTable table = hudParseTimelineEvents(cvar.getStringValue());
  table[static_cast<size_t>(kind)] = shown;
  cvar.setValue(hudFormatTimelineEvents(table));
}

void SubtrActorPlugin::setHudTimelineEventCommand(std::vector<std::string> params) {
  constexpr std::string_view usage =
      "subtr-actor: usage: subtr_actor_stats_timeline_event <event> <on|off|default>";
  if (params.size() < 3) {
    cvarManager->log(std::string(usage));
    return;
  }
  const auto kind = hudRoutableKind(params[1]);
  const std::string value = normalizeEventFilterToken(params[2]);
  if (!kind || (value != "on" && value != "off" && value != "default")) {
    cvarManager->log(std::string(usage));
    return;
  }
  setHudTimelineEvent(
      *kind, value == "default" ? std::nullopt : std::optional<bool>(value == "on"));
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
  if (!hudValidPresetName(name)) {
    cvarManager->log(std::format(
        "subtr-actor: '{}' is not a HUD preset name: use letters, digits, _ or -", name));
    return false;
  }
  const std::string fileName{name};
  const auto text = hudReadFile(hudPresetDirectory / (fileName + ".cfg"));
  if (!text) {
    cvarManager->log(std::format(
        "subtr-actor: no HUD preset named {} (see subtr_actor_hud_presets)", name));
    return false;
  }
  setHudRoutes(hudFormatRoutes(hudExplicitRoutes(hudParseRoutes(*text)), ','), fileName);
  return true;
}

bool SubtrActorPlugin::saveHudPreset(std::string_view name) {
  const std::string fileName{name};
  if (!hudValidPresetName(fileName) || hudBuiltinPreset(fileName) ||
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
  std::filesystem::path temporaryPath = path;
  temporaryPath += ".tmp";
  const std::string routes = cvarString("subtr_actor_hud_routes", "");
  {
    std::ofstream file(temporaryPath, std::ios::binary | std::ios::trunc);
    file << hudFormatRoutes(hudExplicitRoutes(hudParseRoutes(routes)), '\n') << '\n';
    file.close();
    if (!file) {
      cvarManager->log(std::format("subtr-actor: failed to write {}", pathUtf8(temporaryPath)));
      std::filesystem::remove(temporaryPath, error);
      return false;
    }
  }
  std::filesystem::rename(temporaryPath, path, error);
  if (error) {
    cvarManager->log(
        std::format("subtr-actor: failed to write {}: {}", pathUtf8(path), error.message()));
    std::filesystem::remove(temporaryPath, error);
    return false;
  }
  setHudRoutes(routes, fileName);
  cvarManager->log(std::format("subtr-actor: saved HUD preset to {}", pathUtf8(path)));
  return true;
}

void SubtrActorPlugin::deleteHudPreset(std::string_view name) {
  const std::string fileName{name};
  std::error_code error;
  if (!hudValidPresetName(fileName) ||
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
      names.push_back(pathUtf8(entry->path().stem()));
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
  const HudTimelineTable timeline =
      hudParseTimelineEvents(cvarString("subtr_actor_stats_timeline_events", ""));
  ImGui::Columns(5, "subtr-actor-hud-routes", false);
  for (const SaMechanicKind kind : HUD_ROUTABLE_KINDS) {
    const HudRoute current = hudEffectiveRoute(table, kind);
    ImGui::PushID(static_cast<int>(kind));
    ImGui::TextUnformatted(mechanicLabel(kind).c_str());
    ImGui::NextColumn();
    for (const HudRoute route : {HudRoute::Feed, HudRoute::Callout, HudRoute::Off}) {
      const char *label = route == HudRoute::Feed      ? "Feed"
                          : route == HudRoute::Callout ? "Callout + feed"
                                                       : "Off";
      if (ImGui::RadioButton(label, current == route) && current != route) {
        setHudRouteCommand({"subtr_actor_hud_route", mechanicToken(kind), hudRouteName(route)});
      }
      ImGui::NextColumn();
    }
    bool shown = timeline[static_cast<size_t>(kind)].value_or(current != HudRoute::Off);
    if (ImGui::Checkbox("Timeline", &shown)) {
      setHudTimelineEvent(kind, shown);
    }
    ImGui::NextColumn();
    ImGui::PopID();
  }
  ImGui::Columns(1);
}
