"""An opt-in human_base pilot: joint-owned volumes, anatomically placed rings, and one baked draw primitive."""

from mathutils import Vector
from . import face, field_hat, garments, hair, hands
from .patches import Patches
from .. import flesh, wardrobe
from ..skeleton import landmarks


def geometry(anatomy, detail=1, outfit=0):
    style = int(anatomy["survivor"]) - 1
    patch = Patches(detail)
    face.details(patch, anatomy)
    hair.build(patch, anatomy, style, outfit)
    for side, s in (("l", 1), ("r", -1)):
        hands.build(patch, side, s)
    garments.build(patch, style, outfit)
    if outfit == 3:
        field_hat.build(patch)
    elif outfit == 5:
        field_hat.driver_cap(patch)
    patch.close_boundaries()
    return patch


def masses(appearance, anatomy):
    body = flesh._torso()
    m = anatomy["muscularity"]
    for side, s in (("l", 1), ("r", -1)):
        group = "arm_" + side
        upper = "upperarm_" + side
        fore = "forearm_" + side
        thigh = "thigh_" + side
        shin = "shin_" + side
        leg = "leg_" + side
        joins = landmarks()
        sh, el, wr = (joins[key + "_" + side] for key in ("shoulder", "elbow", "wrist"))
        hip, knee, ankle = (joins[key + "_" + side] for key in ("hip", "knee", "ankle"))
        body.extend(flesh._arm(s, side)[:5])
        body.extend(flesh._leg(s, side))

        def muscle(a, b, t0, t1, offset, rad, bone, group, k):
            body.append(
                flesh._cone(
                    a.lerp(b, t0) + Vector(offset),
                    a.lerp(b, t1) + Vector(offset),
                    rad * (0.80 + 0.24 * m),
                    rad * 0.58,
                    (bone,),
                    k=k,
                    group=group,
                )
            )

        muscle(sh, el, 0.20, 0.83, (0, -0.022, 0.007), 0.036, upper, group, 0.025)
        muscle(sh, el, 0.24, 0.85, (0, 0.022, -0.003), 0.035, upper, group, 0.020)
        muscle(el, wr, 0.12, 0.88, (0.009 * s, -0.012, 0.010), 0.029, fore, group, 0.018)
        muscle(hip, knee, 0.12, 0.81, (0.013 * s, -0.028, 0.003), 0.057, thigh, leg, 0.027)
        muscle(hip, knee, 0.24, 0.84, (-0.011 * s, 0.031, 0), 0.051, thigh, leg, 0.023)
        muscle(knee, ankle, 0.15, 0.65, (0.011 * s, 0.035, 0), 0.035, shin, leg, 0.020)
        body.extend(
            [
                flesh._blob(
                    (0.054 * s, 0.065, 1.321), (0.065, 0.054, 0.097), ("spine_02", "spine_03"), k=0.040
                ),
                flesh._cone(
                    (0.037 * s, -0.061, 1.433),
                    (0.144 * s, -0.030, 1.424),
                    0.016,
                    0.018,
                    ("spine_03", "clavicle_" + side),
                    k=0.019,
                ),
                flesh._cone(
                    (0.106 * s, 0.003, 1.172),
                    (0.083 * s, -0.052, 1.070),
                    0.034,
                    0.022,
                    ("spine_01",),
                    k=0.030,
                ),
            ]
        )
    return body + wardrobe.masses(int(appearance["outfit"]), tailored=True)
