#!/usr/bin/env python3
"""Still mock-ups of alternative end cards.

Usage: gfx_endcard_options.py  (writes PROMO_WORK/out/endcard-options/)
"""

import subprocess

import gfx
import paths

BLUE = "#5b9bf0"
MUTED = "#9aa5b4"
BG = (
    '<rect width="1920" height="1080" fill="#0b0e14"/>'
    '<radialGradient id="spot"><stop offset="0" stop-color="#3a4558" stop-opacity="0.6"/>'
    '<stop offset="1" stop-color="#0b0e14" stop-opacity="0"/></radialGradient>'
)


def raw_logo(variant):
    path = (
        gfx.REPO / "favicon.svg"
        if variant == "subtr-actor"
        else (paths.SRC / "assets/rocket-sense-logo.svg")
    )
    text = path.read_text()
    return text[text.index(">", text.index("<svg")) + 1 : text.rindex("</svg>")]


def logo(variant, x, y, size):
    scale = size / gfx.LOGO_SIZE
    return f'<g transform="translate({x} {y}) scale({scale:.4f})">{raw_logo(variant)}</g>'


def inter(x, y, content, size, weight=700, fill="#fff", anchor="start", spacing=0.0):
    return gfx.text(
        x,
        y,
        content,
        size,
        family="Inter",
        weight=weight,
        fill=fill,
        anchor=anchor,
        spacing=spacing,
    )


def option_a():
    """Equal billing: both marks side by side, Inter throughout."""
    body = [BG, '<ellipse cx="960" cy="470" rx="1000" ry="520" fill="url(#spot)"/>']
    for variant, cx, name, role in (
        ("subtr-actor", 560, "subtr-actor", "Mechanics HUD and stats for BakkesMod"),
        ("rocket-sense", 1360, "Rocket Sense", "Replay analytics in your browser"),
    ):
        body.append(logo(variant, cx - 230, 150, 460))
        body.append(inter(cx, 730, name, 92, weight=800, anchor="middle", spacing=-2.5))
        body.append(inter(cx, 792, role, 34, weight=500, fill=MUTED, anchor="middle"))
    body.append('<rect x="958" y="250" width="4" height="520" fill="#232b38"/>')
    body.append(
        inter(
            960,
            930,
            "One engine. Every mechanic, labeled as it happens.",
            40,
            weight=600,
            anchor="middle",
        )
    )
    body.append(
        inter(960, 992, "github.com/rlrml/subtr-actor", 32, weight=500, fill=MUTED, anchor="middle")
    )
    return gfx.document("".join(body))


def option_b():
    """Current layout, upright Inter, Rocket Sense shown with its own mark."""
    body = [BG, '<ellipse cx="500" cy="540" rx="640" ry="540" fill="url(#spot)"/>']
    body.append(logo("subtr-actor", 90, 170, 720))
    body.append(inter(860, 440, "subtr-actor", 168, weight=800, spacing=-6))
    body.append(
        inter(
            866,
            520,
            "Mechanics HUD and advanced stats for BakkesMod",
            40,
            weight=500,
            fill="#d5dbe4",
        )
    )
    body.append(
        inter(
            866, 576, "Live matches and replays. Free and open source.", 34, weight=500, fill=MUTED
        )
    )
    body.append(inter(866, 652, "github.com/rlrml/subtr-actor", 34, weight=600))
    body.append('<rect x="866" y="720" width="820" height="2" fill="#232b38"/>')
    body.append(logo("rocket-sense", 856, 752, 150))
    body.append(inter(1024, 812, "The engine behind", 26, weight=500, fill=MUTED))
    body.append(inter(1022, 872, "Rocket Sense", 62, weight=800, spacing=-1.5))
    return gfx.document("".join(body))


def option_c():
    """Rocket Sense leads; subtr-actor credited as the engine."""
    body = [BG, '<ellipse cx="960" cy="420" rx="900" ry="520" fill="url(#spot)"/>']
    body.append(logo("rocket-sense", 700, 70, 520))
    body.append(inter(960, 690, "Rocket Sense", 132, weight=800, anchor="middle", spacing=-4.5))
    body.append(
        inter(
            960,
            760,
            "Every mechanic, labeled as it happens",
            42,
            weight=500,
            fill="#d5dbe4",
            anchor="middle",
        )
    )
    body.append('<rect x="760" y="820" width="400" height="2" fill="#232b38"/>')
    body.append(logo("subtr-actor", 596, 850, 120))
    body.append(inter(734, 902, "BakkesMod plugin powered by", 26, weight=500, fill=MUTED))
    body.append(inter(734, 950, "subtr-actor", 44, weight=700, spacing=-0.5))
    body.append(inter(1030, 950, "github.com/rlrml/subtr-actor", 30, weight=500, fill=MUTED))
    return gfx.document("".join(body))


if __name__ == "__main__":
    out = paths.WORK / "out/endcard-options"
    out.mkdir(parents=True, exist_ok=True)
    for name, build in (("a", option_a), ("b", option_b), ("c", option_c)):
        svg = out / f"endcard-{name}.svg"
        svg.write_text(build())
        subprocess.run(
            [gfx.resvg(), *gfx.font_args(), str(svg), str(out / f"endcard-{name}.png")], check=True
        )
        print(out / f"endcard-{name}.png")
