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
        _blob((0, 0.012, 0.978), (0.150, 0.104, 0.112), ("pelvis",), k=0.05),
        _blob((0, 0.002, 1.118), (0.126, 0.094, 0.110), ("spine_01",), k=0.06),
        _blob((0, 0.006, 1.222), (0.137, 0.097, 0.100), ("spine_02",), k=0.06),
        _blob((0, 0.012, 1.330), (0.158, 0.106, 0.124), ("spine_02", "spine_03"), k=0.06),
        _blob((0, 0.020, 1.402), (0.165, 0.086, 0.066), ("spine_03",), k=0.05),
        _cone((0, 0.016, 1.430), (0, 0.004, 1.600), 0.058, 0.049, ("neck",), aspect=(1.0, 1.05), k=0.035),
    ]
    for sign in (1, -1):
        prims += [
            _blob((sign * 0.060, 0.072, 0.918), (0.072, 0.068, 0.088), ("pelvis",), k=0.04),
            _blob((sign * 0.068, -0.064, 1.338), (0.070, 0.040, 0.054), ("spine_03",), k=0.035),
            _blob((sign * 0.090, 0.032, 1.440), (0.072, 0.048, 0.034), ("spine_03",), k=0.035),
        ]
    return prims


def _head():
    prims = [
        _blob((0, 0.004, 1.655), (0.078, 0.098, 0.098), ("head",), k=0.03),
        # Hair: a thin cap the paint trims to a bowl-cut hairline.
        _blob((0, 0.012, 1.684), (0.083, 0.103, 0.088), ("head",), k=0.012, tags={"hair": True}),
        _cone((0, -0.040, 1.624), (0, -0.066, 1.556), 0.060, 0.034, ("head",), aspect=(1.0, 1.32), k=0.03),
        _blob((0, -0.072, 1.548), (0.030, 0.020, 0.019), ("head",), k=0.02),
        _blob((0, -0.086, 1.688), (0.056, 0.014, 0.012), ("head",), k=0.016),
        _cone((0, -0.093, 1.676), (0, -0.108, 1.640), 0.008, 0.012, ("head",), k=0.010),
        _blob((0, -0.100, 1.636), (0.017, 0.010, 0.009), ("head",), k=0.008),
        _blob((0, -0.087, 1.600), (0.026, 0.011, 0.010), ("head",), k=0.010),
        # A fringe and side locks give the bowl cut an edge instead of a cap.
        _blob((0, -0.074, 1.708), (0.072, 0.020, 0.013), ("head",), k=0.010, tags={"hair": True}),
    ]
    for sign in (1, -1):
        prims += [
            _blob((sign * 0.046, -0.066, 1.641), (0.026, 0.022, 0.018), ("head",), k=0.020),
            # Square the jaw below the ears.
            _blob((sign * 0.050, -0.028, 1.580), (0.022, 0.032, 0.024), ("head",), k=0.022),
            _blob((sign * 0.076, -0.012, 1.672), (0.012, 0.036, 0.030), ("head",), k=0.008, tags={"hair": True}),
            _blob((sign * 0.079, 0.006, 1.645), (0.012, 0.026, 0.032), ("head",), k=0.010, tags={"ear": sign}),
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
    clavicle, upper, fore, hand, thumb, fingers = (f"{name}_{side}" for name in
                                                   ("clavicle", "upperarm", "forearm", "hand", "thumb", "fingers"))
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
