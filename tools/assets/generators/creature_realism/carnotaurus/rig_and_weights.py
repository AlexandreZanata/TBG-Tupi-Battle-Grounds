"""Exact `carnotaurus_heavy_v1` 30-bone rig, semantic skin weights, sockets & clips (CR04).

Preserves 100% compatibility with existing gameplay, `carnotaurus_saddle`, and locomotion:
  - Identical 30 bones & hierarchy (`carnotaurus_family.PARENTS`)
  - Region-isolated semantic weights (`<= 4` influences, `>= 0.015`, smooth caudofemoralis
    hip-to-pelvis blend strictly gated below `socket_saddle` so saddle top never tears!)
  - Exact unit-scale `socket_saddle` & `socket_rider` on `spine_01`
  - Directly reuses `generators.carnotaurus.motion.bake` (preserving all 7 clips & speeds!)
"""

import bmesh
import bpy
import numpy as np
from mathutils import Matrix, Vector

from generators import mounting
from generators.carnotaurus import motion as carno_motion
from generators.carnotaurus_family import PARENTS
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
    REGION_HORN,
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
            REGION_HORN: 10,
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
    sb_y = lm["skull_base"].y
    jaw_hinge_y = bones["jaw"][0].y
    jaw_hinge_z = bones["jaw"][0].z

    all_bones = [name for name in PARENTS if name != "root"]
    b_idx = {name: i for i, name in enumerate(all_bones)}
    W = np.zeros((n, len(all_bones)), dtype=np.float64)

    # 1. UPPER HEAD, HORNS, EYES, NOSTRILS & PALATE -> rigid `head` (blending softly at occiput!)
    head_mask = np.isin(reg, tuple(HEAD_RIGID_REGIONS))
    if head_mask.any():
        idx = np.nonzero(head_mask)[0]
        p = pts[idx]
        neck_blend = np.clip((p[:, 1] - (sb_y - 0.04 * sc)) / (0.095 * sc), 0.0, 0.55)
        rigid_only = np.isin(reg[idx], (REGION_ORAL_UPPER, REGION_HORN, REGION_HORN_BASE, *EYELID_NOSTRIL_REGIONS))
        neck_blend = np.where(rigid_only, 0.0, neck_blend)
        W[idx, b_idx["head"]] = 1.0 - neck_blend
        W[idx, b_idx["neck_02"]] = neck_blend

    # 2. LOWER JAW & ORAL FLOOR -> rigid `jaw` (blending smoothly into `neck_02` behind hinge!)
    jaw_mask = np.isin(reg, tuple(JAW_RIGID_REGIONS))
    if jaw_mask.any():
        idx = np.nonzero(jaw_mask)[0]
        p = pts[idx]
        is_floor = reg[idx] == REGION_ORAL_LOWER
        thr_b = np.clip((p[:, 1] - (jaw_hinge_y - 0.02 * sc)) / (0.10 * sc), 0.0, 0.72)
        thr_b = np.where(is_floor, np.clip((p[:, 1] - jaw_hinge_y) / (0.06 * sc), 0.0, 0.25), thr_b)
        W[idx, b_idx["jaw"]] = 1.0 - thr_b
        W[idx, b_idx["neck_02"]] = thr_b

    # 3. PHARYNX CHEEK RICTUS -> smooth vertical hinge blend between `head` and `jaw`
    thr_mask = reg == REGION_ORAL_THROAT
    if thr_mask.any():
        idx = np.nonzero(thr_mask)[0]
        p = pts[idx]
        zf = np.clip((p[:, 2] - (jaw_hinge_z - 0.03 * sc)) / (0.06 * sc), 0.15, 0.85)
        W[idx, b_idx["head"]] = zf
        W[idx, b_idx["jaw"]] = 1.0 - zf

    # 4. AXIAL BODY -> smooth spine/neck chain + saddle-guarded lower-hip follow!
    body_mask = reg == REGION_BODY
    if body_mask.any():
        idx = np.nonzero(body_mask)[0]
        p = pts[idx]
        chain = ["pelvis", "spine_01", "spine_02", "neck_01", "neck_02", "tail_01"]
        wb = _softmax(p, bones, chain, spread=0.14 * sc)
        for j, bname in enumerate(chain):
            W[idx, b_idx[bname]] = wb[:, j]
        # Localized acetabulum / groin hip follow strictly below saddle back!
        for side, sgn in (("l", 1.0), ("r", -1.0)):
            hip = bones[f"thigh_{side}"][0]
            sx = sgn * p[:, 0]
            dx = (sx - abs(hip.x)) / (0.15 * sc)
            dy = (p[:, 1] - (hip.y + 0.03 * sc)) / (0.28 * sc)
            dz = (p[:, 2] - (hip.z + 0.01 * sc)) / (0.22 * sc)
            u = np.clip(1.0 - np.sqrt(dx * dx + dy * dy + dz * dz), 0.0, 1.0)
            side_gate = np.clip((sx - 0.04 * sc) / (0.06 * sc), 0.0, 1.0)
            dorsal_gate = np.clip(((hip.z + 0.14 * sc) - p[:, 2]) / (0.10 * sc), 0.0, 1.0)
            front_gate = np.clip((p[:, 1] - (hip.y - 0.24 * sc)) / (0.12 * sc), 0.0, 1.0)
            follow = 0.28 * (u * u * (3.0 - 2.0 * u)) * side_gate * dorsal_gate * front_gate
            if follow.any():
                W[idx] *= (1.0 - follow)[:, None]
                W[idx, b_idx[f"thigh_{side}"]] += follow

    # 5. TAIL -> 6-bone tail chain + subtle caudofemoralis follow on proximal lower lateral tail
    tail_mask = reg == REGION_TAIL
    if tail_mask.any():
        idx = np.nonzero(tail_mask)[0]
        p = pts[idx]
        chain = ["pelvis", "tail_01", "tail_02", "tail_03", "tail_04", "tail_05", "tail_06"]
        wt = _softmax(p, bones, chain, spread=0.16 * sc)
        for j, bname in enumerate(chain):
            W[idx, b_idx[bname]] = wt[:, j]
        for side, sgn in (("l", 1.0), ("r", -1.0)):
            hip = bones[f"thigh_{side}"][0]
            sx = sgn * p[:, 0]
            dy = np.clip(1.0 - np.maximum(p[:, 1] - (hip.y + 0.06 * sc), 0.0) / (0.32 * sc), 0.0, 1.0)
            dz = np.clip(((hip.z + 0.08 * sc) - p[:, 2]) / (0.18 * sc), 0.0, 1.0)
            side_gate = np.clip((sx - 0.06 * sc) / (0.07 * sc), 0.0, 1.0)
            u = dy * dz * side_gate
            caudo = 0.18 * (u * u * (3.0 - 2.0 * u))
            if caudo.any():
                W[idx] *= (1.0 - caudo)[:, None]
                W[idx, b_idx[f"thigh_{side}"]] += caudo

    # 6. CURSORIAL HINDLIMBS & FEET (strictly isolated by side!)
    for side, sgn, leg_r, foot_r in (
        ("l", 1.0, REGION_HIND_L, REGION_HIND_FOOT_L),
        ("r", -1.0, REGION_HIND_R, REGION_HIND_FOOT_R),
    ):
        l_mask = reg == leg_r
        if l_mask.any():
            idx = np.nonzero(l_mask)[0]
            p = pts[idx]
            leg_bones = [f"thigh_{side}", f"shin_{side}", f"foot_{side}"]
            wl = _softmax(p, bones, leg_bones, spread=0.090 * sc)
            hip = bones[f"thigh_{side}"][0]
            uz = np.clip((p[:, 2] - (hip.z - 0.18 * sc)) / (0.30 * sc), 0.0, 1.0)
            upper_b = 0.60 * (uz * uz * (3.0 - 2.0 * uz))
            sx = sgn * p[:, 0]
            ug_x = np.clip((abs(hip.x) + 0.02 * sc - sx) / (0.11 * sc), 0.0, 1.0)
            ug_z = np.clip((p[:, 2] - (hip.z - 0.26 * sc)) / (0.20 * sc), 0.0, 1.0)
            gu = ug_x * ug_z
            groin_b = 0.54 * (gu * gu * (3.0 - 2.0 * gu))
            pel_b = np.clip(np.maximum(upper_b, groin_b), 0.0, 0.62)
            for j, bname in enumerate(leg_bones):
                W[idx, b_idx[bname]] = wl[:, j] * (1.0 - pel_b)
            tail_sh = np.clip((p[:, 1] - (hip.y + 0.03 * sc)) / (0.24 * sc), 0.0, 0.45)
            W[idx, b_idx["pelvis"]] += pel_b * (1.0 - tail_sh)
            W[idx, b_idx["tail_01"]] += pel_b * tail_sh

        f_mask = reg == foot_r
        if f_mask.any():
            idx = np.nonzero(f_mask)[0]
            p = pts[idx]
            foot_bones = [f"shin_{side}", f"foot_{side}", f"toe_{side}"]
            wf = _softmax(p, bones, foot_bones, spread=0.060 * sc)
            for j, bname in enumerate(foot_bones):
                W[idx, b_idx[bname]] = wf[:, j]
            ball_y = bones[f"toe_{side}"][0].y
            toe_lock = np.clip(((ball_y - 0.02 * sc) - p[:, 1]) / (0.055 * sc), 0.0, 1.0)
            if toe_lock.any():
                W[idx] *= (1.0 - toe_lock)[:, None]
                W[idx, b_idx[f"toe_{side}"]] += toe_lock

    # 7. TINY VESTIGIAL ARMS (strictly isolated from ribcage except tiny glenoid collar!)
    for side, arm_r in (("l", REGION_FORE_L), ("r", REGION_FORE_R)):
        a_mask = reg == arm_r
        if a_mask.any():
            idx = np.nonzero(a_mask)[0]
            p = pts[idx]
            arm_bones = [f"arm_{side}", f"forearm_{side}", f"hand_{side}"]
            wa = _softmax(p, bones, arm_bones, spread=0.042 * sc)
            glenoid = np.asarray(bones[f"arm_{side}"][0])
            d_g = np.linalg.norm(p - glenoid, axis=1)
            chest_b = np.clip((0.065 * sc - d_g) / (0.055 * sc), 0.0, 0.45)
            for j, bname in enumerate(arm_bones):
                W[idx, b_idx[bname]] = wa[:, j] * (1.0 - chest_b)
            W[idx, b_idx["spine_02"]] += chest_b

    # Normalize strictly to <= 4 influences per vertex
    out = []
    for row in W:
        top = np.argsort(-row, kind="stable")[:MAX_INFLUENCES]
        kept = [(all_bones[i], float(row[i])) for i in top if row[i] >= MIN_WEIGHT]
        if not kept:
            best = int(np.argmax(row))
            kept = [(all_bones[best], 1.0)]
        total = sum(w for _, w in kept)
        out.append([(name, w / total) for name, w in kept])
    return out


def place_sockets(armature, body, bones):
    """Place unit-scale `socket_saddle` & `socket_rider` flush on `spine_01` (ART-007-I03)."""
    hip, chest = bones["spine_01"]
    station = hip + (chest - hip) * mounting.SEAT_ALONG
    scale = (chest - hip).length / 0.40
    top = None
    for reach in (0.03, 0.06, 0.12):
        near = [
            v.co.z
            for v in body.data.vertices
            if abs(v.co.x) < reach * scale and abs(v.co.y - station.y) < 0.035 * scale
        ]
        if near:
            top = max(near)
            break
    if top is None:
        top = station.z + 0.25
    bpy.context.view_layer.update()
    points = {
        "socket_saddle": Vector((0.0, station.y, top)),
        "socket_rider": Vector((0.0, station.y, top + mounting.SADDLE_SEAT_M)),
    }
    for name, point in points.items():
        sock = bpy.data.objects.new(name, None)
        bpy.context.collection.objects.link(sock)
        sock.parent = armature
        sock.parent_type, sock.parent_bone = "BONE", "spine_01"
        bpy.context.view_layer.update()
        sock.matrix_world = Matrix.Translation(point)
        bpy.context.view_layer.update()
        loc, rot, _ = (sock.matrix_parent_inverse @ sock.matrix_basis).decompose()
        sock.matrix_parent_inverse = Matrix()
        sock.location = loc
        sock.rotation_mode = "QUATERNION"
        sock.rotation_quaternion = rot.normalized()
        sock.scale = (1.0, 1.0, 1.0)
    return points


def rig_and_animate(root, body_obj, weights, bones, scale):
    """Create `carnotaurus_heavy_v1` armature, bind weights, place sockets & bake all 7 clips."""
    armature = rigging.create(root, bones, PARENTS, "Carnotaurus")
    body_obj.vertex_groups.clear()
    rigging.bind(body_obj, armature, weights, PARENTS, "Carnotaurus")
    sockets = place_sockets(armature, body_obj, bones)
    carno_motion.bake(armature, bones, scale)
    return armature, sockets
