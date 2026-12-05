"""The head patch's hidden skirt follows the neck under every body target (ART-016).

The head patch tucks into the neck: below the visible seam its skirt runs on hidden inside the body's
neck, down to 1.51 m. Body targets move the neck through MakeHuman's body targets and the head through
the head model, and the two disagree there: at full `neck+` the skirt came 14 mm out through the neck
(10 mm under the feminine frame), showing its jagged edge under the jaw and at the nape.

Every head vertex below the seam takes the neck's own motion, blending back to the head's over a short
band above it, so the skirt stays inside the neck at every weight and what shows moves as its own target
says.
"""

import numpy as np

# Head vertices above this reference height never reach the neck.
TOP_M = 1.66
# Body vertices that can carry the neck's motion (reference heights).
NECK_M = (1.40, 1.72)
# A head vertex this far inside the body's neck is hidden.
HIDDEN_M = 0.0005
# Above the seam the head's own motion returns over this height.
BLEND_M = 0.015
ANGLE_BINS = 36
NEAREST = 6


def _nearest(points, sources):
    """Each point's NEAREST rows of `sources` and their distances (the neck holds a few hundred)."""
    distance = np.linalg.norm(points[:, None, :] - sources[None, :, :], axis=2)
    order = np.argsort(distance, axis=1)[:, :NEAREST]
    return order, np.take_along_axis(distance, order, axis=1)


def _seam_by_angle(heights, bins, hidden):
    """Highest hidden head vertex per angle bin round the neck; empty bins take their neighbours'."""
    seam = np.full(ANGLE_BINS, np.nan)
    for index in range(ANGLE_BINS):
        chosen = hidden & (bins == index)
        if chosen.any():
            seam[index] = heights[chosen].max()
    known = np.nonzero(~np.isnan(seam))[0]
    if len(known) == 0:
        return seam
    # Interpolate round the circle: repeat the known bins one turn either side.
    wrapped = np.concatenate((known - ANGLE_BINS, known, known + ANGLE_BINS))
    return np.interp(np.arange(ANGLE_BINS), wrapped, np.tile(seam[known], 3))


class Skirt:
    """Where the head meets the neck on the canonical LOD 0 (reference space), found once."""

    def __init__(self, points, normals, head, body):
        low = head[points[head, 2] < TOP_M]
        neck = body[(points[body, 2] > NECK_M[0]) & (points[body, 2] < NECK_M[1])]
        order, distance = _nearest(points[low], points[neck])
        closest = neck[order[:, 0]]
        depth = ((points[low] - points[closest]) * normals[closest]).sum(axis=1)
        centre = points[low].mean(axis=0)
        angle = np.arctan2(points[low, 0] - centre[0], points[low, 1] - centre[1])
        bins = np.floor((angle + np.pi) / (2 * np.pi) * ANGLE_BINS).astype(int) % ANGLE_BINS
        seam = _seam_by_angle(points[low, 2], bins, depth < -HIDDEN_M)
        above = np.nan_to_num(points[low, 2] - seam[bins], nan=np.inf)
        t = np.clip(above / BLEND_M, 0, 1)
        weight = 1 - t * t * (3 - 2 * t)
        moved = weight > 0
        self.vertices = low[moved]
        self.weight = weight[moved][:, None]
        self.sources = neck[order[moved]]
        self.inverse = 1 / np.maximum(distance[moved], 1e-4)

    def follow(self, delta):
        """`delta` with the skirt moving like the neck around it."""
        neck = (self.inverse[..., None] * delta[self.sources]).sum(axis=1) / self.inverse.sum(axis=1)[:, None]
        out = delta.copy()
        out[self.vertices] = self.weight * neck + (1 - self.weight) * delta[self.vertices]
        return out
