"""Tree-fern pinnae and fractured sedimentary shelves for the forest landmark kit."""

from math import cos, pi, sin, tau
from mathutils import Vector


def fern(mesh, rng):
    crown = Vector((0.08, -0.05, 1.16))
    mesh.post((0, 0, -0.10), crown, 0.13, 0.085, "timber", sides=12, segments=5, crook=0.04, rng=rng)
    for index in range(9):
        a = tau * index / 9 + rng.uniform(-0.11, 0.11)
        length = rng.uniform(1.15, 1.52)
        axis = Vector((cos(a), sin(a), 0))
        side = Vector((-sin(a), cos(a), 0))

        def frond(t):
            return crown + axis * (length * t) + Vector((0, 0, 0.50 * sin(pi * t) - 0.24 * t))

        spine = [[frond(j / 6) + side * (0.019 * cos(k * tau / 4)) +
                  Vector((0, 0, 0.012 * sin(k * tau / 4))) for k in range(4)] for j in range(7)]
        mesh.tube(spine, "thatch")
        for n in range(1, 8):
            t = n / 8.7
            reach = 0.32 * sin(pi * (0.09 + t * 0.88)) * (1.18 - 0.33 * t)
            for sign in (-1, 1):
                anchor = frond(t + (0.011 if sign > 0 else 0))
                rings = []
                for f, width in ((0, 0.013), (0.28, 0.062), (0.68, 0.042), (1, 0.005)):
                    mid = anchor + sign * side * reach * f + axis * (0.17 * f**1.5)
                    mid.z -= 0.095 * f**2
                    rings.append([mid - axis * width, mid + Vector((0, 0, width * 0.28)),
                                  mid + axis * width, mid - Vector((0, 0, width * 0.13))])
                mesh.tube(rings, "stone")


def strata(mesh, rng):
    """Sharp fractured sedimentary sandstone & basalt stepped shelves with talus blocks."""
    outcrops = (
        (0.0, 0.0, 1.06, 0.14),
        (0.88, 0.34, 0.56, 0.58),
        (-0.68, -0.42, 0.52, 0.28),
        (0.32, -0.58, 0.36, -0.42),
    )
    for cx, cy, scale, heading in outcrops:
        # Irregular angular 11-sided rock slab perimeter (sharp broken stone edges, not smooth ovals!)
        edges = [rng.uniform(0.76, 1.18) for _ in range(11)]
        profile = [
            (-0.16, 0.94), (0.04, 1.04), (0.19, 1.01), (0.22, 0.84),
            (0.26, 0.98), (0.43, 0.94), (0.47, 0.78), (0.51, 0.90),
            (0.66, 0.84), (0.71, 0.72), (0.82, 0.62), (0.86, 0.34),
        ]
        rings = []
        for l_idx, (height, breadth) in enumerate(profile):
            # Offset each sedimentary shelf slightly along bedding dip!
            shelf_shift = ((l_idx // 3) % 2 - 0.5) * 0.08
            ring = []
            for k, edge in enumerate(edges):
                a = tau * k / len(edges)
                notch = 0.88 if (k + l_idx // 3) % 4 == 0 else 1.0
                x = (1.36 * edge * notch * cos(a) + shelf_shift)
                y = (0.72 * edge * notch * sin(a))
                dx = cos(heading) * x - sin(heading) * y
                dy = sin(heading) * x + cos(heading) * y
                ring.append((
                    cx + scale * (dx * breadth + height * 0.14),
                    cy + scale * dy * breadth,
                    scale * (height + 0.09 * x + 0.035 * sin(a * 5.0 + l_idx)),
                ))
            rings.append(ring)
        mesh.tube(rings, "stone")
