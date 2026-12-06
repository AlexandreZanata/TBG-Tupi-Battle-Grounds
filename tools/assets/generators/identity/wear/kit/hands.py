"""Gloves: a palm solid from the wrist to the knuckles, one capped sheath per finger along its joints, and a
cuff over the wrist. The hands region is hidden under every glove, so the sheaths may sit close; the cuff
covers the wrist border with the ART-017 margin."""

import numpy as np
from mathutils import Vector

from .. import garments, shapes
from . import lower, path

DIGITS = ("thumb", "index", "middle", "ring", "pinky")
TIP = 0.007        # sheath length past the distal bone's tail
KNUCKLE = 0.010    # palm length past the hand bone's tail (the webbing between the fingers)


def wrist_length(body, side):
    """Arc length from the shoulder joint to the wrist along the arm path."""
    points = path.arm(body, side)
    return float(shapes.arc(points[:3])[-1])


def _chain(body, digit, side):
    names = [f"{digit}_{k:02d}_{side}" for k in (1, 2, 3)]
    points = [body.joint(name) for name in names]
    tail = body.ctx.bones[names[-1]][1] + Vector((0, 0, body.ground))
    return names, points + [tail]


def _recentre(body, names, centres, tangents, slab=0.005):
    """Move each station centre to the centroid of the region's vertices in a slab across its tangent (joints
    sit off the finger's axis, so rings cast toward them would miss the far side)."""
    mask = np.isin(body.dominant, list(names)) & body.usable
    points = body.points[mask]
    out = []
    for centre, tangent in zip(centres, tangents):
        tangent = np.asarray(tangent, dtype=float)
        offset = points - np.asarray(centre, dtype=float)
        along = offset @ tangent
        near = points[np.abs(along) < slab]
        if len(near) < 4:
            out.append(np.asarray(centre, dtype=float))
            continue
        middle = near.mean(axis=0)
        out.append(middle - tangent * float((middle - np.asarray(centre)) @ tangent))
    return np.array(out)


def _rings(body, centres, tangents, cols, tree, ease, reach, up):
    rings, previous = [], None
    angles = 2 * np.pi * np.arange(cols) / cols
    for centre, tangent in zip(centres, tangents):
        tangent = Vector(tangent)
        top = Vector(up) - tangent * Vector(up).dot(tangent)
        top = top.normalized() if top.length > 1e-6 else tangent.orthogonal()
        side = tangent.cross(top).normalized()
        dirs = [(-top * np.cos(a) + side * np.sin(a)) for a in angles]
        radii = np.full(cols, np.nan)
        for k, direction in enumerate(dirs):
            hit = body.cast(Vector(centre), direction, tree, reach)
            if hit is not None:
                radii[k] = hit[0]
        if np.isnan(radii).sum() > cols // 2:
            radii = previous * 0.9 if previous is not None else np.full(cols, reach * 0.3)
        else:
            radii = garments.close_ring(garments.fill_ring(radii, reach * 0.3), 1)
        previous = radii
        ring = [Vector(centre) + d * (r + ease) for d, r in zip(dirs, radii)]
        rings.append([tuple(body.clear(point, ease * 0.8, tree)) for point in ring])
    return np.array(rings)


def sheath(m, body, digit, side, part, ease, stations, cols):
    """A capped sheath over one finger from just inside its knuckle to past its tip."""
    names, points = _chain(body, digit, side)
    # The fingertip's flesh runs 5-9 mm past the last bone's tail.
    run = path.sub(points, -0.006, float(shapes.arc(points)[-1]) + TIP)
    centres, tangents = garments.polyline(run, stations)
    centres = _recentre(body, names, centres, tangents)
    tree = body.region(*names)
    rings = _rings(body, centres, tangents, cols, tree, ease, 0.03, (0, 0, 1))
    tip = Vector(run[-1]) + Vector(tangents[-1]) * 0.002
    _capped_to(m, rings, part, tip)


def _capped_to(m, rings, part, tip):
    rows, cols = rings.shape[:2]
    us = np.linspace(0.0, 1.0, cols + 1)
    vs = np.linspace(0.0, 1.0, rows)
    ids = [[m.point(tuple(p), part) for p in row] for row in rings]
    start = len(m.faces)
    m.grid(ids, part, us, vs, True)
    base = m.point(tuple(rings[0].mean(axis=0)), part)
    m.fan(ids[0], base, [(us[c], 0.0) for c in range(cols)], (0.5, 0.0), part, False)
    end = m.point(tuple(tip), part)
    m.fan(ids[-1], end, [(us[c], 1.0) for c in range(cols)], (0.5, 1.0), part, False)
    shapes.orient(m, start)


def palm(m, body, side, part, ease, rows, cols, back=0.02):
    """The palm solid from `back` metres before the wrist to the knuckle line."""
    arm = path.arm(body, side)
    wrist = wrist_length(body, side)
    run = path.sub(arm, wrist - back, float(shapes.arc(arm)[-1]) + KNUCKLE)
    centres, tangents = garments.polyline(run, np.linspace(0.0, 1.0, rows))
    names = [f"hand_{side}"] + [f"{digit}_01_{side}" for digit in DIGITS]
    centres = _recentre(body, names, centres, tangents)
    tree = body.region(*names)
    rings = _rings(body, centres, tangents, cols, tree, ease, 0.08, (0, 0, 1))
    tip = Vector(centres[-1]) + Vector(tangents[-1]) * 0.006
    _capped_to(m, rings, part, tip)
    return rings


def cuff(m, body, side, part, start, end, ease, rows, cols, folds=None):
    """A cuff from `start` to `end` metres along the arm, relative to the wrist: a capped solid, whose ends
    sit inside the forearm and the palm."""
    wrist = wrist_length(body, side)
    run = path.sub(path.arm(body, side), wrist + start, wrist + end)
    joint_names = (f"forearm_{side}", f"hand_{side}", f"thumb_01_{side}")
    grid = garments.limb(body, run, np.linspace(0.0, 1.0, rows), cols, ease, joint_names, mirror=side == "r",
                         reach=0.12)
    if folds:
        grid = folds(grid)
    lower.capped(m, grid, part, us=garments.ring_us(grid), vs=garments.arc_vs(grid))
    return grid


def glove(m, body, side, part, lod0, palm_ease=0.0055, finger_ease=0.0038, digits=DIGITS):
    """Palm and finger sheaths of one hand (LOD 1 keeps a mitten: four fingers in one sheath)."""
    palm(m, body, side, part, palm_ease, 5 if lod0 else 3, 10 if lod0 else 6)
    if lod0:
        for digit in digits:
            sheath(m, body, digit, side, part, finger_ease, np.array([0.0, 0.35, 0.7, 0.9]), 8)
        return
    sheath(m, body, "thumb", side, part, finger_ease, np.linspace(0.0, 0.9, 2), 4)
    _mitten(m, body, side, part, finger_ease)


def _mitten(m, body, side, part, ease):
    """LOD 1: one flat sheath over the four fingers (index to little finger), joined at their middle."""
    chains = [_chain(body, digit, side)[1] for digit in ("index", "middle", "ring", "pinky")]
    stations = np.linspace(0.0, 0.92, 3)
    mids = [garments.polyline(chain, stations)[0] for chain in chains]
    centres = np.mean(mids, axis=0)
    spread = np.linalg.norm(mids[0] - mids[-1], axis=1)
    tangents = garments.polyline(centres, stations)[1]
    names = [f"{d}_{k:02d}_{side}" for d in ("index", "middle", "ring", "pinky") for k in (1, 2, 3)]
    centres = _recentre(body, names, centres, tangents, 0.008)
    tree = body.region(*names)
    rings = _rings(body, centres, tangents, 6, tree, ease, 0.06 + spread.max(), (0, 0, 1))
    tip = Vector(centres[-1]) + Vector(tangents[-1]) * 0.01
    _capped_to(m, rings, part, tip)

