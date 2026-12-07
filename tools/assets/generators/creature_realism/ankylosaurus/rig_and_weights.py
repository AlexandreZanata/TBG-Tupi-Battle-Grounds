"""Exact `ankylosaurus_tank_v1` 26-bone rig, semantic skin weights, sockets & clips (CR05).

Preserves 100% compatibility with existing gameplay, `ankylosaurus_saddle`, and locomotion:
  - Identical 26 bones & hierarchy (`ankylosaurus_family.PARENTS`)
  - Region-isolated semantic weights (`<= 4` influences, `>= 0.015`, rigid bony tail club on
    `tail_03`, smooth carapace spine transitions keeping `spine_01` saddle cradle rock-solid!)
  - Exact unit-scale `socket_saddle` & `socket_rider` on `spine_01` (`hip.lerp(chest, 0.96)`)
  - Directly reuses `generators.ankylosaurus.motion.bake` (all 8 tank clips & speeds!)
"""

import bmesh
import bpy
import numpy as np
from mathutils import Matrix, Vector

from generators import mounting
from generators.ankylosaurus_family import PARENTS
from generators.creature_realism.herbivores.cage_ops import (
    EYELID_NOSTRIL_REGIONS,
    HEAD_RIGID_REGIONS,
    JAW_RIGID_REGIONS,
    REGION_BEAK_LOWER,
    REGION_BEAK_UPPER,
    REGION_BODY,
    REGION_EYELID,
    REGION_FORE_FOOT_L,
    REGION_FORE_FOOT_R,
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
            REGION_BEAK_UPPER: 9,
            REGION_BEAK_LOWER: 9,
            REGION_JAW: 8,
            REGION_HEAD: 7,
            REGION_HIND_FOOT_L: 6,
            REGION_HIND_FOOT_R: 6,
            REGION_FORE_FOOT_L: 6,
            REGION_FORE_FOOT_R: 6,
            REGION_HIND_L: 5,
            REGION_HIND_R: 5,
            REGION_FORE_L: 5,
            REGION_FORE_R: 5,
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
    club_neck_y = float(lm["club_neck_y"])

    all_bones = [name for name in PARENTS if name != "root"]
    b_idx = {name: i for i, name in enumerate(all_bones)}
    W = np.zeros((n, len(all_bones)), dtype=np.float64)

    # 1. ARMORED SKULL, 4 HORNS, UPPER BEAK, EYES & PALATE -> rigid `head` (soft occiput blend to `neck`)
    head_mask = np.isin(reg, tuple(HEAD_RIGID_REGIONS))
    if head_mask.any():
        idx = np.nonzero(head_mask)[0]
        p = pts[idx]
        neck_b = np.clip((p[:, 1] - (sb_y - 0.025 * sc)) / (0.055 * sc), 0.0, 0.50)
        rigid_only = np.isin(reg[idx], (REGION_ORAL_UPPER, REGION_HORN, REGION_HORN_BASE, REGION_BEAK_UPPER, *EYELID_NOSTRIL_REGIONS))
        neck_b = np.where(rigid_only, 0.0, neck_b)
        W[idx, b_idx["head"]] = 1.0 - neck_b
        W[idx, b_idx["neck"]] = neck_b

    # 2. LOWER JAW, LOWER BEAK & ORAL FLOOR -> rigid `jaw` (soft throat blend behind hinge)
    jaw_mask = np.isin(reg, tuple(JAW_RIGID_REGIONS))
    if jaw_mask.any():
        idx = np.nonzero(jaw_mask)[0]
        p = pts[idx]
        rigid_j = np.isin(reg[idx], (REGION_BEAK_LOWER, REGION_ORAL_LOWER))
        thr_b = np.clip((p[:, 1] - (jaw_hinge_y - 0.015 * sc)) / (0.065 * sc), 0.0, 0.65)
        thr_b = np.where(rigid_j, 0.0, thr_b)
        W[idx, b_idx["jaw"]] = 1.0 - thr_b
        W[idx, b_idx["neck"]] = thr_b

    # 3. PHARYNX RICTUS -> smooth vertical hinge blend (`head` <-> `jaw`)
    thr_mask = reg == REGION_ORAL_THROAT
    if thr_mask.any():
        idx = np.nonzero(thr_mask)[0]
        p = pts[idx]
        zf = np.clip((p[:, 2] - (jaw_hinge_z - 0.02 * sc)) / (0.04 * sc), 0.15, 0.85)
        W[idx, b_idx["head"]] = zf
        W[idx, b_idx["jaw"]] = 1.0 - zf

    # 4. LIVING-FORTRESS CARAPACE & NECK -> rigid armored axial chain (`pelvis`, `spine_01`, `spine_02`, `neck`)
    body_mask = reg == REGION_BODY
    if body_mask.any():
        idx = np.nonzero(body_mask)[0]
        p = pts[idx]
        chain = ["pelvis", "spine_01", "spine_02", "neck", "tail_01"]
        wb = _softmax(p, bones, chain, spread=0.085 * sc)
        for j, bname in enumerate(chain):
            W[idx, b_idx[bname]] = wb[:, j]

    # 5. ARMORED TAIL HANDLE & RIGID BONY TAIL CLUB (`tail_01`, `tail_02`, `tail_03`)
    tail_mask = reg == REGION_TAIL
    if tail_mask.any():
        idx = np.nonzero(tail_mask)[0]
        p = pts[idx]
        chain = ["pelvis", "tail_01", "tail_02", "tail_03"]
        wt = _softmax(p, bones, chain, spread=0.075 * sc)
        for j, bname in enumerate(chain):
            W[idx, b_idx[bname]] = wt[:, j]
        # Lock bony war club rigidly onto `tail_03` so it NEVER rubber-bends during AoE sweeps!
        club_lock = np.clip((p[:, 1] - (club_neck_y - 0.01 * sc)) / (0.035 * sc), 0.0, 1.0)
        if club_lock.any():
            W[idx] *= (1.0 - club_lock)[:, None]
            W[idx, b_idx["tail_03"]] += club_lock

    # 6. FOUR COLUMNAR PILLAR LEGS & ELEPHANTINE TANK FEET (strictly isolated per limb!)
    limb_specs = (
        ("hind", "l", REGION_HIND_L, REGION_HIND_FOOT_L, "pelvis", ("thigh_l", "shin_l", "foot_l", "toe_l")),
        ("hind", "r", REGION_HIND_R, REGION_HIND_FOOT_R, "pelvis", ("thigh_r", "shin_r", "foot_r", "toe_r")),
        ("fore", "l", REGION_FORE_L, REGION_FORE_FOOT_L, "spine_02", ("upperarm_l", "forearm_l", "hand_l", "finger_l")),
        ("fore", "r", REGION_FORE_R, REGION_FORE_FOOT_R, "spine_02", ("upperarm_r", "forearm_r", "hand_r", "finger_r")),
    )
    for _, _, leg_r, foot_r, root_b, (b_up, b_lo, b_ft, b_to) in limb_specs:
        l_mask = reg == leg_r
        if l_mask.any():
            idx = np.nonzero(l_mask)[0]
            p = pts[idx]
            wl = _softmax(p, bones, [b_up, b_lo, b_ft], spread=0.055 * sc)
            j_top = bones[b_up][0]
            uz = np.clip((p[:, 2] - (j_top.z - 0.08 * sc)) / (0.14 * sc), 0.0, 1.0)
            root_b_w = 0.56 * (uz * uz * (3.0 - 2.0 * uz))
            for j, bname in enumerate((b_up, b_lo, b_ft)):
                W[idx, b_idx[bname]] = wl[:, j] * (1.0 - root_b_w)
            W[idx, b_idx[root_b]] += root_b_w

        f_mask = reg == foot_r
        if f_mask.any():
            idx = np.nonzero(f_mask)[0]
            p = pts[idx]
            wf = _softmax(p, bones, [b_lo, b_ft, b_to], spread=0.040 * sc)
            for j, bname in enumerate((b_lo, b_ft, b_to)):
                W[idx, b_idx[bname]] = wf[:, j]
            ball_y = bones[b_to][0].y
            toe_lock = np.clip(((ball_y - 0.015 * sc) - p[:, 1]) / (0.040 * sc), 0.0, 1.0)
            if toe_lock.any():
                W[idx] *= (1.0 - toe_lock)[:, None]
                W[idx, b_idx[b_to]] += toe_lock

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
    """Place unit-scale `socket_saddle` & `socket_rider` flush in the dorsal saddle cradle (ART-007-I03)."""
    hip, chest = bones["spine_01"]
    station = hip.lerp(chest, 0.96)
    top = None
    for reach in (0.04, 0.08, 0.14):
        near = [
            v.co.z
            for v in body.data.vertices
            if abs(v.co.x) < reach and abs(v.co.y - station.y) < 0.05
        ]
        if near:
            top = max(near)
            break
    if top is None:
        top = station.z + 0.28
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
