"""Base human masses as signed-distance primitives (AF06, ART-002).

Each mass names the joints that move it and a group, so limb skin never
takes chest weights except through the limb's root mass (the deltoid, the
upper thigh). The face is built from small masses: brow, cheekbones, nose,
lips, chin, eye sockets with eyeballs and ears; the short bowl-cut hair is a
thin cap over the cranium that the paint trims to its hairline. Clothing is
painted and given relief in the bake, so legs and arms stay free to bend.
"""

from mathutils import Vector

from generators.sculpt.sdf import Prim

from .skeleton import ARM, LEG

# Eyeballs and their sockets, left side (the right mirrors X).
EYE = (0.033, -0.083, 1.660)
EYE_RADIUS = 0.0115
HAIRLINE = {"front_z": 1.692, "back_z": 1.600, "temple_z": 1.655}


def _cone(a, b, r1, r2, bones, **options):
    return Prim("cone", tuple(a), tuple(b), r1, r2, bones=bones, **options)


def _blob(center, radii, bones, **options):
    return Prim("ellipsoid", tuple(center), radii=tuple(radii), bones=bones, **options)


def _torso():
    prims = [
        _blob((0, 0.012, 0.978), (0.146, 0.102, 0.112), ("pelvis",), k=0.05),
        _blob((0, 0.002, 1.118), (0.122, 0.092, 0.110), ("spine_01",), k=0.06),
        _blob((0, 0.006, 1.222), (0.136, 0.096, 0.102), ("spine_02",), k=0.06),
        _blob((0, 0.010, 1.326), (0.156, 0.106, 0.122), ("spine_02", "spine_03"), k=0.06),
        _blob((0, 0.018, 1.392), (0.148, 0.084, 0.062), ("spine_03",), k=0.055),
        _cone((0, 0.016, 1.430), (0, 0.004, 1.600), 0.056, 0.048, ("neck",), aspect=(1.0, 1.05), k=0.038),
    ]
    for sign in (1, -1):
        prims += [
            _blob((sign * 0.058, 0.070, 0.918), (0.070, 0.066, 0.086), ("pelvis",), k=0.04),
            _blob((sign * 0.066, -0.062, 1.334), (0.070, 0.040, 0.052), ("spine_03",), k=0.035),
            # Sloped anatomical trapezius connecting neck smoothly into shoulders.
            _cone((sign * 0.038, 0.018, 1.465), (sign * 0.155, 0.016, 1.410), 0.048, 0.042,
                  ("spine_03", f"clavicle_{'l' if sign > 0 else 'r'}"), k=0.042),
        ]
    return prims


def _head():
    prims = [
        _blob((0, 0.004, 1.656), (0.076, 0.096, 0.096), ("head",), k=0.03),
        # Swept-back warrior hair cap hugging the cranium + low tied back knot (no visor ledge).
        _blob((0, 0.014, 1.682), (0.080, 0.100, 0.084), ("head",), k=0.016, tags={"hair": True}),
        _blob((0, 0.104, 1.638), (0.034, 0.042, 0.040), ("head",), k=0.020, tags={"hair": True}),
        _cone((0, -0.038, 1.628), (0, -0.062, 1.564), 0.058, 0.032, ("head",), aspect=(1.0, 1.26), k=0.032),
        _blob((0, -0.069, 1.556), (0.028, 0.019, 0.018), ("head",), k=0.022),
        _blob((0, -0.085, 1.686), (0.054, 0.013, 0.011), ("head",), k=0.018),
        _cone((0, -0.092, 1.674), (0, -0.106, 1.640), 0.0075, 0.0115, ("head",), k=0.010),
        _blob((0, -0.098, 1.636), (0.016, 0.0095, 0.0085), ("head",), k=0.008),
        _blob((0, -0.086, 1.602), (0.024, 0.010, 0.0095), ("head",), k=0.010),
    ]
    for sign in (1, -1):
        prims += [
            _blob((sign * 0.045, -0.064, 1.642), (0.025, 0.022, 0.017), ("head",), k=0.022),
            # Balanced anatomical jaw below the ears.
            _blob((sign * 0.046, -0.028, 1.586), (0.020, 0.030, 0.022), ("head",), k=0.024),
            _blob((sign * 0.072, -0.004, 1.670), (0.011, 0.034, 0.026), ("head",), k=0.012, tags={"hair": True}),
            _blob((sign * 0.077, 0.006, 1.645), (0.011, 0.025, 0.030), ("head",), k=0.010, tags={"ear": sign}),
        ]
    return prims


def eyes():
    """Eyeballs, unioned after the sockets are carved so the cut leaves them whole, and the
    upper lids that half-cover them."""
    prims = []
    for sign in (1, -1):
        prims += [
            _blob((sign * EYE[0], EYE[1], EYE[2]), (EYE_RADIUS,) * 3, ("head",), k=0.003, tags={"eye": sign}),
            _blob((sign * EYE[0], EYE[1] - 0.004, EYE[2] + 0.0075), (0.0155, 0.0105, 0.0055), ("head",), k=0.003),
        ]
    return prims


def _cuts():
    cuts = []
    for sign in (1, -1):
        cuts.append(_blob((sign * EYE[0], EYE[1] - 0.010, EYE[2] + 0.001), (0.019, 0.012, 0.012), (),
                          k=0.008, subtract=True))
    return cuts


def _arm(sign, side):
    joints = {name: Vector((sign * x, y, z)) for name, (x, y, z) in ARM.items()}
    group = f"arm_{side}"
    # The coarse sculpt has one finger mass and one thumb mass; they ride the first joint of a digit.
    clavicle, upper, fore, hand, thumb, fingers = (f"{name}_{side}" for name in
                                                   ("clavicle", "upperarm", "forearm", "hand", "thumb_01",
                                                    "middle_01"))
    along = (joints["wrist"] - joints["elbow"]).normalized()
    back = Vector((sign * 0.707, 0.0, 0.707))
    palm = joints["wrist"] + along * 0.046
    return [
        _blob(joints["shoulder"] + Vector((sign * 0.010, 0.004, 0.004)), (0.058, 0.058, 0.062), (upper, clavicle),
              k=0.045, group=group, root=True),
        _cone(joints["shoulder"], joints["elbow"], 0.050, 0.038, (upper,), k=0.03, group=group),
        _blob(joints["elbow"], (0.036, 0.036, 0.036), (upper, fore), k=0.025, group=group),
        _cone(joints["elbow"], joints["wrist"], 0.042, 0.028, (fore,), aspect=(0.85, 1.1), up=tuple(back),
              k=0.03, group=group),
        _blob(joints["wrist"], (0.027, 0.027, 0.027), (fore, hand), k=0.02, group=group),
        _blob(palm, (0.041, 0.048, 0.017), (hand,), axis=tuple(along), up=tuple(back), k=0.015, group=group),
        _cone(joints["knuckle"] - along * 0.006, joints["finger_tip"], 0.019, 0.012, (fingers,), aspect=(0.9, 2.1),
              up=tuple(back), k=0.010, group=group),
        _cone(joints["thumb_base"], joints["thumb_tip"], 0.014, 0.010, (thumb,), k=0.010, group=group),
    ]


def _leg(sign, side):
    joints = {name: Vector((sign * x, y, z)) for name, (x, y, z) in LEG.items()}
    group = f"leg_{side}"
    thigh, shin, foot, toe = (f"{name}_{side}" for name in ("thigh", "shin", "foot", "toe"))
    return [
        _blob(joints["hip"] + Vector((sign * 0.014, 0.0, -0.06)), (0.084, 0.085, 0.110), (thigh, "pelvis"),
              k=0.04, group=group, root=True),
        _cone(joints["hip"], joints["knee"], 0.078, 0.052, (thigh,), aspect=(1.0, 0.95), k=0.04, group=group),
        _blob(joints["knee"], (0.050, 0.050, 0.050), (thigh, shin), k=0.03, group=group),
        _blob(joints["knee"] + Vector((0.0, 0.036, -0.120)), (0.048, 0.050, 0.095), (shin,), k=0.03, group=group),
        _cone(joints["knee"], joints["ankle"], 0.050, 0.032, (shin,), k=0.03, group=group),
        _blob(joints["ankle"], (0.033, 0.033, 0.033), (shin, foot), k=0.02, group=group),
        _blob(joints["ankle"] + Vector((0.0, 0.026, -0.045)), (0.032, 0.040, 0.036), (foot,), k=0.02, group=group),
        _cone(joints["ankle"] + Vector((0.0, 0.0, -0.030)), joints["ball"], 0.036, 0.038, (foot,),
              aspect=(0.62, 1.25), k=0.02, group=group),
        _cone(joints["ball"], joints["toe_tip"], 0.035, 0.024, (toe,), aspect=(0.55, 1.3), k=0.012, group=group),
    ]


def primitives():
    """Masses are merged in order: body and face, the eye sockets, the eyeballs, then the limbs."""
    prims = _torso() + _head() + _cuts() + eyes()
    for sign, side in ((1, "l"), (-1, "r")):
        prims += _arm(sign, side) + _leg(sign, side)
    return prims
