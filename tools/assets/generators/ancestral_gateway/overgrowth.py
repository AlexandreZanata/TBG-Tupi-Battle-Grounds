"""Hand-placed lichen shelves, root braids and low radial plants on the outer foundations."""

import math

from .architecture import SIDE


def dress(m):
    for sign in (-1, 1):
        x = sign * SIDE
        for branch in range(2 if not m.distant else 1):
            y = -0.50 + branch * 0.40
            dx = m.rng.uniform(-0.08, 0.09)
            points = [
                (x + sign * 0.31, y * 0.78, 2.90 - branch * 0.37),
                (x + sign * (0.39 + dx), y, 2.13),
                (x + sign * 0.48, y - 0.09, 1.37),
                (x + sign * 0.44, y - 0.11, 0.96),
                (x + sign * 0.59, y - 0.24, 0.42),
                (x + sign * 0.61, y - 0.39, 0.18),
                (x + sign * 0.46, y - 0.66, 0.07),
            ]
            m.path(
                "Hanging fig root",
                points,
                [0.041, 0.046, 0.043, 0.06, 0.073, 0.047, 0.008],
                "wood",
                4,
            )
            if not m.distant and branch == 0:
                m.path(
                    "Forked feeder root",
                    [
                        points[3],
                        (x + sign * 0.48, y - 0.32, 0.62),
                        (x + sign * 0.53, y - 0.46, 0.26),
                        (x + sign * 0.34, y - 0.68, 0.09),
                    ],
                    [0.035, 0.027, 0.022, 0.006],
                    "wood",
                    4,
                )
        for i in range(3 if not m.distant else 1):
            a = m.rng.uniform(-math.pi, math.pi)
            px = x + 0.50 * math.cos(a)
            py = 0.45 * math.sin(a)
            rings = []
            outline = [
                (
                    0.14 * m.rng.uniform(0.72, 1.22) * math.cos(j * math.tau / 7),
                    0.11 * m.rng.uniform(0.75, 1.3) * math.sin(j * math.tau / 7),
                )
                for j in range(7)
            ]
            for scale, h in ((1, 0.28), (0.68, 0.316)):
                rings.append(
                    [
                        (
                            px + dx * scale,
                            py + dy * scale,
                            h + m.rng.uniform(-0.012, 0.012),
                        )
                        for dx, dy in outline
                    ]
                )
            m.rings("Lichen crust", rings, "moss")
        if not m.distant and sign == -1:
            for j in range(10):
                z = 0.41 + j * 0.207
                px = x + sign * (0.49 + math.sin(z * 4) * 0.05)
                py = -0.455
                direction = 1 if j % 2 else -1
                m.relief(
                    "Climbing fig leaf",
                    [
                        (px, z),
                        (px + 0.08 * direction, z + 0.085),
                        (px + 0.16 * direction, z + 0.062),
                        (px + 0.11 * direction, z - 0.015),
                        (px + 0.05 * direction, z - 0.029),
                    ],
                    py,
                    0.023,
                    "moss",
                )
        for plant in range(2 if not m.distant else 1):
            px = x + sign * m.rng.uniform(0.03, 0.41)
            py = (-1 if plant % 2 == 0 else 1) * m.rng.uniform(0.63, 0.91)
            for j in range(7 if not m.distant else 4):
                a = j * math.tau / 7 + m.rng.uniform(-0.3, 0.3)
                ux, uy = math.cos(a), math.sin(a)
                r = m.rng.uniform(0.22, 0.44)
                h = m.rng.uniform(0.19, 0.48)
                root = (px, py, 0.07)
                tip = (px + ux * r, py + uy * r, h * 0.77)
                ridge = (px + 0.48 * r * ux, py + 0.48 * r * uy, h)
                k = m.rng.uniform(0.042, 0.076)
                left = (ridge[0] - uy * k, ridge[1] + ux * k, h * 0.67)
                right = (ridge[0] + uy * k, ridge[1] - ux * k, h * 0.67)
                m.mesh(
                    "Bromeliad blade",
                    [root, left, ridge, right, tip],
                    [(0, 1, 2), (0, 2, 3), (1, 4, 2), (2, 4, 3), (0, 3, 4, 1)],
                    "moss",
                )
