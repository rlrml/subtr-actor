#!/usr/bin/env python3
"""Contact sheet of a video at chosen times: review.py <video> <out.jpg> <t,t,...> [columns]."""

import subprocess
import sys

import paths

video, out, times = sys.argv[1], sys.argv[2], [float(t) for t in sys.argv[3].split(",")]
columns = int(sys.argv[4]) if len(sys.argv) > 4 else 3
inputs = []
for t in times:
    inputs += ["-ss", f"{t:.3f}", "-i", video]
rows = -(-len(times) // columns)
chain = "".join(f"[{i}:v]trim=end_frame=1,scale=640:360,setsar=1[v{i}];" for i in range(len(times)))
chain += (
    "".join(f"[v{i}]" for i in range(len(times)))
    + f"xstack=inputs={len(times)}:layout="
    + "|".join(f"{(i % columns) * 640}_{(i // columns) * 360}" for i in range(len(times)))
)
subprocess.run(
    [
        paths.ffmpeg(),
        "-v",
        "error",
        "-y",
        *inputs,
        "-filter_complex",
        chain,
        "-frames:v",
        "1",
        "-q:v",
        "3",
        out,
    ],
    check=True,
)
print(out)
