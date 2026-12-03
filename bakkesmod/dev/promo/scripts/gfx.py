"""Vector motion graphics: build one SVG per frame, rasterize with resvg.

Animations are pure functions of time, so every render is repeatable.
"""

import concurrent.futures
import os
import re
import subprocess
import xml.etree.ElementTree as ET

import paths

REPO = paths.REPO
ROOT = paths.WORK
FONTS = REPO / "bakkesmod/subtr-actor/assets/fonts"
FPS = 60
WIDTH = 1920
HEIGHT = 1080
RED = "#ff1f1f"
INK = "#07090d"
SVG_NS = "http://www.w3.org/2000/svg"
ET.register_namespace("", SVG_NS)

# Logo geometry, in the logo's own 1254-unit space.
LOGO_SIZE = 1254.0
NODE_BOTTOM = (98.3, 1189.6)
NODE_TOP = (92.0, 914.0)
NODE_RIGHT = (233.1, 1043.6)
NODE_OUTER = 52.361
NODE_INNER = 30.681
EDGE_WIDTH = 34.398
CAR_CENTER = (760.0, 500.0)


def clamp(value, lo=0.0, hi=1.0):
    return max(lo, min(hi, value))


def ramp(t, start, end):
    return clamp((t - start) / (end - start)) if end > start else float(t >= end)


def ease_out_cubic(p):
    return 1 - (1 - p) ** 3


def ease_in_cubic(p):
    return p**3


def ease_in_out(p):
    return p * p * (3 - 2 * p)


def ease_out_expo(p):
    return 1.0 if p >= 1 else 1 - 2 ** (-10 * p)


def ease_out_back(p, overshoot=1.70158):
    p -= 1
    return 1 + p * p * ((overshoot + 1) * p + overshoot)


def resvg():
    return paths.tool("resvg")


def font_args():
    """The plugin's HUD fonts plus Inter, and nothing from the host system."""
    inter = paths.nix_package("inter") / "share/fonts/truetype"
    return ["--skip-system-fonts", "--use-fonts-dir", str(FONTS), "--use-fonts-dir", str(inter)]


def _serialize(element):
    text = ET.tostring(element, encoding="unicode")
    return re.sub(r'\sxmlns="[^"]+"', "", text)


def logo_parts(variant="subtr-actor"):
    """The logo split into its flame and car, as SVG fragments in logo space."""
    path = (
        REPO / "favicon.svg"
        if variant == "subtr-actor"
        else (paths.SRC / "assets/rocket-sense-logo.svg")
    )
    root = ET.parse(path).getroot()
    children = [child for child in root if child.tag.endswith(("path", "g", "circle", "ellipse"))]
    flame = [children[0], children[1]]
    car = children[2:5]
    # One flame lick is drawn inside the car's detail group.
    for group in car:
        for child in list(group):
            fill = child.get("fill") or ""
            style = child.get("style") or ""
            if child.tag.endswith("path") and (fill == "red" or "fill:red" in style):
                group.remove(child)
                flame.append(child)
    return {
        "flame": "".join(_serialize(element) for element in flame),
        "car": "".join(_serialize(element) for element in car),
    }


def node(center, scale=1.0, opacity=1.0):
    if scale <= 0 or opacity <= 0:
        return ""
    x, y = center
    return (
        f'<g opacity="{opacity:.3f}"><circle cx="{x}" cy="{y}" r="{NODE_OUTER * scale:.2f}" '
        f'fill="red"/><circle cx="{x}" cy="{y}" r="{NODE_INNER * scale:.2f}" fill="#fff"/></g>'
    )


def edge(start, end, progress=1.0):
    if progress <= 0:
        return ""
    x = start[0] + (end[0] - start[0]) * progress
    y = start[1] + (end[1] - start[1]) * progress
    return (
        f'<line x1="{start[0]}" y1="{start[1]}" x2="{x:.2f}" y2="{y:.2f}" stroke="red" '
        f'stroke-width="{EDGE_WIDTH}"/>'
    )


def graph(progress_nodes=(1, 1, 1), progress_edges=(1, 1)):
    """The three-node glyph: bottom, top, right; edges bottom-top, top-right."""
    return (
        edge(NODE_BOTTOM, NODE_TOP, progress_edges[0])
        + edge(NODE_TOP, NODE_RIGHT, progress_edges[1])
        + node(NODE_BOTTOM, progress_nodes[0])
        + node(NODE_TOP, progress_nodes[1])
        + node(NODE_RIGHT, progress_nodes[2])
    )


def text(
    x,
    y,
    content,
    size,
    family="Barlow Condensed",
    weight=600,
    italic=False,
    fill="#fff",
    spacing=0.0,
    anchor="start",
    opacity=1.0,
    extra="",
):
    style = "italic" if italic else "normal"
    return (
        f'<text x="{x:.2f}" y="{y:.2f}" font-family="{family}" font-size="{size}" '
        f'font-weight="{weight}" font-style="{style}" fill="{fill}" opacity="{opacity:.3f}" '
        f'letter-spacing="{spacing}" text-anchor="{anchor}" {extra}>{content}</text>'
    )


def document(body, defs="", width=WIDTH, height=HEIGHT):
    return (
        f'<svg xmlns="{SVG_NS}" xmlns:xlink="http://www.w3.org/1999/xlink" '
        f'viewBox="0 0 {width} {height}" width="{width}" height="{height}">'
        f"<defs>{defs}</defs>{body}</svg>"
    )


def render(name, frame_fn, duration, fps=FPS, only=None):
    """Render `frame_fn(t)` to gfx/<name>/%04d.png. `only` renders chosen frame indices."""
    out_dir = ROOT / "gfx" / name
    out_dir.mkdir(parents=True, exist_ok=True)
    count = round(duration * fps)
    indices = list(range(count)) if only is None else list(only)
    binary = resvg()
    fonts = font_args()

    def one(index):
        svg_path = out_dir / f"{index:04d}.svg"
        svg_path.write_text(frame_fn(index / fps))
        subprocess.run(
            [binary, *fonts, str(svg_path), str(out_dir / f"{index:04d}.png")],
            check=True,
            capture_output=True,
        )
        svg_path.unlink()

    with concurrent.futures.ThreadPoolExecutor(max_workers=os.cpu_count()) as pool:
        list(pool.map(one, indices))
    return out_dir, count
