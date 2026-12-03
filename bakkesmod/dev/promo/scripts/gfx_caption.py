#!/usr/bin/env python3
"""A one-line caption, bottom centre, for the few things the footage can't say itself.

Usage: gfx_caption.py <name> <text> <seconds> [frame_index ...]
"""

import sys

import gfx
from gfx import ease_in_cubic, ease_out_cubic, ramp

BASE = 1004.0
SIZE = 40
SPACING = 4.5
# Barlow Condensed medium, tracked: average advance per character at SIZE.
ADVANCE = 0.46 * SIZE + SPACING


def make(content, duration):
    width = len(content) * ADVANCE + 110
    left = (gfx.WIDTH - width) / 2

    def frame(t):
        alpha = ease_out_cubic(ramp(t, 0.0, 0.3)) * (
            1 - ease_in_cubic(ramp(t, duration - 0.3, duration))
        )
        grow = ease_out_cubic(ramp(t, 0.0, 0.4))
        body = (
            f'<rect x="{gfx.WIDTH / 2 - width * grow / 2:.1f}" y="{BASE - 46}" '
            f'width="{width * grow:.1f}" height="66" fill="#05070b" opacity="0.74"/>'
            f'<rect x="{left:.1f}" y="{BASE - 46}" width="6" height="66" fill="{gfx.RED}" '
            f'opacity="{grow:.3f}"/>'
            + gfx.text(
                gfx.WIDTH / 2 + 3,
                BASE,
                content,
                SIZE,
                weight=500,
                fill="#f2f4f7",
                spacing=SPACING,
                anchor="middle",
                opacity=ramp(t, 0.15, 0.45),
            )
        )
        return gfx.document(f'<g opacity="{alpha:.3f}">{body}</g>')

    return frame


if __name__ == "__main__":
    name, content, seconds = sys.argv[1], sys.argv[2], float(sys.argv[3])
    only = [int(arg) for arg in sys.argv[4:]] or None
    print(gfx.render(f"cap-{name}", make(content, seconds), seconds, only=only))
