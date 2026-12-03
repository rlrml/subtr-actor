#!/usr/bin/env python3
"""Turn the edit plan (replay seconds) into director shots (replay frames).

Usage: plan.py <plan.json> <shots.json>

A plan clip names a candidate from candidates.json and may override `start`,
`end` (replay seconds), `player`, `camera`, and give `slomo` windows as
[from_seconds, to_seconds, speed] triples.
"""

import bisect
import json
import pathlib
import subprocess
import sys

import paths

CACHE = paths.WORK / "edit/frame-times"
RAMP_IN_FRAMES = 5
RAMP_OUT_FRAMES = 7


def frame_times(replay):
    """Sorted (time, frame) samples for a replay."""
    CACHE.mkdir(parents=True, exist_ok=True)
    cache = CACHE / (pathlib.Path(replay).stem + ".json")
    if cache.exists():
        return json.load(open(cache))
    out = subprocess.run(
        [str(paths.DUMP), str(paths.replay(replay)), "movement", "touch", "ball_proximity"],
        capture_output=True,
        text=True,
        check=True,
    ).stdout
    samples = {}
    for line in out.splitlines():
        timing = json.loads(line)["meta"]["timing"]
        if timing["type"] == "moment":
            samples[timing["frame"]] = timing["time"]
        else:
            samples[timing["start_frame"]] = timing["start_time"]
            samples[timing["end_frame"]] = timing["end_time"]
    pairs = sorted((time, frame) for frame, time in samples.items())
    json.dump(pairs, open(cache, "w"))
    return pairs


def to_frame(pairs, seconds):
    times = [pair[0] for pair in pairs]
    index = bisect.bisect_left(times, seconds)
    if index <= 0:
        return pairs[0][1]
    if index >= len(pairs):
        return pairs[-1][1]
    (t0, f0), (t1, f1) = pairs[index - 1], pairs[index]
    if t1 == t0:
        return f0
    rate = frame_rate(pairs)
    if (f1 - f0) / (t1 - t0) < 0.75 * rate:
        # The clock jumps across a goal's replay; frames keep their rate up to the jump.
        return min(f1, round(f0 + (seconds - t0) * rate))
    return round(f0 + (f1 - f0) * (seconds - t0) / (t1 - t0))


def frame_rate(pairs):
    """Recorded frames per second, from closely spaced samples."""
    rates = sorted(
        (f1 - f0) / (t1 - t0) for (t0, f0), (t1, f1) in zip(pairs, pairs[1:]) if 0 < t1 - t0 < 0.5
    )
    return rates[len(rates) // 2]


def main():
    plan = json.load(open(sys.argv[1]))
    candidates = {c["id"]: c for c in json.load(open(paths.SRC / "research/candidates.json"))}
    shots = []
    for clip in plan["clips"]:
        candidate = candidates.get(clip.get("candidate"), {})
        replay = clip.get("replay", candidate.get("replay"))
        pairs = frame_times(replay)
        start = clip.get("start", candidate.get("clip_start"))
        end = clip.get("end", candidate.get("clip_end"))
        cues = []
        for begin, finish, speed in clip.get("slomo", []):
            cues.append([to_frame(pairs, begin), "slomo", str(speed), RAMP_IN_FRAMES])
            cues.append([to_frame(pairs, finish), "slomo", "1", RAMP_OUT_FRAMES])
        for seconds, key, value in clip.get("cues", []):
            cues.append([to_frame(pairs, seconds), key, str(value)])
        shots.append(
            {
                "id": clip["id"],
                "replay": replay,
                "player": clip.get("player", candidate.get("player")),
                "camera": clip.get("camera", "PlayerView"),
                "start_frame": to_frame(pairs, start),
                "end_frame": to_frame(pairs, end),
                "cues": sorted(cues, key=lambda cue: cue[0]),
                "hud": clip.get("hud", {}),
                "set": clip.get("set", {}),
                "seconds": {"start": start, "end": end},
            }
        )
    json.dump(shots, open(sys.argv[2], "w"), indent=1)
    for shot in shots:
        print(shot["id"], shot["start_frame"], shot["end_frame"], shot["player"])


if __name__ == "__main__":
    main()
