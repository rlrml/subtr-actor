#!/usr/bin/env python3
"""Lower third naming the player and the match a clip comes from.

Usage: gfx_lower_third.py <name> <title> <subtitle> <seconds> [frame_index ...]
"""

import sys

import gfx
from gfx import ease_in_cubic, ease_out_cubic, ramp

X = 84.0
BASE = 962.0
GLYPH_SCALE = 0.30


def make(title, subtitle, duration):
    def frame(t):
        out = ramp(t, duration - 0.35, duration)
        alpha = 1 - ease_in_cubic(out)
        bar = ease_out_cubic(ramp(t, 0.0, 0.28))
        name = ease_out_cubic(ramp(t, 0.12, 0.55))
        sub = ease_out_cubic(ramp(t, 0.30, 0.70))
        glyph = ramp(t, 0.0, 0.5)
        nodes = tuple(gfx.ease_out_back(ramp(glyph, a, a + 0.4), 2.4) for a in (0.0, 0.3, 0.6))
        edges = (ramp(glyph, 0.15, 0.5), ramp(glyph, 0.45, 0.8))
        body = [
            f'<rect x="0" y="{BASE - 150}" width="1200" height="260" fill="url(#plate)" '
            f'opacity="{bar * 0.9:.3f}"/>',
            # The glyph sits where it does in the logo: lower left of the text.
            f'<g transform="translate({X - 28} {BASE - 96 - 914 * GLYPH_SCALE + 14}) '
            f'scale({GLYPH_SCALE})">{gfx.graph(nodes, edges)}</g>',
        ]
        text_x = X + 98
        if name > 0:
            body.append(
                f'<clipPath id="nameclip"><rect x="{text_x - 20}" y="{BASE - 110}" '
                f'width="{1300 * name:.1f}" height="130"/></clipPath>'
                f'<g clip-path="url(#nameclip)" transform="translate({(1 - name) * -36:.1f} 0)">'
                + gfx.text(text_x, BASE - 24, title, 84, italic=True)
                + "</g>"
            )
        if sub > 0:
            body.append(
                gfx.text(
                    text_x + 3,
                    BASE + 22 + (1 - sub) * 12,
                    subtitle,
                    31,
                    weight=500,
                    fill="#d5dbe4",
                    spacing=3.2,
                    opacity=sub,
                )
            )
        return gfx.document(f'<g opacity="{alpha:.3f}">{"".join(body)}</g>', DEFS)

    return frame


DEFS = (
    '<linearGradient id="plate" x1="0" y1="0" x2="1" y2="0">'
    '<stop offset="0" stop-color="#05070b" stop-opacity="0.78"/>'
    '<stop offset="0.55" stop-color="#05070b" stop-opacity="0.45"/>'
    '<stop offset="1" stop-color="#05070b" stop-opacity="0"/></linearGradient>'
)


if __name__ == "__main__":
    name, title, subtitle, seconds = sys.argv[1], sys.argv[2], sys.argv[3], float(sys.argv[4])
    only = [int(arg) for arg in sys.argv[5:]] or None
    print(gfx.render(f"lt-{name}", make(title, subtitle, seconds), seconds, only=only))
