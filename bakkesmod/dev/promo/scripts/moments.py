#!/usr/bin/env python3
"""List mechanic events and goals in a replay with replay frames.

Usage: moments.py <replay> [--all]
"""

import json
import subprocess
import sys

import paths

DUMP = paths.DUMP
MECHANICS = [
    "flip_reset",
    "double_tap",
    "ceiling_shot",
    "air_dribble",
    "flick",
    "wall_aerial_shot",
    "one_timer",
    "pass",
    "half_volley",
    "speed_flip",
    "wavedash",
    "half_flip",
    "dodge_reset",
    "ball_carry",
    "bump",
    "demolition",
    "backboard",
    "wall_aerial",
    "goal_context",
]
QUIET = {"speed_flip", "wavedash", "half_flip", "bump", "backboard", "pass", "half_volley"}


def player_name(player, names):
    if player is None:
        return "-"
    key = json.dumps(player, sort_keys=True)
    return names.get(key, key[:24])


def load(replay, streams=MECHANICS):
    out = subprocess.run(
        [str(DUMP), replay, *streams, "core_player"], capture_output=True, text=True, check=True
    ).stdout
    events = [json.loads(line) for line in out.splitlines()]
    names = {}
    for event in events:
        payload = event["payload"].get("payload", {})
        for key in ("player", "player_id", "scorer"):
            value = payload.get(key)
            if isinstance(value, dict):
                for inner in value.values():
                    if isinstance(inner, dict) and "name" in inner:
                        names[json.dumps(value, sort_keys=True)] = inner["name"]
        if event["meta"]["stream"] == "core_player" and "name" in payload:
            names[json.dumps(payload.get("player"), sort_keys=True)] = payload["name"]
    return events, names


def timing(event):
    t = event["meta"]["timing"]
    if t["type"] == "moment":
        return t["frame"], t["frame"], t["time"]
    return t["start_frame"], t["end_frame"], t["start_time"]


if __name__ == "__main__":
    events, names = load(sys.argv[1])
    show_all = "--all" in sys.argv
    for event in sorted(events, key=lambda e: timing(e)[0]):
        stream = event["meta"]["stream"]
        if stream == "core_player" or (stream in QUIET and not show_all):
            continue
        start, end, time_s = timing(event)
        payload = event["payload"].get("payload", {})
        extra = ""
        if stream == "goal_context":
            tags = [
                tag.get("kind", tag) if isinstance(tag, dict) else tag
                for tag in payload.get("tags", [])
            ]
            extra = "GOAL tags=" + ",".join(map(str, tags))
            who = player_name(payload.get("scorer"), names)
        else:
            who = player_name(event["meta"].get("primary_player"), names)
            if "duration" in payload:
                extra = f"dur={payload['duration']:.2f}"
            if event["meta"].get("confidence") is not None:
                extra += f" conf={event['meta']['confidence']:.2f}"
        print(f"{start:6d}-{end:<6d} {time_s:8.2f}s {stream:17s} {who:20s} {extra}")
