"""Carnotaurus skin weights: anatomical ownership plus crisp lip split."""

import numpy as np

from generators.sculpt import skinning

from .flesh import MOUTH

LIP = 0.0045
CHEEK = 0.08


def skin(points, prims, bones, warp):
    corner, tip = (np.asarray(warp.point(point, "head")) for point in MOUTH)

    def split(pts, totals):
        skinning.mouth_split(pts, totals, corner, tip, LIP, CHEEK * warp.head)

    return skinning.skin(points, prims, bones, split)
