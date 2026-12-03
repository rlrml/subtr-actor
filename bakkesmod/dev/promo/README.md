# Promo video

Scripts that make the subtr-actor BakkesMod promo: pro replays played back in
the real game through the [test bed](../README.md), with the plugin's HUD
labelling each mechanic, cut to a 150 BPM grid with motion graphics and a
synthesized music bed.

Everything here is source. What it produces (downloaded replays, raw captures,
rendered graphics and segments, the final video) goes to `$PROMO_WORK`, by
default `~/Videos/subtr-actor-promo`, and is about 8 GB for the current cut.

## Layout

| Path                           | What                                                                                                                                                                                   |
| ------------------------------ | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `edit/edl.json`                | The cut: segments in order, each pinning a replay moment (`anchor` seconds or `anchor_frame`) to a beat (`anchor_beat`), with lower thirds and captions.                               |
| `edit/sections.json`           | Bar structure of the music bed.                                                                                                                                                        |
| `edit/*-shots.json`            | Capture shot lists: replay, focus player, replay-frame range, director cues. `batch-shots.json` is generated from `batch-plan.json` by `plan.py`; `round2-shots.json` is hand written. |
| `research/candidates.json`     | Every clip the research step found, with the detector events in it (`candidates.md` is the readable version).                                                                          |
| `research/iconic.json`         | Hand-picked iconic plays the research step looks up.                                                                                                                                   |
| `research/replays.json`        | Ballchasing replay IDs with sha256; `used` marks the ones the shot lists need.                                                                                                         |
| `assets/rocket-sense-logo.svg` | rocket sense mark (from the rocket-sense repo), used by the sting and end card. The subtr-actor mark is the repo's `favicon.svg`.                                                      |
| `scripts/`                     | The pipeline, below. `paths.py` holds the source/work split and the pinned tools.                                                                                                      |

## Rebuilding

Run scripts through `./promo <script> [args]` (or `just promo ...` from the repo
root). It uses the locked Python environment in `uv.lock`. ffmpeg, resvg,
wf-recorder and the Inter font come from the repository flake's nixpkgs, so
their versions are pinned by `flake.lock`.

1. **Replays.** `BALLCHASING_API_KEY=... ./promo fetch_replays` downloads the 39
   replays the shot lists use and checks their hashes (`--all` for the 119 the
   research parsed).
2. **Detector dump.** `cargo build --release -p subtr-actor-tools --example
timeline_events_dump`. `plan.py` and `assemble.py` use it to map replay
   seconds to frames.
3. **Capture.** Start the test bed (`bakkesmod/dev/rl-testbed up && allow-rcon
&& reload`, which builds the plugin with `SUBTR_ACTOR_TESTBED`), then
   `rl-testbed rcon "cl_draw_systemtime 0" "subtr_actor_overlay_scale 1.25"`.
   `./promo capture edit/batch-shots.json [ids] [--force]` and the same for
   `edit/round2-shots.json` record each shot to `$PROMO_WORK/shots/<id>.mkv`
   plus a `.json` sync map. Existing takes are skipped unless `--force`.
4. **Assemble.** `./promo assemble edit/edl.json` renders any missing graphics
   (logo sting, end card, lower thirds, captions), cuts the segments, mixes the
   music and writes `$PROMO_WORK/out/subtr-actor-promo.mp4` plus a smaller `-share.mp4`. `--draft` renders
   at 540p; `--only 3,16` re-renders just those segments and reuses the rest;
   `--no-mix` stops before the music.

For sharper footage, capture at 4K and let the edit downsample: set `ResX=3840`
and `ResY=2160` in the game's `TASystemSettings.ini` (`MaxAnisotropy=16` helps
too), start the test bed with `RL_TESTBED_RESOLUTION=3840x2160`, raise
`subtr_actor_overlay_scale` to about 2.0 so the HUD reads at the same size, and
pass `--nvenc` to `capture`; CPU x264 drops to about 40 fps at 4K. Run
`capture` outside `nix develop`, whose Python lacks the `websockets` module
that `rl-testbed rcon` needs.

Steps 1, 2 and 4 are deterministic. Capture runs the game in real time, so a new
take matches the old one frame for frame in replay time (the sync strip maps
every video frame to a replay frame) but not bit for bit.

## How capture works

`capture.py` drives the test-bed-only `subtr_actor_director` console command
(`bakkesmod/subtr-actor/plugin/replay_director.cpp`):

    subtr_actor_director status | clear
    subtr_actor_director set <key> <value> [ramp_frames]
    subtr_actor_director cue <replay_frame> <key> <value> [ramp_frames]

Keys: `slomo`, `paused`, `replay_hud`, `match_hud`, `names`, `fov`, `camera`,
`focus`, `player`, `frame`, `play_from`, `cam_lock`, `sync`, `exec` (runs a
console command) and `mark` (logs a line the script waits for). Cues fire when
playback reaches their replay frame, so a shot plays back the same way on every
take. `sync 1` draws a 20-bit barcode of the current replay frame in the top-left
corner; `syncstrip.py` decodes it and `assemble.py` crops it away.

`capture.py` re-claims the camera focus just before each shot and fails the take
(then retries) if the status logged at the shot's start shows another player in
focus, because a freshly loaded replay viewer can reset focus.

## Research

`scripts/research/` found the clips: `catalog.py` lists Ballchasing groups
(RLCS majors and worlds) into `$PROMO_WORK/work/`, `ballchasing.py download`
fetches replays, `mine.py` runs the detectors over them into
`$PROMO_WORK/raw/`, `shortlist.py` ranks clips into `research/candidates.*`,
and `validate.py` checks the result. These need `BALLCHASING_API_KEY` and are
only needed to look for new clips.

## Other helpers

- `moments.py <replay>`: mechanic events and goals with replay frames, for
  picking shot ranges.
- `sheet.py <shot_id>`, `fastsheet.py`, `review.py`: contact sheets of captures
  or of the output at given times.
- `audiocheck.py <wav>`: band energies of the mix.
- `gfx_endcard_options.py`: still mock-ups of alternative end cards.

## Known gaps

- The test bed records the game almost silent, so the mix is music only
  (`game_gain` in the EDL brings game audio back once it is captured louder).
- The music is a synthesized placeholder; a licensed track at 150 BPM drops onto
  the same grid.
