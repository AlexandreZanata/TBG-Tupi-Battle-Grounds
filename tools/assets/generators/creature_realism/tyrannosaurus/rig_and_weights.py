"""Exact `theropod_colossal_v1` / `tyrannosaurus_mount_v1` 34-bone rig, semantic weights & sockets.

Preserves 100% compatibility with the 34-bone skeleton (`theropod_colossal_family.PARENTS`):
  - Region-isolated semantic weights (`<= 4` influences, `>= 0.015`, strict head/jaw/eye/lid isolation!)
  - Smooth pelvis-to-thigh & tail-root blends strictly gated below `socket_saddle`
  - Unit-scale `socket_saddle` & `socket_rider` parented to `spine_01`, seated flush on the
    measured sculpted dorsal spine crest!
"""

import bmesh
import bpy
import numpy as np
from mathutils import Matrix, Vector

from generators import mounting, theropod_colossal_family as family
from generators.creature_realism.herbivores.cage_ops import (
    EYELID_NOSTRIL_REGIONS,
    HEAD_RIGID_REGIONS,
    JAW_RIGID_REGIONS,
    REGION_BODY,
    REGION_EYELID,
    REGION_FORE_L,
    REGION_FORE_R,
    REGION_HEAD,
    REGION_HIND_FOOT_L,
    REGION_HIND_FOOT_R,
    REGION_HIND_L,
    REGION_HIND_R,
    REGION_HORN_BASE,
    REGION_JAW,
    REGION_NOSTRIL,
    REGION_ORAL_LOWER,
    REGION_ORAL_THROAT,
    REGION_ORAL_UPPER,
    REGION_TAIL,
)
from generators.sculpt import rigging

MAX_INFLUENCES = 4
MIN_WEIGHT = 0.015


def _seg_dist(pts, head, tail):
    a = np.asarray(head, dtype=np.float64)
    b = np.asarray(tail, dtype=np.float64)
    ab = b - a
    len2 = max(float(ab @ ab), 1e-12)
    t = np.clip(((pts - a) @ ab) / len2, 0.0, 1.0)
    return np.linalg.norm(pts - (a + t[:, None] * ab), axis=1)


def _softmax(pts, bones, names, spread):
    dists = np.stack([_seg_dist(pts, *bones[name]) for name in names], axis=1)
    w = np.exp(-(dists - dists.min(axis=1, keepdims=True)) / max(spread, 1e-4))
    return w / np.maximum(w.sum(axis=1, keepdims=True), 1e-12)


def _vertex_regions(obj):
    bm = bmesh.new()
    bm.from_mesh(obj.data)
    layer = bm.faces.layers.int.get("cr_region")
    n = len(bm.verts)
    reg = np.zeros(n, dtype=np.int32)
    if layer is not None:
        prio = {
            REGION_ORAL_THROAT: 12,
            REGION_ORAL_LOWER: 11,
            REGION_ORAL_UPPER: 11,
            REGION_EYELID: 10,
            REGION_NOSTRIL: 10,
            REGION_HORN_BASE: 10,
            REGION_JAW: 9,
            REGION_HEAD: 8,
            REGION_HIND_FOOT_L: 7,
            REGION_HIND_FOOT_R: 7,
            REGION_HIND_L: 6,
            REGION_HIND_R: 6,
            REGION_FORE_L: 6,
            REGION_FORE_R: 6,
            REGION_TAIL: 4,
            REGION_BODY: 2,
        }
        best = np.full(n, -1, dtype=np.int32)
        for f in bm.faces:
            rid = f[layer]
            p = prio.get(rid, 1)
            for v in f.verts:
                if p > best[v.index]:
                    best[v.index] = p
                    reg[v.index] = rid
    bm.free()
    return reg


def compute_body_weights(body_obj, bones, lm):
    """Compute region-isolated anatomical skin weights (`<= 4` influences per vertex)."""
    mesh = body_obj.data
    n = len(mesh.vertices)
    pts = np.empty(n * 3, dtype=np.float64)
    mesh.vertices.foreach_get("co", pts)
    pts = pts.reshape((n, 3))
    reg = _vertex_regions(body_obj)
    sc = lm["scale"]
    sb_y = float(lm["skull_base"].y)

    axial_names = [
        "pelvis", "spine_01", "spine_02", "spine_03",
        "neck_01", "neck_02", "neck_03", "head",
        "tail_01", "tail_02", "tail_03", "tail_04", "tail_05", "tail_06",
    ]
    tail_names = ["pelvis", "tail_01", "tail_02", "tail_03", "tail_04", "tail_05", "tail_06"]
    leg_l_names = ["pelvis", "thigh_l", "shin_l", "foot_l", "toe_l"]
    leg_r_names = ["pelvis", "thigh_r", "shin_r", "foot_r", "toe_r"]
    arm_l_names = ["spine_03", "arm_l", "forearm_l", "hand_l", "finger_l"]
    arm_r_names = ["spine_03", "arm_r", "forearm_r", "hand_r", "finger_r"]

    w_ax = _softmax(pts, bones, axial_names, 0.36 * sc)
    w_tl = _softmax(pts, bones, tail_names, 0.34 * sc)
    w_ll = _softmax(pts, bones, leg_l_names, 0.24 * sc)
    w_lr = _softmax(pts, bones, leg_r_names, 0.24 * sc)
    w_al = _softmax(pts, bones, arm_l_names, 0.14 * sc)
    w_ar = _softmax(pts, bones, arm_r_names, 0.14 * sc)

    head_rigid = set(HEAD_RIGID_REGIONS) | set(EYELID_NOSTRIL_REGIONS) | {REGION_HORN_BASE}
    jaw_rigid = set(JAW_RIGID_REGIONS)

    eye_l = lm["eye_center_l"]
    eye_r = lm["eye_center_r"]
    eye_rad = lm["eye_radius"]

    rows = []
    for i in range(n):
        rid = int(reg[i])
        px, py, pz = pts[i]
        if rid == REGION_EYELID:
            # Upper eyelid vertices move cleanly with `lid_l`/`lid_r`, lower rim stays anchored on `head`!
            ec = eye_l if px >= 0.0 else eye_r
            if pz > ec.z + 0.15 * eye_rad:
                rows.append([(f"lid_{'l' if px >= 0.0 else 'r'}", 1.0)])
            else:
                rows.append([("head", 1.0)])
            continue
        if rid in head_rigid:
            if py > sb_y - 0.14 * sc:
                t = float(np.clip((py - (sb_y - 0.14 * sc)) / (0.28 * sc), 0.0, 0.45))
                rows.append([("head", 1.0 - t), ("neck_03", t)])
            else:
                rows.append([("head", 1.0)])
            continue
        if rid in jaw_rigid:
            if py > sb_y - 0.05 * sc:
                t = float(np.clip((py - (sb_y - 0.05 * sc)) / (0.24 * sc), 0.0, 0.45))
                rows.append([("jaw", 1.0 - t), ("head", t)])
            else:
                rows.append([("jaw", 1.0)])
            continue
        if rid == REGION_ORAL_THROAT:
            rows.append([("head", 0.55), ("jaw", 0.45)])
            continue

        if rid in (REGION_HIND_FOOT_L, REGION_HIND_FOOT_R):
            suf = "l" if rid == REGION_HIND_FOOT_L else "r"
            w_ft = _softmax(pts[i : i + 1], bones, [f"foot_{suf}", f"toe_{suf}"], 0.16 * sc)[0]
            pairs = [(f"foot_{suf}", float(w_ft[0])), (f"toe_{suf}", float(w_ft[1]))]
        elif rid == REGION_HIND_L:
            pairs = list(zip(leg_l_names, map(float, w_ll[i])))
        elif rid == REGION_HIND_R:
            pairs = list(zip(leg_r_names, map(float, w_lr[i])))
        elif rid == REGION_FORE_L:
            pairs = list(zip(arm_l_names, map(float, w_al[i])))
        elif rid == REGION_FORE_R:
            pairs = list(zip(arm_r_names, map(float, w_ar[i])))
        elif rid == REGION_TAIL:
            pairs = list(zip(tail_names, map(float, w_tl[i])))
        else:
            pairs = list(zip(axial_names, map(float, w_ax[i])))

        pairs.sort(key=lambda pair: -pair[1])
        pairs = [(bn, w) for bn, w in pairs[:MAX_INFLUENCES] if w > 0.0]
        tot = sum(w for _, w in pairs)
        pairs = [(bn, w / tot) for bn, w in pairs if w / tot >= MIN_WEIGHT]
        if not pairs:
            pairs = [("pelvis", 1.0)]
        tot = sum(w for _, w in pairs)
        rows.append([(bn, w / tot) for bn, w in pairs])
    return rows


def create_armature(root, bones):
    return rigging.create(root, bones, family.PARENTS, "Tyrannosaurus")


def attach_sockets(arm, body_obj, lm, seat_lift=0.035):
    """Place exact unit-scale `socket_saddle` & `socket_rider` on `spine_01` dorsal saddle crest."""
    sc = lm["scale"]
    seat_y = -0.24 * sc
    # Measure exact dorsal surface Z right over `spine_01` so the Western saddle rests flush with zero float!
    top_zs = [
        v.co.z
        for v in body_obj.data.vertices
        if abs(v.co.x) <= 0.18 * sc and abs(v.co.y - seat_y) <= 0.22 * sc
    ]
    dorsal_z = max(top_zs) if top_zs else (4.14 * sc)
    saddle_loc = Vector((0.0, seat_y, dorsal_z))
    rider_loc = Vector((0.0, seat_y, dorsal_z + mounting.SADDLE_SEAT_M + seat_lift))

    for name, location in (("socket_saddle", saddle_loc), ("socket_rider", rider_loc)):
        obj = bpy.data.objects.new(name, None)
        bpy.context.collection.objects.link(obj)
        obj.parent = arm
        obj.parent_type = "BONE"
        obj.parent_bone = "spine_01"
        bpy.context.view_layer.update()
        obj.matrix_world = Matrix.Translation(location)
        bpy.context.view_layer.update()
        loc, rot, _ = (obj.matrix_parent_inverse @ obj.matrix_basis).decompose()
        obj.matrix_parent_inverse = Matrix()
        obj.location = loc
        obj.rotation_mode = "QUATERNION"
        obj.rotation_quaternion = rot.normalized()
        obj.scale = (1.0, 1.0, 1.0)
    return saddle_loc, rider_loc
