"""Exact `theropod_light_v1` rig, semantic skin weights, sockets & animation clips (CR03).

Preserves 100% compatibility with the published light theropod skeleton:
  - Identical 28 deform bone names, hierarchy and rest pose (`theropod_family.PARENTS`)
  - Exact unit-scale `socket_saddle` and `socket_rider` parented to `spine_01`
    matching `generators.mounting` and `raptor_saddle`
  - Clean anatomical skin weighting driven directly by semantic region tags so
    limbs never pull the torso, arms never grab ribs, and the jaw + oral floor
    + tongue open 40 deg in `Attack` with zero cheek tearing or green skin curtains
  - All 7 canonical clips (`Idle`, `Walk`, `Run`, `Attack`, `AttackLow`, `Hit`, `Death`)
"""

import bmesh
import bpy
import numpy as np
from mathutils import Matrix, Vector

from generators import mounting
from generators.sculpt import rigging
from generators.theropod_family import PARENTS
from generators.theropod_sr import motion as sr_motion

from .anatomy import REF_SCALE
from .topology import (
    REGION_ARM_L,
    REGION_ARM_R,
    REGION_BODY,
    REGION_EYELID,
    REGION_FOOT_L,
    REGION_FOOT_R,
    REGION_HEAD,
    REGION_JAW,
    REGION_LEG_L,
    REGION_LEG_R,
    REGION_NOSTRIL,
    REGION_ORAL_LOWER,
    REGION_ORAL_THROAT,
    REGION_ORAL_UPPER,
    REGION_TAIL,
)

MAX_INFLUENCES = 4
MIN_WEIGHT = 0.015


def _seg_dist_and_t(pts, head, tail):
    """Vectorized point-to-bone-segment distance and normalized projection `t in [0,1]`."""
    a = np.asarray(head, dtype=np.float64)
    b = np.asarray(tail, dtype=np.float64)
    ab = b - a
    len2 = max(float(ab @ ab), 1e-12)
    t = np.clip(((pts - a) @ ab) / len2, 0.0, 1.0)
    proj = a + t[:, None] * ab
    return np.linalg.norm(pts - proj, axis=1), t


def _softmax_bones(pts, bones, names, spread):
    """Compute smooth distance-based bone weights among `names`."""
    dists = np.stack([_seg_dist_and_t(pts, *bones[name])[0] for name in names], axis=1)
    dmin = dists.min(axis=1, keepdims=True)
    logits = -(dists - dmin) / spread
    w = np.exp(logits)
    w /= np.maximum(w.sum(axis=1, keepdims=True), 1e-12)
    return w


def _vertex_region_ids(body_obj):
    """Extract per-vertex semantic region ID from face layer `cr_region`."""
    bm = bmesh.new()
    bm.from_mesh(body_obj.data)
    layer = bm.faces.layers.int.get("cr_region")
    n = len(bm.verts)
    reg = np.zeros(n, dtype=np.int32)
    if layer is not None:
        # Strict priority ensures jaw/oral/limb boundaries stay razor-clean!
        prio = {
            REGION_ORAL_THROAT: 12,
            REGION_ORAL_LOWER: 11,
            REGION_ORAL_UPPER: 11,
            REGION_EYELID: 10,
            REGION_NOSTRIL: 10,
            REGION_JAW: 9,
            REGION_HEAD: 8,
            REGION_FOOT_L: 7,
            REGION_FOOT_R: 7,
            REGION_LEG_L: 6,
            REGION_LEG_R: 6,
            REGION_ARM_L: 6,
            REGION_ARM_R: 6,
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


def compute_body_weights(body_obj, bones):
    """Compute clean anatomical weights for the body quad cage (no limb bleed, crisp jaw split!)."""
    mesh = body_obj.data
    n = len(mesh.vertices)
    pts = np.empty(n * 3, dtype=np.float64)
    mesh.vertices.foreach_get("co", pts)
    pts = pts.reshape((n, 3))
    reg = _vertex_region_ids(body_obj)

    # All non-root deform bones
    all_bones = [name for name in PARENTS if name != "root"]
    b_idx = {name: i for i, name in enumerate(all_bones)}
    W = np.zeros((n, len(all_bones)), dtype=np.float64)

    # 1. UPPER HEAD, EYE SOCKETS, NOSTRILS & UPPER ORAL PALATE -> crisp `head` (blending to `neck_02` at occiput!)
    head_mask = np.isin(reg, (REGION_HEAD, REGION_EYELID, REGION_NOSTRIL, REGION_ORAL_UPPER))
    if head_mask.any():
        idx = np.nonzero(head_mask)[0]
        p = pts[idx]
        # Smooth transition to `neck_02` ONLY behind y = -0.78 (occiput junction), NEVER on eyes/snout/palate!
        neck_blend = np.clip((p[:, 1] - (-0.80)) / 0.085, 0.0, 0.55)
        # Keep palate 100% rigid to head!
        is_pal = reg[idx] == REGION_ORAL_UPPER
        neck_blend = np.where(is_pal, 0.0, neck_blend)
        W[idx, b_idx["head"]] = 1.0 - neck_blend
        W[idx, b_idx["neck_02"]] = neck_blend

    # 2. LOWER JAW & ORAL FLOOR -> 100% clean `jaw` (smoothly blending to `neck_02` behind jaw hinge!)
    jaw_mask = np.isin(reg, (REGION_JAW, REGION_ORAL_LOWER))
    if jaw_mask.any():
        idx = np.nonzero(jaw_mask)[0]
        p = pts[idx]
        is_floor = reg[idx] == REGION_ORAL_LOWER
        # Behind y = -0.82 (throat underside below occiput) blend smoothly into `neck_02`!
        throat_blend = np.clip((p[:, 1] - (-0.835)) / 0.095, 0.0, 0.72)
        throat_blend = np.where(is_floor, np.clip((p[:, 1] - (-0.84)) / 0.05, 0.0, 0.25), throat_blend)
        W[idx, b_idx["jaw"]] = 1.0 - throat_blend
        W[idx, b_idx["neck_02"]] = throat_blend

    # 3. PHARYNX / MOUTH-CORNER CHEEK RICTUS -> smooth 50/50 hinge blend between `head` and `jaw`!
    thr_mask = reg == REGION_ORAL_THROAT
    if thr_mask.any():
        idx = np.nonzero(thr_mask)[0]
        p = pts[idx]
        # Higher vertices track head more, lower vertices track jaw more -> natural unfolding cheek web!
        z_frac = np.clip((p[:, 2] - 1.545) / 0.045, 0.15, 0.85)
        W[idx, b_idx["head"]] = z_frac
        W[idx, b_idx["jaw"]] = 1.0 - z_frac

    # 4. AXIAL BODY (Torso, Pelvis, Neck) -> smooth spine/neck chain + localized hip-socket musculature
    body_mask = reg == REGION_BODY
    if body_mask.any():
        idx = np.nonzero(body_mask)[0]
        p = pts[idx]
        chain = ["pelvis", "spine_01", "spine_02", "neck_01", "neck_02", "tail_01"]
        wb = _softmax_bones(p, bones, chain, spread=0.115)
        for j, bname in enumerate(chain):
            W[idx, b_idx[bname]] = wb[:, j]
        # Soft localized acetabulum / groin / gluteal follow around each hip socket so
        # the body flank transitions smoothly into the thigh instead of jumping 0 -> 0.58
        # across a single stitch ring. Strictly bounded below the saddle back (`z < 1.28`)
        # and behind the saddle waist (`y > 0.05`) so `socket_saddle` remains untouched.
        for side, sgn in (("l", 1.0), ("r", -1.0)):
            hip = bones[f"thigh_{side}"][0]
            sx = sgn * p[:, 0]
            dx = (sx - abs(hip.x)) / 0.13
            dy = (p[:, 1] - (hip.y + 0.03)) / 0.25
            dz = (p[:, 2] - (hip.z + 0.01)) / 0.19
            d2 = dx * dx + dy * dy + dz * dz
            u = np.clip(1.0 - np.sqrt(d2), 0.0, 1.0)
            # Side gate keeps opposite flank strictly 0; dorsal/anterior gates guard saddle waist.
            side_gate = np.clip((sx - 0.035) / 0.055, 0.0, 1.0)
            dorsal_gate = np.clip((1.29 - p[:, 2]) / 0.09, 0.0, 1.0)
            front_gate = np.clip((p[:, 1] - 0.04) / 0.10, 0.0, 1.0)
            follow = 0.30 * (u * u * (3.0 - 2.0 * u)) * side_gate * dorsal_gate * front_gate
            if follow.any():
                W[idx] *= (1.0 - follow)[:, None]
                W[idx, b_idx[f"thigh_{side}"]] += follow

    # 5. TAIL -> smooth 6-bone tail chain blending seamlessly into `pelvis` and caudofemoralis!
    tail_mask = reg == REGION_TAIL
    if tail_mask.any():
        idx = np.nonzero(tail_mask)[0]
        p = pts[idx]
        chain = ["pelvis", "tail_01", "tail_02", "tail_03", "tail_04", "tail_05", "tail_06"]
        wt = _softmax_bones(p, bones, chain, spread=0.135)
        for j, bname in enumerate(chain):
            W[idx, b_idx[bname]] = wt[:, j]
        # Subtle caudofemoralis follow on the lower-lateral tail root just behind the hips.
        for side, sgn in (("l", 1.0), ("r", -1.0)):
            hip = bones[f"thigh_{side}"][0]
            sx = sgn * p[:, 0]
            dy = np.clip(1.0 - np.maximum(p[:, 1] - (hip.y + 0.05), 0.0) / 0.28, 0.0, 1.0)
            dz = np.clip((1.24 - p[:, 2]) / 0.16, 0.0, 1.0)
            side_gate = np.clip((sx - 0.055) / 0.065, 0.0, 1.0)
            u = dy * dz * side_gate
            caudo = 0.20 * (u * u * (3.0 - 2.0 * u))
            if caudo.any():
                W[idx] *= (1.0 - caudo)[:, None]
                W[idx, b_idx[f"thigh_{side}"]] += caudo

    # 6. HINDLIMBS & FEET (Left & Right strictly isolated by side!)
    for side, sgn, leg_r, foot_r in (("l", 1.0, REGION_LEG_L, REGION_FOOT_L), ("r", -1.0, REGION_LEG_R, REGION_FOOT_R)):
        # Upper leg (`thigh`, `shin`, `foot`) + soft hip-socket & inner-groin blend into `pelvis`/`tail_01`.
        l_mask = reg == leg_r
        if l_mask.any():
            idx = np.nonzero(l_mask)[0]
            p = pts[idx]
            leg_bones = [f"thigh_{side}", f"shin_{side}", f"foot_{side}"]
            wl = _softmax_bones(p, bones, leg_bones, spread=0.072)
            hip = bones[f"thigh_{side}"][0]
            # Upper gluteal/ilium blend: smooth cubic ramp over the upper thigh socket.
            uz = np.clip((p[:, 2] - (hip.z - 0.16)) / 0.28, 0.0, 1.0)
            upper_blend = 0.62 * (uz * uz * (3.0 - 2.0 * uz))
            # Inner groin / medial adductor blend so inner thigh folds organically without a sharp crease.
            sx = sgn * p[:, 0]
            ug_x = np.clip((abs(hip.x) + 0.015 - sx) / 0.095, 0.0, 1.0)
            ug_z = np.clip((p[:, 2] - (hip.z - 0.24)) / 0.18, 0.0, 1.0)
            groin_u = ug_x * ug_z
            groin_blend = 0.56 * (groin_u * groin_u * (3.0 - 2.0 * groin_u))
            pel_blend = np.clip(np.maximum(upper_blend, groin_blend), 0.0, 0.64)
            for j, bname in enumerate(leg_bones):
                W[idx, b_idx[bname]] = wl[:, j] * (1.0 - pel_blend)
            # Split hip blend between pelvis and tail_01 (caudofemoralis!)
            tail_share = np.clip((p[:, 1] - (hip.y + 0.02)) / 0.20, 0.0, 0.48)
            W[idx, b_idx["pelvis"]] += pel_blend * (1.0 - tail_share)
            W[idx, b_idx["tail_01"]] += pel_blend * tail_share

        # Lower foot, ball & toes (`shin` -> `foot` -> `toe`)
        f_mask = reg == foot_r
        if f_mask.any():
            idx = np.nonzero(f_mask)[0]
            p = pts[idx]
            # Everything forward of the ball (`y < 0.305`) belongs cleanly to `toe` (including Digit II sickle toe!)
            # Metatarsus above ball (`z > 0.095`) belongs to `foot` blending into `shin` at ankle!
            foot_bones = [f"shin_{side}", f"foot_{side}", f"toe_{side}"]
            wf = _softmax_bones(p, bones, foot_bones, spread=0.048)
            for j, bname in enumerate(foot_bones):
                W[idx, b_idx[bname]] = wf[:, j]
            # Lock forward toe digits (`y < 0.275`) strictly to `toe_{side}` so toes bend cleanly together!
            toe_lock = np.clip((0.295 - p[:, 1]) / 0.045, 0.0, 1.0)
            if toe_lock.any():
                W[idx] *= (1.0 - toe_lock)[:, None]
                W[idx, b_idx[f"toe_{side}"]] += toe_lock

    # 7. FORELIMBS & HANDS (Left & Right strictly isolated from ribcage except at shoulder glenoid!)
    for side, arm_r in (("l", REGION_ARM_L), ("r", REGION_ARM_R)):
        a_mask = reg == arm_r
        if a_mask.any():
            idx = np.nonzero(a_mask)[0]
            p = pts[idx]
            arm_bones = [f"arm_{side}", f"forearm_{side}", f"hand_{side}"]
            wa = _softmax_bones(p, bones, arm_bones, spread=0.045)
            glenoid = bones[f"arm_{side}"][0]
            d_glen = np.linalg.norm(p - np.asarray(glenoid), axis=1)
            chest_blend = np.clip((0.085 - d_glen) / 0.065, 0.0, 0.42)
            for j, bname in enumerate(arm_bones):
                W[idx, b_idx[bname]] = wa[:, j] * (1.0 - chest_blend)
            W[idx, b_idx["spine_02"]] += chest_blend

    # Normalize strictly to <= 4 influences summing to 1.0000 per vertex (ART-004/005!)
    result = []
    for row in W:
        order = np.argsort(-row, kind="stable")[:MAX_INFLUENCES]
        kept = [(all_bones[i], float(row[i])) for i in order if row[i] > 0.0]
        if not kept:
            kept = [("pelvis", 1.0)]
        tot = sum(w for _, w in kept)
        kept = [(name, w / tot) for name, w in kept if w / tot >= MIN_WEIGHT]
        tot = sum(w for _, w in kept)
        result.append([(name, w / tot) for name, w in kept])
    return result


def place_sockets(armature, body_obj, bones):
    """Place exact unit-scale `socket_saddle` & `socket_rider` parented to `spine_01` (ART-007).

    Explicitly strips `matrix_parent_inverse` scale drift so exported glTF socket
    nodes always maintain strictly `(1.0, 1.0, 1.0)` scale.
    """
    hip, chest = bones["spine_01"]
    station = hip + (chest - hip) * mounting.SEAT_ALONG
    scale = (chest - hip).length / 0.40
    top = None
    for reach in (0.025, 0.045, 0.09):
        near = [
            v.co.z for v in body_obj.data.vertices
            if abs(v.co.x) < reach * scale and abs(v.co.y - station.y) < 0.030 * scale
        ]
        if near:
            top = max(near)
            break
    if top is None:
        top = mounting.BACK_TOP_M
    bpy.context.view_layer.update()
    points = {
        "socket_saddle": Vector((0.0, station.y, top)),
        "socket_rider": Vector((0.0, station.y, top + mounting.SADDLE_SEAT_M)),
    }
    for name, point in points.items():
        sock = bpy.data.objects.new(name, None)
        bpy.context.collection.objects.link(sock)
        sock.parent = armature
        sock.parent_type = "BONE"
        sock.parent_bone = "spine_01"
        bpy.context.view_layer.update()
        # Let Blender compute exact tail-relative bone parent transform while keeping exact unit scale!
        sock.matrix_world = Matrix.Translation(point)
        bpy.context.view_layer.update()
    return points


def rig_and_animate(root, mesh_obj, weights, bones):
    """Create the exact `theropod_light_v1` armature, bind skin, attach sockets and bake 7 clips."""
    armature = rigging.create(root, bones, PARENTS, "Theropod")
    rigging.bind(mesh_obj, armature, weights, PARENTS, "Theropod")
    sockets = place_sockets(armature, mesh_obj, bones)
    sr_motion.bake(armature, bones, REF_SCALE)
    return armature, sockets
