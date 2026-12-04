"""Small ground fauna body plan (ENV12): skeleton, sculpted body with limbs, lofted digits, LOD parts.

Head, trunk, tail and limbs are one smooth union of anatomical masses
polygonized with OpenVDB and decimated, skinned from mass ownership (a limb
blends into the trunk only through its root mass). Fingers and toes are
small lofted tubes rigid on the hand or foot. Everything is authored at
the species' reference size and scaled by the builder.
"""

import dataclasses
from math import cos, radians, sin

from mathutils import Vector

from generators.sculpt import sdf

from . import geometry
from .bird import mirrored, sculpt_part

SKIN_SIZE_M = 1.6  # skinning constants are tuned for animals of this size; small animals are upscaled


def _v(point):
    return Vector(point)


def _side(point, side):
    x, y, z = point
    return Vector((x if side == "l" else -x, y, z))


def chains(sp):
    """Joint names per limb; the frog hind limb adds a tarsus segment."""
    hind = ("thigh", "shin", "tarsus", "foot") if len(sp["hind"]) == 5 else ("thigh", "shin", "foot")
    return {"front": ("upperarm", "forearm", "hand"), "hind": hind}


def bones(sp, parents):
    p = {name: _v(value) for name, value in sp["midline"].items()}
    result = {
        "root": (Vector((0.0, 0.0, 0.0)), Vector((0.0, 0.05 * sp["length_m"], 0.0))),
        "pelvis": (p["hip"], p["hip"].lerp(p["mid"], 0.5)),
        "spine_01": (p["hip"], p["mid"]),
        "spine_02": (p["mid"], p["shoulder"]),
        "head": (p["skull_base"], p["snout_tip"]),
    }
    if sp["neck"]:
        result["neck"] = (p["shoulder"], p["skull_base"])
    else:
        result["head"] = (p["shoulder"], p["snout_tip"])
    tail = [_v(point) for point in sp["tail"]]
    for index in range(len(tail) - 1):
        result[f"tail_{index + 1:02d}"] = (tail[index], tail[index + 1])
    for side in ("l", "r"):
        for limb, names in chains(sp).items():
            points = [_side(point, side) for point in sp[limb]]
            for index, name in enumerate(names):
                result[f"{name}_{side}"] = (points[index], points[index + 1])
    return {name: result[name] for name in parents}


# ---------------------------------------------------------------- sculpted body


def body_prims(sp):
    """Anatomical masses; limb masses carry their own group so a hand never takes trunk weights."""
    p = {name: _v(value) for name, value in sp["midline"].items()}
    m = sp["masses"]
    scale = m["torso"][1][2]
    prim = sdf.Prim
    axis = tuple((p["shoulder"] - p["hip"]).normalized())
    prims = [
        prim("ellipsoid", m["torso"][0], radii=m["torso"][1], axis=axis, k=0.5 * scale,
             bones=("pelvis", "spine_01", "spine_02")),
        prim("ellipsoid", m["chest"][0], radii=m["chest"][1], axis=axis, k=0.45 * scale, bones=("spine_02",)),
        prim("ellipsoid", m["hips"][0], radii=m["hips"][1], axis=axis, k=0.45 * scale, bones=("pelvis", "spine_01")),
        prim("ellipsoid", m["head"][0], radii=m["head"][1], axis=(0.0, -1.0, -0.12), k=0.35 * scale, bones=("head",)),
        prim("cone", m["snout"][0], tuple(p["snout_tip"]), r1=m["snout"][1], r2=m["snout"][2], aspect=m["snout"][3],
             k=0.25 * scale, bones=("head",)),
    ]
    if m["neck"]:
        start, end, r1, r2 = m["neck"]
        prims.append(prim("cone", start, end, r1=r1, r2=r2, k=0.4 * scale, bones=("spine_02", "neck", "head")))
    else:
        prims[3] = dataclasses.replace(prims[3], bones=("head", "spine_02"))
    for side, sign in (("l", 1.0), ("r", -1.0)):
        if m["ears"]:
            (x, y, z), radii = m["ears"]
            prims.append(prim("ellipsoid", (sign * x, y, z), radii=radii, axis=(0.0, -1.0, 0.0), up=(sign * 0.4, 0.0, 1.0),
                              k=0.10 * scale, bones=("head",)))
        if m["eyes"]:
            (x, y, z), radii = m["eyes"]
            prims.append(prim("ellipsoid", (sign * x, y, z), radii=radii, k=0.12 * scale, bones=("head",)))
    tail = [_v(point) for point in sp["tail"]]
    if tail:
        # One tapered mass for the whole tail (the tail points are near-collinear at rest); per-segment cones
        # would bulge at every smooth-union seam. Its joints share it by distance.
        tail_bones = ("pelvis",) + tuple(f"tail_{index + 1:02d}" for index in range(len(tail) - 1))
        prims.append(prim("cone", tuple(tail[0]), tuple(tail[-1]), r1=m["tail_radius"][0], r2=m["tail_radius"][-1],
                          aspect=(0.88, 1.0), k=0.25 * scale, bones=tail_bones))
    prims.extend(_limb_prims(sp, scale))
    return prims


def _limb_prims(sp, scale):
    prims = []
    for side in ("l", "r"):
        for limb, names in chains(sp).items():
            points = [_side(point, side) for point in sp[limb]]
            radii = sp["masses"][limb]
            group = f"{limb}_{side}"
            for index, (r1, r2) in enumerate(radii):
                start, end = points[index], points[index + 1]
                last = index == len(radii) - 1
                if last:  # palm or sole: a flattened pad over the first half of the end segment
                    end = start.lerp(end, 0.5)
                bone = f"{names[index]}_{side}"
                owners = (bone,) if index else (bone, "spine_02" if limb == "front" else "pelvis")
                prims.append(sdf.Prim("cone", tuple(start), tuple(end), r1=r1, r2=r2,
                                      aspect=(0.5, 1.35) if last else (1.0, 1.0), k=(0.35 if index == 0 else 0.18) * scale,
                                      bones=owners, group=group, root=index == 0))
    return prims


def body_part(sp, rest, triangles, name):
    return sculpt_part(body_prims(sp), rest, sp["voxel"], triangles, SKIN_SIZE_M / sp["length_m"], name)


# ---------------------------------------------------------------- digits


def _rotate_z(vector, degrees):
    a = radians(degrees)
    return Vector((vector.x * cos(a) - vector.y * sin(a), vector.x * sin(a) + vector.y * cos(a), 0.0))


def digits_part(sp, lod):
    """Left fingers and toes: tapered tubes fanned from the middle of the hand or foot, tips on the ground."""
    part = geometry.Part(smooth=True)
    sides = 4 if lod == 0 else 3
    for limb, names in chains(sp).items():
        table = sp["digits"][limb]
        points = [_v(point) for point in sp[limb]]
        start, tip = points[-2], points[-1]
        palm = start.lerp(tip, 0.45)
        forward = tip - start
        forward.z = 0.0
        bone = f"{names[-1]}_l"
        spread = table["spread"] if lod == 0 else table["spread"][::2]
        lengths = table["length"] if lod == 0 else table["length"][::2]
        radius = table["radius"] * (1.0 if lod == 0 else 1.2)
        for angle, length in zip(spread, lengths):
            d = _rotate_z(forward, angle).normalized()
            base = palm + Vector((0.0, 0.0, 0.25 * radius))
            end = palm + d * length
            end.z = 0.35 * radius
            mid = base.lerp(end, 0.55) + Vector((0.0, 0.0, 0.5 * radius))
            geometry.loft(part, [base - d * radius, mid, end], [radius, radius * 0.8, 0.0], sides,
                          lambda t, _p, b=bone: [(b, 1.0)], "digit", up=(0.0, 0.0, 1.0))
    return part


def parts(sp, rest, lod):
    body = body_part(sp, rest, sp["body_triangles"][lod], f"body_lod{lod}")
    digits = digits_part(sp, lod)
    return [body, digits, mirrored(digits)]
