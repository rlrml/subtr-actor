#!/usr/bin/env python3
"""End card: the subtr-actor mark, then the car repaints into Rocket Sense blue.

Usage: gfx_endcard.py [frame_index ...]
"""

import math
import sys

import gfx
from gfx import ease_in_out, ease_out_back, ease_out_cubic, ramp

DURATION = 7.4
MARK_SCALE = 0.56
MARK_X = 150.0
MARK_Y = 190.0
WORD_X = 890.0
WORD_Y = 470.0
BLUE = "#5b9bf0"
SA = gfx.logo_parts("subtr-actor")
RS = gfx.logo_parts("rocket-sense")
REPAINT = 2.7

DEFS = (
    f'<g id="flame">{SA["flame"]}</g><g id="car">{SA["car"]}</g><g id="car-rs">{RS["car"]}</g>'
    '<filter id="glow" x="-50%" y="-50%" width="200%" height="200%">'
    '<feGaussianBlur stdDeviation="26"/></filter>'
    '<filter id="sweepblur" x="-200%" y="-20%" width="500%" height="140%">'
    '<feGaussianBlur stdDeviation="18 0"/></filter>'
    '<radialGradient id="spot"><stop offset="0" stop-color="#3a4558" stop-opacity="0.75"/>'
    '<stop offset="0.55" stop-color="#242c3a" stop-opacity="0.35"/>'
    '<stop offset="1" stop-color="#0b0e14" stop-opacity="0"/></radialGradient>'
)


def line(
    y,
    content,
    start,
    t,
    size=44,
    fill="#d5dbe4",
    spacing=4.5,
    family="Barlow Condensed",
    weight=500,
):
    p = ease_out_cubic(ramp(t, start, start + 0.45))
    if p <= 0:
        return ""
    return gfx.text(
        WORD_X + 8,
        y + (1 - p) * 16,
        content,
        size,
        weight=weight,
        fill=fill,
        spacing=spacing,
        opacity=p,
        family=family,
    )


def frame(t):
    intro = ease_out_cubic(ramp(t, 0.0, 0.5))
    pop = ease_out_back(ramp(t, 0.0, 0.45), 1.4)
    flicker = 1 + 0.035 * math.sin(2 * math.pi * 9 * t)
    mark = (
        f"translate({MARK_X + 620 * MARK_SCALE * (1 - pop):.1f} "
        f"{MARK_Y + 640 * MARK_SCALE * (1 - pop):.1f}) scale({MARK_SCALE * pop:.4f})"
    )
    body = [
        f'<ellipse cx="{MARK_X + 620 * MARK_SCALE:.0f}" cy="{MARK_Y + 640 * MARK_SCALE:.0f}" '
        f'rx="620" ry="520" fill="url(#spot)" opacity="{intro:.3f}"/>',
        f'<g transform="{mark}" opacity="0.5" filter="url(#glow)">{gfx.graph()}</g>',
    ]
    x, y = gfx.NODE_RIGHT
    sweep = ease_in_out(ramp(t, REPAINT, REPAINT + 0.75))
    front = -700 + 1800 * sweep
    layer = [
        f'<g transform="translate({x} {y}) scale({flicker:.4f}) translate({-x} {-y})">'
        f'<use xlink:href="#flame"/></g>',
        '<use xlink:href="#car"/>',
    ]
    if sweep > 0:
        layer.append(
            f'<clipPath id="paint"><rect x="-3000" y="-3000" width="{3000 + front:.1f}" '
            f'height="6000" transform="rotate(-45)"/></clipPath>'
            f'<g clip-path="url(#paint)"><use xlink:href="#car-rs"/></g>'
        )
        if sweep < 1:
            layer.append(
                f'<g transform="rotate(-45)" opacity="{math.sin(sweep * math.pi) * 0.9:.3f}">'
                f'<rect x="{front - 14:.1f}" y="-1400" width="28" height="2200" fill="#fff" '
                f'filter="url(#sweepblur)"/></g>'
            )
    layer.append(gfx.graph())
    body.append(f'<g transform="{mark}" opacity="{intro:.3f}">{"".join(layer)}</g>')

    word = ease_out_cubic(ramp(t, 0.25, 0.75))
    if word > 0:
        body.append(
            f'<clipPath id="wordclip"><rect x="{WORD_X - 40}" y="{WORD_Y - 220}" '
            f'width="{1100 * word:.1f}" height="300"/></clipPath>'
            f'<g clip-path="url(#wordclip)" transform="translate({(1 - word) * -60:.1f} 0)">'
            + gfx.text(
                WORD_X, WORD_Y, f'subtr<tspan fill="{gfx.RED}">-</tspan>actor', 232, italic=True
            )
            + "</g>"
        )
    rule = ease_out_cubic(ramp(t, 0.55, 0.95))
    if rule > 0:
        body.append(
            f'<rect x="{WORD_X + 6}" y="{WORD_Y + 38}" width="{760 * rule:.1f}" '
            f'height="5" fill="{gfx.RED}"/>'
        )
    body.append(line(WORD_Y + 106, "MECHANICS HUD + ADVANCED STATS FOR BAKKESMOD", 0.75, t))
    body.append(
        line(
            WORD_Y + 162,
            "LIVE MATCHES AND REPLAYS · FREE AND OPEN SOURCE",
            0.95,
            t,
            size=36,
            fill="#9aa5b4",
            spacing=4.0,
        )
    )
    body.append(
        line(
            WORD_Y + 236,
            "github.com/rlrml/subtr-actor",
            1.2,
            t,
            size=38,
            fill="#fff",
            spacing=0.5,
            family="JetBrains Mono",
        )
    )

    # The second lockup arrives with the repaint.
    sense = ease_out_cubic(ramp(t, REPAINT + 0.35, REPAINT + 0.85))
    if sense > 0:
        base = WORD_Y + 416
        body.append(
            gfx.text(
                WORD_X + 8,
                base - 104 + (1 - sense) * 14,
                "THE ENGINE BEHIND",
                30,
                weight=500,
                fill="#9aa5b4",
                spacing=5.0,
                opacity=sense,
            )
        )
        body.append(
            f'<clipPath id="senseclip"><rect x="{WORD_X - 40}" y="{base - 110}" '
            f'width="{900 * sense:.1f}" height="150"/></clipPath>'
            f'<g clip-path="url(#senseclip)" transform="translate({(1 - sense) * -40:.1f} 0)">'
            + gfx.text(
                WORD_X + 4, base, f'Rocket <tspan fill="{BLUE}">Sense</tspan>', 112, italic=True
            )
            + "</g>"
        )
        body.append(
            line(
                base + 52,
                "REPLAY ANALYTICS IN YOUR BROWSER",
                REPAINT + 0.6,
                t,
                size=30,
                fill="#9aa5b4",
                spacing=4.0,
            )
        )
    return gfx.document("".join(body), DEFS)


if __name__ == "__main__":
    only = [int(arg) for arg in sys.argv[1:]] or None
    print(gfx.render("endcard", frame, DURATION, only=only))
