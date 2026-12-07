"""Controlled closed-manifold BMesh quad-flow cage for Creature Realism Tyrannosaurus rex.

Replaces the legacy SDF voxel blob with a 100% manifold, outward-wound quad cage with
semantic `cr_region` face IDs:
  - 32-ring axial spine from tail tip through deep saddle-fitted ribcage, gastralia belly,
    pelvis, and massive S-curved muscular tyrannosaur neck
  - 24-ring iconic *Tyrannosaurus rex* skull: broad rear temporal cranium narrowing into a
    deep bone-crushing squared snout, twin extruded rugose lacrimal brow bosses
    (`REGION_HORN_BASE`), recessed forward-angled binocular orbits, oblique nostrils,
    deep scalloped maxilla & heavy bone-crushing dentary jaw joined via a 7-vert pharynx
  - Seamlessly stitched 16-vert muscular pillar hindlimbs + heavy 3-toed predatory feet + hallux
  - Seamlessly stitched 10-vert iconic tiny 2-fingered Tyrannosaurus forelimbs
"""

from math import cos, pi, sin

import bmesh
import bpy
from mathutils import Vector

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


def _build_tyrant_skull_and_jaw(bm, occiput_ring, lm, reg_layer):
    """Split 32-vert occiput into 24-vert massive binocular T-Rex cranium + heavy mandible."""
    sc = lm["scale"]
    sb = lm["skull_base"]
    fwd = lm["head_fwd"]
    up = lm["head_up"]
    hl = lm["head_len"]
    hw = lm["head_width"]
    hd = lm["head_depth"]

    def hpt(al, uf, sx=0.0):
        return sb + fwd * (al * hl) + up * (uf * hd) + Vector((sx, 0.0, 0.0))

    # 7 internal pharynx vertices joining left mouth corner (k=8) to right (k=24)
    c_l = occiput_ring[8].co
    c_r = occiput_ring[24].co
    pharynx_mid = hpt(0.08, -0.10, 0.0)
    pharynx = []
    for i in range(1, 8):
        t = i / 8.0
        px = c_l.x * (1.0 - t) + c_r.x * t
        arch = sin(pi * t)
        py = c_l.y * (1.0 - t) + c_r.y * t + 0.045 * sc * arch
        pz = pharynx_mid.z - 0.025 * sc * arch
        pharynx.append(bm.verts.new(Vector((px, py, pz))))

    upper_loop = list(occiput_ring[0:9]) + list(pharynx) + list(occiput_ring[24:32])
    lower_loop = list(reversed(pharynx[0:4])) + list(occiput_ring[8:25]) + list(reversed(pharynx[4:7]))
    assert len(upper_loop) == SKULL_SIDES and len(lower_loop) == SKULL_SIDES

    # --- MASSIVE UPPER TYRANNOSAURUS CRANIUM (11 rings!) ---
    # Classic T-Rex dorsal profile: huge broad temporal rear cranium (`rxs=0.56`) stepping cleanly
    # inward ahead of the binocular orbit (`rxs=0.39 -> 0.30`) with deep muscular bone-crushing maxilla!
    # (along_frac, rx_scale, z_top_frac, z_lip_frac, z_palate_frac, boxiness)
    u_specs = (
        (0.09, 0.58, 0.46, -0.21, -0.05, 0.30),  # r=0 rear temporal / massive jugal cheek
        (0.20, 0.55, 0.49, -0.20, -0.03, 0.36),  # r=1 postorbital brow rear
        (0.32, 0.50, 0.48, -0.19, -0.01, 0.44),  # r=2 mid binocular orbit / lacrimal crest!
        (0.44, 0.43, 0.45, -0.19, -0.01, 0.50),  # r=3 anterior orbit / pinched antorbital step!
        (0.56, 0.39, 0.42, -0.20, -0.02, 0.54),  # r=4 deep boxy maxilla / nasal arch
        (0.68, 0.37, 0.39, -0.21, -0.03, 0.56),  # r=5 mid-snout rugose nasal table
        (0.79, 0.35, 0.36, -0.21, -0.04, 0.56),  # r=6 anterior maxilla / nostril rear
        (0.89, 0.33, 0.31, -0.20, -0.05, 0.52),  # r=7 broad squared premaxilla & nostril!
        (0.97, 0.28, 0.22, -0.19, -0.07, 0.48),  # r=8 premaxilla steep blunt front drop
        (1.03, 0.20, 0.10, -0.17, -0.09, 0.40),  # r=9 blunt powerhouse snout tip
    )

    u_rings = [upper_loop]
    u_faces = {}
    prev = upper_loop
    for r_idx, (al, rxs, ztop, zlip, zpal, boxy) in enumerate(u_specs):
        rx = hw * rxs
        pts = []
        for k in range(SKULL_SIDES):
            if k <= 8:
                t = k / 8.0
                ang = t * (pi * 0.56)
                sx = rx * (sin(ang) ** (1.0 - boxy * 0.40))
                # Subtle scalloped tyrannosaur lip flare along mid-maxilla
                scallop = -0.025 * sin(pi * max(0.0, (al - 0.35) / 0.55)) if k in (7, 8) else 0.0
                zf = ztop * cos(ang) + (zlip + scallop) * (1.0 - cos(ang))
                # Slight flat-topped rugose nasal table along midline (k=0..2)
                if k in (1, 2) and al >= 0.38:
                    zf += 0.020 * (1.0 - t)
            elif k <= 15:
                t = (k - 8) / 8.0
                sx = rx * 0.80 * (1.0 - 2.0 * t)
                arch = sin(pi * t)
                zf = zlip * (1.0 - 0.85 * arch) + zpal * (0.85 * arch)
            else:
                t = (SKULL_SIDES - k) / 8.0
                ang = t * (pi * 0.56)
                sx = -rx * (sin(ang) ** (1.0 - boxy * 0.40))
                scallop = -0.025 * sin(pi * max(0.0, (al - 0.35) / 0.55)) if k in (16, 17) else 0.0
                zf = ztop * cos(ang) + (zlip + scallop) * (1.0 - cos(ang))
                if k in (22, 23) and al >= 0.38:
                    zf += 0.020 * (1.0 - t)
            pts.append(hpt(al, zf, sx))
        ring = [bm.verts.new(p) for p in pts]
        for k in range(SKULL_SIDES):
            kn = (k + 1) % SKULL_SIDES
            if 8 <= k <= 15:
                rid = REGION_ORAL_THROAT if r_idx == 0 else REGION_ORAL_UPPER
            else:
                rid = REGION_HEAD
            u_faces[(r_idx, k)] = ops.new_face(bm, (prev[k], prev[kn], ring[kn], ring[k]), reg_layer, rid)
        u_rings.append(ring)
        prev = ring

    s_tip = hpt(1.07, -0.04, 0.0)
    ops.cap_symmetric_ring(bm, u_rings[-1], s_tip, reg_layer, REGION_HEAD, flip=True, shrink=0.52)

    # --- DEEP HEAVY BONE-CRUSHING TYRANNOSAURUS MANDIBLE (8 rings!) ---
    # Deep posterior surangular/pterygoideus jaw mass tapering into a sturdy squared chin!
    # (along_frac, rx_scale, z_rim_frac, z_floor_frac, z_bot_frac)
    l_specs = (
        (0.11, 0.50, -0.22, -0.32, -0.62),  # r=0 massive jaw hinge & pterygoideus bulge
        (0.24, 0.45, -0.23, -0.32, -0.58),  # r=1 surangular cheek
        (0.38, 0.39, -0.24, -0.32, -0.54),  # r=2 mid-mandible step
        (0.52, 0.34, -0.25, -0.32, -0.51),  # r=3 deep heavy dentary (clean predatory cleft!)
        (0.67, 0.31, -0.25, -0.32, -0.49),  # r=4 anterior dentary
        (0.81, 0.28, -0.25, -0.31, -0.46),  # r=5 chin swell
        (0.92, 0.24, -0.24, -0.30, -0.43),  # r=6 squared mandibular symphysis
        (0.99, 0.17, -0.22, -0.27, -0.38),  # r=7 blunt lower chin tip
    )

    l_rings = [lower_loop]
    prev_l = lower_loop
    for r_idx, (al, rxs, zrim, zfl, zbot) in enumerate(l_specs):
        rx = hw * rxs
        pts = []
        for k in range(SKULL_SIDES):
            if k <= 3:
                t = k / 4.0
                sx = rx * 0.78 * t
                zf = zfl * (1.0 - t) + zrim * t
            elif k <= 12:
                t = (k - 4) / 8.0
                ang = t * (pi * 0.50)
                sx = rx * (max(0.0, cos(ang)) ** 0.78)
                zf = zrim * cos(ang) + zbot * (1.0 - cos(ang))
            elif k <= 20:
                t = (20 - k) / 8.0
                ang = t * (pi * 0.50)
                sx = -rx * (max(0.0, cos(ang)) ** 0.78)
                zf = zrim * cos(ang) + zbot * (1.0 - cos(ang))
            else:
                t = (SKULL_SIDES - k) / 4.0
                sx = -rx * 0.78 * t
                zf = zfl * (1.0 - t) + zrim * t
            pts.append(hpt(al, zf, sx))
        ring = [bm.verts.new(p) for p in pts]
        for k in range(SKULL_SIDES):
            kn = (k + 1) % SKULL_SIDES
            if k <= 3 or k >= 20:
                rid = REGION_ORAL_THROAT if r_idx == 0 else REGION_ORAL_LOWER
            else:
                rid = REGION_JAW
            ops.new_face(bm, (prev_l[k], prev_l[kn], ring[kn], ring[k]), reg_layer, rid)
        l_rings.append(ring)
        prev_l = ring

    j_tip = hpt(1.03, -0.26, 0.0)
    ops.cap_symmetric_ring(bm, l_rings[-1], j_tip, reg_layer, REGION_JAW, flip=True, shrink=0.52)

    # Recalc normals BEFORE extruding lacrimal brow bosses & carving sockets/nostrils!
    bmesh.ops.recalc_face_normals(bm, faces=list(bm.faces))

    # --- EXTRUDE RUGOSE TWIN LACRIMAL / POSTORBITAL BROW BOSSES (SINGLE ROW r=2, ZERO BACK-FOLD!) ---
    for col_pair, b_key in (((1, 2), "brow_l_stations"), ((21, 22), "brow_r_stations")):
        base_faces = [
            u_faces[(2, c)]
            for c in col_pair
            if (2, c) in u_faces and u_faces[(2, c)].is_valid
        ]
        st_list = lm[b_key]
        specs = [(cp, tang, rad * 0.90, rad * 0.72, rad * 0.62) for cp, tang, rad, _ in st_list[1:]]
        ops.extrude_digit(bm, base_faces, specs, reg_layer, REGION_HORN_BASE)

    # --- RECESSED BINOCULAR 3D ORBITAL SOCKETS UNDER THE LACRIMAL BROW ---
    bmesh.ops.recalc_face_normals(bm, faces=list(bm.faces))
    for cols, ec_key, gz_key in (
        ((3, 4), "eye_center_l", "gaze_l"),
        ((19, 20), "eye_center_r", "gaze_r"),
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
            brow_lift_scale=0.14,
            lid_open_v=0.74,
            lid_open_h=1.08,
            scowl=0.10,
        )

    # --- RECESSED OBLIQUE TYRANNOSAUR NOSTRILS ---
    bmesh.ops.recalc_face_normals(bm, faces=list(bm.faces))
    for side, col in ((1.0, 3), (-1.0, 20)):
        nf = u_faces.get((7, col))
        if nf is not None and nf.is_valid:
            ops.carve_nostril(
                bm, [nf], side, reg_layer,
                r_long=0.068 * sc, r_short=0.036 * sc, tilt=0.22, pit_depth=0.038 * sc,
            )


def _attach_tyrant_leg(bm, socket_loop, lm, side, reg_layer):
    """Loft a 16-vert titanic pillar hindlimb + 3-toed predatory Tyrannosaurus foot + hallux."""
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
        rid = foot_reg if idx >= 9 else leg_reg
        ops.bridge_rings(bm, prev_ring, ring, reg_layer, rid)
        rings.append(ring)
        prev_ring = ring

    ball = lm["bones"][f"toe_{suf}"][0]
    toe_tip = lm["bones"][f"toe_{suf}"][1]
    fwd_f = toe_tip - ball
    fwd_f.z = 0.0
    fwd_f.normalize()
    lat_f = Vector((side, 0.0, 0.0))

    # Heavy spreading 3-toed tyrannosaur bird-like foot (Digits II, III, IV + raised medial hallux)
    toe_specs = [
        # Digit III (longest massive central toe!)
        (
            [(15, 0), (0, 1)],
            [
                (ball + fwd_f * (0.38 * sc) + Vector((0.0, 0.0, -0.055 * sc)), fwd_f, 0.095 * sc, 0.088 * sc, 0.070 * sc),
                (ball + fwd_f * (0.76 * sc) + Vector((0.0, 0.0, -0.085 * sc)), fwd_f, 0.072 * sc, 0.068 * sc, 0.052 * sc),
            ],
        ),
        # Digit II (inner medial toe)
        (
            [(13, 14), (14, 15)],
            [
                (ball + fwd_f * (0.30 * sc) - lat_f * (0.18 * sc) + Vector((0.0, 0.0, -0.055 * sc)),
                 (fwd_f - lat_f * 0.30).normalized(), 0.082 * sc, 0.074 * sc, 0.060 * sc),
                (ball + fwd_f * (0.60 * sc) - lat_f * (0.28 * sc) + Vector((0.0, 0.0, -0.082 * sc)),
                 (fwd_f - lat_f * 0.28).normalized(), 0.062 * sc, 0.056 * sc, 0.046 * sc),
            ],
        ),
        # Digit IV (outer lateral toe)
        (
            [(1, 2), (2, 3)],
            [
                (ball + fwd_f * (0.29 * sc) + lat_f * (0.19 * sc) + Vector((0.0, 0.0, -0.055 * sc)),
                 (fwd_f + lat_f * 0.32).normalized(), 0.082 * sc, 0.074 * sc, 0.060 * sc),
                (ball + fwd_f * (0.58 * sc) + lat_f * (0.30 * sc) + Vector((0.0, 0.0, -0.082 * sc)),
                 (fwd_f + lat_f * 0.28).normalized(), 0.062 * sc, 0.056 * sc, 0.046 * sc),
            ],
        ),
        # Raised rear-medial dewclaw hallux
        (
            [(10, 11)],
            [
                (ball - fwd_f * (0.18 * sc) - lat_f * (0.14 * sc) + Vector((0.0, 0.0, 0.095 * sc)),
                 (-fwd_f - lat_f * 0.45 + Vector((0.0, 0.0, -0.35))).normalized(),
                 0.045 * sc, 0.042 * sc, 0.038 * sc),
            ],
        ),
    ]

    claw_anchors = ops.build_quadruped_foot(
        bm,
        prev_ring,
        ball,
        side,
        rx_pad=0.21 * sc,
        ry_pad=0.25 * sc,
        pad_height=0.145 * sc,
        toe_specs=toe_specs,
        region_layer=reg_layer,
        foot_region=foot_reg,
        sole_z=max(0.015 * sc, ball.z - 0.135 * sc),
    )

    smooth_vs = list({v for r in (rings[0], rings[1], rings[2], rings[4], rings[5]) for v in r if v.is_valid})
    bmesh.ops.smooth_vert(bm, verts=smooth_vs, factor=0.48, use_axis_x=True, use_axis_y=True, use_axis_z=True)
    return claw_anchors


def _attach_tyrant_arm(bm, socket_loop, lm, side, reg_layer):
    """Loft a 10-vert iconic tiny muscular 2-fingered Tyrannosaurus forelimb."""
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
    tip = lm["bones"][f"finger_{suf}"][1]
    ops.cap_symmetric_ring(bm, prev, tip, reg_layer, arm_reg, flip=True, shrink=0.42)
    smooth_vs = list({v for r in (rings[0], rings[1]) for v in r if v.is_valid})
    bmesh.ops.smooth_vert(bm, verts=smooth_vs, factor=0.40, use_axis_x=True, use_axis_y=True, use_axis_z=True)


def build_cage(lm, name="Tyrannosaurus_Canonical_Cage"):
    """Assemble the complete closed-manifold quad-flow Tyrannosaurus cage & claw anchors."""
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

    tail_tip = Vector((0.0, stations[0][0] + 0.18 * lm["scale"], stations[0][1] - 0.02 * lm["scale"]))
    ops.cap_symmetric_ring(bm, grid_rings[0], tail_tip, reg_layer, REGION_TAIL, flip=False, shrink=0.42)

    _build_tyrant_skull_and_jaw(bm, grid_rings[-1], lm, reg_layer)

    claw_anchors = {}
    for side, suf, c0, c1 in ((1.0, "l", 7, 11), (-1.0, "r", 21, 25)):
        hip_loop = ops.extract_patch_loop(bm, grid_rings, 8, 12, c0, c1, face_lookup, SPINE_SIDES)
        claw_anchors[suf] = _attach_tyrant_leg(bm, hip_loop, lm, side, reg_layer)

    for side, c0, c1 in ((1.0, 10, 13), (-1.0, 19, 22)):
        sh_loop = ops.extract_patch_loop(bm, grid_rings, 17, 19, c0, c1, face_lookup, SPINE_SIDES)
        _attach_tyrant_arm(bm, sh_loop, lm, side, reg_layer)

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
