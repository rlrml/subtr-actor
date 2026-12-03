#!/usr/bin/env python3
"""Assemble the promo from an edit decision list.

Usage: assemble.py <edl.json> [--only N[,N...]] [--draft]

Segments are cut from captured shots by replay time (through each shot's sync
map), given their titles, and rendered to edit/segs/NN.mkv; the segments are
then joined and mixed with the music bed. `--draft` renders at 960x540.
"""

import importlib
import json
import subprocess
import sys

import gfx_caption
import gfx_lower_third
import paths
import plan

ROOT = paths.WORK
SEGS = ROOT / "edit/segs"
FPS = 60
# The sync strip sits in the top-left corner; a slight push-in crops it away.
CROP = "crop=iw-12:ih-7:12:7,scale=1920:1080:flags=lanczos,setsar=1"


def run(args):
    result = subprocess.run(args, capture_output=True, text=True)
    if result.returncode != 0:
        raise SystemExit(
            "ffmpeg failed:\n" + " ".join(map(str, args)) + "\n" + result.stderr[-3000:]
        )


def shot_sync(shot_id):
    data = json.load(open(ROOT / "shots" / f"{shot_id}.json"))
    rows = [row for row in data["sync"] if row["replay_frame"] is not None]
    return data["shot"], rows


def first_index(rows, replay_frame):
    for row in rows:
        if row["replay_frame"] >= replay_frame:
            return row
    return rows[-1]


def beat_frames(edl):
    return FPS * 60.0 / edl["bpm"]


def segment_frames(edl, segment):
    """Output length of a segment in frames."""
    if "beats" in segment:
        return round(segment["beats"] * beat_frames(edl))
    return round(segment["seconds"] * FPS)


def ensure_gfx(name, module, frame_fn, seconds):
    """Render a graphic unless its frames exist and came from the current source."""
    folder = ROOT / "gfx" / name
    stamp = folder / ".source"
    source = digest(
        seconds, *((paths.SRC / "scripts" / f).read_text() for f in ("gfx.py", module + ".py"))
    )
    count = len(list(folder.glob("*.png"))) if folder.exists() else 0
    if count != round(seconds * FPS) or not stamp.exists() or stamp.read_text() != source:
        import gfx

        for old in folder.glob("*.png"):
            old.unlink()
        gfx.render(name, frame_fn, seconds)
        stamp.write_text(source)
    return name


def digest(*parts):
    import hashlib

    return hashlib.sha1("|".join(map(str, parts)).encode()).hexdigest()[:10]


def segment_titles(segment, duration):
    """Explicit titles plus the generated lower third and caption."""
    titles = list(segment.get("titles", []))
    if "lower_third" in segment:
        title, subtitle = segment["lower_third"]
        at = segment.get("lower_third_at", 0.35)
        seconds = round(min(segment.get("lower_third_seconds", 3.4), duration - at - 0.15), 2)
        name = ensure_gfx(
            f"lt-{digest(title, subtitle, seconds)}",
            "gfx_lower_third",
            gfx_lower_third.make(title, subtitle, seconds),
            seconds,
        )
        titles.append({"gfx": name, "at": at})
    if "caption" in segment:
        at = segment.get("caption_at", 0.6)
        seconds = round(min(segment.get("caption_seconds", 3.6), duration - at - 0.15), 2)
        name = ensure_gfx(
            f"cap-{digest(segment['caption'], seconds)}",
            "gfx_caption",
            gfx_caption.make(segment["caption"], seconds),
            seconds,
        )
        titles.append({"gfx": name, "at": at})
    return titles


def render_shot(edl, segment, out, scale):
    shot, rows = shot_sync(segment["shot"])
    pairs = plan.frame_times(shot["replay"])
    beat = beat_frames(edl)
    if "anchor" in segment or "anchor_frame" in segment:
        # Pin one replay moment (a goal, usually) to a beat of the segment.
        frames = segment_frames(edl, segment)
        anchor_row = first_index(
            rows, segment.get("anchor_frame") or plan.to_frame(pairs, segment["anchor"])
        )
        start_index = anchor_row["index"] - round(segment["anchor_beat"] * beat)
        if start_index + frames > rows[-1]["index"]:
            raise SystemExit(
                f"{segment['shot']}: not enough footage after the anchor "
                f"({(start_index + frames - rows[-1]['index']) / FPS:.2f}s short)"
            )
        end_row = rows[min(len(rows) - 1, start_index + frames - rows[0]["index"])]
    else:
        end_row = first_index(rows, plan.to_frame(pairs, segment["out"]))
        if "beats" in segment or "seconds" in segment:
            frames = segment_frames(edl, segment)
        else:
            start_row = first_index(rows, plan.to_frame(pairs, segment["in"]))
            natural = end_row["index"] - start_row["index"]
            frames = round(round(natural / beat) * beat)
        start_index = end_row["index"] - frames
    if start_index < rows[0]["index"]:
        raise SystemExit(f"{segment['shot']}: not enough footage before the cut")
    by_index = {row["index"]: row for row in rows}
    start_pts = by_index.get(start_index, rows[0])["pts"]
    duration = frames / FPS

    inputs = ["-ss", f"{start_pts:.4f}", "-i", str(ROOT / "shots" / f"{segment['shot']}.mkv")]
    chain = f"[0:v]fps={FPS},{CROP}"
    if segment.get("flash"):
        chain += ",fade=t=in:st=0:d=0.14:color=white"
    filters = [chain + "[base]"]
    last = "base"
    index = 1
    for title in segment_titles(segment, duration):
        inputs += [
            "-itsoffset",
            str(title.get("at", 0.5)),
            "-framerate",
            str(FPS),
            "-i",
            str(ROOT / "gfx" / title["gfx"] / "%04d.png"),
        ]
        filters.append(f"[{last}][{index}:v]overlay=eof_action=pass[t{index}]")
        last = f"t{index}"
        index += 1
    filters.append(f"[{last}]scale={scale},format=yuv420p[v]")
    gain = segment.get("gain", 1.0)
    fade_out = max(0.0, duration - 0.06)
    filters.append(
        f"[0:a]aresample=48000,volume={gain},afade=t=in:d=0.04,"
        f"afade=t=out:st={fade_out:.3f}:d=0.06[a]"
    )
    run(
        [
            paths.ffmpeg(),
            "-v",
            "error",
            "-y",
            *inputs,
            "-filter_complex",
            ";".join(filters),
            "-map",
            "[v]",
            "-map",
            "[a]",
            "-t",
            f"{duration:.4f}",
            "-r",
            str(FPS),
            "-c:v",
            "libx264",
            "-crf",
            "12",
            "-preset",
            "fast",
            "-c:a",
            "pcm_s16le",
            str(out),
        ]
    )
    return {
        "frames": frames,
        "replay_in": by_index.get(start_index, rows[0])["replay_frame"],
        "replay_out": end_row["replay_frame"],
    }


def render_gfx(edl, segment, out, previous, scale):
    # Full-screen graphics are rendered by their gfx_<name>.py module.
    module = f"gfx_{segment['gfx']}"
    ensure_gfx(
        segment["gfx"],
        module,
        importlib.import_module(module).frame,
        importlib.import_module(module).DURATION,
    )
    frames = segment_frames(edl, segment)
    duration = frames / FPS
    still = SEGS / "freeze.png"
    if segment.get("over") == "freeze" and previous:
        run(
            [
                paths.ffmpeg(),
                "-v",
                "error",
                "-y",
                "-sseof",
                "-0.1",
                "-i",
                str(previous),
                "-frames:v",
                "1",
                "-update",
                "1",
                str(still),
            ]
        )
        background = ["-loop", "1", "-framerate", str(FPS), "-i", str(still)]
        prep = (
            f"[0:v]scale=1920:1080,gblur=sigma=22,eq=brightness=-0.22:saturation=0.55,"
            f"zoompan=z='1+0.06*on/{frames}':x='iw/2-(iw/zoom/2)':y='ih/2-(ih/zoom/2)':"
            f"d=1:s=1920x1080:fps={FPS},drawbox=c=0x05070b@0.45:t=fill[bg]"
        )
    else:
        background = ["-f", "lavfi", "-i", f"color=c=0x07090d:s=1920x1080:r={FPS}"]
        prep = "[0:v]null[bg]"
    filters = [prep, "[bg][1:v]overlay=eof_action=repeat[o]"]
    last = "o"
    if segment.get("flash"):
        filters.append(f"[{last}]fade=t=in:st=0:d=0.16:color=white[f]")
        last = "f"
    if segment.get("fade_out"):
        start = duration - segment["fade_out"]
        filters.append(f"[{last}]fade=t=out:st={start:.3f}:d={segment['fade_out']}[fo]")
        last = "fo"
    filters.append(f"[{last}]scale={scale},format=yuv420p[v]")
    run(
        [
            paths.ffmpeg(),
            "-v",
            "error",
            "-y",
            *background,
            "-framerate",
            str(FPS),
            "-i",
            str(ROOT / "gfx" / segment["gfx"] / "%04d.png"),
            "-f",
            "lavfi",
            "-i",
            "anullsrc=r=48000:cl=stereo",
            "-filter_complex",
            ";".join(filters),
            "-map",
            "[v]",
            "-map",
            "2:a",
            "-t",
            f"{duration:.4f}",
            "-r",
            str(FPS),
            "-c:v",
            "libx264",
            "-crf",
            "12",
            "-preset",
            "fast",
            "-c:a",
            "pcm_s16le",
            str(out),
        ]
    )
    return {"frames": frames}


def main():
    args = sys.argv[1:]
    draft = "--draft" in args
    only = None
    if "--only" in args:
        only = {int(value) for value in args[args.index("--only") + 1].split(",")}
    edl = json.load(open(args[0]))
    SEGS.mkdir(parents=True, exist_ok=True)
    scale = "960:540" if draft else "1920:1080"
    timeline = []
    cursor = 0
    previous = None
    for number, segment in enumerate(edl["segments"]):
        out = SEGS / f"{number:02d}.mkv"
        meta_path = SEGS / f"{number:02d}.json"
        if only is not None and number not in only and out.exists() and meta_path.exists():
            meta = json.load(open(meta_path))
        elif "shot" in segment:
            meta = render_shot(edl, segment, out, scale)
        else:
            meta = render_gfx(edl, segment, out, previous, scale)
        json.dump(meta, open(meta_path, "w"))
        timeline.append(
            {
                "segment": number,
                "name": segment.get("shot", segment.get("gfx")),
                "start": cursor / FPS,
                "frames": meta["frames"],
                **meta,
            }
        )
        cursor += meta["frames"]
        previous = out
        print(
            f"{number:02d} {timeline[-1]['name']:44s} start={timeline[-1]['start']:7.2f}s "
            f"len={meta['frames'] / FPS:5.2f}s"
        )
    # Goals pinned to a beat get an impact in the music bed.
    hits = [
        entry["start"] + segment["anchor_beat"] * 60.0 / edl["bpm"]
        for entry, segment in zip(timeline, edl["segments"])
        if "anchor_beat" in segment and segment.get("hit", True)
    ]
    json.dump(hits, open(ROOT / "edit/hits.json", "w"))
    json.dump(
        {"bpm": edl["bpm"], "seconds": cursor / FPS, "segments": timeline},
        open(ROOT / "edit/timeline.json", "w"),
        indent=1,
    )

    listing = SEGS / "concat.txt"
    listing.write_text("".join(f"file '{SEGS / f'{n:02d}.mkv'}'\n" for n in range(len(timeline))))
    assembly = ROOT / "edit/assembly.mkv"
    run(
        [
            paths.ffmpeg(),
            "-v",
            "error",
            "-y",
            "-f",
            "concat",
            "-safe",
            "0",
            "-i",
            str(listing),
            "-c",
            "copy",
            str(assembly),
        ]
    )
    print(f"assembly: {cursor / FPS:.2f}s -> {assembly}")
    if "--no-mix" not in args:
        final_mix(edl, assembly, cursor / FPS, draft)


def final_mix(edl, assembly, seconds, draft):
    """Mix the game audio under the music bed and encode the deliverable."""
    music = ROOT / "edit/music.wav"
    result = subprocess.run(
        [
            sys.executable,
            str(paths.SRC / "scripts/music.py"),
            str(paths.SRC / edl.get("sections", "edit/sections.json")),
            str(music),
            str(ROOT / "edit/hits.json"),
        ],
        capture_output=True,
        text=True,
    )
    if result.returncode != 0:
        raise SystemExit(result.stderr[-2000:])
    out = ROOT / "out" / ("subtr-actor-promo-draft.mp4" if draft else "subtr-actor-promo.mp4")
    out.parent.mkdir(parents=True, exist_ok=True)
    # The test bed records the game almost silent, so its audio stays out unless asked for.
    game = edl.get("game_gain", 0.0)
    fade = edl.get("music_fade", 2.0)
    mix = (
        f"[0:a]volume={game}[g];[1:a]afade=t=out:st={seconds - fade:.3f}:d={fade}[m];"
        f"[g][m]amix=inputs=2:normalize=0:duration=first,"
        f"loudnorm=I=-14:TP=-1.5:LRA=11,aresample=48000[a]"
    )
    run(
        [
            paths.ffmpeg(),
            "-v",
            "error",
            "-y",
            "-i",
            str(assembly),
            "-i",
            str(music),
            "-filter_complex",
            mix,
            "-map",
            "0:v",
            "-map",
            "[a]",
            "-t",
            f"{seconds:.4f}",
            "-c:v",
            "libx264",
            "-crf",
            "20" if draft else "17",
            "-preset",
            "fast" if draft else "slow",
            "-pix_fmt",
            "yuv420p",
            "-c:a",
            "aac",
            "-b:a",
            "256k",
            "-movflags",
            "+faststart",
            str(out),
        ]
    )
    print(f"final: {out}")
    if not draft:
        # A smaller copy for sharing; the master stays near-lossless.
        share = out.with_name("subtr-actor-promo-share.mp4")
        run(
            [
                paths.ffmpeg(),
                "-v",
                "error",
                "-y",
                "-i",
                str(out),
                "-c:v",
                "libx264",
                "-crf",
                "23",
                "-maxrate",
                "12M",
                "-bufsize",
                "24M",
                "-preset",
                "slow",
                "-pix_fmt",
                "yuv420p",
                "-c:a",
                "copy",
                "-movflags",
                "+faststart",
                str(share),
            ]
        )
        print(f"share: {share}")


if __name__ == "__main__":
    main()
