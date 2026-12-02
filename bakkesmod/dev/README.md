# Rocket League test bed (Linux)

`rl-testbed` runs the real game with BakkesMod and this repository's plugins
from a Heroic Games Launcher install, so plugin changes can be built, loaded,
driven, and looked at without Windows. By default everything runs on a headless
`sway` compositor with audio routed to a null sink: nothing appears on the
desktop.

It reads the wine prefix, Proton build, and install path from Heroic's config
(`~/.config/heroic`, app `Sugar`), launches the game offline with `-noeac`, and
controls it through BakkesMod's RCON plugin.

## Requirements

- Rocket League installed through Heroic, and BakkesMod installed in the same
  prefix (`plugin load rconplugin` in its `cfg/plugins.cfg`).
- `nix`, `steam-run`, `legendary`, `jq`, `grim`, `xdotool`, `pactl`, and Python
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
bakkesmod/dev/rl-testbed key key Next    # xdotool arguments; Page Down
bakkesmod/dev/rl-testbed stop --all    # game, compositor, null sink
```

`reload` takes about half a minute and does not restart the game. `replay`
takes a file name from the prefix's `DemosEpic` folder or an absolute path.
`start --visible` runs the game on the current desktop instead of the headless
compositor. `crash` prints the last crash stack from the game's log; the frames
inside the plugin are addresses, which a linker map (`lld-link /MAP`) resolves.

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
`end` stops. A leading `N:` runs the line at tick `N`.

To inspect a specific tick, add `N: trace=1` to write the car and ball
pose and velocity, plus the car's dodge and ground flags, to the plugin log
before that tick's physics step.

Because the car is really simulated, the game's own touch, jump, and
dodge-refresh events fire, which replay playback cannot exercise. The scripts
set up states a player would have to earn (the ball riding the roof, the car
meeting the ball wheels-first), so they test detection and display, not
whether the scripted approach is humanly reachable.

`reload` resets cvars to their defaults; run
`rl-testbed rcon "subtr_actor_enabled 1"` again afterwards.

For `double_tap`, set `subtr_actor_sample_interval_ms 30` over RCON before
running the script. At the default 8 ms interval, the detector sometimes
samples the follow-up touch before the ball's goalward redirect is visible.
Restore the interval with `subtr_actor_sample_interval_ms 8` afterwards.

## Offline matches against bots

```sh
bakkesmod/dev/rl-testbed match 3             # 3v3 against bots, live analysis on
bakkesmod/dev/rl-testbed script score_carry  # during active play: a goal for blue
```

`match [team_size] [map]` starts an offline Soccar match through
`unreal_command "start <map>?Game=TAGame.GameInfo_Soccar_TA?GameTags=BotsHard?NumBots=<team_size>?Offline"`
and clicks "Join blue" on the team menu; `NumBots` is the size of each team,
counting the local player. The match is a normal 5-minute game with goal
replays and a post-game screen, so it exercises kickoffs, goals, replays, and
the end of a match. There is no kickoff countdown in these matches: the
countdown state begins and ends on the same frame.

Scripts also run in a match this game hosts (never online). They teleport the
local car and the ball, so run them during active play, not during a goal
replay. `score_carry` holds the ball on the roof until it is in the orange
goal, so it always scores; `score_flick` flicks it in from a carry, which the
bots sometimes save.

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
