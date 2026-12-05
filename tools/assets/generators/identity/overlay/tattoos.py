"""Tattoos on the left arm: original Origins motifs drawn in centimetres on the arm's surface.

Each motif is drawn in a local frame on the arm chart: `a` around the arm (centimetres of surface arc,
0 at the motif's centre line on the front-top of the arm) and `b` along it (centimetres toward the
shoulder). The motifs come from the game's own world: raptor tracks, ferns, carnotaur teeth, ankylosaur
plates, the crossing stars, river braids, the ipe blossom, a terror bird feather, amber, chevrons, a vine
and the hunting moon (ART-016-I05).
"""

import numpy as np

from .. import overlay_uv
from . import draw

LINE = 0.22
CENTRE_PHI = -0.45


def _arm_frame(surface):
    """(a, b, s, arm) for the left arm quarter of the overlay square."""
    point = surface.point
    phi, s = (value.reshape(point.shape[:-1]) for value in overlay_uv.arm_coordinates(point.reshape(-1, 3)))
    offset = point - overlay_uv.SHOULDER
    radial = offset - np.multiply.outer(offset @ overlay_uv.ARM_AXIS, overlay_uv.ARM_AXIS)
    radius = np.linalg.norm(radial, axis=-1) * 100
    arm = np.zeros(surface.covered.shape, dtype=bool)
    arm[overlay_uv.LAYER_SIZE // 2:, : overlay_uv.LAYER_SIZE // 4] = True
    wrapped = np.angle(np.exp(1j * (phi - CENTRE_PHI)))
    return wrapped * radius, -s * overlay_uv.ARM_LENGTH * 100, s, arm


def _at(b, s_centre):
    return b + s_centre * overlay_uv.ARM_LENGTH * 100


def raptor_track(a, b):
    toes = [draw.polyline(a, b, ((0, 0.3), (dx, 3.0 - abs(dx) * 0.35)), 0.42, taper=(1.0, 0.25)) for dx in (-1.5, 0, 1.5)]
    heel = draw.ellipse(a, b, (0, -0.6), (0.95, 0.75))
    return np.maximum.reduce(toes + [heel])


def fern_spiral(a, b):
    angle = np.arctan2(b - 1.0, a)
    radius = np.hypot(a, b - 1.0)
    best = np.full(np.shape(a), 9.0)
    for turn in range(3):
        target = 0.32 * (angle + np.pi + 2 * np.pi * turn) / 2
        best = np.minimum(best, np.abs(radius - target))
    spiral = (1 - draw.smooth(LINE * 0.7, LINE * 1.2, best)) * (radius < 2.1)
    stem = draw.polyline(a, b, ((1.9, 1.0), (1.6, -1.5), (0.8, -4.0)), LINE, taper=(1.0, 0.6))
    leaves = [draw.polyline(a, b, ((1.75 - 0.15 * k, -0.6 - 1.1 * k), (2.9 - 0.2 * k, -0.2 - 1.1 * k)), 0.3, taper=(1, 0.2))
              for k in range(3)]
    return np.maximum.reduce([spiral, stem] + leaves)


def carnotaur_teeth(a, b, circumference):
    period = circumference / np.maximum(np.round(circumference / 1.7), 1)
    phase = np.mod(a, period) / period - 0.5
    teeth = (b < 0.2) & (b > -1.5) & (np.abs(phase) < 0.5 * (b + 1.5) / 1.7)
    border = (1 - draw.smooth(0.12, 0.22, np.abs(b - 0.45)))
    return np.maximum(teeth.astype(float), border)


def ankylo_plates(a, b):
    marks = []
    for row in range(4):
        for col in (-1, 0, 1):
            cx, cy = col * 1.75 + (0.87 if row % 2 else 0), 3.0 - row * 1.55
            dx, dy = np.abs(a - cx), np.abs(b - cy)
            hexagon = np.maximum(dx * 0.866 + dy * 0.5, dy)
            marks.append(1 - draw.smooth(0.12, 0.22, np.abs(hexagon - 0.7)))
    return np.maximum.reduce(marks)


def _star(a, b, centre, size):
    dx, dy = a - centre[0], b - centre[1]
    angle = np.arctan2(dy, dx)
    radius = size * (0.35 + 0.65 * np.abs(np.cos(2 * angle)) ** 5)
    return 1 - draw.smooth(radius * 0.85, radius * 1.1, np.hypot(dx, dy))


def crossing_stars(a, b):
    centres = ((-1.6, 2.4), (-0.3, 1.2), (1.1, 1.8), (1.8, -0.6))
    line = draw.polyline(a, b, centres, 0.07)
    return np.maximum(np.maximum.reduce([_star(a, b, c, s) for c, s in zip(centres, (0.8, 0.55, 0.7, 0.9))]), line)


def braided_river(a, b):
    strands = [draw.polyline(a, b, [(0.9 * np.sin(t * np.pi / 2 + phase), 4.5 - t) for t in np.linspace(0, 9, 40)],
                             LINE * 1.2) for phase in (0.0, np.pi)]
    return np.maximum.reduce(strands)


def ipe_blossom(a, b):
    petals = []
    for k in range(5):
        angle = np.pi / 2 + k * 2 * np.pi / 5
        centre = (0.95 * np.cos(angle), 0.95 * np.sin(angle))
        petals.append(draw.ellipse(a, b, centre, (0.85, 0.55), soft=0.12, angle=angle))
    gaps = [draw.polyline(a, b, ((0, 0), (2.0 * np.cos(np.pi / 2 + (k + 0.5) * 2 * np.pi / 5),
                                         2.0 * np.sin(np.pi / 2 + (k + 0.5) * 2 * np.pi / 5))), 0.10)
            for k in range(5)]
    centre = draw.ellipse(a, b, (0, 0), (0.35, 0.35))
    flower = np.maximum.reduce(petals) * (1 - np.maximum.reduce(gaps))
    ring = draw.ellipse(a, b, (0, 0), (0.5, 0.5)) * (1 - centre)
    return np.clip(flower - ring, 0, 1)


def terror_bird_feather(a, b):
    shaft = draw.polyline(a, b, ((0.2, -4.5), (0.0, 0.0), (-0.3, 4.5)), 0.12, taper=(1.0, 0.4))
    vane = draw.ellipse(a, b, (0.0, 0.8), (1.25, 3.9), soft=0.08)
    outline = vane * (1 - draw.ellipse(a, b, (0.0, 0.8), (1.05, 3.7), soft=0.08))
    phase = (b - 0.9 * np.abs(a)) / 0.55
    barbs = 1 - draw.smooth(0.10, 0.20, np.abs(phase - np.round(phase)))
    return np.maximum.reduce((shaft, outline, vane * barbs))


def amber_drop(a, b):
    drop = draw.ellipse(a, b, (0, -0.3), (1.0, 1.0)) + draw.polyline(a, b, ((0, 0.2), (0, 1.8)), 0.9, taper=(1.0, 0.05))
    inner = draw.ellipse(a, b, (0, -0.3), (0.72, 0.72)) + draw.polyline(a, b, ((0, 0.2), (0, 1.4)), 0.62, taper=(1.0, 0.05))
    body = draw.ellipse(a, b, (0, -0.25), (0.18, 0.35))
    return np.clip(np.clip(drop, 0, 1) - np.clip(inner, 0, 1) + body, 0, 1)


def frontier_chevrons(a, b):
    return np.maximum.reduce([draw.polyline(a, b, ((-1.5, y - 1.0), (0, y), (1.5, y - 1.0)), 0.3) for y in (2.4, 1.0, -0.4, -1.8)])


def vine_ring(a, b, circumference):
    wave = 0.6 * np.sin(a * 2 * np.pi / (circumference / np.maximum(np.round(circumference / 4.0), 1)))
    vine = 1 - draw.smooth(0.10, 0.20, np.abs(b - wave))
    period = circumference / np.maximum(np.round(circumference / 2.0), 1)
    phase = np.mod(a, period) - period / 2
    side = np.where(np.mod(np.floor(a / period), 2) == 0, 1.0, -1.0)
    leaves = draw.ellipse(phase, b - wave - side * 0.55, (0, 0), (0.45, 0.25), soft=0.15)
    return np.maximum(vine, leaves)


def hunting_moon(a, b):
    outer = draw.ellipse(a, b, (0, 0.6), (1.7, 1.7), soft=0.06)
    inner = draw.ellipse(a, b, (0.65, 0.95), (1.45, 1.45), soft=0.06)
    dots = np.maximum.reduce([draw.ellipse(a, b, (x, -1.7), (0.22, 0.22)) for x in (-0.6, 0.0, 0.6)])
    return np.maximum(outer * (1 - inner), dots)


# Tattoo id -> (centre along the arm, 0 shoulder to 1 fingertips; motif; wraps around the whole arm).
TATTOOS = {
    "raptor_track": (0.57, raptor_track, False), "fern_spiral": (0.21, fern_spiral, False),
    "carnotaur_teeth": (0.50, carnotaur_teeth, True), "ankylo_plates": (0.58, ankylo_plates, False),
    "crossing_stars": (0.20, crossing_stars, False), "braided_river": (0.58, braided_river, False),
    "ipe_blossom": (0.16, ipe_blossom, False), "terror_bird_feather": (0.58, terror_bird_feather, False),
    "amber_drop": (0.72, amber_drop, False), "frontier_chevrons": (0.24, frontier_chevrons, False),
    "vine_ring": (0.30, vine_ring, True), "hunting_moon": (0.20, hunting_moon, False),
}


def _circumference(surface, arm, s, centre):
    """Surface circumference of the arm at `centre` (centimetres), for motifs that ring the arm."""
    ring = surface.point[arm & (np.abs(s - centre) < 0.01)] - overlay_uv.SHOULDER
    radial = ring - np.multiply.outer(ring @ overlay_uv.ARM_AXIS, overlay_uv.ARM_AXIS)
    return float(np.median(np.linalg.norm(radial, axis=-1))) * 2 * np.pi * 100


def tattoo(surface, tattoo_id):
    a, b, s, arm = _arm_frame(surface)
    centre, motif, ring = TATTOOS[tattoo_id]
    local = _at(b, centre)
    value = motif(a, local, _circumference(surface, arm, s, centre)) if ring else motif(a, local)
    return np.clip(value, 0, 1) * arm
