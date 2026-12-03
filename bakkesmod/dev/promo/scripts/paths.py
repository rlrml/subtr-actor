"""Where the promo's sources and generated media live, and its pinned tools.

Sources (scripts, shot lists, the cut) live in the repository. Everything they
produce (downloaded replays, captures, rendered graphics, segments, the final
video) goes under PROMO_WORK.
"""

import functools
import os
import pathlib
import subprocess

SRC = pathlib.Path(__file__).resolve().parent.parent
REPO = pathlib.Path(os.environ.get("SUBTR_ACTOR_REPO", SRC.parents[2]))
WORK = pathlib.Path(os.environ.get("PROMO_WORK", pathlib.Path.home() / "Videos/subtr-actor-promo"))
DUMP = REPO / "target/release/examples/timeline_events_dump"


def replay(path):
    """A replay named in a shot list or candidate, resolved under WORK/replays."""
    return WORK / "replays" / pathlib.PurePath(path).name


@functools.cache
def nix_package(attribute):
    """Store path of a package from the repository flake's pinned nixpkgs."""
    result = subprocess.run(
        [
            "nix",
            "build",
            "--no-link",
            "--print-out-paths",
            "--inputs-from",
            str(REPO),
            f"nixpkgs#{attribute}",
        ],
        capture_output=True,
        text=True,
        check=True,
    )
    return pathlib.Path(result.stdout.split()[0])


def tool(attribute, binary=None):
    return str(nix_package(attribute) / "bin" / (binary or attribute))


def ffmpeg():
    return tool("ffmpeg")
