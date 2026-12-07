"""39-bone `sauropod_colossal_v1` deform rig creation and semantic skin weighting."""

import numpy as np
import bpy
from mathutils import Matrix, Vector

from ... import mounting, sauropod_colossal_family as family
from .. import common
from . import anatomy

ALL_BONES = list(family.PARENTS.keys())
DEFORM_BONES = [b for b in ALL_BONES if b != "root"]


def create_armature(root, bones):
    """Build exact 39-bone `sauropod_colossal_v1` deform-only armature parented to `root`."""
    arm_data = bpy.data.armatures.new("Sauropod Colossal Game Rig")
    arm = bpy.data.objects.new("rig", arm_data)
    arm.parent = root
    bpy.context.collection.objects.link(arm)
    bpy.context.view_layer.objects.active = arm
    bpy.ops.object.mode_set(mode="EDIT")
    for name, parent in family.PARENTS.items():
        eb = arm.data.edit_bones.new(name)
        eb.head, eb.tail = (Vector(pt) for pt in bones[name])
        eb.use_deform = True
        if parent:
            eb.parent = arm.data.edit_bones[parent]
            eb.align_roll(Vector((1.0, 0.0, 0.0)))
    bpy.ops.object.mode_set(mode="OBJECT")
    return arm


def attach_sockets(arm, body_obj, landmarks, seat_lift=0.055):
    """Place exact unit-scale `socket_saddle` & `socket_rider` on `spine_02` broad flat withers."""
    L = landmarks["params"]["L"]
    # Seat over the broad flat withers ahead of the rising pelvic hump (`y ~ -1.65 * L`,
    # world `y ~ -0.69 m` on the 12.60 m mount), right behind the soaring neck base!
    seat_y = -1.65 * L
    top_zs = [
        v.co.z
        for v in body_obj.data.vertices
        if abs(v.co.x) <= 0.42 * L and abs(v.co.y - seat_y) <= 0.50 * L
    ]
    dorsal_z = (max(top_zs) if top_zs else (5.05 * L)) + 0.015
    saddle_loc = Vector((0.0, seat_y, dorsal_z))
    rider_loc = Vector((0.0, seat_y, dorsal_z + mounting.SADDLE_SEAT_M + seat_lift))

    for name, location in (("socket_saddle", saddle_loc), ("socket_rider", rider_loc)):
        obj = bpy.data.objects.new(name, None)
        bpy.context.collection.objects.link(obj)
        obj.parent = arm
        obj.parent_type = "BONE"
        obj.parent_bone = "spine_02"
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


def compute_body_weights(body_obj, bones, p):
    """Compute region-isolated smooth weights (`<= 4` influences per vertex) across 39 joints."""
    L = p["L"]
    pts, _, reg = common.vertex_regions(body_obj.data)
    n = len(pts)
    b_idx = {name: i for i, name in enumerate(DEFORM_BONES)}
    w_mat = np.zeros((n, len(DEFORM_BONES)), dtype=np.float64)

    # 1. Spine / Belly / Back torso axial belt (`pelvis` -> `spine_01..03`)
    torso_mask = np.isin(
        reg, (anatomy.REGION_BODY, anatomy.REGION_BACK, anatomy.REGION_BELLY)
    )
    if torso_mask.any():
        idx = np.nonzero(torso_mask)[0]
        chain = ["pelvis", "spine_01", "spine_02", "spine_03"]
        wt = common.softmax_weights(pts[idx], bones, chain, spread=1.05 * L)
        for j, b in enumerate(chain):
            w_mat[idx, b_idx[b]] = wt[:, j]

    # 2. Segmented 6-bone neck (`spine_03` -> `neck_01..06` -> `head`) for smooth distributed bends
    neck_mask = reg == anatomy.REGION_NECK
    if neck_mask.any():
        idx = np.nonzero(neck_mask)[0]
        chain = [
            "spine_03",
            "neck_01",
            "neck_02",
            "neck_03",
            "neck_04",
            "neck_05",
            "neck_06",
            "head",
        ]
        wn = common.softmax_weights(pts[idx], bones, chain, spread=0.92 * L)
        for j, b in enumerate(chain):
            w_mat[idx, b_idx[b]] = wn[:, j]

    # 3. Skull/Snout (`head`) & Mandible (`jaw`), blended cleanly across occiput into `neck_06`
    head_mask = np.isin(
        reg,
        (
            anatomy.REGION_HEAD,
            anatomy.REGION_NOSTRIL,
            anatomy.REGION_EYE_SOCKET,
            anatomy.REGION_MOUTH,
        ),
    )
    if head_mask.any():
        idx = np.nonzero(head_mask)[0]
        occ_y = bones["head"][0].y
        neck_blend = np.clip((pts[idx, 1] - (occ_y - 0.14 * L)) / (0.28 * L), 0.0, 0.55)
        w_mat[idx, b_idx["head"]] = 1.0 - neck_blend
        w_mat[idx, b_idx["neck_06"]] = neck_blend

    jaw_mask = reg == anatomy.REGION_JAW
    if jaw_mask.any():
        idx = np.nonzero(jaw_mask)[0]
        pivot_y = bones["jaw"][0].y
        throat_blend = np.clip(
            (pts[idx, 1] - (pivot_y - 0.12 * L)) / (0.24 * L), 0.0, 0.50
        )
        w_mat[idx, b_idx["jaw"]] = 1.0 - throat_blend
        w_mat[idx, b_idx["head"]] = throat_blend * 0.5
        w_mat[idx, b_idx["neck_06"]] = throat_blend * 0.5

    # 4. Whip Tail (`pelvis` -> `tail_01..08`)
    tail_mask = reg == anatomy.REGION_TAIL
    if tail_mask.any():
        idx = np.nonzero(tail_mask)[0]
        chain = ["pelvis"] + [f"tail_0{i}" for i in range(1, 9)]
        wt = common.softmax_weights(pts[idx], bones, chain, spread=1.18 * L)
        for j, b in enumerate(chain):
            w_mat[idx, b_idx[b]] = wt[:, j]

    # 5. Four Columnar Limbs (strictly side-isolated, feathered gracefully into shoulder & hip slings)
    for sgn, fl_r, hl_r in (
        (1.0, anatomy.REGION_FORE_L, anatomy.REGION_HIND_L),
        (-1.0, anatomy.REGION_FORE_R, anatomy.REGION_HIND_R),
    ):
        s = "l" if sgn > 0 else "r"
        # Forelimb
        fm = (reg == fl_r) | (
            (reg == anatomy.REGION_FOOT_FORE) & (pts[:, 0] * sgn > 0.0)
        )
        if fm.any():
            idx = np.nonzero(fm)[0]
            p_sub = pts[idx]
            f_chain = [f"arm_{s}", f"forearm_{s}", f"hand_{s}", f"finger_{s}"]
            wf = common.softmax_weights(p_sub, bones, f_chain, spread=0.45 * L)
            sh_z = bones[f"arm_{s}"][0].z
            sling = np.clip((p_sub[:, 2] - (sh_z - 0.55 * L)) / (0.75 * L), 0.0, 0.45)
            for j, b in enumerate(f_chain):
                w_mat[idx, b_idx[b]] = wf[:, j] * (1.0 - sling)
            w_mat[idx, b_idx["spine_03"]] += sling
            # Anterior forefoot toe tips lean gently onto `finger_{s}`
            toe_lock = np.clip(
                (bones[f"finger_{s}"][0].y - 0.08 * L - p_sub[:, 1]) / (0.24 * L),
                0.0,
                1.0,
            )
            low_z = np.clip((0.35 * L - p_sub[:, 2]) / (0.20 * L), 0.0, 1.0)
            tl = toe_lock * low_z
            if tl.any():
                w_mat[idx] *= (1.0 - tl)[:, None]
                w_mat[idx, b_idx[f"finger_{s}"]] += tl

        # Hindlimb
        hm = (reg == hl_r) | (
            (reg == anatomy.REGION_FOOT_HIND) & (pts[:, 0] * sgn > 0.0)
        )
        if hm.any():
            idx = np.nonzero(hm)[0]
            p_sub = pts[idx]
            h_chain = [f"thigh_{s}", f"shin_{s}", f"foot_{s}", f"toe_{s}"]
            wh = common.softmax_weights(p_sub, bones, h_chain, spread=0.52 * L)
            hip_z = bones[f"thigh_{s}"][0].z
            pel_blend = np.clip(
                (p_sub[:, 2] - (hip_z - 0.65 * L)) / (0.85 * L), 0.0, 0.48
            )
            for j, b in enumerate(h_chain):
                w_mat[idx, b_idx[b]] = wh[:, j] * (1.0 - pel_blend)
            tail_share = np.clip(
                (p_sub[:, 1] - bones["pelvis"][0].y) / (0.85 * L), 0.0, 0.45
            )
            w_mat[idx, b_idx["pelvis"]] += pel_blend * (1.0 - tail_share)
            w_mat[idx, b_idx["tail_01"]] += pel_blend * tail_share

            toe_lock = np.clip(
                (bones[f"toe_{s}"][0].y - 0.12 * L - p_sub[:, 1]) / (0.30 * L), 0.0, 1.0
            )
            low_z = np.clip((0.38 * L - p_sub[:, 2]) / (0.22 * L), 0.0, 1.0)
            tl = toe_lock * low_z
            if tl.any():
                w_mat[idx] *= (1.0 - tl)[:, None]
                w_mat[idx, b_idx[f"toe_{s}"]] += tl

    return common.normalize_influences(w_mat, DEFORM_BONES, fallback="pelvis")
