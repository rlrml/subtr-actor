"""Compare finished events from the live ABI, its 30 Hz resample, and replay processing."""

import collections
import csv
import json
import lzma
import os
from pathlib import Path
import shutil
import subprocess
import tempfile

FIXTURE = Path(__file__).resolve().parent
ROOT = FIXTURE.parents[1]
CLOCK_OFFSET = -0.0125  # live minus replay seconds for this pair
TIME_TOLERANCE = 0.5

# Fields that distinguish observations within a single timeline stream.
LABELS = {
    "ball_half": ("field_half",),
    "ball_third": ("field_third",),
    "boost_pickups": ("pad_type",),
    "boost_respawn": ("kind",),
    "dodge_reset": ("on_ball",),
    "goal_context": ("scoring_team_is_team_0",),
    "movement": ("speed_band", "height_band"),
    "possession": ("possession_state",),
    "loose_possession": ("possession_state",),
    "powerslide": ("active",),
    "timeline": ("kind",),
}
PARTICIPANTS = {
    "beaten_to_ball": ("winner",),
    "bump": ("initiator", "victim"),
    "demolition": ("attacker", "victim"),
    "fifty_fifty": ("team_zero_player", "team_one_player"),
    "first_man_change": ("previous_first_man", "next_first_man"),
    "one_timer": ("passer",),
    "pass": ("passer", "receiver"),
}


def player_key(remote_id):
    return json.dumps(remote_id, sort_keys=True)


def roster(directory):
    names = {}
    for line in (directory / "players.jsonl").read_text().splitlines():
        row = json.loads(line)
        remote_id = row.get("id", {"SplitScreen": row["index"]})
        names[player_key(remote_id)] = row["name"]
    if not names or None in names.values():
        raise ValueError(f"missing player names in {directory}")
    counts = collections.Counter(names.values())
    return {key: name if counts[name] == 1 else f"{name} ({key})" for key, name in names.items()}


def kickoff_participants(payload, player):
    teams = []
    for team in ("team_zero", "team_one"):
        taker = payload[team + "_taker"]
        support = payload[team + "_non_takers"]
        teams.append(
            (
                taker and player(taker["player"]),
                tuple(sorted(player(p["player"]) for p in support)),
            )
        )
    return tuple(teams)


def payload_field(payload, path):
    value = payload
    for key in path.split("."):
        if value is None:
            return None
        value = value.get(key)
    return value


def observations(directory, offset, names, label_fields=LABELS):

    def player(remote_id):
        return None if remote_id is None else names[player_key(remote_id)]

    streams = collections.defaultdict(list)
    for event in json.loads((directory / "events.json").read_bytes())["events"]:
        meta = event["meta"]
        stream = meta["stream"]
        payload = event["payload"]["payload"]
        timing = meta["timing"]
        if timing["type"] == "span":
            start, end = timing["start_time"], timing["end_time"]
        else:
            start = end = timing["time"]
        labels = tuple(payload_field(payload, k) for k in label_fields.get(stream, ()))
        others = tuple(player(payload.get(k)) for k in PARTICIPANTS.get(stream, ()))
        identity = (
            player(meta.get("primary_player")),
            meta.get("team_is_team_0"),
            payload.get("state"),
            labels,
            others,
        )
        observation = (start - offset, end - offset, identity)
        streams[stream].append(observation)
        if stream == "kickoff":
            streams["kickoff/participants"].append(
                (start - offset, start - offset, kickoff_participants(payload, player))
            )
        if stream == "goal_context":
            for tag in payload.get("tags", ()):
                streams["goal_tag/" + tag["kind"]].append(observation)
    return streams


def agreement(left, right):
    candidates = []
    for i, (start, end, identity) in enumerate(left):
        for j, (other_start, other_end, other_identity) in enumerate(right):
            dt = abs(start - other_start)
            de = abs(end - other_end)
            if identity == other_identity and max(dt, de) <= TIME_TOLERANCE:
                candidates.append((dt + de, i, j))
    used_left, used_right = set(), set()
    for _, i, j in sorted(candidates):
        if i not in used_left and j not in used_right:
            used_left.add(i)
            used_right.add(j)
    matches = len(used_left)
    return matches, len(left) + len(right) - 2 * matches


def measure(live, resampled, replay):
    return {
        s: [
            agreement(a[s], b[s])
            for a, b in ((live, resampled), (resampled, replay), (live, replay))
        ]
        for s in sorted(live.keys() | resampled.keys() | replay.keys())
    }


def check(scores):
    with (FIXTURE / "tolerances.tsv").open() as f:
        thresholds = {
            r[0]: list(map(int, r[1:]))
            for r in csv.reader(f, delimiter="\t")
            if r and not r[0].startswith("#")
        }
    failures = []
    for stream in sorted(scores.keys() | thresholds.keys()):
        limits = thresholds.get(stream, [0] * 6)
        pairs = scores.get(stream, [(0, 0)] * 3)
        for (i, name), (matched, unmatched) in zip(
            enumerate(("rate", "input", "overall")), pairs
        ):
            minimum, maximum = limits[2 * i : 2 * i + 2]
            if matched < minimum or unmatched > maximum:
                failures.append(
                    f"{stream} {name}: {matched} matched (minimum {minimum}), "
                    f"{unmatched} unmatched (maximum {maximum})"
                )
    if failures:
        raise SystemExit("\n".join(failures))


def check_touch_spans(directory):
    for event in json.loads((directory / "events.json").read_bytes())["events"]:
        if event["meta"]["stream"] != "touch":
            continue
        timing = event["meta"]["timing"]
        start = timing.get("start_time", timing.get("time"))
        contact = event["payload"]["payload"]["time"]
        if abs(start - contact) > TIME_TOLERANCE:
            raise SystemExit(
                f"{directory.name} touch at {contact:.3f} s presented from {start:.3f} s"
            )


def check_geometric_contest(dumper, tmp):
    for stride in (1, 4):
        output = tmp / f"contest-{stride}"
        subprocess.run(
            [dumper, tmp / "geometric-contest.saf", output, "--stride", str(stride)],
            check=True,
        )
        touches = observations(output, 0.0, roster(output))["touch"]
        players = [identity[0] for _, _, identity in touches]
        if players != ["Cougar", "Junker"]:
            raise SystemExit(f"geometric contest at stride {stride}: {players}")


def expect_players(command, output, stream, players, expected, extra=()):
    subprocess.run([*command, output, *extra], check=True)
    events = observations(output, 0.0, roster(output))[stream]
    observed = [players(identity) for _, _, identity in events]
    if observed != expected:
        raise SystemExit(f"{output.name} {stream} players: {observed}, expected {expected}")


def check_contested_players(dumper, audit, tmp, name, stream, players, expected):
    for mode, command in (
        ("120", [dumper, tmp / (name + ".saf")]),
        ("30", [dumper, tmp / (name + ".saf")]),
        ("replay", [audit, tmp / (name + ".json")]),
    ):
        output = tmp / f"{name}-{mode}"
        extra = ["--stride", "4"] if mode == "30" else []
        expect_players(command, output, stream, players, expected, extra)


CASES = FIXTURE / "cases"
RESAMPLE = {"stride4": ["--stride", "4"], "period": ["--period", str(1 / 30)]}


def case_groups(case, dumper, audit, tmp):
    for name in (case["saf"], case["replay"]):
        with lzma.open(CASES / (name + ".xz")) as source, (tmp / name).open("wb") as dest:
            shutil.copyfileobj(source, dest)
    groups = {}
    fields = LABELS | case.get("label_fields", {})
    modes = [("120", []), ("30", RESAMPLE[case["resample"]])]
    for phase in case.get("period_phases", []):
        modes.append((f"30+{phase:g}s", [*RESAMPLE["period"], "--phase", str(phase)]))
    for mode, flags in modes:
        output = tmp / f"{case['saf']}-{mode}"
        subprocess.run([dumper, tmp / case["saf"], output, *flags], check=True)
        groups[mode] = observations(output, case.get("offset", 0.0), roster(output), fields)
    output = tmp / f"{case['replay']}-replay"
    subprocess.run([audit, tmp / case["replay"], output], check=True)
    groups["replay"] = observations(output, 0.0, roster(output), fields)
    return groups


def case_failures(name, case, groups):
    """Each pipeline must report exactly the expected events, in onset order."""
    start, end = case.get("window", (float("-inf"), float("inf")))
    failures = []
    for stream, expected in case["expect"].items():
        selected = {
            mode: sorted((o for o in g[stream] if start <= o[0] <= end), key=lambda o: o[0])
            for mode, g in groups.items()
        }
        for mode, found in selected.items():
            if len(found) != len(expected) or any(
                ("player" in e and o[2][0] != e["player"])
                or ("participants" in e and list(o[2][4]) != e["participants"])
                or ("onset" in e and abs(o[0] - e["onset"]) > TIME_TOLERANCE)
                or ("labels" in e and list(o[2][3]) != e["labels"])
                for o, e in zip(found, expected)
            ):
                failures.append(
                    f"{name} {stream} {mode}: "
                    f"{[(round(o[0], 2), o[2][0], o[2][4], o[2][3]) for o in found]}, expected {expected}"
                )
        comparisons = [("120", "replay")]
        for mode in sorted(selected.keys() - {"120", "replay"}):
            comparisons.extend((("120", mode), (mode, "replay")))
        for a, b in comparisons:
            if agreement(selected[a], selected[b]) != (len(expected), 0):
                failures.append(f"{name} {stream}: {a} and {b} disagree")
    return failures


def check_cases(dumper, audit, tmp):
    failures = []
    for path in sorted(CASES.glob("*.json")):
        case = json.loads(path.read_text())
        failures += case_failures(path.stem, case, case_groups(case, dumper, audit, tmp))
    if failures:
        raise SystemExit("\n".join(failures))


def run():
    with tempfile.TemporaryDirectory() as tmp:
        tmp = Path(tmp)
        target = json.loads(
            subprocess.check_output(
                ["cargo", "metadata", "--no-deps", "--format-version", "1"], cwd=ROOT
            )
        )["target_directory"]
        release = Path(target) / "release"
        subprocess.run(
            ["cargo", "build", "--locked", "--release", "-p", "subtr-actor-bakkesmod"],
            cwd=ROOT,
            check=True,
        )
        subprocess.run(
            [
                "cargo",
                "build",
                "--locked",
                "--release",
                "-p",
                "subtr-actor-tools",
                "--example",
                "audit_dump",
            ],
            cwd=ROOT,
            check=True,
        )
        dumper = tmp / "dump-capture"
        subprocess.run(
            [
                os.getenv("CXX", "c++"),
                "-std=c++20",
                "-O2",
                "-I",
                "bakkesmod/subtr-actor/rust/include",
                "bakkesmod/dev/dump-capture.cpp",
                "-L",
                str(release),
                "-lsubtr_actor_bakkesmod",
                f"-Wl,-rpath,{release}",
                "-o",
                str(dumper),
            ],
            cwd=ROOT,
            check=True,
        )
        for name in (
            "match-start.saf", "match.replay", "geometric-contest.saf",
            "contested-kickoff.saf", "contested-kickoff.json",
            "contested-players.saf", "contested-players.json", "contested-counter.json",
        ):
            with (
                lzma.open(FIXTURE / (name + ".xz")) as source,
                (tmp / name).open("wb") as dest,
            ):
                shutil.copyfileobj(source, dest)

        groups = []
        rosters = []
        for mode in ("120", "30", "replay"):
            output = tmp / mode
            output.mkdir()
            (output / "frames.jsonl").symlink_to(os.devnull)
            if mode == "replay":
                command = [
                    release / "examples/audit_dump",
                    tmp / "match.replay",
                    output,
                    "--until",
                    str(90.0 - CLOCK_OFFSET),
                ]
                offset = 0.0
            else:
                command = [
                    dumper,
                    tmp / "match-start.saf",
                    output,
                    "--stride",
                    "1" if mode == "120" else "4",
                ]
                offset = CLOCK_OFFSET
            subprocess.run(command, check=True)
            check_touch_spans(output)
            names = roster(output)
            rosters.append(set(names.values()))
            groups.append(observations(output, offset, names))
        if len(rosters[0]) != 6 or any(r != rosters[0] for r in rosters[1:]):
            raise SystemExit(f"3v3 roster mismatch (120 Hz, 30 Hz, replay): {rosters}")
        check(measure(*groups))
        check_geometric_contest(dumper, tmp)
        audit = release / "examples/audit_dump"
        check_contested_players(dumper, audit, tmp, "contested-kickoff", "kickoff",
                                lambda identity: identity[0], ["Storm"])
        check_contested_players(dumper, audit, tmp, "contested-players", "fifty_fifty",
                                lambda identity: identity[4], [("Imp", "Sundown")])
        expect_players([audit, tmp / "contested-counter.json"], tmp / "counter-replay",
                       "fifty_fifty", lambda identity: identity[4],
                       [("Storm", "Samara"), ("Iceman", "Samara")])
        check_cases(dumper, audit, tmp)


if __name__ == "__main__":
    run()
