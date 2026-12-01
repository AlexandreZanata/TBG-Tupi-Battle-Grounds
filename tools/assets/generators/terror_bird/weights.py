"""Terror Bird skin weights: anatomical ownership plus clean beak gape split."""

import numpy as np

from generators.sculpt import skinning

from .flesh import HOOK_SPLIT_Y, MOUTH

LIP = 0.004
CHEEK = 0.06
HOOK_BLEND = 0.008


def skin(points, prims, bones, warp):
    corner, tip = (np.asarray(warp.point(point, "head")) for point in MOUTH)
    hook_y = float(warp.point((0.0, HOOK_SPLIT_Y, MOUTH[1][2]), "head")[1])

    def split(pts, totals):
        skinning.mouth_split(pts, totals, corner, tip, LIP, CHEEK * warp.head)
        # Keep the overhanging upper-beak raptorial hook 100% on `head`, never dragged by `jaw`.
        head, jaw = totals.get("head"), totals.get("jaw")
        if head is None or jaw is None:
            return
        keep_head = np.clip((hook_y - pts[:, 1]) / HOOK_BLEND, 0.0, 1.0)
        keep_head = keep_head * keep_head * (3.0 - 2.0 * keep_head)
        shifted = jaw * keep_head
        totals["jaw"] = jaw - shifted
        totals["head"] = head + shifted

    return skinning.skin(points, prims, bones, split)
