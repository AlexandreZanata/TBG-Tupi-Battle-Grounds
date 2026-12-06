"""Upper-body garments: the torso shell of tunics, jerkins, coats and cuirass jacks, and sleeves.

The torso shell runs from a hem to a neckline that covers the hidden torso border with the ART-017
margin (the torso region climbs to 1.556 m at the nape). Sleeves start inside the shoulder so the torso
shell and the sleeve cross along a natural armhole seam.
"""

from math import cos, pi

import numpy as np

from .. import garments, shapes
from . import path

# Highest hidden torso vertex: front 1.442 m, sides about 1.54 m, nape 1.556 m; the margin adds 15 mm.
NECK_FRONT, NECK_SIDE, NECK_BACK = 1.462, 1.560, 1.574
UPPER_ARM_END = 0.267   # furthest hidden upper-arm vertex along the arm from the shoulder joint (m)


def neckline(front=NECK_FRONT, side=NECK_SIDE, back=NECK_BACK):
    """Top height per torso column angle: `front` at the front, `back` at the nape, `side` at the sides."""
    exponent = np.log((side - front) / (back - front)) / np.log(0.5)

    def top(angle):
        t = (1 + cos(angle - pi)) / 2
        return front + (back - front) * t ** exponent
    return top


def flat(z):
    return lambda angle: z


def torso(m, body, part, bottom, top, ease, rows, cols, thickness, folds=None, legs=True, closing=None, hang=None):
    """A thick torso shell; `folds(grid)` may displace the grid before the shell is made; below `hang` the
    cloth falls straight from the hips (skirts, coats). Returns the grid."""
    grid = garments.torso(body, bottom, top, rows, cols, ease, closing=closing or (lambda z: 2), legs=legs, hang=hang)
    if folds:
        grid = folds(grid)
    shapes.tube(m, grid, part, thickness, us=garments.ring_us(grid), vs=garments.arc_vs(grid))
    return grid


def sleeve(m, body, side, part, start, end, ease, rows, cols, thickness, folds=None):
    """A thick sleeve from `start` metres before the shoulder joint to `end` metres past it along the arm."""
    points = path.sub(path.arm(body, side), start, end)
    stations = np.linspace(0.0, 1.0, rows)
    joints = (f"upperarm_{side}", f"forearm_{side}", f"clavicle_{side}", f"hand_{side}")
    grid = garments.limb(body, points, stations, cols, ease, joints, mirror=side == "r")
    if folds:
        grid = folds(grid)
    shapes.tube(m, grid, part, thickness, us=garments.ring_us(grid), vs=garments.arc_vs(grid))
    return grid


def pair(builder, *args, **kwargs):
    """Call a sided builder for the left and the right."""
    return [builder(*args[:2], side, *args[2:], **kwargs) for side in ("l", "r")]
