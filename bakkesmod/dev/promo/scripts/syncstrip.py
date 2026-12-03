#!/usr/bin/env python3
"""Decode the director's sync strip: replay frame per video frame.

Usage: syncstrip.py <video> [--json out.json]
Prints `video_index pts replay_frame` for every frame with a valid strip.
"""

import json
import subprocess
import sys

import paths

BITS = 20
CELL_W = 6
CELL_H = 4
CELLS = BITS + 3
WIDTH = CELLS * CELL_W


def decode(path):
    probe = subprocess.run(
        [
            paths.tool("ffmpeg", "ffprobe"),
            "-v",
            "error",
            "-select_streams",
            "v:0",
            "-show_entries",
            "frame=pts_time",
            "-of",
            "csv=p=0",
            path,
        ],
        capture_output=True,
        text=True,
        check=True,
    )
    pts = [float(line.split(",")[0]) for line in probe.stdout.split() if line.strip(",")]
    raw = subprocess.run(
        [
            paths.ffmpeg(),
            "-v",
            "error",
            "-i",
            path,
            "-vf",
            f"crop={WIDTH}:{CELL_H}:0:0,format=gray",
            "-f",
            "rawvideo",
            "-",
        ],
        capture_output=True,
        check=True,
    ).stdout
    size = WIDTH * CELL_H
    rows = []
    for index in range(len(raw) // size):
        frame = raw[index * size : (index + 1) * size]
        row = frame[WIDTH * (CELL_H // 2) : WIDTH * (CELL_H // 2 + 1)]
        cells = [row[cell * CELL_W + CELL_W // 2] > 128 for cell in range(CELLS)]
        value = None
        if cells[0] and not cells[1] and cells[-1]:
            value = 0
            for bit in cells[2 : 2 + BITS]:
                value = (value << 1) | int(bit)
        rows.append(
            {"index": index, "pts": pts[index] if index < len(pts) else None, "replay_frame": value}
        )
    return rows


if __name__ == "__main__":
    rows = decode(sys.argv[1])
    if "--json" in sys.argv:
        with open(sys.argv[sys.argv.index("--json") + 1], "w") as handle:
            json.dump(rows, handle)
    else:
        for row in rows:
            print(row["index"], row["pts"], row["replay_frame"])
