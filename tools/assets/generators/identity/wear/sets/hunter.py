"""The Hunter set (ADR-0048): oiled, treated leather in dark browns with a forest-green hood, buckled straps,
rawhide fringe and reinforced knees. Reads as dark and fitted at gameplay distance, set apart from the pale,
loose Explorer."""

from math import exp, pi

import numpy as np
from mathutils import Vector

from .. import shapes
from ..kit import head, hands, layers, lower, plates, trim, upper
from . import common

TREATED = (0.35, 0.26, 0.18)
TROUSER = (0.31, 0.27, 0.20)
BOOT = (0.27, 0.20, 0.14)
DARK = (0.24, 0.17, 0.11)
RAWHIDE = (0.66, 0.55, 0.40)
FOREST = (0.42, 0.44, 0.31)
SOLE = (0.17, 0.13, 0.10)
BRASS = (0.62, 0.48, 0.26)
HORN = (0.30, 0.26, 0.20)

JERKIN_EASE = common.ramp((0.86, 0.020), (0.94, layers.CHEST_BELT), (1.085, layers.CHEST_BELT), (1.12, 0.015),
                          (1.38, 0.013), (1.46, 0.009), (1.56, 0.007))
YOKE_EASE = common.ramp((1.24, 0.022), (1.40, 0.020), (1.47, 0.015), (1.58, 0.012))
SLEEVE_EASE = common.ramp((0.0, 0.006), (0.25, 0.010), (1.0, 0.011))
HIP_EASE = common.ramp((0.78, 0.011), (0.86, 0.009), (0.94, layers.LEGS_BELT), (1.085, layers.LEGS_BELT))
LEG_EASE = common.ramp((0.075, 0.004), (0.10, 0.006), (0.20, 0.007), (0.50, layers.LEGS_SHIN), (0.56, 0.011),
                       (0.80, 0.008), (0.90, 0.004))
BOOT_EASE = common.ramp((0.006, 0.007), (0.06, 0.008), (0.10, 0.013), (0.16, 0.016), (0.54, 0.016))
CUFF_EASE = common.ramp((0.0, 0.007), (0.6, 0.010), (1.0, 0.016))


def _parts(m):
    return {
        "buckle": m.part("buckle", "bronze", (0.03, 0.03), base=BRASS),
        "strap": m.part("strap", "leather", (0.03, 0.3), base=DARK, oil=0.5, edge=(0.42, 0.32, 0.22)),
    }


def jerkin(m, body, item):
    lod0 = m.lod == 0
    panel = m.part("jerkin", "leather", (1.0, 0.72), dye=True, base=TREATED, oil=0.6, stitch=("v0",),
                   tooling=(0.42, 0.58), edge=DARK, grime=(("v0", 0.06),))
    grid = common.torso_shell(m, body, panel, 0.86, upper.neckline(), JERKIN_EASE, lod0, (22, 32), (8, 14), 0.004)
    sleeve = m.part("sleeve", "leather", (0.36, 0.34), dye=True, base=TREATED, oil=0.6, stitch=("v1",),
                    edge=DARK)
    common.sleeves(m, body, sleeve, upper.UPPER_ARM_END + 0.035, SLEEVE_EASE, lod0, (9, 14), (4, 8))
    yoke = m.part("yoke", "leather", (0.95, 0.28), base=DARK, oil=0.7, stitch=("v0", "v1"), edge=(0.40, 0.30, 0.20))
    bottom = lambda a: 1.30 - 0.05 * (1 + np.cos(a)) / 2  # lower at the back
    common.torso_shell(m, body, yoke, bottom, upper.neckline(upper.NECK_FRONT + 0.004, upper.NECK_SIDE + 0.004,
                                                             upper.NECK_BACK + 0.004),
                       lambda z: YOKE_EASE(z), lod0, (6, 32), (3, 14), 0.003)
    if not lod0:
        return
    fringe = m.part("fringe", "fringe", (0.9, 0.06), alpha=True, base=RAWHIDE, strands=90, solid=0.18)
    common.fringe(m, grid[0], 0.055, fringe, 0.008)
    parts = _parts(m)
    for z in (1.13, 1.23, 1.33):
        points, normals = common.row_arc(grid, z, 2 * pi - 0.42, 2 * pi + 0.42, 0.004)
        common.buckled_strap(m, points, normals, 0.022, parts["strap"], parts["buckle"], lod0, at=0.62)


def _hood_ease(theta, phi):
    """Snug over the skull, a peak at the back of the crown and a loose cowl around the throat."""
    down = max(0.0, -np.cos(phi))           # phi = pi points down
    up = max(0.0, np.cos(phi))
    peak = 0.040 * exp(-((theta - 135) / 24) ** 2) * up
    cowl = 0.020 * down * max(0.0, (theta - 70) / 100)
    return 0.017 + peak + cowl


def hood(m, body, item):
    lod0 = m.lod == 0
    part = m.part("hood", "leather", (0.80, 0.42), dye=True, base=FOREST, oil=0.2, mottle=0.06,
                  stitch=("u0", "u1"), hems=(("v0", 0.012),), grime=(("v0", 0.03),))
    grid, _ = head.dome_grid(body, (0, -1, 0.14), 66, _hood_ease, 14 if lod0 else 5, 24 if lod0 else 10, end=168)
    head.dome(m, part, grid, 0.003, vs=np.linspace(0.0, 1.0, len(grid)))
    if lod0:
        rim = m.part("rim", "leather", (0.02, 0.3), base=DARK, oil=0.5)
        points, normals = head.rim_path(grid, 0, 0.001)
        trim.loop(m, points, trim.circle(4, 0.0045), rim, normals=normals)
        feather = m.part("feather", "feather", (0.03, 0.14), alpha=True, base=(0.30, 0.26, 0.22),
                         bar=(0.80, 0.74, 0.62), bars=6)
        side = int(len(grid[0]) * 0.30)
        root = Vector(tuple(grid[5][side]))
        out = (root - Vector(tuple(np.asarray(grid).reshape(-1, 3).mean(axis=0)))).normalized()
        quill = np.array([[tuple(root + out * 0.004 + Vector((0, 0.03, 0.05)) * t + Vector((0.008 * u, 0, 0)))
                           for u in (-1.0, 1.0)] for t in (0.0, 1.0)])
        shapes.slab(m, quill, feather, 0.001)


def trousers(m, body, item):
    lod0 = m.lod == 0
    seat = m.part("seat", "leather", (1.0, 0.32), dye=True, base=TROUSER, oil=0.5, stitch=("v1",), edge=DARK)
    leg = m.part("leg", "leather", (0.50, 0.84), dye=True, base=TROUSER, oil=0.5, tooling=(0.25, 0.75),
                 grime=(("v0", 0.18),))
    hip, legs = common.legwear(m, body, seat, leg, 0.075, HIP_EASE, LEG_EASE, lod0,
                               names=("thigh", "shin", "foot"), dense=(14, 28, 18, 14), coarse=(5, 12, 6, 8))
    pad = m.part("knee", "leather", (0.11, 0.13), base=DARK, oil=0.7, stitch=("u0", "u1", "v0", "v1"),
                 edge=(0.46, 0.34, 0.22))
    for side in common.SIDES:
        tree = body.region(f"shin_{side}", f"thigh_{side}")
        knee = body.joint(f"shin_{side}")
        centre = Vector((knee.x, knee.y - 0.06, knee.z - 0.01))
        plates.plate(m, body, tree, pad, centre, (0, -1, 0.05), (0, 0, 1), (0.10, 0.12), layers.LEGS_SHIN + 0.004,
                     0.004, 3 if lod0 else 2, 4 if lod0 else 2, 0.006, plates.rounded(), joint=f"shin_{side}")
    if lod0:
        parts = _parts(m)
        common.strap_ring(m, legs[1], 0.70, 0.02, 0.003, parts["strap"])
        sheath = m.part("sheath", "leather", (0.06, 0.18), base=DARK, oil=0.6, stitch=("u0", "u1"), edge=RAWHIDE)
        points, normals = common.leg_ring(legs[1], 0.66)
        k = max(range(len(points)), key=lambda i: -normals[i].x)
        island = m.island("thigh_r")
        top = points[k] + normals[k] * 0.012
        stations = [(top + Vector((0, 0, -0.17 * t)) + normals[k] * 0.002 * t, Vector((0, 1, 0)), normals[k],
                     (0.030 * (1 - 0.45 * t), 0.012)) for t in np.linspace(0, 1, 5)]
        shapes.sweep(m, stations, trim.rect(1, 1, 0.3), sheath, island)
        grip = m.part("grip", "wood", (0.03, 0.08), base=HORN)
        shapes.lathe(m, top + Vector((0, 0, -0.005)), (0, 0, 1), (1, 0, 0),
                     [(0.0, 0.0), (0.008, 0.002), (0.007, 0.05), (0.009, 0.075), (0.0, 0.08)], 6, grip, island)


def gloves(m, body, item):
    lod0 = m.lod == 0
    skin = m.part("glove", "leather", (0.24, 0.22), dye=True, base=TREATED, oil=0.55, grime=(("v1", 0.04),))
    cuff = m.part("cuff", "leather", (0.26, 0.10), base=DARK, oil=0.6, edge=RAWHIDE, stitch=("v0", "v1"))
    common.glove_pair(m, body, skin, cuff, -0.075, 0.012, CUFF_EASE, lod0)
    guard = m.part("guard", "leather", (0.08, 0.05), base=DARK, oil=0.7, stitch=("u0", "u1", "v0", "v1"),
                   edge=RAWHIDE)
    for side in common.SIDES:
        arm = hands.path.arm(body, side)
        knuckle, wrist = Vector(arm[3]), Vector(arm[2])
        along = (knuckle - wrist).normalized()
        out = Vector((1.0 if side == "l" else -1.0, 0.0, 0.0))
        normal = (out - along * out.dot(along)).normalized()
        tree = body.region(f"hand_{side}")
        centre = wrist + along * 0.065
        plates.plate(m, body, tree, guard, centre, normal, along, (0.07, 0.045), 0.0075, 0.003,
                     3 if lod0 else 2, 4 if lod0 else 2, 0.002, joint=f"hand_{side}")


def boots(m, body, item):
    lod0 = m.lod == 0
    shell = m.part("boot", "leather", (0.42, 0.46), dye=True, base=BOOT, oil=0.65, stitch=("u0", "u1"),
                   grime=(("v0", 0.07),), edge=DARK)
    sole = m.part("sole", "leather", (0.30, 0.06), base=SOLE, oil=0.2, edge=(0.10, 0.08, 0.06))
    grids = common.boot_pair(m, body, shell, sole, 0.505, BOOT_EASE, lod0, (11, 16), (4, 8))
    cuff = m.part("cuff", "leather", (0.42, 0.06), base=DARK, oil=0.7, edge=RAWHIDE, stitch=("v0",))
    parts = _parts(m)
    for side, grid in zip(common.SIDES, grids):
        top = lower.leg_grid(body, side, 0.49, 0.545, lambda z, a: 0.021, 3 if lod0 else 2, 16 if lod0 else 8,
                             ("shin",))
        shapes.tube(m, top, cuff, 0.003)
        if lod0:
            points, normals = common.leg_ring(grid, 0.30)
            lifted = [p + n * 0.0015 for p, n in zip(points, normals)]
            trim.band(m, lifted, 0.02, 0.003, parts["strap"])
            k = max(range(len(points)), key=lambda i: normals[i].dot(Vector((1.0 if side == "l" else -1.0, 0, 0))))
            trim.buckle(m, lifted[k] + normals[k] * 0.004, normals[k], Vector((0, 0, 1)).cross(normals[k]),
                        (0.026, 0.020), parts["buckle"], m.island())


def pouch(m, body, item):
    lod0 = m.lod == 0
    parts = _parts(m)
    grid = common.hanger(m, body, parts["strap"], lod0)
    centre, normal = common.hip_spot(grid, 0.955, plates.RIGHT + 0.35)
    leather = m.part("pouch", "leather", (0.30, 0.16), dye=True, base=TREATED, oil=0.5, stitch=("u0", "u1"),
                     edge=DARK)
    flap = m.part("flap", "leather", (0.12, 0.08), base=DARK, oil=0.6, edge=RAWHIDE, stitch=("u0", "u1", "v1"))
    toggle = m.part("toggle", "wood", (0.05, 0.03), base=HORN)
    common.pouch(m, body, centre, normal, (0.12, 0.05, 0.12), leather, flap, lod0, toggle)
    side = Vector((0, 0, 1)).cross(normal).normalized()
    common.pouch(m, body, centre + side * 0.085 + Vector((0, 0, -0.01)), normal, (0.06, 0.035, 0.085), leather, flap,
           lod0)


DESIGNS = {"hunter_jerkin": jerkin, "hunter_hood": hood, "hunter_trousers": trousers, "hunter_gloves": gloves,
           "hunter_boots": boots, "hunter_pouch": pouch}
