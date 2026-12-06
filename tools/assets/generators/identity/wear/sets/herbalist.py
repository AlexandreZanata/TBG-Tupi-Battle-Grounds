"""The Herbalist set (ADR-0056): a long sage wool coat with toggles and turned cuffs, a belt of stoppered
bamboo containers, clustered medicine pouches, a wicker basket pack bristling with herbs and a cord of
handmade charms. Reads as long and green-grey at gameplay distance."""

from math import pi

import numpy as np
from mathutils import Vector

from .. import shapes
from ..kit import layers, plates, surface, trim, upper
from . import common

SAGE = (0.55, 0.55, 0.42)
DARK_SAGE = (0.33, 0.35, 0.26)
LEATHER = (0.46, 0.34, 0.22)
DARK_LEATHER = (0.28, 0.20, 0.13)
BAMBOO = (0.66, 0.58, 0.36)
CORK = (0.52, 0.40, 0.28)
WICKER = (0.62, 0.50, 0.30)
CORD = (0.74, 0.66, 0.50)
HERB = (0.36, 0.44, 0.22)

COAT_EASE = common.ramp((0.42, 0.050), (0.60, 0.036), (0.80, 0.026), (0.90, 0.020), (0.94, layers.CHEST_BELT),
                        (1.085, layers.CHEST_BELT), (1.12, 0.020), (1.38, 0.018), (1.46, 0.014), (1.56, 0.014))
SLEEVE_EASE = common.ramp((0.0, 0.008), (0.25, 0.014), (0.6, 0.020), (1.0, 0.024))
CUFF_EASE = common.ramp((0.0, 0.030), (1.0, 0.033))
COLLAR_EASE = common.ramp((1.38, 0.024), (1.50, 0.034), (1.62, 0.042))


HANG = 0.90   # the coat falls from the seat down


def _skirt_closing(z):
    """Below the crotch a skirt bridges the gap between the legs instead of folding into it."""
    return 2 if z > 0.86 else 4


def _coat_folds(grid):
    from .. import garments
    heights = grid[:, :, 2].mean(axis=1)
    amplitude = np.interp(heights, (0.42, 0.80, 0.94), (0.010, 0.004, 0.0))
    return garments.ripple(grid, np.broadcast_to(amplitude[:, None], grid.shape[:2]), 7, 0.4, 1.1)


def coat(m, body, item):
    lod0 = m.lod == 0
    wool = m.part("coat", "canvas", (1.15, 1.20), dye=True, base=SAGE, seams=(0.20, 0.80), cross_seams=(0.42,),
                  hems=(("v0", 0.025),), grime=(("v0", 0.12),),
                  patches=((0.38, 0.16, 0.47, 0.27, DARK_SAGE, "cloth"), (0.53, 0.16, 0.62, 0.27, DARK_SAGE, "cloth")),
                  lacing=())
    grid = common.torso_shell(m, body, wool, 0.42, upper.neckline(), COAT_EASE, lod0, (28, 32), (10, 14), 0.003,
                              _coat_folds, closing=_skirt_closing, hang=HANG)
    common.sleeves(m, body, wool if not lod0 else wool, 0.50, SLEEVE_EASE, lod0, (11, 14), (4, 8))
    trim_part = m.part("facing", "canvas", (0.45, 0.10), base=DARK_SAGE, hems=(("v0", 0.01), ("v1", 0.01)))
    for side in common.SIDES:
        upper.sleeve(m, body, side, trim_part, 0.44, 0.52, lambda s, a: CUFF_EASE(s), 2, 14 if lod0 else 8, 0.003)
    top = upper.neckline(upper.NECK_FRONT + 0.02, upper.NECK_SIDE + 0.03, upper.NECK_BACK + 0.035)
    common.torso_shell(m, body, trim_part, upper.neckline(1.40, 1.50, 1.53), top, COLLAR_EASE, lod0, (3, 32), (2, 14),
                       0.004)
    if lod0:
        toggle = m.part("toggle", "wood", (0.04, 0.03), base=(0.42, 0.30, 0.18))
        for z in (1.36, 1.24, 1.12, 0.98, 0.86):
            points, normals = common.row_arc(grid, z, 2 * pi - 0.05, 2 * pi + 0.05, 0.003)
            if not points:
                continue
            centre, normal = points[len(points) // 2], normals[len(points) // 2]
            shapes.lathe(m, centre - Vector((0.012, 0, 0)), (1, 0, 0), normal,
                         [(0.0, 0.0), (0.004, 0.002), (0.0055, 0.012), (0.004, 0.022), (0.0, 0.024)], 6, toggle,
                         m.island())


def _container(m, centre, normal, height, radius, wood, cork, lod0, island):
    """A stoppered bamboo container standing on a belt (rigid)."""
    segments = 7 if lod0 else 5
    base = centre - Vector((0, 0, height * 0.55))
    shapes.lathe(m, base, (0, 0, 1), normal, [(0.0, 0.0), (radius * 0.95, 0.0), (radius, height * 0.1),
                                              (radius * 1.06, height * 0.5), (radius, height * 0.9),
                                              (radius * 0.9, height)], segments, wood, island)
    if lod0:
        shapes.lathe(m, base + Vector((0, 0, height * 0.98)), (0, 0, 1), normal,
                     [(radius * 0.72, 0.0), (radius * 0.80, height * 0.12), (radius * 0.6, height * 0.2),
                      (0.0, height * 0.21)], segments, cork, island)


def belt(m, body, item):
    lod0 = m.lod == 0
    band = m.part("belt", "leather", (1.0, 0.06), dye=True, base=LEATHER, oil=0.4, stitch=("v0", "v1"),
                  edge=DARK_LEATHER)
    grid = common.belt_band(m, body, band, lod0)
    wood = m.part("bamboo", "wood", (0.08, 0.10), base=BAMBOO)
    cork = m.part("cork", "flat", (0.03, 0.03), base=CORK, rough=0.9)
    loop = m.part("loop", "leather", (0.02, 0.10), base=DARK_LEATHER, oil=0.5)
    angles = [plates.FRONT + 0.55, plates.FRONT + 0.85, plates.FRONT + 1.15, plates.FRONT - 0.6, plates.FRONT - 0.95]
    sizes = [(0.085, 0.017), (0.10, 0.019), (0.075, 0.015), (0.09, 0.018), (0.07, 0.016)]
    for angle, (height, radius) in zip(angles[:4] if lod0 else angles[:3], sizes):
        point, normal = common.hip_spot(grid, 1.0, angle)
        island = m.island()
        centre = point + normal * (radius + 0.011) - Vector((0, 0, 0.012))
        _container(m, centre, normal, height, radius, wood, cork, lod0, island)
        if lod0:
            ring = [centre + Vector((radius * 1.12 * np.cos(a), radius * 1.12 * np.sin(a), 0.0)) for a in
                    np.linspace(0, 2 * pi, 9)[:-1]]
            trim.band(m, ring, 0.012, 0.002, loop, island)
    metal = m.part("buckle", "bronze", (0.04, 0.04))
    point, normal = common.hip_spot(grid, 1.011, plates.FRONT)
    if lod0:
        trim.buckle(m, point + normal * 0.005, normal, Vector((0, 0, 1)), (0.05, 0.045), metal, m.island())


def pouches(m, body, item):
    lod0 = m.lod == 0
    strap = m.part("strap", "leather", (0.03, 0.3), base=DARK_LEATHER, oil=0.4)
    grid = common.hanger(m, body, strap, lod0)
    cloth = m.part("pouch", "linen", (0.30, 0.18), dye=True, base=(0.72, 0.66, 0.52), grime=(("v0", 0.05),))
    leather = m.part("flap", "leather", (0.12, 0.08), base=LEATHER, edge=DARK_LEATHER, stitch=("u0", "u1"))
    cord = m.part("cord", "cord", (0.02, 0.2), base=CORD)
    spots = [(plates.LEFT - 0.25, (0.10, 0.045, 0.11), 0.0), (plates.LEFT + 0.12, (0.075, 0.04, 0.09), -0.02),
             (plates.LEFT + 0.45, (0.06, 0.035, 0.075), 0.005)]
    for angle, size, drop in spots if lod0 else spots[:2]:
        point, normal = common.hip_spot(grid, 0.955, angle)
        island = common.pouch(m, body, point + Vector((0, 0, drop)), normal, size, cloth, leather, lod0)
        if lod0:
            neck = point + normal * (size[1] * 0.5 + 0.006) + Vector((0, 0, drop - size[2] * 0.02))
            ring = [neck + Vector((size[0] * 0.42 * np.cos(a), 0, 0)) + normal * (size[1] * 0.42 * np.sin(a))
                    for a in np.linspace(0, 2 * pi, 9)[:-1]]
            trim.loop(m, ring, trim.circle(3, 0.002), cord, island, normals=[Vector((0, 0, 1))] * len(ring))
    if lod0:
        herbs = m.part("herbs", "fringe", (0.06, 0.10), alpha=True, base=HERB, strands=10, solid=0.25)
        point, normal = common.hip_spot(grid, 0.955, plates.LEFT + 0.75)
        island = m.island()
        side = Vector((0, 0, 1)).cross(normal).normalized()
        bundle = np.array([[tuple(point + normal * 0.012 + side * u * 0.03 + Vector((0, 0, -0.11 * t)) + normal * 0.004 * t)
                            for u in (-1.0, 0.0, 1.0)] for t in (0.0, 0.5, 1.0)])
        shapes.slab(m, bundle, herbs, 0.002, island)
        trim.band(m, [point + normal * 0.012 + Vector((0.016 * np.cos(a), 0, 0)) + normal * 0.004 * np.sin(a)
                      for a in np.linspace(0, 2 * pi, 7)[:-1]], 0.008, 0.002, cord, island)


def backpack(m, body, item):
    lod0 = m.lod == 0
    wicker = m.part("basket", "wicker", (0.85, 0.50), base=WICKER, pitch=0.014)
    rim = m.part("rim", "wood", (0.03, 0.9), base=(0.44, 0.32, 0.20))
    lid = m.part("lid", "leather", (0.40, 0.30), dye=True, base=LEATHER, edge=DARK_LEATHER, stitch=("u0", "u1"))
    strap = m.part("strap", "leather", (0.04, 0.30), dye=True, base=LEATHER, edge=DARK_LEATHER, stitch=("u0", "u1"))
    herbs = m.part("herbs", "fringe", (0.20, 0.16), alpha=True, base=HERB, strands=24, solid=0.2)
    island = m.island("spine_03")
    y0 = max(common.back_point(body, z).y for z in (1.08, 1.25, 1.42))
    centre = Vector((0.0, y0 + BASKET_DEPTH * 0.138 + 0.034, 1.06))
    start = len(m.points)
    segments = 14 if lod0 else 8
    profile = [(0.0, 0.0), (0.105, 0.0), (0.118, 0.03), (0.128, 0.20), (0.135, 0.36), (0.138, 0.40)]
    if lod0:
        profile.append((0.0, 0.40))
    rings = shapes.lathe(m, centre, (0, 0, 1), (0, -1, 0), profile, segments, wicker, island)
    if lod0:
        for k in (0, 2, 4):
            ring = [Vector(m.points[i]) for i in rings[k][1]]
            trim.band(m, ring, 0.010, 0.004, rim, island, 0.001)
    _squash(m, start, centre.y, BASKET_DEPTH)
    top = centre + Vector((0, 0, 0.40))
    flap = np.array([[tuple(top + Vector((u * 0.13, v * 0.10 - 0.01, 0.012 - 0.01 * v * v - 0.004 * u * u)))
                      for u in np.linspace(-1, 1, 4 if lod0 else 2)] for v in np.linspace(-1, 1, 3 if lod0 else 2)])
    shapes.slab(m, flap, lid, 0.004, island)
    bunches = ((-0.07, 0.01, 0.14), (0.055, 0.035, 0.17), (0.0, 0.06, 0.11)) if lod0 else ((0.0, 0.03, 0.15),)
    for x, y, height in bunches:
        for across in ((1.0, 0.0), (0.0, 1.0)) if lod0 else ((1.0, 0.0),):
            card = np.array([[tuple(top + Vector((x + u * 0.04 * across[0], y + u * 0.035 * across[1],
                                                   0.02 + t * height * (1.0 - 0.15 * across[1]))))
                              for u in (-1.0, 1.0)] for t in (0.0, 1.0)])
            shapes.slab(m, card, herbs, 0.002, island)
    common.pack_straps(m, body, strap, lod0, top_z=1.42, bottom_z=1.10)


BASKET_DEPTH = 0.72   # the basket is an oval, flatter against the back


def _squash(m, start, y, factor):
    """Scale the points added since `start` toward the plane y = `y` (front to back)."""
    for i in range(start, len(m.points)):
        point = m.points[i]
        m.points[i] = type(point)((point[0], y + (point[1] - y) * factor, point[2]))


def charms(m, body, item):
    lod0 = m.lod == 0
    cord = m.part("cord", "cord", (0.02, 0.5), dye=True, base=(0.86, 0.82, 0.72))
    wood = m.part("disc", "wood", (0.04, 0.04), base=(0.48, 0.34, 0.20))
    seed = m.part("seed", "shell", (0.03, 0.03), base=(0.74, 0.62, 0.42))
    path, normals = necklace(body, lod0, 1.39, 0.026, back_z=1.50, side_z=1.475, samples=30 if lod0 else 10)
    trim.loop(m, path, trim.circle(4 if lod0 else 3, 0.0022), cord, normals=normals)
    front = trim.front_index(path)
    hangs = [(-3, 0.035, "seed"), (-1, 0.05, "disc"), (0, 0.065, "disc"), (1, 0.05, "seed"), (3, 0.03, "seed")]
    chest = body.region("spine_03", "spine_02", "clavicle_l", "clavicle_r")
    for offset, drop, kind in hangs if lod0 else hangs[1:3]:
        k = (front + offset * (2 if lod0 else 3)) % len(path)
        start, normal = path[k], normals[k]
        hit = body.cast(Vector((start.x, 0.0, start.z - drop)), (0, -1, 0), chest)
        end = (hit[1] + Vector((0, -0.036, 0))) if hit else start + Vector((0, 0, -drop))
        normal = (end - Vector((start.x, 0.0, end.z))).normalized()
        if lod0:
            trim.cord(m, [start, end + Vector((0, 0, 0.002))], 0.0012, cord, sides=3)
        island = m.island()
        side = Vector((0, 0, 1)).cross(normal).normalized()
        if kind == "disc":
            shapes.lathe(m, end - normal * 0.003 + Vector((0, 0, -0.014)), normal, (0, 0, 1),
                         [(0.0, 0.0), (0.013, 0.0), (0.014, 0.003), (0.011, 0.005), (0.0, 0.005)],
                         10 if lod0 else 6, wood, island)
        else:
            shapes.blob(m, end + Vector((0, 0, -0.008)), (side * 0.006, normal * 0.005, Vector((0, 0, 0.009))), seed,
                        island, rows=4, cols=6 if lod0 else 4)


def necklace(body, lod0, front_z, ease=0.022, back_z=1.53, side_z=1.49, samples=30):
    """A closed cord path around the neck base, dipping to `front_z` at the sternum, and its normals."""
    tree = body.region("spine_03", "neck", "clavicle_l", "clavicle_r", "spine_02")
    controls = []
    for angle in np.linspace(0, 2 * pi, 13):
        front = (1 - np.cos(angle)) / 2      # 0 at the back (angle 0), 1 at the front
        z = back_z + (side_z - back_z) * min(front * 2, 1) + (front_z - side_z) * max(front * 2 - 1, 0) ** 1.6
        controls.append(Vector((0.085 * np.sin(angle), 0.06 * np.cos(angle) - 0.005, z)))
    points, normals = surface.follow(body, controls, ease, samples, tree, passes=6)
    return points[:-1], normals[:-1]


DESIGNS = {"herbalist_coat": coat, "herbalist_pouches": pouches, "herbalist_belt": belt,
           "herbalist_backpack": backpack, "herbalist_charms": charms}
