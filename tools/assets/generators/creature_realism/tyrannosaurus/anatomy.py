"""Adult tyrannosaur volumes and joint centers in metres, facing Blender -Y."""

from mathutils import Vector
from generators.sculpt.sdf import Prim


def cone(head, tail, ra, rb, bones, aspect=(1.0, 1.0), blend=0.10):
    return Prim("cone", head, tail, ra, rb, aspect, k=blend, bones=tuple(bones))


def mass(center, radii, bones, axis=(0, -1, 0), blend=0.12, carve=False):
    return Prim(
        "ellipsoid",
        center,
        radii=radii,
        axis=axis,
        k=blend,
        bones=tuple(bones),
        subtract=carve,
    )


def make():
    skull = (0, -3.52, 3.85)
    snout = (0, -4.99, 3.76)
    tail = [
        (0, 0.9, 3.28),
        (0, 1.90, 3.15),
        (0, 3.05, 2.95),
        (0, 4.36, 2.79),
        (0, 5.68, 2.83),
        (0, 6.92, 2.94),
        (0, 8.04, 3.01),
    ]
    spine = [(0, 0.68, 3.31), (0, -0.28, 3.39), (0, -1.35, 3.37), (0, -2.12, 3.39)]
    neck = [spine[-1], (0, -2.61, 3.53), (0, -3.05, 3.79), skull]
    bones = {
        "root": ((0, 0, 0), (0, -0.5, 0)),
        "pelvis": (spine[0], (0, 0.12, 3.36)),
        "head": (skull, snout),
        "jaw": ((0, -3.59, 3.56), (0, -4.94, 3.48)),
    }
    for prefix, points in (("spine", spine), ("neck", neck), ("tail", tail)):
        for i, (a, b) in enumerate(zip(points, points[1:]), 1):
            bones[f"{prefix}_{i:02}"] = (a, b)

    body = [
        mass(
            (0, -0.19, 3.24),
            (0.79, 1.68, 0.91),
            ("pelvis", "spine_01"),
            axis=(0, -1, 0.01),
            blend=0.29,
        ),
        mass(
            (0, -1.23, 3.25),
            (0.76, 1.15, 0.89),
            ("spine_02", "spine_03"),
            axis=(0, -1, 0.03),
            blend=0.25,
        ),
        mass(
            (0, -0.78, 2.93), (0.65, 1.17, 0.57), ("spine_01", "spine_02"), blend=0.25
        ),
        mass(
            (0, 0.65, 3.39),
            (0.70, 1.0, 0.74),
            ("pelvis", "tail_01"),
            axis=(0, -1, 0.11),
            blend=0.28,
        ),
    ]
    for i, (ra, rb) in enumerate(
        zip(
            (0.66, 0.50, 0.355, 0.24, 0.155, 0.084),
            (0.50, 0.355, 0.24, 0.155, 0.084, 0.018),
        )
    ):
        body.append(
            cone(
                tail[i],
                tail[i + 1],
                ra,
                rb,
                (f"tail_{i + 1:02}",),
                aspect=(1.12, 0.86),
                blend=0.08,
            )
        )
    for i, (ra, rb) in enumerate(((0.66, 0.54), (0.54, 0.48), (0.48, 0.40))):
        body.append(
            cone(
                neck[i],
                neck[i + 1],
                ra,
                rb,
                (f"neck_{i + 1:02}",),
                aspect=(1.06, 0.85),
                blend=0.16,
            )
        )
    # A broad, deep posterior skull narrows ahead of the binocular orbit. The long maxilla
    # and block-like nasal bridge contrast with the pinched antorbital fossa on each side.
    body.extend(
        [
            mass((0, -3.66, 3.87), (0.53, 0.55, 0.51), ("head",), blend=0.10),
            mass(
                (0, -4.13, 3.94),
                (0.389, 0.71, 0.305),
                ("head",),
                axis=(0, -1, -0.055),
                blend=0.115,
            ),
            mass(
                (0, -4.56, 3.83),
                (0.322, 0.54, 0.255),
                ("head",),
                axis=(0, -1, -0.07),
                blend=0.085,
            ),
            mass((0, -4.85, 3.785), (0.304, 0.24, 0.195), ("head",), blend=0.065),
            mass((0, -4.29, 3.67), (0.36, 0.65, 0.130), ("head",), blend=0.070),
        ]
    )
    jaw = [
        mass((0, -3.71, 3.50), (0.45, 0.49, 0.29), ("jaw",), blend=0.08),
        mass(
            (0, -4.25, 3.414),
            (0.311, 0.77, 0.150),
            ("jaw",),
            axis=(0, -1, 0.048),
            blend=0.10,
        ),
        mass((0, -4.81, 3.465), (0.270, 0.255, 0.111), ("jaw",), blend=0.06),
    ]
    for side, sg in (("l", 1), ("r", -1)):

        def pt(x, y, z):
            return (x * sg, y, z)

        eye = pt(0.437, -3.91, 4.02)
        bones[f"eye_{side}"] = (eye, pt(0.51, -4.04, 4.025))
        body.extend(
            [
                mass(
                    pt(0.385, -3.82, 4.12),
                    (0.122, 0.28, 0.140),
                    ("head",),
                    axis=(0, -1, -0.14),
                    blend=0.040,
                ),
                mass(
                    pt(0.414, -3.87, 4.119),
                    (0.086, 0.245, 0.073),
                    ("head",),
                    axis=(0, -1, -0.13),
                    blend=0.028,
                ),
                mass(
                    pt(0.291, -4.36, 4.000),
                    (0.084, 0.55, 0.103),
                    ("head",),
                    axis=(0, -1, -0.15),
                    blend=0.042,
                ),
                mass(
                    pt(0.303, -4.39, 3.607),
                    (0.075, 0.56, 0.115),
                    ("head",),
                    axis=(0, -1, 0.012),
                    blend=0.035,
                ),
                mass(
                    pt(0.252, -4.79, 3.620),
                    (0.064, 0.28, 0.111),
                    ("head",),
                    axis=(0, -1, 0.04),
                    blend=0.028,
                ),
                mass(
                    pt(0.312, -4.37, 3.650),
                    (0.080, 0.52, 0.099),
                    ("head",),
                    axis=(0, -1, 0.018),
                    blend=0.038,
                ),
                mass(
                    pt(0.375, -3.68, 3.70),
                    (0.136, 0.35, 0.248),
                    ("head",),
                    axis=(0, -0.7, 0.7),
                    blend=0.050,
                ),
                mass(
                    pt(0.434, -3.945, 4.015),
                    (0.081, 0.119, 0.070),
                    ("head",),
                    blend=0.022,
                    carve=True,
                ),
                mass(
                    pt(0.395, -4.34, 3.93),
                    (0.094, 0.249, 0.127),
                    ("head",),
                    axis=(0, -1, -0.13),
                    blend=0.045,
                    carve=True,
                ),
                mass(
                    pt(0.283, -4.79, 3.875),
                    (0.068, 0.100, 0.047),
                    ("head",),
                    axis=(0, -1, -0.12),
                    blend=0.015,
                    carve=True,
                ),
            ]
        )
        shoulder, elbow, wrist, hand = (
            pt(0.58, -1.74, 3.05),
            pt(0.66, -1.53, 2.63),
            pt(0.64, -1.92, 2.60),
            pt(0.67, -2.10, 2.53),
        )
        hip, knee, ankle, foot = (
            pt(0.59, 0.57, 3.29),
            pt(0.68, -0.21, 2.11),
            pt(0.71, 0.59, 0.99),
            pt(0.71, 0.32, 0.20),
        )
        finger, toe = pt(0.72, -2.17, 2.44), pt(0.71, -0.41, 0.118)
        for chain, points in (
            (
                ("arm", "forearm", "hand", "finger"),
                (shoulder, elbow, wrist, hand, finger),
            ),
            (("thigh", "shin", "foot", "toe"), (hip, knee, ankle, foot, toe)),
        ):
            for joint, a, b in zip(chain, points, points[1:]):
                bones[f"{joint}_{side}"] = (a, b)

        def limb(b, a, t, ra, rb, asp=(1.0, 1.0), blend=0.055):
            body.append(cone(a, t, ra, rb, (f"{b}_{side}",), asp, blend))

        body += [
            mass(
                pt(0.55, 0.53, 3.18),
                (0.51, 0.77, 0.80),
                (f"thigh_{side}", "pelvis"),
                axis=(0, -0.58, -0.82),
                blend=0.21,
            ),
            mass(
                pt(0.56, -1.54, 3.29),
                (0.27, 0.59, 0.35),
                ("spine_03", f"arm_{side}"),
                axis=(0, -0.8, -0.55),
                blend=0.15,
            ),
            mass(
                pt(0.66, 0.23, 2.66),
                (0.344, 0.59, 0.38),
                (f"thigh_{side}",),
                axis=(0, -0.52, -0.85),
                blend=0.15,
            ),
            mass(
                pt(0.72, 0.22, 1.64),
                (0.213, 0.45, 0.239),
                (f"shin_{side}",),
                axis=(0, 0.59, -0.81),
                blend=0.12,
            ),
        ]
        limb("thigh", hip, knee, 0.39, 0.255, (1.0, 0.88), 0.135)
        limb("shin", knee, ankle, 0.245, 0.130, (1.0, 0.84), 0.095)
        limb("foot", ankle, foot, 0.130, 0.147, (1.0, 0.85), 0.067)
        limb("arm", shoulder, elbow, 0.139, 0.09, (1.0, 0.87), 0.078)
        limb("forearm", elbow, wrist, 0.095, 0.062, (1.0, 0.87), 0.045)
        limb("hand", wrist, hand, 0.075, 0.052, blend=0.040)
        for digit in (-1, 1):
            base = pt(0.67 + digit * 0.042, -2.04, 2.55)
            tip = pt(0.67 + digit * 0.105, -2.18 + (digit + 1) * 0.022, 2.43)
            limb("finger", base, tip, 0.043, 0.026, blend=0.020)
        for digit in (-1, 0, 1):
            base = pt(0.71 + digit * 0.06, 0.31, 0.155)
            mid = pt(0.71 + digit * 0.19, -0.09 + abs(digit) * 0.09, 0.11)
            tip = pt(0.71 + digit * 0.34, -0.52 + abs(digit) * 0.20, 0.09)
            limb("toe", base, mid, 0.117, 0.096, (0.81, 1.0), 0.045)
            limb("toe", mid, tip, 0.095, 0.055, (0.85, 1.0), 0.035)
        jaw.append(
            mass(
                pt(0.29, -3.84, 3.48),
                (0.127, 0.37, 0.18),
                ("jaw",),
                axis=(0, -1, -0.08),
                blend=0.08,
            )
        )
    return {k: (Vector(a), Vector(b)) for k, (a, b) in bones.items()}, body, jaw
