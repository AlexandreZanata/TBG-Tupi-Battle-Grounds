"""Sparse canopy silhouettes for cecropia and Paraná pine, built from branch whorls."""

from math import cos, pi, sin, tau
from mathutils import Vector


def _disk(mesh, rings, band):
    mesh.tube(rings, band)


def pioneer(mesh, rng):
    """Candelabra branches carry lobed, palmate leaf fans clear of the inner crown."""
    joints = [Vector(p) for p in ((0, 0, -0.12), (0.10, 0.15, 2.8), (0.38, 0.05, 4.6))]
    for i in range(2):
        mesh.post(joints[i], joints[i + 1], (0.24, 0.19)[i], (0.19, 0.14)[i], "timber", 9, 4,
                  crook=0.12, rng=rng)
    for k in range(6):
        a = k * tau / 6 + rng.uniform(-0.27, 0.27)
        mesh.post((cos(a) * 0.75, sin(a) * 0.75, -0.03), (0.05, 0.06, 0.70),
                  0.06, 0.12, "timber", 6, 3, crook=0.09, rng=rng)
    for limb in range(6):
        a = tau * limb / 6 + rng.uniform(-0.20, 0.20)
        radial = Vector((cos(a), sin(a), 0))
        reach = 0.6 + limb % 3 * 0.57 + rng.uniform(0.05, 0.50)
        elbow = joints[2] + radial * reach * 0.66
        elbow.z += 0.64 + (limb % 2) * 0.25
        end = elbow + radial * reach * 0.58
        end.z += 0.8 + (2 - limb % 3) * 0.48
        mesh.post(joints[1] if limb % 2 else joints[2], elbow, 0.13, 0.085,
                  "timber", 7, 3, crook=0.10, rng=rng)
        mesh.post(elbow, end, 0.084, 0.04, "timber", 7, 3, crook=0.16, rng=rng)
        for n in range(8):
            b = tau * n / 8 + rng.uniform(-0.16, 0.16)
            ray = Vector((cos(b), sin(b), 0))
            origin = end + ray * rng.uniform(0.35, 0.58)
            origin.z += rng.uniform(0.02, 0.52)
            mesh.post(end, origin, 0.022, 0.014, "thatch", sides=4, segments=2)
            length = rng.uniform(0.72, 1.12)
            # Closed three-ring leaf with shallow lobes between seven long fingers.
            rings = []
            for scale, dz in ((0.09, -0.023), (1.0, 0.0), (0.13, 0.048)):
                ring = []
                for j in range(14):
                    angle = b + (j / 14) * tau
                    spread = length * (1.0 if j % 2 else 0.32) * scale
                    alignment = cos(angle - b)
                    offset = Vector((cos(angle) * spread, sin(angle) * spread,
                                     dz - spread * 0.34 + alignment * spread * 0.06))
                    ring.append(origin + offset)
                rings.append(ring)
            _disk(mesh, rings, "stone")


def conifer(mesh, rng):
    """A broad, raised crown on sweeping whorls of outward-then-upturned branches."""
    root = Vector((0, 0, -0.18))
    top = Vector((0.18, -0.12, 9.1))
    mesh.post(root, top, 0.35, 0.10, "timber", 11, 6, crook=0.16, rng=rng)
    for level, (z, span, limbs) in enumerate(((5.4, 2.70, 5), (7.0, 2.48, 7), (8.20, 1.65, 6))):
        for j in range(limbs):
            a = tau * (j / limbs + level * 0.23) + rng.uniform(-0.11, 0.11)
            ray = Vector((cos(a), sin(a), 0))
            side = Vector((-sin(a), cos(a), 0))
            base = Vector((0.1, -0.08, z + rng.uniform(-0.18, 0.18)))
            reach = span * rng.uniform(0.77, 1.11)
            elbow = base + ray * (reach * 0.72) - Vector((0, 0, 0.32))
            tip = elbow + ray * (reach * 0.28) + Vector((0, 0, 0.82))
            mesh.post(base, elbow, 0.11, 0.06, "timber", 7, 3, crook=0.08, rng=rng)
            mesh.post(elbow, tip, 0.06, 0.035, "timber", 6, 2)
            # Feathered tips interrupt the skyline at multiple heights.
            for spray in range(5):
                anchor = elbow.lerp(tip, spray / 5)
                breadth = (1.04 - 0.12 * spray) * rng.uniform(0.82, 1.1)
                rings = []
                for f, width in ((0, 0.07), (0.34, 1.0), (0.68, 0.74), (1, 0.06)):
                    mid = anchor + ray * (0.14 + f * 1.22)
                    mid.z += sin(f * pi) * 0.15 + f * 0.29
                    ring = [mid + side * width * breadth,
                            mid + Vector((0, 0, width * 0.21)),
                            mid - side * width * breadth,
                            mid - Vector((0, 0, width * 0.16))]
                    rings.append(ring)
                _disk(mesh, rings, "stone")
