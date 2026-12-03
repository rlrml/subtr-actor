#!/usr/bin/env python3
"""Stack close-up sheets of quick-fire shots around their goals: fastsheet.py <out.jpg> <candidate id>..."""

import json
import subprocess
import sys

import paths
import plan

ROOT = paths.WORK
candidates = {c["id"]: c for c in json.load(open(paths.SRC / "research/candidates.json"))}
sheets = []
for cid in sys.argv[2:]:
    c = candidates[cid]
    pairs = plan.frame_times(c["replay"])
    goal = plan.to_frame(pairs, c["goal_time"])
    subprocess.run(
        [
            sys.executable,
            str(paths.SRC / "scripts/sheet.py"),
            cid + "-fast",
            "9",
            "--from",
            str(goal - 80),
            "--to",
            str(goal + 16),
        ],
        check=True,
        stdout=subprocess.DEVNULL,
    )
    sheets.append(str(ROOT / "edit/sheets" / f"{cid}-fast.jpg"))
    print(cid, "goal frame", goal)
inputs = sum((["-i", s] for s in sheets), [])
stack = "".join(f"[{i}]" for i in range(len(sheets))) + f"vstack=inputs={len(sheets)},scale=1440:-1"
subprocess.run(
    [
        paths.ffmpeg(),
        "-v",
        "error",
        "-y",
        *inputs,
        "-filter_complex",
        stack,
        "-q:v",
        "4",
        sys.argv[1],
    ],
    check=True,
)
