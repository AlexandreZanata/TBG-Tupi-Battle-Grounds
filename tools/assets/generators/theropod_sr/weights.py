"""Theropod skin weights: shared anatomical ownership plus the lip split (ART-004/005).

The ownership rules live in `generators.sculpt.skinning`. The mouth is split
exactly at the lip cut so the jaw opens cleanly.
"""

import numpy as np

from generators.sculpt import skinning
from .flesh import MOUTH

LIP = 0.0045  # half-width of the head/jaw transition across the mouth line
CHEEK = 0.07  # the transition fades over this distance behind the mouth corner


def skin(points, prims, bones, warp):
    """Return per-vertex lists of (joint, weight), at most four, summing to one."""
    corner, tip = (np.asarray(warp.point(point, "head")) for point in MOUTH)

    def split(points, totals):
        skinning.mouth_split(points, totals, corner, tip, LIP, CHEEK * warp.head)

    return skinning.skin(points, prims, bones, split)
