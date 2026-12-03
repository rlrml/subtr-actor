#!/usr/bin/env python3
"""Download the promo's replays from Ballchasing and check them against the manifest.

Usage: fetch_replays.py [--all] [--write-manifest]

By default fetches the replays the shot lists in edit/ use; `--all` fetches every
replay the candidate research parsed. `--write-manifest` records the hashes of the
replays already in PROMO_WORK/replays instead. Needs BALLCHASING_API_KEY.
"""

import hashlib
import json
import pathlib
import sys

import paths

sys.path.insert(0, str(paths.SRC / "scripts/research"))
MANIFEST = paths.SRC / "research/replays.json"


def sha256(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def used_replays():
    used = set()
    for shots in sorted((paths.SRC / "edit").glob("*-shots.json")):
        used |= {pathlib.PurePath(shot["replay"]).stem for shot in json.loads(shots.read_text())}
    return used


def main():
    if "--write-manifest" in sys.argv:
        used = used_replays()
        manifest = {
            path.stem: {"sha256": sha256(path), "used": path.stem in used}
            for path in sorted((paths.WORK / "replays").glob("*.replay"))
        }
        missing = used - manifest.keys()
        if missing:
            raise SystemExit(f"shot lists use replays that are not downloaded: {sorted(missing)}")
        MANIFEST.write_text(json.dumps(manifest, indent=1) + "\n")
        print(f"{len(manifest)} replays, {len(used)} used by shots -> {MANIFEST}")
        return

    from ballchasing import Ballchasing

    manifest = json.loads(MANIFEST.read_text())
    wanted = sorted(
        manifest
        if "--all" in sys.argv
        else (rid for rid, entry in manifest.items() if entry["used"])
    )
    client = None
    bad = []
    for replay_id in wanted:
        path = paths.replay(f"{replay_id}.replay")
        if not path.exists():
            client = client or Ballchasing()
            client.download(replay_id)
            print(f"{replay_id}: downloaded", flush=True)
        if sha256(path) != manifest[replay_id]["sha256"]:
            bad.append(replay_id)
    if bad:
        raise SystemExit(f"hash mismatch: {bad}")
    print(f"{len(wanted)} replays present and verified in {paths.WORK / 'replays'}")


if __name__ == "__main__":
    main()
