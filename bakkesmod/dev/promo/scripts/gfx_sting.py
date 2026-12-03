#!/usr/bin/env python3
"""Logo sting: the graph draws on, lights the boost, and launches the rocket sense car.

Usage: gfx_sting.py [frame_index ...]   (no arguments renders every frame)
"""

import math
import sys

import gfx
from gfx import (
    CAR_CENTER,
    NODE_BOTTOM,
    NODE_RIGHT,
    NODE_TOP,
    clamp,
    ease_in_out,
    ease_out_back,
    ease_out_cubic,
    ease_out_expo,
    ramp,
)

DURATION = 3.4
MARK_SCALE = 0.56
MARK_X = 180.0
MARK_Y = 200.0
WORD_X = 915.0
WORD_Y = 560.0
PARTS = gfx.logo_parts("rocket-sense")

DEFS = (
    f'<g id="flame">{PARTS["flame"]}</g><g id="car">{PARTS["car"]}</g>'
    '<filter id="glow" x="-50%" y="-50%" width="200%" height="200%">'
    '<feGaussianBlur stdDeviation="26"/></filter>'
    '<filter id="soft" x="-50%" y="-50%" width="200%" height="200%">'
    '<feGaussianBlur stdDeviation="9"/></filter>'
    '<radialGradient id="spot"><stop offset="0" stop-color="#3a4558" stop-opacity="0.75"/>'
    '<stop offset="0.55" stop-color="#242c3a" stop-opacity="0.35"/>'
    '<stop offset="1" stop-color="#0b0e14" stop-opacity="0"/></radialGradient>'
    '<linearGradient id="streak" x1="0" y1="0" x2="1" y2="0">'
    '<stop offset="0" stop-color="#fff" stop-opacity="0.9"/>'
    '<stop offset="1" stop-color="#fff" stop-opacity="0"/></linearGradient>'
)


def pulse(center, t, start, color="red"):
    """A ring that expands from a node as it lights."""
    p = ramp(t, start, start + 0.45)
    if p <= 0 or p >= 1:
        return ""
    radius = gfx.NODE_OUTER * (1 + 2.6 * ease_out_cubic(p))
    return (
        f'<circle cx="{center[0]}" cy="{center[1]}" r="{radius:.1f}" fill="none" '
        f'stroke="{color}" stroke-width="{10 * (1 - p):.1f}" opacity="{(1 - p) * 0.8:.3f}"/>'
    )


def frame(t):
    nodes = (
        ease_out_back(ramp(t, 0.06, 0.28), 2.6),
        ease_out_back(ramp(t, 0.30, 0.52), 2.6),
        ease_out_back(ramp(t, 0.54, 0.76), 2.6),
    )
    edges = (ease_in_out(ramp(t, 0.16, 0.34)), ease_in_out(ramp(t, 0.40, 0.58)))

    ignite = ramp(t, 0.74, 0.92)
    flicker = 1 + 0.07 * math.sin(2 * math.pi * 11 * t) * (1 - ramp(t, 0.9, 2.2) * 0.75)
    flame_scale = ease_out_back(ignite, 2.2) * flicker if ignite > 0 else 0.0

    launch = ramp(t, 0.84, 1.24)
    travel = 1 - ease_out_expo(launch)
    # Settle with a small overshoot along the car's heading.
    settle = ramp(t, 1.24, 1.62)
    bounce = math.sin(settle * math.pi) * 26 * (1 - settle)
    distance = travel * 2300 - bounce
    car_dx, car_dy = -distance * 0.7071, distance * 0.7071

    body = []
    mark = f"translate({MARK_X} {MARK_Y}) scale({MARK_SCALE})"

    # A soft spot behind the mark keeps the black car readable on dark footage.
    spot = clamp(ramp(t, 0.0, 0.5))
    body.append(
        f'<ellipse cx="{MARK_X + 620 * MARK_SCALE:.0f}" cy="{MARK_Y + 640 * MARK_SCALE:.0f}" '
        f'rx="620" ry="520" fill="url(#spot)" opacity="{spot:.3f}"/>'
    )

    # Red bloom behind the glyph, growing as the nodes light.
    lit = (nodes[0] + nodes[1] + nodes[2]) / 3
    if lit > 0:
        body.append(
            f'<g transform="{mark}" opacity="{clamp(lit) * 0.55:.3f}" filter="url(#glow)">'
            f"{gfx.graph(nodes, edges)}</g>"
        )

    layer = []
    if flame_scale > 0:
        x, y = NODE_RIGHT
        layer.append(
            f'<g transform="translate({x} {y}) scale({flame_scale:.4f}) translate({-x} {-y})">'
            f'<use xlink:href="#flame"/></g>'
        )
    if launch > 0:
        # Speed streaks along the heading while the car is still moving.
        speed = clamp(travel * 3.2)
        if speed > 0.02:
            cx, cy = CAR_CENTER[0] + car_dx, CAR_CENTER[1] + car_dy
            for offset, length, width in (
                (-170, 1500, 16),
                (0, 1900, 26),
                (150, 1300, 12),
                (-70, 1100, 8),
                (90, 1650, 10),
            ):
                layer.append(
                    f'<g transform="translate({cx:.1f} {cy:.1f}) rotate(135)" '
                    f'opacity="{speed * 0.55:.3f}">'
                    f'<rect x="60" y="{offset - width / 2}" width="{length * speed:.1f}" '
                    f'height="{width}" fill="url(#streak)"/></g>'
                )
        for ghost in (3, 2, 1):
            lag = ghost * 0.03
            ghost_travel = 1 - ease_out_expo(clamp(launch - lag / 0.4))
            if ghost_travel - travel > 0.004:
                d = ghost_travel * 2300
                layer.append(
                    f'<g transform="translate({-d * 0.7071:.1f} {d * 0.7071:.1f})" '
                    f'opacity="{0.22 / ghost:.3f}"><use xlink:href="#car"/></g>'
                )
        layer.append(
            f'<g transform="translate({car_dx:.1f} {car_dy:.1f})"><use xlink:href="#car"/></g>'
        )
    layer.append(gfx.graph(nodes, edges))
    layer.append(
        pulse(NODE_BOTTOM, t, 0.06) + pulse(NODE_TOP, t, 0.30) + pulse(NODE_RIGHT, t, 0.54)
    )
    body.append(f'<g transform="{mark}">{"".join(layer)}</g>')

    # Arrival: a shockwave from the car and a brief flash.
    shock = ramp(t, 1.22, 1.75)
    if 0 < shock < 1:
        cx = MARK_X + CAR_CENTER[0] * MARK_SCALE
        cy = MARK_Y + CAR_CENTER[1] * MARK_SCALE
        body.append(
            f'<circle cx="{cx:.1f}" cy="{cy:.1f}" r="{120 + 900 * ease_out_cubic(shock):.1f}" '
            f'fill="none" stroke="#fff" stroke-width="{14 * (1 - shock):.1f}" '
            f'opacity="{(1 - shock) * 0.5:.3f}"/>'
        )
    flash = ramp(t, 1.22, 1.40)
    if 0 < flash < 1:
        body.append(
            f'<rect width="{gfx.WIDTH}" height="{gfx.HEIGHT}" fill="#fff" '
            f'opacity="{(1 - flash) * 0.32:.3f}"/>'
        )

    # Wordmark wipes in from the car; the tagline follows.
    word = ease_out_cubic(ramp(t, 1.30, 1.78))
    if word > 0:
        slide = (1 - word) * -70
        body.append(
            f'<clipPath id="wordclip"><rect x="{WORD_X - 40}" y="{WORD_Y - 220}" '
            f'width="{1100 * word:.1f}" height="300"/></clipPath>'
            f'<g clip-path="url(#wordclip)" transform="translate({slide:.1f} 0)">'
            + gfx.text(
                WORD_X,
                WORD_Y,
                "rocket sense",
                140,
                family="Inter",
                weight=800,
                spacing=-4.5,
            )
            + "</g>"
        )
    rule = ease_out_cubic(ramp(t, 1.62, 2.0))
    if rule > 0:
        body.append(
            f'<rect x="{WORD_X + 6}" y="{WORD_Y + 38}" width="{560 * rule:.1f}" height="4" '
            f'fill="{gfx.RED}"/>'
        )
    tag = ease_out_cubic(ramp(t, 1.78, 2.2))
    if tag > 0:
        body.append(
            gfx.text(
                WORD_X + 8,
                WORD_Y + 108 + (1 - tag) * 18,
                "Every mechanic, labeled as it happens",
                46,
                family="Inter",
                weight=500,
                fill="#d5dbe4",
                opacity=tag,
            )
        )
    return gfx.document("".join(body), DEFS)


if __name__ == "__main__":
    only = [int(arg) for arg in sys.argv[1:]] or None
    out_dir, count = gfx.render("sting", frame, DURATION, only=only)
    print(out_dir, count)
