"""Original split-stone jambs, a compression arch and the lost surveyors' bronze astrolabe."""

import math

SIDE = 3.17
OPENING = 2.62


def foundation(m):
    # Low individual threshold stones and a circular dial flush with the tread.
    for side in (-1, 1):
        m.block(
            "Embedded threshold bed",
            (side * 2.06, 0, -0.073),
            (1.65, 1.03, 0.17),
            "basalt",
            0.11,
        )
        x = side * SIDE
        m.block("Buried sill", (x, 0, -0.01), (1.43, 1.56, 0.29), "shadow", 0.17)
        m.block(
            "Weathered footing", (x, 0.015, 0.13), (1.34, 1.35, 0.27), "basalt", 0.16
        )
        for i in range(2):
            m.block(
                "Approach flagstone",
                (side * (1.93 + i * 0.54), 0, 0.008),
                (0.53, 1.35 - i * 0.05, 0.14),
                "sandstone" if i == 0 else "basalt",
                0.12,
                m.rng.uniform(-0.024, 0.024),
            )
    n = 13 if not m.distant else 8
    for outer, inner, z, surf in [
        (1.53, 1.18, 0.077, "basalt"),
        (1.16, 0.45, 0.084, "sandstone"),
        (0.434, 0.02, 0.085, "shadow"),
    ]:
        for i in range(n):
            a = math.tau * (i + 0.037) / n
            b = math.tau * (i + 0.96) / n
            pts = [
                (math.cos(t) * r, math.sin(t) * r)
                for t, r in ((a, inner), (a, outer), (b, outer), (b, inner))
            ]
            # Undercut top edges leave readable, shallow radial joints.
            m.rings(
                "Radial threshold sett",
                [
                    [(x * 0.993, y * 0.993, -0.08) for x, y in pts],
                    [
                        (x * 0.997, y * 0.997, z + m.rng.uniform(0, 0.006))
                        for x, y in pts
                    ],
                ],
                surf,
            )
    for i in range(0, 8, 2):
        a = i * math.tau / 8
        m.beam(
            "Dial marker",
            (0.94 * math.cos(a), 0.94 * math.sin(a), 0.093),
            (1.07 * math.cos(a), 1.07 * math.sin(a), 0.093),
            0.012,
            "bronze",
            4,
        )
    m.beam("Old axis pin", (0, 0, 0.01), (0, 0, 0.108), 0.12, "bronze", 8)


def jamb(m, side):
    x = side * SIDE

    def stone(label, z, w, d, h, surface="basalt", spin=0):
        m.block(label, (x, 0, z), (w, d, h), surface, 0.12, side * spin)

    stone("Lower socket", 0.40, 1.15, 1.08, 0.34, "sandstone", 0.025)
    stone("Basal anvil", 0.84, 1.08, 0.98, 0.57, "basalt", -0.016)
    stone("Plinth fillet", 1.16, 1.06, 0.94, 0.105, "sandstone")
    stone("Carved jamb shaft", 1.97, 0.985, 0.865, 1.55, "basalt", 0.014)
    stone("Chisel course", 2.81, 1.00, 0.89, 0.19, "sandstone")
    stone("Upper jamb", 3.08, 1.03, 0.91, 0.38, "basalt", -0.008)
    stone("Springing block", 3.42, 1.07, 1.03, 0.33, "sandstone")
    stone("Bronze bed of the capital", 3.62, 1.09, 1.00, 0.08, "bronze")
    stone("Capital with broken arris", 3.82, 1.13, 0.99, 0.32, "basalt", 0.015)
    # Bolted bosses and shallow backing recesses keep the mineral cores readable with energy off.
    for face in (-1, 1):
        yy = face * 0.448
        m.relief(
            "Lenticular escutcheon",
            [
                (x - 0.34, 1.70),
                (x - 0.32, 2.28),
                (x, 2.60),
                (x + 0.32, 2.28),
                (x + 0.34, 1.70),
                (x, 1.87),
            ],
            yy,
            0.07,
            "verdigris",
        )
        m.band(
            "Raised azimuth bezel",
            (x, face * 0.477, 2.16),
            0.29,
            0.071,
            0.105,
            "bronze",
            8 if face == 1 or m.distant else 12,
        )
        if face == -1 and not m.distant:
            m.band(
                "Deep mineral setting",
                (x, face * 0.457, 2.16),
                0.215,
                0.038,
                0.068,
                "shadow",
                14,
            )
        pts = [
            (
                x + 0.189 * math.cos(i * math.tau / 8),
                2.16 + 0.189 * math.sin(i * math.tau / 8),
            )
            for i in range(8)
        ]
        m.relief("Faceted turquoise lens", pts, face * 0.459, 0.055, "quartz")
        if not m.distant and face == -1:
            for k in range(4):
                t = k * math.pi / 2 + math.pi / 4
                px = x + 0.242 * math.cos(t)
                pz = 2.16 + 0.242 * math.sin(t)
                m.beam(
                    "Bezel peg",
                    (px, face * 0.485, pz),
                    (px, face * 0.55, pz),
                    0.029,
                    "verdigris",
                    6,
                )
        if face == -1:
            for level in (0.83, 2.72):
                m.block(
                    "Chiselled calibration frieze",
                    (x, -0.487, level),
                    (0.72, 0.066, 0.18),
                    "shadow",
                    0.10,
                )
        # Forked glyph and backwards-facing cusp: original construction marks.
        for z in (1.33, 2.98):
            m.relief(
                "Inlaid river chevron",
                [
                    (x - 0.24, z + 0.12),
                    (x, z - 0.067),
                    (x + 0.24, z + 0.12),
                    (x + 0.24, z + 0.05),
                    (x, z - 0.14),
                    (x - 0.24, z + 0.05),
                ],
                face * 0.453,
                0.027,
                "bronze",
            )
    # Hardwood splines down the outside of the dressed masonry, restrained with forged bronze.
    along = x + side * 0.465
    m.beam(
        "External hardwood spline",
        (along, 0.02, 0.52),
        (along + side * 0.14, 0.035, 3.77),
        0.16,
        "wood",
        7,
        0.12,
    )
    for h in (0.75, 1.65, 2.88):
        m.block(
            "Metal fastening strap",
            (x + side * 0.39, 0, h),
            (0.29, 0.96, 0.087),
            "verdigris",
            0.16,
        )
    # The corbel is a canted basalt beast-head with projecting brow; the taper faces outwards.
    m.relief(
        "Stepped shoulder corbel",
        [
            (x - side * 0.40, 3.82),
            (x + side * 0.52, 3.70),
            (x + side * 0.66, 3.76),
            (x + side * 0.70, 3.96),
            (x + side * 0.48, 4.03),
            (x + side * 0.38, 4.20),
            (x - side * 0.22, 4.19),
        ],
        0,
        0.9,
        "basalt",
    )
    m.relief(
        "Weather lip",
        [
            (x + side * 0.07, 4.11),
            (x + side * 0.45, 4.21),
            (x + side * 0.60, 4.33),
            (x + side * 0.54, 4.38),
            (x - side * 0.20, 4.25),
        ],
        -0.05,
        0.70,
        "sandstone",
    )


def arch(m):
    # Separate alternating voussoirs have a continuous elliptical intrados with a clear apex.
    n = 11

    def arc(a, outer):
        return (
            (OPENING + (0.57 if outer else 0)) * math.cos(a),
            3.39 + (0.85 if outer else 0.38) * math.sin(a),
        )

    for i in range(n):
        a = (i + 0.024) * math.pi / n
        b = (i + 0.976) * math.pi / n
        mid = (a + b) / 2
        shape = [
            arc(a, False),
            arc(mid, False),
            arc(b, False),
            arc(b, True),
            arc(mid, True),
            arc(a, True),
        ]
        m.relief(
            f"Carved arch voussoir {i:02d}",
            shape,
            0,
            0.78 + (0.07 if i % 3 == 0 else 0),
            "sandstone" if i in (1, 4, 5, 6, 9) else "basalt",
        )
        if not m.distant and 1 <= i <= 9 and i != 5:
            px, pz = arc(mid, False)
            px += 0.22 * math.cos(mid)
            pz += 0.17
            m.relief(
                "Inlaid locator rune",
                [
                    (px - 0.063, pz + 0.049),
                    (px, pz - 0.011),
                    (px + 0.063, pz + 0.049),
                    (px, pz - 0.081),
                ],
                -0.424 if i % 3 == 0 else -0.394,
                0.016,
                "bronze",
            )
    for side in (-1, 1):
        m.beam(
            "Bentwood compression lintel",
            (side * 0.68, 0.19, 4.13),
            (side * 3.40, 0.19, 4.08),
            0.212,
            "wood",
            9,
            0.145,
        )
        m.beam(
            "Front lintel braid",
            (side * 0.81, -0.16, 4.15),
            (side * 3.38, -0.16, 4.13),
            0.145,
            "wood",
            8,
            0.12,
        )
        for u in (1.63, 2.45, 2.92):
            m.block(
                "Bronze timber clamp",
                (side * u, 0.012, 4.12),
                (0.09, 0.68, 0.32),
                "verdigris",
                0.16,
            )
        m.relief(
            "Swept timber shoulder",
            [
                (side * 1.18, 4.20),
                (side * 2.07, 4.23),
                (side * 2.71, 4.37),
                (side * 3.34, 4.53),
                (side * 3.25, 4.36),
                (side * 2.72, 4.17),
                (side * 1.38, 4.12),
            ],
            0.12,
            0.30,
            "wood",
        )
        for i in range(3 if not m.distant else 2):
            u = 1.55 + i * 0.39
            z = 4.21 + (u - 1.55) * 0.13
            m.relief(
                "Copper crest tessera",
                [
                    (side * u, z),
                    (side * (u + 0.25), z + 0.055),
                    (side * (u + 0.33), z + 0.15),
                    (side * (u + 0.07), z + 0.10),
                ],
                -0.076,
                0.05,
                "bronze",
            )

    # Hold the reusable sign proud of the keystone on approach. The game's localized text is separate.
    def plaque(w, h):
        return [
            (-w / 2 + 0.13, 4.20 - h / 2),
            (-w / 2, 4.15),
            (-w / 2, 4.25),
            (-w / 2 + 0.13, 4.20 + h / 2),
            (w / 2 - 0.13, 4.20 + h / 2),
            (w / 2, 4.25),
            (w / 2, 4.15),
            (w / 2 - 0.13, 4.20 - h / 2),
        ]

    for face in (-1, 1):
        m.relief(
            "Sign backing bronze", plaque(2.61, 0.51), face * 0.377, 0.19, "bronze"
        )
        m.relief(
            "Blank smoked timber destination plate",
            plaque(2.48, 0.418),
            face * 0.462,
            0.070,
            "wood",
        )
        for xx in (-1.13, 1.13):
            m.beam(
                "Sign bronze nail",
                (xx, face * 0.48, 4.2),
                (xx, face * 0.508, 4.2),
                0.038,
                "bronze",
                6,
            )


def crown(m):
    # Feathered solar sight. Warm bronze and a dense dark backing make the silhouette visible at game distance.
    z = 4.64
    back = [
        (0.34 * math.cos(i * math.tau / 10), z + 0.34 * math.sin(i * math.tau / 10))
        for i in range(10)
    ]
    m.relief("Solar instrument housing", back, 0.02, 0.30, "shadow")
    for face in (-1, 1):
        m.band(
            "Wheel of the horizon", (0, face * 0.17, z), 0.36, 0.074, 0.10, "bronze", 24
        )
        if face == -1:
            m.band(
                "Patinated inner wheel",
                (0, face * 0.219, z),
                0.246,
                0.041,
                0.06,
                "verdigris",
                18,
            )
        m.relief(
            "Solar compass lozenge",
            [(0, z + 0.193), (0.119, z), (0, z - 0.193), (-0.119, z)],
            face * 0.252,
            0.042,
            "bronze",
        )
        m.relief(
            "Malachite sight",
            [(0, z + 0.117), (0.066, z), (0, z - 0.117), (-0.066, z)],
            face * 0.278,
            0.032,
            "quartz",
        )
    for i in range(9):
        a = math.radians(14 + i * 19)
        u, v = math.cos(a), math.sin(a)
        dx, dy = -v, u
        length = 0.55 if i % 2 == 0 else 0.48
        outline = [
            (r * u + t * dx, z + r * v + t * dy)
            for r, t in (
                (0.31, -0.044),
                (0.42, -0.05),
                (length, 0.008),
                (0.42, 0.047),
                (0.31, 0.037),
            )
        ]
        m.relief(
            "Radiating sight fin",
            outline,
            0.02,
            0.132,
            "bronze" if i % 2 == 0 else "verdigris",
        )
