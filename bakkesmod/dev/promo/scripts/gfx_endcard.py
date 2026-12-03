#!/usr/bin/env python3
"""End card: rocket sense, its site, and the BakkesMod plugin built on subtr-actor.

Usage: gfx_endcard.py [frame_index ...]
"""

import math
import sys

import gfx
from gfx import NODE_RIGHT, ease_out_back, ease_out_cubic, ramp

DURATION = 7.4
MUTED = "#9aa5b4"
SOFT = "#d5dbe4"
MARK_SIZE = 470.0
MARK_X = 725.0
MARK_Y = 40.0
SITE = "rocket-sense.duckdns.org"
SMALL_SIZE = 118.0
RS = gfx.logo_parts("rocket-sense")

DEFS = (
    f'<g id="flame">{RS["flame"]}</g><g id="car">{RS["car"]}</g>'
    '<filter id="glow" x="-50%" y="-50%" width="200%" height="200%">'
    '<feGaussianBlur stdDeviation="26"/></filter>'
    '<radialGradient id="spot"><stop offset="0" stop-color="#3a4558" stop-opacity="0.7"/>'
    '<stop offset="0.55" stop-color="#242c3a" stop-opacity="0.3"/>'
    '<stop offset="1" stop-color="#0b0e14" stop-opacity="0"/></radialGradient>'
)


def inter(x, y, content, size, weight=500, fill="#fff", spacing=0.0, opacity=1.0, anchor="start"):
    return gfx.text(
        x,
        y,
        content,
        size,
        family="Inter",
        weight=weight,
        fill=fill,
        spacing=spacing,
        opacity=opacity,
        anchor=anchor,
    )


def rise(t, start, length=0.45):
    return ease_out_cubic(ramp(t, start, start + length))


def mark(t):
    pop = ease_out_back(ramp(t, 0.0, 0.5), 1.5)
    if pop <= 0:
        return ""
    scale = MARK_SIZE / gfx.LOGO_SIZE * pop * (1 + 0.025 * t / DURATION)
    cx, cy = MARK_X + MARK_SIZE / 2, MARK_Y + MARK_SIZE / 2
    transform = (
        f"translate({cx:.1f} {cy:.1f}) scale({scale:.4f}) "
        f"translate({-gfx.LOGO_SIZE / 2} {-gfx.LOGO_SIZE / 2})"
    )
    x, y = NODE_RIGHT
    flicker = 1 + 0.04 * math.sin(2 * math.pi * 9 * t)
    nodes = tuple(ease_out_back(ramp(t, start, start + 0.25), 2.4) for start in (0.1, 0.2, 0.3))
    edges = (rise(t, 0.15, 0.2), rise(t, 0.25, 0.2))
    return (
        f'<g transform="{transform}" opacity="{min(1.0, pop):.3f}">'
        f'<g opacity="0.5" filter="url(#glow)">{gfx.graph(nodes, edges)}</g>'
        f'<g transform="translate({x} {y}) scale({flicker:.4f}) translate({-x} {-y})">'
        f'<use xlink:href="#flame"/></g><use xlink:href="#car"/>'
        f"{gfx.graph(nodes, edges)}</g>"
    )


def wordmark(t):
    word = rise(t, 0.3, 0.55)
    if word <= 0:
        return ""
    half = 560 * word
    return (
        f'<clipPath id="wordclip"><rect x="{960 - half:.1f}" y="470" width="{2 * half:.1f}" '
        f'height="220"/></clipPath><g clip-path="url(#wordclip)">'
        + inter(
            960,
            640 + (1 - word) * 24,
            "rocket sense",
            132,
            weight=800,
            spacing=-4.5,
            anchor="middle",
        )
        + "</g>"
    )


def footer(t):
    p = rise(t, 1.25)
    if p <= 0:
        return ""
    dy = (1 - p) * 14
    scale = SMALL_SIZE / gfx.LOGO_SIZE
    return (
        f'<g opacity="{p:.3f}" transform="translate(0 {dy:.1f})">'
        f'<g transform="translate(540 872) scale({scale:.4f})">'
        f"{gfx.logo_parts()['flame']}{gfx.logo_parts()['car']}{gfx.graph()}</g>"
        + inter(678, 922, "Free BakkesMod plugin, built on", 26, fill=MUTED)
        + inter(676, 970, "subtr-actor", 44, weight=700, spacing=-0.5)
        + inter(972, 970, "github.com/rlrml/subtr-actor", 30, fill=MUTED)
        + "</g>"
    )


def frame(t):
    spot = rise(t, 0.0, 0.5)
    body = [
        f'<ellipse cx="960" cy="420" rx="900" ry="520" fill="url(#spot)" opacity="{spot:.3f}"/>',
        mark(t),
        wordmark(t),
    ]
    tag = rise(t, 0.7)
    if tag > 0:
        body.append(
            inter(
                960,
                708 + (1 - tag) * 16,
                "Every mechanic, in every replay",
                44,
                fill=SOFT,
                opacity=tag,
                anchor="middle",
            )
        )
    site = rise(t, 0.95)
    if site > 0:
        body.append(
            f'<g opacity="{site:.3f}" transform="translate(0 {(1 - site) * 14:.1f})">'
            '<rect x="690" y="748" width="540" height="62" rx="31" fill="#121823" '
            'stroke="#3a4558" stroke-width="2"/>'
            + inter(960, 790, SITE, 34, weight=600, anchor="middle")
            + "</g>"
        )
    rule = rise(t, 1.1, 0.4)
    if rule > 0:
        body.append(
            f'<rect x="{960 - 200 * rule:.1f}" y="848" width="{400 * rule:.1f}" '
            f'height="2" fill="#2c3546"/>'
        )
    body.append(footer(t))
    return gfx.document("".join(body), DEFS)


if __name__ == "__main__":
    only = [int(arg) for arg in sys.argv[1:]] or None
    print(gfx.render("endcard", frame, DURATION, only=only))
