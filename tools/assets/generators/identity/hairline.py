"""The hairline every identity hair style grows from, and the scalp shadow under it (ART-016).

The survivor's short-crop edge (`survivor.hair.hairline`) stops on the occiput and clears a wide ear opening,
so identity hair read as a helmet: bare temples, no sideburns, a bald nape. This edge runs down the nape to the
neck crease, down in front of the ear as a sideburn and over the ear in a tight arc, measured on the canonical
head (reference heights; head angle 0 at the front, positive toward the body's left, ±pi at the back).
"""

import numpy as np

from . import mask as tint_mask

# (|head angle| in degrees, reference height) of the edge away from the ear: the forehead, curving up a little
# into the temple's recession instead of running level like a bowl cut, the sideburn in front of the ear, behind
# the ear, then down the nape to its centre.
KNOTS = ((0, 1.696), (14, 1.698), (26, 1.704), (35, 1.708), (42, 1.699), (48, 1.680), (53, 1.656), (58, 1.630),
         (63, 1.624), (100, 1.602), (125, 1.588), (150, 1.575), (180, 1.569))
# Over the ear the edge follows the tint mask's ear ellipse, grown by this factor, plus a clearance.
EAR_GROWTH = 1.15
EAR_CLEARANCE_M = 0.003
# The scalp shadow fades out below the edge over this height, so hair seems to grow out of the skin.
GROWTH_M = 0.009


def _degrees(theta):
    return np.degrees(np.abs((np.asarray(theta, dtype=float) + np.pi) % (2 * np.pi) - np.pi))


def edge(theta, clear_ears=True):
    """Reference height of the hairline at head angle `theta` (scalar or array)."""
    a = _degrees(theta)
    contour = np.interp(a, *zip(*KNOTS))
    if not clear_ears:
        return contour
    reach = (np.radians(a) - tint_mask.EAR_THETA) / (tint_mask.EAR_RADII[0] * EAR_GROWTH)
    arc = tint_mask.EAR_Z + tint_mask.EAR_RADII[1] * EAR_GROWTH * np.sqrt(np.clip(1 - reach * reach, 0, 1))
    return np.where(np.abs(reach) < 1, np.maximum(contour, arc + EAR_CLEARANCE_M), contour)


def weight(theta, z, softness):
    """Hair-bearing scalp at head angle `theta` and height `z`: full above the edge, fading below it over
    `GROWTH_M` plus `softness`, and never on the ear itself."""
    low = edge(theta) - GROWTH_M
    grown = np.clip((z - low) / (GROWTH_M + softness), 0, 1)
    reach = np.hypot((np.radians(_degrees(theta)) - tint_mask.EAR_THETA) / tint_mask.EAR_RADII[0],
                     (z - tint_mask.EAR_Z) / tint_mask.EAR_RADII[1])
    ear = 1 - np.clip((reach - 1.0) / 0.30, 0, 1)
    return grown * grown * (3 - 2 * grown) * (1 - ear * ear * (3 - 2 * ear))
