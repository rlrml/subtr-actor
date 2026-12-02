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
    if not names or None in names.values() or len(set(names.values())) != len(names):
        raise ValueError(f"expected uniquely named players in {directory}")

    return names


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


def observations(directory, offset, names):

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
        labels = tuple(payload.get(k) for k in LABELS.get(stream, ()))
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


def check_whiff_clips(dumper, audit, tmp):
    for clip, required, forbidden in (
        ("whiff-rate", None, "Storm"),
        ("whiff-control", ("Dude", "whiff"), None),
    ):
        for mode, command in (
            ("120", [dumper, tmp / f"{clip}.saf"]),
            ("30", [dumper, tmp / f"{clip}.saf"]),
            ("replay", [audit, tmp / f"{clip}.json"]),
        ):
            output = tmp / f"{clip}-{mode}"
            command.append(output)
            if mode == "30":
                command.extend(["--stride", "4"])
            subprocess.run(command, check=True)
            names = roster(output)
            whiffs = [
                (
                    names[player_key(event["payload"]["payload"]["player"])],
                    event["payload"]["payload"]["kind"],
                )
                for event in json.loads((output / "events.json").read_bytes())["events"]
                if event["meta"]["stream"] == "whiff"
            ]
            if (required and required not in whiffs) or any(
                player == forbidden for player, _ in whiffs
            ):
                raise SystemExit(f"{clip} whiffs in {mode}: {whiffs}")


def check_contested_kickoff(dumper, audit, tmp):
    for mode, command in (
        ("120", [dumper, tmp / "contested-kickoff.saf"]),
        ("30", [dumper, tmp / "contested-kickoff.saf"]),
        ("replay", [audit, tmp / "contested-kickoff.json"]),
    ):
        output = tmp / f"kickoff-{mode}"
        command.append(output)
        if mode == "30":
            command.extend(["--stride", "4"])
        subprocess.run(command, check=True)
        kickoffs = observations(output, 0.0, roster(output))["kickoff"]
        players = [identity[0] for _, _, identity in kickoffs]
        if players != ["Storm"]:
            raise SystemExit(f"contested kickoff first touch in {mode}: {players}")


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
            "whiff-rate.saf", "whiff-rate.json",
            "whiff-control.saf", "whiff-control.json",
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
            names = roster(output)
            rosters.append(set(names.values()))
            groups.append(observations(output, offset, names))
        if len(rosters[0]) != 6 or any(r != rosters[0] for r in rosters[1:]):
            raise SystemExit(f"3v3 roster mismatch (120 Hz, 30 Hz, replay): {rosters}")
        check(measure(*groups))
        check_geometric_contest(dumper, tmp)
        check_contested_kickoff(dumper, release / "examples/audit_dump", tmp)
        check_whiff_clips(dumper, release / "examples/audit_dump", tmp)


if __name__ == "__main__":
    run()
