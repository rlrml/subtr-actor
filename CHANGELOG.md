# Changelog

This is a rough changelog derived from git tags and commit history. It focuses on
notable user-visible or maintenance-relevant changes rather than every formatting,
README, or refactor-only commit.

## v3.2.0 - 2026-12-16

### Performance

- Prune stats analysis graph evaluation to the calculators required by selected
  `module_names` (`StatsCollector::with_builtin_module_names` / `only_modules`
  and Python `module_names=[...]`). Add `ProjectedStatsModules` and
  `StatsProjectionNode::with_projected_modules` so `StatsProjectionNode` only
  declares and evaluates dependencies for the requested projections while
  preserving cross-module dependencies (`possession` → `ball_half` /
  `ball_third`, `whiff` → `beaten_to_ball`, `boost` → `player_frame_state`, and
  `ball_carry` → `air_dribble`). On 7.5k–8.3k-frame 3v3 replays, filtered
  queries are ~3.7x–5.9x faster (e.g. `boost` + `movement` drops from ~0.30–0.35 s
  to ~0.076–0.089 s) with identical output.
- Add an optional `--modules` flag to `stats_bench` in `subtr-actor-tools` for
  timing filtered module subsets.

## v3.1.3 - 2026-12-15

### Bug Fixes

- Fix boost demolition respawn lifecycle, timing, and false-positive detection
  ([#404](https://github.com/rlrml/subtr-actor/issues/404),
  [#416](https://github.com/rlrml/subtr-actor/pull/416)):
  - Clear pending demo respawns on goals, post-goal phases, and kickoff resets,
    ignore post-goal demolitions, and gate demo respawn grants on live play so
    goals between a demolition and respawn no longer double-count alongside the
    next kickoff respawn.
  - Award demo respawns on the exact frame a missing car returns and is no
    longer actively demolished instead of waiting out the 3.2 s fallback window
    (~0.2 s late).
  - Remove the unguarded `BoostIncreaseReason::Respawn` fallback that
    misclassified boost-drain overshoot snap-backs to 84–85 as demo respawns.
  - Skip already-respawned victims when scanning persistent demolish attributes
    in `ReplayProcessor::update_demolishes` so stale attacker attributes do not
    re-emit duplicate demolitions after `MAX_DEMOLISH_KNOWN_FRAMES_PASSED`
    frames.

### Features

- Add Rocket League Season 24 and Season 25 boundaries, expose
  `SEASON_BOUNDARIES` / `latest_season()` / `season_for_datetime()` /
  `season_for_date()` from the Rust crate, and export the season catalog from
  `@rlrml/player`.

## v3.1.2 - 2026-12-09

### Performance

Frontend JS replay player (`@rlrml/player` and `@rlrml/stat-evaluation-player`)
load and playback performance optimizations with unchanged functionality and stat
output ([#415](https://github.com/rlrml/subtr-actor/pull/415)). On a ~14k-frame
replay in headless Chrome, total load time drops from ~8.6 s to ~4.1 s (~2.1x
faster, ~4.5x faster in JS):

- Speed up stats timeline derivation (`deriving-stats` ~5x faster): index
  `statsEventPayloads` once via `WeakMap`, hydrate frame scaffolds from
  deep-frozen shallow empty templates, and replace per-frame `Object.assign` /
  `delete` mutations across all event and track derivations with dirty-tracked
  immutable snapshots and reusable scratch pools.
- Transfer raw WASM replay buffers directly from workers to avoid redundant
  parse/normalize/`JSON.stringify` round-trips, and eliminate per-frame
  temporary vector allocations in quaternion basis math and velocity-based
  position correction during normalization.
- Add temporal-coherence index cursors to `SubtrActorPlayer` for O(1)
  sequential lookups, defer optional `"lerp-corrected"` and `"lerp-filtered"`
  deep-cloned timelines until selected, and share boost-pad geometries,
  pickup-ring textures, and per-frame Three.js scratch vectors/buffers.
- Eliminate per-frame forced layout reflows and redundant DOM writes in
  `ballchasing-overlay`, `timeline-overlay`, `scoreboardWindow`, and
  stat-evaluation overlays, and switch auto-possession span lookup to binary
  search.

## v3.1.1 - 2026-12-09

### Performance

Stat output is unchanged (bit-for-bit identical across `final`, `timeline`,
`snapshots`, and `samples` modes). On a 5–9 minute replay, `StatsCollector::get_stats`
is ~1.5x faster (~4.8x–4.9x faster than before v3.0.0), `StatsTimelineEventCollector`
is ~1.6x faster (~3.0x–3.1x faster than before v3.0.0), and typed per-frame
`StatsCollector::get_sampled_data` is ~1.8x faster:

- Skip ballistic trajectory simulation in `shot_event_metadata` on zero-delta
  `MatchShots` keyframe re-replications and add dirty guards to goal-tag
  analysis nodes so they only re-evaluate when goal contexts or relevant
  upstream events change.
- Tighten bump swept-hitbox broad-phase culling using exact hitbox bounding
  radii and swept/Hermite lower bounds, defer `last_separated` contact
  evaluation until overlap, and compare squared distances in
  `oriented_box_contact`.
- Cache hot `ObjectId`s in `ReplayProcessor`, skip already-processed frames in
  forward rigid-body update search, avoid O(N²) reverse lookups in
  `current_in_game_team_player_counts`, and add single-pass
  `build_gameplay_state` and `build_player_frame_and_control_states` methods on
  `ProcessorView`.
- Remove per-frame `HashMap` construction in `AnalysisStateContext` via
  `split_at_mut`, make `StatLabel` `Copy` with stack-allocated label lookup and
  pointer-equality fast paths, and reuse buffers in-place during
  `StatsProjectionNode` materialization and hot calculators (`positioning`,
  `boost`, `movement`, `player_state_span`, `whiff_features`, `flip_impulse`).

## v3.1.0 - 2026-12-08

### Typed per-sample stats API

- Add `StatsCollector::get_sampled_data` and composable
  `StatsSampleCollector` (`StatsCollector::into_sample_collector`) to stream
  borrowed `StatsSample` views (`StatsSampleKind`, `SampledStatsData`,
  `ReplayStatsSummary`) at each sampled frame without per-frame JSON
  serialization ([#412](https://github.com/rlrml/subtr-actor/pull/412)).
  JSON exports (`config_json`, `modules_json`, `into_captured_data`) are now
  built on demand.
- Add optional per-frame `StatsProjectionMaterialization` input state to
  `StatsProjectionNode` so overlay-based projections are only materialized on
  sampled frames while keeping event folding and boost consistency checks
  exact ([#412](https://github.com/rlrml/subtr-actor/pull/412)).
- Add a `stats_bench` binary in `subtr-actor-tools` for timing the stats
  pipelines and verifying output parity
  ([#412](https://github.com/rlrml/subtr-actor/pull/412)).

### Performance

Stat output is unchanged:

- Compare player IDs (including Steam, Xbox, QQ, split-screen, Epic,
  PlayStation, Switch, and PsyNet IDs) directly in per-frame, bootstrap, and
  late-join sorts instead of formatting `Debug` strings on every comparison
  ([#413](https://github.com/rlrml/subtr-actor/pull/413)).
- Borrow `BoostStats` and copy out its tracked totals when recording boost
  accumulation tracks instead of cloning the full struct and its labeled
  breakdowns on every frame
  ([#414](https://github.com/rlrml/subtr-actor/pull/414)).

## v3.0.0 - 2026-12-05

### Breaking changes

- Hash maps and sets across the crate use the Fx hasher instead of SipHash.
  Public signatures that took or returned `std::collections::HashMap` or
  `HashSet` now use `subtr_actor::util::hash::{HashMap, HashSet}`, so callers
  that name the std types need to switch to these or let the type be inferred
  ([#411](https://github.com/rlrml/subtr-actor/pull/411)).
- Pinch detection extends public types: `PlayerStatsSnapshot`,
  `TeamStatsSnapshot`, and `StatsProjectionState` gain `pinch`;
  `StatsTimelineConfig` gains `pinch_min_ball_speed`, `pinch_min_speed_gain`,
  and `pinch_goal_max_event_to_goal_seconds`; and the exhaustive enums
  `EventPayload`, `GoalTag`, `GoalTagKind`, `GoalTagEventStream`, and
  `GoalTagEvidenceKind` gain pinch variants
  ([#407](https://github.com/rlrml/subtr-actor/pull/407)).
- BakkesMod live ABI moves to v5.

### Pinch detection

- Detect pinches: a touch that drives the ball into the floor, a wall, the
  ceiling, or a teammate and sends it off at 4000 uu/s or more after gaining
  at least 1000 uu/s. Touches contested by an opponent within 0.1 s are 50/50s
  and are excluded. Adds pinch timeline events, per-player and per-team
  `PinchStats`, a `pinch_goal` goal tag, an ndarray feature, a Pinch panel and
  timeline markers in the stats player, and a PINCHES page in the BakkesMod
  plugin ([#407](https://github.com/rlrml/subtr-actor/pull/407)).

### Performance

Stat output is unchanged. On a 10-minute replay:

- `StatsCollector::get_stats` takes about 0.93 s, down from 2.3 s. It no
  longer materializes per-frame projections when only final stats are read
  ([#408](https://github.com/rlrml/subtr-actor/pull/408)).
- The stats timeline takes about 0.85 s, down from 1.25 s
  ([#410](https://github.com/rlrml/subtr-actor/pull/410),
  [#411](https://github.com/rlrml/subtr-actor/pull/411)).
- Errors no longer read `SUBTR_ACTOR_ERROR_BACKTRACE` from the environment
  each time one is built
  ([#408](https://github.com/rlrml/subtr-actor/pull/408)).
- Touch detection skips exact hitbox geometry for players that can't reach
  the ball ([#410](https://github.com/rlrml/subtr-actor/pull/410)).
- Python bindings convert results to Python objects directly instead of going
  through `serde_json::Value`, with the same return shapes.
  `get_stats_snapshot_data` is about 4.8x faster with half the memory, and
  `parse_replay` about 4.4x faster
  ([#409](https://github.com/rlrml/subtr-actor/pull/409)).
- Python adds `get_stats_snapshot_columns`, which returns stat snapshots as
  NumPy columns ([#409](https://github.com/rlrml/subtr-actor/pull/409)).

## v2.0.0 - 2026-12-03

### Breaking changes

- Rust API changes flagged by `cargo semver-checks` against v1.5.1:
  - Public structs that could be built with a literal gained fields:
    `SpeedFlipStats` (quality, cancel, dodge-angle, and boost breakdowns),
    `SpeedFlipEvent.quality`, `DodgeEvent.dodge_physics`,
    `BumpEvent.resolved_time` / `resolved_frame`, `ReplayData.arena` /
    `dropshot_floor`, and `ReplayGameTypeDetails.game_mode` /
    `game_info_class` / `ball_archetype`. `PlayerVerticalStateCalculator` is
    no longer a unit struct.
  - `PassKind::FiftyFifty` and `PassKind::FiftyFiftyBackboard` are removed: a
    ball that pops out of a 50/50 is no longer a pass
    ([#326](https://github.com/rlrml/subtr-actor/pull/326)).
  - `FlickKind` (not `#[non_exhaustive]`) gains `Musty` and `Breezi`
    ([#405](https://github.com/rlrml/subtr-actor/pull/405)).
  - `SpeedFlipCalculator::update_parts` / `finalize_parts` are removed, and the
    `update` methods of `OneTimerCalculator`, `PassCalculator`,
    `ContinuousBallControlTracker`, `WallAerialShotCalculator`,
    `OneTimerGoalCalculator`, `OwnHalfGoalCalculator`, and
    `LongDistanceGoalCalculator` take different parameters (mostly the
    replay's arena geometry).
- Stat and event output changes broadly: detector fixes add and remove events
  across most mechanics (see below), and non-Soccar replays are now judged
  against their own arena instead of standard Soccar.
- Python: `fps` must be finite and greater than 0; other values now raise
  `ValueError` ([#304](https://github.com/rlrml/subtr-actor/pull/304)).
- BakkesMod live ABI moves to v3 with capture format `SAFRAME6`; older
  `SAFRAME1`–`5` captures still load.

### Alternate arenas and game modes

- Detect the game mode (`Soccar`, `Hoops`, `Dropshot`, `SnowDay`, `Rumble`,
  `Heatseeker`, `Gridiron`, `Knockout`, ...) and process modes whose cars spawn
  under their own archetypes
  ([#390](https://github.com/rlrml/subtr-actor/pull/390)).
- Add `ArenaGeometry`, read from the replay's map, with per-arena walls,
  ceilings, corner joints, ramps, goals (mouth, hoop, or Dropshot floor), field
  thirds, ball shape, and boost pad layouts. Stats judge each replay against
  its own arena and ball; standard Soccar output is unchanged
  ([#389](https://github.com/rlrml/subtr-actor/pull/389),
  [#391](https://github.com/rlrml/subtr-actor/pull/391),
  [#396](https://github.com/rlrml/subtr-actor/pull/396),
  [#397](https://github.com/rlrml/subtr-actor/pull/397),
  [#398](https://github.com/rlrml/subtr-actor/pull/398)).
- Model non-flat floors (Badlands, Tokyo Underpass), Dropshot's curved walls
  and breakable tiles, Throwback's solid back wall, Rocket Labs arenas, and
  alternate boost pad layouts; fit Badlands and Tokyo Underpass walls to
  recorded wall rides
  ([#401](https://github.com/rlrml/subtr-actor/pull/401),
  [#402](https://github.com/rlrml/subtr-actor/pull/402)).
- Expected goals and whiffs are withheld on arenas unlike their training data.
- The replay player plays each replay in its own arena with its own ball and
  boost pads, including procedurally drawn arenas and Dropshot's hex floor
  ([#393](https://github.com/rlrml/subtr-actor/pull/393)).

### Mechanics detection

- Detect speed flips from 120 Hz dodge-physics inverse dynamics, unify them
  with dodge events, and add execution-quality scoring, distributions, and
  coaching flaws ([#306](https://github.com/rlrml/subtr-actor/pull/306),
  [#317](https://github.com/rlrml/subtr-actor/pull/317)). Ordinary dodges are
  no longer credited as speed flips or half flips
  ([#324](https://github.com/rlrml/subtr-actor/pull/324)).
- Detect Musty and Breezi flicks, and make reverse 45° flicks more reliable
  with dodge-anchored launch impulse and pre-dodge heading
  ([#403](https://github.com/rlrml/subtr-actor/pull/403),
  [#405](https://github.com/rlrml/subtr-actor/pull/405)).
- Confirm bumps from swept hitbox contact and synchronized impulses, with
  separate contact and confirmation times
  ([#320](https://github.com/rlrml/subtr-actor/pull/320)).
- Remove false positives found by auditing bot matches against 148 human
  replays: half volleys after another player's touch, double-counted bumps,
  passes from idle cars, a player's own shot counted as a center, and others
  ([#318](https://github.com/rlrml/subtr-actor/pull/318),
  [#321](https://github.com/rlrml/subtr-actor/pull/321),
  [#326](https://github.com/rlrml/subtr-actor/pull/326)).
- Count double taps that skim across the goal face, bridge brief off-car gaps
  in ground carries, detect half flips during the kickoff approach, credit
  near-wall aerial touches, and count a second flip reset while holding the
  first ([#357](https://github.com/rlrml/subtr-actor/pull/357),
  [#384](https://github.com/rlrml/subtr-actor/pull/384),
  [#387](https://github.com/rlrml/subtr-actor/pull/387),
  [#394](https://github.com/rlrml/subtr-actor/pull/394),
  [#399](https://github.com/rlrml/subtr-actor/pull/399)).
- Flip resets require the ball against the car's underside (or four-wheel
  contact live), and a used reset is a separate `FlipResetUsed` event
  ([#307](https://github.com/rlrml/subtr-actor/pull/307),
  [#314](https://github.com/rlrml/subtr-actor/pull/314),
  [#316](https://github.com/rlrml/subtr-actor/pull/316)).

### Replay processing and live/replay parity

- Add a CI check that runs a paired live capture and its saved replay through
  both pipelines and compares events stream by stream, with cases for dodges,
  flicks, flip resets, and off-ball dodge refreshes
  ([#327](https://github.com/rlrml/subtr-actor/pull/327),
  [#342](https://github.com/rlrml/subtr-actor/pull/342),
  [#347](https://github.com/rlrml/subtr-actor/pull/347),
  [#350](https://github.com/rlrml/subtr-actor/pull/350)).
- Make detectors agree across sample rates and between live play and replays:
  touch inference ignores balls resting on the floor or a car's roof, contest
  and possession windows are measured in time, kickoffs, 50/50s, and contested
  flicks use the game's own touch reports, and one-timers, half volleys, and
  dodge directions are measured independently of sample timing
  ([#328](https://github.com/rlrml/subtr-actor/pull/328)–[#378](https://github.com/rlrml/subtr-actor/pull/378)).
- Replays: track offline drivers that never replicate a network id, start live
  play at the opening kickoff's first touch, end demolished state at respawn,
  stop interpolating stationary cars through impossible jumps, and stop
  extrapolating parked cars into the air
  ([#325](https://github.com/rlrml/subtr-actor/pull/325),
  [#330](https://github.com/rlrml/subtr-actor/pull/330),
  [#338](https://github.com/rlrml/subtr-actor/pull/338),
  [#354](https://github.com/rlrml/subtr-actor/pull/354),
  [#356](https://github.com/rlrml/subtr-actor/pull/356)).
- Fix bugs and hot-path allocations across the processor, collectors, stats
  DAG, accumulators, and timeline
  ([#297](https://github.com/rlrml/subtr-actor/pull/297),
  [#299](https://github.com/rlrml/subtr-actor/pull/299),
  [#300](https://github.com/rlrml/subtr-actor/pull/300)).
- Live server: explicit session and match ids, analysis coverage tracking, and
  reconnect/restart handling; older servers still parse
  ([#302](https://github.com/rlrml/subtr-actor/pull/302)).

### BakkesMod plugin

- Add a mechanics HUD for replay playback and live play, with per-event
  routing to a feed or center callout, presets, and live air-dribble previews
  ([#298](https://github.com/rlrml/subtr-actor/pull/298),
  [#301](https://github.com/rlrml/subtr-actor/pull/301),
  [#305](https://github.com/rlrml/subtr-actor/pull/305),
  [#310](https://github.com/rlrml/subtr-actor/pull/310),
  [#392](https://github.com/rlrml/subtr-actor/pull/392)).
- Add an advanced stats panel with Touches, Possession, Positioning, Boost,
  Flicks, and Timeline pages, a bars style, mouse and controller paging, and an
  option to replace the in-match scoreboard. Every page works live and during
  replay playback
  ([#308](https://github.com/rlrml/subtr-actor/pull/308),
  [#385](https://github.com/rlrml/subtr-actor/pull/385),
  [#386](https://github.com/rlrml/subtr-actor/pull/386),
  [#388](https://github.com/rlrml/subtr-actor/pull/388),
  [#395](https://github.com/rlrml/subtr-actor/pull/395),
  [#400](https://github.com/rlrml/subtr-actor/pull/400)).
- Support read-only analysis as a match client (including LAN), deriving
  touches, boost pickups, demolitions, scorers, and remote car mechanics from
  replicated state ([#322](https://github.com/rlrml/subtr-actor/pull/322),
  [#323](https://github.com/rlrml/subtr-actor/pull/323),
  [#366](https://github.com/rlrml/subtr-actor/pull/366)–[#374](https://github.com/rlrml/subtr-actor/pull/374)).
- Fix live rotation and angular-velocity conventions, pass dodge torque to the
  detectors, skip goal-replay playback frames, and attribute pad pickups to the
  car the game names
  ([#313](https://github.com/rlrml/subtr-actor/pull/313),
  [#334](https://github.com/rlrml/subtr-actor/pull/334),
  [#358](https://github.com/rlrml/subtr-actor/pull/358),
  [#359](https://github.com/rlrml/subtr-actor/pull/359)).
- Keep live frame cost flat over a match (mean 1.30 ms → 0.31 ms in a 3v3) and
  cut peak memory on a recorded match from 2.09 GiB to 132 MiB
  ([#312](https://github.com/rlrml/subtr-actor/pull/312),
  [#315](https://github.com/rlrml/subtr-actor/pull/315)).
- Fix crashes, races, and stale state: render/game-thread replay seeks, unload
  races on the key hook, non-ASCII paths, font atlas growth, stale HUD over
  loading screens, layout on ultrawide displays, and the replay viewer showing
  no detections
  ([#303](https://github.com/rlrml/subtr-actor/pull/303),
  [#311](https://github.com/rlrml/subtr-actor/pull/311),
  [#319](https://github.com/rlrml/subtr-actor/pull/319),
  [#375](https://github.com/rlrml/subtr-actor/pull/375)–[#383](https://github.com/rlrml/subtr-actor/pull/383)).

### Bindings and tooling

- Fix JS player camera, playlist, and timeline bugs, Rust/TS stats derivation
  parity, typegen, and WASM bindings; the WASM module no longer logs on load
  ([#304](https://github.com/rlrml/subtr-actor/pull/304)).
- Fix `subtr-actor-training` and `subtr-actor-tools` parser and validation
  issues ([#303](https://github.com/rlrml/subtr-actor/pull/303)).
- Add a headless Rocket League test bed with scripted mechanics, LAN host and
  client sessions, and paired live/replay recording
  ([#309](https://github.com/rlrml/subtr-actor/pull/309),
  [#336](https://github.com/rlrml/subtr-actor/pull/336),
  [#365](https://github.com/rlrml/subtr-actor/pull/365),
  [#382](https://github.com/rlrml/subtr-actor/pull/382)).

## v1.5.1 - 2026-10-19

- Fix Linux aarch64 Python wheel builds by enabling maturin's Zig support.
- Sample persisted snapshots in the full-replay JSON serialization test to
  avoid exhausting CI runner memory.

## v1.5.0 - 2026-10-19

### Whiff detection

- Replace the heuristic whiff detector with a learned classifier
  (`whiff-gbt-v2`) over each player's closest approaches to the ball
  ([#295](https://github.com/rlrml/subtr-actor/pull/295)). Clean whiffs and
  disrupted attempts are now separate event kinds and counts
  (`whiff_count`, `disrupted_attempt_count`); the detector no longer emits
  `BeatenToBall` whiffs.
- Count `BeatenToBallCalculator` events in `WhiffStats.beaten_to_ball_count`,
  which had stayed at 0 ([#291](https://github.com/rlrml/subtr-actor/pull/291)).
- Add the offline labeling, training, and evaluation pipeline under
  `scripts/whiff_model`, including Rocket Sense review-campaign playlists and
  scoring ([#296](https://github.com/rlrml/subtr-actor/pull/296)).

### Hardening

- Rust core: fix replay sampling stalls, actor lifecycle and ID reuse,
  ndarray shape/window errors, float ordering, counter overflow, interpolation
  NaNs, and debug-helper panics
  ([#292](https://github.com/rlrml/subtr-actor/pull/292)).
- Bindings: Python requires 3.9+, declares numpy, and ships abi3 wheels and
  type stubs; WASM bindings return plain objects; BakkesMod FFI no longer
  aborts Rocket League on Rust panics
  ([#293](https://github.com/rlrml/subtr-actor/pull/293)).
- JS players: fix overlapping replay loads, leaked listeners and effect pools,
  seek/interpolation guards, and unbounded playlist caches
  ([#294](https://github.com/rlrml/subtr-actor/pull/294)).
- Update the Rust toolchain to 1.99.1 and dependencies within their supported
  ranges ([#290](https://github.com/rlrml/subtr-actor/pull/290)).
- **Breaking for direct boxcars users:** update boxcars to 0.13. `boxcars`
  types appear in the public API (`ReplayProcessor::new(&boxcars::Replay)`),
  so consumers must move to boxcars 0.13 too; `RemoteId` is now
  `#[non_exhaustive]`.

## v1.4.0 - 2026-10-02

- Resolve `ReplicatedStateName` through each replay's name table instead of
  assuming fixed state indices
  ([#288](https://github.com/rlrml/subtr-actor/pull/288)). Replays where index
  67 is `Active` previously collapsed live play to about one second, emptying
  positioning, movement, boost, and kickoff stats. Other replays now also
  exclude pre-match `Countdown` frames from live play.
- Stats frame `game_state` now carries canonical codes
  (`GAME_STATE_KICKOFF_COUNTDOWN`, `GAME_STATE_GOAL_SCORED_REPLAY`, now public)
  or `None`, not the raw name-table index. The raw value is still available via
  `get_replicated_state_name` and the ndarray/replay-data exports.
- The replay player's pre-kickoff timeline compaction no longer assumes the
  `Active` state is index 54.

## v1.3.1 - 2026-09-30

- Keep boxcars in the supported `0.12` series after adding Season 24 and
  `HonorDuelChallenge` support in v1.3.0, fixing fresh consumer builds reported
  in [#285](https://github.com/rlrml/subtr-actor/issues/285).
- Bound other pre-1.0 dependencies to their supported minor series so future
  breaking minor releases require an explicit compatibility update.

## v1.3.0 - 2026-09-30

### Stats & replay analysis

- Add opt-in expected-goals analysis with trained pre-contact scoring
  probabilities, causal history, incident aggregation, and live threat display.
- Add beaten-to-ball detection and event output.
- Detect speed flips across the full airborne arc, credit multiple flip resets,
  and improve mechanic-goal attribution, whiff resolution, and kickoff team stats.
- Support Season 24 replays.

### Live capture & replay tooling

- Add owned live-frame models, a live wire protocol, WebSocket broadcasting, and
  a live consumer with real-time timeline events.
- Add the BakkesMod StateExportPlugin and its Rust engine.
- Give timeline events lifecycle tracking, stable identifiers, and per-node
  projection, and streamline analysis graph traversal.
- Add event-rate auditing, review-playlist generation, and single-key event
  labeling to the stats player.

### Replay player & maintenance

- Add the replay-player favicon and expose it at the repository root.
- Fix conflicting SVG colors so mobile icon renderers use the same dark panels
  as desktop browsers.
- Fix timeline graph aspect ratios and show incremental stats-snapshot progress.
- Update Rust tooling, generated bindings, and event-definition documentation.
- Synchronize Rust, Python, JavaScript, README, and lockfile release metadata at
  `1.3.0`.

## v1.2.0 - 2026-07-09

### Training packs & BakkesMod capture

- Add the `subtr-actor-training` crate for Rocket League `.tem` training-pack
  parsing and editing, plus a `training_pack` CLI in `subtr-actor-tools`.
- Expose training packs through the WASM bindings and `@rlrml/player`, including
  replay-frame capture support and typed serialized-archetype editing.
- Add BakkesMod `TemRecorderPlugin` and complete the ReplayToTraining plugin
  with typed archetypes, capture modes, team mirroring, target saves, autosave,
  pack-type synchronization, and capture-mode validation.
- Move both BakkesMod plugins under `bakkesmod/{subtr-actor,replay-to-training}`
  and bump the replay-to-training plugin metadata to `0.2.0`.

### Stats & replay analysis

- Improve loose/team possession, player-possession gating, flick direction
  classification, wall-aerial wall detection, flip-reset detection, backboard
  double-tap detection, and air-dribble episode handling.
- Add replay activity summaries to stats timeline output and expose them through
  JS timeline parts.
- Add momentum capture for replay-to-training exports, warn when car momentum is
  mostly unrepresentable, and make the warning thresholds configurable.

### Replay player & stats-player UI

- Add the replay-frame training capture core to `@rlrml/player`.
- Add the training-pack capture window to `@rlrml/stats-player` and mark it as
  web-player-only in plugin source checks.
- Add a static replay scene module to the player package.

### CI / release / tooling

- Ensure node-target WASM builds exist before JavaScript tests.
- Lint every Rust workspace member with `cargo clippy --workspace`.
- Refresh Rust, Python, JavaScript, README, package-lock, and Cargo release
  metadata to `1.2.0`.

## v1.1.0 - 2026-06-23

### Stats & event model

- Add richer dodge, speed-flip, flip-reset, kickoff, touch-contact, ball-third,
  boost-pad-zone, shot-projection, shadow-defense, and possession metrics across
  the stats timeline.
- Improve flick, half-flip, kickoff support, one-timer, high-aerial goal-tag,
  shot/save, post-kickoff goal, fifty-fifty, demolition, boost-pickup, and
  flip-reset detection accuracy with additional replay-backed regressions.
- Introduce Rust-authoritative event scope and lane fan-out metadata so
  stats-player timelines derive lanes from typed event payloads and timing.

### Replay player & stats-player UI

- Replace the player package with the high-fidelity viewer, including captured
  replay camera/vehicle playback, goal explosions, follow/possession cameras,
  player ball-cam mode, team boost HUDs, touch classification rings, improved
  boost/nameplate visuals, and mobile-friendly bottom-docked stat windows.
- Add stats-player tools for emitted-event discovery, missed-event capture,
  kickoff overview, BakkesMod kickoff config mirroring, static player image
  capture, and solid hitbox rendering.
- Fix player asset paths, goal-explosion lifecycle, replay player swaps,
  interpolation across demos/kickoffs, Pages builds, and small-viewport HUD
  layout.

### Python / JS bindings & API

- Regenerate TypeScript bindings and event-definition documentation for the new
  timeline events, categories, generated stat definitions, and propagated Rust
  doc comments.
- Keep JavaScript, Python, README, package-lock, and Cargo release metadata in
  sync at `1.1.0`.

### CI / release / tooling

- Add the `just check` preflight gate, README generation checks, package
  version-sync checks, JS Pages/Nix fixes, release-build cargo fetch hardening,
  and a replay-directory parse-sweep harness.
- Modernize README and crate docs, add a static event-definition reference page,
  and document flick launch impulse handling.

## v1.0.2 - 2026-06-13

### JavaScript packages

- Publish `@rlrml/viewer` alongside `@rlrml/player`, `@rlrml/subtr-actor`, and
  `@rlrml/stats-player` so stats-player installs include every externalized
  package used by its bundled viewer runtime.
- Supersede the incomplete `v1.0.1` JavaScript release attempt, which failed
  before any npm packages were published.

## v1.0.1 - 2026-06-13

### Replay player

- Publish a final `@rlrml/player` patch release with Ballcam-style smoothing:
  velocity-based sample correction during replay normalization and a smoother
  attached ball-cam path that blends car-cam and ball-cam poses directly.
- Add normalization and replay-load options to disable or tune motion smoothing
  for consumers that need exact raw sample inspection.

### Viewer

- Improve high-fidelity viewer parity with Ballcam by matching server-compiled
  replay motion smoothing, defaulting renderer interpolation to linear, and
  removing the extra final camera low-pass that made ball cam chase the target.

## v1.0.0 - 2026-06-11

This is the first stable release. It restructures the entire stats-timeline
output schema, so essentially every downstream consumer of timeline events must
migrate. See the breaking changes below before upgrading.

### Breaking changes

- Restructure stats-timeline output into a unified event-envelope schema. Every
  timeline stream now emits a common `Event` envelope (`EventMeta`,
  `EventPayload`, `EventProperty`, `EventTiming`); the old `StatsEvent*` types
  (`StatsEventProperty`, `StatsEventPropertyValue`, `StatsEventTiming`,
  `StatsTimelineTagEvent`) are removed. Consumers reading the previous
  per-stream event shapes must migrate to the envelope.
- Dissolve the `boost_pickup_both` / `boost_pickup_ghost` / `boost_pickup_missed`
  event-variant split: all boost pickups now surface under a single
  `boost_pickup` review key. Corroboration provenance is still available as the
  pickup payload's `detection` field (`both` | `inferred_only` | `reported_only`).
- Rename the `pressure` (ball-half) stat to `ball_half` across the Rust
  pipeline, stat-module/stream/`event_type` keys, the `EventPayload::Pressure`
  variant, the config key, and the stats-player bindings. `territorial_pressure`
  and `sustained_pressure_goal` are unaffected.
- Consolidate flip-reset events onto a single `dodge_reset` event with a `used`
  field. The `confirmed_flip_reset`, `flip_reset_followup_dodge`, and
  `post_wall_dodge` event kinds, plus the redundant `dodge_refreshed` /
  `on_ball_events` stream, are removed from the catalog. A flip reset is now
  `dodge_reset` with `on_ball`; a converted one is `on_ball && used`.
- Redesign positioning stats into coalesced event facets plus a whole-match
  distance summary. Categorical facets (activity, possession, field-zone,
  ball-depth, teammate-role, ball-proximity) now emit one state-change span per
  transition instead of one event per frame; possession becomes its own
  `PositioningPossessionEvent`; the per-frame distance event is removed and
  replaced by a per-player `ReplayStatsPositioningSummary` shipped once at the
  timeline top level.
- Fold touch movement into touch events and split rotation state into derived
  `PlayerStateSpan` event streams, replacing the previous per-frame
  movement/rotation event emission.
- Stop treating goal context as an event category. The per-player goal-context
  timeline event is removed; goal tags now attach to goal-context events
  directly, and boost/possession/low-level-interaction/movement events are
  reclassified under the `Other` category.
- Redesign kickoff `win_strength` from a `ball_y`-based ratio into a
  velocity-projected half-field fraction (ball projected 0.5s forward), changing
  both the outcome sign and the strength banding.

### Stats & event model

- Give confirmed touches a stable `touch_id` identity, and tag touch events with
  rotation role, play depth, and classified touch intention (with first-touch
  marking).
- Add a `KickoffAdvantage` (formerly "settlement") verdict that resolves who a
  kickoff ended up being good for once play settled, independent of the opening
  exchange; add kickoff classification metadata, kickoff goal tagging gated on
  possession chain and field position, live-action-start timing, first-touch
  ball position, and taker-relative ball direction.
- Credit the losing challenger on contested 50/50 kickoff touches.
- Add enriched `player_possession` span events (per-span touch counts with
  aerial/wall classification, ball advance/retreat, carry/air-dribble time,
  start/end thirds) and a `controlled_play` stat surfaced as a labeled span
  stream with `sustained_control` labeling.
- Add goal tags for flip-into-ball, bump, demo, and sustained-pressure goals;
  carry mechanic-flavor details and scorer/performer attribution on goal tags;
  carry ball velocity forward for goal speed at the explosion frame.
- Detect boost-through and sloppier speed flips; model flip impulses as dodge
  events; tighten and reject surface-interrupted/grounded double taps; tag
  reverse-flick rotation handedness; track flip-reset time-to-use with per-reset
  outcomes.
- Add `pressure_duration_before_goal` to goal context and team
  closest-to-ball positioning stats.
- Introduce a uniform in-flight event lifecycle (`InFlightLedger` /
  `KeyedInFlightLedger`) backing the projected calculators, an auto-registered
  event-definition registry mirrored into the TS viewer catalog, and a span
  policy for timeline streams emitting spans on state changes.

### Rust core / replay processing

- Move boxcars off the patched fork to crates.io `0.11.3`, mapping the June 2026
  `PickupTimer` (item respawn) and `PRI` name-anonymization attributes so
  Rumble-family and privacy-flagged replays parse instead of failing the whole
  network decode.
- Recognize the World Cup ball archetype and replace the `BALL_TYPES` whitelist
  with prefix-only matching so ball archetypes from new/limited-time modes are
  picked up automatically.
- Derive competitive season from the replay date, modeled as
  `ReplaySeason { era, number }` with a canonical `code()` (e.g. `f21`/`s14`);
  adds S22/S23 and corrects several season dates.
- Expose replay game-type metadata and possession-player metadata; default
  missing replay metadata during export; clean player names derived from remote
  ids when no in-game name exists.
- Add `ReplayClip` for trimming replays to testable windows; keep
  replay-timeline time canonical; use car hitboxes (canonical body-hitbox
  mapping) for touch attribution and bump proximity.

### Replay player & stats-player UI

- Smooth attach-camera and car motion with velocity-based interpolation.
- Centralize boost `0-255 → 0-100` conversion in `@rlrml/player`, exposed as a
  dependency-free `@rlrml/player/boost-units` subpath used for boost-meter
  rendering.
- Count `player_possession` and `controlled_play` spans in the viewer; add
  enriched playlist/timeline labels (field half/zone/role, span durations,
  player names) for generic stats streams; color the touch overlay by intention
  or hit strength.
- Add a `postMessage` hook to activate a review clip from an embedding page;
  bound events-review preload/scrolling; fix dense-timeline and general playback
  performance; add shot save metadata/charting.

### Python / JS bindings & API

- Expose the modern stats APIs in Python.
- Regenerate ts-rs bindings throughout for the new event envelope, renamed
  `ball_half`, consolidated rotation/positioning/dodge-reset streams,
  season/game-type metadata, and the auto-registered event-definition catalog.

### CI / release / tooling

- Add `js-wasm-pkg` / `js-player-pkg` Nix npm package outputs and single-source
  crate pins via hash-free git dep fetching; pin esbuild/`outputHashes` to fix
  GitHub Pages and Nix sandbox builds.
- Speed up the Rust test suite and gate slow replay-backed stats-timeline tests
  behind `#[ignore]`.
- Retry/fallback `wasm-pack` installation in CI; add BakkesMod product-dump
  hitbox data and keep the BakkesMod ABI in sync with the stats-timeline schema
  changes.
- Normalize tool player IDs and migrate the ballchasing conversion tool onto the
  renamed positioning stats.
- Refresh Rust, Python, and JavaScript release metadata to `1.0.0`.

## v0.12.0 - 2026-05-28

- Add stats-player event count derivation so timeline event totals can be
  searched, displayed, and compared alongside other stat snapshots.
- Tag dodge-contact touches through the Rust replay output, stats timeline, and
  player overlays so dodge-assisted fifty-fifties and touch events carry their
  contact context.
- Publish the JavaScript bindings, replay player, and stats player under the
  `@rlrml` npm scope, with docs and package wiring updated for the scoped
  package names.
- Fix GitHub Pages builds across the Nix and non-Nix CI paths.
- Refresh Rust, Python, and JavaScript release metadata to `0.12.0`.

## v0.11.0 - 2026-05-26

- Add territorial pressure stats to the Rust timeline, serialized stats output,
  and stats-player generated bindings.
- Track first-man stint counts plus average and longest stint duration in
  rotation stats.
- Require normal flicks to have sustained near/on-car setup immediately before
  the dodge, and label flip resets only when the acquired reset is followed by a
  dodge-assisted ball hit.
- Hide live playback bookkeeping fields from the stats-player stat registry.

## v0.10.0 - 2026-05-26

- Add a BakkesMod plugin pipeline that feeds live Rocket League state through
  the shared subtr-actor analysis graph and exposes timeline mechanics in-game.
- Add replay-backed annotation playback for Rocket League replay viewing through
  the normal replay processing path.
- Add Linux-based BakkesMod DLL builds, artifact verification, and CI coverage
  for the plugin and Rust C ABI.
- Introduce the shared processor view surface used by both replay processing and
  live BakkesMod samples.
- Refresh Rust, Python, and JavaScript release metadata to `0.10.0`.

## v0.9.2 - 2026-05-26

- Remove the broken Linux aarch64 cross-wheel job from Python releases so PyPI
  publishing is not blocked after moving away from the third-party action wrapper.
- Keep the GitHub release workflow green when GitHub rejects the default Actions
  token with the transient account-suspended response.
- Refresh Rust, Python, and JavaScript release metadata to `0.9.2`.

## v0.9.1 - 2026-05-26

- Treat demolition timeline events as authoritative in the replay player so
  demoed cars, boost trails, boost meters, and attached cameras disappear during
  the respawn window even when replay frames still contain stale player samples.
- Keep boost removed by demolitions from counting as boost usage while still
  accounting for the later demo respawn boost grant.
- Serve mechanics review playlists through the stats player and route the
  GitHub Pages `/review/` build to that shared app.
- Use unauthenticated public git fetches for GitHub Actions checkout steps so
  CI and release jobs are not blocked when the default Actions token cannot
  fetch the public repository.
- Remove Rust cache action setup from CI to keep jobs moving when third-party
  action archive downloads fail.
- Build Python wheels and publish artifacts with direct `maturin` and `uv`
  commands instead of release helper actions.
- Refresh Rust, Python, and JavaScript release metadata to `0.9.1`.

## v0.8.16 - 2026-05-26

- Treat demolition timeline events as authoritative in the replay player so
  demoed cars, boost trails, boost meters, and attached cameras disappear during
  the respawn window even when replay frames still contain stale player samples.
- Keep boost removed by demolitions from counting as boost usage while still
  accounting for the later demo respawn boost grant.
- Include passing-goal tags in legacy stats timeline conversion so sampled
  timeline collectors agree with the direct event timeline.
- Serve mechanics review playlists through the stats player and route the
  GitHub Pages `/review/` build to that shared app.
- Refresh Rust, Python, and JavaScript release metadata to `0.8.16`.

## v0.8.15 - 2026-05-26

- Convert stats timeline output to the event-backed transfer path.
- Project rush, whiff, and labeled stat observations through the timeline
  snapshot derivation pipeline.
- Keep lazy stat derivation out of replay load progress reporting.
- Refresh Rust, Python, and JavaScript release metadata to `0.8.15`.

## v0.8.14 - 2026-05-26

- Consolidate mechanic timeline sources so event windows include all configured
  mechanics while avoiding duplicate timeline spans.
- Ignore center detections that later resolve as shots or goals.
- Require initiator slowdown before crediting inferred bump events.
- Refresh Rust, Python, and JavaScript release metadata to `0.8.14`.

## v0.8.13 - 2026-05-26

- Smoothly interpolate replay ball and car rotations between frames.
- Resolve mechanics-review absolute replay paths against remote manifest origins
  when hosted review bundles point at non-local assets.
- Throttle stats-player snapshot UI updates during playback.
- Refresh Rust, Python, and JavaScript release metadata to `0.8.13`.

## v0.8.12 - 2026-05-26

- Add a dedicated replay-loading window to the mechanics review player.
- Show active, pending, loaded, and failed replay preload state outside the main
  mechanics review playlist.
- Refresh Rust, Python, and JavaScript release metadata to `0.8.12`.

## v0.8.11 - 2026-05-26

- Improve wall-to-air setup detection for air-based mechanics.
- Refresh dependency locks for the current Rust and JavaScript dependency set.
- Format the timeline marker test so the player package CI style check passes.
- Refresh Rust, Python, and JavaScript release metadata to `0.8.11`.

## v0.8.10 - 2026-05-25

- Suppress bump stats around contested fifty-fifties to reduce false positive
  bump attribution.
- Require dodge setup evidence for half-volley classification.
- Refine stats-player timeline event markers.
- Deduplicate replay fixtures and update tests/docs to use the canonical
  replay-format assets.
- Format the replay URL test so the player package CI style check passes.
- Refresh Rust, Python, and JavaScript release metadata to `0.8.10`.

## v0.8.9 - 2026-05-25

- Remove the manually refreshed GitHub Pages npm dependency hash by deriving
  Pages build dependencies from the stats-player `package-lock.json`.
- Read the Nix JavaScript package versions from the Cargo workspace version so
  release bumps do not leave Pages package metadata stale.
- Refresh Rust, Python, and JavaScript release metadata to `0.8.9`.

## v0.8.8 - 2026-05-25

- Move the compact stats evaluation scoreboard into the same top HUD row as the
  player boost chips, centered between blue and orange.
- Reserve center spacing in the player HUD so the score does not overlap the
  player chips.
- Refresh Rust, Python, and JavaScript release metadata to `0.8.8`.

## v0.8.7 - 2026-05-25

- Simplify the stats evaluation player scoreboard into a compact game score
  strip with team player names on either side.
- Remove the per-player stat columns from the scoreboard overlay to avoid
  overflow and keep detailed player stats in the existing stats windows.
- Refresh Rust, Python, and JavaScript release metadata to `0.8.7`.

## v0.8.6 - 2026-05-25

- Refresh release metadata after the playlist clip seek clamping and Rust
  clippy fixes landed on `master`.
- Refresh Rust, Python, and JavaScript release metadata to `0.8.6`.

## v0.8.5 - 2026-05-25

- Clamp direct replay seeks and state updates against raw replay duration instead
  of skip-filtered playback end time, so clipped playlist items can seek to late
  replay ranges even when skip ranges exist.
- Keep the dedicated mechanic review player from inheriting kickoff skipping.
- Refresh Rust, Python, and JavaScript release metadata to `0.8.5`.

## v0.8.4 - 2026-05-25

- Add the stats evaluation scoreboard to the review UI.
- Add replay binding output for the stats player so replay review flows can use
  the generated package artifacts.
- Distinguish beaten-to-ball whiff attempts in stat event output.
- Tighten mechanic classification by requiring forward dodge acceleration for
  speed flips and presenting dodge refreshes separately from flip resets.
- Hide verbose goal-tag evidence in the stats report by default.
- Fix the GitHub Pages Nix build by refreshing the stats-player npm dependency
  hash after the generated stats-player bindings update.
- Keep the stats-player package smoke install fixture in sync with new timeline
  config fields and wall aerial event collections.
- Refresh Rust, Python, and JavaScript release metadata to `0.8.4`.

## v0.8.3 - 2026-05-25

- Keep mechanics review clips from inheriting kickoff skipping, so kickoff-adjacent
  clip preroll does not jump past the event or stop at the clip boundary.
- Add player-package coverage for playlist clip time bounds, frame bounds, and
  invalid backwards clips.
- Refresh Rust, Python, and JavaScript release metadata to `0.8.3`.

## v0.8.2 - 2026-05-25

- Make mechanics review clip selection start playback immediately after loading
  and avoid re-enforcing the end boundary once the clip is already paused.
- Show clip timing, event timing, preroll, and postroll details in the mechanics
  review panel.
- Add lead-in behavior when cueing timeline events and default noisy event
  playlist sources off.
- Add counter-attack, wall-aerial, and double-tap goal event coverage.
- Fix bot-player handling in replay data exports.
- Fix stats report scrolling inside the review page shell.
- Refresh Rust, Python, and JavaScript release metadata to `0.8.2`.

## v0.8.1 - 2026-05-25

- Fix the GitHub Pages Nix build by refreshing the stats-player Pages package
  metadata and npm dependency hash after the `0.8.0` release.
- Refresh Rust, Python, and JavaScript release metadata to `0.8.1`.

## v0.8.0 - 2026-05-25

- Add a reusable replay review shell to the stats player package with full-page
  Stats and Viewer modes, shared replay bundle loading, and provider-based data
  injection for hosted review flows.
- Move the GitHub Pages stats report into `subtr-actor-stats-player` as a
  reusable `mountStatsReport` surface and make the Pages app a thin review-shell
  host.
- Make goal `Watch` actions switch into the in-page viewer when the report is
  mounted inside the review shell, while preserving standalone report links.
- Refresh Rust, Python, and JavaScript release metadata to `0.8.0`.

## v0.7.13 - 2026-05-25

- Add a stats evaluation player event playlist window with filter controls,
  automatic timeline following, and per-player event colors.
- Expand the stats player events window with lane-separated event sources,
  timeline lane label tooltips, and pass-origin classification.
- Expand touch stats with wall-touch counts and surface-labeled touch
  breakdowns across Rust exports and the stats evaluation player.
- Track dodge state for touch counts.
- Tighten air-dribble detection by separating air-dribble policy from ball carry
  handling and lowering the minimum detected duration.
- Move tools CLI parsing to `clap` and speed up CI replay fixture checks.
- Add touch surface confidence documentation and keep player entrypoint
  formatting lint-clean.
- Refresh Rust, Python, and JavaScript release metadata to `0.7.13`.

## v0.7.12 - 2026-05-25

- Add replay preload state tracking to playlist replay caches and expose queued,
  loading, loaded, and failed replay sources to JavaScript player consumers.
- Show mechanics-review replay preload details in both the standalone review
  player and the stats evaluation player's mechanics review window.
- Refresh Rust, Python, and JavaScript release metadata to `0.7.12`.

## v0.7.11 - 2026-05-24

- Add optional playlist manifest pagination metadata and preserve it through
  the JavaScript replay-player manifest parser and stats review player.
- Refresh Rust, Python, and JavaScript release metadata to `0.7.11`.

## v0.7.10 - 2026-05-24

- Emit consecutive same-player touch candidates without the previous short
  cooldown, preserving rapid touch-state changes for downstream stats.
- Fix own-half goal tagging so team orientation is applied from the scoring
  team perspective.
- Refresh Rust, Python, and JavaScript release metadata to `0.7.10`.

## v0.7.9 - 2026-05-24

- Improve speed-flip detection.
- Update touch-state behavior for downstream mechanics and touch stats.
- Fix the GitHub Pages Nix metadata carried forward from the `0.7.8` release.
- Refresh Rust, Python, and JavaScript release metadata to `0.7.9`.

## v0.7.8 - 2026-05-24

- Collapse the separate dribble-touch bucket into `touch.control_touch_count`
  so controlled ground carries and airborne control touches share one metric.
- Refresh Rust, Python, and JavaScript release metadata to `0.7.8`.

## v0.7.7 - 2026-05-24

- Add inferred bump, rotation, half-volley, goal-tag, goal air-time, and air
  dribble stat coverage, including richer goal watch actions and mechanic
  review decisions in the stats views.
- Add shot metadata to shot stat timeline events and preserve the matching
  JavaScript stats-player normalization.
- Improve stats-player analysis graph rendering and color player charts by
  team.
- Restore CI release metadata and stats timeline fixtures, and refresh the
  GitHub Pages Nix npm dependency hash.
- Refresh Rust, Python, and JavaScript release metadata to `0.7.7`.

## v0.7.6 - 2026-05-23

- Keep demoed players understandable in the replay player by hiding absent car
  meshes while showing a short-lived demo respawn indicator at the victim
  location.
- Mark carried player frame gaps as not present during JavaScript replay
  normalization and include demo victim locations in timeline events.
- Refresh Rust, Python, and JavaScript release metadata to `0.7.6`.

## v0.7.5 - 2026-05-23

- Use the stats `TouchState` attribution stream for goal context, pass,
  backboard-bounce, and double-tap analysis instead of older raw team-touch
  events, fixing stale scorer-touch context on post-EAC replays.
- Prevent stale credited scorer touches from producing own-half goal tags.
- Refresh Rust, Python, and JavaScript release metadata to `0.7.5`.

## v0.7.4 - 2026-05-22

- Add a Goals tab to the stats report page that summarizes goal metadata,
  goal-tag counts, scorer/timing context, tag evidence, and lead-up player
  state from the stats timeline.
- Refresh Rust, Python, and JavaScript release metadata to `0.7.4`.

## v0.7.3 - 2026-05-22

- Fix the stats-player packed-package smoke test fixture so it includes the
  current stats timeline config and event buckets.
- Refresh Rust, Python, and JavaScript release metadata to `0.7.3`.

## v0.7.2 - 2026-05-22

- Keep JavaScript release builds green when npm credentials are unavailable by
  still building and smoke-testing packages while skipping publish steps with an
  explicit warning.
- Make the GitHub Pages Nix build tolerate transient binary-cache substitute
  download failures by allowing source fallback.
- Refresh Rust, Python, and JavaScript release metadata to `0.7.2`.

## v0.7.1 - 2026-05-22

- Fix CI on Rust 1.95 by simplifying the whiff-attempt boolean expression that
  clippy now flags as nonminimal.
- Refresh Rust, Python, and JavaScript release metadata to `0.7.1`.

## v0.7.0 - 2026-05-22

- Add stats report page improvements, including grouped team/player views,
  overview pressure bars, and clearer boost tank colors.
- Add goal lead-up context stats, flick stats, ball-advancement touch stats,
  wavedash stats, air-dribble stats, goal tags, one-timer and pass stats, and
  half-flip detection across Rust exports and the stats player.
- Add mechanic review playlist generation/playback support plus mechanics and
  goal overview windows in the stats player.
- Improve replay loading progress ordering and keep stats snapshot conversion
  aligned with graph-backed air-dribble timeline snapshots.
- Refresh Rust, Python, and JavaScript release metadata to `0.7.0`.

## v0.6.6 - 2026-05-13

- Keep old replay player cars visible through bounded gaps in exported player
  frame data by preserving bootstrapped player/car mappings and sleeping player
  positions, then carrying normalized player samples across short unavailable
  spans.
- Add whiff timeline visualization support in the stats player.
- Refresh Rust, Python, and JavaScript release metadata to `0.6.6`.

## v0.6.5 - 2026-05-13

- Disable `wasm-opt` for JavaScript WASM release builds to avoid CI runtime
  failures when initializing the generated externref table.
- Fix the packed stats-player smoke test fixture to include `whiff` timeline
  events.
- Refresh Rust, Python, and JavaScript release metadata to `0.6.5`.

## v0.6.4 - 2026-05-13

- Fix JavaScript CI and release builds by using the installed `wasm-pack`
  binary and installing Binaryen for `wasm-opt`.
- Refresh the GitHub Pages Nix package metadata and npm dependency hash for
  the current release.
- Refresh Rust, Python, and JavaScript release metadata to `0.6.4`.

## v0.6.3 - 2026-05-13

- Fix older replay player substitution handling so late reservation and
  party-leader mappings update player rosters, stats timeline metadata, and
  Ballchasing comparison output instead of leaving placeholder cars at midfield.
- Add a 2016 Ballchasing replay fixture and regression coverage for old replay
  substitutions and PlayStation-style player identity collisions.
- Document the legacy player-identity compatibility behavior discovered from
  the old replay investigation.
- Refresh Rust, Python, and JavaScript release metadata to `0.6.3`.

## v0.6.2 - 2026-05-10

- Improve stats timeline bundle performance by building typed stats timeline
  data directly in the WASM replay bundle.
- Keep player replay normalization from forcing extra progress-yield work.
- Reduce stats timeline payload size by omitting zero-valued labeled timeline
  buckets while preserving semantic comparisons in Rust coverage.
- Make the web package build repeatable and address CI clippy, Pages build, and
  sparse-breakdown test failures from the release candidate path.
- Refresh Rust, Python, and JavaScript release metadata to `0.6.2`.

## v0.6.1 - 2026-05-10

- Add shareable stats player URL configuration.
- Move boost pickup filters into the stats-player window controls and allow
  stat selection before a replay is loaded.
- Refine player and stats-player controls, including the launcher menu,
  compact timeline controls, visualization controls, and boost pad glow assets.
- Stop emitting stale or ghost boost pickup events.
- Rename positioning role badges to depth and remove Rush timeline event
  markers.
- Require release metadata checks to verify that the current version has a
  matching changelog entry before release automation runs.
- Add the 2025 RLCS Worlds grand final Team Falcons vs NRG game 5 replay and
  Ballchasing metadata as a comparison fixture.
- Refresh Rust, Python, and JavaScript release metadata to `0.6.1`.

## v0.6.0 - 2026-05-09

- Rework the stats evaluation player into a compact movable-window UI with
  cleaner overlay controls, grouped timeline effect toggles, editable stats
  windows during playback, and literal-token stat picker search.
- Add configurable follow camera behavior and a reusable canvas recording
  plugin for replay viewport capture.
- Improve boost pickup analysis and visualization, including corrected counts
  near final goals, filterable boost pickup count animation, and visible
  skipped timeline ranges.
- Report progress while building stats snapshots.
- Refresh Rust, Python, and JavaScript release metadata to `0.6.0`.

## v0.5.3 - 2026-05-08

- Fix the stats evaluation player npm smoke-install fixture so it includes the
  required `boost_pickups` stats event bucket.
- Refresh Rust, Python, and JavaScript release metadata to `0.5.3`.

## v0.5.2 - 2026-05-08

- Fix the Nix-powered GitHub Pages build metadata for the stats evaluation
  player after the package lockfile version refresh.
- Refresh Rust, Python, and JavaScript release metadata to `0.5.2`.

## v0.5.1 - 2026-05-08

- Improve the stats evaluation player replay-loading modal with more granular,
  callback-backed progress phases for stats construction, serialization,
  decoding, and replay-model normalization.
- Refresh Rust, Python, and JavaScript release metadata to `0.5.1`.

## v0.5.0 - 2026-04-29

- Relax Cargo dependency version bounds so downstream builds can pick up newer
  `boxcars` releases with EAC replay-format support.
- Add April 2026 post-EAC Ballchasing replay fixtures across duel, doubles,
  standard, and private matches.
- Add post-EAC regression coverage for parsing, structured replay data, ndarray
  features, aggregate stats, typed and dynamic stats timelines, JSON
  serialization, and motion plausibility.

## v0.4.0 - 2026-04-25

- Fix legacy replay rigid-body normalization across position, velocity, and
  rotation format boundaries, with fixture-backed replay-format documentation.
- Add replay plausibility probes and regression coverage for historical replay
  interpretation.
- Flatten checked-in replay fixture assets and add viewer links for visual
  inspection through the GitHub Pages stats player.
- Add URL preloading to the stats player, including readable `replayUrl=`
  links and compressed `r=` replay URL links.
- Improve stats replay loading progress and fixture handling in the viewer.
- Refresh Rust, Python, and JavaScript release metadata to `0.4.0`.

## v0.3.1 - 2026-03-20

- Add backboard hit and double-tap stats to the stats pipeline and player UI.
- Detect speed flips outside kickoff windows and reset speed-flip reducer state
  outside live play.
- Fix stats-player positioning metrics so they derive from accumulated stats.
- Make JavaScript WASM package preparation idempotent and install Node.js in
  GitHub Actions.
- Refresh Rust, Python, and JavaScript release metadata to `0.3.1`.

## v0.3.0 - 2026-03-19

- Add musty flick, speed flip, Rush event, positioning range, and half-control
  stats and timeline visualizations.
- Unify shared stats summary cards and split large player and stats-player
  modules for maintainability.
- Bundle replay-loading progress with stats data and cache timeline projections
  and stat renders for faster stats-player updates.
- Fix kickoff boost average gating, initial boost state initialization, and
  replay-start timeline control placement.
- Move WASM builds to npm-managed `wasm-pack` and refresh release metadata to
  `0.3.0`.

## v0.2.3 - 2026-03-19

- Fix PyPI wheel builds by keeping the `reqwest` and `ring` dependency chain
  out of the Python binding build unless the Ballchasing comparison CLI is
  explicitly enabled.
- Refresh Rust, Python, and JavaScript release metadata to `0.2.3`.

## v0.2.2 - 2026-03-19

- Rename the npm stats viewer package to `subtr-actor-stats-player`.
- Refresh the Pages build metadata after the stats player lockfile update.
- Refresh release metadata to `0.2.2`.

## v0.2.1 - 2026-03-19

- Refactor the stats player into reusable scaffolding, templates, and module
  builders to make the package easier to extend and maintain.
- Fix time-in-zone colors so player-relative lanes render correctly.
- Refresh release metadata to `0.2.1`.

## v0.2.0 - 2026-03-19

- Package `subtr-actor-stats-player` as a publishable npm library
  with a reusable mount API, package metadata, smoke-install checks, and
  README/license assets.
- Wire the new stats player package into CI, npm release automation, and release
  version checks.
- Refresh release metadata to `0.2.0`.

## v0.1.17 - 2026-03-10

- Fix demolition extraction when same-frame replay cleanup clears a car's
  `Engine.Pawn:PlayerReplicationInfo` link to `ActorId(-1)`.
- Continue collecting demolitions from raw frame updates when same-frame actor
  deletion prevents the demolish attribute from entering modeled actor state.
- Fix the `car_to_player` mapping used during demolish resolution so it remains
  keyed by car actor ID rather than player actor ID.
- Preserve the victim's last known rigid body location for same-frame deletions
  instead of falling back to origin.
- Add `assets/replay-format-2026-01-14-v868-32-net10-demolish-extended.replay` and a regression test
  that asserts it yields 10 demolition events.

## v0.1.16 - 2026-03-09

- Switch the WASM build target from `bundler` to `web`.
- Rewrite the README.
- Harden release version checks in CI.

## v0.1.15 - 2026-03-06

- Fix WASM `get_replay_frames_data` alignment to match Python bindings.
- Clarify boost units and add percent conversion helpers.
- Add and then harden the auto-release workflow.

## v0.1.14 - 2026-03-05

- Add a crates.io release workflow.

## v0.1.13 - 2026-03-05

- Add PyPI and npm badges.
- Set explicit interpreters for aarch64 wheel builds.

## v0.1.12 - 2026-03-05

- Add typed ndarray export support while preserving `f32` defaults.
- Support both `DemolishFx` and `DemolishExtended` demolition formats.
- Add `car_to_player` for O(1) car-to-player lookups.
- Add multi-collector replay processing and helper methods for player names.
- Make processor helper methods and macros public.
- Improve debug logging and release workflows for Python and JavaScript.
- Fix `BallHasBeenHit` always returning `1` in `NDArrayCollector`.

## v0.1.11 - 2026-01-31

- Add comprehensive replay processing tests and replay fixtures from `boxcars`.
- Add game state feature adders for kickoff detection.
- Bump `boxcars` to `0.10.10` for `ViralItemActor_TA` support.
- Update Python bindings for `pyo3 0.27`.
- Add monorepo dependency management for bindings.

## v0.1.10 / v0.1.9 - 2025-09-09

- Add Python package build and publish scripts.
- Replace the old publish shell script with a `justfile` workflow.
- Fix Python binding build issues and publishing authentication details.
- Update Python bindings and tests.

## v0.1.8 - 2025-07-15

- Add WASM bindings and a JavaScript package/example flow.
- Import Python bindings into the monorepo.
- Add quaternion feature adders and a frame-rate parameter to replay frame data.
- Improve replay data docstrings, examples, doctests, and binding packaging.

## v0.1.6 - 2025-07-14

- Support the newer `ReplicatedBoost` replay format.
- Allow spectator and non-playing actors by relaxing unconditional player-set checks.
- Add CI workflow support for the newer release/binding flow.

## v0.1.5 - 2023-06-17

- Refresh release metadata for macro fixes in the early exported macro support.

## v0.1.4 / v0.1.3 / v0.1.2 - 2023-06

- Stabilize exported macro support and related derive re-exports.
- Improve doctests, examples, README links, and generated documentation.
- Simplify ndarray macro column counting and clean up early public API details.

## v0.1.1 - 2023-06-12

- Initial documented release of `subtr-actor`.
- Add the `ReplayProcessor`, collector abstractions, frame-rate decoration, and
  interpolation support.
- Build out the initial ndarray and replay-data collection pipeline.
- Add early demolition features, player ordering, replay metadata extraction,
  typed errors, and top-level documentation/README content.
