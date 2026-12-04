"""Anatomical hands: a fine distance-field sculpt of the palm pads, knuckles, webbed jointed digits and thumb,
reduced to a compact shell, skinned by mass ownership, with separate nail plates.

Each digit lies along its `humanoid_v2` joint chain (`digits.py`) in a relaxed rest flexion, so an open hand
looks at ease and every knuckle bends on its own joint when a grip pose wraps the digits around an object. The
body sculpt is too coarse for fingers, so the hand has its own field; the left hand is sculpted once and
mirrored. Local hand coordinates: `u` from the wrist toward the fingertips, `v` across the palm (negative
on the thumb side for both hands) and `w` toward the back of the hand.
"""

import bmesh
import bpy
import numpy as np
from mathutils import Vector

from generators.sculpt import sdf, surface
from generators.sculpt.sdf import Prim

from generators.humanoid_digits import FINGER_NAMES, FINGER_RADII, FINGERS, NAIL_SIDE as NAIL_VECTOR, THUMB_RADII, finger_chain, thumb_chain
from ..skeleton import ARM

# The hand field and the runtime shell of one hand. First person puts the hands a forearm from the camera,
# so the shell keeps the knuckle, tendon and pad relief instead of the body's coarser density.
VOXEL = 0.0010
TRIANGLES = 1800
# Metres of distance difference per e-fold of skin membership: digits stay rigid, joints blend locally.
MEMBERSHIP = 0.0022
NAIL_SIDE = Vector(NAIL_VECTOR).normalized()


def _digits():
    """Joint chains in local hand space: four fingers, then the thumb, each with its digit name."""
    chains = []
    for index, name in enumerate(FINGER_NAMES):
        points, directions = finger_chain(index)
        scale = FINGERS[index][3]
        radii = [(a * scale, b * scale) for a, b in FINGER_RADII]
        chains.append(([Vector(p) for p in points], [Vector(d) for d in directions], radii, name))
    points, directions = thumb_chain()
    chains.append(([Vector(p) for p in points], [Vector(d) for d in directions], list(THUMB_RADII), "thumb"))
    return chains


def _mass(kind, a, radii_or_b, bones, k, r1=0.0, r2=0.0, axis=(1, 0, 0), up=(0, 0, 1), aspect=(1.0, 1.0)):
    """A local-space mass; `bones` are (name, share) pairs resolved per side later."""
    if kind == "ellipsoid":
        return Prim("ellipsoid", tuple(a), radii=tuple(radii_or_b), axis=tuple(axis), up=tuple(up), k=k,
                    tags={"skin": bones})
    return Prim("cone", tuple(a), tuple(radii_or_b), r1, r2, aspect=aspect, up=tuple(up), k=k,
                tags={"skin": bones})


def masses():
    """The left hand's masses in local hand space, merged in order: palm and pads, tendons, then the digits.

    Every phalanx is owned by its own joint (`humanoid_v2`), so a grip bends each knuckle, middle and end
    joint separately while the membership blend keeps the skin continuous over the joint.
    """
    prims = [
        # The wrist end of the forearm, hidden inside the arm sculpt, and the carpal block.
        _mass("cone", (-0.040, 0, 0), (0.002, 0, 0), (("forearm", 1.0),), 0.004, 0.0235, 0.0215,
              up=(0, 0, 1), aspect=(0.70, 1.13)),
        _mass("ellipsoid", (0.006, 0, -0.0005), (0.0265, 0.020, 0.0172), (("forearm", 0.45), ("hand", 0.55)),
              0.006),
        _mass("ellipsoid", (0.026, 0.002, -0.0008), (0.0325, 0.026, 0.0170), (("hand", 1.0),), 0.007),
        # Palm: metacarpals under a flat back, a hollow centre between the pads.
        _mass("ellipsoid", (0.058, 0.0025, 0.0006), (0.0405, 0.036, 0.0128), (("hand", 1.0),), 0.006),
        # Thenar and hypothenar pads; the thenar rides the thumb's metacarpal when it opposes.
        _mass("ellipsoid", (0.032, -0.0215, -0.0080), (0.0125, 0.027, 0.0110), (("hand", 0.55), ("thumb_01", 0.45)),
              0.007, axis=(0.84, -0.54, 0), up=(0, 0, 1)),
        _mass("ellipsoid", (0.048, 0.0270, -0.0060), (0.0100, 0.032, 0.0090), (("hand", 1.0),), 0.007),
        # The first web between thumb and index.
        _mass("ellipsoid", (0.050, -0.0330, -0.0055), (0.0080, 0.019, 0.0062),
              (("hand", 0.55), ("thumb_01", 0.30), ("index_01", 0.15)), 0.006, axis=(0.80, -0.60, 0), up=(0, 0, 1)),
    ]
    chains = _digits()
    for index, (points, directions, radii, digit) in enumerate(chains):
        thumb = digit == "thumb"
        if not thumb:
            first = f"{digit}_01"
            root = (("hand", 0.5), (first, 0.5))
            # Knuckle head (the back of the hand rises over each metacarpal head) and the digit's base.
            prims.append(_mass("ellipsoid", points[0] + Vector((0.0, 0.0, 0.0030)), (0.0092, 0.0105, 0.0078),
                               root, 0.0045))
            # Extensor tendon: a low ridge from the wrist to the knuckle, flattened into the back of the hand.
            prims.append(_mass("cone", Vector((0.018, points[0].y * 0.55, 0.0098)), points[0] + Vector((-0.010, 0, 0.0085)),
                               (("hand", 1.0),), 0.0040, 0.0021, 0.0026, up=(0, 0, 1), aspect=(0.55, 1.0)))
            # Web between this finger and the next, palm side, shared by both proximal phalanges.
            if index < 3:
                nxt = chains[index + 1][0][0]
                mid = (points[0] + nxt) / 2 + Vector((0.010, 0.0, -0.0030))
                prims.append(_mass("ellipsoid", mid, (0.0070, 0.010, 0.0050),
                                   ((first, 0.5), (f"{chains[index + 1][3]}_01", 0.5)), 0.0030))
        for segment in range(3):
            a, b = points[segment], points[segment + 1]
            (ra, da), (rb, db) = radii[segment], radii[segment + 1]
            joint = f"{digit}_{segment + 1:02d}"
            skin = (("hand", 0.35), (joint, 0.65)) if thumb and segment == 0 else ((joint, 1.0),)
            prims.append(_mass("cone", a, b, skin, 0.0016 if segment else 0.0035, ra, rb,
                               up=(0, 0, 1) if not thumb else tuple(NAIL_SIDE), aspect=(da / ra, 1.0)))
            # Fleshy pad under each phalanx.
            mid = a.lerp(b, 0.55) + Vector((0.0, 0.0, -0.28 * (ra + rb)))
            if thumb:
                mid = a.lerp(b, 0.55) - NAIL_SIDE * (0.28 * (ra + rb))
            prims.append(_mass("ellipsoid", mid, (0.62 * (ra + rb) / 2, 0.36 * (b - a).length, 0.42 * (da + db) / 2),
                               skin, 0.0018, axis=tuple((b - a).normalized()),
                               up=(0, 0, 1) if not thumb else tuple(NAIL_SIDE)))
            if not thumb and segment < 2:
                # A soft dorsal knuckle over the middle and end joints, where the skin gathers when bent.
                prims.append(_mass("ellipsoid", b + Vector((0.0, 0.0, 0.62 * db)),
                                   (0.72 * rb, 0.50 * rb, 0.40 * db), ((joint, 0.5), (f"{digit}_{segment + 2:02d}", 0.5)),
                                   0.0012, axis=tuple((b - a).normalized())))
    return prims


def _frame(s):
    wrist = Vector(ARM["wrist"])
    wrist.x *= s
    return wrist, (Vector((s * 0.707, 0, -0.707)), Vector((0, 1, 0)), Vector((s * 0.707, 0, 0.707)))


def _world(local, s):
    origin, (u, v, w) = _frame(s)
    return origin + u * local[0] + v * local[1] + w * local[2]


def _sculpt(prims):
    """Polygonize the local hand field and reduce it to the runtime triangle count."""
    mesh = surface.field_mesh("Hand sculpt", prims, VOXEL, smooth=3)
    obj = surface.link("hand sculpt", mesh)
    current = surface.triangle_count(obj)
    modifier = obj.modifiers.new("hand budget", "DECIMATE")
    modifier.decimate_type = "COLLAPSE"
    modifier.ratio = min(1.0, TRIANGLES / current)
    modifier.use_collapse_triangulate = True
    surface.apply_modifiers(obj)
    data = bmesh.new()
    data.from_mesh(obj.data)
    bmesh.ops.triangulate(data, faces=list(data.faces))
    bmesh.ops.recalc_face_normals(data, faces=list(data.faces))
    vertices = [vertex.co.copy() for vertex in data.verts]
    data.verts.index_update()
    faces = [[vertex.index for vertex in face.verts] for face in data.faces]
    data.free()
    reduced = obj.data
    bpy.data.objects.remove(obj)
    bpy.data.meshes.remove(reduced)
    return vertices, faces


def _skin(points, prims, side):
    """Membership-weighted joint shares from the masses each vertex lies on, at most four joints."""
    unions = [prim for prim in prims if not prim.subtract]
    array = np.array([tuple(point) for point in points])
    distance = np.stack([sdf.distance(prim, array) for prim in unions])
    membership = np.exp(-(distance - distance.min(axis=0)) / MEMBERSHIP)
    result = []
    for column in range(len(points)):
        totals = {}
        for row, prim in enumerate(unions):
            weight = membership[row, column]
            if weight < 1e-3:
                continue
            for bone, share in prim.tags["skin"]:
                totals[bone] = totals.get(bone, 0.0) + weight * share
        kept = sorted(totals.items(), key=lambda item: -item[1])[:4]
        total = sum(value for _, value in kept)
        kept = [(bone, value / total) for bone, value in kept if value / total >= 0.02]
        total = sum(value for _, value in kept)
        result.append([(f"{bone}_{side}", value / total) for bone, value in kept])
    return result


def _uv(point):
    """Planar coordinates over the back and palm; the skin tile is an unseamed procedural surface."""
    return (min(1.0, max(0.0, (point.x + 0.045) / 0.230)), min(1.0, max(0.0, (point.y + 0.080) / 0.130)))


def _nail(p, points, directions, radii, s, owner):
    """A slightly domed nail plate over the distal phalanx, its root tucked under the cuticle."""
    start, tangent = points[2], directions[2]
    length = (points[3] - points[2]).length
    dorsal = NAIL_SIDE if owner.startswith("thumb") else Vector((0, 0, 1))
    up = (dorsal - tangent * tangent.dot(dorsal)).normalized()
    across = up.cross(tangent).normalized()
    (wa, da), (wb, db) = radii[2], radii[3]
    rows = []
    for f in (0.30, 0.58, 0.86):
        width = wa + (wb - wa) * f
        depth = da + (db - da) * f
        center = start + tangent * (f * length)
        row = []
        for q in (-0.78, -0.35, 0.35, 0.78):
            lift = depth * (1.0 - 0.55 * q * q) + 0.0009
            row.append(p.point(_world(center + across * (q * width) + up * lift, s), owner))
        rows.append(row)
    # Rows run toward the tip and columns across; the plate faces up after the mirror flips the right hand.
    p.grid(rows, "ear", reverse=s > 0, wrap=False)


def build_all(p):
    prims = masses()
    vertices, faces = _sculpt(prims)
    for s, side in ((1, "l"), (-1, "r")):
        weights = _skin(vertices, prims, side)
        indices = [p.point(_world(vertex, s), weight) for vertex, weight in zip(vertices, weights)]
        for face in faces:
            corners = [indices[i] for i in face]
            uv = [_uv(vertices[i]) for i in face]
            # The right hand is the left hand mirrored, so its faces turn the other way.
            if s < 0:
                corners, uv = corners[::-1], uv[::-1]
            p.polygon(corners, "skin", uv)
        for points, directions, radii, digit in _digits():
            _nail(p, points, directions, radii, s, f"{digit}_03_{side}")
