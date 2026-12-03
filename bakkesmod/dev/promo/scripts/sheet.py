#!/usr/bin/env python3
"""Contact sheet of a captured shot, sampled evenly over its replay frame range.

Usage: sheet.py <shot_id> [count] [--from replay_frame] [--to replay_frame]
"""

import json
import subprocess
import sys

import paths

ROOT = paths.WORK


def main():
    args = sys.argv[1:]

    def option(name, default):
        if name in args:
            index = args.index(name)
            value = args[index + 1]
            del args[index : index + 2]
            return int(value)
        return default

    lo = option("--from", None)
    hi = option("--to", None)
    shot_id = args[0]
    count = int(args[1]) if len(args) > 1 else 12
    data = json.load(open(ROOT / "shots" / f"{shot_id}.json"))
    lo = lo if lo is not None else data["shot"]["start_frame"]
    hi = hi if hi is not None else data["shot"]["end_frame"]
    rows = [
        r for r in data["sync"] if r["replay_frame"] is not None and lo <= r["replay_frame"] <= hi
    ]
    picks = [rows[round(i * (len(rows) - 1) / (count - 1))] for i in range(count)]
    select = "+".join(f"eq(n\\,{row['index']})" for row in picks)
    columns = 3
    out = ROOT / "edit/sheets" / f"{shot_id}.jpg"
    out.parent.mkdir(parents=True, exist_ok=True)
    subprocess.run(
        [
            paths.ffmpeg(),
            "-v",
            "error",
            "-y",
            "-i",
            str(ROOT / "shots" / f"{shot_id}.mkv"),
            "-vf",
            f"select='{select}',scale=640:360,tile={columns}x{-(-count // columns)}",
            "-frames:v",
            "1",
            "-q:v",
            "3",
            str(out),
        ],
        check=True,
    )
    print(out, [row["replay_frame"] for row in picks])


if __name__ == "__main__":
    main()
