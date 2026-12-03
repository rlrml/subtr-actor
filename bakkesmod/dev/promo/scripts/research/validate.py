from collections import Counter
import json
import math

from ballchasing import SRC, WORK
from mine import (
    PRIORITY,
    STREAMS,
    end,
    load_replays,
    player_id,
    player_name,
    start,
    stream,
    tags,
    team,
)
from shortlist import compact

rows = json.loads((SRC / "research/candidates.json").read_text())
replays = {row["id"]: (row, events) for row, events in load_replays()}
assert len({entry["id"] for entry in rows}) == len(rows)
for entry in rows:
    rid = entry["ballchasing_id"]
    assert entry["replay"] == f"replays/{rid}.replay"
    assert (WORK / entry["replay"]).is_file()
    assert entry["ballchasing_url"] == f"https://ballchasing.com/replay/{rid}"
    for field in ("player", "event_name", "date", "map", "why"):
        assert entry[field], (entry["id"], field)
    a, b, key = (entry[field] for field in ("clip_start", "clip_end", "key_time"))
    assert math.isfinite(a) and math.isfinite(b) and 5 <= b - a <= 9 and a <= key <= b, entry["id"]
    row, events = replays[rid]
    if entry["goal_time"] is not None:
        assert a <= entry["goal_time"] <= b
        goal = next(
            event
            for event in events
            if stream(event) == "goal_context" and abs(end(event) - entry["goal_time"]) <= 0.001
        )
        assert tags(goal) == entry["goal_tags"]
    expected = [
        compact(event, entry["player"])
        for event in events
        if stream(event) in STREAMS
        and player_id(event)
        and start(event) <= b
        and end(event) >= a
        and player_name(event, row) == entry["player"]
        and team(event) == entry["team"]
    ]
    assert expected == entry["events"], entry["id"]
    visible = {event["stream"] for event in entry["events"]}
    assert set(entry["mechanics"]) <= visible, entry["id"]
    if entry["confidence"] == "verified":
        assert entry["primary_mechanic"] in entry["mechanics"], entry["id"]
    else:
        assert entry["track"] == "iconic" and entry["confidence"] == "label-missing"
    if entry["track"] == "mined":
        assert entry["confidence"] == "verified"
counts = Counter((entry["track"], entry["confidence"]) for entry in rows)
coverage = Counter(entry["primary_mechanic"] for entry in rows if entry["track"] == "mined")
assert all(coverage[kind] >= 3 for kind in PRIORITY), coverage
markdown = (SRC / "research/candidates.md").read_text()
assert sum(line.startswith(("| Iconic | ", "| Mined | ")) for line in markdown.splitlines()) == len(
    rows
)
assert len(list((WORK / "replays").glob("*.replay"))) <= 150
print("Candidates", dict(counts))
print("Mined per mechanic", dict(coverage))
print("Replay parses", len(replays))
