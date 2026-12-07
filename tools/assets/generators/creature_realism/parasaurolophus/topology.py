"""Controlled closed quad-flow BMesh cage for Creature Realism Parasaurolophus (v2).

Improvements over v1:
  - `SPINE_SIDES = 32` matching Raptor smoothness + 32 monotonic axial stations
  - Seamless frontal-nasal ramp & twist-free 1-to-1 matched crest collar (ZERO base spikes!)
  - Deeper, more regal hadrosaur skull, cheeks & rounded mandible
  - Eye sockets cleanly buffered on `cols (3, 4)` away from crest root (`col 2` brow!)
  - Smooth muscular limb collars (`smooth_limb_collar`) on hips & shoulders (ZERO creases!)
  - Compact grounded weight-bearing 3-toed hind feet & sturdy hoofed fore-mittens
"""

from math import cos, pi, sin, tau

import bmesh
import bpy
from mathutils import Vector

from generators.creature_realism.herbivores.cage_ops import (
    REGION_BEAK_LOWER,
    REGION_BEAK_UPPER,
    REGION_BODY,
    REGION_CREST,
    REGION_CREST_RIM,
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
    REGION_JAW,
    REGION_NOSTRIL,
    REGION_ORAL_LOWER,
    REGION_ORAL_THROAT,
    REGION_ORAL_UPPER,
    REGION_TAIL,
    align_loop_to_ring,
    assert_manifold,
    bridge_rings,
    build_quadruped_foot,
    cap_symmetric_ring,
    carve_eye_socket,
    carve_nostril,
    extract_patch_loop,
    limb_ring_points,
    new_face,
    ring_points_axial,
    smooth_limb_collar,
)

from . import anatomy

SPINE_SIDES = 32  # 0=dorsal, 1..15=left (+X), 16=ventral, 17..31=right (-X)
SKULL_SIDES = 24


def _build_skull_crest_and_jaw(bm, occiput_ring, frame, stage, reg_layer):
    """Split the 32-vert occiput cleanly into deep Upper Skull (24), Seamless Crest & Jaw (24)."""
    bones = frame["bones"]
    spec = frame["spec"]
    sc = frame["scale"]
    sb, sn, fwd, up, hlen = anatomy.head_basis(bones)
    hdepth = spec["head"]["depth"] * sc
    hwidth = spec["head"]["width"] * sc
    bill_cfg = spec["bill"]
    jaw_hinge, jaw_tip = bones["jaw"]

    # 32-vert occiput -> 7 internal pharynx verts (identical to Raptor's proven manifold split!)
    left_c = occiput_ring[8].co
    right_c = occiput_ring[24].co
    pharynx = []
    for i in range(1, 8):
        t = i / 8.0
        arch = sin(pi * t)
        p = left_c.lerp(right_c, t) - fwd * (0.025 * sc * arch) + up * (0.015 * sc * arch)
        pharynx.append(bm.verts.new(p))

    upper_start = [occiput_ring[k] for k in range(0, 9)] + pharynx + [occiput_ring[k] for k in range(24, 32)]
    lower_start = (
        [pharynx[3], pharynx[2], pharynx[1], pharynx[0], occiput_ring[8]]
        + [occiput_ring[k] for k in range(9, 25)]
        + [pharynx[6], pharynx[5], pharynx[4]]
    )

    def hpt(along, up_f, x=0.0):
        return sb + fwd * (along * hlen) + up * (up_f * hdepth) + Vector((x, 0.0, 0.0))

    # Deeper, nobler hadrosaur skull profile with sweeping nasal forehead ramp rising seamlessly into crest!
    flare = bill_cfg["flare"]
    bw = bill_cfg["width"]
    upper_stations = [
        # (tag, along, z_top_f, z_lip_f, w_top_f, w_lip_f, brow_f, cheek_f, vault_f, is_beak)
        ("sk_occ",    0.04,  0.54, -0.36, 0.44, 0.62, 0.04, 0.06, 0.16, False),  # r=0
        ("sk_temp",   0.14,  0.64, -0.38, 0.45, 0.68, 0.08, 0.12, 0.18, False),  # r=1 (crest back)
        ("sk_orb_b",  0.24,  0.68, -0.37, 0.44, 0.66, 0.14, 0.12, 0.18, False),  # r=2 (crest/orbit)
        ("sk_orb_m",  0.34,  0.66, -0.34, 0.42, 0.62, 0.16, 0.09, 0.18, False),  # r=3 (crest/orbit)
        ("sk_orb_f",  0.44,  0.60, -0.30, 0.39, 0.56, 0.12, 0.05, 0.17, False),  # r=4 (crest front)
        ("sk_nas_b",  0.55,  0.50, -0.25, 0.36, 0.52, 0.05, 0.02, 0.16, False),  # r=5 (nasal slope)
        ("sk_nar_b",  0.66,  0.39, -0.20, 0.34, 0.50, 0.02, 0.00, 0.14, False),  # r=6 (nostril rear)
        ("sk_nar_f",  0.77,  0.28, -0.17, 0.34, 0.52, 0.00, 0.00, 0.12, False),  # r=7 (nostril front)
        # Flared spatulate hadrosaur duck-bill (keratin rhamphotheca!)
        ("bill_base", 0.87,  0.20, -0.17, 0.38 * bw, 0.58 * bw * flare, 0.00, 0.00, 0.10, True),
        ("bill_mid",  0.96,  0.13, -0.19, 0.46 * bw * flare, 0.68 * bw * flare, 0.00, 0.00, 0.08, True),
        ("bill_tip",  1.04,  0.04, -0.18, 0.40 * bw * flare, 0.56 * bw * flare, 0.00, 0.00, 0.05, True),
    ]

    upper_rings = [upper_start]
    upper_face_grid = {}
    fracs = (0.05, 0.16, 0.30, 0.46, 0.63, 0.79, 0.91, 1.00)
    w_prof = (0.38, 0.72, 0.92, 0.98, 1.00, 1.03, 1.00, 0.95)

    for r_idx, (tag, along, zt, zl, wt, wl, brow, cheek, vault, is_beak) in enumerate(upper_stations):
        pts = [None] * 24
        pts[0] = hpt(along, zt, 0.0)
        for j in range(1, 9):
            f = fracs[j - 1]
            w_val = (wt * (1.0 - f) + wl * f) * w_prof[j - 1] * hwidth
            if j in (2, 3):
                w_val += brow * hwidth * (1.0 if j == 2 else 0.75)
            if j in (5, 6):
                w_val += cheek * hwidth
            if is_beak and j >= 6:
                w_val *= 1.05
            zf = zt * (1.0 - f) + zl * f
            if j == 2:
                zf += brow * 0.25
            al_off = 0.016 * (1.0 - f) if tag == "bill_tip" else 0.0
            pts[j] = hpt(along + al_off, zf, w_val)
            pts[24 - j] = hpt(along + al_off, zf, -w_val)

        inner_w = max(0.006, wl * hwidth * 0.82)
        pal_specs = ((9, 0.85, 0.20), (10, 0.58, 0.56), (11, 0.28, 0.90), (12, 0.00, 1.00))
        for col, wx, vz in pal_specs:
            px = inner_w * wx
            zf = zl + vault * vz
            pts[col] = hpt(along, zf, px)
            if col != 12:
                pts[24 - col] = hpt(along, zf, -px)

        ring = [bm.verts.new(p) for p in pts]
        prev = upper_rings[-1]
        for k in range(24):
            kn = (k + 1) % 24
            if 8 <= k <= 15:
                reg = REGION_ORAL_THROAT if r_idx == 0 else REGION_ORAL_UPPER
            elif is_beak:
                reg = REGION_BEAK_UPPER
            else:
                reg = REGION_HEAD
            f = new_face(bm, (prev[k], prev[kn], ring[kn], ring[k]), reg_layer, reg)
            upper_face_grid[(r_idx, k)] = f
        upper_rings.append(ring)

    # Close spatulate duck-bill tip cleanly
    tip = upper_rings[-1]
    tip_c = sum((v.co for v in tip), Vector()) / 24.0 + fwd * (0.022 * sc)
    tip_front = [bm.verts.new(v.co.lerp(tip_c, 0.36) + fwd * (0.014 * sc)) for v in tip]
    for k in range(24):
        kn = (k + 1) % 24
        reg = REGION_ORAL_UPPER if 8 <= k <= 15 else REGION_BEAK_UPPER
        new_face(bm, (tip[k], tip[kn], tip_front[kn], tip_front[k]), reg_layer, reg)
    new_face(bm, (tip_front[0], tip_front[1], tip_front[23]), reg_layer, REGION_BEAK_UPPER)
    for k in range(1, 11):
        reg = REGION_ORAL_UPPER if k >= 8 else REGION_BEAK_UPPER
        new_face(bm, (tip_front[k], tip_front[k + 1], tip_front[23 - k], tip_front[24 - k]), reg_layer, reg)
    new_face(bm, (tip_front[11], tip_front[12], tip_front[13]), reg_layer, REGION_ORAL_UPPER)

    # --- SEAMLESS, ZERO-SPIKE CRANIAL CREST EMERGING FROM THE DORSAL ROOF (`r=1..4`, `cols 23, 0`) ---
    crest_patch = [upper_face_grid[(r, c)] for r in range(1, 5) for c in (23, 0) if (r, c) in upper_face_grid]
    bmesh.ops.delete(bm, geom=crest_patch, context="FACES_ONLY")
    for r in (2, 3, 4):
        v = upper_rings[r][0]
        if v.is_valid and not v.link_faces:
            bmesh.ops.delete(bm, geom=[v], context="VERTS")

    # Canonical 12-vert perimeter loop around roof slot:
    # 0 = front-mid (ring 5 col 0), 1..5 = left edge (ring 5..1 col 1),
    # 6 = rear-mid (ring 1 col 0), 7..11 = right edge (ring 1..5 col 23).
    crest_root_loop = [
        upper_rings[5][0],
        upper_rings[5][1], upper_rings[4][1], upper_rings[3][1], upper_rings[2][1], upper_rings[1][1],
        upper_rings[1][0],
        upper_rings[1][23], upper_rings[2][23], upper_rings[3][23], upper_rings[4][23], upper_rings[5][23],
    ]

    # Build a smooth, twist-free 1-to-1 matched crest tube:
    # Index 0 = dorsal/front midline (`ang=0`), 1..5 = left wall (`ang=30..150 deg`),
    # 6 = ventral/rear midline (`ang=180 deg`), 7..11 = right wall (`ang=210..330 deg`)!
    c_stations = anatomy.crest_curve(frame, stage)

    def _crest_ring_pts(cpt, n_up, rx, rz_up, rz_dn, keel):
        pts_c = []
        for k in range(12):
            ang = tau * k / 12.0  # 0=top(+n_up), 3=left(+X), 6=bottom(-n_up), 9=right(-X)
            sx, cz = sin(ang), cos(ang)
            flute = 1.0 - 0.08 * (abs(sx) ** 2.2) * (1.0 - abs(cz) ** 1.4)
            lx = sx * rx * flute
            lz = (cz * rz_up + keel * (cz ** 3.2)) if cz >= 0.0 else (cz * rz_dn)
            pts_c.append(cpt + Vector((lx, 0.0, 0.0)) + n_up * lz)
        return pts_c

    # Round the 4 rectangular slot corners (`k = 1, 5, 7, 11`) smoothly into an organic oval base!
    slot_c = sum((v.co for v in crest_root_loop), Vector()) / 12.0
    for ck in (1, 5, 7, 11):
        crest_root_loop[ck].co = crest_root_loop[ck].co.lerp(slot_c, 0.22) + up * (0.010 * sc)

    # First insert a smooth organic frontal-nasal saddle transition ring directly between `crest_root_loop`
    # and `c_stations[0]` (matched 1-to-1 by index -> GUARANTEED ZERO TWIST AND ZERO CORNER SPIKES!)
    c0_pts = _crest_ring_pts(c_stations[0][0], c_stations[0][2], c_stations[0][3], c_stations[0][4], c_stations[0][5], c_stations[0][6])
    saddle_pts = []
    for k, (rv, dst_p) in enumerate(zip(crest_root_loop, c0_pts)):
        # Monotonic convex sweep from oval skull-roof opening into the crest tube!
        p_mid = rv.co.lerp(dst_p, 0.48)
        saddle_pts.append(p_mid)
    saddle_ring = [bm.verts.new(p) for p in saddle_pts]
    # Tag the transitional frontal saddle as `REGION_HEAD` so nasal skin flows seamlessly up into the crest!
    bridge_rings(bm, crest_root_loop, saddle_ring, reg_layer, REGION_HEAD)

    prev_loop = saddle_ring
    first_crest_ring = None
    for ci, (cpt, tang, n_up, rx, rz_up, rz_dn, keel, _) in enumerate(c_stations):
        ring_pts = _crest_ring_pts(cpt, n_up, rx, rz_up, rz_dn, keel)
        ring_v = [bm.verts.new(p) for p in ring_pts]
        faces = bridge_rings(bm, prev_loop, ring_v, reg_layer, REGION_CREST)
        if ci == 0:
            first_crest_ring = ring_v
        if keel > 0.008 * sc and ci >= 1:
            for f in faces:
                if f.calc_center_median().dot(n_up) > (cpt.dot(n_up) + rz_up * 0.64):
                    f[reg_layer] = REGION_CREST_RIM
        prev_loop = ring_v

    # 3 gentle relaxation passes over the roof-to-crest root -> 100% seamless organic bone flow!
    for _ in range(3):
        bmesh.ops.smooth_vert(
            bm, verts=crest_root_loop + saddle_ring + (first_crest_ring or []),
            factor=0.28, use_axis_x=True, use_axis_y=True, use_axis_z=True,
        )

    last_c, last_t, _, _, _, _, _, _ = c_stations[-1]
    cap_symmetric_ring(bm, prev_loop, last_c + last_t * (0.035 * sc), reg_layer, REGION_CREST, flip=False, shrink=0.46)

    # --- RECALCULATE NORMALS BEFORE EYE SOCKET & NOSTRIL INSETS! ---
    bmesh.ops.recalc_face_normals(bm, faces=list(bm.faces))

    # --- RECESSED 3D EYE SOCKETS ON `cols (3, 4)` (CLEANLY SEPARATED FROM CREST ROOT BY `col 2` BROW!) ---
    eye_rad = spec["head"]["eye_radius"] * sc * 1.15
    eye_fwd = spec["head"]["eye_forward"]
    eye_up_f = spec["head"]["eye_up"]
    eye_x = hwidth * 0.48
    eye_center_l = hpt(eye_fwd, eye_up_f * 0.58, eye_x)
    eye_center_r = hpt(eye_fwd, eye_up_f * 0.58, -eye_x)
    gaze_l = (Vector((0.92, 0.0, 0.0)) + fwd * 0.34 + up * 0.04).normalized()
    gaze_r = (Vector((-0.92, 0.0, 0.0)) + fwd * 0.34 + up * 0.04).normalized()

    for side, cols, ec, gz in ((1, (3, 4), eye_center_l, gaze_l), (-1, (19, 20), eye_center_r, gaze_r)):
        eye_faces = [upper_face_grid[(r, c)] for r in (2, 3) for c in cols if (r, c) in upper_face_grid]
        carve_eye_socket(
            bm, eye_faces, ec, gz, up, eye_rad, reg_layer,
            brow_lift_scale=0.20, lid_open_v=0.78, lid_open_h=1.08, scowl=0.04,
        )

    # --- RECESSED OBLIQUE NARIAL FOSSAE ---
    for side, col in ((1, 3), (-1, 20)):
        n_faces = [upper_face_grid[(r, col)] for r in (6, 7) if (r, col) in upper_face_grid]
        carve_nostril(
            bm, n_faces, side, reg_layer,
            r_long=0.036 * sc, r_short=0.013 * sc, tilt=0.25, pit_depth=0.013 * sc,
        )

    # --- DEEPER ARTICULATED LOWER MANDIBLE + ORAL FLOOR + LOWER DUCK-BILL (24 verts!) ---
    lower_stations = [
        ("jw_hinge",  0.14, -0.37, -0.84, 0.62, 0.45, 0.15, False),
        ("jw_cheek",  0.28, -0.35, -0.82, 0.58, 0.42, 0.16, False),
        ("jw_mid_b",  0.44, -0.30, -0.74, 0.52, 0.38, 0.15, False),
        ("jw_mid_f",  0.60, -0.24, -0.64, 0.46, 0.35, 0.13, False),
        ("jw_dent",   0.74, -0.19, -0.54, 0.45, 0.34, 0.11, False),
        ("jw_beak_b", 0.86, -0.18, -0.46, 0.50 * bw, 0.38 * bw, 0.08, True),
        ("jw_beak_m", 0.94, -0.19, -0.40, 0.56 * bw * flare, 0.44 * bw, 0.06, True),
        ("jw_tip",    1.00, -0.19, -0.33, 0.46 * bw * flare, 0.36 * bw, 0.04, True),
    ]
    lower_rings = [lower_start]
    j_fracs = (0.14, 0.30, 0.48, 0.66, 0.82, 0.93, 0.98, 1.00)
    j_wmult = (1.02, 1.00, 0.96, 0.89, 0.78, 0.58, 0.32, 0.00)

    for r_idx, (tag, along, zl, zb, wl, wb, fdepth, is_beak) in enumerate(lower_stations):
        pts = [None] * 24
        inner_w = max(0.005, wl * hwidth * 0.78)
        floor_specs = ((0, 0.00, 1.00), (1, 0.30, 0.92), (2, 0.60, 0.54), (3, 0.85, 0.15), (4, 1.00, 0.00))
        for col, wx, dz in floor_specs:
            px = (wl * hwidth if col == 4 else inner_w) * wx
            zf = zl - fdepth * dz
            pts[col] = hpt(along, zf, px)
            if col != 0:
                pts[24 - col] = hpt(along, zf, -px)
        for idx, col in enumerate(range(5, 13)):
            f = j_fracs[idx]
            wv = (wl * (1.0 - f) + wb * f) * j_wmult[idx] * hwidth
            zf = zl * (1.0 - f) + zb * f
            pts[col] = hpt(along, zf, wv)
            if col != 12:
                pts[24 - col] = hpt(along, zf, -wv)
        ring = [bm.verts.new(p) for p in pts]
        prev = lower_rings[-1]
        for k in range(24):
            kn = (k + 1) % 24
            if k <= 3 or k >= 20:
                reg = REGION_ORAL_THROAT if r_idx == 0 else REGION_ORAL_LOWER
            elif is_beak:
                reg = REGION_BEAK_LOWER
            else:
                reg = REGION_JAW
            new_face(bm, (prev[k], ring[k], ring[kn], prev[kn]), reg_layer, reg)
        lower_rings.append(ring)

    ltip = lower_rings[-1]
    ltip_c = sum((v.co for v in ltip), Vector()) / 24.0 + fwd * (0.016 * sc)
    ltip_f = [bm.verts.new(v.co.lerp(ltip_c, 0.38) + fwd * (0.010 * sc)) for v in ltip]
    for k in range(24):
        kn = (k + 1) % 24
        reg = REGION_ORAL_LOWER if (k <= 3 or k >= 20) else REGION_BEAK_LOWER
        new_face(bm, (ltip[k], ltip_f[k], ltip_f[kn], ltip[kn]), reg_layer, reg)
    new_face(bm, (ltip_f[0], ltip_f[23], ltip_f[1]), reg_layer, REGION_ORAL_LOWER)
    for k in range(1, 11):
        reg = REGION_ORAL_LOWER if k <= 3 else REGION_BEAK_LOWER
        new_face(bm, (ltip_f[k], ltip_f[24 - k], ltip_f[23 - k], ltip_f[k + 1]), reg_layer, reg)
    new_face(bm, (ltip_f[11], ltip_f[13], ltip_f[12]), reg_layer, REGION_BEAK_LOWER)

    tongue_stations = []
    for al, hw_f, tu_f, td_f in (
        (0.28, 0.24, 0.065, 0.055),
        (0.42, 0.22, 0.060, 0.050),
        (0.56, 0.19, 0.052, 0.044),
        (0.70, 0.15, 0.044, 0.036),
        (0.82, 0.10, 0.032, 0.026),
    ):
        tongue_stations.append((hpt(al, -0.36 + 0.14 * (al - 0.28), 0.0), fwd, hw_f * hwidth, tu_f * hdepth, td_f * hdepth))
    tongue_tip = hpt(0.90, -0.24, 0.0)

    return {
        "skull_base": sb,
        "snout": sn,
        "head_fwd": fwd,
        "head_up": up,
        "head_len": hlen,
        "head_depth": hdepth,
        "head_width": hwidth,
        "eye_center_l": eye_center_l,
        "eye_center_r": eye_center_r,
        "eye_gaze_l": gaze_l,
        "eye_gaze_r": gaze_r,
        "eye_radius": eye_rad,
        "jaw_hinge": jaw_hinge,
        "jaw_tip": jaw_tip,
        "crest_stations": c_stations,
        "tongue_stations": tongue_stations,
        "tongue_tip": tongue_tip,
    }


def _build_limb(bm, socket_loop, stations, side, is_hind, frame, stage, reg_layer):
    """Loft a 16-vert hadrosaur limb with smooth muscular socket collar & compact hoofed feet."""
    s = float(side)
    sc = frame["scale"]
    g = frame["spec"]["girth"]
    bones = frame["bones"]
    suffix = "l" if side > 0 else "r"
    reg_limb = (REGION_HIND_L if side > 0 else REGION_HIND_R) if is_hind else (REGION_FORE_L if side > 0 else REGION_FORE_R)
    reg_foot = (REGION_HIND_FOOT_L if side > 0 else REGION_HIND_FOOT_R) if is_hind else (REGION_FORE_FOOT_L if side > 0 else REGION_FORE_FOOT_R)

    centers = [st[1] for st in stations]
    axes = []
    for i in range(len(centers)):
        if i == 0:
            a = centers[1] - centers[0]
        elif i == len(centers) - 1:
            a = centers[-1] - centers[-2]
        else:
            a = centers[i + 1] - centers[i - 1]
        axes.append(a.normalized())

    n = len(socket_loop)
    # Smooth transitional muscular collar ring eliminates hip/shoulder pinch creases!
    pts0 = limb_ring_points(stations[0][1], axes[0], side, n, stations[0][2], stations[0][3], stations[0][4], stations[0][5])
    collar_ring, first_ring = smooth_limb_collar(bm, socket_loop, pts0, side, reg_layer, reg_limb)

    rings = [socket_loop, collar_ring, first_ring]
    prev_v = first_ring
    foot_cut = len(stations) - 2
    for idx in range(1, len(stations)):
        _, center, rx, ry, fr, rb = stations[idx]
        pts = limb_ring_points(center, axes[idx], side, n, rx, ry, fr, rb)
        aligned = align_loop_to_ring(prev_v, pts)
        ring = [bm.verts.new(p) for p in aligned]
        bridge_rings(bm, prev_v, ring, reg_layer, reg_foot if idx >= foot_cut else reg_limb)
        rings.append(ring)
        prev_v = ring

    ball_top = rings[-1]
    if is_hind:
        ball = bones[f"toe_{suffix}"][0]
        toe_tip = bones[f"toe_{suffix}"][1]
        toe_len = (toe_tip - ball).length
        tr = g["toe"] * sc * (0.98, 1.04, 1.10)[stage]
        rx_pad = tr * 1.85
        ry_pad = tr * 1.78
        pad_h = max(0.038 * sc, ball.z * 0.92)
        sole_z = 0.008 * sc

        # Compact, sturdy, weight-bearing 3-toed hadrosaur foot (realistic slight toe splay, NOT flat frog-foot!)
        toe_specs = [
            ([(15, 0), (0, 1)], [
                (Vector((ball.x, ball.y - ry_pad * 0.84 - toe_len * 0.30, sole_z + tr * 0.64)), Vector((0.0, -1.0, -0.06)), tr * 1.00, tr * 0.72, tr * 0.62),
                (Vector((ball.x, ball.y - ry_pad * 0.84 - toe_len * 0.58, sole_z + tr * 0.54)), Vector((0.0, -1.0, -0.09)), tr * 0.92, tr * 0.64, tr * 0.56),
            ]),
            ([(2, 3), (3, 4)], [
                (Vector((ball.x + s * (rx_pad * 0.56 + toe_len * 0.16), ball.y - ry_pad * 0.62 - toe_len * 0.24, sole_z + tr * 0.58)), Vector((s * 0.28, -0.96, -0.06)), tr * 0.88, tr * 0.64, tr * 0.56),
                (Vector((ball.x + s * (rx_pad * 0.66 + toe_len * 0.30), ball.y - ry_pad * 0.62 - toe_len * 0.46, sole_z + tr * 0.48)), Vector((s * 0.26, -0.96, -0.09)), tr * 0.80, tr * 0.56, tr * 0.50),
            ]),
            ([(12, 13), (13, 14)], [
                (Vector((ball.x - s * (rx_pad * 0.56 + toe_len * 0.16), ball.y - ry_pad * 0.62 - toe_len * 0.24, sole_z + tr * 0.58)), Vector((-s * 0.28, -0.96, -0.06)), tr * 0.88, tr * 0.64, tr * 0.56),
                (Vector((ball.x - s * (rx_pad * 0.66 + toe_len * 0.30), ball.y - ry_pad * 0.62 - toe_len * 0.46, sole_z + tr * 0.48)), Vector((-s * 0.26, -0.96, -0.09)), tr * 0.80, tr * 0.56, tr * 0.50),
            ]),
        ]
        hoof_anchors = build_quadruped_foot(bm, ball_top, ball, side, rx_pad, ry_pad, pad_h, toe_specs, reg_layer, reg_foot, sole_z=sole_z)
        bone_name = f"toe_{suffix}"
        hooves = [(bone_name, c, d, rx * 1.08, rzt * 1.05, rzb * 1.02, tr * 1.25) for (c, d, rx, rzt, rzb) in hoof_anchors]
        return collar_ring, hooves
    else:
        palm = bones[f"finger_{suffix}"][0]
        tip = bones[f"finger_{suffix}"][1]
        flen = (tip - palm).length
        ar = g["arm"][3] * sc * (1.06, 1.14, 1.22)[stage]
        rx_pad = ar * 1.26
        ry_pad = ar * 1.22
        pad_h = max(0.028 * sc, palm.z * 0.90)
        sole_z = 0.008 * sc

        # Sturdy hoofed hadrosaur fore-mitten!
        toe_specs = [
            ([(15, 0), (0, 1)], [
                (Vector((palm.x, palm.y - ry_pad * 0.80 - flen * 0.38, sole_z + ar * 0.50)), Vector((0.0, -1.0, -0.08)), ar * 0.72, ar * 0.56, ar * 0.48),
            ]),
            ([(2, 3)], [
                (Vector((palm.x + s * (rx_pad * 0.58 + flen * 0.12), palm.y - ry_pad * 0.58 - flen * 0.26, sole_z + ar * 0.46)), Vector((s * 0.22, -0.97, -0.08)), ar * 0.56, ar * 0.48, ar * 0.42),
            ]),
            ([(13, 14)], [
                (Vector((palm.x - s * (rx_pad * 0.58 + flen * 0.12), palm.y - ry_pad * 0.58 - flen * 0.26, sole_z + ar * 0.46)), Vector((-s * 0.22, -0.97, -0.08)), ar * 0.56, ar * 0.48, ar * 0.42),
            ]),
        ]
        hoof_anchors = build_quadruped_foot(bm, ball_top, palm, side, rx_pad, ry_pad, pad_h, toe_specs, reg_layer, reg_foot, sole_z=sole_z)
        bone_name = f"finger_{suffix}"
        hooves = [(bone_name, c, d, rx * 1.06, rzt * 1.04, rzb * 1.00, ar * 0.92) for (c, d, rx, rzt, rzb) in hoof_anchors]
        return collar_ring, hooves


def build_cage(frame, stage, name="Parasaurolophus_Cage"):
    """Build the complete closed manifold quad-flow Parasaurolophus cage + landmarks."""
    bm = bmesh.new()
    reg_layer = bm.faces.layers.int.new("cr_region")
    sc = frame["scale"]

    stations = anatomy.axial_stations(frame, stage)
    grid_rings = []
    face_lookup = {}

    for _, cy, cz, rx, rzt, rzb, pitch, shape, _ in stations:
        pts = ring_points_axial(cy, cz, rx, rzt, rzb, pitch, shape, sides=SPINE_SIDES)
        grid_rings.append([bm.verts.new(p) for p in pts])

    for r in range(len(stations) - 1):
        reg = stations[r][8]
        for c in range(SPINE_SIDES):
            cn = (c + 1) % SPINE_SIDES
            f = new_face(bm, (grid_rings[r][c], grid_rings[r][cn], grid_rings[r + 1][cn], grid_rings[r + 1][c]), reg_layer, reg)
            face_lookup[(r, c)] = f

    t0_y, t0_z = stations[0][1], stations[0][2]
    cap_symmetric_ring(
        bm, grid_rings[0], Vector((0.0, t0_y + 0.055 * sc, t0_z + 0.005 * sc)), reg_layer, REGION_TAIL, flip=False
    )

    head_lm = _build_skull_crest_and_jaw(bm, grid_rings[-1], frame, stage, reg_layer)

    # Extract 4x4 limb patches (16-vert loops) on 32-side torso:
    # Pelvis: rings 12..16, left cols 9..13 (right mirror cols 19..23 -> sits flush on mid-lateral flank!)
    # Shoulder: rings 21..25, left cols 9..13 (right mirror cols 19..23)
    hoof_entries = []
    smooth_verts = set()
    for side, h_col, s_col in ((1, 9, 9), (-1, 19, 19)):
        hip_loop = extract_patch_loop(bm, grid_rings, 12, 16, h_col, h_col + 4, face_lookup, SPINE_SIDES)
        h_col_ring, h_hooves = _build_limb(bm, hip_loop, anatomy.hind_stations(frame, side, stage), side, True, frame, stage, reg_layer)
        hoof_entries.extend(h_hooves)

        sh_loop = extract_patch_loop(bm, grid_rings, 21, 25, s_col, s_col + 4, face_lookup, SPINE_SIDES)
        s_col_ring, f_hooves = _build_limb(bm, sh_loop, anatomy.fore_stations(frame, side, stage), side, False, frame, stage, reg_layer)
        hoof_entries.extend(f_hooves)

        for v in hip_loop + h_col_ring + sh_loop + s_col_ring:
            smooth_verts.add(v)
            for e in v.link_edges:
                ov = e.other_vert(v)
                # Include 1-ring lateral neighbors (never touching spine/belly midline or saddle top!)
                if abs(ov.co.x) > 0.10 * sc and abs(ov.co.y) > 0.14 * sc:
                    smooth_verts.add(ov)

    # 4 gentle smoothing iterations on limb socket rings, collars & 1-ring lateral flank -> ZERO hip/shoulder slits!
    sv_list = list(smooth_verts)
    for _ in range(4):
        bmesh.ops.smooth_vert(bm, verts=sv_list, factor=0.34, use_axis_x=True, use_axis_y=True, use_axis_z=True)

    bmesh.ops.recalc_face_normals(bm, faces=list(bm.faces))
    assert_manifold(bm, label=name)

    mesh = bpy.data.meshes.new(name)
    bm.to_mesh(mesh)
    bm.free()
    for p in mesh.polygons:
        p.use_smooth = True
    obj = bpy.data.objects.new(name, mesh)
    bpy.context.collection.objects.link(obj)

    landmarks = {
        **head_lm,
        "bones": frame["bones"],
        "scale": sc,
        "spec": frame["spec"],
        "hoof_entries": hoof_entries,
        "neck_split_y": frame["bones"]["spine_02"][1].y - 0.14 * sc,
        "tail_split_y": frame["bones"]["tail_03"][0].y,
    }
    return obj, landmarks
