"""Physical textile edges, belt, split riding tunic, wrist guards, pouch and shell clasp."""

from math import cos, sin, tau, pi
from mathutils import Vector
from ..skeleton import ARM


def build(p, style):
    def waist(rings, tex, n=14):
        sections = []
        for z, x, y, cy, bone in rings:
            sections.append(
                [p.point((x * sin(tau * i / n), cy - y * cos(tau * i / n), z), bone) for i in range(n)]
            )
        p.grid(sections, tex)
        p.cap(sections[0], tex, True)
        p.cap(sections[-1], tex, False)

    waist(
        [
            (1.006, 0.149, 0.111, 0.008, "pelvis"),
            (1.014, 0.150, 0.114, 0.008, "pelvis"),
            (1.042, 0.147, 0.108, 0.009, "pelvis"),
            (1.051, 0.143, 0.107, 0.009, "pelvis"),
        ],
        "leather",
    )
    # A lapped textile hem leaves the inner thigh and saddle-contact line clear.
    for side in (-1, 1):
        rows = []
        for z, rx, ry in (
            (0.861, 0.181, 0.141),
            (0.879, 0.179, 0.142),
            (0.973, 0.166, 0.125),
            (1.019, 0.148, 0.110),
        ):
            rows.append(
                [
                    p.point((rx * sin(a), 0.010 - ry * cos(a), z + 0.017 * abs(cos(a)) ** 2), "pelvis")
                    for a in [side * (0.12 + i * (pi - 0.24) / 8) for i in range(9)]
                ]
            )
        p.grid(rows, "cloth", reverse=side < 0, wrap=False)
    front = [
        (-0.116, -0.083, 1.001),
        (-0.086, -0.111, 1.103),
        (-0.036, -0.113, 1.208),
        (0.032, -0.120, 1.319),
        (0.112, -0.086, 1.405),
        (0.134, -0.046, 1.435),
    ]
    rows = []
    for (x, y, z), bone in zip(
        front, ("pelvis", "spine_01", "spine_02", "spine_03", "spine_03", "spine_03")
    ):
        rows.append(
            [p.point((-x - d * 0.017, y - 0.004 * (1 - abs(d)), z - d * 0.012), bone) for d in (-1, 0, 1)]
        )
    p.grid(rows, "leather", wrap=False, reverse=True)
    # Clasp and keeper sit on the outside of the strap.
    p.tube(
        [
            ((-0.048, -0.118, 1.330), 0.014, 0.004, "spine_03"),
            ((-0.054, -0.116, 1.340), 0.015, 0.004, "spine_03"),
            ((-0.059, -0.114, 1.347), 0.011, 0.003, "spine_03"),
        ],
        "metal",
        6,
        axis=(1, 0, 0),
    )
    s = -1 if style != 2 else 1
    p.tube(
        [
            ((s * 0.134, -0.038, 0.930), 0.027, 0.020, "pelvis"),
            ((s * 0.144, -0.043, 0.947), 0.040, 0.034, "pelvis"),
            ((s * 0.139, -0.042, 0.995), 0.045, 0.034, "pelvis"),
            ((s * 0.137, -0.043, 1.008), 0.039, 0.029, "pelvis"),
        ],
        "leather",
        8,
    )
    p.tube(
        [
            ((s * 0.144, -0.060, 0.979), 0.030, 0.019, "pelvis"),
            ((s * 0.141, -0.058, 1.000), 0.041, 0.023, "pelvis"),
            ((s * 0.139, -0.050, 1.009), 0.037, 0.020, "pelvis"),
        ],
        "trim",
        8,
    )
    for side, s in (("l", 1), ("r", -1)):
        wrist = Vector(ARM["wrist"])
        wrist.x *= s
        d = Vector((-s * 0.707, 0, 0.707))
        b = "forearm_" + side
        p.tube(
            [
                (wrist + d * 0.018, 0.029, 0.026, b),
                (wrist + d * 0.026, 0.031, 0.028, b),
                (wrist + d * 0.099, 0.042, 0.035, b),
                (wrist + d * 0.107, 0.042, 0.034, b),
            ],
            "leather",
            8,
        )
        p.tube([(wrist + d * 0.028, 0.032, 0.029, b), (wrist + d * 0.034, 0.034, 0.030, b)], "trim", 8)
