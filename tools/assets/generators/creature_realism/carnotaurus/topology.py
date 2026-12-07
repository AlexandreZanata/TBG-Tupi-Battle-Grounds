"""Controlled closed-manifold BMesh quad-flow cage for Creature Realism Carnotaurus (CR04).

Builds a 100% manifold, outward-wound quad cage with semantic `cr_region` face IDs:
  - 32-ring axial spine from tail tip through deep saddle-fitted ribcage & thick bull neck
  - Closed-manifold 24-ring short deep bulldog skull + massive squared lower mandible
    joined via an internal 7-vertex pharynx bridge (unfolds cleanly during bite/roar!)
  - Twin thick curved supraorbital brow horns extruded DIRECTLY from the frontal skull
    roof (`REGION_HORN_BASE` -> `REGION_HORN`), 100% organic skull integration (ZERO glued cones!)
  - 3-pass recessed 3D orbital sockets + oblique recessed nostrils
  - Stitched 16-vert cursorial hindlimbs + 3-toed grounded abelisaurid feet + hallux dewclaw
  - Stitched 10-vert tiny vestigial abelisaurid arms tucked naturally against the chest
"""

from math import cos, pi, radians, sin, tau

import bmesh
import bpy
from mathutils import Quaternion, Vector

from generators.creature_realism.herbivores import cage_ops as ops
from generators.creature_realism.herbivores.cage_ops import (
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

from . import anatomy

SPINE_SIDES = 32
SKULL_SIDES = 24


def _build_bulldog_skull_and_jaw(bm, occiput_ring, lm, reg_layer):
    """Split 32-vert occiput into 24-vert short deep bulldog skull + 24-vert squared mandible.

    Extrudes the iconic twin curved supraorbital bull horns DIRECTLY out of the frontal skull
    roof quads so horn collars and sheaths blend seamlessly into living skull skin!
    """
    sc = lm["scale"]
    w = lm["warp"]
    sb = lm["skull_base"]
    fwd = lm["head_fwd"]
    up = lm["head_up"]
    hl = lm["head_len"]
    hw = lm["head_width"]
    hd = lm["head_depth"]

    def hpt(al, uf, sx=0.0):
        return sb + fwd * (al * hl) + up * (uf * hd) + Vector((sx, 0.0, 0.0))

    # 7 internal pharynx bridge vertices linking left mouth corner (k=8) to right (k=24)
    c_l = occiput_ring[8].co
    c_r = occiput_ring[24].co
    pharynx_mid = hpt(0.08, -0.10, 0.0)
    pharynx = []
    for i in range(1, 8):
        t = i / 8.0
        px = c_l.x * (1.0 - t) + c_r.x * t
        arch = sin(pi * t)
        py = c_l.y * (1.0 - t) + c_r.y * t + 0.025 * sc * arch
        pz = pharynx_mid.z - 0.015 * sc * arch
        pharynx.append(bm.verts.new(Vector((px, py, pz))))

    # Upper skull 24-vert loop: occiput[0..8] + pharynx[0..6] + occiput[24..31]
    upper_loop = list(occiput_ring[0:9]) + list(pharynx) + list(occiput_ring[24:32])
    # Lower jaw 24-vert loop: pharynx[3..0] + occiput[8..24] + pharynx[6..4]
    lower_loop = list(reversed(pharynx[0:4])) + list(occiput_ring[8:25]) + list(reversed(pharynx[4:7]))
    assert len(upper_loop) == SKULL_SIDES and len(lower_loop) == SKULL_SIDES

    # --- UPPER SHORT DEEP ABELISAURID BULLDOG SKULL (11 rings!) ---
    # Notice the steep tall boxy snout and abrupt vertical anterior drop (true *Carnotaurus*!).
    # (along_frac, rx_scale, z_top_frac, z_lip_frac, z_palate_frac, boxiness)
    u_specs = (
        (0.10, 0.56, 0.44, -0.20, -0.06, 0.25),  # r=0 behind orbit / temporal (tucked closed cheek rictus!)
        (0.24, 0.54, 0.46, -0.19, -0.04, 0.30),  # r=1 horn root / rear orbit
        (0.38, 0.52, 0.44, -0.18, -0.02, 0.35),  # r=2 mid orbit / horn front
        (0.50, 0.48, 0.39, -0.18, -0.01, 0.40),  # r=3 anterior orbit / lacrimal
        (0.62, 0.44, 0.35, -0.19, -0.02, 0.44),  # r=4 deep maxilla / antorbital
        (0.74, 0.40, 0.32, -0.20, -0.03, 0.46),  # r=5 tall boxy mid-snout
        (0.84, 0.36, 0.28, -0.20, -0.04, 0.48),  # r=6 nasal bridge / nostril rear
        (0.93, 0.32, 0.22, -0.20, -0.06, 0.46),  # r=7 steep vertical snout front (nostril!)
        (1.00, 0.26, 0.14, -0.20, -0.08, 0.42),  # r=8 premaxilla blunt drop
        (1.05, 0.18, 0.04, -0.19, -0.10, 0.35),  # r=9 blunt bulldog nose tip
    )

    u_rings = [upper_loop]
    u_faces = {}
    prev = upper_loop
    for r_idx, (al, rxs, ztop, zlip, zpal, boxy) in enumerate(u_specs):
        rx = hw * rxs
        pts = []
        for k in range(SKULL_SIDES):
            if k <= 8:
                # Dorsal midline (0) down left side to left lip rim (8)
                t = k / 8.0
                ang = t * (pi * 0.56)
                sx = (sin(ang) ** (1.0 - 0.28 * boxy)) * rx
                uf = ztop * cos(t * pi * 0.5) + zlip * (1.0 - cos(t * pi * 0.5))
                # Slight overhanging supraorbital brow flare at k=2..4 around orbit!
                if r_idx in (1, 2, 3) and k in (2, 3):
                    sx *= 1.08
                    uf += 0.035
                pts.append(hpt(al, uf, sx))
            elif k <= 15:
                # Vaulted internal hard palate & gingival arc (k=9..15, strictly inside mouth!)
                t = (k - 8) / 8.0  # 1/8 .. 7/8 across left -> right
                px = rx * 0.78 * cos(t * pi)
                vault = sin(t * pi)
                uf = zlip + (zpal - zlip) * (0.45 + 0.55 * vault)
                pts.append(hpt(al - 0.015 * vault, uf, px))
            else:
                # Right lip rim (16) up right side to dorsal midline (23 -> 0)
                t = (SKULL_SIDES - k) / 8.0
                ang = t * (pi * 0.56)
                sx = -(sin(ang) ** (1.0 - 0.28 * boxy)) * rx
                uf = ztop * cos(t * pi * 0.5) + zlip * (1.0 - cos(t * pi * 0.5))
                if r_idx in (1, 2, 3) and k in (21, 22):
                    sx *= 1.08
                    uf += 0.035
                pts.append(hpt(al, uf, sx))

        ring = [bm.verts.new(p) for p in pts]
        for k in range(SKULL_SIDES):
            kn = (k + 1) % SKULL_SIDES
            # Columns 8..15 are strictly internal upper oral palate/gums (crisp lip border at k=8 & k=16!)
            if 8 <= k <= 15:
                rid = REGION_ORAL_THROAT if r_idx == 0 else REGION_ORAL_UPPER
            else:
                rid = REGION_HEAD
            u_faces[(r_idx, k)] = ops.new_face(bm, (prev[k], prev[kn], ring[kn], ring[k]), reg_layer, rid)
        u_rings.append(ring)
        prev = ring

    # Close blunt anterior bulldog nose tip cleanly with symmetric quad cap
    tip_c = hpt(1.09, -0.07, 0.0)
    ops.cap_symmetric_ring(bm, u_rings[-1], tip_c, reg_layer, REGION_HEAD, flip=True, shrink=0.42)

    # --- MASSIVE SQUARED LOWER MANDIBLE (9 rings!) ---
    # (along_frac, rx_scale, z_lip_frac, z_bot_frac, z_floor_frac)
    l_specs = (
        (0.12, 0.52, -0.20, -0.58, -0.32),  # r=0 massive jaw hinge / pterygoideus
        (0.28, 0.48, -0.21, -0.56, -0.32),  # r=1 surangular cheek
        (0.44, 0.43, -0.22, -0.53, -0.31),  # r=2 deep dentary mid
        (0.60, 0.37, -0.23, -0.50, -0.31),  # r=3 mid-front dentary
        (0.74, 0.32, -0.24, -0.47, -0.31),  # r=4 stout anterior jaw
        (0.86, 0.27, -0.24, -0.44, -0.30),  # r=5 squared chin curve
        (0.96, 0.21, -0.24, -0.40, -0.29),  # r=6 chin symphysis
        (1.02, 0.14, -0.25, -0.35, -0.28),  # r=7 blunt jaw tip
    )

    l_rings = [lower_loop]
    prev_l = lower_loop
    for r_idx, (al, rxs, zlip, zbot, zfl) in enumerate(l_specs):
        rx = hw * rxs
        pts = []
        # Map k=0..23 around lower_loop:
        # k=0..3 = inner floor left -> midline (0=midline floor, 3=left lip),
        # k=4..12 = left outer jaw down to ventral chin midline (12),
        # k=12..20 = ventral chin up right outer jaw to right lip (20),
        # k=21..23 = right inner floor back toward midline (0)
        for k in range(SKULL_SIDES):
            if k <= 3:
                t = k / 3.5
                px = rx * 0.72 * t
                uf = zfl + (zlip - zfl) * (t * t)
                pts.append(hpt(al - 0.015 * (1.0 - t), uf, px))
            elif k <= 12:
                t = (k - 4) / 8.0  # 0=left lip rim (4) .. 1=ventral chin (12)
                ang = t * pi * 0.5
                sx = (cos(ang) ** 0.80) * rx
                uf = zlip * cos(ang) + zbot * sin(ang)
                pts.append(hpt(al, uf, sx))
            elif k <= 20:
                t = (20 - k) / 8.0  # 1=ventral chin (12) .. 0=right lip rim (20)
                ang = t * pi * 0.5
                sx = -(cos(ang) ** 0.80) * rx
                uf = zlip * cos(ang) + zbot * sin(ang)
                pts.append(hpt(al, uf, sx))
            else:
                t = (SKULL_SIDES - k) / 3.5
                px = -rx * 0.72 * t
                uf = zfl + (zlip - zfl) * (t * t)
                pts.append(hpt(al - 0.015 * (1.0 - t), uf, px))

        ring = [bm.verts.new(p) for p in pts]
        for k in range(SKULL_SIDES):
            kn = (k + 1) % SKULL_SIDES
            # Oral floor spans k in (0..3, 20..23); outer mandible spans k in (4..19)
            if k <= 3 or k >= 20:
                rid = REGION_ORAL_THROAT if r_idx == 0 else REGION_ORAL_LOWER
            else:
                rid = REGION_JAW
            ops.new_face(bm, (prev_l[k], prev_l[kn], ring[kn], ring[k]), reg_layer, rid)
        l_rings.append(ring)
        prev_l = ring

    j_tip = hpt(1.06, -0.31, 0.0)
    ops.cap_symmetric_ring(bm, l_rings[-1], j_tip, reg_layer, REGION_JAW, flip=True, shrink=0.52)

    # CRITICAL: Recalc normals BEFORE extruding horns or carving sockets/nostrils!
    bmesh.ops.recalc_face_normals(bm, faces=list(bm.faces))

    # --- EXTRUDE TWIN CURVED SUPRAORBITAL BULL HORNS DIRECTLY FROM SKULL ROOF! ---
    for side, col_pair, h_key in ((1.0, (1, 2), "horn_l_stations"), (-1.0, (21, 22), "horn_r_stations")):
        base_faces = [
            u_faces[(r, c)]
            for r in (1, 2)
            for c in col_pair
            if (r, c) in u_faces and u_faces[(r, c)].is_valid
        ]
        st_list = lm[h_key]
        # Stage 1: rugose bony horn collar (`REGION_HORN_BASE`) rising smoothly from frontal brow!
        p0, t0, r0, _ = st_list[0]
        p1, t1, r1, _ = st_list[1]
        collar_specs = [
            (p0.lerp(p1, 0.35), t0, r0 * 0.94, r0 * 0.78, r0 * 0.78),
        ]
        tip_faces = ops.extrude_digit(bm, base_faces, collar_specs, reg_layer, REGION_HORN_BASE)
        # Stage 2: stout curved keratin bull horn (`REGION_HORN`) -> 4 smooth segments + sculpted blunt tip!
        horn_specs = [
            (cp, tang, rad * 0.95, rad * 0.76, rad * 0.76)
            for cp, tang, rad, _ in st_list[1:]
        ]
        ops.extrude_digit(bm, tip_faces, horn_specs, reg_layer, REGION_HORN)

    # --- RECESSED 3D ORBITAL SOCKETS (SMOOTHLY BELOW THE SUPRAORBITAL BROW!) ---
    bmesh.ops.recalc_face_normals(bm, faces=list(bm.faces))
    for side, cols, ec_key, gz_key in (
        (1.0, (3, 4), "eye_center_l", "gaze_l"),
        (-1.0, (19, 20), "eye_center_r", "gaze_r"),
    ):
        eye_fs = [u_faces[(r, c)] for r in (2, 3) for c in cols if (r, c) in u_faces and u_faces[(r, c)].is_valid]
        ops.carve_eye_socket(
            bm,
            eye_fs,
            lm[ec_key],
            lm[gz_key],
            up,
            lm["eye_radius"],
            reg_layer,
            brow_lift_scale=0.10,
            lid_open_v=0.72,
            lid_open_h=1.06,
            scowl=0.06,
        )

    # --- RECESSED OBLIQUE NOSTRILS NEAR THE BLUNT BULLDOG SNOUT TIP ---
    bmesh.ops.recalc_face_normals(bm, faces=list(bm.faces))
    for side, col in ((1.0, 3), (-1.0, 20)):
        nf = u_faces.get((7, col))
        if nf is not None and nf.is_valid:
            ops.carve_nostril(
                bm, [nf], side, reg_layer,
                r_long=0.024 * sc, r_short=0.013 * sc, tilt=0.22, pit_depth=0.014 * sc,
            )


def _attach_cursorial_leg(bm, socket_loop, lm, side, reg_layer):
    """Loft a 16-vert muscular Carnotaurus hindlimb + heavy 3-toed abelisaurid foot + hallux."""
    suf = "l" if side > 0 else "r"
    sc = lm["scale"]
    leg_reg = REGION_HIND_L if side > 0 else REGION_HIND_R
    foot_reg = REGION_HIND_FOOT_L if side > 0 else REGION_HIND_FOOT_R

    st_list = anatomy.leg_stations(lm, side)
    c0, d0, rx0, ry0, fr0, rb0 = st_list[0]
    first_pts = ops.limb_ring_points(c0, d0, side, 16, rx0, ry0, fr0, rb0, medial_flat=0.86)
    collar_ring, prev_ring = ops.smooth_limb_collar(bm, socket_loop, first_pts, side, reg_layer, leg_reg)

    rings = [collar_ring, prev_ring]
    for idx, (c, d, rx, ry, fr, rb) in enumerate(st_list[1:], start=1):
        pts = ops.limb_ring_points(c, d, side, 16, rx, ry, fr, rb, medial_flat=0.88)
        aligned = ops.align_loop_to_ring(prev_ring, pts)
        ring = [bm.verts.new(p) for p in aligned]
        rid = foot_reg if idx >= 10 else leg_reg
        ops.bridge_rings(bm, prev_ring, ring, reg_layer, rid)
        rings.append(ring)
        prev_ring = ring

    # Heavy 3-toed grounded abelisaurid running foot (Digits II, III, IV + tiny rear hallux)!
    ball = lm["bones"][f"toe_{suf}"][0]
    toe_tip = lm["bones"][f"toe_{suf}"][1]
    fwd_f = (toe_tip - ball)
    fwd_f.z = 0.0
    fwd_f.normalize()
    lat_f = Vector((side, 0.0, 0.0))

    # Build 3 prominent forward running toes + short rear hallux dewclaw
    toe_specs = [
        # Digit III (central longest weight-bearing running toe!)
        (
            [(15, 0), (0, 1)],
            [
                (ball + fwd_f * (0.115 * sc) + Vector((0.0, 0.0, -0.014 * sc)), fwd_f, 0.032 * sc, 0.028 * sc, 0.022 * sc),
                (ball + fwd_f * (0.215 * sc) + Vector((0.0, 0.0, -0.022 * sc)), fwd_f, 0.025 * sc, 0.022 * sc, 0.018 * sc),
            ],
        ),
        # Digit II (inner medial toe)
        (
            [(13, 14), (14, 15)],
            [
                (ball + fwd_f * (0.095 * sc) - lat_f * (0.062 * sc) + Vector((0.0, 0.0, -0.015 * sc)),
                 (fwd_f - lat_f * 0.28).normalized(), 0.026 * sc, 0.023 * sc, 0.019 * sc),
                (ball + fwd_f * (0.178 * sc) - lat_f * (0.088 * sc) + Vector((0.0, 0.0, -0.022 * sc)),
                 (fwd_f - lat_f * 0.25).normalized(), 0.021 * sc, 0.019 * sc, 0.016 * sc),
            ],
        ),
        # Digit IV (outer lateral toe)
        (
            [(1, 2), (2, 3)],
            [
                (ball + fwd_f * (0.092 * sc) + lat_f * (0.066 * sc) + Vector((0.0, 0.0, -0.015 * sc)),
                 (fwd_f + lat_f * 0.30).normalized(), 0.026 * sc, 0.023 * sc, 0.019 * sc),
                (ball + fwd_f * (0.172 * sc) + lat_f * (0.094 * sc) + Vector((0.0, 0.0, -0.022 * sc)),
                 (fwd_f + lat_f * 0.26).normalized(), 0.021 * sc, 0.019 * sc, 0.016 * sc),
            ],
        ),
        # Short vestigial rear-medial hallux dewclaw
        (
            [(10, 11)],
            [
                (ball - fwd_f * (0.068 * sc) - lat_f * (0.048 * sc) + Vector((0.0, 0.0, 0.032 * sc)),
                 (-fwd_f - lat_f * 0.45 + Vector((0.0, 0.0, -0.35))).normalized(),
                 0.015 * sc, 0.014 * sc, 0.013 * sc),
            ],
        ),
    ]

    claw_anchors = ops.build_quadruped_foot(
        bm,
        prev_ring,
        ball,
        side,
        rx_pad=0.078 * sc,
        ry_pad=0.088 * sc,
        pad_height=0.052 * sc,
        toe_specs=toe_specs,
        region_layer=reg_layer,
        foot_region=foot_reg,
        sole_z=max(0.010, ball.z - 0.044 * sc),
    )

    # Localized smoothing along knee & hip collar so transitions flow cleanly
    smooth_vs = list({v for r in (rings[0], rings[1], rings[4], rings[5]) for v in r if v.is_valid})
    bmesh.ops.smooth_vert(bm, verts=smooth_vs, factor=0.35, use_axis_x=True, use_axis_y=True, use_axis_z=True)
    return claw_anchors


def _attach_vestigial_arm(bm, socket_loop, lm, side, reg_layer):
    """Loft a 10-vert authentic short stubby backward-angled abelisaurid arm with smooth collar."""
    sc = lm["scale"]
    arm_reg = REGION_FORE_L if side > 0 else REGION_FORE_R
    st_list = anatomy.arm_stations(lm, side)

    c0, d0, rx0, ry0 = st_list[0]
    first_pts = ops.limb_ring_points(c0, d0, side, len(socket_loop), rx0, ry0, medial_flat=0.92)
    collar_ring, prev = ops.smooth_limb_collar(bm, socket_loop, first_pts, side, reg_layer, arm_reg)

    rings = [collar_ring, prev]
    for c, d, rx, ry in st_list[1:]:
        pts = ops.limb_ring_points(c, d, side, len(socket_loop), rx, ry, medial_flat=0.92)
        aligned = ops.align_loop_to_ring(prev, pts)
        ring = [bm.verts.new(p) for p in aligned]
        ops.bridge_rings(bm, prev, ring, reg_layer, arm_reg)
        rings.append(ring)
        prev = ring

    suf = "l" if side > 0 else "r"
    tip = lm["bones"][f"hand_{suf}"][1] + (lm["bones"][f"hand_{suf}"][1] - lm["bones"][f"hand_{suf}"][0]).normalized() * (0.012 * sc)
    ops.cap_symmetric_ring(bm, prev, tip, reg_layer, arm_reg, flip=True, shrink=0.45)
    smooth_vs = list({v for r in (rings[0], rings[1]) for v in r if v.is_valid})
    bmesh.ops.smooth_vert(bm, verts=smooth_vs, factor=0.42, use_axis_x=True, use_axis_y=True, use_axis_z=True)


def build_cage(lm, name="Carnotaurus_Canonical_Cage"):
    """Assemble the complete closed-manifold quad-flow Carnotaurus cage & store claw anchors."""
    bm = bmesh.new()
    reg_layer = bm.faces.layers.int.new("cr_region")

    stations = anatomy.axial_stations(lm)
    grid_rings = []
    face_lookup = {}
    for r_idx, (cy, cz, rx, rzt, rzb, pitch, shape, is_tail) in enumerate(stations):
        pts = ops.ring_points_axial(cy, cz, rx, rzt, rzb, pitch, shape, sides=SPINE_SIDES)
        ring = [bm.verts.new(p) for p in pts]
        grid_rings.append(ring)
        if r_idx > 0:
            rid = REGION_TAIL if is_tail else REGION_BODY
            for c in range(SPINE_SIDES):
                cn = (c + 1) % SPINE_SIDES
                face_lookup[(r_idx - 1, c)] = ops.new_face(
                    bm, (grid_rings[r_idx - 1][c], grid_rings[r_idx - 1][cn], ring[cn], ring[c]), reg_layer, rid
                )

    # Cap tail tip cleanly
    tail_tip = Vector((0.0, stations[0][0] + 0.08 * lm["scale"], stations[0][1] - 0.01 * lm["scale"]))
    ops.cap_symmetric_ring(bm, grid_rings[0], tail_tip, reg_layer, REGION_TAIL, flip=False, shrink=0.42)

    # Build closed-manifold bulldog skull, twin integrated brow horns, eyes & nostrils
    _build_bulldog_skull_and_jaw(bm, grid_rings[-1], lm, reg_layer)

    # Stitch cursorial hindlimbs onto pelvic flank patches (4x4 = 16-vert loops at r=9..13)
    claw_anchors = {}
    for side, suf, c0, c1 in ((1.0, "l", 7, 11), (-1.0, "r", 21, 25)):
        hip_loop = ops.extract_patch_loop(bm, grid_rings, 9, 13, c0, c1, face_lookup, SPINE_SIDES)
        claw_anchors[suf] = _attach_cursorial_leg(bm, hip_loop, lm, side, reg_layer)

    # Stitch tiny vestigial arms onto anterior pectoral chest patches (2x3 = 10-vert loops centered on glenoid!)
    for side, c0, c1 in ((1.0, 10, 13), (-1.0, 19, 22)):
        sh_loop = ops.extract_patch_loop(bm, grid_rings, 17, 19, c0, c1, face_lookup, SPINE_SIDES)
        _attach_vestigial_arm(bm, sh_loop, lm, side, reg_layer)

    bmesh.ops.recalc_face_normals(bm, faces=list(bm.faces))
    ops.assert_manifold(bm, name)

    mesh = bpy.data.meshes.new(name)
    bm.to_mesh(mesh)
    bm.free()
    for p in mesh.polygons:
        p.use_smooth = True
    obj = bpy.data.objects.new(name, mesh)
    bpy.context.collection.objects.link(obj)
    lm["claw_anchors"] = claw_anchors
    return obj
