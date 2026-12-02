"""Physical textile edges, belt, split riding tunic, wrist guards, pouch and shell clasp."""

from math import cos, sin, tau, pi
from mathutils import Vector
from ..skeleton import ARM


def explorer_layers(p, style):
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


def field_vest(p):
    """Cut and sew the scout-webbing silhouette over the uniform, with three shallow gusseted pockets."""
    rows = []
    for z, w, depth, neck, bone in [
        (1.138, 0.126, 0.104, 0, "spine_01"),
        (1.157, 0.135, 0.114, 0, "spine_02"),
        (1.24, 0.146, 0.124, 0, "spine_02"),
        (1.324, 0.157, 0.125, 0, "spine_03"),
        (1.405, 0.130, 0.100, 0.058, "spine_03"),
    ]:
        profile = []
        for q in (-1, -0.76, -0.43, 0, 0.43, 0.76, 1):
            profile.append(p.point((w * q, -depth + 0.049 * q * q, z - neck * (1 - q * q)), bone))
        rows.append(profile)
    p.grid(rows, "field_canvas", wrap=False)
    corners = (
        (-1, -0.62),
        (-0.78, -1),
        (0.78, -1),
        (1, -0.62),
        (1, 0.65),
        (0.76, 1),
        (-0.76, 1),
        (-1, 0.65),
    )
    for q in (-1, 0, 1):
        x = 0.073 * q
        y = -0.132 + 0.014 * abs(q)
        for layers, tex in (
            (
                [(1.15, 0.030, 0.009), (1.156, 0.034, 0.016), (1.219, 0.034, 0.018), (1.226, 0.031, 0.015)],
                "field_canvas",
            ),
            ([(1.198, 0.030, 0.016), (1.208, 0.036, 0.020), (1.232, 0.034, 0.018)], "trim"),
        ):
            rings = [
                [p.point((x + cx * w, y + cy * d, z), "spine_02") for cx, cy in corners]
                for z, w, d in layers
            ]
            p.grid(rings, tex)
            p.cap(rings[0], tex, True)
            p.cap(rings[-1], tex, False)


def build(p, style, outfit):
    if outfit == 0:
        explorer_layers(p, style)
    if outfit == 1:
        field_vest(p)
    if outfit not in (0, 1, 2, 5):
        return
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
