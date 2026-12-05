"""The Explorer set (ADR-0048): light homespun linen and soft tanned leather, rope ties, puttee wraps, one
small pouch and a framed pack. Reads as pale and loose at gameplay distance."""

import numpy as np
from mathutils import Vector

from .. import garments, shapes
from ..kit import hands, layers, lower, path, surface, trim, upper

LINEN = (0.82, 0.76, 0.64)
CANVAS = (0.58, 0.53, 0.42)
SOFT = (0.60, 0.45, 0.31)
BOOT = (0.34, 0.24, 0.16)
DARK_SOFT = (0.40, 0.29, 0.19)
SOLE = (0.24, 0.18, 0.13)
ROPE = (0.72, 0.62, 0.44)
WOOD = (0.50, 0.36, 0.22)

# Tunic: snug collar, loose chest, blousing above a rope tie at the natural waist, cinched through the
# belt zone (0.94-1.04 m, ART-017 layering) and an A-line skirt over the trousers.
TUNIC_EASE = path.ramp((0.815, 0.040), (0.90, 0.022), (0.94, layers.CHEST_BELT), (1.085, layers.CHEST_BELT),
                       (1.12, 0.022), (1.18, 0.018), (1.38, 0.016), (1.46, 0.010), (1.56, 0.007))
SLEEVE_EASE = path.ramp((0.0, 0.006), (0.22, 0.014), (0.75, 0.016), (1.0, 0.015))
TIE_Z = 1.065
# Trousers: at most 10 mm through the belt zone, 9 mm below 0.50 m (boots go over them).
HIP_EASE = path.ramp((0.78, 0.013), (0.86, 0.010), (0.94, layers.LEGS_BELT), (1.085, layers.LEGS_BELT))
LEG_EASE = path.ramp((0.30, 0.006), (0.36, 0.008), (0.50, 0.009), (0.58, 0.014), (0.74, 0.013), (0.80, 0.008),
                     (0.90, 0.004))
BOOT_EASE = path.ramp((0.006, 0.006), (0.06, 0.006), (0.11, 0.009), (0.16, 0.013), (0.36, 0.013))
PUTTEE_EASE = path.ramp((0.33, 0.019), (0.37, 0.017), (0.45, 0.015), (0.55, 0.013))
CUFF_EASE = path.ramp((0.0, 0.006), (1.0, 0.010))
BELT_Z = (0.985, 1.032)
BELT_EASE = layers.BELT


def _tunic_folds(grid):
    heights = grid[:, :, 2].mean(axis=1)
    skirt = np.interp(heights, (0.815, 0.95), (0.007, 0.0))
    blouse = np.interp(heights, (1.07, 1.10, 1.16), (0.0, 0.003, 0.0))
    amplitude = np.broadcast_to((skirt + blouse)[:, None], grid.shape[:2])
    return garments.ripple(grid, amplitude, 9, 0.6, 0.4)


def tunic(m, body, item):
    lod0 = m.lod == 0
    rows, cols = (28, 32) if lod0 else (9, 14)
    part = m.part("tunic", "linen", (1.05, 0.80), dye=True, base=LINEN, seams=(0.25, 0.75),
                  hems=(("v0", 0.016), ("v1", 0.010)), grime=(("v0", 0.08),), lacing=((0.5, 0.86, 0.995),))
    grid = upper.torso(m, body, part, upper.flat(0.815), upper.neckline(), lambda z, a: TUNIC_EASE(z),
                       rows, cols, 0.003, _tunic_folds if lod0 else None)
    sleeve = m.part("sleeve", "linen", (0.38, 0.42), dye=True, base=LINEN, seams=(0.0, 1.0),
                    hems=(("v1", 0.012),), grime=(("v1", 0.03),),
                    patches=((0.60, 0.74, 0.90, 0.985, DARK_SOFT, "leather"),))
    for side in ("l", "r"):
        upper.sleeve(m, body, side, sleeve, -0.07, upper.UPPER_ARM_END + 0.05, lambda s, a: SLEEVE_EASE(s),
                     12 if lod0 else 5, 16 if lod0 else 8, 0.003)
    rope = m.part("rope", "cord", (0.02, 0.25), base=ROPE)
    points, normals = trim.row_path(grid, TIE_Z, 0.0055)
    trim.loop(m, points, trim.circle(5 if lod0 else 3, 0.0045), rope, normals=normals)
    if lod0:
        front = trim.front_index(points, 0.4)
        trim.knot(m, points[front] + normals[front] * 0.004, normals[front], 0.010, rope)


def _leg_folds(grid):
    heights = grid[:, :, 2].mean(axis=1)
    bunch = np.interp(heights, (0.30, 0.36, 0.42, 0.50, 0.62), (0.0, 0.0035, 0.0015, 0.002, 0.0015))
    return garments.ripple(grid, np.broadcast_to(bunch[:, None], grid.shape[:2]), 3, 3.5, 0.9)


def trousers(m, body, item):
    lod0 = m.lod == 0
    seat = m.part("seat", "canvas", (1.0, 0.32), dye=True, base=CANVAS, seams=(0.0, 0.5),
                  hems=(("v1", 0.03),), grime=(("v0", 0.05),))
    leg = m.part("leg", "canvas", (0.52, 0.62), dye=True, base=CANVAS, seams=(0.25, 0.75),
                 hems=(("v0", 0.012),), grime=(("v0", 0.14),),
                 patches=((0.42, 0.33, 0.58, 0.45, (0.50, 0.45, 0.36), "cloth"),))
    lower.hips(m, body, seat, 0.78, lower.TROUSER_TOP, lambda z, a: HIP_EASE(z), 16 if lod0 else 5,
               32 if lod0 else 14, 0.003)
    for side in ("l", "r"):
        lower.leg(m, body, side, leg, 0.30, 0.90, lambda z, a: LEG_EASE(z), 16 if lod0 else 6, 16 if lod0 else 8,
                  0.003, _leg_folds if lod0 else None)


def _wraps(turns):
    """Puttee relief: a strip wound `turns` times up the shin, each turn overlapping the one below."""
    def folds(grid):
        rows, cols = grid.shape[:2]
        r = np.arange(rows)[:, None] / max(rows - 1, 1)
        c = np.arange(cols)[None, :] / cols
        phase = np.mod(r * turns + c, 1.0)
        lift = 0.0025 * phase
        centre = grid.mean(axis=1, keepdims=True)
        outward = grid - centre
        outward[..., 2] = 0
        outward /= np.maximum(np.linalg.norm(outward, axis=2, keepdims=True), 1e-9)
        return grid + outward * lift[..., None]
    return folds


def boots(m, body, item):
    lod0 = m.lod == 0
    shell = m.part("boot", "leather", (0.42, 0.40), base=BOOT, oil=0.45, stitch=("u0", "u1"), mottle=0.05,
                   grime=(("v0", 0.04),), edge=(0.55, 0.42, 0.30), hems=(("v1", 0.008),))
    wrap = m.part("puttee", "linen", (0.36, 0.24), dye=True, base=(0.70, 0.66, 0.56),
                  grime=(("v0", 0.05),), hems=(("v1", 0.006),))
    sole = m.part("sole", "leather", (0.30, 0.06), base=SOLE, oil=0.1, edge=(0.14, 0.10, 0.08))
    tie = m.part("tie", "cord", (0.02, 0.2), base=ROPE)
    for side in ("l", "r"):
        if not lod0:
            foot = lower.leg_grid(body, side, 0.006, 0.33, lambda z, a: BOOT_EASE(z), 4, 8, ("foot", "toe", "shin"), 2)
            calf = lower.leg_grid(body, side, 0.33, 0.548, lambda z, a: PUTTEE_EASE(z), 2, 8, ("shin",))
            grid = np.concatenate((foot, calf[1:]))
            lower.capped(m, grid, shell, bands=[(0, 3, shell), (3, 4, wrap)])
            lower.sole(m, grid, sole)
            continue
        grid = lower.boot(m, body, side, shell, 0.36, lambda z, a: BOOT_EASE(z), 11, 16)
        lower.sole(m, grid, sole)
        wraps = lower.leg(m, body, side, wrap, 0.33, 0.548, lambda z, a: PUTTEE_EASE(z), 8, 12, 0.003, _wraps(4.5),
                          names=("shin",))
        points, normals = trim.row_path(wraps, 0.53, 0.0025)
        trim.loop(m, points, trim.circle(3, 0.0025), tie, normals=normals)


def gloves(m, body, item):
    lod0 = m.lod == 0
    skin = m.part("glove", "leather", (0.24, 0.22), dye=True, base=(0.70, 0.56, 0.40), oil=0.15,
                  grime=(("v1", 0.05),))
    cuff = m.part("cuff", "leather", (0.24, 0.07), dye=True, base=SOFT, edge=DARK_SOFT, stitch=("v0", "v1"))
    strap = m.part("strap", "leather", (0.02, 0.2), base=DARK_SOFT, edge=SOLE)
    for side in ("l", "r"):
        hands.glove(m, body, side, skin, lod0)
        grid = hands.cuff(m, body, side, cuff, -0.05, 0.012, lambda s, a: CUFF_EASE(s), 3 if lod0 else 2,
                          12 if lod0 else 6)
        if lod0:
            trim.band(m, grid[1], 0.012, 0.0025, strap, lift=0.0005)


def _belt_ring(m, body, part, lod0, z=BELT_Z, ease=BELT_EASE, thickness=0.004):
    rows, cols = (3, 36) if lod0 else (2, 16)
    return upper.torso(m, body, part, upper.flat(z[0]), upper.flat(z[1]), lambda height, a: ease, rows, cols,
                       thickness)


def _pouch(m, body, centre, normal, size, part, flap_part, lod0, toggle_part=None):
    """A rigid belt pouch: a boxy body hanging from `centre` along `normal`, a flap and a toggle."""
    island = m.island()
    normal = Vector(normal).normalized()
    side = Vector((0, 0, 1)).cross(normal).normalized()
    width, depth, height = size
    middle = Vector(centre) + normal * (depth * 0.5 + 0.004) - Vector((0, 0, height * 0.45))
    shapes.blob(m, middle, (side * width / 2, normal * depth / 2, Vector((0, 0, height / 2))), part, island,
                rows=6 if lod0 else 4, cols=12 if lod0 else 6, power=3.0)
    flap = np.array([[tuple(middle + side * (u * width * 0.54) + normal * (depth * 0.52 * (1 - abs(u) ** 4) + 0.002)
                            + Vector((0, 0, height * (0.5 - v * 0.55))))
                      for u in np.linspace(-1, 1, 5 if lod0 else 3)] for v in np.linspace(0, 1, 4 if lod0 else 2)])
    shapes.slab(m, flap, flap_part, 0.003, island)
    if lod0 and toggle_part is not None:
        tip = middle + normal * (depth * 0.5 + 0.007) + Vector((0, 0, height * -0.05))
        shapes.lathe(m, tip - side * 0.012, side, normal, [(0.0, 0.0), (0.004, 0.002), (0.005, 0.012),
                                                          (0.004, 0.022), (0.0, 0.024)], 6, toggle_part, island)
    return island


def belt(m, body, item):
    lod0 = m.lod == 0
    band = m.part("belt", "leather", (1.0, 0.05), dye=True, base=SOFT, oil=0.3, stitch=("v0", "v1"),
                  edge=DARK_SOFT, stitch_inset=0.006)
    grid = _belt_ring(m, body, band, lod0)
    points, normals = trim.row_path(grid, sum(BELT_Z) / 2, 0.004)
    front = trim.front_index(points, -0.15)
    toggle = m.part("toggle", "wood", (0.05, 0.03), base=WOOD)
    island = m.island()
    centre, normal = points[front] + normals[front] * 0.006, normals[front]
    side = Vector((0, 0, 1)).cross(normal).normalized()
    shapes.lathe(m, centre - side * 0.03, side, normal, [(0.0, 0.0), (0.006, 0.003), (0.008, 0.03), (0.006, 0.057),
                                                         (0.0, 0.06)], 8 if lod0 else 5, toggle, island)
    pouch = m.part("pouch", "leather", (0.24, 0.14), dye=True, base=SOFT, edge=DARK_SOFT, stitch=("u0", "u1"))
    flap = m.part("flap", "leather", (0.10, 0.06), base=DARK_SOFT, edge=SOLE, stitch=("u0", "u1", "v1"))
    right = trim.front_index(points, -1.4)
    _pouch(m, body, points[right] + normals[right] * 0.004, normals[right], (0.095, 0.04, 0.10), pouch, flap, lod0,
           toggle)
    if lod0:
        tail = m.part("tail", "leather", (0.03, 0.12), base=SOFT, edge=DARK_SOFT)
        start = centre + side * 0.04
        hang = [start + normal * 0.002 * k + Vector((0, 0, -0.022 * k)) for k in range(6)]
        trim.strap(m, hang, [normal] * len(hang), 0.026, 0.004, tail, island)


def _back(body, z):
    hit = body.cast(Vector((0, 0, z)), (0, 1, 0), body.region(*garments.TORSO))
    return hit[1] if hit else Vector((0, 0.12, z))


def _pack_straps(m, body, part, lod0, top_z=1.40, bottom_z=1.10, ease=0.024, width=0.036, buckle_part=None):
    tree = body.region(*garments.TORSO)
    for sign in (1.0, -1.0):
        controls = [Vector((0.09 * sign, _back(body, top_z).y, top_z)), Vector((0.11 * sign, 0.03, 1.505)),
                    Vector((0.11 * sign, -0.12, 1.37)), Vector((0.13 * sign, -0.11, 1.22)),
                    Vector((0.17 * sign, 0.0, 1.17)), Vector((0.12 * sign, _back(body, bottom_z).y, bottom_z))]
        points, normals = surface.follow(body, controls, ease, 26 if lod0 else 9, tree)
        trim.strap(m, points, normals, width, 0.004, part)
        if lod0 and buckle_part is not None:
            k = 9
            along = (points[k + 1] - points[k - 1]).normalized()
            trim.buckle(m, points[k] + normals[k] * 0.004, normals[k], along, (0.042, 0.030), buckle_part, m.island())


def backpack(m, body, item):
    lod0 = m.lod == 0
    sack = m.part("sack", "canvas", (0.80, 0.40), dye=True, base=CANVAS, seams=(0.25, 0.75), grime=(("v1", 0.08),),
                  patches=((0.58, 0.40, 0.72, 0.56, DARK_SOFT, "leather"),))
    lid = m.part("lid", "leather", (0.60, 0.20), dye=True, base=SOFT, edge=DARK_SOFT, stitch=("v1",))
    roll = m.part("roll", "canvas", (0.32, 0.36), dye=True, base=(0.62, 0.56, 0.46), seams=(0.5,))
    frame = m.part("frame", "wood", (0.07, 0.50), base=WOOD)
    cord = m.part("lashing", "cord", (0.02, 0.3), base=ROPE)
    strap = m.part("strap", "leather", (0.04, 0.30), dye=True, base=SOFT, edge=DARK_SOFT, stitch=("u0", "u1"))
    metal = m.part("buckle", "bronze", (0.04, 0.04))
    island = m.island("spine_03")
    back = [_back(body, z) for z in (1.08, 1.25, 1.42)]
    y0 = max(p.y for p in back)
    rows, cols = (8, 16) if lod0 else (4, 8)
    centre = Vector((0.0, y0 + 0.095, 1.245))
    rings = shapes.blob(m, centre, (Vector((0.15, 0, 0)), Vector((0, 0.075, 0)), Vector((0, 0, 0.17))), sack, island,
                        rows=rows, cols=cols, power=2.8)
    shapes.blob(m, centre + Vector((0, 0.008, 0.155)), (Vector((0.158, 0, 0)), Vector((0, 0.084, 0)),
                                                       Vector((0, 0, 0.035))), lid, island,
                rows=4 if lod0 else 3, cols=cols, power=3.0)
    profile = [(0.0, -0.18), (0.044, -0.18), (0.049, -0.168), (0.049, 0.168), (0.044, 0.18), (0.0, 0.18)]
    roll_centre = Vector((0.0, y0 + 0.085, 1.455))
    shapes.lathe(m, roll_centre, (1, 0, 0), (0, 0, 1), profile, 12 if lod0 else 6, roll, island)
    sides = 6 if lod0 else 4
    for sign in (1.0, -1.0):
        pole = [Vector((0.125 * sign, y0 + 0.028, 1.03)), Vector((0.125 * sign, y0 + 0.030, 1.50))]
        trim.cord(m, pole, 0.011, frame, island, sides=sides)
    for z in (1.08, 1.40):
        bar = [Vector((-0.138, y0 + 0.030, z)), Vector((0.138, y0 + 0.030, z))]
        trim.cord(m, bar, 0.009, frame, island, sides=sides)
    if lod0:
        for ring_index in (2, 5):
            ring = [Vector(m.points[i]) for i in rings[ring_index]]
            trim.band(m, ring, 0.006, 0.003, cord, island)
        for x in (-0.11, 0.11):
            ring = [roll_centre + Vector((x, 0.052 * np.cos(a), 0.052 * np.sin(a))) for a in np.linspace(0, 2 * np.pi, 9)[:-1]]
            trim.band(m, ring, 0.006, 0.003, cord, island)
    _pack_straps(m, body, strap, lod0, buckle_part=metal)


DESIGNS = {"explorer_tunic": tunic, "explorer_trousers": trousers, "explorer_boots": boots,
           "explorer_gloves": gloves, "explorer_belt": belt, "explorer_backpack": backpack}
