"""Region-isolated semantic skin weights for the Frontier Fauna Game Rigs (ADR-0069).

Rigid skull / mandible / keratin, a smooth axial chain (pelvis -> spine -> neck, pelvis ->
tail), strictly ipsilateral limbs with hip, groin and shoulder follow zones, and feet that
lock to the toe / finger bones past the ball. Spreads scale with the local limb or body
size; every vertex keeps at most four normalised influences of at least 0.015.
"""

import bmesh
import numpy as np

from generators.creature_realism.herbivores.cage_ops import (EYELID_NOSTRIL_REGIONS, REGION_BEAK_LOWER,
                                                              REGION_BEAK_UPPER, REGION_BODY, REGION_CREST,
                                                              REGION_CREST_RIM, REGION_FORE_FOOT_L, REGION_FORE_FOOT_R,
                                                              REGION_FORE_L, REGION_FORE_R, REGION_FRILL,
                                                              REGION_FRILL_RIM, REGION_HEAD, REGION_HIND_FOOT_L,
                                                              REGION_HIND_FOOT_R, REGION_HIND_L, REGION_HIND_R,
                                                              REGION_HORN, REGION_HORN_BASE, REGION_JAW,
                                                              REGION_ORAL_LOWER, REGION_ORAL_THROAT, REGION_ORAL_UPPER,
                                                              REGION_TAIL)
from generators.frontier_fauna_family import parents as _parents

from .head import REGION_EAR, REGION_TRUNK

MAX_INFLUENCES = 4
MIN_WEIGHT = 0.015
HEAD_RIGID = (REGION_HEAD, REGION_BEAK_UPPER, REGION_ORAL_UPPER, *EYELID_NOSTRIL_REGIONS, REGION_HORN,
              REGION_HORN_BASE, REGION_CREST, REGION_CREST_RIM, REGION_FRILL, REGION_FRILL_RIM, REGION_EAR, REGION_TRUNK)
JAW_RIGID = (REGION_JAW, REGION_BEAK_LOWER, REGION_ORAL_LOWER)


def _seg_dist(pts, head, tail):
    a = np.asarray(head, dtype=np.float64)
    b = np.asarray(tail, dtype=np.float64)
    ab = b - a
    t = np.clip(((pts - a) @ ab) / max(float(ab @ ab), 1e-12), 0.0, 1.0)
    return np.linalg.norm(pts - (a + t[:, None] * ab), axis=1)


def _softmax(pts, bones, names, spread):
    d = np.stack([_seg_dist(pts, *bones[b]) for b in names], axis=1)
    w = np.exp(-(d - d.min(axis=1, keepdims=True)) / max(spread, 1e-4))
    return w / np.maximum(w.sum(axis=1, keepdims=True), 1e-12)


def vertex_regions(obj):
    bm = bmesh.new()
    bm.from_mesh(obj.data)
    layer = bm.faces.layers.int.get("cr_region")
    n = len(bm.verts)
    reg = np.zeros(n, dtype=np.int32)
    if layer is not None:
        prio = {REGION_ORAL_THROAT: 14, REGION_ORAL_LOWER: 13, REGION_ORAL_UPPER: 13}
        for r in EYELID_NOSTRIL_REGIONS:
            prio[r] = 11
        for r in JAW_RIGID:
            prio.setdefault(r, 10)
        for r in HEAD_RIGID:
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


def _smooth(u):
    u = np.clip(u, 0.0, 1.0)
    return u * u * (3.0 - 2.0 * u)


def compute(body_obj, bones, marks):
    mesh = body_obj.data
    n = len(mesh.vertices)
    pts = np.empty(n * 3)
    mesh.vertices.foreach_get("co", pts)
    pts = pts.reshape((n, 3))
    reg = vertex_regions(body_obj)
    plan = marks["plan"]
    spec = marks["spec"]
    sc = marks["scale"]
    parents = _parents(plan, 6)
    names = [b for b in parents if b != "root"]
    bi = {b: i for i, b in enumerate(names)}
    W = np.zeros((n, len(names)))
    sb = np.asarray(bones["head"][0])
    jaw_h = np.asarray(bones["jaw"][0])
    hd = marks["head_depth"]
    hlen = marks["head_len"]
    hip_r = spec["limbs"]["hind"]["thigh"][0] * sc
    arm_r = spec["limbs"]["fore"]["arm"][0] * sc
    body_r = max(spec["body"]["belly"][0], spec["body"]["hip"][0]) * sc
    fore = ("arm", "forearm", "hand") if plan == "biped" else ("upperarm", "forearm", "hand", "finger")
    # Skull-space depth along the head axis decides how far the occiput blends into the neck.
    fwd = np.asarray(marks["head_fwd"])

    m = np.isin(reg, HEAD_RIGID)
    if m.any():
        idx = np.nonzero(m)[0]
        along = (pts[idx] - sb) @ fwd
        strict = np.isin(reg[idx], (REGION_ORAL_UPPER, *EYELID_NOSTRIL_REGIONS, REGION_HORN, REGION_TRUNK))
        blend = np.clip((0.06 * hlen - along) / (0.30 * hlen), 0.0, 0.5)
        blend = np.where(strict, 0.0, blend)
        frill = np.isin(reg[idx], (REGION_FRILL, REGION_FRILL_RIM))
        blend = np.where(frill, np.clip(blend, 0.0, 0.15), blend)
        W[idx, bi["head"]] = 1.0 - blend
        W[idx, bi["neck_02"]] = blend
    m = np.isin(reg, JAW_RIGID)
    if m.any():
        idx = np.nonzero(m)[0]
        along = (pts[idx] - jaw_h) @ fwd
        blend = np.clip((-along + 0.02 * hlen) / (0.25 * hlen), 0.0, 0.6)
        blend = np.where(reg[idx] == REGION_ORAL_LOWER, np.clip(blend, 0.0, 0.2), blend)
        W[idx, bi["jaw"]] = 1.0 - blend
        W[idx, bi["neck_02"]] = blend
    m = reg == REGION_ORAL_THROAT
    if m.any():
        idx = np.nonzero(m)[0]
        zf = np.clip((pts[idx, 2] - (jaw_h[2] + 0.05 * hd)) / (0.45 * hd), 0.15, 0.85)
        W[idx, bi["head"]] = zf
        W[idx, bi["jaw"]] = 1.0 - zf

    m = reg == REGION_BODY
    if m.any():
        idx = np.nonzero(m)[0]
        p = pts[idx]
        chain = ["pelvis", "spine_01", "spine_02", "neck_01", "neck_02", "head", "tail_01"]
        wb = _softmax(p, bones, chain, spread=0.35 * body_r)
        for j, b in enumerate(chain):
            W[idx, bi[b]] = wb[:, j]
        for side, sgn in (("l", 1.0), ("r", -1.0)):
            sx = sgn * p[:, 0]
            side_g = np.clip((sx - 0.2 * body_r) / (0.3 * body_r), 0.0, 1.0)
            hip = bones[f"thigh_{side}"][0]
            d2 = (((sx - abs(hip.x)) / (1.0 * hip_r)) ** 2 + ((p[:, 1] - hip.y) / (1.6 * hip_r)) ** 2
                  + ((p[:, 2] - hip.z) / (1.4 * hip_r)) ** 2)
            follow = 0.30 * _smooth(1.0 - np.sqrt(d2)) * side_g
            W[idx] *= (1.0 - follow)[:, None]
            W[idx, bi[f"thigh_{side}"]] += follow
            glen = bones[f"{fore[0]}_{side}"][0]
            d2 = (((sx - abs(glen.x)) / (1.0 * arm_r)) ** 2 + ((p[:, 1] - glen.y) / (1.6 * arm_r)) ** 2
                  + ((p[:, 2] - glen.z) / (1.4 * arm_r)) ** 2)
            follow = (0.18 if plan == "biped" else 0.28) * _smooth(1.0 - np.sqrt(d2)) * side_g
            W[idx] *= (1.0 - follow)[:, None]
            W[idx, bi[f"{fore[0]}_{side}"]] += follow

    m = reg == REGION_TAIL
    if m.any():
        idx = np.nonzero(m)[0]
        chain = ["pelvis"] + [f"tail_{k:02d}" for k in range(1, 7)]
        tr = spec["body"]["tail"][0] * sc
        wt = _softmax(pts[idx], bones, chain, spread=0.45 * tr)
        for j, b in enumerate(chain):
            W[idx, bi[b]] = wt[:, j]

    for side, sgn, leg_r, foot_r in (("l", 1.0, REGION_HIND_L, REGION_HIND_FOOT_L),
                                      ("r", -1.0, REGION_HIND_R, REGION_HIND_FOOT_R)):
        m = reg == leg_r
        if m.any():
            idx = np.nonzero(m)[0]
            p = pts[idx]
            lb = [f"thigh_{side}", f"shin_{side}", f"foot_{side}"]
            wl = _softmax(p, bones, lb, spread=0.35 * hip_r)
            hip = bones[f"thigh_{side}"][0]
            upper = 0.55 * _smooth((p[:, 2] - (hip.z - 0.9 * hip_r)) / (1.4 * hip_r))
            sx = sgn * p[:, 0]
            groin = 0.5 * _smooth(np.clip((abs(hip.x) + 0.1 * hip_r - sx) / (0.8 * hip_r), 0, 1)
                                  * np.clip((p[:, 2] - (hip.z - 1.4 * hip_r)) / (1.0 * hip_r), 0, 1))
            pel = np.clip(np.maximum(upper, groin), 0.0, 0.6)
            for j, b in enumerate(lb):
                W[idx, bi[b]] = wl[:, j] * (1.0 - pel)
            tail_share = np.clip((p[:, 1] - hip.y) / (1.6 * hip_r), 0.0, 0.4)
            W[idx, bi["pelvis"]] += pel * (1.0 - tail_share)
            W[idx, bi["tail_01"]] += pel * tail_share
        m = reg == foot_r
        if m.any():
            idx = np.nonzero(m)[0]
            p = pts[idx]
            fb = [f"shin_{side}", f"foot_{side}", f"toe_{side}"]
            wf = _softmax(p, bones, fb, spread=0.25 * hip_r)
            for j, b in enumerate(fb):
                W[idx, bi[b]] = wf[:, j]
            ball = bones[f"toe_{side}"][0]
            lock = np.clip((ball.y - 0.1 * hip_r - p[:, 1]) / (0.4 * hip_r), 0.0, 1.0)
            W[idx] *= (1.0 - lock)[:, None]
            W[idx, bi[f"toe_{side}"]] += lock

    for side, sgn, arm_reg, ff_reg in (("l", 1.0, REGION_FORE_L, REGION_FORE_FOOT_L),
                                        ("r", -1.0, REGION_FORE_R, REGION_FORE_FOOT_R)):
        m = reg == arm_reg
        if m.any():
            idx = np.nonzero(m)[0]
            p = pts[idx]
            ab = [f"{fore[0]}_{side}", f"{fore[1]}_{side}", f"{fore[2]}_{side}"]
            wa = _softmax(p, bones, ab, spread=0.35 * arm_r)
            glen = bones[ab[0]][0]
            shb = 0.5 * _smooth((p[:, 2] - (glen.z - 0.8 * arm_r)) / (1.4 * arm_r))
            for j, b in enumerate(ab):
                W[idx, bi[b]] = wa[:, j] * (1.0 - shb)
            W[idx, bi["spine_02"]] += shb
        m = reg == ff_reg
        if m.any():
            idx = np.nonzero(m)[0]
            p = pts[idx]
            if plan == "biped":
                W[idx, bi[f"hand_{side}"]] = 1.0
                continue
            fb = [f"forearm_{side}", f"hand_{side}", f"finger_{side}"]
            wf = _softmax(p, bones, fb, spread=0.25 * arm_r)
            for j, b in enumerate(fb):
                W[idx, bi[b]] = wf[:, j]
            palm = bones[f"finger_{side}"][0]
            lock = np.clip((palm.y - 0.1 * arm_r - p[:, 1]) / (0.4 * arm_r), 0.0, 1.0)
            W[idx] *= (1.0 - lock)[:, None]
            W[idx, bi[f"finger_{side}"]] += lock

    out = []
    for row in W:
        order = np.argsort(-row, kind="stable")[:MAX_INFLUENCES]
        kept = [(names[i], float(row[i])) for i in order if row[i] > 0.0]
        if not kept:
            kept = [("pelvis", 1.0)]
        tot = sum(w for _, w in kept)
        kept = [(b, w / tot) for b, w in kept if w / tot >= MIN_WEIGHT] or [(kept[0][0], 1.0)]
        tot = sum(w for _, w in kept)
        out.append([(b, w / tot) for b, w in kept])
    return out
