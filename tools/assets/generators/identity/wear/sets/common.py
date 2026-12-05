"""Builders the sets share: torso garments with sleeves, legwear, boot and glove pairs, belt bands, utility
hangers and alpha fringes. Each set chooses parts (materials) and eases; the shapes come from here."""

import numpy as np
from mathutils import Vector

from .. import garments, shapes
from ..kit import hands, layers, lower, path, surface, trim, upper

SIDES = ("l", "r")


def torso_shell(m, body, part, bottom, top, ease, lod0, dense=(24, 32), coarse=(8, 14), thickness=0.003,
                folds=None, closing=None, hang=None):
    """A torso shell between `bottom` and `top` (heights or functions of the column angle)."""
    rows, cols = dense if lod0 else coarse
    low = bottom if callable(bottom) else upper.flat(bottom)
    high = top if callable(top) else upper.flat(top)
    return upper.torso(m, body, part, low, high, lambda z, a: ease(z), rows, cols, thickness,
                       folds if lod0 else None, closing=closing, hang=hang)


def sleeves(m, body, part, end, ease, lod0, dense=(10, 14), coarse=(4, 8), start=-0.07, thickness=0.003, folds=None):
    """Both sleeves from inside the shoulder to `end` metres along the arm (ease by fraction along)."""
    rows, cols = dense if lod0 else coarse
    return [upper.sleeve(m, body, side, part, start, end, lambda s, a: ease(s), rows, cols, thickness,
                         folds if lod0 else None) for side in SIDES]


def legwear(m, body, seat, leg, bottom, hip_ease, leg_ease, lod0, top=lower.TROUSER_TOP, leg_top=0.90,
            names=lower.LEG, dense=(16, 32, 16, 16), coarse=(5, 14, 6, 8), folds=None, solid=False):
    """Hip shell and both leg tubes down to `bottom`. Returns (hip grid, [leg grids])."""
    hip_rows, hip_cols, leg_rows, leg_cols = dense if lod0 else coarse
    hip = lower.hips(m, body, seat, 0.78, top, lambda z, a: hip_ease(z), hip_rows, hip_cols, 0.003)
    legs = [lower.leg(m, body, side, leg, bottom, leg_top, lambda z, a: leg_ease(z), leg_rows, leg_cols, 0.003,
                      folds if lod0 else None, names=names, solid=solid) for side in SIDES]
    return hip, legs


def boot_pair(m, body, shell, sole, top, ease, lod0, dense=(12, 18), coarse=(4, 8)):
    """Two capped boot shells with soles. Returns the shell grids."""
    rows, cols = dense if lod0 else coarse
    grids = []
    for side in SIDES:
        grid = lower.boot(m, body, side, shell, top, lambda z, a: ease(z), rows, cols)
        lower.sole(m, grid, sole)
        grids.append(grid)
    return grids


def glove_pair(m, body, skin, cuff, start, end, cuff_ease, lod0, cuff_rows=3, cuff_cols=12, palm=0.0055, finger=0.0038):
    """Two gloves with cuffs from `start` to `end` metres around the wrist. Returns the cuff grids."""
    grids = []
    for side in SIDES:
        hands.glove(m, body, side, skin, lod0, palm, finger)
        grids.append(hands.cuff(m, body, side, cuff, start, end, lambda s, a: cuff_ease(s),
                                cuff_rows if lod0 else 2, cuff_cols if lod0 else 6))
    return grids


def belt_band(m, body, part, lod0, z=(0.985, 1.032), ease=layers.BELT, thickness=0.004, cols=36):
    """A belt or sash band around the waist. Returns the grid."""
    rows, columns = (3, cols) if lod0 else (2, 16)
    return upper.torso(m, body, part, upper.flat(z[0]), upper.flat(z[1]), lambda height, a: ease, rows, columns,
                       thickness)


def hanger(m, body, part, lod0, z=(0.948, 0.962), ease=0.024):
    """The thin hip strap a utility piece hangs from (below the belt, outside the legs). Returns its grid."""
    return belt_band(m, body, part, lod0, z, ease, 0.003, 28)


def hip_spot(grid, z, angle):
    """(point, outward normal) on a belt or hanger grid at height z and torso column angle."""
    points, normals = trim.row_path(grid, z, 0.0)
    target = Vector((np.sin(angle), -np.cos(angle), 0.0))
    k = max(range(len(points)), key=lambda i: normals[i].dot(target))
    return points[k], normals[k]


def fringe(m, ring, length, part, flare=0.004, rows=2, thickness=0.0015, overlap=0.006):
    """An alpha-cut fringe hanging from a closed ring of points (a hem): a thin tube starting `overlap` above
    the ring, just outside it, `length` long and flaring out."""
    ring = np.asarray([tuple(p) for p in ring], dtype=float)
    centre = ring.mean(axis=0)
    out = ring - centre
    out[:, 2] = 0
    out /= np.maximum(np.linalg.norm(out, axis=1, keepdims=True), 1e-9)
    ring = ring + out * 0.001 + np.array([0.0, 0.0, overlap])
    length += overlap
    grid = np.array([ring + out * flare * t - np.array([0, 0, length * t]) for t in np.linspace(0, 1, rows)])
    shapes.tube(m, grid, part, thickness, us=garments.ring_us(grid), vs=np.linspace(0, 1, rows), inner_step=1)
    return grid


def leg_ring(grid, z):
    """A closed ring cut from a leg or boot grid at height z (each column at its own height)."""
    return trim.row_path(grid, z, 0.0)


def strap_ring(m, grid, z, width, thickness, part, island=-1, lift=0.001):
    """A flat strap around a tube grid at height z."""
    points, _ = trim.row_path(grid, z, 0.0)
    return trim.band(m, points, width, thickness, part, island, lift)


def ramp(*keys):
    return path.ramp(*keys)


def row_arc(grid, z, start, end, lift=0.0):
    """Points and normals of a torso grid's ring at height z between two column angles (pi back, 2 pi
    front, 2.5 pi left), in column order."""
    points, normals = trim.row_path(grid, z, lift)
    count = len(points)
    angles = np.pi + 2 * np.pi * np.arange(count) / count
    keep = [k for k in range(count) if start <= angles[k] <= end]
    return [points[k] for k in keep], [normals[k] for k in keep]


def buckled_strap(m, points, normals, width, part, buckle_part, lod0, thickness=0.004, at=0.5):
    """A strap along a path with a buckle at fraction `at` (LOD 0 only)."""
    trim.strap(m, points, normals, width, thickness, part, profile=trim.box(1.0, 1.0))
    if lod0 and len(points) > 2:
        k = int(round(at * (len(points) - 1)))
        k = min(max(k, 1), len(points) - 2)
        along = (points[k + 1] - points[k - 1]).normalized()
        trim.buckle(m, points[k] + normals[k] * (thickness + 0.001), normals[k], along,
                    (width * 1.25, width * 0.9), buckle_part, m.island())


def pouch(m, body, centre, normal, size, part, flap_part, lod0, toggle_part=None):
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


def back_point(body, z):
    hit = body.cast(Vector((0, 0, z)), (0, 1, 0), body.region(*garments.TORSO))
    return hit[1] if hit else Vector((0, 0.12, z))


def pack_straps(m, body, part, lod0, top_z=1.40, bottom_z=1.10, ease=0.024, width=0.036, buckle_part=None):
    tree = body.region(*garments.TORSO)
    for sign in (1.0, -1.0):
        controls = [Vector((0.09 * sign, back_point(body, top_z).y, top_z)), Vector((0.11 * sign, 0.03, 1.505)),
                    Vector((0.11 * sign, -0.12, 1.37)), Vector((0.13 * sign, -0.11, 1.22)),
                    Vector((0.17 * sign, 0.0, 1.17)), Vector((0.12 * sign, back_point(body, bottom_z).y, bottom_z))]
        points, normals = surface.follow(body, controls, ease, 26 if lod0 else 9, tree)
        trim.strap(m, points, normals, width, 0.004, part)
        if lod0 and buckle_part is not None:
            k = 9
            along = (points[k + 1] - points[k - 1]).normalized()
            trim.buckle(m, points[k] + normals[k] * 0.004, normals[k], along, (0.042, 0.030), buckle_part, m.island())
