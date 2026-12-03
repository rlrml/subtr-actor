from collections import Counter, defaultdict
import json
import re

from ballchasing import SRC, WORK
from mine import (
    GOAL_TAG,
    PRIORITY,
    RAW,
    STREAMS,
    end,
    key_time,
    load_replays,
    payload,
    player_id,
    player_name,
    start,
    stream,
    tags,
    team,
)

EDIT = SRC / "research/iconic.json"
HEADLINES = set(PRIORITY[:5])
MAP_NAMES = {
    "utopiastadium_dusk_p": "Utopia Coliseum (Dusk)",
    "outlaw_p": "Deadeye Canyon",
    "outlaw_oasis_p": "Deadeye Canyon (Oasis)",
    "park_p": "Beckwith Park",
    "cs_p": "Champions Field",
    "paname_dusk_p": "Parc de Paris",
    "uf_night_p": "Urban Central (Night)",
}
STAGES = {
    "worlds26": (
        "RLCS 2026 World Championship",
        {
            "P-M": "grand final",
            "P-L": "semifinal",
            "P-K": "semifinal",
            "P-J": "lower playoff",
            "P-B": "upper quarterfinal",
            "P-A": "upper quarterfinal",
            "1v1-C": "1v1 grand final",
        },
    ),
    "paris26": (
        "RLCS 2026 Paris Major",
        {
            "P-M": "grand final",
            "P-L": "semifinal",
            "P-K": "semifinal",
            "P-C": "playoffs",
        },
    ),
    "boston26": (
        "RLCS 2026 Boston Major",
        {
            "P-I": "grand final",
            "P-H": "semifinal",
            "P-G": "semifinal",
            "P-A": "quarterfinal",
            "P-E": "lower quarterfinal",
            "P-C": "lower round 1",
            "M": "group stage",
            "E": "group stage",
        },
    ),
    "worlds25": ("RLCS 2025 World Championship", {"P-I": "grand final"}),
    "copenhagen24": (
        "RLCS 2024 Copenhagen Major",
        {
            "P-D": "quarterfinal",
            "P-F": "semifinal",
            "P-G": "grand final",
        },
    ),
    "na24": ("RLCS 2024 NA Open Qualifier 3", {"P-G": "grand final"}),
    "worlds23": ("RLCS 2022–23 World Championship", {"P-G": "grand final", "P-F": "semifinal"}),
    "boston23": (
        "RLCS 2022–23 Boston Spring Major",
        {
            "P": "grand final, first series",
            "Q": "grand final, bracket reset",
            "AD": "lower semifinal",
            "AE": "lower final",
        },
    ),
    "london22": ("RLCS 2021–22 London Spring Major", {"BR": "grand final, bracket reset"}),
}


def slug(string):
    return re.sub(r"[^a-z0-9]+", "-", string.lower()).strip("-")


def event_name(row):
    title = row.get("replay_title", row.get("title", ""))
    if title.startswith("nrg-dig-2."):
        return f"RLCS Season 5 Worlds · grand final, bracket reset · NRG vs Dignitas · G{title[-1]}"
    if row["id"] == "00842343-8cfd-4330-bc69-4defab69ab88":
        return "RLCS Season 4 Worlds · lower final · Method vs Cloud9 · G4"
    date = row["date"][:10]
    if title.startswith("WORLDS "):
        season = "worlds26" if date.startswith("2026") else "worlds25"
    elif title.startswith("WC Main Event "):
        season = "worlds23"
    elif title.startswith("MAJOR_2 "):
        season = "paris26"
    elif title.startswith("MAJOR_1 "):
        season = "boston26" if date.startswith("2026") else "copenhagen24"
    elif title.startswith("NA P-G "):
        season = "na24"
    elif "2023-07-09" in title:
        season = "boston23"
    elif "2022-07-03" in title:
        season = "london22"
    elif any(group["id"] == "europe-freestyle-3zordkwvwc" for group in row.get("groups", [])):
        return "Europe Freestyle · " + title.rsplit(" 2021-", 1)[0]
    elif any(group["id"] == "freestyle-xuoixf8gg8" for group in row.get("groups", [])):
        blue, orange = (row[side]["players"][0]["name"] for side in ("blue", "orange"))
        return f"Private freestyle 1v1 · {blue} vs {orange}"
    else:
        return row.get("playlist_name") or row.get("playlist_id") or title
    match = re.search(r"([A-Z][A-Z0-9.]* vs [A-Z][A-Z0-9.]*)\s+(?:BR )?(G\d+)", title)
    tournament, stages = STAGES[season]
    stage = next(
        (
            label
            for code, label in stages.items()
            if re.search(rf"(?:^|\s){re.escape(code)}\s", title)
        ),
        None,
    )
    return " · ".join(part for part in (tournament, stage, *match.groups()) if part)


def compact(event, label):
    timing = event["meta"]["timing"]
    times = {
        field: timing[field] for field in ("time", "start_time", "end_time") if field in timing
    }
    return {"stream": stream(event), **times, "player": label}


def raw_clip(row, events, main, player, key, clip_start, clip_end, goal, related, why, **extra):
    name = player_name(player, row)
    assert name and 5 <= clip_end - clip_start <= 9
    player_events = [
        compact(event, name)
        for event in events
        if stream(event) in STREAMS
        and player_id(event) == player_id(player)
        and start(event) <= clip_end
        and end(event) >= clip_start
    ]
    labels = list(
        dict.fromkeys(
            stream(event)
            for event in related
            if stream(event) in STREAMS and start(event) <= clip_end and end(event) >= clip_start
        )
    )
    data = {
        "id": extra.pop("id", f"{slug(main)}-{slug(name)}-{row['id'][:8]}-{int(key * 100)}"),
        "track": extra.pop("track", "mined"),
        "replay": f"replays/{row['id']}.replay",
        "ballchasing_id": row["id"],
        "ballchasing_url": f"https://ballchasing.com/replay/{row['id']}",
        "event_name": event_name(row),
        "date": row["date"][:10],
        "map": row.get("map_name") or MAP_NAMES.get(row["map_code"], row["map_code"]),
        "player": name,
        "team": team(player),
        "mechanics": labels,
        "goal_tags": tags(goal),
        "key_time": key,
        "clip_start": clip_start,
        "clip_end": clip_end,
        "goal_time": end(goal) if goal else None,
        "events": player_events,
        "why": why,
        "confidence": extra.pop("confidence", "verified"),
        "primary_mechanic": main,
    }
    return data | extra


def bounds(begin, finish, key, goal=None):
    finish = max(finish, end(goal) if goal else key)
    tail = min(0.95, max(0.45, 8.6 - (finish - begin))) if goal else 1.0
    finish += tail
    begin = max(0, min(begin - 1.7, finish - 5.5))
    if finish - begin > 8.9:
        begin = max(0, min(key - 0.32, finish - 8.9))
        finish = min(finish, begin + 8.9)
    finish = max(finish, begin + 5.5)
    return round(begin, 3), round(finish, 3)


def event_links(goal, label):
    for tag in payload(goal).get("tags", []):
        if tag["kind"] == GOAL_TAG.get(label):
            yield tag["metadata"]


def associate(main, touch_events, goals):
    best = None
    best_rank = 0
    who = player_id(main)
    label = stream(main)
    for goal in goals:
        gap = end(goal) - end(main)
        last_touch = payload(goal).get("scorer_last_touch") or {}
        if not -1.0 <= gap <= 4.0 or abs(end(goal) - start(main)) > 8.0:
            continue
        exact_touch = abs(last_touch.get("time", -99) - end(main)) < 0.20
        if label == "pass":
            same_goal = who == player_id(goal) or payload(main).get("receiver") == goal["meta"].get(
                "primary_player"
            )
        else:
            same_goal = who == player_id(goal)
        if not same_goal and label not in {"bump", "demolition"}:
            continue
        if not same_goal and team(goal) != team(main):
            continue
        evidence = [
            ev
            for link in event_links(goal, label)
            for ev in link.get("evidence", [])
            if ev["kind"] == label and ev.get("player") == main["meta"]["primary_player"]
        ]
        linked = any(start(main) - 0.18 <= ev["time"] <= end(main) + 0.18 for ev in evidence)
        between = [
            item
            for item in touch_events
            if end(main) + 0.16 <= start(item) < end(goal) - 0.1 and player_id(item) != who
        ]
        tagged = GOAL_TAG.get(label) in tags(goal)
        close = 0 <= gap <= 2.15 and not between
        if linked or (tagged and (exact_touch or close)):
            rank = 4 if linked else 3
        elif (
            label
            in {"ball_carry", "wavedash", "half_flip", "speed_flip", "dodge_reset", "backboard"}
            and same_goal
            and close
        ):
            rank = 2
        elif (
            label in HEADLINES | {"wall_aerial_shot", "one_timer", "pass", "half_volley"}
            and exact_touch
            and 0 <= gap <= 2.7
        ):
            rank = 2
        else:
            continue
        if rank > best_rank:
            best = goal
            best_rank = rank
    return best, best_rank


def neighbors(main, events, goal):
    who = player_id(main)
    a, b = start(main), end(main)
    finish = end(goal) if goal else b
    combined = [main]
    for event in events:
        other = stream(event)
        if event is main or player_id(event) != who or other not in PRIORITY:
            continue
        overlaps = a - 0.45 <= end(event) and start(event) <= max(b + 0.42, finish)
        if not overlaps:
            continue
        if goal and GOAL_TAG.get(other) in tags(goal) and other not in {"bump", "demolition"}:
            combined.append(event)
        elif other in {
            "air_dribble",
            "ball_carry",
            "flip_reset",
            "dodge_reset",
            "double_tap",
            "ceiling_shot",
            "wall_aerial_shot",
            "backboard",
            "half_volley",
        }:
            if a - 0.20 <= end(event) <= b + 0.40 or start(event) <= b <= end(event):
                combined.append(event)
        elif abs(key_time(event) - key_time(main)) < 0.25:
            combined.append(event)
    return sorted(combined, key=lambda event: (start(event), end(event)))


def score_event(event, goal, rank, linked, row):
    p = payload(event)
    label = stream(event)
    weight = 12 * rank + (6 if goal else 0)
    if row["date"].startswith("2026"):
        weight += 2
    if goal:
        weight += min(4, payload(goal).get("ball_speed_at_goal", 0) / 850)
    if label == "air_dribble":
        weight += min(26, 3.5 * p["duration"] + 1.3 * p.get("air_touch_count", 0))
    if label == "flick":
        weight += 9 * p["confidence"] + min(5, p["ball_speed_change"] / 400)
        if goal and end(goal) - end(event) <= 2.0:
            weight += 3
    if label == "ceiling_shot":
        weight += 8 * p["confidence"] + min(4, p.get("ball_speed_change", 0) / 650)
    if label == "flip_reset":
        weight += min(16, 8 * (sum(stream(item) == "flip_reset" for item in linked) - 1))
    if label == "double_tap":
        weight += 4 * any(stream(item) in {"flip_reset", "ceiling_shot"} for item in linked)
    if label == "ball_carry":
        weight += min(18, 4 * p["duration"])
    if label == "dodge_reset":
        weight += 4 * p.get("used", False)
    return weight


def pretty(label):
    return label.replace("_", " ")


def describe(event, goal, rank, linked, row):
    label = stream(event)
    p = payload(event)
    who = player_name(event, row)
    duration = end(event) - start(event)
    if label == "air_dribble":
        moves = f"carries the ball in the air for {p['duration']:.1f} s across {p.get('air_touch_count', 0)} aerial touches"
    elif label == "ball_carry":
        moves = f"keeps the ball close for a {p['duration']:.1f} s carry"
    elif label == "flick":
        kind = p["kind"].replace("_", " ")
        moves = f"launches a {kind} flick with detector confidence {p['confidence']:.2f}"
        if goal:
            moves += f", {end(goal) - end(event):.2f} s before the finish"
    elif label == "flip_reset":
        resets = sum(stream(item) == "flip_reset" for item in linked)
        moves = (
            f"chains {resets} confirmed flip resets in one aerial sequence"
            if resets > 1
            else "takes a ball reset and uses the fresh dodge in the air"
        )
    elif label == "ceiling_shot":
        moves = f"contacts the ceiling and strikes the ball {duration:.2f} s later"
    elif label == "double_tap":
        moves = f"reaches the backboard rebound in {duration:.2f} s for the second touch"
    elif label == "wall_aerial_shot":
        moves = f"launches off the wall for the follow-up aerial touch {duration:.2f} s later"
    elif label == "one_timer":
        moves = "hits the incoming pass first-time"
    elif label == "pass":
        moves = f"plays a {p.get('pass_kind', 'team').replace('_', ' ')} pass into the scoring lane"
    elif label == "half_volley":
        moves = "hits the ball just after the bounce"
    elif label == "backboard":
        moves = "puts the ball off the opponent’s backboard and creates a follow-up"
    elif label == "dodge_reset":
        moves = (
            "refreshes a dodge from contact with the ball"
            if p.get("on_ball")
            else "refreshes a dodge from surface contact"
        )
        if p.get("used"):
            moves += " and uses it"
    elif label == "speed_flip":
        moves = "uses a speed flip to build speed on the approach"
    elif label == "wavedash":
        moves = "wavedashes into the next touch"
    elif label == "half_flip":
        moves = "uses a half-flip to rotate into the play"
    elif label == "bump":
        moves = "bumps the other car"
    elif label == "demolition":
        moves = "demolishes the other car"
    if goal and label != "flick":
        if player_id(event) == player_id(goal):
            moves += " before scoring"
        else:
            moves += f" before {player_name(goal, row)} scores"
    return f"{who} {moves}."


def ranked_events(replays):
    pool = defaultdict(list)
    for row, events in replays:
        goals = [event for event in events if stream(event) == "goal_context"]
        touches = [event for event in events if stream(event) == "touch"]
        relevant = [event for event in events if stream(event) in STREAMS]
        reset_spans = defaultdict(list)
        for item in relevant:
            if stream(item) == "flip_reset":
                reset_spans[player_id(item)].append(item)
        for event in relevant:
            label = stream(event)
            if label not in PRIORITY:
                continue
            p = payload(event)
            if not player_name(event, row):
                continue
            goal, rank = associate(event, touches, goals)
            if label == "flick" and p["confidence"] < 0.62:
                continue
            if label == "pass" and not goal:
                continue
            if label in {"bump", "demolition"} and not goal:
                continue
            if label == "air_dribble" and not goal and p["duration"] < 2.1:
                continue
            linked = neighbors(event, relevant, goal)
            if label == "flip_reset":
                a = start(event)
                for reset in reset_spans[player_id(event)]:
                    if reset is event or not 0.50 <= abs(start(reset) - a) <= 3.2:
                        continue
                    lo, hi = sorted((a, start(reset)))
                    if any(
                        lo + 0.10 < start(touch) < hi - 0.10
                        and (
                            player_id(touch) != player_id(event)
                            or {"group": "surface", "value": "ground"}
                            in payload(touch).get("tags", [])
                        )
                        for touch in touches
                    ):
                        continue
                    if reset not in linked:
                        linked.append(reset)
            if not goal and label in {
                "wavedash",
                "half_flip",
                "speed_flip",
                "half_volley",
                "backboard",
            }:
                next_touches = [
                    t
                    for t in touches
                    if player_id(t) == player_id(event) and 0 <= start(t) - end(event) <= 1.3
                ]
                if not next_touches:
                    continue
                rank += 1
            key = key_time(event)
            clip_start, clip_end = bounds(
                min(start(e) for e in linked), max(end(e) for e in linked), key, goal
            )
            if goal and not (clip_start <= end(goal) <= clip_end):
                continue
            score = score_event(event, goal, rank, linked, row)
            panel = raw_clip(
                row,
                events,
                label,
                event,
                key,
                clip_start,
                clip_end,
                goal,
                linked,
                describe(event, goal, rank, linked, row),
            )
            pool[label].append((score, panel))
    return pool


def iconics(replays, specs):
    by_id = {row["id"]: (row, events) for row, events in replays}
    selected = []
    for spec in specs:
        row, events = by_id[spec["ballchasing_id"]]
        goal = next(
            e for e in events if stream(e) == "goal_context" and abs(end(e) - spec["goal"]) < 0.015
        )
        assert player_name(goal, row).lower() == spec["player"].lower()
        who = player_id(goal)
        wanted = spec.get("matching", {})
        linked = [
            min(
                (e for e in events if stream(e) == label and player_id(e) == who),
                key=lambda e: abs(key_time(e) - time),
            )
            for label, time in wanted.items()
        ]
        assert all(abs(key_time(e) - wanted[stream(e)]) < 0.02 for e in linked), spec["id"]
        key = spec.get("key_time")
        if key is None:
            matching = next((e for e in linked if stream(e) == spec["primary"]), None)
            key = key_time(matching) if matching else payload(goal)["scorer_last_touch"]["time"]
        a, b = spec.get(
            "clip",
            bounds(
                min([key, *(start(e) for e in linked)]),
                max([key, *(end(e) for e in linked)]),
                key,
                goal,
            ),
        )
        selected.append(
            raw_clip(
                row,
                events,
                spec["primary"],
                goal,
                key,
                a,
                b,
                goal,
                linked,
                spec["why"],
                id=spec["id"],
                track="iconic",
                source_url=spec["source"],
                confidence="verified" if spec["primary"] in wanted else "label-missing",
            )
        )
    return selected


def near_duplicate(a, b):
    return (
        a["ballchasing_id"] == b["ballchasing_id"]
        and a["player"] == b["player"]
        and (
            a["goal_time"] is not None
            and a["goal_time"] == b["goal_time"]
            or abs(a["key_time"] - b["key_time"]) <= 2.7
        )
    )


def select(pool, iconic, overrides):
    chosen = list(iconic)
    for label in PRIORITY:
        winners = []
        ranked = sorted(pool[label], key=lambda item: (-item[0], item[1]["id"]))
        preferred = overrides.get(label, [])
        ranked.sort(
            key=lambda item: next(
                (i for i, needle in enumerate(preferred) if item[1]["id"].startswith(needle)),
                len(preferred),
            )
        )
        for _, entry in ranked:
            if any(near_duplicate(entry, prior) for prior in chosen + winners):
                continue
            if sum(entry["ballchasing_id"] == winner["ballchasing_id"] for winner in winners) >= 2:
                continue
            winners.append(entry)
            if len(winners) == (4 if label in HEADLINES else 3):
                break
        for place, entry in enumerate(winners, 1):
            entry["rank_in_mechanic"] = place
        chosen.extend(winners)
    for label in {entry["primary_mechanic"] for entry in iconic}:
        for place, entry in enumerate((e for e in iconic if e["primary_mechanic"] == label), 1):
            entry["rank_in_mechanic"] = place
    return chosen


def render(chosen, dropped):
    fixed = []
    for entry in chosen:
        for label in ("key_time", "goal_time"):
            if entry[label] is not None:
                entry[label] = round(entry[label], 3)
        fixed.append(entry)
    (SRC / "research/candidates.json").write_text(
        json.dumps(fixed, ensure_ascii=False, indent=2) + "\n"
    )
    rows = [
        "# Subtr-actor promo replay candidates",
        "",
        f"The detector parsed {len(list((WORK / 'replays').glob('*.replay'))) - len(list(RAW.glob('*.error')))} "
        "public Ballchasing replays. The pool includes the 2026 Worlds, Paris and Boston final rounds, "
        "the 2026 Worlds 1v1 final, the 2025 Worlds final, historic broadcast highlights and freestyle matches.",
        "",
        "Times are elapsed replay seconds from `timeline_events_dump`. A span’s key time is its defining touch "
        "or the start of a carry or speed flip. The JSON includes the original timing for every mechanic event by "
        "that player that overlaps the clip, so a setup event can start before the suggested cut. "
        "Ranks are within each mechanic and track. “Label missing” marks an identified broadcast play whose primary mechanic stream did not fire.",
        "",
        "| Track | Mechanic | Player | Replay | Key | Clip | Goal | Why |",
        "|---|---|---|---|---:|---:|---:|---|",
    ]
    for entry in chosen:
        goal = f"{entry['goal_time']:.3f}" if entry["goal_time"] is not None else "—"
        track = "Iconic" if entry["track"] == "iconic" else "Mined"
        label = pretty(entry["primary_mechanic"])
        if entry["confidence"] == "label-missing":
            label += " (label missing)"
        why = entry["why"]
        if "source_url" in entry:
            why += f" [Play source]({entry['source_url']})"
        rows.append(
            f"| {track} | {label} | {entry['player']} | [{entry['event_name']}]({entry['ballchasing_url']}) | "
            f"{entry['key_time']:.3f} | {entry['clip_start']:.3f}–{entry['clip_end']:.3f} | {goal} | {why} |"
        )
    rows.extend(["", "## Not found / dropped", ""])
    rows.extend(f"- {line}" for line in dropped)
    for path in sorted(RAW.glob("*.error")):
        rows.append(
            f"- [Replay {path.stem}](https://ballchasing.com/replay/{path.stem}) failed the detector. "
            f"`{path.read_text().splitlines()[0]}`"
        )
    rows.extend(
        [
            "",
            "## Primary mechanic counts",
            "",
            "| Mechanic | Iconic verified | Iconic label missing | Mined verified |",
            "|---|---:|---:|---:|",
        ]
    )
    counts = Counter((e["primary_mechanic"], e["track"], e["confidence"]) for e in chosen)
    for label in PRIORITY:
        rows.append(
            f"| {pretty(label)} | {counts[label, 'iconic', 'verified']} | "
            f"{counts[label, 'iconic', 'label-missing']} | {counts[label, 'mined', 'verified']} |"
        )
    (SRC / "research/candidates.md").write_text("\n".join(rows) + "\n")


def main():
    import argparse

    parser = argparse.ArgumentParser()
    parser.add_argument("--inspect", action="store_true")
    args = parser.parse_args()
    replays = list(load_replays())
    pool = ranked_events(replays)
    if args.inspect:
        for label in PRIORITY:
            print(f"\n{label} ({len(pool[label])})")
            for score, entry in sorted(pool[label], key=lambda item: -item[0])[:14]:
                print(
                    f" {score:5.1f} {entry['id']:52} {str(entry['goal_time']):>10}"
                    f" {','.join(entry['mechanics']):40} {entry['why']}"
                )
        return
    edit = json.loads(EDIT.read_text())
    known = iconics(replays, edit["plays"])
    known.sort(key=lambda entry: PRIORITY.index(entry["primary_mechanic"]))
    render(select(pool, known, edit.get("overrides", {})), edit["dropped"])


if __name__ == "__main__":
    main()
