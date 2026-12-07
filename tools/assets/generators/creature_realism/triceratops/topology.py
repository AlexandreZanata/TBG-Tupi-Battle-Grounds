"""Controlled closed quad-flow BMesh cage for Creature Realism Triceratops (v2).

Improvements over v1:
  - `SPINE_SIDES = 32` + 32 strictly-monotonic axial stations (zero pelvis-to-tail cliff!)
  - Smooth muscular limb socket collars (`smooth_limb_collar` + 3 `smooth_vert` passes)
  - Smooth flared bony horn-base collars directly outside skull patch (ZERO inward horn-base shadow holes!)
  - Swept-back natural ~44-deg 3D double-curved cranial frill with realistic compact epoccipital bosses
  - Chunky realistic blunt epijugal cheek horns (no wide flat fins!)
"""

from math import cos, pi, radians, sin, tau

import bmesh
import bpy
from mathutils import Vector

from generators.creature_realism.herbivores.cage_ops import (
    REGION_BEAK_LOWER,
    REGION_BEAK_UPPER,
    REGION_BODY,
    REGION_EYELID,
    REGION_FORE_FOOT_L,
    REGION_FORE_FOOT_R,
    REGION_FORE_L,
    REGION_FORE_R,
    REGION_FRILL,
    REGION_FRILL_RIM,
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
    align_loop_to_ring,
    assert_manifold,
    bridge_rings,
    build_quadruped_foot,
    cap_symmetric_ring,
    carve_eye_socket,
    carve_nostril,
    extrude_digit,
    extract_patch_loop,
    limb_ring_points,
    new_face,
    ring_points_axial,
    smooth_limb_collar,
)

from . import anatomy

SPINE_SIDES = 32
SKULL_SIDES = 24


def _loft_horn_from_patch(bm, upper_rings, face_grid, r0, r1, cols, horn_stations, reg_layer):
    """Extract a 2x2 quad patch (8-vert loop) and loft a seamless, non-folding curved horn."""
    c0, c1 = cols
    patch_faces = [face_grid[(r, c)] for r in range(r0, r1) for c in (c0, c1) if (r, c) in face_grid and face_grid[(r, c)].is_valid]
    bmesh.ops.delete(bm, geom=patch_faces, context="FACES_ONLY")
    c_vert = upper_rings[r0 + 1][c1]
    if c_vert.is_valid and not c_vert.link_faces:
        bmesh.ops.delete(bm, geom=[c_vert], context="VERTS")
    c2 = (c1 + 1) % SKULL_SIDES
    loop = [
        upper_rings[r0][c0],
        upper_rings[r0][c1],
        upper_rings[r0][c2],
        upper_rings[r0 + 1][c2],
        upper_rings[r1][c2],
        upper_rings[r1][c1],
        upper_rings[r1][c0],
        upper_rings[r0 + 1][c0],
    ]
    patch_c = sum((v.co for v in loop), Vector()) / 8.0

    def _ring_at(pt, tang, rad):
        u = tang.normalized()
        up_h = Vector((0.0, 0.0, 1.0)) if abs(u.z) < 0.90 else Vector((0.0, -1.0, 0.0))
        s_v = u.cross(up_h).normalized()
        u_v = s_v.cross(u).normalized()
        return [
            pt + s_v * (sin(tau * k / 8.0) * rad * (1.0 + 0.06 * cos(2.0 * tau * k / 8.0))) + u_v * (cos(tau * k / 8.0) * rad)
            for k in range(8)
        ]

    # Compute first station OUTSIDE the patch center along `tang0` -> insert smooth flared bony collar ring!
    pt0, tang0, rad0, _ = horn_stations[0]
    if (pt0 - patch_c).dot(tang0) < rad0 * 0.35:
        pt0 = patch_c + tang0 * (rad0 * 0.52)
    ring0_pts = align_loop_to_ring(loop, _ring_at(pt0, tang0, rad0))
    collar_pts = [v.co.lerp(dst, 0.48) + tang0 * (rad0 * 0.16) for v, dst in zip(loop, ring0_pts)]
    collar_v = [bm.verts.new(p) for p in collar_pts]
    bridge_rings(bm, loop, collar_v, reg_layer, REGION_HORN_BASE)

    ring0_v = [bm.verts.new(p) for p in ring0_pts]
    bridge_rings(bm, collar_v, ring0_v, reg_layer, REGION_HORN_BASE)
    for _ in range(3):
        bmesh.ops.smooth_vert(bm, verts=loop + collar_v, factor=0.30, use_axis_x=True, use_axis_y=True, use_axis_z=True)
    prev = ring0_v

    for idx in range(1, len(horn_stations)):
        pt, tang, rad, _ = horn_stations[idx]
        aligned = align_loop_to_ring(prev, _ring_at(pt, tang, rad))
        ring_v = [bm.verts.new(p) for p in aligned]
        reg = REGION_HORN_BASE if idx == 1 else REGION_HORN
        bridge_rings(bm, prev, ring_v, reg_layer, reg)
        prev = ring_v

    last_pt, last_t, last_r, _ = horn_stations[-1]
    cap_symmetric_ring(bm, prev, last_pt + last_t * (last_r * 0.95), reg_layer, REGION_HORN, flip=False, shrink=0.36)


def _build_frill_from_skull(bm, upper_rings, face_grid, frame, stage, reg_layer):
    """Build a silky 20-segment 3D cordate dome-shield frill with sculpted alternating epoccipitals."""
    bones = frame["bones"]
    spec = frame["spec"]
    sc = frame["scale"]
    fcfg = spec["frill"]
    sb, _, fwd, up, hlen = anatomy.head_basis(bones)
    hdepth = spec["head"]["depth"] * sc

    arch_cols = [19, 20, 21, 22, 23, 0, 1, 2, 3, 4]
    arch_verts_cols = [19, 20, 21, 22, 23, 0, 1, 2, 3, 4, 5]
    patch_faces = [face_grid[(r, c)] for r in (0, 1) for c in arch_cols if (r, c) in face_grid and face_grid[(r, c)].is_valid]
    bmesh.ops.delete(bm, geom=patch_faces, context="FACES_ONLY")
    for c in arch_verts_cols[1:-1]:
        v = upper_rings[1][c]
        if v.is_valid and not v.link_faces:
            bmesh.ops.delete(bm, geom=[v], context="VERTS")

    root_loop = (
        [upper_rings[2][c] for c in arch_verts_cols]
        + [upper_rings[1][5]]
        + [upper_rings[0][c] for c in reversed(arch_verts_cols)]
        + [upper_rings[1][19]]
    )

    # Swept-back majestic *Triceratops horridus* frill angle (~42 deg above horizontal, sweeping back over neck!)
    tilt = radians(fcfg["tilt"] + 11.0)
    frill_axis = (-fwd * cos(tilt) + up * sin(tilt)).normalized()
    frill_normal = Vector((1.0, 0.0, 0.0)).cross(frill_axis).normalized()
    if frill_normal.dot(fwd) < 0.0:
        frill_normal = -frill_normal

    f_len = fcfg["length"] * hlen * 1.06
    f_hw = fcfg["half_width"] * hlen * 1.06
    f_thick = max(0.064 * sc, fcfg["thickness"] * hdepth * 1.40)
    cup_depth = fcfg["cup"] * hlen * 1.28
    root_center = sb + fwd * (0.06 * hlen) + up * (0.26 * hdepth)

    rad_fracs = (0.22, 0.44, 0.68, 0.87, 1.00)
    thick_mults = (1.22, 1.04, 0.90, 0.78, 0.64)
    thetas_10 = [radians(-98.0 + 196.0 * (i / 10.0)) for i in range(11)]
    thetas_20 = [radians(-98.0 + 196.0 * (i / 20.0)) for i in range(21)]

    def _frill_point(theta, rf, face_sign, ri):
        st, ct = sin(theta), cos(theta)
        abs_th = abs(theta) / radians(98.0)  # 0 at dorsal midline, 1 at squamosal lower edge!
        # True rounded cordate *Triceratops horridus* shield:
        # slight midline notch, broad majestic upper-lateral lobes, and smoothly tucked squamosal lower wings!
        cordate_top = 0.95 + 0.08 * sin(min(1.0, abs_th * 1.35) * pi)
        wing_tuck = 1.0 - 0.24 * (max(0.0, abs_th - 0.55) / 0.45) ** 1.8
        r_reach = f_len * cordate_top * wing_tuck
        r_side = f_hw * (0.98 + 0.06 * sin(abs_th * pi)) * wing_tuck

        # Keep lower squamosal corners strictly behind jaw hinge (no forward overhang pinch!)
        along_d = r_reach * rf * (0.24 + 0.76 * max(-0.12, ct))
        lat_d = r_side * rf * st
        # Graceful 3D saddle dome curvature + subtle central parietal ridge
        cup = cup_depth * (rf ** 1.40) * (0.52 * (abs(st) ** 1.5) + 0.48 * max(0.0, ct))
        mid_keel = (0.020 * sc) * (1.0 - min(1.0, abs(st) * 3.2)) * sin(pi * rf)
        half_t = 0.5 * f_thick * thick_mults[ri] * (1.0 - 0.14 * (abs(st) ** 2))
        base_pt = root_center + frill_axis * along_d + Vector((lat_d, 0.0, 0.0))
        return base_pt + frill_normal * (cup + face_sign * half_t + (mid_keel if face_sign > 0 else -mid_keel * 0.6))

    # Ring 0 (24 verts): bridges 1-to-1 cleanly from `root_loop`, smoothly flaring without pinching lower wings!
    r0_f = [_frill_point(th, rad_fracs[0], +1.0, 0) for th in thetas_10]
    r0_l = _frill_point(thetas_10[-1], rad_fracs[0], 0.0, 0) + Vector((0.012 * sc, 0.0, 0.0))
    r0_b = [_frill_point(th, rad_fracs[0], -1.0, 0) for th in reversed(thetas_10)]
    r0_r = _frill_point(thetas_10[0], rad_fracs[0], 0.0, 0) - Vector((0.012 * sc, 0.0, 0.0))
    ring0_pts = r0_f + [r0_l] + r0_b + [r0_r]
    # Keep lower squamosal root smoothly aligned between `root_loop` and `ring1` (no backward kink!)
    for ci in (0, 10, 11, 12, 22, 23):
        ring0_pts[ci] = root_loop[ci].co.lerp(ring0_pts[ci], 0.78) + frill_axis * (0.025 * sc)
    ring0 = [bm.verts.new(p) for p in ring0_pts]
    bridge_rings(bm, root_loop, ring0, reg_layer, REGION_FRILL)

    # Ring 1 (44 verts): doubles arch resolution from 10 -> 20 silky smooth segments with 100% watertight faces!
    def _make_44_ring(ri):
        rf = rad_fracs[ri]
        fp = [_frill_point(th, rf, +1.0, ri) for th in thetas_20]
        lm = _frill_point(thetas_20[-1], rf, 0.0, ri) + Vector((0.012 * sc * rf, 0.0, 0.0))
        bp = [_frill_point(th, rf, -1.0, ri) for th in reversed(thetas_20)]
        rm = _frill_point(thetas_20[0], rf, 0.0, ri) - Vector((0.012 * sc * rf, 0.0, 0.0))
        return [bm.verts.new(p) for p in (fp + [lm] + bp + [rm])]

    ring1 = _make_44_ring(1)
    f0, left0, b0, right0 = ring0[0:11], ring0[11], ring0[12:23], ring0[23]
    f1, left1, b1, right1 = ring1[0:21], ring1[21], ring1[22:43], ring1[43]
    for j in range(10):
        new_face(bm, (f0[j], f1[2 * j + 1], f1[2 * j]), reg_layer, REGION_FRILL)
        new_face(bm, (f0[j], f0[j + 1], f1[2 * j + 1]), reg_layer, REGION_FRILL)
        new_face(bm, (f0[j + 1], f1[2 * j + 2], f1[2 * j + 1]), reg_layer, REGION_FRILL)
    new_face(bm, (f0[10], left0, left1, f1[20]), reg_layer, REGION_FRILL)
    new_face(bm, (left0, b0[0], b1[0], left1), reg_layer, REGION_FRILL)
    for j in range(10):
        new_face(bm, (b0[j], b1[2 * j + 1], b1[2 * j]), reg_layer, REGION_FRILL)
        new_face(bm, (b0[j], b0[j + 1], b1[2 * j + 1]), reg_layer, REGION_FRILL)
        new_face(bm, (b0[j + 1], b1[2 * j + 2], b1[2 * j + 1]), reg_layer, REGION_FRILL)
    new_face(bm, (b0[10], right0, right1, b1[20]), reg_layer, REGION_FRILL)
    new_face(bm, (right0, f0[0], f1[0], right1), reg_layer, REGION_FRILL)

    # Rings 2, 3, 4 (pure 44-vert quad loops sweeping smoothly to the rounded outer margin!)
    prev_loop = ring1
    outer_ring = ring1
    for ri in (2, 3, 4):
        ring_v = _make_44_ring(ri)
        bridge_rings(bm, prev_loop, ring_v, reg_layer, REGION_FRILL)
        prev_loop = ring_v
        outer_ring = ring_v

    # 4 smooth passes at skull-to-frill root & lower squamosal corners -> ZERO pinch or black crease!
    sq_verts = [ring1[k] for k in (0, 1, 19, 20, 21, 22, 23, 41, 42, 43)]
    for _ in range(4):
        bmesh.ops.smooth_vert(bm, verts=root_loop + ring0 + sq_verts, factor=0.32, use_axis_x=True, use_axis_y=True, use_axis_z=True)

    # Thick rounded 20-segment outer margin + 8 paired sculpted organic triangular epoccipitals!
    rim_faces = []
    new_face(bm, (outer_ring[20], outer_ring[21], outer_ring[22]), reg_layer, REGION_FRILL)
    new_face(bm, (outer_ring[0], outer_ring[42], outer_ring[43]), reg_layer, REGION_FRILL)
    for i in range(20):
        f_a, f_b = outer_ring[i], outer_ring[i + 1]
        b_a, b_b = outer_ring[42 - i], outer_ring[41 - i]
        rf_q = new_face(bm, (f_a, f_b, b_b, b_a), reg_layer, REGION_FRILL)
        rim_faces.append((i, rf_q))

    # 8 symmetric natural pyramidal epoccipitals (`2,4,6,8` + `11,13,15,17`) with tapered tips & smooth rim valleys!
    ep_size = fcfg["epoccipital_size"] * hlen * (0.64 if stage == 0 else (0.86 if stage == 1 else 1.08))
    ep_slots = {2: 0.88, 4: 1.00, 6: 1.04, 8: 0.96, 11: 0.96, 13: 1.04, 15: 1.00, 17: 0.88}
    for i, rf_q in rim_faces:
        scale_ep = ep_slots.get(i, 0.0)
        if scale_ep <= 0.0 or not rf_q.is_valid:
            continue
        th_mid = 0.5 * (thetas_20[i] + thetas_20[i + 1])
        out_dir = (Vector((sin(th_mid), 0.0, 0.0)) * 0.88 + frill_axis * (0.28 + 0.84 * max(0.0, cos(th_mid))) + frill_normal * 0.22).normalized()
        sz_i = ep_size * scale_ep
        ins = bmesh.ops.inset_region(bm, faces=[rf_q], thickness=f_thick * 0.14, depth=sz_i * 0.22, use_boundary=True, use_even_offset=True)
        for sf in ins["faces"]:
            sf[reg_layer] = REGION_FRILL
        c_mid = rf_q.calc_center_median()
        # Taper cleanly to a rounded pyramidal bone apex (never a flat square peg!)
        extrude_digit(
            bm,
            [rf_q],
            [(c_mid + out_dir * (sz_i * 0.42), out_dir, sz_i * 0.20, f_thick * 0.15, f_thick * 0.15)],
            reg_layer,
            REGION_FRILL_RIM,
        )

    return {
        "frill_center": root_center + frill_axis * (f_len * 0.52),
        "frill_axis": frill_axis,
        "frill_normal": frill_normal,
        "frill_len": f_len,
        "frill_hw": f_hw,
    }


def _build_skull_frill_horns_and_jaw(bm, occiput_ring, frame, stage, reg_layer):
    """Split 32-vert occiput into deep skull, hooked beak, 3D frill, 3 horns, epijugals & jaw."""
    bones = frame["bones"]
    spec = frame["spec"]
    sc = frame["scale"]
    sb, sn, fwd, up, hlen = anatomy.head_basis(bones)
    hdepth = spec["head"]["depth"] * sc
    hwidth = spec["head"]["width"] * sc
    jaw_hinge, jaw_tip = bones["jaw"]

    # 32-vert occiput -> 7 internal pharynx verts (exact Raptor manifold split!)
    left_c = occiput_ring[8].co
    right_c = occiput_ring[24].co
    pharynx = []
    for i in range(1, 8):
        t = i / 8.0
        arch = sin(pi * t)
        p = left_c.lerp(right_c, t) - fwd * (0.03 * sc * arch) + up * (0.015 * sc * arch)
        pharynx.append(bm.verts.new(p))

    upper_start = [occiput_ring[k] for k in range(0, 9)] + pharynx + [occiput_ring[k] for k in range(24, 32)]
    lower_start = (
        [pharynx[3], pharynx[2], pharynx[1], pharynx[0], occiput_ring[8]]
        + [occiput_ring[k] for k in range(9, 25)]
        + [pharynx[6], pharynx[5], pharynx[4]]
    )

    def hpt(along, up_f, x=0.0):
        return sb + fwd * (along * hlen) + up * (up_f * hdepth) + Vector((x, 0.0, 0.0))

    upper_stations = [
        ("sk_fr_b",  0.04,  0.46, -0.34, 0.55, 0.64, 0.04, 0.08, 0.14, False),
        ("sk_fr_f",  0.14,  0.50, -0.35, 0.57, 0.68, 0.08, 0.14, 0.16, False),
        ("sk_gap",   0.23,  0.52, -0.34, 0.54, 0.66, 0.14, 0.14, 0.16, False),
        ("sk_orb_b", 0.32,  0.54, -0.32, 0.48, 0.58, 0.18, 0.10, 0.16, False),
        ("sk_orb_m", 0.42,  0.52, -0.30, 0.44, 0.52, 0.16, 0.06, 0.16, False),
        ("sk_orb_f", 0.52,  0.46, -0.27, 0.36, 0.46, 0.08, 0.02, 0.15, False),
        ("sk_nar_b", 0.63,  0.40, -0.24, 0.30, 0.40, 0.02, 0.00, 0.14, False),
        ("sk_nas_m", 0.74,  0.38, -0.22, 0.26, 0.35, 0.00, 0.00, 0.12, False),
        ("sk_nas_f", 0.85,  0.32, -0.21, 0.22, 0.30, 0.00, 0.00, 0.10, False),
        ("bk_base",  0.94,  0.24, -0.21, 0.21, 0.29, 0.00, 0.00, 0.08, True),
        ("bk_hook",  1.01,  0.11, -0.25, 0.15, 0.20, 0.00, 0.00, 0.06, True),
        ("bk_tip",   1.06, -0.04, -0.30, 0.08, 0.10, 0.00, 0.00, 0.03, True),
    ]

    upper_rings = [upper_start]
    upper_face_grid = {}
    fracs = (0.04, 0.14, 0.28, 0.44, 0.62, 0.78, 0.91, 1.00)
    w_prof = (0.36, 0.72, 0.92, 0.98, 1.00, 1.04, 1.00, 0.94)

    for r_idx, (tag, along, zt, zl, wt, wl, brow, cheek, vault, is_beak) in enumerate(upper_stations):
        pts = [None] * 24
        pts[0] = hpt(along, zt, 0.0)
        for j in range(1, 9):
            f = fracs[j - 1]
            w_val = (wt * (1.0 - f) + wl * f) * w_prof[j - 1] * hwidth
            if j in (2, 3):
                w_val += brow * hwidth * (1.0 if j == 2 else 0.78)
            if j in (5, 6, 7):
                w_val += cheek * hwidth * (1.0 if j == 6 else 0.65)
            if is_beak:
                w_val *= 0.95
            zf = zt * (1.0 - f) + zl * f
            if j == 2:
                zf += brow * 0.26
            pts[j] = hpt(along, zf, w_val)
            pts[24 - j] = hpt(along, zf, -w_val)

        inner_w = max(0.005, wl * hwidth * 0.78)
        pal_specs = ((9, 0.84, 0.20), (10, 0.56, 0.56), (11, 0.28, 0.90), (12, 0.00, 1.00))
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

    tip = upper_rings[-1]
    tip_c = sum((v.co for v in tip), Vector()) / 24.0 + fwd * (0.015 * sc) - up * (0.025 * sc)
    tip_front = [bm.verts.new(v.co.lerp(tip_c, 0.52) - up * (0.016 * sc)) for v in tip]
    for k in range(24):
        kn = (k + 1) % 24
        reg = REGION_ORAL_UPPER if 8 <= k <= 15 else REGION_BEAK_UPPER
        new_face(bm, (tip[k], tip[kn], tip_front[kn], tip_front[k]), reg_layer, reg)
    new_face(bm, (tip_front[0], tip_front[1], tip_front[23]), reg_layer, REGION_BEAK_UPPER)
    for k in range(1, 11):
        reg = REGION_ORAL_UPPER if k >= 8 else REGION_BEAK_UPPER
        new_face(bm, (tip_front[k], tip_front[k + 1], tip_front[23 - k], tip_front[24 - k]), reg_layer, reg)
    new_face(bm, (tip_front[11], tip_front[12], tip_front[13]), reg_layer, REGION_ORAL_UPPER)

    # 1. Swept-back 3D double-curved Frill + compact organic Epoccipitals
    frill_lm = _build_frill_from_skull(bm, upper_rings, upper_face_grid, frame, stage, reg_layer)

    # 2. Smoothly emerging Brow Horns & Nasal Horn (ZERO inward fold!)
    brow_l_st = anatomy.horn_curve(frame, spec["horns"]["brow"], +1.0, stage, n_samples=8)
    brow_r_st = anatomy.horn_curve(frame, spec["horns"]["brow"], -1.0, stage, n_samples=8)
    nasal_st = anatomy.horn_curve(frame, spec["horns"]["nasal"], +1.0, stage, n_samples=6)
    _loft_horn_from_patch(bm, upper_rings, upper_face_grid, 3, 5, (1, 2), brow_l_st, reg_layer)
    _loft_horn_from_patch(bm, upper_rings, upper_face_grid, 3, 5, (21, 22), brow_r_st, reg_layer)
    _loft_horn_from_patch(bm, upper_rings, upper_face_grid, 7, 9, (23, 0), nasal_st, reg_layer)

    # 3. Clean blunt conical Epijugal cheek bosses (zero tight overhang fold -> zero bake artifact!)
    bmesh.ops.recalc_face_normals(bm, faces=list(bm.faces))
    for side, col in ((1.0, 6), (-1.0, 17)):
        ef = upper_face_grid.get((2, col))
        if ef is not None and ef.is_valid:
            ej_h = hdepth * (0.075 if stage == 0 else (0.105 if stage == 1 else 0.130))
            ins1 = bmesh.ops.inset_region(bm, faces=[ef], thickness=hdepth * 0.018, depth=ej_h * 0.48, use_boundary=True, use_even_offset=True)
            for sf in ins1["faces"]:
                sf[reg_layer] = REGION_HORN_BASE
            ins2 = bmesh.ops.inset_region(bm, faces=[ef], thickness=hdepth * 0.022, depth=ej_h * 0.52, use_boundary=True, use_even_offset=True)
            for sf in ins2["faces"]:
                sf[reg_layer] = REGION_HORN_BASE
            ef[reg_layer] = REGION_HORN_BASE
            # Nudge apex gently downward-outward without folding under the cheek
            for v in ef.verts:
                v.co += Vector((side * 0.012 * sc, 0.0, -0.015 * sc))

    bmesh.ops.recalc_face_normals(bm, faces=list(bm.faces))

    # 4. Recessed 3D Eye Sockets under the overhanging supraorbital brow
    eye_rad = spec["head"]["eye_radius"] * sc * 1.18
    eye_fwd = spec["head"]["eye_forward"]
    eye_up_f = spec["head"]["eye_up"]
    eye_x = hwidth * 0.46
    eye_center_l = hpt(eye_fwd, eye_up_f * 0.45, eye_x)
    eye_center_r = hpt(eye_fwd, eye_up_f * 0.45, -eye_x)
    gaze_l = (Vector((0.90, 0.0, 0.0)) + fwd * 0.38 + up * 0.02).normalized()
    gaze_r = (Vector((-0.90, 0.0, 0.0)) + fwd * 0.38 + up * 0.02).normalized()

    for side, cols, ec, gz in ((1, (4, 5), eye_center_l, gaze_l), (-1, (18, 19), eye_center_r, gaze_r)):
        eye_faces = [upper_face_grid[(r, c)] for r in (3, 4) for c in cols if (r, c) in upper_face_grid]
        carve_eye_socket(
            bm, eye_faces, ec, gz, up, eye_rad, reg_layer,
            brow_lift_scale=0.26, lid_open_v=0.76, lid_open_h=1.06, scowl=0.10,
        )

    # 5. Deep recessed oblique nostrils
    for side, col in ((1, 3), (-1, 20)):
        n_faces = [upper_face_grid[(r, col)] for r in (6, 7) if (r, col) in upper_face_grid]
        carve_nostril(
            bm, n_faces, side, reg_layer,
            r_long=0.044 * sc, r_short=0.022 * sc, tilt=0.20, pit_depth=0.018 * sc,
        )

    # 6. Heavy Lower Mandible + Oral Floor + Predentary Keratin Beak
    lower_stations = [
        ("jw_hinge",  0.16, -0.35, -0.76, 0.56, 0.42, 0.14, False),
        ("jw_cheek",  0.32, -0.32, -0.72, 0.50, 0.38, 0.15, False),
        ("jw_mid_b",  0.48, -0.28, -0.64, 0.42, 0.32, 0.14, False),
        ("jw_mid_f",  0.64, -0.25, -0.56, 0.35, 0.26, 0.12, False),
        ("jw_dent",   0.78, -0.23, -0.49, 0.28, 0.21, 0.10, False),
        ("jw_beak_b", 0.89, -0.23, -0.44, 0.21, 0.15, 0.08, True),
        ("jw_beak_m", 0.96, -0.24, -0.40, 0.14, 0.10, 0.05, True),
        ("jw_tip",    1.01, -0.26, -0.36, 0.07, 0.05, 0.03, True),
    ]
    lower_rings = [lower_start]
    j_fracs = (0.14, 0.30, 0.48, 0.66, 0.82, 0.93, 0.98, 1.00)
    j_wmult = (1.02, 1.00, 0.95, 0.88, 0.76, 0.56, 0.30, 0.00)

    for r_idx, (tag, along, zl, zb, wl, wb, fdepth, is_beak) in enumerate(lower_stations):
        pts = [None] * 24
        inner_w = max(0.004, wl * hwidth * 0.76)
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
    ltip_c = sum((v.co for v in ltip), Vector()) / 24.0 + fwd * (0.014 * sc) + up * (0.010 * sc)
    ltip_f = [bm.verts.new(v.co.lerp(ltip_c, 0.45)) for v in ltip]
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
        (0.30, 0.22, 0.055, 0.048),
        (0.46, 0.19, 0.050, 0.042),
        (0.62, 0.15, 0.044, 0.036),
        (0.76, 0.10, 0.035, 0.028),
    ):
        tongue_stations.append((hpt(al, -0.36 + 0.10 * (al - 0.30), 0.0), fwd, hw_f * hwidth, tu_f * hdepth, td_f * hdepth))
    tongue_tip = hpt(0.86, -0.28, 0.0)

    return {
        **frill_lm,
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
        "brow_l_stations": brow_l_st,
        "brow_r_stations": brow_r_st,
        "nasal_stations": nasal_st,
        "tongue_stations": tongue_stations,
        "tongue_tip": tongue_tip,
    }


def _build_limb(bm, socket_loop, stations, side, is_hind, frame, stage, reg_layer):
    s = float(side)
    sc = frame["scale"]
    g = frame["spec"]["girth"]
    bones = frame["bones"]
    suf = "l" if side > 0 else "r"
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
    bone_key = f"toe_{suf}" if is_hind else f"finger_{suf}"
    ball = bones[bone_key][0]
    tip = bones[bone_key][1]
    tlen = (tip - ball).length
    rad = (g["toe"] if is_hind else g["arm"][3] * 0.62) * sc * (0.94, 1.0, 1.08)[stage]
    rx_pad = rad * (2.25 if is_hind else 2.20)
    ry_pad = rad * (2.05 if is_hind else 1.98)
    pad_h = max(0.040 * sc, ball.z * 0.92)
    sole_z = 0.008 * sc

    toe_specs = [
        ([(13, 14)], [
            (Vector((ball.x - s * (rx_pad * 0.65 + tlen * 0.14), ball.y - ry_pad * 0.58 - tlen * 0.30, sole_z + rad * 0.60)), Vector((-s * 0.38, -0.92, -0.06)), rad * 0.86, rad * 0.64, rad * 0.56),
        ]),
        ([(15, 0)], [
            (Vector((ball.x - s * (rx_pad * 0.22), ball.y - ry_pad * 0.84 - tlen * 0.42, sole_z + rad * 0.64)), Vector((-s * 0.12, -0.99, -0.06)), rad * 0.96, rad * 0.70, rad * 0.60),
        ]),
        ([(0, 1)], [
            (Vector((ball.x + s * (rx_pad * 0.22), ball.y - ry_pad * 0.84 - tlen * 0.42, sole_z + rad * 0.64)), Vector((s * 0.12, -0.99, -0.06)), rad * 0.96, rad * 0.70, rad * 0.60),
        ]),
        ([(2, 3)], [
            (Vector((ball.x + s * (rx_pad * 0.65 + tlen * 0.14), ball.y - ry_pad * 0.58 - tlen * 0.30, sole_z + rad * 0.60)), Vector((s * 0.38, -0.92, -0.06)), rad * 0.86, rad * 0.64, rad * 0.56),
        ]),
    ]
    hoof_anchors = build_quadruped_foot(bm, ball_top, ball, side, rx_pad, ry_pad, pad_h, toe_specs, reg_layer, reg_foot, sole_z=sole_z)
    hooves = [(bone_key, c, d, rx * 1.06, rzt * 1.04, rzb * 1.00, rad * 1.18) for (c, d, rx, rzt, rzb) in hoof_anchors]
    return collar_ring, hooves


def build_cage(frame, stage, name="Triceratops_Cage"):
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
        bm, grid_rings[0], Vector((0.0, t0_y + 0.06 * sc, t0_z - 0.005 * sc)), reg_layer, REGION_TAIL, flip=False
    )

    head_lm = _build_skull_frill_horns_and_jaw(bm, grid_rings[-1], frame, stage, reg_layer)

    hoof_entries = []
    smooth_verts = set()
    for side, h_col, s_col in ((1, 9, 9), (-1, 19, 19)):
        hip_loop = extract_patch_loop(bm, grid_rings, 12, 16, h_col, h_col + 4, face_lookup, SPINE_SIDES)
        hc, hh = _build_limb(bm, hip_loop, anatomy.hind_stations(frame, side, stage), side, True, frame, stage, reg_layer)
        hoof_entries.extend(hh)

        sh_loop = extract_patch_loop(bm, grid_rings, 21, 25, s_col, s_col + 4, face_lookup, SPINE_SIDES)
        sc_r, fh = _build_limb(bm, sh_loop, anatomy.fore_stations(frame, side, stage), side, False, frame, stage, reg_layer)
        hoof_entries.extend(fh)

        for v in hip_loop + hc + sh_loop + sc_r:
            smooth_verts.add(v)
            for e in v.link_edges:
                ov = e.other_vert(v)
                if abs(ov.co.x) > 0.12 * sc and abs(ov.co.y) > 0.14 * sc:
                    smooth_verts.add(ov)

    sv_list = list(smooth_verts)
    for _ in range(4):
        bmesh.ops.smooth_vert(bm, verts=sv_list, factor=0.35, use_axis_x=True, use_axis_y=True, use_axis_z=True)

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
        "neck_split_y": frame["bones"]["spine_02"][1].y - 0.16 * sc,
        "tail_split_y": frame["bones"]["tail_03"][0].y,
    }
    return obj, landmarks
