# subtr-actor BakkesMod plugin

Shows the mechanics `subtr-actor` detects while Rocket League plays, and an
advanced stats table for the match.

## Mechanics HUD

The mechanic feed is passive. The advanced stats panel has its own navigation shortcuts.

- **Event feed** (top right by default): one line per detected mechanic with
  the player's name and team colour. Ball carries and air dribbles show a
  running duration; a flip reset shows how long the player held it before
  using it. A goal lists how it was scored (aerial, counter attack, double
  tap, ...).
- **Callout** (upper left of the scoreboard): one large announcement at a
  time, for the most recent event routed to it, with the player and the
  detail (a goal's tags, a span's duration). The bar under it is a clock: it
  fills while a ball carry, air dribble, or held flip reset is in progress,
  then drains while the callout is held.
- **Labels over cars**: the same label floats above the car that performed
  the mechanic, for events shown in either the feed or the callout.

### Routing events

`feed` shows the event in the side feed. `callout` shows it in the side feed
and makes it eligible for the center highlight. `off` hides it from both.
Feed lines stay up for `subtr_actor_overlay_message_seconds`, with callout
events staying at least as long as the center highlight. A live air dribble
keeps its own line in the feed while another mechanic takes the center.

By default (the `standard` preset) goals, flip resets, ceiling shots, double
taps, air dribbles, flicks, and wall shots are callouts; boost pickups, 50/50s,
whiffs, centers, shots, and demolished are off; everything else goes to the
feed.

The routing is the `subtr_actor_hud_routes` cvar, a comma-separated list like
`flip_reset=callout,boost_pickup=feed`; kinds it does not list use the default.
Change it from the settings page (one row per event) or the console:

- `subtr_actor_hud_route <event> <feed|callout|off>` changes one event.
- `subtr_actor_hud_routes_list` logs where every event is shown.
- `subtr_actor_hud_preset <name>` applies a preset.
- `subtr_actor_hud_preset_save <name>` saves the current routing as a preset.
- `subtr_actor_hud_preset_delete <name>` deletes a saved preset.
- `subtr_actor_hud_presets` lists the built-in and saved presets.

Built-in presets:

| preset | routes |
| --- | --- |
| `standard` | the defaults above |
| `feed` | as `standard`, but its callouts go to the feed instead |
| `callouts` | only `standard`'s callouts; everything else off |
| `everything` | as `standard`, but the events it turns off go to the feed |
| `off` | everything off |

Saved presets are plain files, one `event=route` per line, in BakkesMod's data
folder: `bakkesmod/data/subtr-actor/presets/<name>.cfg`. Names may use letters,
digits, `_`, and `-`, up to 48 characters; any other name is rejected.
Applying a preset writes every event's route into `subtr_actor_hud_routes`;
`subtr_actor_hud_preset_name` remembers which preset that was, and becomes
`custom` once a single route is changed.

`subtr_actor_overlay_event_types` and the per-category switches are older
filters that only apply to the [workbench](#workbench) windows; the HUD, the
timeline, and the stats panel ignore them.

While a replay plays, the plugin analyses the replay file in the background and
shows the full offline detections, so they stay correct when you pause, seek,
or change speed.

Live play (`subtr_actor_enabled 1`) feeds sampled frames to the same detectors.
An air dribble can appear in progress after its second qualifying airborne
touch. The display shows its duration, touch count including the setup touch,
and the ball's net advance toward the opponent's goal. Free Play shows
horizontal ball displacement as distance so either net can be the target.
Completed air dribbles keep the values through their last touch and count in
the stats panel. An attempt that falls short of the credit requirements
disappears from the HUD.

A ball carry appears with its final duration when the carry is over. A flip
reset appears at acquisition. If it is used while it is still on screen, the
HUD shows how long it was held. The stats panel counts the reset at acquisition
and its use when it happens.

The feed shows a live event when it is found, but the stats panel and the
timeline place it at its match time, so a pause does not stretch the timeline
and an event found late lands where it happened.

Settings are in BakkesMod's plugin settings (F2 > Plugins > subtr-actor) or as
cvars:

| cvar | default | meaning |
| --- | --- | --- |
| `subtr_actor_overlay_enabled` | `1` | Show the HUD |
| `subtr_actor_hud_world_tags` | `1` | Labels over cars |
| `subtr_actor_hud_routes` | (empty) | Per-event routing, see above |
| `subtr_actor_hud_preset_name` | `standard` | Last applied preset, or `custom` |
| `subtr_actor_hud_callout_y` | `0.090` | Top of the callout as a screen fraction |
| `subtr_actor_hud_x`, `subtr_actor_hud_y` | `0.985`, `0.24` | Feed anchor as a screen fraction; `x` below `0.5` left-aligns it |
| `subtr_actor_overlay_scale` | `1` | HUD scale |
| `subtr_actor_overlay_message_seconds` | `3` | How long an event stays in the feed |
| `subtr_actor_overlay_max_messages` | `8` | Most feed lines at once |
| `subtr_actor_overlay_event_types` | `all` | Comma-separated filter for the workbench windows (see `subtr_actor_overlay_options`) |
| `subtr_actor_stats_replace_scoreboard` | `1` | Show advanced stats while holding the in-match scoreboard binding |
| `subtr_actor_stats_style` | `table` | Stats panel view: `table` or `bars` |
| `subtr_actor_stats_timeline_events` | (empty) | Per-event timeline filter, see [Timeline](#timeline) |

## Advanced stats panel

With live analysis and the HUD enabled, hold Rocket League's scoreboard binding
to open the advanced stats panel and release it to close. The panel uses the
binding from the game's keyboard or controller settings. Each player header shows
their ping in milliseconds from the game's player record. In **Mechanics HUD**,
clear **Replace in-match scoreboard** to use the native board again, or set
`subtr_actor_stats_replace_scoreboard 0`. The corresponding web config field is
`overlays.pluginReplaceScoreboard`.

`subtr_actor_stats_toggle` opens a table of per-player totals built from the
same detections, one column per player. Bind it to a key or controller button,
for example `bind F7 subtr_actor_stats_toggle`. During live play, Page Up or
Page Down opens the panel with totals so far, and Esc closes it. While it is
open, Page Up / Page Down or D-pad left / right change the page; `subtr_actor_stats_next` and
`subtr_actor_stats_prev` do the same. In a replay the totals cover the match up
to the current playback time; `subtr_actor_stats_scope` switches to full-match
totals.

When Rocket League shows a mouse cursor, click a tab to change pages, a
Timeline filter to show or hide it, or **Close** to dismiss the panel. To use
the mouse mid-match, pause the game and open the panel with Page Up or Page Down.

The **Boost** page shows each player's average tank level, boost used,
collected, stolen and wasted, small and large pad pickups and steals, and time
at empty or full. In a live match it shows totals so far and marks unavailable
client stats `N/A`. Replay playback shows the pickup count through the selected
time, or across the full match when that scope is selected.

**Touches**, **Possession**, and **Positioning** show live and post-game totals.
Touch surfaces separate ground, wall, aerial, and high aerial touches. The
Possession page separates confirmed team possession from ball time by third
and from individual possessions, which require at least two distinct touches.
Positioning shows time in each car's defensive third, midfield, and attacking
third, framed relative to its own team.

When a live match ends, the panel takes the place of the game's post-game
scoreboard: it appears after the winners' podium, sits over the scoreboard,
shows the final score in its title, and opens on the Scoring page with
full-match totals. That page starts with each player's scoreboard points,
goals, assists, saves and shots, so nothing the game's board shows is lost.
After a match you joined as a client, Page Up / Page Down or D-pad left / right
page through these totals. When you leave the match or the next one starts, the panel goes back to how
you had it (closed, or open on the page and scope you chose).
`subtr_actor_stats_auto_show 0` turns this off and leaves the game's
scoreboard as it is. Live analysis stops at the end of the match, so the bots
driving around on the post-game screen do not add to the totals.

Set `subtr_actor_stats_style bars` to replace the table cells with horizontal
bars scaled to each row's leader (gold for the leader, team colour for others)
paired with monospaced values.

### Timeline

The **Timeline** page plots one lane per player against a playhead. Events
routed to the callout are gold diamonds, every other shown event is a tick,
goals are rings, and timed spans are translucent gold bars. Each lane ends with
the number of events it shows; only the most recent 400 are drawn. It respects `subtr_actor_stats_scope`.

Under the lanes, a key lists every event kind that has happened so far, with
its count, in wrapped rows. Shown kinds are lit and hidden kinds are dim. One
entry is outlined: that kind's marks are drawn brighter and larger on the
lanes. While the panel is open on this page:

- Up / Down or D-pad up / down select the previous / next entry
  (`subtr_actor_stats_timeline_prev` / `subtr_actor_stats_timeline_next`).
- Enter or a right-stick click (R3) shows or hides the selected kind
  (`subtr_actor_stats_timeline_toggle`).
- Page Up / Page Down and D-pad left / right still change pages.

`subtr_actor_stats_timeline_event <event> <on|off|default>` sets one kind
directly. The choices are stored in `subtr_actor_stats_timeline_events`, a
comma-separated list like `boost_pickup=on,ball_carry=off`; a kind it does not
list is shown unless it is routed `off`. The settings page has a matching
**Timeline** checkbox on each event's row.

While the panel is open, the game window handles its navigation keys before
Rocket League applies replay or chat bindings. Controller events from the
viewport use the same navigation actions.

The live engine builds the current stats frame on request. An explicit full
historical timeline export replays the saved frame inputs, keeps the encoded
result only until it has been written out, and on a long match takes a while.
Freeplay and training keep no frame inputs, and a match keeps at most about 20
minutes of them (`SA_DEFAULT_FRAME_HISTORY_LIMIT`); past that, the export has
no frames and sets `frames_truncated`.

## Replay commands

- `subtr_actor_play_replay <replay_path> [start_seconds]`
- `subtr_actor_replay_seek <seconds>`
- `subtr_actor_replay_status`

## Client matches

The session log reports authority, available wrappers and event sources.
Client mechanic and timeline totals start when the plugin joins. Scoreboard
totals come from replicated player records even when joining mid-match.

Standard casual and ranked soccar playlists enable client mechanics automatically.
Private, tournament and LAN matches can use different rules. For a standard
soccar match in one of these playlists, set `subtr_actor_client_soccar 1`. Set it
back to zero for custom rules. Other playlists use the scoreboard and available
demolition notifications.

The client reads the ball’s replicated hit-team notifications and attributes touches
using ball motion and car geometry. Goals, shots,
saves and assists come from scoreboard changes. A disappearing car with a remaining player
record and one nearby supersonic opponent can establish a demolition. A HUD
ticker notification can confirm it. A replicated pickup notification, a change
in a standard pad's picked-up bit or a nearby car's boost gain identifies a
pickup. Where none of these sources is visible, the client estimates pickups from cars entering standard pad
locations, with separate cooldowns for large and small pads. Remote boost
comes from the boost component's current amount, scaled to 0–255. A missing
component or unreadable meter yields an unknown amount. In captures recorded
with the older sampler, which read the replicated byte instead, remote boost
stays unknown until the component supplies a nonzero replicated value. Remote
cars supply jump, double-jump and dodge component activity. Dodge torque supplies
flip and flick directions. After a car's initial dodge-refresh notification,
each counter update reports a refresh. The client uses the replicated ball and
car transforms to classify its surface and subsequent use. Spectators receive
the same remote car samples and scoreboard records.

## Scripted inputs

`subtr_actor_run_script <script_path>` (freeplay, or an offline match this
game hosts) places the car and ball and plays controller inputs on exact
physics ticks, so a mechanic can be performed repeatably without a driver and
the live path can be checked end to end. Scripts live in
[`bakkesmod/dev/scripts`](../dev/scripts); `subtr_actor_hud_events [count]`
logs what the HUD has received.

## Workbench

`subtr_actor_open_ui` opens the older mouse-driven windows (event playlist,
graph inspector, stats windows that mirror the web stats player). They are
development tools and stay closed unless asked for. `subtr_actor_close_ui`, or
closing the BakkesMod menu, closes them again; the HUD stays.

## Structure

The plugin is split into:

- `bakkesmod/subtr-actor/rust`: Rust C ABI that accepts sampled live frames,
  adapts them through a `ProcessorView`, evaluates the shared `subtr-actor`
  analysis graph, drains normalized player and team events for overlay use, and
  exposes the live graph metadata, timeline, event bundle, graph-backed stats
  modules, and current frame stats snapshot as JSON.
- `bakkesmod/subtr-actor/plugin`: C++ BakkesMod plugin shell that samples active
  cars and the ball, calls the Rust ABI, and draws the HUD (`hud_state.cpp`
  builds each frame on the game thread, `hud_render.cpp` draws it on the render
  thread).
  The `subtr_actor_dump_graph` console command writes the current graph
  metadata, full timeline payload, event bundle, graph-backed stats modules, all
  analysis-node outputs, and current frame stats snapshot to BakkesMod's
  `data/subtr-actor` directory as JSON.
  The `subtr_actor_dump_stats_module <module_name> [finish]` console command
  writes one graph-backed builtin stats module by name, using the module names
  reported in `graph-info.json`.
  The `subtr_actor_dump_stats_module_frame <module_name> [finish]` and
  `subtr_actor_dump_stats_module_config <module_name> [finish]` commands write
  the same module-keyed frame snapshot and config surfaces by name.
  The `subtr_actor_dump_graph_output <output_name> [finish]` console command
  writes one named graph output (`events`, `frame`, `timeline`, `stats`,
  `analysis_nodes`, `event_history`, or `graph_info`) using the output names
  reported in `graph-info.json`.
  The `subtr_actor_dump_analysis_node <node_name> [finish]` console command
  writes one callable analysis node by name, using the callable node-name
  registry exposed by the Rust ABI.
  The `subtr_actor_dump_products [all]` console command writes product metadata
  from BakkesMod's item database to `data/subtr-actor/body-products.json`.
  By default it only writes car bodies; pass `all` to write every product slot
  to `data/subtr-actor/products-all.json`.
  The `subtr_actor_verify_graph [finish]` console command calls the fixed graph
  outputs plus every callable analysis node name from the loaded plugin
  runtime and logs byte sizes, giving a quick in-game check that the graph
  surface is callable after at least one live frame has been processed.
  The `subtr_actor_self_test_graph` console command creates a temporary Rust
  engine, feeds a synthetic live sample containing every required event family,
  and runs strict graph verification without disturbing the current live engine.

On a host, the sampler feeds active cars from BakkesMod's server car list, falling
back to the local car when that list is unavailable. That is enough to test
mechanics whose first pass can work from live kinematics, explicit BakkesMod
events, dodge-refresh transitions, and control state:

- flip reset when the dodge is restored with three or more wheels on the ball and
  no wheel on anything else
- speed flip
- half flip
- wavedash
- the normalized analysis-graph mechanics/events available through
  `subtr_actor_bakkesmod_events_json_len`,
  `subtr_actor_bakkesmod_write_events_json`,
  `subtr_actor_bakkesmod_frame_json_len`, and
  `subtr_actor_bakkesmod_write_frame_json`
- player-owned, team-owned, and goal-context drainable overlay events through
  `subtr_actor_bakkesmod_drain_events`,
  `subtr_actor_bakkesmod_drain_team_events`, and
  `subtr_actor_bakkesmod_drain_goal_context_events`
- the full live `ReplayStatsTimeline` payload through
  `subtr_actor_bakkesmod_timeline_json_len` and
  `subtr_actor_bakkesmod_write_timeline_json`
- the shared `StatsCollector` module-keyed stats surface through
  `subtr_actor_bakkesmod_stats_json_len` and
  `subtr_actor_bakkesmod_write_stats_json`
- the full callable analysis-node output map through the `analysis_nodes` named
  graph output, using `subtr_actor_bakkesmod_graph_output_json_len` and
  `subtr_actor_bakkesmod_write_graph_output_json`
- cumulative raw live event-family history through the `event_history` named
  graph output, using `subtr_actor_bakkesmod_graph_output_json_len` and
  `subtr_actor_bakkesmod_write_graph_output_json`
- the resolved graph DAG, callable node registry, builtin node registry, stats
  module registry, and Rust-declared live event-history field registry through
  `subtr_actor_bakkesmod_graph_info_json_len` and
  `subtr_actor_bakkesmod_write_graph_info_json`

The in-game launcher can copy and paste the floating-window layout as raw JSON.
It can also copy the same compressed `#cfg=...` fragment emitted by the stats
evaluation player.
Paste accepts raw layout JSON, that raw JSON `cfg` fragment, or a full URL
containing either a raw JSON `cfg` value or the compressed base64url `cfg`
value emitted by the web stats evaluation player.
The same inputs can be applied from the BakkesMod console with
`subtr_actor_apply_ui_config <json|cfg|url>`.

## Windows build outline

The actual plugin build path is Windows/MSVC. From a Developer PowerShell with
Visual Studio 2022 Build Tools, CMake, and Rust on `PATH`:

```powershell
.\bakkesmod\build-windows.ps1
```

The CMake project fetches pinned `bakkesmodorg/BakkesModSDK` sources by default.
To test a local SDK checkout instead:

```powershell
.\bakkesmod\build-windows.ps1 -BakkesModSdkDir C:\src\BakkesModSDK
```

The script builds the Rust ABI DLL, builds the C++ plugin, and copies
`subtr_actor_bakkesmod.dll` next to the plugin DLL under the CMake build output.
It also prepares `bakkesmod\build\Release\bakkesmod-install`, whose contents
can be copied into a BakkesMod root: `plugins\SubtrActorPlugin.dll` and
`data\subtr-actor\subtr_actor_bakkesmod.dll`.

To install the built DLLs into the default local BakkesMod tree:

```powershell
.\bakkesmod\build-windows.ps1 -Install
```

To also add the plugin to BakkesMod's `cfg\plugins.cfg` autoload list:

```powershell
.\bakkesmod\build-windows.ps1 -Install -EnableAutoload
```

The install step copies `SubtrActorPlugin.dll` into BakkesMod's `plugins`
directory and `subtr_actor_bakkesmod.dll` into `data\subtr-actor`, which is
also where the plugin looks for the Rust ABI at runtime. The HUD fonts go to
`data\fonts\subtr-actor`; without them the HUD falls back to BakkesMod's
default font.

## In-game verification

Use this checklist after installing the DLLs into BakkesMod. It is the runtime
acceptance check for live graph callability and event-generation parity.

1. Launch Rocket League with BakkesMod and enter a freeplay, replay, or custom
   training session.
2. Wait until at least one live frame has been processed, then run:

   ```text
   subtr_actor_verify_graph
   ```

   The BakkesMod console should log `subtr-actor: graph verification passed`
   along with nonzero byte sizes for `events`, `frame`, `timeline`, `stats`,
   `analysis_nodes`, `event_history`, `graph_info`, every graph output name reported by
   `graph_info`, every builtin stats module surface (`module`, `frame`, and
   `config`), and every name reported by the callable analysis-node name
   registry. It should also log that every resolved graph node is callable by
   name, that named graph outputs match the fixed ABI outputs, that
   `analysis_nodes` contains exactly the callable analysis nodes, and that
   `frame_events_state` exposes every live event family field with an entry
   count for each field. It should also report cumulative `event_history`
   entry counts for the same event-family fields.
   To validate the loaded plugin and Rust ABI without first manually producing
   gameplay events, run:

   ```text
   subtr_actor_self_test_graph
   ```

   The console should log that the self-test derived `active_demos` from the
   synthetic demolition, fed every required event family, and then
   `subtr-actor: graph verification passed` from the strict verifier.
   To also write a strict synthetic dump under `data\subtr-actor` for the dump
   validator, run:

   ```text
   subtr_actor_self_test_graph dump
   ```
3. Exercise live events that should be visible to the graph: touch the ball,
   trigger a dodge refresh or flip reset setup when possible, pick up a boost
   pad, generate shot/save/assist match-stat deltas, score a goal, and trigger
   a demolition when possible. Overlay labels should appear for drainable graph
   events.
   If the console logs `subtr-actor: live frame N rejected (...)`, the line
   names the first frame the engine refused and why; an unusable engine is not
   fed again until the next match.
   After exercising the available event families, run:

   ```text
   subtr_actor_verify_graph require_event_history finish
   ```

   This stricter verifier fails if cumulative `event_history` counts are still
   zero for touch, dodge refresh, boost pad, player stat, goal, or demolition
   event arrays. `active_demos` is current state, not cumulative history, so it
   is intentionally not required by this mode.
   To also require graph-generated timeline output after exercising the goal,
   boost pickup, and player stat/demo portions of the checklist, run:

   ```text
   subtr_actor_verify_graph require_graph_events finish
   ```

   This mode fails if the cumulative `events` graph output still has zero
   entries for the required graph event families (`timeline`, `goal_context`,
   and `boost_pickups`). You can combine both strict checks in one run:
   `subtr_actor_verify_graph require_event_history require_graph_events finish`.
4. Dump the complete live graph surface:

   ```text
   subtr_actor_dump_graph finish
   ```

   BakkesMod should write these files under `data\subtr-actor`:
   `graph-events.json`, `graph-frame.json`, `graph-timeline.json`,
   `graph-stats.json`, `graph-analysis-nodes.json`,
   `graph-event-history.json`, and `graph-info.json`.
   You can validate the dumped files from this repository with:

   ```sh
   python3 bakkesmod/subtr-actor/verify-graph-dump.py <path-to-BakkesMod-data>/subtr-actor \
     --require-event-history \
     --require-graph-events
   ```

   `graph-info.json` should list `analysis_nodes` and `event_history` in
   `graph_output_names`, and `callable_analysis_node_names` should match the names verified by
   `subtr_actor_verify_graph`.
   It should also list `event_history_field_names` and
   `required_event_history_field_names`, plus `graph_event_field_names` and
   `required_graph_event_field_names`; the verifier uses those Rust-declared
   registries when checking `frame_events_state`, cumulative `event_history`,
   and graph-generated `events` fields, and fails if the registries omit a graph
   output or live event field required by the plugin ABI.
   `graph-analysis-nodes.json` should contain keys for every node reported by
   `callable_analysis_node_names`.
   `graph-event-history.json` should contain cumulative raw live event-family
   arrays, so events exercised earlier remain visible after
   `frame_events_state` advances to a later frame.
5. Spot-check individual call paths:

   ```text
   subtr_actor_dump_graph_output analysis_nodes finish
   subtr_actor_dump_graph_output event_history finish
   subtr_actor_dump_analysis_node stats_timeline_events finish
   subtr_actor_dump_analysis_node frame_events_state finish
   ```

   Each command should write a nonempty JSON file in `data\subtr-actor`.
   After the live event exercise above, `graph-node-frame_events_state.json`
   should expose the event-family arrays checked by `subtr_actor_verify_graph`
   (`touch_events`, `dodge_refreshed_events`, `boost_pad_events`,
   `player_stat_events`, `goal_events`, `demo_events`, and `active_demos`), and
   the arrays corresponding to exercised events should contain entries. The
   verifier log should also report nonzero entry counts for the matching
   exercised event-family fields.
   If `frame_events_state` has advanced past the event frame, use
   `graph-output-event_history.json` or `graph-event-history.json` for the
   cumulative raw event-family counts, or rerun `subtr_actor_verify_graph` and
   inspect the cumulative `event_history` counts in the console.

## Playing on Linux

Use the **Rocket League** Epic library entry in Heroic Games Launcher with
GE-Proton. Rocket League's `-noeac` launch option allows BakkesMod in Free
Play, offline matches, LAN matches, and replays. Online matches require Easy
Anti-Cheat. [Rocket League's community mods announcement](https://www.rocketleague.com/news/easy-anti-cheat-comes-to-rocket-league-on-pc-today/)

1. Install Rocket League through Heroic and launch it once. Close the game.
2. Under the game's **Settings → Wine**, use **Run EXE in Prefix** to install
   BakkesMod if it is missing from the Rocket League prefix. Install the
   production SubtrActorPlugin files in that prefix's
   `drive_c/users/steamuser/AppData/Roaming/bakkesmod/bakkesmod` directory.
   Add `plugin load SubtrActorPlugin` to `cfg/plugins.cfg` if needed. If
   StateExportPlugin is installed and crashes in Free Play, remove its
   `plugin load StateExportPlugin` line from that file.
3. Create `run_with_bakkesmod.bat` in the game install directory, next to
   `Binaries`. Use the BakkesMod installation path in your prefix.

   ```batch
   cd /d "C:\Program Files\BakkesMod"
   start "" BakkesMod.exe
   cd /d "%~dp0Binaries\Win64"
   @Launcher.exe -noeac %*
   ```

4. Under **Settings → Advanced**, set **Alternative EXE** to that batch file.
   Wait for Heroic to connect to Epic, install any pending Rocket League update,
   and click **Play** on the Epic entry. Heroic passes the Epic sign-in
   arguments through the batch file. The `@` keeps the command with those
   arguments out of the Windows console.
5. Press Enter at the title screen and choose **No** if the game offers to
   show instructions for enabling Easy Anti-Cheat. Use **Play → Training →
   Free Play** or **Play → Play Offline → Exhibition**. If prompted by
   BakkesMod, allow injection for this offline launch.
   [Heroic Rocket League setup](https://github.com/Heroic-Games-Launcher/HeroicGamesLauncher/wiki/Rocket-League#bakkesmod)

Clear **Alternative EXE** and select the default launch option to play online
with Easy Anti-Cheat. Close BakkesMod before starting that session.

## Linux/Nix support

The flake can build the Windows plugin artifacts from Linux:

```sh
nix build .#bakkesmod-plugin
```

The package output contains `SubtrActorPlugin.dll`, `subtr_actor_bakkesmod.dll`,
and a `bakkesmod-install` directory with the same install layout as the Windows
build. The derivation builds against a pinned `xwin` MSVC/Windows SDK sysroot,
so the DLL build itself does not download the Microsoft toolchain during the
package build.

The optional shell can also build the Rust ABI and has an experimental
Linux-side MSVC-ABI plugin build path:

```sh
nix develop .#bakkesmod
bakkesmod/subtr-actor/build-linux-msvc.sh
```

This uses `xwin` to download/splat the Microsoft CRT and Windows SDK, then
builds the plugin with `clang-cl` and `lld-link` for the
`x86_64-pc-windows-msvc` ABI. That ABI matters: BakkesMod's `pluginsdk.lib` is
a MSVC C++ library, so a plain MinGW build is useful for header smoke checks but
is not expected to produce a compatible final plugin DLL.

The script produces the C++ plugin DLL and copies the Rust ABI DLL into the same
configuration directory. It also prepares a `bakkesmod-install` directory with
the same install layout as the Windows build: copy its contents into a BakkesMod
root to place `SubtrActorPlugin.dll` under `plugins` and
`subtr_actor_bakkesmod.dll` under `data/subtr-actor`. To run the result in the
real game on Linux, see [`bakkesmod/dev`](../dev/README.md).

The `.#bakkesmod` shell also includes Wine and MinGW so the Rust ABI DLL can be
smoke-tested as a Windows DLL from Linux after the MSVC-ABI build:

```sh
x86_64-w64-mingw32-g++ -std=c++20 -static -static-libgcc -static-libstdc++ \
  -I bakkesmod/subtr-actor/rust/include \
  bakkesmod/subtr-actor/verify-rust-dll-runtime.cpp \
  -o /tmp/subtr-actor-verify-rust-dll-runtime.exe

cp ./bakkesmod/subtr-actor/build-linux-msvc/Release/subtr_actor_bakkesmod.dll \
  /tmp/subtr_actor_bakkesmod.dll

WINEPREFIX="$HOME/.wine-subtr-actor" \
  wine /tmp/subtr-actor-verify-rust-dll-runtime.exe \
  'Z:\tmp\subtr_actor_bakkesmod.dll'
```

This synthetic smoke test loads the DLL through the Windows loader, processes
live frames with every explicit event family, and calls the exposed analysis
graph, analysis-node, stats-module, and event-drain APIs. It does not replace an
in-game BakkesMod/Rocket League runtime check. Copying the DLL to `/tmp` keeps
the Wine path short; some Wine/MinGW combinations crash before the verifier
starts when given long `Z:\...` paths.
