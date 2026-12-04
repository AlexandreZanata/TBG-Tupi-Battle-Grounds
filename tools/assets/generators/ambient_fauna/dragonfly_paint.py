"""Painters for the dragonfly: banded body, compound eyes, veined wings with an alpha outline (ENV12).

Colours are an artistic interpretation borrowed from living hawker
dragonflies (Aeshnidae): brown thorax with oblique pale stripes, a dark
abdomen with pale segment rings and paired dorsal spots, dark green eyes.
The validator allows only opaque or alpha-masked materials, so the wing
membrane is a pale, glossy, smoky surface with dark veins rather than true
transparency; its outline, a nodus and the pterostigma are painted.
"""

import numpy as np

from . import paint
from .bird_paint import _rgba
from .paint import mix, smoothstep, srgb

THORAX = srgb(0.32, 0.25, 0.14)
STRIPE = srgb(0.56, 0.62, 0.34)
ABDOMEN = srgb(0.15, 0.12, 0.085)
RING = srgb(0.42, 0.40, 0.29)
SPOT = srgb(0.42, 0.60, 0.55)
EYE = srgb(0.20, 0.31, 0.21)
FACE = srgb(0.62, 0.62, 0.40)
LEG = srgb(0.08, 0.07, 0.06)
MEMBRANE = srgb(0.80, 0.82, 0.80)
AMBER = srgb(0.74, 0.60, 0.36)
VEIN = srgb(0.16, 0.14, 0.11)
STIGMA = srgb(0.20, 0.13, 0.07)
THORAX_END = 0.28  # body texture v where the abdomen starts


def body_painter(seed):
    def painter(u, v):
        top = smoothstep(0.30, 0.0, np.abs(u - 0.25))
        side = 1.0 - top - smoothstep(0.25, 0.0, np.abs(u - 0.75))
        color = np.where((v < THORAX_END)[..., None], THORAX, ABDOMEN)
        # Thorax: two oblique pale stripes on each side.
        slant = v + 0.05 * np.cos(np.pi * 4.0 * u)
        stripes = sum(smoothstep(0.022, 0.008, np.abs(slant - c)) for c in (0.11, 0.20))
        color = mix(color, STRIPE, 0.85 * stripes * np.clip(side + 0.4 * top, 0.0, 1.0) * (v < THORAX_END))
        # Abdomen: eight segments with pale rings and paired dorsal spots.
        segment = np.clip((v - THORAX_END) / (1.0 - THORAX_END), 0.0, 1.0) * 8.0
        local = segment - np.floor(segment)
        abdomen = v >= THORAX_END
        color = mix(color, RING, 0.7 * smoothstep(0.10, 0.0, local) * abdomen)
        spot_u = smoothstep(0.05, 0.02, np.abs(np.abs(u - 0.25) - 0.07))
        spot_v = smoothstep(0.22, 0.10, np.abs(local - 0.42))
        color = mix(color, SPOT, 0.85 * spot_u * spot_v * abdomen * (segment < 7.6))
        color = mix(color, color * 1.6 + 0.04, 0.35 * smoothstep(0.2, 0.0, np.abs(u - 0.75)))
        color = color * (0.92 + 0.12 * paint.noise2(u, v, 14.0, seed))[..., None]
        return _rgba(color, np.ones(u.shape)), np.full(u.shape, 0.42)

    return painter


def eye_painter():
    def painter(u, v):
        color = mix(EYE * 0.7, EYE * 1.25, smoothstep(0.9, 0.3, v))
        facets = 0.94 + 0.06 * np.sin(u * 160.0) * np.sin(v * 160.0)
        return _rgba(color * facets[..., None], np.ones(u.shape)), np.full(u.shape, 0.18)

    return painter


def flat_painter(color, rough):
    def painter(u, v):
        return _rgba(np.broadcast_to(color, u.shape + (3,)).copy(), np.ones(u.shape)), np.full(u.shape, rough)

    return painter


def wing_painter(hind):
    def painter(u, v):
        # u: 0 leading edge .. 1 trailing edge; v: 0 hinge .. 1 tip.
        # Straight leading edge to the tip; the trailing edge sweeps up to meet it in a rounded tip.
        lead = 0.015 + 0.30 * smoothstep(0.94, 1.0, v) ** 2
        trail = (0.985 if hind else 0.97) - 0.62 * smoothstep(0.78, 1.0, v) ** 1.6
        trail = trail - (0.0 if hind else 0.25 * smoothstep(0.08, 0.0, v))
        inside = (u >= lead) & (u <= trail) & (v <= 0.995)
        color = mix(MEMBRANE, AMBER, 0.45 * smoothstep(0.16, 0.0, v))
        veins = np.zeros(u.shape)
        for position, weight in ((0.03, 1.0), (0.08, 0.7), (0.15, 0.6), (0.30, 0.45), (0.46, 0.4), (0.63, 0.35),
                                 (0.80, 0.3)):
            line = position + 0.06 * v * (position - 0.03)
            veins = np.maximum(veins, weight * smoothstep(0.016, 0.006, np.abs(u - line)))
        cross = smoothstep(0.06, 0.0, np.abs((v * 22.0 + 0.6 * np.floor(u * 9.0) * 0.37) % 1.0 - 0.5) - 0.44)
        veins = np.maximum(veins, 0.22 * cross)
        nodus = smoothstep(0.025, 0.0, np.abs(v - 0.45)) * smoothstep(0.2, 0.05, u)
        color = mix(color, VEIN, 0.8 * np.maximum(veins, nodus))
        stigma = smoothstep(0.02, 0.0, np.abs(v - 0.84) - 0.035) * smoothstep(0.03, 0.0, u - 0.11)
        color = mix(color, STIGMA, stigma)
        return _rgba(color, inside.astype(np.float64)), np.full(u.shape, 0.16)

    return painter


def layout():
    rect = paint.Rect
    return {
        "body": rect(0.0, 0.0, 0.30, 1.0), "eye": rect(0.30, 0.0, 0.46, 0.5), "face": rect(0.30, 0.5, 0.38, 0.62),
        "leg": rect(0.38, 0.5, 0.46, 0.62), "edge": rect(0.30, 0.70, 0.36, 0.76),
        "wing_fore": rect(0.50, 0.0, 0.75, 1.0), "wing_hind": rect(0.75, 0.0, 1.0, 1.0),
    }


def painters(seed):
    return {
        "body": ("planar", body_painter(seed)), "eye": ("planar", eye_painter()),
        "face": ("planar", flat_painter(FACE, 0.40)), "leg": ("planar", flat_painter(LEG, 0.50)),
        "wing_fore": ("planar", wing_painter(False)), "wing_hind": ("planar", wing_painter(True)),
    }
