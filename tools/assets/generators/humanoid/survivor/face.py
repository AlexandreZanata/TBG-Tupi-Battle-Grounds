"""Craniofacial planes, concentric eyelids, mouth, ear cartilage and swept opaque locks."""

from math import cos, sin, tau, pi, exp, sqrt, atan2
from bisect import bisect_right

# Jaw through crown; width and anterior/posterior depth are independent. One set of rings for all faces.
CONTROL = [
    (1.537, 0.015, 0.066, 0.018),
    (1.545, 0.036, 0.085, 0.037),
    (1.555, 0.045, 0.089, 0.051),
    (1.567, 0.054, 0.094, 0.061),
    (1.581, 0.061, 0.093, 0.072),
    (1.584, 0.062, 0.093, 0.074),
    (1.588, 0.0625, 0.093, 0.075),
    (1.591, 0.063, 0.093, 0.076),
    (1.594, 0.064, 0.093, 0.078),
    (1.598, 0.065, 0.092, 0.079),
    (1.608, 0.067, 0.092, 0.084),
    (1.623, 0.070, 0.089, 0.090),
    (1.628, 0.073, 0.089, 0.092),
    (1.633, 0.074, 0.089, 0.094),
    (1.637, 0.075, 0.089, 0.095),
    (1.649, 0.077, 0.089, 0.098),
    (1.661, 0.077, 0.086, 0.100),
    (1.670, 0.077, 0.090, 0.100),
    (1.681, 0.076, 0.093, 0.099),
    (1.696, 0.075, 0.090, 0.096),
    (1.712, 0.071, 0.085, 0.091),
    (1.726, 0.063, 0.074, 0.082),
    (1.738, 0.050, 0.059, 0.066),
    (1.748, 0.030, 0.036, 0.044),
    (1.752, 0.008, 0.010, 0.014),
]


# Supplementary facial loops sample a smooth skull profile. They do not introduce a new width or
# normal break around the entire head just to carry a high-frequency lip or nasal feature at the front.
ANCHORS = [row for row in CONTROL if row[0] not in (1.584, 1.588, 1.591, 1.594, 1.628, 1.633)]
HEIGHTS = [row[0] for row in ANCHORS]


def section(z):
    i = max(0, min(len(ANCHORS) - 2, bisect_right(HEIGHTS, z) - 1))
    a, b = ANCHORS[i : i + 2]
    left = ANCHORS[max(0, i - 1)]
    right = ANCHORS[min(len(ANCHORS) - 1, i + 2)]
    dz = b[0] - a[0]
    t = min(1, max(0, (z - a[0]) / dz))

    def hermite(k):
        ma = (b[k] - left[k]) / (b[0] - left[0])
        mb = (right[k] - a[k]) / (right[0] - a[0])
        return (
            (2 * t**3 - 3 * t * t + 1) * a[k]
            + (t**3 - 2 * t * t + t) * dz * ma
            + (-2 * t**3 + 3 * t * t) * b[k]
            + (t**3 - t * t) * dz * mb
        )

    return tuple(hermite(k) for k in (1, 2, 3))


# Extra loops between the authored rows sample the jaw, nose, brow and forehead features more finely.
EXTRA_LOOPS = (1.541, 1.550, 1.561, 1.574, 1.603, 1.613, 1.618, 1.643, 1.655, 1.665, 1.675, 1.688)
LEVELS = [(z, *section(z)) for z in sorted({row[0] for row in CONTROL} | set(EXTRA_LOOPS))]


def delta(x, z, scale):
    def g(cx, cz, wx, wz):
        return exp(-(((abs(x) - cx) / wx) ** 2) - ((z - cz) / wz) ** 2)

    return (
        -0.016 * scale * g(0, 1.648, 0.012, 0.030)
        - 0.021 * scale * g(0, 1.632, 0.011, 0.010)
        - 0.010 * g(0.013, 1.630, 0.007, 0.006)
        + 0.005 * g(0.008, 1.625, 0.005, 0.003)
        + 0.005 * g(0.030, 1.657, 0.020, 0.014)
        - 0.0075 * g(0.033, 1.674, 0.025, 0.008)
        - 0.006 * g(0.044, 1.638, 0.025, 0.019)
        + 0.0024 * g(0.045, 1.607, 0.023, 0.020)
        - 0.003 * g(0.009, 1.608, 0.004, 0.010)
        - 0.0062 * g(0.008, 1.594, 0.015, 0.0029)
        - 0.0068 * g(0, 1.587, 0.019, 0.0031)
        + 0.0022 * g(0, 1.5904, 0.024, 0.0013)
        + 0.0035 * g(0.026, 1.5905, 0.005, 0.004)
        - 0.0065 * g(0, 1.557, 0.021, 0.012)
        + 0.0028 * g(0, 1.5735, 0.018, 0.0045)
        # Nasolabial folds: a shallow groove from each nostril wing to the mouth corner, full cheek beside it.
        + 0.0018 * (g(0.021, 1.620, 0.004, 0.006) + g(0.026, 1.610, 0.004, 0.006) + g(0.030, 1.600, 0.004, 0.006))
        - 0.0025 * g(0.041, 1.612, 0.012, 0.014)
    )


def taper(z):
    """How much faster than an ellipse the face front turns back toward the ears: the mouth and chin
    form a narrower muzzle in front of the jaw, while the brow and cranium stay round."""
    t = min(1.0, max(0.0, (z - 1.600) / 0.070))
    return 0.40 * (1.0 - t * t * (3.0 - 2.0 * t))


def skin_y(x, z, a):
    width, front, _ = section(z)
    width *= a["face_width"]
    mask = sqrt(max(0.001, 1 - (x / width) ** 2))
    return 0.004 - front * mask ** (1.0 + taper(z)) + delta(x, z, a["nose_length"]) * mask


def almond(p, side, a, border):
    cx, cz = side * 0.030 * a["face_width"], 1.656 + (0.0007 if side < 0 else 0)

    def angle(index):
        vertex = p.vertices[index]
        return atan2((vertex.z - cz) / 0.014, (vertex.x - cx) / 0.025) % tau

    border = sorted(border, key=angle)
    angles = [angle(index) for index in border]
    n = len(border)
    head = "head"
    rings = [border]
    radius = 0.015
    center_y = skin_y(cx, cz, a) + 0.009

    def eyeball(x, z):
        return center_y - sqrt(max(0.000004, radius**2 - (x - cx) ** 2 - (z - cz) ** 2))

    for w, h, fraction in (
        (0.0203, 0.0100, 0.16),
        (0.0165, 0.0073, 0.52),
        (0.0142, 0.0055, 0.88),
        (0.0130, 0.0039, 1),
    ):
        ring = []
        for i in range(n):
            t = angles[i]
            x = cx + cos(t) * w
            z = cz + sin(t) * h * (1 if sin(t) > 0 else 0.78) + side * (x - cx) * 0.095
            base = skin_y(x, z, a) + 0.001
            y = base * (1 - fraction) + eyeball(x, z) * fraction - 0.0011 * sin(fraction * pi)
            ring.append(p.point((x, y, z), head))
        rings.append(ring)
    p.grid(rings, "lid")
    lid = rings[-1]
    inner = []
    for i in range(n):
        t = angles[i]
        x = cx + 0.0064 * cos(t)
        z = cz + 0.00365 * sin(t)
        inner.append(p.point((x, eyeball(x, z), z), head))
    p.grid([lid, inner], "eye")
    mid = p.point((cx, eyeball(cx, cz) - 0.0003, cz), head)
    for i in range(n):
        u = 0.5 + 0.49 * cos(angles[i])
        v = 0.5 + 0.49 * sin(angles[i])
        k = (i + 1) % n
        p.polygon(
            [inner[i], inner[k], mid],
            "iris",
            [(u, v), (0.5 + 0.49 * cos(angles[k]), 0.5 + 0.49 * sin(angles[k])), (0.5, 0.5)],
        )
    # Arched tapered brows rest against the supraorbital ridge.
    line = []
    for t, w in ((-0.015, 0.0009), (-0.009, 0.0022), (0, 0.0024), (0.010, 0.0020), (0.021, 0.0005)):
        x = cx + side * t
        z = cz + 0.0127 + 0.0022 * exp(-(((t - 0.003) / 0.011) ** 2)) - max(t, 0) * 0.12
        line.append(((x, skin_y(x, z, a) - 0.0012, z), w, 0.0012, head))
    p.tube(line, "brow", 5, axis=(0, 0, 1))


def details(p, a):
    n = 28 * p.detail
    rings = []
    for z, width, front, back in LEVELS:
        loop = []
        for i in range(n):
            t = (i / n - 0.5) * tau
            t -= 0.55 * sin(t)
            x = width * sin(t) * a["face_width"]
            x *= 1 + (a["jaw_width"] - 1) * exp(-(((z - 1.573) / 0.035) ** 2))
            y = 0.004 - (front * cos(t) ** (1.0 + taper(z)) if cos(t) > 0 else back * cos(t))
            if cos(t) > 0:
                # A sculpted socket behind the independent eye keeps the cornea continuously visible.
                recess = 0.008 * exp(
                    -(((abs(x) - 0.030 * a["face_width"]) / 0.014) ** 4) - ((z - 1.656) / 0.0075) ** 4
                )
                y += (delta(x, z, a["nose_length"]) + recess) * cos(t)
            loop.append(p.point((x, y, z), "head"))
        rings.append(loop)
    # Leave a real socket in the facial grid. All lid loops share the opening's boundary vertices.
    heights = [level[0] for level in LEVELS]
    bottom, top = heights.index(1.637), heights.index(1.670)
    cuts, borders = set(), {}
    for side in (-1, 1):
        left, right = sorted((n // 2 + side * p.detail, n // 2 + side * 6 * p.detail))
        cuts.update((j, i) for j in range(bottom, top) for i in range(left, right))
        borders[side] = (
            [rings[bottom][i] for i in range(left, right + 1)]
            + [rings[top][i] for i in range(left, right + 1)]
            + [rings[j][i] for j in range(bottom + 1, top) for i in (left, right)]
        )
    p.grid(rings, "face", omit=cuts)
    p.cap(rings[0], "skin", True)
    p.cap(rings[-1], "hair", False)
    for side in (-1, 1):
        almond(p, side, a, borders[side])
        ear = []
        for rx, ry, rz in (
            (0.005, 0.016, 0.025),
            (0.013, 0.014, 0.024),
            (0.015, 0.010, 0.019),
            (0.010, 0.007, 0.015),
            (0.011, 0.003, 0.009),
        ):
            loop = []
            for i in range(10 * p.detail):
                t = tau * i / (10 * p.detail)
                z = 1.647 + rz * sin(t)
                loop.append(
                    p.point(
                        (
                            side * (0.073 * a["face_width"] + rx * (0.85 + 0.15 * sin(t))),
                            0.006 + ry * cos(t) + 0.003 * sin(t),
                            z,
                        ),
                        "head",
                    )
                )
            ear.append(loop)
        p.grid(ear, "ear", reverse=side < 0)
        p.cap(ear[-1], "ear", side < 0)
