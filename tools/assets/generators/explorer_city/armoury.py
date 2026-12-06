"""Ancestral armoury: a masonry hall showing bone and osteoderm armour and the guardian headdress."""

from math import cos, sin, tau

from mathutils import Vector

FEATHERS = ("madder", "ochre", "teal", "indigo")
# Cuirass silhouette (height above the hip ring, radius): flared hips, waist, broad chest.
CUIRASS = ((0, 0.215), (0.10, 0.20), (0.26, 0.19), (0.42, 0.225), (0.54, 0.235), (0.62, 0.20), (0.67, 0.10), (0.70, 0.07))
HELMET = ((0, 0.135), (0.03, 0.15), (0.12, 0.145), (0.20, 0.11), (0.25, 0.05), (0.26, 0.008))
# A hexagonal scute in units of its size; the keel runs along its long axis.
SCUTE = ((0, -0.5), (0.42, -0.22), (0.42, 0.24), (0, 0.55), (-0.42, 0.24), (-0.42, -0.22))
HIP = 0.98
FRONT, BACK = -0.85, 1.45
EAVE_FRONT, EAVE_BACK = -1.70, 2.26
RIDGE_Y, RIDGE_Z, EAVE_Z = 0.30, 4.15, 2.98


def radius_at(profile, h):
    for (h0, r0), (h1, r1) in zip(profile, profile[1:]):
        if h0 <= h <= h1:
            return r0 + (r1 - r0) * (h - h0) / (h1 - h0)
    return profile[-1][1]


def pier(b, x, y, top):
    # Dry-laid courses with alternating set-backs read as heavy masonry at street distance.
    if not b.middle:
        b.box((x, y, 0.24 + (top - 0.24) / 2), (0.62, 0.62, top - 0.24), "stone", taper_top=0.94)
        return
    courses = 5
    h = (top - 0.24) / courses
    for i in range(courses):
        s = 0.64 if i % 2 else 0.58
        b.stone_block((x, y, 0.24 + h * (i + 0.5)), (s, s, h * 1.03), b.rng)


def wall(b, x0, x1, y, courses):
    # Running bond: odd courses shift half a block so no joint runs straight up.
    n = 6
    w = (x1 - x0) / n
    for k in range(courses):
        z = 0.24 + 0.36 * (k + 0.5)
        offset = 0.5 * w * (k % 2)
        for i in range(n + (k % 2)):
            a = max(x0, x0 - offset + i * w)
            c = min(x1, x0 - offset + (i + 1) * w)
            b.stone_block(((a + c) / 2, y, z), (c - a - 0.02, 0.42, 0.37), b.rng)


def slate_courses(b, eave):
    # Three overlapping slabs per slope give the heavy roof stepped shadow lines.
    rise = Vector((RIDGE_Y - eave, RIDGE_Z - EAVE_Z))
    up = Vector((-rise.y, rise.x)).normalized()
    if up.y < 0:
        up = -up
    for k in range(3):
        a = Vector((eave, EAVE_Z)) + rise * max(0.0, k / 3 - 0.06)
        c = Vector((eave, EAVE_Z)) + rise * ((k + 1) / 3)
        lip = up * (0.17 if k < 2 else 0.12)
        b.prism_x([tuple(a), tuple(c), tuple(c + up * 0.12), tuple(a + lip)], -3.22, 3.22, "slate")


def roof(b):
    """A heavy slate gable with an osteoderm crest along its ridge."""
    for eave in (EAVE_FRONT, EAVE_BACK):
        slate_courses(b, eave)
    b.beam((-3.26, RIDGE_Y, RIDGE_Z + 0.13), (3.26, RIDGE_Y, RIDGE_Z + 0.13), 0.10)
    count = (9, 7, 4)[b.lod]
    for i in range(count):
        x = -2.70 + 5.40 * i / (count - 1)
        z = RIDGE_Z + 0.16
        h = 0.42 if i % 2 else 0.32
        b.prism([(x - 0.17, z), (x + 0.17, z), (x + 0.05, z + h), (x - 0.03, z + h + 0.02)], RIDGE_Y - 0.06, RIDGE_Y + 0.06, "bone")
    for x in (-3.17, 3.17):
        gable_horns(b, x)


def gable_horns(b, x):
    # Crossed bone tusks finish each gable end above the ridge.
    for s in (-1, 1):
        b.path(
            [(x, RIDGE_Y - s * 0.55, RIDGE_Z - 0.32), (x, RIDGE_Y - s * 0.20, RIDGE_Z + 0.12),
             (x, RIDGE_Y + s * 0.18, RIDGE_Z + 0.54), (x, RIDGE_Y + s * 0.34, RIDGE_Z + 0.72)],
            [0.075, 0.07, 0.05, 0.018],
            "bone",
        )


def hall(b):
    """Plinth, four masonry piers, back wall and heavy timber lintels."""
    b.box((0, 0.30, 0.12), (6.40, 3.10, 0.24), "stone")
    b.box((0, FRONT - 0.72, 0.07), (2.60, 0.40, 0.14), "stone")
    for x in (-2.80, 2.80):
        for y in (FRONT, BACK):
            pier(b, x, y, 3.0)
    if b.close:
        wall(b, -2.48, 2.48, BACK, 3)
    else:
        b.box((0, BACK, 0.78), (4.96, 0.42, 1.08), "stone")
    b.box((0, BACK + 0.02, 2.16), (5.0, 0.14, 1.68), "planks")
    for y in (FRONT, BACK):
        b.beam((-3.20, y, 3.10), (3.20, y, 3.10), 0.16)
    for x in (-2.80, 2.80):
        b.beam((x, FRONT - 0.80, 3.04), (x, BACK + 0.80, 3.04), 0.11)
    roof(b)


def cuirass(b, x, y, under, ribs):
    b.turned(x, y, HIP, b.outline(CUIRASS), under, 12, 0.72)
    count = (5, 4, 2)[b.lod] if ribs else 0
    for i in range(count):
        h = 0.12 + 0.42 * i / (count - 1)
        r = radius_at(CUIRASS, h + 0.025) + 0.012
        b.turned(x, y, HIP + h, [(0, r), (0.05, r)], ribs, 12, 0.73)


def pauldrons(b, x, y, material):
    for s in (-1, 1):
        profile = b.outline([(0, 0.13), (0.06, 0.125), (0.12, 0.075), (0.15, 0.02)])
        b.turned(x + s * 0.25, y, 1.53, profile, material, 10, 0.9)


def helmet(b, x, y, z, crest):
    b.turned(x, y, z, b.outline(HELMET), "bone", 12)
    if b.middle:
        b.turned(x, y, z + 0.055, [(0, 0.153), (0.035, 0.153)], "pitch", 12)
    for i in range(crest):
        yy = y - 0.12 + 0.12 * i
        b.prism_x([(yy - 0.05, z + 0.20), (yy + 0.05, z + 0.20), (yy + 0.01, z + 0.38), (yy - 0.03, z + 0.36)], x - 0.02, x + 0.02, "bone")


def tassets(b, x, y, material):
    b.turned(x, y, 0.55, [(0, 0.27), (0.20, 0.24), (0.45, 0.21)], material, 12, 0.74)


def bone_armour(b, x, y):
    """Ancestral Bone Armor: bone ribs over a leather cuirass, pauldrons and a visored helmet."""
    b.stand(x, y, 1.72)
    cuirass(b, x, y, "leather", "bone")
    pauldrons(b, x, y, "bone")
    tassets(b, x, y, "leather")
    helmet(b, x, y, 1.70, 0)


def osteoderm(b, x, y, z, s, material="bone"):
    # A hexagonal scute with a raised keel, the raw plate of the Colossus armour.
    b.prism([(x + s * u, z + s * v) for u, v in SCUTE], y - 0.02, y + 0.02, material)
    if b.close:
        b.prism([(x - 0.05 * s, z - 0.34 * s), (x + 0.05 * s, z - 0.34 * s), (x + 0.03 * s, z + 0.38 * s),
                 (x - 0.03 * s, z + 0.38 * s)], y - 0.055, y - 0.015, material)


def colossus_armour(b, x, y):
    """Colossus Armor: keeled osteoderms over a dark cuirass and a crested helm."""
    b.stand(x, y, 1.72)
    cuirass(b, x, y, "slate", None)
    pauldrons(b, x, y, "bone")
    rows = ((1.18, (-0.10, 0.10)), (1.36, (-0.15, 0, 0.15)), (1.52, (-0.12, 0.12)))
    for z, offsets in rows[: 3 if b.middle else 2]:
        r = radius_at(CUIRASS, z - HIP) * 0.72
        for dx in offsets:
            osteoderm(b, x + dx, y - r - 0.02, z, 0.15)
    tassets(b, x, y, "slate")
    helmet(b, x, y, 1.70, 3 if b.middle else 2)


def feather(b, base, direction, length, width, material, steps):
    # A tapering plume with a raised spine and a gentle backward curl.
    d = Vector(direction).normalized()
    side = d.cross(Vector((0, 1, 0))).normalized()
    normal = side.cross(d).normalized()
    rings = []
    for t, w in steps:
        c = base + d * length * t + normal * (0.08 * length * t * t)
        rings.append([c + side * width * w, c + normal * (width * w * 0.25 + 0.006), c - side * width * w, c - normal * 0.01])
    b.tube(rings, material)


def headdress(b, x, y, z):
    """The guardian headdress: a fan of dyed plumes on a bone circlet, raised on a stone pedestal."""
    pedestal = [(0, 0.27), (0.10, 0.27), (0.16, 0.18), (z - 0.12, 0.15), (z - 0.04, 0.22), (z, 0.22)]
    b.turned(x, y, 0, pedestal, "stone", 8)
    b.turned(x, y, z, b.outline([(0, 0.06), (0.05, 0.08), (0.14, 0.105), (0.25, 0.10), (0.33, 0.06), (0.36, 0.008)]), "timber", 10, 0.9)
    b.turned(x, y, z + 0.16, [(0, 0.118), (0.08, 0.118)], "bone", 12, 0.92)
    count = (11, 9, 7)[b.lod]
    steps = ((0, 0.15), (0.2, 0.8), (0.55, 1.0), (0.85, 0.7), (1, 0.06)) if b.middle else ((0, 0.3), (0.5, 1.0), (1, 0.06))
    for i in range(count):
        a = -1.25 + 2.5 * i / (count - 1)
        length = 0.66 - 0.24 * abs(a) / 1.25
        base = Vector((x + 0.10 * sin(a), y + 0.04, z + 0.22 + 0.06 * cos(a)))
        feather(b, base, (sin(a), 0.25, cos(a)), length, 0.055, FEATHERS[i % len(FEATHERS)], steps)


def shield(b, x, y, z, r):
    sides = (14, 10, 8)[b.lod]
    b.post((x, y + 0.03, z), (x, y - 0.03, z), r, r * 0.98, "leather", sides=sides, segments=1)
    b.post((x, y - 0.03, z), (x, y - 0.10, z), r * 0.26, r * 0.15, "bone", sides=sides - 4, segments=1)
    count = (6, 4, 0)[b.lod]
    for i in range(count):
        a = tau * (i + 0.5) / count
        osteoderm(b, x + 0.70 * r * cos(a), y - 0.05, z + 0.70 * r * sin(a), 0.14)


def plate_rack(b, x, y, w):
    """A wall rack of keeled osteoderm plates sorted by size."""
    b.board(x, y, 1.28, w, 1.02, "leather")
    cols = (7, 5, 3)[b.lod]
    for row, (z, s) in enumerate(((0.98, 0.22), (1.30, 0.20), (1.60, 0.18))):
        for c in range(cols if row < 2 or b.middle else 0):
            px = x - w * 0.42 + w * 0.84 * c / (cols - 1)
            osteoderm(b, px, y - 0.075, z, s)


def armory(b):
    hall(b)
    plate_rack(b, 0, BACK - 0.30, 3.40)
    bone_armour(b, -2.0, -0.42)
    colossus_armour(b, 2.05, -0.40)
    headdress(b, -0.70, -0.30, 1.18)
    b.table(0.72, -0.78, 1.55, 0.70, 0.94, "slate")
    helmet(b, 1.05, -0.80, 0.95, 0)
    for x in (-2.80, 2.80):
        shield(b, x, FRONT - 0.36, 1.86, 0.40)
    if b.middle:
        b.lantern(-1.35, FRONT, 2.39)
        b.lantern(1.35, FRONT, 2.39)
