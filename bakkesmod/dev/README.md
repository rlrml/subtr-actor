# Rocket League test bed (Linux)

`rl-testbed` runs the real game with BakkesMod and this repository's plugins
from a Heroic Games Launcher install, so plugin changes can be built, loaded,
driven, and looked at without Windows. The game runs on a headless `sway`
compositor with private Xwayland sockets and audio routed to a null sink.

It reads the wine prefix, Proton build, and install path from Heroic's config
(`~/.config/heroic`, app `Sugar`), launches the game offline with `-noeac`, and
controls it through BakkesMod's RCON plugin.

The test-bed build also has a replay director (`subtr_actor_director`) for
scripted replay captures; [`promo/`](promo/README.md) uses it to make the promo video.

## Requirements

- Rocket League installed through Heroic, and BakkesMod installed in the same
  prefix (`plugin load rconplugin` in its `cfg/plugins.cfg`).
- `nix`, `bwrap` (Bubblewrap), `steam-run`, `legendary`, `jq`, `grim`,
  `xdotool`, `pactl`, and Python
  with `websockets`. `sway`, `libxcomposite`, and `wf-recorder` are fetched
  from nixpkgs on first use.

## Typical loop

```sh
bakkesmod/dev/rl-testbed up            # start game, inject BakkesMod, wait for RCON
bakkesmod/dev/rl-testbed allow-rcon    # allowlist this repo's console commands
bakkesmod/dev/rl-testbed reload        # build the plugin, install it, (re)load it
bakkesmod/dev/rl-testbed replay 8768CFB811F17902E993BE8CE1517F09.replay 110
bakkesmod/dev/rl-testbed seek 115
bakkesmod/dev/rl-testbed shot /tmp/hud.png
bakkesmod/dev/rl-testbed record 20 /tmp/hud.mp4
bakkesmod/dev/rl-testbed rcon subtr_actor_stats_toggle
bakkesmod/dev/rl-testbed key keydown Next sleep 0.15 keyup Next  # Page Down
bakkesmod/dev/rl-testbed stop --all    # game, compositor, null sink
```

`build` and `reload` also build and cache a production build (no test-bed
commands); `stop`, with or without `--all`, installs that cached build back once
the game has exited, so normal play never runs the test-bed build.

`reload` takes about a minute and does not restart the game. `replay`
takes a file name from the prefix's `DemosEpic` folder or an absolute path.
For desktop play, follow [Playing on Linux](../subtr-actor/README.md#playing-on-linux)
and launch from Heroic. `crash` prints the last crash stack from the game's
log. A linker map (`lld-link /MAP`) resolves addresses inside the plugin.

## Checking live detection with scripted inputs

Live play needs a car that actually drives. `scripts/*.script` are tick-exact
input scripts for freeplay (the game runs physics at 120 ticks per second):

```sh
bakkesmod/dev/rl-testbed freeplay            # load freeplay, enable live analysis
bakkesmod/dev/rl-testbed script flip_reset   # run scripts/flip_reset.script
bakkesmod/dev/rl-testbed events 5            # what the HUD received
```

A script is a list of lines. `car x y z pitch yaw roll [vx vy vz]` and
`ball x y z [vx vy vz]` set state (angles in degrees); `name=value` sets an
input that holds until changed (`throttle`, `steer`, `pitch`, `yaw`, `roll`,
`jump`, `boost`, `handbrake`, and `boost_amount` as a percentage);
`follow dx dy dz` keeps the ball at an offset from the car until `release`;
`end` stops. A leading `N:` runs the line at tick `N`. In a match with bots,
`bot x y z pitch yaw roll [vx vy vz]` places the first bot, and `hold_bot=1`
keeps it at that pose, at rest, every tick until `hold_bot=0`.

To inspect a specific tick, add `N: trace=1` to write the car and ball
pose and velocity, plus the car's dodge, ground, flip and jump flags and how
many wheels touch anything and the ball, to the plugin log before that
tick's physics step.

Because the car is really simulated, the game's own touch, jump, and
dodge-refresh events fire, which replay playback cannot exercise. The scripts
set up states a player would have to earn (the ball riding the roof, the car
meeting the ball wheels-first), so they test detection and display, not
whether the scripted approach is humanly reachable.

`reload` resets cvars to their defaults; run
`rl-testbed rcon "subtr_actor_enabled 1"` again afterwards.

## Offline matches against bots

```sh
bakkesmod/dev/rl-testbed match 3             # 3v3 against bots, live analysis on
bakkesmod/dev/rl-testbed script score_carry  # during active play: a goal for blue
```

`match [team_size] [map]` starts an offline Soccar match through
`unreal_command "start <map>?Game=TAGame.GameInfo_Soccar_TA?GameTags=BotsHard?NumBots=<team_size>?Offline"`
and asks the locally hosted server to join blue. It returns after the local car
has a non-spectating player on blue in the new match. Slow loads are retried
for up to 60 seconds. Set `RL_TESTBED_MATCH_TIMEOUT_SECONDS` for a different
deadline. If the join command is unavailable, run `allow-rcon` and `reload`.
`NumBots` is the size of each team, counting the local player. The match is a normal
5-minute game with goal replays and a post-game screen, so it exercises kickoffs, goals, replays, and
the end of a match. There is no kickoff countdown in these matches: the
countdown state begins and ends on the same frame.

Scripts also run in a match this game hosts (never online). They teleport the
local car and the ball, so run them during active play, not during a goal
replay. Both scoring scripts set up a physical nose touch for local goal
credit. The `clear_bots=1` directive moves bots to the other end of the field
once per directive. The flick clears the approach again after the dodge.
After eight physics ticks the carry starts. `score_carry` follows the
car into the orange net, while `score_flick` releases the ball for a dodge.

The test-bed build also accepts these commands through `rl-testbed rcon`:

- `subtr_actor_offline_clock 2` puts two seconds on the regulation clock.
  Use it in active play at a tied score to set up overtime.
- `subtr_actor_offline_reject` exercises the engine's fatal error on the next
  local sample. A new match resets the engine.
- `subtr_actor_hud_status` logs the panel's page and scope, selected event,
  visible mark count, and the timeline's current time and right edge.

## Benchmarking captured live input

In the test-bed build, set `subtr_actor_record_frames 1` after reloading and
before starting the match. The plugin writes one `frames-*.saf` file per
session under BakkesMod's `data/subtr-actor/` and logs the path. A capture
includes player names, the ball, cars, clock and all six explicit event arrays.
The runner reads all six capture versions. In `SAFRAME2`, the live sampler verifies
dodge refreshes against wheel contacts. `SAFRAME1` uses the original
geometry fallback when the refresh counter is unavailable.
`SAFRAME3` adds a session mode byte (0 host, 1 client, 2 simulated client).
`SAFRAME4` adds what each dodge refresh's wheels rested on: the ball, or
another car. A refresh from another car's roof is a dodge reset and never a
flip reset. Older captures hold only wheels-on-ball refreshes.
`SAFRAME5` ends each frame with the dodge torque of every car whose dodges
this game simulates (every car on a host, only the local car on a client): the
raw `GetDodgeTorque()` vector of its most recent dodge. Older captures carry no
torque, so the runners pass none for them.
`SAFRAME6` adds a frame flag after the ball body indicating that the sampler
read the remote car components. These frames can carry remote dodge torque,
team-only touches from the ball's hit-team notification, and refresh events
with an unknown wheel surface from a remote car's replicated counter.
Client frames also carry the current local player index, with
`SA_NO_PLAYER_INDEX` for spectators. Recording defaults to off. Set
`subtr_actor_profile_enabled 1` and `subtr_actor_profile_log_every 600` for
batch timings. The `process` measurement excludes capture I/O and event drains.
The same switch logs the HUD's mean and worst build time on the game thread,
its mean draw time on the render thread, and its event count, once per that
many drawn frames.

From the repository root, in a development shell:

```sh
cargo build --release -p subtr-actor-bakkesmod
c++ -std=c++20 -O2 -I bakkesmod/subtr-actor/rust/include \
  bakkesmod/dev/bench-capture.cpp -Ltarget/release -lsubtr_actor_bakkesmod \
  -Wl,-rpath,"$PWD/target/release" -o /tmp/bench-capture
/tmp/bench-capture /path/to/frames.saf
```

The runner prints per-minute FFI processing means to stdout and a fingerprint
of all four drained event queues to stderr. Compare fingerprints for the same
capture, platform and floating-point target across builds. `--paced` submits
frames at the recorded timestamps, including idle time between calls.
`--regulation` groups a five-minute match by its regulation clock, including
stoppages in the corresponding minute and overtime in the final bucket.
The default uses elapsed server time. For a Windows measurement, build the
same C++ runner against the Rust DLL's import library and place the DLL beside
the executable.

## Dumping detector output from a capture

`dump-capture.cpp` feeds a capture through the same FFI entry points and
writes what the engine produced next to the input it saw:

```sh
cargo build --release -p subtr-actor-bakkesmod
c++ -std=c++20 -O2 -I bakkesmod/subtr-actor/rust/include \
  bakkesmod/dev/dump-capture.cpp -Ltarget/release -lsubtr_actor_bakkesmod \
  -Wl,-rpath,"$PWD/target/release" -o /tmp/dump-capture
/tmp/dump-capture /path/to/frames.saf /tmp/match-dump
```

Use `--period 0.0333333333` to sample at 30 Hz. Add `--phase 0.008` to
advance that sampling grid by 8 ms. The phase is measured in seconds and must
be smaller than the period.

The output directory holds `events.json` (the finished stats-timeline events,
in the schema `timeline_events_dump` prints for replays), `drained.jsonl` (the
`SaMechanicEvent` queue the HUD receives), `players.jsonl` (index to name), and
`frames.jsonl` (every submitted frame: ball and car rigid bodies, car flags,
and the explicit touch, dodge refresh, goal, stat and demolition events, plus
`dodge_torques` for `SAFRAME5` and later). For a
replay, `cargo run --release -p subtr-actor-tools --example audit_dump --
<replay> <out-dir>` writes the same files, with frame numbers that are replay
frame indices. `--stride 4` submits every fourth frame, with the skipped
frames' explicit events merged into it and frames renumbered, which approximates
the 30 Hz rate of a replay and shows which detectors depend on the sample rate.
Captures rarely hold a steady 120 Hz, so a stride gives less than 30 Hz.
`--period 0.0333333` instead submits the first frame of each period of capture
time, merging events the same way. `--client N` processes a host capture as a
client whose local player has index N, as `bench-capture --compare-client`
does. `--times PATH` writes each input frame's time, `dt`, local player index
(−1 for a host) and byte offset, which is where a frame slice of the capture
starts after the header.

## Why it is built this way

These are the non-obvious failures the script works around:

- **Launch arguments.** Without the Epic launcher arguments the game exits a
  few seconds after starting. `legendary launch --offline --dry-run` supplies
  them without an auth token.
- **One sandbox per Wine session.** `steam-run` gives every invocation a
  private `/tmp`, which is where the wineserver socket lives. A second
  `steam-run` therefore cannot see the game's processes, so the injector is
  started by the same session over a FIFO.
- **`Could not hook DirectX!`** BakkesMod creates a second swap chain on the
  game window. Wine needs `libXcomposite` for a second surface on one window,
  and `steam-run`'s environment does not ship it; it is added to
  `LD_LIBRARY_PATH`.
- **Display.** On Xvfb the game crashes enumerating displays (no RandR
  outputs). A headless wlroots compositor with Xwayland behaves like a real
  desktop.
- **Injection.** BakkesMod's own injector window never gets past "Checking for
  updates" here, so `inject.c` performs the same `LoadLibrary` injection. The
  BakkesMod version must match the game build; when the game updates, extract
  the current `bakkesmod.zip` release over the BakkesMod folder (keep
  `cfg/config.cfg`, `cfg/binds.cfg`, `cfg/plugins.cfg`).
- **Unloading.** Windows locks a loaded DLL, so `reload` unloads the plugin
  before copying the new build.

## Two-instance LAN test bed

Two offline instances can play a LAN match on one machine using the same
game installation. Each has its own Proton prefix, compositor, audio sink,
RCON port (9002 and 9003), logs, replays and captures. With both games stopped,
prepare the second prefix once. Then start and reload each instance in turn.

```sh
bed=bakkesmod/dev/rl-testbed
"$bed" --instance 2 prepare-instance
for i in 1 2; do
  "$bed" --instance "$i" up
  "$bed" --instance "$i" allow-rcon ranked_autosavereplay_all
  "$bed" --instance "$i" reload
  "$bed" --instance "$i" rcon "subtr_actor_record_frames 1" "ranked_autosavereplay_all 1"
done
"$bed" lan-host 3 Stadium_P
# Once the host displays Choose Team, join from the second instance.
"$bed" --instance 2 lan-join 127.0.0.1:7777
```

Choose a team on each instance, or spectate on the host and join a team on
the client. Bots fill the remaining slots. The host uses BakkesMod's
`CreateLanMatch` to publish a passwordless session named **Subtr Actor Test**.
The client uses `JoinLanMatch` and confirms standard soccar rules for the
plugin. You can also join from the game's Private Match → Join LAN Match
browser. Raw Unreal travel produced a locked session and a password mismatch
on this setup.

At match end, each plugin log names its own `frames-*.saf` under
`data/subtr-actor/`. Each game saves its replay under
`TAGame/DemosEpic/` in the corresponding prefix. Run
`"$bed" --instance 2 rcon subtr_actor_hud_status` and then
`"$bed" --instance 2 log` to inspect client hook counts. When finished, set
`ranked_autosavereplay_all` back to its previous value on each instance.

For a simulated client, run `match` before setting `subtr_actor_simulate_client 1`.
Changing the switch resets analysis and closes the capture. For a native
comparison, run `bench-capture frames.saf --compare-client 1 comparison` to
treat player index 1 as local. The runner writes raw host events to
`comparison.tsv` and the client-derived history to `comparison.json`.
Host recordings lack client ticker messages and replicated pad bits. SAF1/2
host recordings used the replication byte even for locally simulated cars.
Comparison treats a pair of zero readings from those versions as unknown.
Host playback always uses the amounts as recorded.
