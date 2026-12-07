"""Region-isolated semantic skin weights for Creature Realism Parasaurolophus (`parasaurolophus_crested_v1`).

Guarantees:
  - Exact compatibility with all 30 bones of `herbivore_mount_family.PARENTS`
  - Strict `<= 4` normalized influences per vertex (`>= 0.015`)
  - Rigid `head` ownership for skull, crest, upper duck-bill, eyes & palate (zero crest warping!)
  - Crisp `jaw` articulation for mandible, lower beak & tongue with unfolding pharynx rictus
  - Smooth v0.9.3-style hip & shoulder musculature blends (strictly gated below the saddle
    station so `socket_saddle` never deforms during locomotion!)
"""

import bmesh
import numpy as np

from generators import herbivore_mount_family as mount_family
from generators.creature_realism.herbivores.cage_ops import (
    EYELID_NOSTRIL_REGIONS,
    HEAD_RIGID_REGIONS,
    JAW_RIGID_REGIONS,
    REGION_BODY,
    REGION_CREST,
    REGION_CREST_RIM,
    REGION_FORE_FOOT_L,
    REGION_FORE_FOOT_R,
    REGION_FORE_L,
    REGION_FORE_R,
    REGION_HIND_FOOT_L,
    REGION_HIND_FOOT_R,
    REGION_HIND_L,
    REGION_HIND_R,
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
    proj = a + t[:, None] * ab
    return np.linalg.norm(pts - proj, axis=1)


def _softmax(pts, bones, names, spread):
    dists = np.stack([_seg_dist(pts, *bones[bn]) for bn in names], axis=1)
    dmin = dists.min(axis=1, keepdims=True)
    w = np.exp(-(dists - dmin) / max(spread, 1e-4))
    w /= np.maximum(w.sum(axis=1, keepdims=True), 1e-12)
    return w


def _vertex_regions(obj):
    bm = bmesh.new()
    bm.from_mesh(obj.data)
    layer = bm.faces.layers.int.get("cr_region")
    n = len(bm.verts)
    reg = np.zeros(n, dtype=np.int32)
    if layer is not None:
        prio = {
            REGION_ORAL_THROAT: 14,
            REGION_ORAL_LOWER: 13,
            REGION_ORAL_UPPER: 13,
            REGION_CREST_RIM: 12,
            REGION_CREST: 12,
        }
        for r in EYELID_NOSTRIL_REGIONS:
            prio[r] = 11
        for r in JAW_RIGID_REGIONS:
            prio.setdefault(r, 10)
        for r in HEAD_RIGID_REGIONS:
            prio.setdefault(r, 9)
        for r in (REGION_HIND_FOOT_L, REGION_HIND_FOOT_R, REGION_FORE_FOOT_L, REGION_FORE_FOOT_R):
            prio[r] = 7
        for r in (REGION_HIND_L, REGION_HIND_R, REGION_FORE_L, REGION_FORE_R):
            prio[r] = 6
        prio[REGION_TAIL] = 4
        prio[REGION_BODY] = 2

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


def compute_body_weights(body_obj, bones, landmarks, stage):
    """Compute anatomical region-isolated skin weights for Parasaurolophus."""
    mesh = body_obj.data
    n = len(mesh.vertices)
    pts = np.empty(n * 3, dtype=np.float64)
    mesh.vertices.foreach_get("co", pts)
    pts = pts.reshape((n, 3))
    reg = _vertex_regions(body_obj)

    all_bones = [bn for bn in mount_family.PARENTS if bn != "root"]
    b_idx = {bn: i for i, bn in enumerate(all_bones)}
    W = np.zeros((n, len(all_bones)), dtype=np.float64)
    sc = landmarks["scale"]
    sb = np.asarray(bones["head"][0])
    jaw_h = np.asarray(bones["jaw"][0])

    # 1. Rigid Head, Crest, Upper Beak, Eyelids, Nostrils & Palate -> `head` (gentle occiput blend to `neck_02`)
    head_mask = np.isin(reg, tuple(HEAD_RIGID_REGIONS))
    if head_mask.any():
        idx = np.nonzero(head_mask)[0]
        p = pts[idx]
        # Keep crest, palate, eyes & snout 100% rigid on `head`! Only soft-blend back of occiput cheek.
        is_strict = np.isin(reg[idx], (REGION_CREST, REGION_CREST_RIM, REGION_ORAL_UPPER, *EYELID_NOSTRIL_REGIONS))
        occ_blend = np.clip((p[:, 1] - (sb[1] - 0.02 * sc)) / (0.11 * sc), 0.0, 0.48)
        occ_blend = np.where(is_strict, 0.0, occ_blend)
        W[idx, b_idx["head"]] = 1.0 - occ_blend
        W[idx, b_idx["neck_02"]] = occ_blend

    # 2. Lower Jaw, Lower Beak & Oral Floor -> `jaw` (smooth throat blend behind jaw hinge)
    jaw_mask = np.isin(reg, tuple(JAW_RIGID_REGIONS))
    if jaw_mask.any():
        idx = np.nonzero(jaw_mask)[0]
        p = pts[idx]
        is_floor = reg[idx] == REGION_ORAL_LOWER
        thr_blend = np.clip((p[:, 1] - (jaw_h[1] + 0.01 * sc)) / (0.11 * sc), 0.0, 0.65)
        thr_blend = np.where(is_floor, np.clip(thr_blend, 0.0, 0.20), thr_blend)
        W[idx, b_idx["jaw"]] = 1.0 - thr_blend
        W[idx, b_idx["neck_02"]] = thr_blend

    # 3. Pharynx Cheek Rictus -> smooth head/jaw unfolding blend
    thr_mask = reg == REGION_ORAL_THROAT
    if thr_mask.any():
        idx = np.nonzero(thr_mask)[0]
        p = pts[idx]
        z_frac = np.clip((p[:, 2] - (jaw_h[2] + 0.02 * sc)) / (0.09 * sc), 0.15, 0.85)
        W[idx, b_idx["head"]] = z_frac
        W[idx, b_idx["jaw"]] = 1.0 - z_frac

    # 4. Axial Body (Pelvis, Spine, Chest, Neck) + smooth v0.9.3 hip/shoulder muscle follow (saddle-safe!)
    body_mask = reg == REGION_BODY
    if body_mask.any():
        idx = np.nonzero(body_mask)[0]
        p = pts[idx]
        chain = ["pelvis", "spine_01", "spine_02", "neck_01", "neck_02", "tail_01"]
        wb = _softmax(p, bones, chain, spread=0.145 * sc)
        for j, bn in enumerate(chain):
            W[idx, b_idx[bn]] = wb[:, j]

        sp1_z = bones["spine_01"][0].z
        for side, sgn in (("l", 1.0), ("r", -1.0)):
            # Smooth localized hip/gluteal follow strictly below & behind saddle!
            hip = bones[f"thigh_{side}"][0]
            sx = sgn * p[:, 0]
            d2 = (
                ((sx - abs(hip.x)) / (0.16 * sc)) ** 2
                + ((p[:, 1] - (hip.y + 0.02 * sc)) / (0.28 * sc)) ** 2
                + ((p[:, 2] - hip.z) / (0.24 * sc)) ** 2
            )
            u = np.clip(1.0 - np.sqrt(d2), 0.0, 1.0)
            side_g = np.clip((sx - 0.04 * sc) / (0.06 * sc), 0.0, 1.0)
            dorsal_g = np.clip((sp1_z + 0.04 * sc - p[:, 2]) / (0.12 * sc), 0.0, 1.0)
            saddle_g = np.clip((p[:, 1] - 0.16 * sc) / (0.14 * sc), 0.0, 1.0)
            follow = 0.28 * (u * u * (3.0 - 2.0 * u)) * side_g * dorsal_g * saddle_g
            if follow.any():
                W[idx] *= (1.0 - follow)[:, None]
                W[idx, b_idx[f"thigh_{side}"]] += follow

            # Smooth localized shoulder follow strictly ahead of saddle!
            glen = bones[f"upperarm_{side}"][0]
            d2s = (
                ((sx - abs(glen.x)) / (0.15 * sc)) ** 2
                + ((p[:, 1] - glen.y) / (0.24 * sc)) ** 2
                + ((p[:, 2] - glen.z) / (0.22 * sc)) ** 2
            )
            us = np.clip(1.0 - np.sqrt(d2s), 0.0, 1.0)
            front_g = np.clip((-0.18 * sc - p[:, 1]) / (0.14 * sc), 0.0, 1.0)
            s_follow = 0.26 * (us * us * (3.0 - 2.0 * us)) * side_g * front_g
            if s_follow.any():
                W[idx] *= (1.0 - s_follow)[:, None]
                W[idx, b_idx[f"upperarm_{side}"]] += s_follow

    # 5. Tail -> smooth 6-bone tail chain + subtle caudofemoralis follow at lower tail base
    tail_mask = reg == REGION_TAIL
    if tail_mask.any():
        idx = np.nonzero(tail_mask)[0]
        p = pts[idx]
        chain = ["pelvis", "tail_01", "tail_02", "tail_03", "tail_04", "tail_05", "tail_06"]
        wt = _softmax(p, bones, chain, spread=0.18 * sc)
        for j, bn in enumerate(chain):
            W[idx, b_idx[bn]] = wt[:, j]

    # 6. Hindlimbs & 3-Toed Feet (strictly ipsilateral!)
    for side, sgn, leg_r, foot_r in (
        ("l", 1.0, REGION_HIND_L, REGION_HIND_FOOT_L),
        ("r", -1.0, REGION_HIND_R, REGION_HIND_FOOT_R),
    ):
        l_mask = reg == leg_r
        if l_mask.any():
            idx = np.nonzero(l_mask)[0]
            p = pts[idx]
            lbones = [f"thigh_{side}", f"shin_{side}", f"foot_{side}"]
            wl = _softmax(p, bones, lbones, spread=0.092 * sc)
            hip = bones[f"thigh_{side}"][0]
            uz = np.clip((p[:, 2] - (hip.z - 0.19 * sc)) / (0.30 * sc), 0.0, 1.0)
            upper_b = 0.58 * (uz * uz * (3.0 - 2.0 * uz))
            sx = sgn * p[:, 0]
            ug_x = np.clip((abs(hip.x) + 0.02 * sc - sx) / (0.11 * sc), 0.0, 1.0)
            ug_z = np.clip((p[:, 2] - (hip.z - 0.28 * sc)) / (0.20 * sc), 0.0, 1.0)
            gu = ug_x * ug_z
            groin_b = 0.52 * (gu * gu * (3.0 - 2.0 * gu))
            pel_b = np.clip(np.maximum(upper_b, groin_b), 0.0, 0.62)
            for j, bn in enumerate(lbones):
                W[idx, b_idx[bn]] = wl[:, j] * (1.0 - pel_b)
            tail_share = np.clip((p[:, 1] - (hip.y + 0.02 * sc)) / (0.24 * sc), 0.0, 0.45)
            W[idx, b_idx["pelvis"]] += pel_b * (1.0 - tail_share)
            W[idx, b_idx["tail_01"]] += pel_b * tail_share

        f_mask = reg == foot_r
        if f_mask.any():
            idx = np.nonzero(f_mask)[0]
            p = pts[idx]
            fbones = [f"shin_{side}", f"foot_{side}", f"toe_{side}"]
            wf = _softmax(p, bones, fbones, spread=0.062 * sc)
            for j, bn in enumerate(fbones):
                W[idx, b_idx[bn]] = wf[:, j]
            ball = bones[f"toe_{side}"][0]
            toe_lock = np.clip((ball.y - 0.02 * sc - p[:, 1]) / (0.06 * sc), 0.0, 1.0)
            if toe_lock.any():
                W[idx] *= (1.0 - toe_lock)[:, None]
                W[idx, b_idx[f"toe_{side}"]] += toe_lock

    # 7. Forelimbs & Hoofed Mittens (strictly ipsilateral!)
    for side, sgn, arm_r, ffoot_r in (
        ("l", 1.0, REGION_FORE_L, REGION_FORE_FOOT_L),
        ("r", -1.0, REGION_FORE_R, REGION_FORE_FOOT_R),
    ):
        a_mask = reg == arm_r
        if a_mask.any():
            idx = np.nonzero(a_mask)[0]
            p = pts[idx]
            abones = [f"upperarm_{side}", f"forearm_{side}", f"hand_{side}"]
            wa = _softmax(p, bones, abones, spread=0.078 * sc)
            glen = bones[f"upperarm_{side}"][0]
            uz = np.clip((p[:, 2] - (glen.z - 0.14 * sc)) / (0.24 * sc), 0.0, 1.0)
            sh_b = 0.56 * (uz * uz * (3.0 - 2.0 * uz))
            for j, bn in enumerate(abones):
                W[idx, b_idx[bn]] = wa[:, j] * (1.0 - sh_b)
            W[idx, b_idx["spine_02"]] += sh_b

        ff_mask = reg == ffoot_r
        if ff_mask.any():
            idx = np.nonzero(ff_mask)[0]
            p = pts[idx]
            ffbones = [f"forearm_{side}", f"hand_{side}", f"finger_{side}"]
            wff = _softmax(p, bones, ffbones, spread=0.050 * sc)
            for j, bn in enumerate(ffbones):
                W[idx, b_idx[bn]] = wff[:, j]
            palm = bones[f"finger_{side}"][0]
            f_lock = np.clip((palm.y - 0.015 * sc - p[:, 1]) / (0.045 * sc), 0.0, 1.0)
            if f_lock.any():
                W[idx] *= (1.0 - f_lock)[:, None]
                W[idx, b_idx[f"finger_{side}"]] += f_lock

    # Strictly normalize to <= 4 influences summing to 1.0000 (`ART-005-I05`)!
    result = []
    for row in W:
        order = np.argsort(-row, kind="stable")[:MAX_INFLUENCES]
        kept = [(all_bones[i], float(row[i])) for i in order if row[i] > 0.0]
        if not kept:
            kept = [("pelvis", 1.0)]
        tot = sum(w for _, w in kept)
        kept = [(bn, w / tot) for bn, w in kept if w / tot >= MIN_WEIGHT]
        if not kept:
            kept = [(all_bones[order[0]], 1.0)]
        tot = sum(w for _, w in kept)
        result.append([(bn, w / tot) for bn, w in kept])
    return result
