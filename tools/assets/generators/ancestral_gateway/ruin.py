"""Fragmented lithic transit instruments flanking an open ancient road."""

import math

SOCKETS = {
    "socket_energy": (0, 0, 0.10),
    "socket_core_l": (-5.35, -0.92, 3.24),
    "socket_core_r": (5.50, -0.92, 2.78),
    "socket_destination": (5.66, -1.30, 1.39),
}


def shard(m, name, x, y, width, depth, levels, surface):
    """Separate fracture planes leave daylight through the crowns even from above."""
    footprint = [
        (-0.46, -0.42),
        (-0.19, -0.55),
        (0.40, -0.46),
        (0.54, -0.15),
        (0.45, 0.37),
        (0.06, 0.53),
        (-0.48, 0.31),
    ]
    rings = []
    for dx, dy, z, scale, rake in levels:
        rings.append(
            [
                (
                    x + dx + ux * width * scale,
                    y + dy + uy * depth * scale,
                    z + rake * (ux + 0.4 * uy),
                )
                for ux, uy in footprint
            ]
        )
    m.rings(name, rings, surface)


def arc(m, name, core, side, radius, width, start, end, surface, lift=0.0, yaw=0.0):
    """An individually suspended sector, with chamfered lip and exposed cut faces."""
    n = max(3, round((end - start) / (17 if m.distant else 10)))
    verts, faces = [], []
    for k in range(n + 1):
        t = math.radians(start + (end - start) * k / n)
        for r, dd in (
            (radius - width * 0.45, -0.063),
            (radius - width * 0.50, 0.073),
            (radius + width * 0.29, 0.106),
            (radius + width * 0.5, 0.067),
            (radius + width * 0.5, -0.061),
            (radius + width * 0.31, -0.09),
        ):
            u = r * math.cos(t)
            verts.append(
                (
                    core[0] + side * u * 0.82,
                    core[1] + dd + u * yaw + lift * math.sin(t),
                    core[2] + r * math.sin(t),
                )
            )
    q = 6
    for k in range(n):
        for i in range(q):
            a, b = k * q + i, k * q + (i + 1) % q
            faces.append((a, b, b + q, a + q))
    faces.extend((tuple(reversed(range(q))), tuple(range(n * q, (n + 1) * q))))
    if side > 0:
        faces = [tuple(reversed(f)) for f in faces]
    m.mesh(name, verts, faces, surface)


def base(m, x, sign):
    for i, (z, w, d, h, mat) in enumerate(
        (
            (0, 2.35, 2.43, 0.27, "basalt"),
            (0.23, 1.92, 1.88, 0.31, "sandstone"),
            (0.44, 1.63, 1.51, 0.19, "shadow"),
        )
    ):
        m.block(
            "Foundation socket " + str(i),
            (x, 0, z),
            (w, d, h),
            mat,
            0.18,
            sign * i * 0.022,
        )
    for k in range(6 if not m.distant else 4):
        px = x + sign * (0.5 + 0.23 * k)
        py = (-1 if k % 2 else 1) * (0.7 + 0.13 * k)
        m.block(
            "Tumbled foundation voussoir",
            (px, py, 0.08 + 0.19 * (k % 2)),
            (0.68 + 0.14 * (k % 3), 0.57, 0.34 + 0.10 * (k % 2)),
            "sandstone" if k % 3 == 1 else "basalt",
            0.24,
            sign * (0.21 * k + 0.17),
        )
    # Fragments of an old radial roadway sink into the road at centre. No raised obstacle there.
    for k in range(6 if not m.distant else 4):
        a = math.radians(116 + 27 * k)
        if sign < 0:
            a = math.pi - a
        px = x + 1.12 * math.cos(a)
        py = 1.43 * math.sin(a)
        m.block(
            "Buried calibration sett",
            (px, py, -0.035),
            (0.56, 0.58, 0.14),
            "basalt",
            0.16,
            a,
        )
    for k in range(4):
        px = sign * (1.0 + k * 0.77)
        m.block(
            "Half buried route tessera",
            (px, 0.16 * math.cos(k * 1.4), -0.066),
            (0.73, 0.75, 0.13),
            "sandstone" if k % 2 else "shadow",
            0.17,
            sign * (0.08 * k - 0.11),
        )


def crystal(m, x, z):
    m.beam(
        "Spindle and bearings", (x, -0.28, z), (x, -0.80, z), 0.34, "shadow", 9, 0.32
    )
    m.band("Patinated gyroscope hub", (x, -0.77, z), 0.42, 0.135, 0.13, "verdigris", 16)
    m.band("Chased bronze bearing", (x, -0.836, z), 0.31, 0.052, 0.09, "bronze", 16)
    axis = [
        (
            x + 0.277 * math.cos(i * math.tau / 7),
            -0.84,
            z + 0.33 * math.sin(i * math.tau / 7),
        )
        for i in range(7)
    ]
    tip = (x - 0.045, -0.99, z + 0.05)
    verts = [*axis, tip]
    faces = [tuple(range(6, -1, -1))] + [(i, (i + 1) % 7, 7) for i in range(7)]
    m.mesh("Fractured turquois heart", verts, faces, "quartz")
    for i in range(3):
        a = i * math.tau / 3 + 0.35
        u, v = math.cos(a), math.sin(a)
        m.beam(
            "Split bronze collet",
            (x + 0.36 * u, -0.79, z + 0.36 * v),
            (x + 0.25 * u, -0.93, z + 0.25 * v),
            0.05,
            "bronze",
            5,
            0.030,
        )


def flank(m, s):
    x, z = (-5.35, 3.24) if s < 0 else (5.50, 2.78)
    base(m, x, s)
    # Both sites share the axis and engineering language. Earthquake displacement is different on each.
    h = 5.79 if s < 0 else 4.87
    shard(
        m,
        "Deep granite drive seat",
        x,
        0,
        1.69,
        1.58,
        [
            (0, 0, 0.37, 0.93, 0.04),
            (0, 0, 0.81, 1, 0),
            (-s * 0.05, 0, 1.62, 0.89, -s * 0.41),
        ],
        "shadow",
    )
    shard(
        m,
        "Split longitudinal basalt spine",
        x,
        0.06,
        1.28,
        1.13,
        [
            (0, 0, 1.33, 1.08, -s * 0.40),
            (s * 0.07, 0, 2.55, 1.0, s * 0.08),
            (s * 0.29, 0.08, h - 0.61, 0.77, -s * 0.38),
            (s * 0.51, 0.19, h, 0.43, s * 1.09),
        ],
        "basalt",
    )
    shard(
        m,
        "Pale sheared shoulder",
        x - s * 0.38,
        -0.03,
        0.66,
        1.19,
        [
            (0, 0, 0.74, 1, 0.11),
            (-s * 0.04, 0.03, 1.72, 0.99, -s * 0.15),
            (s * 0.02, 0.03, z + 0.84, 0.76, -s * 0.49),
            (-s * 0.12, 0.09, z + 1.26, 0.49, -s * 0.45),
        ],
        "sandstone",
    )
    shard(
        m,
        "Crown half split by the fault",
        x + s * 0.58,
        0.13,
        0.80,
        1.19,
        [
            (0, 0, 0.7, 0.96, 0),
            (s * 0.12, 0.02, 2.16, 0.88, s * 0.16),
            (s * 0.28, 0.14, h - 0.89, 0.75, s * 0.17),
            (s * 0.44, 0.11, h - 0.33, 0.45, s * 0.60),
        ],
        "shadow",
    )
    # Offset capstones and mineral splinters hang only over their own foundations.
    if s < 0:
        shard(
            m,
            "Dislodged index stone",
            x + 0.44,
            0.07,
            0.62,
            0.67,
            [
                (0, 0, 4.83, 0.69, 0.31),
                (0.01, 0, 5.22, 1, 0.42),
                (-0.11, 0.01, 5.58, 0.33, 0.50),
            ],
            "sandstone",
        )
    else:
        shard(
            m,
            "Suspended basalt tooth",
            x + 0.74,
            0.15,
            0.60,
            0.66,
            [
                (0, 0, 4.54, 0.39, -0.22),
                (0.03, 0.02, 4.84, 0.98, 0.25),
                (0.14, 0.00, 5.36, 0.46, 0.56),
            ],
            "basalt",
        )
        shard(
            m,
            "Displaced upper tuning crystal",
            x - 0.3,
            -0.13,
            0.41,
            0.38,
            [
                (0, 0, 4.61, 0.3, -0.38),
                (0.03, 0, 4.79, 0.73, 0.17),
                (0.09, 0.01, 5.18, 0.24, 0.40),
            ],
            "quartz",
        )
    for k in range(3):
        bx = x + s * (0.06 + k * 0.056)
        m.block(
            "Riven bronze retaining clamp",
            (bx, -0.02, 1.05 + k * 0.76),
            (1.44 - k * 0.09, 1.34 - k * 0.042, 0.099),
            "verdigris" if k == 1 else "bronze",
            0.13,
            s * 0.054 * k,
        )
    for offset, surf in ((-0.055, "bronze"), (0.055, "quartz")):
        points = [
            (x + s * (v + offset), y, zz)
            for v, y, zz in (
                (-0.45, -0.64, 0.59),
                (-0.49, -0.68, 1.56),
                (-0.26, -0.63, z - 0.60),
                (-0.26, -0.63, z - 0.35),
                (0.15, -0.47, z + 0.48),
                (0.18, -0.45, h - 0.76),
                (0.32, -0.39, h - 0.45),
            )
        ]
        m.path(
            "Stone conduit's inlaid vein",
            points,
            [0.046, 0.046, 0.046, 0.045, 0.049, 0.044, 0.02],
            surf,
            5 if not m.distant else 4,
        )
    crystal(m, x, z)
    gyre = (x, -0.46, z + 0.17)
    for start, end in ((-136, -50), (-31, 71), (91, 148)):
        # Broken calibrated bronze wheel remains fixed to an old masonry counterweight.
        arc(
            m,
            "Ancient azimuth sector",
            gyre,
            s,
            1.08,
            0.20,
            start,
            end,
            "bronze",
            0.15,
            0.31,
        )
    for start, end in (
        ((-108, -42), (34, 114), (124, 155)) if s < 0 else ((-83, 11), (29, 108))
    ):
        arc(
            m,
            "Detached malachite orbit",
            gyre,
            s,
            1.30,
            0.107,
            start,
            end,
            "verdigris",
            -0.21,
            -0.32,
        )
    for i in range(6 if not m.distant else 3):
        a = math.radians(104 + i * 8)
        p = (
            x + s * 0.82 * 1.085 * math.cos(a),
            gyre[1] - 0.119 + 0.31 * 1.08 * math.cos(a) + 0.15 * math.sin(a),
            gyre[2] + 1.08 * math.sin(a),
        )
        m.beam("Index pin", p, (p[0], p[1] - 0.086, p[2]), 0.031, "bronze", 5)
    for k in range(2 if not m.distant else 1):
        dx = s * (0.57 + 0.14 * k)
        points = [
            (x + dx, 0.02, 3.09 - 0.51 * k),
            (x + dx + s * 0.17, -0.19, 1.76),
            (x + dx + s * 0.13, -0.51, 1.09),
            (x + dx + s * 0.32, -0.57, 0.57),
            (x + dx + s * 0.47, -0.94, 0.22),
            (x + dx + s * 0.63, -1.22, 0.11),
            (x + dx + s * 0.84, -1.37, 0.05),
        ]
        m.path(
            "Tapering fig cable",
            points,
            [0.041, 0.057, 0.061, 0.081, 0.063, 0.041, 0.006],
            "wood",
            5,
        )
    for i in range(7 if not m.distant else 3):
        px = x + s * m.rng.uniform(0.4, 1.16)
        py = m.rng.uniform(-1.29, 1.06)
        height = m.rng.uniform(0.31, 0.63)
        for j in range(5):
            a = j * math.tau / 5 + i
            u, v = math.cos(a), math.sin(a)
            length = 0.36 + height * 0.3
            verts = [
                (px, py, 0.09),
                (px + 0.28 * u - 0.075 * v, py + 0.28 * v + 0.075 * u, height * 0.7),
                (px + 0.24 * u, py + 0.24 * v, height),
                (px + 0.28 * u + 0.075 * v, py + 0.28 * v - 0.075 * u, height * 0.7),
                (px + length * u, py + length * v, height * 0.61),
            ]
            m.mesh(
                "Blade of ruin bromeliad",
                verts,
                [(0, 1, 2), (0, 2, 3), (1, 4, 2), (2, 4, 3), (0, 3, 4, 1)],
                "moss",
            )


def plaque(m):
    x, z = 5.66, 1.39
    for offset in (-0.85, 0.85):
        m.beam(
            "Roadside tablet leg",
            (x + offset, -1.07, 0.28),
            (x + offset + 0.04, -1.13, z + 0.17),
            0.099,
            "wood",
            7,
            0.097,
        )
    for name, y, w, h, material in (
        ("Hammered tablet surround", -1.205, 2.67, 0.60, "bronze"),
        ("Replaceable road inscription", -1.258, 2.55, 0.48, "wood"),
    ):
        outline = [
            (x - w / 2 + 0.10, z - h / 2),
            (x + w / 2 - 0.12, z - h / 2),
            (x + w / 2, z - 0.055),
            (x + w / 2 - 0.07, z + h / 2),
            (x - w / 2 + 0.09, z + h / 2),
            (x - w / 2, z + 0.09),
        ]
        m.relief(name, outline, y, 0.074, material)


def assemble(m):
    for side in (-1, 1):
        flank(m, side)
    plaque(m)
