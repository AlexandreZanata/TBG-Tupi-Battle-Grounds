"""Icon-only Explorer City district signposts (ADR-0065): zero text, bold 3D relief emblems on both faces."""

from math import cos, pi, sin

GRADE = -0.15


def _frame(b, accent="bronze"):
    """Substantial timber-and-stone district signpost with a dark dual-sided slate emblem board."""
    # Stepped stone plinth & sturdy timber pillar
    b.turned(0.0, 0.0, GRADE, [(0.0, 0.34), (0.28, 0.31), (0.46, 0.22)], "stone", 8)
    b.post((0.0, 0.0, 0.20), (0.0, 0.0, 2.72), 0.115, 0.095, "timber", sides=8 if b.close else 6, segments=1)
    # Crossbeam arm & diagonal brace holding the square medallion board centered on the post
    b.beam((-0.72, 0.0, 2.48), (0.72, 0.0, 2.48), 0.075, "timber")
    if b.middle:
        for sx in (-1.0, 1.0):
            b.beam((sx * 0.10, 0.0, 1.24), (sx * 0.56, 0.0, 1.50), 0.052, "timber")
            b.turned(sx * 0.68, 0.0, 2.44, [(0.0, 0.09), (0.08, 0.09)], accent, 7)
    # Thick plank core + dark slate recessed emblem plaque on BOTH front (-Y) and back (+Y)
    b.box((0.0, 0.0, 1.94), (1.18, 0.11, 0.96), "planks")
    b.box((0.0, 0.0, 1.94), (1.02, 0.145, 0.80), "pitch")
    # Timber border moulding & small peaked shingle hood so it reads as civic architecture
    for z in (1.46, 2.42):
        b.box((0.0, 0.0, z), (1.24, 0.18, 0.08), "timber")
    for x in (-0.59, 0.59):
        b.box((x, 0.0, 1.94), (0.08, 0.18, 0.96), "timber")
    b.prism([(-0.78, 2.50), (0.78, 2.50), (0.0, 2.86)], -0.26, 0.26, "thatch")
    if b.close:
        b.beam((0.0, -0.27, 2.84), (0.0, 0.27, 2.84), 0.045, accent)
        b.turned(0.0, 0.0, 0.88, [(0.0, 0.13), (0.08, 0.13)], "rope", 8)


def _both_faces(fn):
    for sy in (-1.0, 1.0):
        fn(sy)


def _disc(b, x, z, radius, sy, mat, depth=0.055, sides=10):
    y0 = sy * 0.072
    y1 = sy * (0.072 + depth)
    pts = [(x + radius * cos(2 * pi * i / sides), z + radius * sin(2 * pi * i / sides)) for i in range(sides)]
    b.prism(pts, min(y0, y1), max(y0, y1), mat)


def _relief(b, pts, sy, mat, depth=0.055):
    y0 = sy * 0.072
    y1 = sy * (0.072 + depth)
    b.prism(pts, min(y0, y1), max(y0, y1), mat)


def sign_market(b):
    """Commerce district emblem: sculpted golden balance scales and twin coin discs (zero text)."""
    _frame(b, "ochre")

    def icon(sy):
        # Central pillar & base of scales
        _relief(b, [(-0.045, 1.64), (0.045, 1.64), (0.032, 2.24), (-0.032, 2.24)], sy, "bronze", 0.058)
        _relief(b, [(-0.18, 1.60), (0.18, 1.60), (0.12, 1.68), (-0.12, 1.68)], sy, "bronze", 0.062)
        # Tilted-free level crossbeam
        _relief(b, [(-0.38, 2.12), (0.38, 2.12), (0.35, 2.19), (-0.35, 2.19)], sy, "ochre", 0.066)
        _disc(b, 0.0, 2.22, 0.075, sy, "amber", 0.075, 10)
        # Hanging chains & twin golden pans
        for sx in (-1.0, 1.0):
            cx = sx * 0.30
            _relief(b, [(cx - 0.018, 1.84), (cx + 0.018, 1.84), (cx + 0.018, 2.14), (cx - 0.018, 2.14)], sy, "bronze", 0.045)
            _relief(
                b,
                [(cx - 0.14, 1.86), (cx + 0.14, 1.86), (cx + 0.09, 1.76), (cx - 0.09, 1.76)],
                sy,
                "ochre",
                0.068,
            )
            _disc(b, cx, 1.93, 0.065, sy, "amber", 0.072, 10)

    _both_faces(icon)


def sign_ranch(b):
    """Grand Ranch & Stables emblem: bold three-toed dinosaur footprint with claws (zero text)."""
    _frame(b, "patina")

    def icon(sy):
        # Heel pad
        _disc(b, 0.0, 1.74, 0.15, sy, "bone", 0.065, 10)
        # Three splayed toes + sharp bronze claw tips
        toes = [
            ((-0.11, 1.84), (-0.28, 2.14), (-0.35, 2.24)),
            ((0.0, 1.86), (0.0, 2.19), (0.0, 2.31)),
            ((0.11, 1.84), (0.28, 2.14), (0.35, 2.24)),
        ]
        for (bx, bz), (mx, mz), (tx, tz) in toes:
            dx, dz = mx - bx, mz - bz
            ln = max((dx * dx + dz * dz) ** 0.5, 1e-4)
            px, pz = -dz / ln * 0.068, dx / ln * 0.068
            _relief(
                b,
                [(bx - px, bz - pz), (bx + px, bz + pz), (mx + px * 0.72, mz + pz * 0.72), (mx - px * 0.72, mz - pz * 0.72)],
                sy,
                "bone",
                0.068,
            )
            _relief(
                b,
                [(mx - px * 0.55, mz - pz * 0.55), (mx + px * 0.55, mz + pz * 0.55), (tx, tz)],
                sy,
                "ochre",
                0.074,
            )

    _both_faces(icon)


def sign_forge(b):
    """Craft & Forge emblem: sculpted blacksmith anvil and crossed hammer (zero text)."""
    _frame(b, "madder")

    def icon(sy):
        # Anvil silhouette (base, waist, broad face, tapered horn on left)
        _relief(
            b,
            [
                (-0.24, 1.62),
                (0.24, 1.62),
                (0.18, 1.72),
                (0.14, 1.84),
                (0.32, 1.88),
                (0.32, 1.98),
                (-0.18, 1.98),
                (-0.39, 1.90),
                (-0.16, 1.83),
                (-0.16, 1.72),
            ],
            sy,
            "linen",
            0.066,
        )
        # Diagonal hammer handle & heavy bronze head above the anvil
        _relief(b, [(-0.24, 2.02), (-0.18, 1.98), (0.20, 2.24), (0.14, 2.28)], sy, "ochre", 0.060)
        _relief(b, [(0.08, 2.28), (0.24, 2.15), (0.34, 2.24), (0.18, 2.36)], sy, "bronze", 0.074)
        # Glowing forge spark diamond
        _relief(b, [(-0.04, 2.09), (0.04, 2.03), (0.11, 2.09), (0.04, 2.16)], sy, "amber", 0.078)

    _both_faces(icon)


def sign_farm(b):
    """Plantations & Farms emblem: twin verdant sprouts, golden grain stalk and sun disc (zero text)."""
    _frame(b, "leaflight")

    def icon(sy):
        # Sun disc high right
        _disc(b, 0.24, 2.18, 0.105, sy, "amber", 0.070, 10)
        # Soil mound bar at bottom
        _relief(b, [(-0.36, 1.62), (0.36, 1.62), (0.30, 1.70), (-0.30, 1.70)], sy, "pot", 0.058)
        # Central stalk
        _relief(b, [(-0.032, 1.68), (0.032, 1.68), (0.024, 2.24), (-0.024, 2.24)], sy, "leaflight", 0.062)
        # Four opposing sprouting leaves & golden grain tip
        for sx in (-1.0, 1.0):
            _relief(
                b,
                [(0.0, 1.76), (sx * 0.24, 1.82), (sx * 0.34, 1.96), (sx * 0.14, 1.94)],
                sy,
                "leaf",
                0.066,
            )
            _relief(
                b,
                [(0.0, 1.96), (sx * 0.20, 2.04), (sx * 0.26, 2.17), (sx * 0.08, 2.12)],
                sy,
                "leaflight",
                0.068,
            )
        _relief(b, [(0.0, 2.16), (0.075, 2.24), (0.0, 2.34), (-0.075, 2.24)], sy, "ochre", 0.075)

    _both_faces(icon)


def sign_plaza(b):
    """Central Plaza & Expedition emblem: 4-point compass star around a glowing ancestral crystal (zero text)."""
    _frame(b, "quartz")

    def icon(sy):
        # 4-point bronze compass rose
        star = [
            (0.0, 2.32),
            (0.09, 2.03),
            (0.38, 1.94),
            (0.09, 1.85),
            (0.0, 1.56),
            (-0.09, 1.85),
            (-0.38, 1.94),
            (-0.09, 2.03),
        ]
        _relief(b, star, sy, "bronze", 0.060)
        # Diagonal secondary ochre points
        for sx in (-1.0, 1.0):
            for sz in (-1.0, 1.0):
                _relief(
                    b,
                    [(0.0, 1.94), (sx * 0.20, 1.94 + sz * 0.08), (sx * 0.22, 1.94 + sz * 0.22), (sx * 0.08, 1.94 + sz * 0.20)],
                    sy,
                    "ochre",
                    0.050,
                )
        # Glowing turquoise ancestral crystal diamond center
        _relief(b, [(0.0, 2.08), (0.11, 1.94), (0.0, 1.80), (-0.11, 1.94)], sy, "quartz", 0.080)

    _both_faces(icon)


def sign_beginners(b):
    """Road to Beginners' City emblem: open timber welcome arch, sprout & stepping road (zero text, no portal)."""
    _frame(b, "teal")

    def icon(sy):
        # Open wooden welcome arch posts + lintel
        for sx in (-1.0, 1.0):
            _relief(b, [(sx * 0.26 - 0.055, 1.62), (sx * 0.26 + 0.055, 1.62), (sx * 0.26 + 0.055, 2.20), (sx * 0.26 - 0.055, 2.20)], sy, "ochre", 0.066)
        _relief(b, [(-0.38, 2.16), (0.38, 2.16), (0.34, 2.26), (-0.34, 2.26)], sy, "ochre", 0.072)
        # Winding road stepping stones entering the arch
        _relief(b, [(-0.14, 1.62), (0.14, 1.62), (0.08, 1.82), (-0.08, 1.82)], sy, "linen", 0.056)
        # Friendly young green sprout framed inside the open arch
        _relief(b, [(-0.025, 1.82), (0.025, 1.82), (0.02, 2.08), (-0.02, 2.08)], sy, "leaflight", 0.066)
        for sx in (-1.0, 1.0):
            _relief(b, [(0.0, 1.94), (sx * 0.14, 1.98), (sx * 0.18, 2.10), (sx * 0.05, 2.06)], sy, "leaflight", 0.072)

    _both_faces(icon)
