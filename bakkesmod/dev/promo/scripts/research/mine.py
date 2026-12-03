import argparse
from collections import Counter
from concurrent.futures import ThreadPoolExecutor
import json
import re
import subprocess

from ballchasing import DUMP, UUID, WORK

STREAMS = (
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
    "center",
    "wall_aerial",
)
PRIORITY = (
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
)
GOAL_TAG = {
    "flip_reset": "flip_reset_goal",
    "double_tap": "double_tap_goal",
    "ceiling_shot": "ceiling_shot_goal",
    "air_dribble": "air_dribble_goal",
    "flick": "flick_goal",
    "wall_aerial_shot": "wall_aerial_shot_goal",
    "one_timer": "one_timer_goal",
    "pass": "passing_goal",
    "half_volley": "half_volley_goal",
    "bump": "bump_goal",
    "demolition": "demo_goal",
}
RAW = WORK / "raw"


def payload(event):
    return event["payload"]["payload"]


def stream(event):
    return event["meta"]["stream"]


def start(event):
    timing = event["meta"]["timing"]
    return timing.get("time", timing.get("start_time"))


def end(event):
    timing = event["meta"]["timing"]
    return timing.get("time", timing.get("end_time"))


def key_time(event):
    if stream(event) in {"air_dribble", "ball_carry", "speed_flip"}:
        return start(event)
    return end(event)


def team(event):
    return "blue" if event["meta"]["team_is_team_0"] else "orange"


def player_id(event):
    primary = event["meta"].get("primary_player")
    if not primary:
        return None
    platform, value = next(iter(primary.items()))
    if isinstance(value, dict):
        value = value.get("online_id", value.get("id"))
    return platform.lower(), str(value).lower()


def identity(player):
    source = player.get("id") or {}
    return source.get("platform", "").lower(), str(source.get("id", "")).lower()


def roster(row):
    return {
        identity(player): (player["name"], side)
        for side in ("blue", "orange")
        for player in row[side].get("players", [])
    }


def player_name(event, row):
    name, side = roster(row).get(player_id(event), (None, None))
    if name is None and player_id(event) is not None:
        players = row[team(event)].get("players", [])
        if len(players) == 1:
            return players[0]["name"]
    if name is not None and side != team(event):
        raise ValueError(f"Team disagreement for {name} in {row['id']}")
    return name


def tags(goal):
    return [item["kind"] for item in payload(goal).get("tags", [])] if goal else []


def dump(path):
    log_path = RAW / f"{path.stem}.jsonl"
    error_path = RAW / f"{path.stem}.error"
    if error_path.exists():
        return
    stream_list = log_path.with_suffix(".streams")
    if (
        log_path.exists()
        and stream_list.exists()
        and stream_list.read_text().split() == list(STREAMS)
    ):
        return
    with log_path.with_suffix(".tmp").open("w") as output:
        try:
            run = subprocess.run(
                [str(DUMP), str(path), *STREAMS, "goal_context", "touch", "goal"],
                stdout=output,
                stderr=subprocess.PIPE,
                text=True,
                timeout=120,
            )
            error = run.stderr.strip() if run.returncode else None
        except subprocess.TimeoutExpired:
            error = "Detector exceeded 120s"
    if error:
        log_path.with_suffix(".tmp").unlink()
        error_path.write_text(error + "\n")
        print(path.stem, error.splitlines()[0], flush=True)
    else:
        log_path.with_suffix(".tmp").replace(log_path)
        stream_list.write_text(" ".join(STREAMS) + "\n")


def known_replays():
    rows = {}
    for path in sorted((WORK / "work").glob("*.json")):
        doc = json.loads(path.read_text())
        for row in doc if isinstance(doc, list) else [doc]:
            if "blue" in row and "orange" in row and UUID.fullmatch(row["id"]):
                rows.setdefault(row["id"], row)
    return rows


def inspect(row, events):
    goals = [event for event in events if stream(event) == "goal_context"]
    print(row["id"], row.get("replay_title", row.get("title")))
    for goal in goals:
        who = player_id(goal)
        near = [
            f"{stream(event)}:{start(event):.2f}"
            + (f"–{end(event):.2f}" if start(event) != end(event) else "")
            for event in events
            if stream(event) in STREAMS
            and player_id(event) == who
            and end(goal) - 6.8 <= end(event) <= end(goal) + 0.15
        ]
        last = payload(goal).get("scorer_last_touch") or {}
        print(
            f"  {end(goal):7.3f} {player_name(goal, row) or who} "
            f"(touch {last.get('time', 0):.3f}; "
            f"{payload(goal).get('ball_speed_at_goal', 0):.0f} uu/s)",
            " ".join(tags(goal)),
            "|",
            " ".join(near),
        )


def load_replays():
    for replay_id, row in known_replays().items():
        path = RAW / f"{replay_id}.jsonl"
        if path.is_file():
            yield row, [json.loads(line) for line in path.read_text().splitlines()]


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("mode", choices=["dump", "goals", "counts"])
    parser.add_argument("pattern", nargs="?", default=".")
    args = parser.parse_args()
    if args.mode == "dump":
        with ThreadPoolExecutor(max_workers=4) as pool:
            list(pool.map(dump, sorted((WORK / "replays").glob("*.replay"))))
        return
    regex = re.compile(args.pattern, flags=re.I)
    counts = Counter()
    goal_counts = Counter()
    for row, events in load_replays():
        if regex.search(" ".join((row["id"], row.get("replay_title", row.get("title", ""))))):
            if args.mode == "goals":
                inspect(row, events)
            counts.update(stream(event) for event in events)
            goal_counts.update(
                tag for event in events if stream(event) == "goal_context" for tag in tags(event)
            )
    if args.mode == "counts":
        print("Events", counts)
        print("Goal tags", goal_counts)


if __name__ == "__main__":
    main()
