#pragma once

#include <array>
#include <atomic>
#include <chrono>
#include <compare>
#include <deque>
#include <filesystem>
#include <fstream>
#include <future>
#include <initializer_list>
#include <limits>
#include <memory>
#include <mutex>
#include <optional>
#include <map>
#include <set>
#include <string>
#include <string_view>
#include <unordered_map>
#include <utility>
#include <vector>
#include <windows.h>

#pragma comment(lib, "pluginsdk.lib")

#include "bakkesmod/plugin/bakkesmodplugin.h"
#include "bakkesmod/plugin/PluginSettingsWindow.h"
#include "bakkesmod/plugin/pluginwindow.h"
#include "bakkesmod/wrappers/Engine/UnrealStringWrapper.h"
#include "bakkesmod/wrappers/arraywrapper.h"
#include "bakkesmod/wrappers/Engine/ActorWrapper.h"
#include "bakkesmod/wrappers/GameObject/BallWrapper.h"
#include "bakkesmod/wrappers/GameObject/CarWrapper.h"
#include "bakkesmod/wrappers/GameObject/CarComponent/BoostWrapper.h"
#include "bakkesmod/wrappers/GameObject/GoalWrapper.h"
#include "bakkesmod/wrappers/GameObject/VehiclePickupWrapper.h"
#include "bakkesmod/wrappers/GameObject/PriWrapper.h"
#include "bakkesmod/wrappers/GameObject/TeamWrapper.h"
#include "bakkesmod/wrappers/GameEvent/ServerWrapper.h"
#include "bakkesmod/wrappers/GameEvent/ReplayWrapper.h"
#include "bakkesmod/wrappers/ReplayServerWrapper.h"
#include "bakkesmod/wrappers/canvaswrapper.h"
#include "bakkesmod/wrappers/items/ItemsWrapper.h"
#include "subtr_actor_bakkesmod.h"
#include "hud_air_dribble.h"
#include "hud_flick.h"

class SubtrActorPlugin : public BakkesMod::Plugin::BakkesModPlugin,
                         public BakkesMod::Plugin::PluginWindow,
                         public BakkesMod::Plugin::PluginSettingsWindow {
public:
  void onLoad() override;
  void onUnload() override;
  void Render() override;
  std::string GetMenuName() override;
  std::string GetMenuTitle() override;
  void SetImGuiContext(uintptr_t ctx) override;
  bool ShouldBlockInput() override;
  bool IsActiveOverlay() override;
  void OnOpen() override;
  void OnClose() override;
  void RenderSettings() override;
  std::string GetPluginName() override;

  enum class HudStatsStyle : uint8_t {
    Table,
    Bars,
  };

  enum class HudStatsPageData {
    Events,
    Boost,
    Touches,
    Possession,
    Positioning,
    Flicks,
    Pinches,
  };

  // Where an event kind is shown.
  enum class HudRoute : uint8_t {
    Off,
    Feed,
    Callout,
  };

  struct HudStatsColumn {
    std::string name;
    bool isTeam0 = true;
    std::optional<int> pingMs;
  };

  struct HudStatsRow {
    std::string label;
    std::vector<std::string> values;
    // Per column: value / row maximum in [0, 1] for bars style.
    std::vector<float> fractions;
    // Per column: whether this is the row's leading (non-zero) value.
    std::vector<bool> best;
  };

  struct HudStatsTeamRow {
    std::string label;
    // Blue, neutral, orange.
    std::array<std::string, 3> values;
  };

  // Callout-routed kinds are diamonds, other shown kinds ticks.
  enum class HudTimelineMarkKind : uint8_t {
    Tick,
    Diamond,
    Goal,
  };

  struct HudTimelineMark {
    HudTimelineMarkKind kind = HudTimelineMarkKind::Tick;
    // Normalized [0, 1] along the lane track.
    float start = 0.0f;
    float end = 0.0f;
    bool hasSpan = false;
    // Of the kind under the key cursor.
    bool emphasis = false;
  };

  struct HudTimelineLane {
    std::string name;
    bool isTeam0 = true;
    // The most recent marks; markTotal counts every shown event.
    std::vector<HudTimelineMark> marks;
    size_t markTotal = 0;
    std::optional<int> pingMs;
  };

  struct HudTimelineKeyEntry {
    std::string label;
    SaMechanicKind mechanic;
    HudTimelineMarkKind kind = HudTimelineMarkKind::Tick;
    size_t count = 0;
    bool shown = true;
    bool cursor = false;
  };

  struct HudStatsTimeline {
    bool hasEvents = false;
    bool isReplay = false;
    float playhead = 0.0f;
    float durationSeconds = 0.0f;
    float nowSeconds = 0.0f;
    std::vector<HudTimelineLane> lanes;
    // Every routable kind with an event so far, in settings order.
    std::vector<HudTimelineKeyEntry> key;
  };

  // The browsable advanced-stats table, shown on demand.
  struct HudStatsPanel {
    // Replaces the game's post-game scoreboard.
    bool postGame = false;
    bool replacingScoreboard = false;
    std::optional<std::pair<int, int>> finalScore;
    bool open = false;
    bool clickable = false;
    HudStatsStyle style = HudStatsStyle::Table;
    bool isTimeline = false;
    std::vector<std::string> pages;
    size_t page = 0;
    std::string scope;
    std::string emptyText;
    std::vector<HudStatsColumn> columns;
    std::vector<HudStatsRow> rows;
    std::vector<HudStatsTeamRow> teamRows;
    HudStatsTimeline timeline;
  };

  struct HudStatsAction {
    enum class Kind { Page, TimelineEvent, Close };
    Kind kind;
    size_t value = 0;
    bool operator==(const HudStatsAction &) const = default;
  };

  struct HudStatsControl {
    HudStatsAction action;
    float left;
    float top;
    float right;
    float bottom;
  };

  // The single large announcement left of the scoreboard.
  struct HudCallout {
    bool visible = false;
    std::string label;
    std::string player;
    std::string detail;
    bool isTeam0 = true;
    bool live = false;
    // Fill of the rule under the label, 0..1.
    float rule = 0.0f;
    float presence = 0.0f;
    float enter = 0.0f;
  };

  // An event at its match time (replay time in replays), and when the feed
  // shows it: also replay time in replays, arrival on the plugin clock live.
  struct HudEvent : SaReplayAnnotation {
    float shownStart = 0.0f;
    float shownEnd = 0.0f;
    float arrivedAt = 0.0f;
    uint64_t arrivalOrder = 0;
    std::optional<hud_air_dribble::Metrics> airDribble = std::nullopt;
    std::optional<hud_flick::Metrics> flick = std::nullopt;
  };

  struct HudClock {
    float shown = 0.0f;
    float match = 0.0f;
  };

private:
  using JsonLen = size_t (*)(const SaEngine *);
  using WriteJson = size_t (*)(const SaEngine *, uint8_t *, size_t);
  using NamedJsonLen = size_t (*)(const SaEngine *, const char *);
  using WriteNamedJson = size_t (*)(const SaEngine *, const char *, uint8_t *, size_t);
  using AbiVersion = uint32_t (*)();
  using SetFrameHistoryLimit = void (*)(SaEngine *, size_t);
  using EngineCreate = SaEngine *(*)();
  using EngineDestroy = void (*)(SaEngine *);
  using EngineReset = void (*)(SaEngine *);
  using EngineLastError = size_t (*)(const SaEngine *, char *, size_t);
  using EngineFinish = int32_t (*)(SaEngine *);
  using ProcessFrame = int32_t (*)(SaEngine *, const SaLiveFrame *);
  using RigidBodyFromUnreal =
      SaRigidBody (*)(SaVec3, int32_t, int32_t, int32_t, SaVec3, SaVec3);
  using EventsJsonLen = JsonLen;
  using WriteEventsJson = WriteJson;
  using FrameJsonLen = JsonLen;
  using WriteFrameJson = WriteJson;
  using TimelineJsonLen = JsonLen;
  using WriteTimelineJson = WriteJson;
  using StatsJsonLen = JsonLen;
  using WriteStatsJson = WriteJson;
  using StatsModuleJsonLen = NamedJsonLen;
  using WriteStatsModuleJson = WriteNamedJson;
  using StatsModuleFrameJsonLen = NamedJsonLen;
  using WriteStatsModuleFrameJson = WriteNamedJson;
  using StatsModuleConfigJsonLen = NamedJsonLen;
  using WriteStatsModuleConfigJson = WriteNamedJson;
  using GraphOutputJsonLen = NamedJsonLen;
  using WriteGraphOutputJson = WriteNamedJson;
  using AnalysisNodeJsonLen = NamedJsonLen;
  using WriteAnalysisNodeJson = WriteNamedJson;
  using AnalysisNodeNamesJsonLen = JsonLen;
  using WriteAnalysisNodeNamesJson = WriteJson;
  using GraphInfoJsonLen = JsonLen;
  using WriteGraphInfoJson = WriteJson;
  using DecodedStatsPlayerConfigJsonLen = size_t (*)(const char *);
  using WriteDecodedStatsPlayerConfigJson = size_t (*)(const char *, uint8_t *, size_t);
  using EncodedStatsPlayerConfigLen = size_t (*)(const char *);
  using WriteEncodedStatsPlayerConfig = size_t (*)(const char *, uint8_t *, size_t);
  using ReplayAnnotationFrameJsonLen = size_t (*)(const SaReplayAnnotations *, float);
  using WriteReplayAnnotationFrameJson =
      size_t (*)(const SaReplayAnnotations *, float, uint8_t *, size_t);
  using DrainEvents = size_t (*)(SaEngine *, SaMechanicEvent *, size_t);
  using DrainAnnotations = size_t (*)(SaEngine *, SaReplayAnnotation *, size_t);
  using DrainTeamEvents = size_t (*)(SaEngine *, SaTeamEvent *, size_t);
  using DrainGoalContextEvents = size_t (*)(SaEngine *, SaGoalContextEvent *, size_t);
  using ReplayAnnotationsCreate = SaReplayAnnotations *(*)(const char *);
  using ReplayAnnotationsDestroy = void (*)(SaReplayAnnotations *);
  using ReplayAnnotationCount = size_t (*)(const SaReplayAnnotations *);
  using WriteReplayAnnotations =
      size_t (*)(const SaReplayAnnotations *, SaReplayAnnotation *, size_t);
  using ReplayAnnotationPlayerCount = size_t (*)(const SaReplayAnnotations *);
  using WriteReplayAnnotationPlayers =
      size_t (*)(const SaReplayAnnotations *, SaReplayPlayerInfo *, size_t);
  using WriteReplayAnnotationFramePlayers =
      size_t (*)(const SaReplayAnnotations *, float, SaPlayerFrame *, size_t);
  using ReplayAnnotationScoreAtTime =
      int32_t (*)(const SaReplayAnnotations *, float, SaReplayScore *);
  using PollReplayAnnotations =
      size_t (*)(SaReplayAnnotations *, float, SaMechanicEvent *, size_t);

  struct HudToast {
    std::string label;
    std::string detail;
    std::string player;
    bool isTeam0 = true;
    // Spans (ball carry, air dribble) carry their duration in `detail`;
    // `live` is set while the span is still in progress.
    bool span = false;
    bool live = false;
    // Layout weight and opacity, 0 while entering/leaving and 1 at rest.
    float presence = 1.0f;
    float enter = 1.0f;
  };

  struct HudWorldTag {
    // Anchor above the car as a fraction of the screen.
    float x = 0.0f;
    float y = 0.0f;
    // Position among simultaneous tags on the same car.
    int stack = 0;
    // The viewer's own car: close to the camera and without a nameplate.
    bool ownCar = false;
    std::string label;
    std::string detail;
    bool isTeam0 = true;
    bool span = false;
    bool live = false;
    float alpha = 1.0f;
  };

  // Everything the render thread needs to draw one HUD frame. Built on the
  // game thread and handed over under hudMutex, so drawing never touches
  // game objects or plugin state.
  struct HudFrame {
    bool visible = false;
    float scale = 1.0f;
    float anchorX = 0.985f;
    float anchorY = 0.24f;
    std::vector<HudToast> toasts;
    std::vector<HudWorldTag> tags;
    HudCallout callout;
    float calloutY = 0.090f;
    std::string calloutFont;
    std::string calloutSubFont;
    std::string status;
    float statusAlpha = 0.0f;
    bool statusBusy = false;
    std::string labelFont;
    std::string nameFont;
    std::string smallFont;
    std::string valueFont;
    std::string monoFont;
    HudStatsPanel stats;
  };

  struct InputScriptStep {
    int tick = 0;
    // x y z, pitch yaw roll (degrees), velocity
    std::optional<std::array<float, 9>> car;
    // The first bot's state, in the same layout as car.
    std::optional<std::array<float, 9>> bot;
    // x y z, velocity
    std::optional<std::array<float, 6>> ball;
    std::optional<std::array<float, 3>> follow;
    bool release = false;
    bool end = false;
    std::vector<std::pair<std::string, float>> inputs;
  };

  struct InputScript {
    std::vector<InputScriptStep> steps;
    size_t nextStep = 0;
    int tick = 0;
    ControllerInput input{};
    bool jumpWasDown = false;
    std::optional<std::array<float, 3>> follow;
    std::optional<std::array<float, 9>> bot;
    bool holdBot = false;
    uintptr_t gameEventAddress = 0;
  };

  struct ReplayAnnotationJob {
    std::string path;
    std::future<SaReplayAnnotations *> result;
  };

  struct ReplayStatsJob {
    std::string path;
    std::future<SaReplayStats *> result;
  };

  struct UiEventRecord {
    std::string category;
    std::string type;
    std::string actor;
    std::string label;
    std::string details;
    LinearColor color;
    uint64_t frame_number = 0;
    float time = 0.0f;
    uint8_t has_player = 0;
    uint32_t player_index = 0;
  };

  enum class UiStatsWindowKind {
    Player,
    Team,
    AllPlayers,
    AllTeams,
    KickoffOverview,
    GoalsOverview,
    AdHoc,
    StatsModule,
  };

  struct UiStatsWindow {
    struct Entry {
      std::string stat_id;
      std::string target_id;
    };

    uint32_t id = 0;
    std::string config_id;
    UiStatsWindowKind kind = UiStatsWindowKind::Player;
    bool open = true;
    bool pending_focus = false;
    bool picker_open = false;
    uint32_t selected_player_index = 0;
    std::string selected_player_id;
    uint8_t selected_team_is_team_0 = 1;
    std::string module_name;
    int module_view = 0;
    std::string picker_query;
    std::vector<Entry> entries;
    bool has_placement = false;
    bool pending_apply_placement = false;
    float x = 0.0f;
    float y = 0.0f;
    float width = 0.0f;
    float height = 0.0f;
    float viewport_width = 0.0f;
    float viewport_height = 0.0f;
    int z_index = 0;
  };

  struct UiWindowPlacement {
    bool has_placement = false;
    bool pending_apply_placement = false;
    bool pending_focus = false;
    float x = 0.0f;
    float y = 0.0f;
    float width = 0.0f;
    float height = 0.0f;
    float viewport_width = 0.0f;
    float viewport_height = 0.0f;
    int z_index = 0;
  };

  static constexpr size_t SINGLETON_WINDOW_COUNT = 13;
  static constexpr uint8_t UI_STAT_SCOPE_PLAYER = static_cast<uint8_t>(1u << 0);
  static constexpr uint8_t UI_STAT_SCOPE_TEAM = static_cast<uint8_t>(1u << 1);
  static constexpr uint8_t UI_STAT_SCOPE_EVENT = static_cast<uint8_t>(1u << 2);

  struct SingletonWindowControl {
    const char *label;
    const char *config_id;
    const char *legacy_open_key;
    const char *legacy_placement_key;
    bool web_config;
    int launcher_order;
    bool *open;
    UiWindowPlacement *placement;
    float x;
    float y;
    float width;
    float height;
  };

  struct StatsWindowKindControl {
    UiStatsWindowKind kind;
    const char *config_id;
    const char *label;
    const char *create_label;
    uint8_t stat_scopes;
    bool scope_selector;
    bool stat_picker;
    bool web_config;
    bool default_window;
  };

  struct PlayerStatSnapshot {
    int shots = 0;
    int saves = 0;
    int assists = 0;
    int demolishes = 0;
    int goals = 0;
  };

  // Guards engine, replayAnnotations, sampledPlayers, recentUiEvents,
  // playerNamesByIndex, cachedStatsJson, and related UI/live state shared
  // between the game thread (tick/hooks/notifiers) and render thread
  // (Render/RenderSettings/render).
  mutable std::recursive_mutex stateMutex;
  HMODULE rustLibrary = nullptr;
  SaEngine *engine = nullptr;
  AbiVersion abiVersion = nullptr;
  SetFrameHistoryLimit setFrameHistoryLimit = nullptr;
  EngineCreate engineCreate = nullptr;
  EngineDestroy engineDestroy = nullptr;
  EngineReset engineReset = nullptr;
  EngineLastError engineLastError = nullptr;
  EngineFinish engineFinish = nullptr;
  ProcessFrame processFrame = nullptr;
  using ProcessClientFrame = decltype(&subtr_actor_bakkesmod_process_client_torque_contact_frame);
  ProcessClientFrame processClientTorqueContactFrame = nullptr;
  using ProcessTorqueFrame = decltype(&subtr_actor_bakkesmod_process_torque_contact_frame);
  ProcessTorqueFrame processTorqueContactFrame = nullptr;
  RigidBodyFromUnreal rigidBodyFromUnreal = nullptr;
  EventsJsonLen eventsJsonLen = nullptr;
  WriteEventsJson writeEventsJson = nullptr;
  FrameJsonLen frameJsonLen = nullptr;
  WriteFrameJson writeFrameJson = nullptr;
  TimelineJsonLen timelineJsonLen = nullptr;
  WriteTimelineJson writeTimelineJson = nullptr;
  StatsJsonLen statsJsonLen = nullptr;
  WriteStatsJson writeStatsJson = nullptr;
  StatsModuleJsonLen statsModuleJsonLen = nullptr;
  WriteStatsModuleJson writeStatsModuleJson = nullptr;
  StatsModuleFrameJsonLen statsModuleFrameJsonLen = nullptr;
  WriteStatsModuleFrameJson writeStatsModuleFrameJson = nullptr;
  StatsModuleConfigJsonLen statsModuleConfigJsonLen = nullptr;
  WriteStatsModuleConfigJson writeStatsModuleConfigJson = nullptr;
  GraphOutputJsonLen graphOutputJsonLen = nullptr;
  WriteGraphOutputJson writeGraphOutputJson = nullptr;
  AnalysisNodeJsonLen analysisNodeJsonLen = nullptr;
  WriteAnalysisNodeJson writeAnalysisNodeJson = nullptr;
  AnalysisNodeNamesJsonLen analysisNodeNamesJsonLen = nullptr;
  WriteAnalysisNodeNamesJson writeAnalysisNodeNamesJson = nullptr;
  GraphInfoJsonLen graphInfoJsonLen = nullptr;
  WriteGraphInfoJson writeGraphInfoJson = nullptr;
  DecodedStatsPlayerConfigJsonLen decodedStatsPlayerConfigJsonLen = nullptr;
  WriteDecodedStatsPlayerConfigJson writeDecodedStatsPlayerConfigJson = nullptr;
  EncodedStatsPlayerConfigLen encodedStatsPlayerConfigLen = nullptr;
  WriteEncodedStatsPlayerConfig writeEncodedStatsPlayerConfig = nullptr;
  DrainEvents drainEvents = nullptr;
  DrainAnnotations drainAnnotations = nullptr;
  DrainTeamEvents drainTeamEvents = nullptr;
  DrainGoalContextEvents drainGoalContextEvents = nullptr;
  using ReadActiveAirDribble = decltype(&subtr_actor_bakkesmod_read_active_air_dribble);
  decltype(&subtr_actor_bakkesmod_read_boost_stats) readBoostStats = nullptr;
  decltype(&subtr_actor_bakkesmod_read_player_activity_stats) readPlayerActivityStats = nullptr;
  decltype(&subtr_actor_bakkesmod_read_team_activity_stats) readTeamActivityStats = nullptr;
  decltype(&subtr_actor_bakkesmod_replay_stats_create) replayStatsCreate = nullptr;
  decltype(&subtr_actor_bakkesmod_replay_stats_destroy) replayStatsDestroy = nullptr;
  decltype(&subtr_actor_bakkesmod_read_replay_player_activity_stats)
      readReplayPlayerActivityStats = nullptr;
  using ReadReplayTeamActivityStats =
      decltype(&subtr_actor_bakkesmod_read_replay_team_activity_stats);
  ReadReplayTeamActivityStats readReplayTeamActivityStats = nullptr;
  decltype(&subtr_actor_bakkesmod_read_replay_boost_stats) readReplayBoostStats = nullptr;
  decltype(&subtr_actor_bakkesmod_read_flick_detail) readFlickDetail = nullptr;
  decltype(&subtr_actor_bakkesmod_read_replay_flick_detail) readReplayFlickDetail = nullptr;
  decltype(&subtr_actor_bakkesmod_read_flick_stats) readFlickStats = nullptr;
  decltype(&subtr_actor_bakkesmod_read_replay_flick_stats) readReplayFlickStats = nullptr;
  decltype(&subtr_actor_bakkesmod_read_pinch_stats) readPinchStats = nullptr;
  decltype(&subtr_actor_bakkesmod_read_replay_pinch_stats) readReplayPinchStats = nullptr;
  ReadActiveAirDribble readActiveAirDribble = nullptr;
  using ReadCompletedAirDribble = decltype(&subtr_actor_bakkesmod_read_completed_air_dribble);
  ReadCompletedAirDribble readCompletedAirDribble = nullptr;
  ReplayAnnotationsCreate replayAnnotationsCreate = nullptr;
  ReplayAnnotationsDestroy replayAnnotationsDestroy = nullptr;
  ReplayAnnotationCount replayAnnotationCount = nullptr;
  WriteReplayAnnotations writeReplayAnnotations = nullptr;
  ReplayAnnotationPlayerCount replayAnnotationPlayerCount = nullptr;
  WriteReplayAnnotationPlayers writeReplayAnnotationPlayers = nullptr;
  WriteReplayAnnotationFramePlayers writeReplayAnnotationFramePlayers = nullptr;
  ReplayAnnotationFrameJsonLen replayAnnotationFrameJsonLen = nullptr;
  WriteReplayAnnotationFrameJson writeReplayAnnotationFrameJson = nullptr;
  ReplayAnnotationScoreAtTime replayAnnotationScoreAtTime = nullptr;
  PollReplayAnnotations pollReplayAnnotations = nullptr;

  uint64_t frameNumber = 0;
  uint64_t inputTickNumber = 0;
  float lastTime = 0.0f;
  std::optional<float> lastProcessedGameTime;
  uint64_t profileSampleCount = 0;
  double profileSamplingMs = 0.0;
  double profileProcessingMs = 0.0;
  double profileDrainMs = 0.0;
  uint64_t hudProfileFrames = 0;
  double hudProfileBuildMs = 0.0;
  double hudProfileBuildMaxMs = 0.0;
  // Written by the render thread.
  std::atomic<uint64_t> hudProfileDrawFrames = 0;
  std::atomic<uint64_t> hudProfileDrawNanos = 0;
  std::chrono::steady_clock::time_point nextFrameTickAt = std::chrono::steady_clock::time_point{};
  bool loaded = false;
  bool wasInGame = false;
  bool goalReplayActive = false;
#ifdef SUBTR_ACTOR_TESTBED
  std::function<void(const char *, ActorWrapper, void *, bool)> padProbe;
#endif
#ifdef SUBTR_ACTOR_TESTBED
  std::array<uint64_t, 8> observedHooks{};
#endif
  std::vector<SaPlayerFrame> sampledPlayers;
  std::vector<SaPlayerDodgeTorque> sampledDodgeTorques;
  std::vector<std::string> sampledPlayerNames;
  std::vector<SaTouchEvent> pendingTouches;
  std::vector<SaDodgeRefreshedEvent> pendingDodgeRefreshes;
  std::vector<SaBoostPadEvent> pendingBoostPadEvents;
  std::vector<SaGoalEvent> pendingGoals;
  std::vector<SaPlayerStatEvent> pendingPlayerStatEvents;
  std::vector<SaDemolishEvent> pendingDemolishes;
  std::unordered_map<uint32_t, float> lastBoostAmounts;
  std::unordered_map<uintptr_t, uint32_t> carPlayerIndices;
  std::unordered_map<uintptr_t, uint32_t> priPlayerIndices;
  std::unordered_map<std::string, uint32_t> uniqueIdPlayerIndices;
  std::unordered_map<uint32_t, std::string> playerUniqueIdsByIndex;
  // PRI -> (account, index); the account detects a reused PRI address.
  std::unordered_map<uintptr_t, std::pair<std::string, uint32_t>> stablePriPlayerIndices;
  std::unordered_map<uintptr_t, uint32_t> stableCarPlayerIndices;
  struct ClientRosterEntry {
    int matchPlayerId;
    std::string account;
    bool bot;
    uint32_t index;
  };
  std::unordered_map<uintptr_t, ClientRosterEntry> clientRoster;
  std::unordered_map<uint32_t, std::string> playerNamesByIndex;
  std::unordered_map<uint32_t, uint8_t> playerTeamsByIndex;
  std::unordered_map<uintptr_t, PlayerStatSnapshot> lastPlayerStats;
  struct AirborneDodge {
    uintptr_t car;
    uint64_t frame;
  };
  std::unordered_map<uint32_t, AirborneDodge> airborneDodges;
  std::unordered_map<uintptr_t, float> replicatedRefreshCars;
  // The last sample in which each car had no wheel in contact with anything.
  std::unordered_map<uint32_t, AirborneDodge> wheelsFreeSamples;
  std::unordered_map<uint32_t, int32_t> dodgeRefreshCounters;
  std::unordered_map<uintptr_t, uint32_t> boostPadIds;
  std::unordered_map<uintptr_t, uint8_t> boostPadSequences;
  // (pad, car or 0) for each VehiclePickup_TA.Pickup call in progress, innermost last.
  std::vector<std::pair<uintptr_t, uintptr_t>> activePadPickups;
  std::optional<std::pair<int, int>> lastTeamScores;
  std::optional<SaGoalEvent> lastGoalEvent;
  std::unordered_map<uint32_t, bool> sampledPadStates;
  uint32_t nextPlayerIndex = 0;
  uint32_t nextBoostPadId = 1;
  std::mutex hudMutex;
  HudFrame hudFrame;
  std::vector<HudStatsControl> hudStatsControls;
  size_t hudStatsControlsPage = 0;
  std::chrono::steady_clock::time_point hudStatsControlsRenderedAt{};
  std::chrono::steady_clock::time_point hudFramePublishedAt{};
  // Ordered by shownStart. Replay playback loads the whole replay's
  // annotations; live play appends events as they are detected.
  std::vector<HudEvent> hudEvents;
  bool hudEventsAreReplay = false;
  // Separate per-game live state for in-progress air dribble previews so they
  // cannot increment stats/timeline or leak into replay playback.
  hud_air_dribble::PreviewState liveAirDribblePreview;
  uint64_t nextHudEventArrivalOrder = 1;
  std::optional<ReplayAnnotationJob> replayAnnotationJob;
  std::vector<ReplayAnnotationJob> abandonedReplayAnnotationJobs;
  // Replay-time stats pages; built after the annotations so events show first.
  SaReplayStats *replayStats = nullptr;
  bool replayStatsLoadFailed = false;
  std::optional<ReplayStatsJob> replayStatsJob;
  std::vector<ReplayStatsJob> abandonedReplayStatsJobs;
  std::string hudStatusText;
  bool hudStatusBusy = false;
  float hudStatusHoldSeconds = 0.0f;
  std::chrono::steady_clock::time_point hudStatusSince = std::chrono::steady_clock::time_point{};
  std::chrono::steady_clock::time_point hudClockOrigin = std::chrono::steady_clock::now();
  std::chrono::steady_clock::time_point nextHudMenuOpenAttempt =
      std::chrono::steady_clock::time_point{};
  std::optional<InputScript> inputScript;
  uintptr_t joinPreviousServer = 0;
  std::string joinPreviousGuid;
  std::string joinRequest;
  bool rejectNextLiveFrame = false;
  bool inputScriptFinished = false;
  bool statsPanelOpen = false;
  bool statsPanelFullMatch = false;
  std::ofstream liveCapture;
  bool liveMatchEnded = false;
  bool liveMatchFinished = false;
  // Set when the engine reports itself unusable; cleared by resetLiveState.
  bool liveEngineUnusable = false;
  bool liveFrameFailureLogged = false;
  bool livePublishFailureLogged = false;
  uintptr_t liveGameEventAddress = 0;
  struct StatsPanelView {
    bool open = false;
    bool fullMatch = false;
    size_t page = 0;
  };
  std::optional<StatsPanelView> statsPanelBeforeAutoShow;
  size_t statsPanelPage = 0;
  uintptr_t statsScoreboardGame = 0;
  // Keys whose press the panel took, so their release and repeats are taken too.
  std::map<std::string, std::chrono::steady_clock::time_point, std::less<>> statsPanelHeldKeys;
  std::optional<HudStatsAction> hudStatsMousePress;
  HWND statsKeyWindow = nullptr;
  // Set by onUnload so a HUD build still running cannot re-attach the hook.
  bool statsKeyWindowClosed = false;
  // Game-thread timeline key state: the kinds listed last frame and the
  // selected one, kept by kind so it survives entries appearing.
  std::vector<SaMechanicKind> statsTimelineKeyKinds;
  std::optional<SaMechanicKind> statsTimelineCursor;
  int hudFontPixelHeight = 0;
  int hudFontPendingPixels = 0;
  std::chrono::steady_clock::time_point hudFontPendingSince{};
  // Game-thread cache of subtr_actor_hud_routes, indexed by SaMechanicKind.
  std::optional<std::string> hudRoutesSource;
  std::array<HudRoute, 64> hudRoutes{};
  // Game-thread cache of subtr_actor_stats_timeline_events overrides.
  std::optional<std::string> hudTimelineEventsSource;
  std::array<std::optional<bool>, 64> hudTimelineOverrides{};
  // Set once in onLoad, so the settings UI can read it from the render thread.
  std::filesystem::path hudPresetDirectory;
  std::array<char, 64> hudPresetNameInput{};
  // Written by menu callbacks and console commands, read on both threads.
  std::atomic<bool> hudMenuOpen = false;
  std::atomic<bool> workbenchRequested = false;
  SaReplayAnnotations *replayAnnotations = nullptr;
  std::string replayAnnotationPath;
  bool replayAnnotationLoadFailed = false;
  uintptr_t imguiContext = 0;
  bool uiWindowOpen = false;
  bool uiLauncherOpen = false;
  bool uiScoreboardOpen = true;
  bool uiEventsOpen = false;
  bool uiStatusOpen = false;
  bool uiPlaybackControlsOpen = false;
  bool uiRecordingOpen = false;
  bool uiGraphInspectorOpen = false;
  bool uiEventPlaylistOpen = false;
  bool uiMechanicsReviewOpen = false;
  bool uiReplayLoadingOpen = false;
  bool uiModuleControlsOpen = false;
  bool uiShotVisualizationOpen = false;
  bool uiTouchControlsOpen = false;
  bool uiBoostPickupControlsOpen = false;
  bool uiLauncherToggleHovered = false;
  bool eventPlaylistMechanicsEnabled = true;
  bool eventPlaylistTeamEventsEnabled = true;
  bool eventPlaylistGoalContextEnabled = true;
  bool eventPlaylistAutoFollow = true;
  std::string eventPlaylistSourceFilter = "default";
  std::string eventPlaylistLastActiveKey;
  bool timelineRangeBoostEnabled = false;
  bool timelineRangePossessionEnabled = false;
  bool timelineRangePressureEnabled = false;
  bool timelineRangeRushEnabled = false;
  bool timelineRangeAbsolutePositioningEnabled = false;
  bool renderEffectCeilingShotEnabled = false;
  bool renderEffectFiftyFiftyEnabled = false;
  bool renderEffectPressureEnabled = false;
  bool renderEffectRelativePositioningEnabled = false;
  bool renderEffectAbsolutePositioningEnabled = false;
  bool renderEffectSpeedFlipEnabled = false;
  bool renderEffectTouchEnabled = false;
  float playbackCurrentTime = 0.0f;
  bool playbackPlaying = false;
  enum class ReplaySeekMode { Play, Pause, Skip };
  struct ReplaySeek {
    float time;
    ReplaySeekMode mode;
  };
  // Replay transport asked for by the workbench, which runs on the render
  // thread; the game thread applies it in tick().
  std::optional<ReplaySeek> pendingReplaySeek;
  float playbackRate = 1.0f;
  bool playbackSkipPostGoalTransitions = true;
  bool playbackSkipKickoffs = false;
  int recordingFps = 60;
  int recordingPlaybackRateIndex = 1;
  bool recordingActive = false;
  int recordingSnapshotCount = 0;
  size_t recordingLastBytes = 0;
  std::string recordingStatus = "Idle";
  std::chrono::steady_clock::time_point recordingStartedAt = std::chrono::steady_clock::time_point{};
  int touchControlsMode = 1;
  float touchMarkerDecaySeconds = 5.0f;
  bool touchBreakdownKind = false;
  bool touchBreakdownHeight = false;
  bool touchBreakdownSurface = false;
  bool touchBreakdownDodge = false;
  bool movementBreakdownSpeed = false;
  bool movementBreakdownHeight = false;
  bool possessionBreakdownState = false;
  bool possessionBreakdownThird = false;
  bool boostPickupPadBig = true;
  bool boostPickupPadSmall = true;
  bool boostPickupPadAmbiguous = true;
  bool boostPickupAnimationEnabled = false;
  bool boostPickupActivityActive = true;
  bool boostPickupActivityInactive = true;
  bool boostPickupActivityUnknown = true;
  bool boostPickupFieldOwn = true;
  bool boostPickupFieldOpponent = true;
  bool boostPickupFieldUnknown = true;
  bool boostPickupPlayerFilterEnabled = false;
  std::vector<std::string> boostPickupPlayerIds;
  int graphInspectorView = 0;
  int mechanicsReviewIndex = 0;
  float mechanicsReviewClipLeadSeconds = 2.0f;
  float mechanicsReviewClipTrailSeconds = 2.0f;
  bool mechanicsReviewClipActive = false;
  float mechanicsReviewClipStartSeconds = 0.0f;
  float mechanicsReviewClipEndSeconds = 0.0f;
  std::string mechanicsReviewStatus;
  std::string selectedGraphOutput;
  std::string selectedAnalysisNode;
  std::string graphInspectorNodeQuery;
  uint32_t nextUiStatsWindowId = 1;
  int nextUiWindowZIndex = 1;
  std::deque<UiEventRecord> recentUiEvents;
  std::unordered_map<std::string, int> mechanicsReviewDecisions;
  std::vector<UiStatsWindow> uiStatsWindows;
  UiWindowPlacement launcherPlacement;
  UiWindowPlacement scoreboardPlacement;
  UiWindowPlacement eventsPlacement;
  UiWindowPlacement statusPlacement;
  UiWindowPlacement playbackControlsPlacement;
  UiWindowPlacement recordingPlacement;
  UiWindowPlacement graphInspectorPlacement;
  UiWindowPlacement eventPlaylistPlacement;
  UiWindowPlacement mechanicsReviewPlacement;
  UiWindowPlacement replayLoadingPlacement;
  UiWindowPlacement moduleControlsPlacement;
  UiWindowPlacement shotVisualizationPlacement;
  UiWindowPlacement touchControlsPlacement;
  UiWindowPlacement boostPickupControlsPlacement;
  std::vector<std::string> cachedStatsModuleNames;
  std::chrono::steady_clock::time_point nextStatsModuleNamesRefresh =
      std::chrono::steady_clock::time_point{};
  mutable uint64_t cachedStatsJsonFrameNumber = std::numeric_limits<uint64_t>::max();
  mutable std::string cachedStatsJson;
  mutable float cachedReplayFrameJsonTime = -1.0f;
  mutable std::string cachedReplayFrameJson;
  std::chrono::steady_clock::time_point nextUiConfigAutosave =
      std::chrono::steady_clock::time_point{};
  std::string lastSavedUiConfigJson;

  bool loadRustLibrary();
  bool bindRustLibrary(const std::filesystem::path &dllPath);
  void unloadRustLibrary();
  void tick(std::string eventName);
  void frameTick();
  bool liveProcessingEnabled();
  void startLiveMatch();
  bool replayAnnotationsEnabled();
  float sampleIntervalSeconds();
  float overlayScale();
  float overlayMessageSeconds();
  int overlayMaxMessages();
  bool profileTimingEnabled();
  uint64_t profileLogEvery();
  void recordProfileTiming(double samplingMs, double processingMs, double drainMs);
  void resetProfileTiming();
  void recordHudProfileTiming(double buildMs);
  void render(CanvasWrapper canvas);
  void renderHud();
  void publishHudFrame(HudFrame frame);
  void buildHudToasts(
      HudFrame &frame, float now, bool showAirDribblePreview, const HudEvent *highlight);
  void buildHudWorldTags(
      HudFrame &frame, float now, CanvasWrapper canvas, bool showAirDribblePreview);
  void ensureHudFonts(HudFrame &frame, float pixelScale);
  void ensureHudMenuOpen();
  void buildHudStatsPanel(HudFrame &frame, float now, ServerWrapper game);
  // A replay time reads the replay's stats at that time; otherwise the live engine.
  void buildBoostRows(
      HudStatsPanel &panel, const std::vector<uint32_t> &players, std::optional<float> replayTime);
  void buildFlickRows(
      HudStatsPanel &panel, const std::vector<uint32_t> &players, std::optional<float> replayTime);
  void buildPinchRows(
      HudStatsPanel &panel, const std::vector<uint32_t> &players, std::optional<float> replayTime);
  void buildActivityRows(
      HudStatsPanel &panel,
      const std::vector<uint32_t> &players,
      HudStatsPageData data,
      std::optional<float> replayTime);
  bool routeStatsClick(HWND window, UINT message, LPARAM position);
  void handleStatsPanelKey(void *params);
  bool statsScoreboardAvailable(ServerWrapper game);
  bool statsScoreboardReplacing(ServerWrapper game);
  bool routeStatsKey(std::string_view key, unsigned type);
  enum class StatsPanelKeys { None, PagingOnly, All };
  StatsPanelKeys statsPanelKeysAccepted(bool open);
  void syncStatsKeyWindow(bool wanted);
  void detachStatsKeyWindow();
  static LRESULT CALLBACK statsKeyMessage(HWND window, UINT message, WPARAM key, LPARAM flags,
                                          UINT_PTR id, DWORD_PTR instance);
  void stepStatsPanelPage(int direction);
  size_t statsPanelScoringPage() const;
  void setHudStatus(std::string text, bool busy, float holdSeconds);
  void appendLiveHudEvent(
      const SaReplayAnnotation &event, std::optional<float> arrivedNow = std::nullopt);
  void refreshLiveAirDribblePreview(float now);
  void expireLiveAirDribblePreview();
  void clearLiveAirDribblePreview();
  std::string engineLastErrorText() const;
  void trimPendingFrameEvents();
  void completeLiveFlipReset(const SaReplayAnnotation &used, float now);
  bool hudKindEnabled(SaMechanicKind kind);
  const HudEvent *buildHudCallout(HudFrame &frame, float now, bool showAirDribblePreview);
  void registerHudRouting();
  void refreshHudRoutes();
  HudRoute hudRouteFor(SaMechanicKind kind) const;
  void refreshHudTimelineEvents();
  bool hudTimelineShows(SaMechanicKind kind) const;
  void setHudTimelineEvent(SaMechanicKind kind, std::optional<bool> shown);
  void setHudTimelineEventCommand(std::vector<std::string> params);
  std::optional<SaMechanicKind> statsTimelineCursorKind() const;
  void stepStatsTimelineCursor(int direction);
  void toggleStatsTimelineCursor();
  void setHudRoutes(const std::string &routes, const std::string &presetName);
  void setHudRouteCommand(std::vector<std::string> params);
  void logHudRoutes();
  bool applyHudPreset(std::string_view name);
  bool saveHudPreset(std::string_view name);
  void deleteHudPreset(std::string_view name);
  std::vector<std::string> hudCustomPresetNames() const;
  void renderHudRouteSettings();
  float hudLiveSeconds() const;
  std::optional<HudClock> hudNowSeconds();
  void startReplayAnnotationJob(const std::string &replayPath);
  void finishReplayAnnotationJob();
  void reapAbandonedReplayAnnotationJobs(bool wait);
  void tickReplayStatsJob();
  void renderLauncherToggleChrome();
  void applyLauncherMenuPlacement();
  void renderLauncherWindow();
  void renderLauncherWorkspaceControls();
  void renderWebWindowToggleControls(
      const char *idSuffix,
      bool closeLauncherOnToggle,
      bool includeState = true,
      bool fullWidth = false);
  void renderStatsWindowCreationControls(
      const char *idSuffix,
      bool closeLauncherOnCreate,
      bool includeHeading = true,
      bool includeManager = true,
      bool fullWidth = false);
  void renderSettingsWindowControls();
  void renderEmptyStateWindow();
  void renderFloatingWindowLayer();
  void renderScoreboardWindow();
  void renderEventsWindow();
  void renderEventSourceControls();
  void renderStatusWindow();
  void applyPlaybackConfigToReplay(std::string_view sourceLabel);
  void requestReplaySeek(float time, ReplaySeekMode mode);
  bool applyPendingReplaySeek();
  void renderPlaybackControlsWindow();
  void renderRecordingWindow();
  void renderGraphInspectorWindow();
  void renderEventPlaylistWindow();
  void renderMechanicsReviewWindow();
  bool renderEventFilterCombo(const char *label);
  void renderReplayLoadingWindow();
  void renderModuleControlsWindow();
  void renderTouchControlsWindow();
  void renderBoostPickupControlsWindow();
  bool renderModuleSummaryToggle(
      const char *label,
      bool active,
      const char *idSuffix,
      float width = 230.0f);
  void renderCvarModuleSummaryToggle(
      const char *label,
      const char *name,
      bool defaultValue,
      const char *idSuffix,
      float width = 230.0f);
  void renderEventFilterModuleSummaryToggle(
      const char *label,
      const char *token,
      const char *idSuffix,
      float width = 230.0f);
  void renderBoolModuleSummaryToggle(
      const char *label,
      bool &active,
      const char *idSuffix,
      float width = 230.0f);
  void renderModuleSummaryControls(
      const char *idSuffix,
      bool collapsibleGroups = true,
      float toggleWidth = 230.0f,
      bool includePluginControls = true);
  void renderModuleSettingsControls(
      const char *idSuffix,
      bool includeOpenButtons,
      bool webCardHeaders = false,
      bool onlyWebActivePanels = false);
  std::array<SingletonWindowControl, SINGLETON_WINDOW_COUNT> singletonWindowControls();
  std::vector<SingletonWindowControl> webSingletonWindowControls();
  std::array<StatsWindowKindControl, 8> statsWindowKindControls() const;
  void renderSingletonWindowManager();
  void renderStatsWindowManager();
  void focusTopLoadedWindow();
  void resetWindowPlacements();
  void resetDefaultStatsWindows();
  void applyWorkspaceWindowVisibility(
      bool launcherOpen,
      std::initializer_list<std::string_view> openWindowIds);
  void applyDefaultUiWorkspace();
  void applyReplayReviewUiWorkspace();
  void applyGraphDebugUiWorkspace();
  void applyRecordingUiWorkspace();
  void createStatsWindow(UiStatsWindowKind kind, bool initializeEntries = false);
  void createStatsModuleWindow(std::string moduleName, int moduleView = 0);
  std::pair<float, float> defaultStatsWindowSize(UiStatsWindowKind kind) const;
  std::pair<float, float> defaultStatsWindowPosition(size_t stackIndex) const;
  void initializeStatsWindowPlacement(UiStatsWindow &window);
  void resetStatsWindowPlacement(UiStatsWindow &window, size_t stackIndex);
  void showStatsWindow(UiStatsWindow &window);
  void focusStatsWindow(UiStatsWindow &window);
  void resetSingletonWindowPlacement(
      UiWindowPlacement &placement,
      float x,
      float y,
      float width,
      float height,
      bool focus = false);
  void resetScoreboardWindowPlacement(bool focus = false);
  void showSingletonWindow(bool &open, UiWindowPlacement &placement);
  void hideSingletonWindow(bool &open);
  void hideStatsWindow(UiStatsWindow &window);
  void focusSingletonWindow(UiWindowPlacement &placement);
  void showLauncherWindow();
  void hideLauncherWindow();
  void closeWorkbench();
  void applyWindowPlacement(
      UiWindowPlacement &placement,
      float x,
      float y,
      float width,
      float height);
  void applySingletonWindowPlacement(UiWindowPlacement &placement);
  void applyScoreboardWindowPlacement();
  void captureWindowPlacement(UiWindowPlacement &placement);
  bool renderSingletonWindowHeader(const char *label, bool &open);
  void applyStatsWindowPlacement(UiStatsWindow &window);
  void captureStatsWindowPlacement(UiStatsWindow &window);
  void renderStatsWindow(UiStatsWindow &window, size_t stackIndex);
  void renderStatsWindowScopeSelector(UiStatsWindow &window);
  void renderStatsWindowAddControl(UiStatsWindow &window);
  void renderStatsWindowEntries(UiStatsWindow &window);
  bool renderStatsWindowValueRow(
      UiStatsWindow &window,
      size_t entryIndex,
      std::string_view label,
      std::string_view value,
      std::string_view idSuffix = {});
  void renderMissingStatsRows(UiStatsWindow &window);
  void renderPlayerStatsTable(UiStatsWindow &window, const SaPlayerFrame &player);
  void renderTeamStatsTable(UiStatsWindow &window, uint8_t isTeam0);
  void renderAllPlayersStatsTable(UiStatsWindow &window);
  void renderAllTeamsStatsTable(UiStatsWindow &window);
  void renderGoalsOverviewStats(UiStatsWindow &window);
  void renderAdHocStatsWindow(UiStatsWindow &window);
  void renderStatsModuleWindow(UiStatsWindow &window);
  void renderJsonSummary(const std::string &json);
  void renderJsonInspectorPayload(const char *id, const std::string &label, const std::string &json);
  std::vector<std::string> graphOutputNames();
  std::vector<std::string> analysisNodeNames();
  std::optional<UiStatsWindowKind> parseStatsWindowKind(std::string_view value) const;
  const char *statsWindowKindConfigId(UiStatsWindowKind kind) const;
  const char *statsWindowKindLabel(UiStatsWindowKind kind) const;
  uint8_t statsWindowKindStatScopes(UiStatsWindowKind kind) const;
  bool statsWindowKindHasScopeSelector(UiStatsWindowKind kind) const;
  bool statsWindowKindHasStatPicker(UiStatsWindowKind kind) const;
  std::string statsWindowDisplayLabel(const UiStatsWindow &window) const;
  std::string statsWindowTitle(const UiStatsWindow &window) const;
  const SaPlayerFrame *sampledPlayerByIndex(uint32_t playerIndex) const;
  void initializeStatsWindowEntries(UiStatsWindow &window);
  bool statsWindowSupportsStat(const UiStatsWindow &window, std::string_view statId) const;
  bool statsWindowHasStat(
      const UiStatsWindow &window,
      std::string_view statId,
      std::string_view targetId = {}) const;
  bool statsWindowTargetsEqual(
      std::string_view statId,
      std::string_view lhsTargetId,
      std::string_view rhsTargetId) const;
  const std::vector<std::string> &statsModuleNames();
  std::vector<std::string> availableStatsModuleNames();
  std::string playerStatValue(const SaPlayerFrame &player, std::string_view statId) const;
  std::string teamStatValue(uint8_t isTeam0, std::string_view statId) const;
  const std::string &currentStatsJson() const;
  std::optional<std::string> graphPlayerStatValue(
      const SaPlayerFrame &player,
      std::string_view statId) const;
  std::optional<std::string> graphTeamStatValue(uint8_t isTeam0, std::string_view statId) const;
  std::string defaultAdHocTargetId(std::string_view statId) const;
  std::string adHocStatValue(std::string_view statId, std::string_view targetId) const;
  std::string webUiStatIdForWindow(
      const UiStatsWindow &window,
      const UiStatsWindow::Entry &entry) const;
  std::optional<uint32_t> playerIndexForTargetId(std::string_view targetId) const;
  std::string webPlayerIdForIndex(uint32_t playerIndex) const;
  std::optional<std::string> webPlayerIdForIndexIfKnown(uint32_t playerIndex) const;
  std::string webPlayerIdForWindow(const UiStatsWindow &window) const;
  std::optional<std::string> webPlayerIdForWindowConfig(const UiStatsWindow &window) const;
  void resolveStatsWindowPlayerSelection(UiStatsWindow &window);
  void renderAdHocTargetSelector(
      UiStatsWindow &window,
      UiStatsWindow::Entry &entry,
      std::string_view statId,
      size_t index);
  std::filesystem::path uiConfigPath() const;
  std::string uiConfigJson();
  std::optional<std::string> statsPlayerCfgFromJson(const std::string &json);
  std::optional<std::string> statsPlayerCfgJsonFromClipboard(std::string_view clipboardText);
  void applyUiConfigParams(std::vector<std::string> params);
  void applyUiConfigJson(const std::string &json, std::string_view sourceLabel);
  void loadUiConfig();
  void saveUiConfig();
  void scheduleUiConfigAutosave(
      std::chrono::milliseconds delay = std::chrono::milliseconds(150));
  void maybeAutosaveUiConfig();
  void renderLayoutConfigControls(const char *idSuffix, bool fullWidth = false);
  int recentEventCountForActor(std::string_view actor) const;
  int recentEventCountForTeam(uint8_t isTeam0) const;
  int recentEventCountForType(std::string_view type) const;
  void renderSharedSettingsControls();
  bool uiEnabled();
  bool cvarBool(const char *name, bool defaultValue) const;
  void setCvarBool(const char *name, bool value);
  std::string cvarString(const char *name, std::string_view defaultValue) const;
  void setCvarString(const char *name, std::string_view value);
  void appendUiEvent(UiEventRecord event);
  bool uiEventVisible(const UiEventRecord &event);
  bool eventPlaylistSourceEnabled(const UiEventRecord &event) const;
  std::string mechanicsReviewKey(const UiEventRecord &event) const;
  const char *mechanicsReviewDecisionLabel(const UiEventRecord &event) const;
  void tickReplayAnnotations();
  void importReplayAnnotationPlayers(float replayTime);
  void tickMechanicsReviewClipBoundary();
  void resetReplayAnnotations();
  std::optional<std::string> currentReplayPath(ReplayServerWrapper replayServer);
  std::string readJsonBuffer(JsonLen len, WriteJson write) const;
  std::string readNamedJsonBuffer(
      NamedJsonLen len,
      WriteNamedJson write,
      const std::string &name) const;
  const std::string &currentReplayFrameJson() const;
  void dumpGraphJson(std::vector<std::string> params);
  void dumpStatsModuleJson(std::vector<std::string> params);
  void dumpStatsModuleFrameJson(std::vector<std::string> params);
  void dumpStatsModuleConfigJson(std::vector<std::string> params);
  void dumpGraphOutputJson(std::vector<std::string> params);
  void dumpAnalysisNodeJson(std::vector<std::string> params);
  void dumpProductsJson(std::vector<std::string> params);
  void verifyGraphRuntime(std::vector<std::string> params);
  void selfTestGraphRuntime(std::vector<std::string> params);
  void runInputScriptCommand(std::vector<std::string> params);
  void offlineJoinCommand(std::vector<std::string> params);
  void logHudStatus();
  enum class LiveMode { None, Waiting, Host, Client, SimulatedClient };
  bool liveAirDribblePreviewVisible(LiveMode mode);
  StatsPanelKeys statsPanelSessionKeys(LiveMode mode) const;
  struct LiveMatch {
    ServerWrapper game{0};
    LiveMode mode = LiveMode::None;
  };
  LiveMatch liveMatch();
  ReplayServerWrapper replayForPlayback();
  LiveMode activeMode = LiveMode::None;
  bool clientSampling() const {
    return activeMode == LiveMode::Client || activeMode == LiveMode::SimulatedClient;
  }
  bool clientSoccar(ServerWrapper game);
  bool clientMechanics = false;
  struct ClientFeeds {
    bool ball, cars, scoreboard, localCar, wheels, boost, pads;
    auto operator<=>(const ClientFeeds &) const = default;
  };
  ClientFeeds clientFeeds{};
  std::set<ClientFeeds> reportedFeeds;
  void updateClientFeeds(const SaLiveFrame &frame, CarWrapper localCar);
  uint32_t localSampleIndex = SA_NO_PLAYER_INDEX;
  float clientTime = 0.0f;
  std::chrono::steady_clock::time_point clientClockWall;
  std::optional<float> clientWorldTime;
  std::string lastSamplingDiagnostic;
  float sampleTime(ServerWrapper game);
  bool inputScriptAllowed();
  void tickPostGameStatsPanel(ServerWrapper game);
  bool processLiveSample(ServerWrapper game);
  bool liveHookEventsAccepted(bool goal);
  void stopInputScript();
  bool inputScriptSessionChanged();
  void tickInputScript(CarWrapper car, ControllerInput *input);
  void logHudEventsCommand(std::vector<std::string> params);
  void playReplayCommand(std::vector<std::string> params);
  void replaySeekCommand(std::vector<std::string> params);
  void replayStatusCommand(std::vector<std::string> params);
  void pushGoalEventMessage(const SaGoalEvent &event);
  void pushEventMessage(const SaMechanicEvent &event);
  void pushTeamEventMessage(const SaTeamEvent &event);
  void pushGoalContextEventMessage(const SaGoalContextEvent &event);
  void pushPlayerStatEventMessage(const SaPlayerStatEvent &event);
  std::optional<std::pair<int32_t, int32_t>> currentScoreboardScore() const;
  std::string playerLabel(uint32_t playerIndex, uint8_t isTeam0) const;
  std::string teamLabel(uint8_t isTeam0) const;
  bool finishAndDrainPendingEvents(std::string_view context);
  void drainPendingEvents();
  SaLiveFrame sampleFrame(ServerWrapper game);
  void samplePlayers(ServerWrapper server, CarWrapper localCar);
  SaRigidBody sampleRigidBody(RBActorWrapper actor, bool replicated = false);
  SaPlayerFrame samplePlayer(CarWrapper car, uint32_t playerIndex);
  SaPlayerFrame samplePlayer(PriWrapper pri, uint32_t playerIndex);
  void populatePlayerFromPri(SaPlayerFrame &player, PriWrapper pri, uint32_t fallbackIndex);
  void hookGameEvents();
  void unhookGameEvents();
  void resetLiveState();
  void clearPendingFrameEvents();
  void commitPendingFrameEvents();
  void attachPendingFrameEvents(SaLiveFrame &frame);
  SaEventTiming currentEventTiming();
  void recordTouch(CarWrapper car);
  void recordReplicatedDodgeRefresh(CarWrapper car);
  void recordWheelDodgeRefresh(CarWrapper car, const SaPlayerFrame &player);
  // picker is the car the host's Pickup call names, or 0 when it names none.
  void recordBoostPadEvent(ActorWrapper pickup, SaBoostPadEventKind kind, uintptr_t picker = 0);
  void recordGoal(ServerWrapper server, GoalWrapper goal);
  void recordTickerDemolish(PriWrapper receiver, PriWrapper victim);
  void recordDemolish(CarWrapper victim, ActorWrapper demolisher);
  void recordPlayerStatDeltas(PriWrapper pri, uint32_t playerIndex, uint8_t isTeam0);
  std::optional<uint32_t> playerIndexForCar(CarWrapper car);
  std::optional<uint32_t> playerIndexForPri(PriWrapper pri);
  std::optional<uint32_t> clientBoostPadId(ActorWrapper actor);
  void samplePadState(ActorWrapper pickup);
  std::optional<uint32_t> playerIndexForNearestCar(ActorWrapper actor, float maxDistance);
  uint32_t stablePlayerIndexForPri(PriWrapper pri, uint32_t fallbackIndex);
  uint32_t boostPadId(ActorWrapper pickup);
  void sampleTeamScores(ServerWrapper server, SaLiveFrame &frame);
  void sampleTeamScores(ServerWrapper server, SaGoalEvent &goal);
  std::optional<bool> scoringTeamFromScoreDelta(const SaGoalEvent &goal) const;
  void rememberTeamScores(const SaLiveFrame &frame);
  void rememberTeamScores(const SaGoalEvent &goal);
  bool goalEventIsDuplicate(const SaGoalEvent &goal) const;
};
