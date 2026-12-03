#!/usr/bin/env python3
"""Record scripted replay shots from the headless rl-testbed game.

Usage: capture.py <shots.json> [shot_id ...] [--force] [--nvenc]

`--nvenc` encodes on the GPU; CPU x264 cannot keep up with 4K60 (RL_TESTBED_RESOLUTION).

Each shot names a replay, a focus player, a replay-frame range and optional
director cues. The recording carries the director's sync strip, so every video
frame maps back to a replay frame (see syncstrip.py); a sidecar `<id>.json`
stores that mapping next to `<id>.mkv`.
"""

import json
import os
import pathlib
import signal
import subprocess
import sys
import time

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
import paths  # noqa: E402
import syncstrip  # noqa: E402

REPO = paths.REPO
RAW = paths.WORK / "shots"
TESTBED = REPO / "bakkesmod/dev/rl-testbed"
SINK_MONITOR = "rl_testbed_null.monitor"
PREROLL_FRAMES = 50
ENCODERS = {
    "x264": ["-c", "libx264", "-p", "crf=12", "-p", "preset=veryfast"],
    "nvenc": [
        "-c",
        "h264_nvenc",
        "-p",
        "preset=p5",
        "-p",
        "tune=hq",
        "-p",
        "rc=constqp",
        "-p",
        "qp=18",
    ],
}
POSTROLL_FRAMES = 20


def testbed_env():
    # rl-testbed runs rcon.py with the first python3 on PATH, which needs websockets;
    # this script's virtualenv does not have it.
    env = dict(os.environ)
    venv = env.pop("VIRTUAL_ENV", None)
    if venv:
        env["PATH"] = os.pathsep.join(
            entry for entry in env["PATH"].split(os.pathsep) if not entry.startswith(venv)
        )
    return env


def sh(*args, **kwargs):
    return subprocess.run(args, capture_output=True, text=True, env=testbed_env(), **kwargs)


def bakkesmod_log():
    config = json.load(open(pathlib.Path.home() / ".config/heroic/GamesConfig/Sugar.json"))
    prefix = pathlib.Path(config["Sugar"]["winePrefix"])
    return prefix / "pfx/drive_c/users/steamuser/AppData/Roaming/bakkesmod/bakkesmod/bakkesmod.log"


LOG = bakkesmod_log()


def rcon(*commands):
    result = sh(str(TESTBED), "rcon", *commands)
    if result.returncode != 0:
        raise SystemExit(f"rcon failed: {result.stderr.strip()}")


def log_size():
    return LOG.stat().st_size


def log_since(offset):
    with open(LOG, "rb") as handle:
        handle.seek(offset)
        return handle.read().decode("utf-8", "replace")


def wait_for_log(offset, needle, timeout):
    deadline = time.time() + timeout
    while time.time() < deadline:
        text = log_since(offset)
        for line in text.splitlines():
            if needle in line:
                return line
        time.sleep(0.05)
    raise SystemExit(f"timed out waiting for log line containing {needle!r}")


def quote(value):
    value = str(value)
    return f'"{value}"' if (" " in value or not value) else value


def wine_path(path):
    return "Z:" + str(path).replace("/", "\\")


def wayland_display():
    result = sh(str(TESTBED), "status")
    for line in result.stdout.splitlines():
        if line.startswith("sway:"):
            parts = line.split()
            if len(parts) >= 3:
                return parts[2]
    raise SystemExit("the test-bed compositor is not running")


def wf_recorder():
    return paths.tool("wf-recorder")


current_replay = None


def load_replay(path):
    global current_replay
    if current_replay == path:
        return
    # A replay that has played to its end refuses a new one until it is rewound.
    rcon("subtr_actor_director set play_from 30")
    time.sleep(1.0)
    offset = log_size()
    result = sh(str(TESTBED), "replay", path)
    if result.returncode != 0:
        raise SystemExit(result.stderr.strip())
    wait_for_log(offset, "replay annotations from", 90)
    # The viewer's HUD and camera objects appear a little after the map loads.
    for _ in range(60):
        offset = log_size()
        rcon("subtr_actor_director status")
        time.sleep(0.5)
        if "director: frame=" in log_since(offset):
            break
    else:
        raise SystemExit("the replay viewer never became ready")
    current_replay = path


def check_focus(log, player):
    """Fail the take unless the status logged at the shot's start shows `player` in focus."""
    focus = None
    ids = {}
    for line in log.splitlines():
        if "director: frame=" in line and " focus=" in line:
            focus = line.split(" focus=", 1)[1].split(" fov=", 1)[0]
        elif "director: player team=" in line:
            name, ident = line.split(" name=", 1)[1].rsplit(" id=", 1)
            ids[name] = ident.strip()
    if focus is None or player not in ids:
        raise SystemExit(f"no focus report for {player}")
    if focus != "Player_" + ids[player]:
        raise SystemExit(f"focus is {focus}, wanted {player}")


def record_shot(shot, recorder, display, force, encoder):
    out = RAW / f"{shot['id']}.mkv"
    sidecar = RAW / f"{shot['id']}.json"
    if out.exists() and sidecar.exists() and not force:
        print(f"{shot['id']}: already captured")
        return
    load_replay(str(paths.replay(shot["replay"])))
    start = int(shot["start_frame"])
    end = int(shot["end_frame"])
    hud = {"replay_hud": 0, "match_hud": 1, "names": 1, **shot.get("hud", {})}
    commands = [
        "subtr_actor_director clear",
        "subtr_actor_director set slomo 1",
        "subtr_actor_director set sync 1",
    ]
    commands += [f"subtr_actor_director set {key} {value}" for key, value in hud.items()]
    if shot.get("player"):
        commands.append(f"subtr_actor_director set player {quote(shot['player'])}")
    commands.append(f"subtr_actor_director set camera {shot.get('camera', 'PlayerView')}")
    for key, value in shot.get("set", {}).items():
        commands.append(f"subtr_actor_director set {key} {quote(value)}")
    for cue in shot.get("cues", []):
        frame, key, value, *ramp = cue
        commands.append(
            f"subtr_actor_director cue {int(frame)} {key} {quote(value)} {ramp[0] if ramp else 0}"
        )
    # A freshly loaded viewer can reset its focus, so claim it again once playing.
    for lead in (30, 12):
        if shot.get("player"):
            commands.append(
                f"subtr_actor_director cue {start - lead} player {quote(shot['player'])}"
            )
        commands.append(
            f"subtr_actor_director cue {start - lead} camera {shot.get('camera', 'PlayerView')}"
        )
    commands.append(f'subtr_actor_director cue {start + 2} exec "subtr_actor_director status"')
    commands.append(f"subtr_actor_director cue {end + POSTROLL_FRAMES} mark shot_end_{shot['id']}")
    commands.append(f"subtr_actor_director cue {end + POSTROLL_FRAMES} slomo 1")
    rcon(*commands)

    out.unlink(missing_ok=True)
    env = dict(os.environ, WAYLAND_DISPLAY=display)
    process = subprocess.Popen(
        [
            recorder,
            "-o",
            "HEADLESS-1",
            "-r",
            "60",
            f"--audio={SINK_MONITOR}",
            *ENCODERS[encoder],
            "-x",
            "yuv420p",
            "-f",
            str(out),
        ],
        env=env,
        stdout=subprocess.DEVNULL,
        stderr=subprocess.DEVNULL,
    )
    time.sleep(1.0)
    offset = log_size()
    rcon(f"subtr_actor_director set play_from {max(0, start - PREROLL_FRAMES)}")
    try:
        wait_for_log(offset, f"mark shot_end_{shot['id']}", shot.get("timeout", 120))
        time.sleep(0.4)
    finally:
        process.send_signal(signal.SIGINT)
        process.wait(timeout=30)
    rcon("subtr_actor_director clear", "subtr_actor_director set slomo 1")
    if shot.get("player"):
        check_focus(log_since(offset), shot["player"])

    rows = syncstrip.decode(str(out))
    frames = [row["replay_frame"] for row in rows if row["replay_frame"] is not None]
    if not frames or min(frames) > start or max(frames) < end:
        raise SystemExit(f"{shot['id']}: capture does not cover frames {start}..{end}")
    json.dump({"shot": shot, "sync": rows}, open(sidecar, "w"))
    print(
        f"{shot['id']}: {len(rows)} video frames, replay frames {min(frames)}..{max(frames)}",
        flush=True,
    )


def main():
    args = [arg for arg in sys.argv[1:] if not arg.startswith("--")]
    force = "--force" in sys.argv
    encoder = "nvenc" if "--nvenc" in sys.argv else "x264"
    shots = json.load(open(args[0]))
    wanted = set(args[1:])
    RAW.mkdir(parents=True, exist_ok=True)
    recorder = wf_recorder()
    display = wayland_display()
    failed = []
    for shot in shots:
        if wanted and shot["id"] not in wanted:
            continue
        for attempt in range(3):
            try:
                record_shot(shot, recorder, display, force, encoder)
                break
            except SystemExit as error:
                # Seeks occasionally land before the viewer is ready; reload and retry.
                print(f"{shot['id']}: attempt {attempt + 1} failed: {error}", flush=True)
                global current_replay
                current_replay = None
        else:
            failed.append(shot["id"])
    if failed:
        raise SystemExit("failed shots: " + ", ".join(failed))


if __name__ == "__main__":
    main()
