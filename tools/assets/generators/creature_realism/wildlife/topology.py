"""Closed quad-flow LOD0 cage assembly for the Frontier Fauna Library (ADR-0069).

32-side axial rings (tail tip -> occiput) are bridged into one tube, the skull and mandible
are split off the occiput ring, eyes/nostrils/ears/horns/frills are carved, four limb
sockets are extracted from the hip and shoulder patches and lofted into limbs with
weight-bearing feet, and the tail tip is capped with mirrored quads. The result is one
outward-wound 2-manifold mesh tagged per face with `cr_region`, plus the landmarks the
sculpt, accessories, weights and UV passes need.
"""

import bmesh
import bpy
from mathutils import Vector

from generators.creature_realism.herbivores import cage_ops
from generators.creature_realism.herbivores.cage_ops import assert_manifold, bridge_rings, ring_points_axial

from . import anatomy, head, limbs


def _smooth(bm, verts, iterations=2, factor=0.45):
    verts = [v for v in verts if v.is_valid]
    for _ in range(iterations):
        bmesh.ops.smooth_vert(bm, verts=verts, factor=factor, use_axis_x=True, use_axis_y=True, use_axis_z=True)


def _tongue_stations(frame, upper, lower_lips):
    """Tongue centre line resting in the oral floor trough, base -> tip, with half-widths."""
    spec = frame["spec"]["head"]
    hf = upper["hf"]
    t = spec.get("tongue", {"length": 0.6, "width": 0.22})
    out = []
    fdepth = spec["lower"][1][5]
    for k in range(7):
        u = k / 6.0
        along = spec["lower"][0][0] + (spec["lower"][0][0] + t["length"] - spec["lower"][0][0]) * u
        # Interpolate the lip height of the mandible at this station.
        lows = spec["lower"]
        zl = lows[-1][1]
        for a, b in zip(lows, lows[1:]):
            if a[0] <= along <= b[0]:
                f = (along - a[0]) / max(b[0] - a[0], 1e-6)
                zl = a[1] + (b[1] - a[1]) * f
                break
        center = hf.pt(along, zl - fdepth * 0.55)
        width = t["width"] * hf.width * (1.0 - 0.55 * u ** 1.6)
        out.append((center, width, fdepth * hf.depth * 0.32 * (1.0 - 0.4 * u)))
    return out


def build_cage(frame, name):
    """Build the closed, region-tagged cage object and its landmarks."""
    spec = frame["spec"]
    bones = frame["bones"]
    sc = frame["scale"]
    bm = bmesh.new()
    reg = bm.faces.layers.int.new("cr_region")

    stations = anatomy.axial_stations(frame)
    rings = []
    for tag, y, cz, rx, rzt, rzb, pitch, shape, region in stations:
        rings.append([bm.verts.new(p) for p in ring_points_axial(y, cz, rx, rzt, rzb, pitch, shape, sides=32)])
    face_lookup = {}
    for i in range(len(rings) - 1):
        region = cage_ops.REGION_TAIL if i < anatomy.TAIL_RINGS - 1 else cage_ops.REGION_BODY
        for k, f in enumerate(bridge_rings(bm, rings[i], rings[i + 1], reg, region)):
            face_lookup[(i, k)] = f

    # Tail tip: mirrored quad cap a little beyond the last tail ring.
    tail_dir = (bones["tail_06"][1] - bones["tail_06"][0]).normalized()
    tip = Vector((0.0, stations[0][1], stations[0][2])) + tail_dir * (stations[0][3] * 0.9)
    cage_ops.cap_symmetric_ring(bm, rings[0], tip, reg, cage_ops.REGION_TAIL, flip=True, shrink=0.42)

    upper = head.build_upper(bm, rings[-1], frame, reg)
    lower_lips = head.build_lower(bm, upper["lower_start"], frame, reg)
    marks = head.carve_features(bm, upper, frame, reg)

    smooth, anchors, hands = limbs.build_limbs(bm, rings, face_lookup, frame, reg)
    _smooth(bm, smooth, iterations=2, factor=0.40)

    bmesh.ops.recalc_face_normals(bm, faces=list(bm.faces))
    assert_manifold(bm, label=name)

    mesh = bpy.data.meshes.new(name)
    bm.to_mesh(mesh)
    bm.free()
    for p in mesh.polygons:
        p.use_smooth = True
    obj = bpy.data.objects.new(name, mesh)
    bpy.context.collection.objects.link(obj)

    hf = upper["hf"]
    hip_j = bones["thigh_l"][0]
    glen_j = bones[f"{anatomy.fore_names(frame['plan'])[0]}_l"][0]
    marks.update({
        "spec": spec,
        "scale": sc,
        "size": frame["length_m"],
        "bones": bones,
        "plan": frame["plan"],
        "skull_base": hf.sb.copy(),
        "head_fwd": hf.fwd.copy(),
        "head_up": hf.up.copy(),
        "head_len": hf.hlen,
        "head_depth": hf.depth,
        "head_width": hf.width,
        "neck_split_y": glen_j.y - 2.4 * anatomy.patch_spacing(spec, sc)[1],
        "tail_split_y": bones["tail_03"][0].y,
        "hip_y": hip_j.y,
        "keratin": anchors,
        "hands": hands,
        "upper_lips": upper["upper_lips"],
        "lower_lips": lower_lips,
        "trunk_centers": upper["trunk_centers"],
        "tongue": _tongue_stations(frame, upper, lower_lips),
        "stations": [(st[0], st[1], st[2], st[3], st[4], st[5]) for st in stations],
    })
    return obj, marks
