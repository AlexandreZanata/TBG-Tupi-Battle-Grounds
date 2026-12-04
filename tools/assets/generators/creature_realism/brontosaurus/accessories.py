"""Closed-manifold anatomical accessories for Brontosaurus excelsus.

Generates bone-weighted closed two-manifold subshells across LOD0..LOD3:
- Slender anterior diplodocid peg teeth (confined to front arcade) & sculpted tongue
- Crescentic fore-thumb keratin claws (`Digit I`) + 3 curved hindlimb weight-bearing claws per foot
- Wet 3D glossy eyeballs (`eye_l`, `eye_r`) present at every LOD down to 8-tri octahedra at LOD3
"""

from math import cos, pi, sin
import bpy
import bmesh
from mathutils import Vector


def _add_uv_sphere(
    bm, center, radius_vec, bone_id, bone_layer, acc_kind, kind_layer, segs=12, rings=8
):
    """Build closed outward-facing UV sphere (or octahedron at segs=4, rings=2) into `bm`."""
    cx, cy, cz = center
    rx, ry, rz = radius_vec
    verts_rings = []
    top = bm.verts.new((cx, cy, cz + rz))
    top[bone_layer] = bone_id
    for r in range(1, rings):
        phi = pi * r / rings
        sp, cp = sin(phi), cos(phi)
        ring = []
        for s in range(segs):
            th = 2.0 * pi * s / segs
            v = bm.verts.new(
                (cx + rx * sp * cos(th), cy + ry * sp * sin(th), cz + rz * cp)
            )
            v[bone_layer] = bone_id
            ring.append(v)
        verts_rings.append(ring)
    bot = bm.verts.new((cx, cy, cz - rz))
    bot[bone_layer] = bone_id

    for s in range(segs):
        s1 = (s + 1) % segs
        f = bm.faces.new((top, verts_rings[0][s], verts_rings[0][s1]))
        f[kind_layer] = acc_kind
    for r in range(len(verts_rings) - 1):
        for s in range(segs):
            s1 = (s + 1) % segs
            f = bm.faces.new(
                (
                    verts_rings[r][s],
                    verts_rings[r + 1][s],
                    verts_rings[r + 1][s1],
                    verts_rings[r][s1],
                )
            )
            f[kind_layer] = acc_kind
    for s in range(segs):
        s1 = (s + 1) % segs
        f = bm.faces.new((verts_rings[-1][s], bot, verts_rings[-1][s1]))
        f[kind_layer] = acc_kind


def _add_swept_tube(
    bm, spine_pts, radii, bone_id, bone_layer, acc_kind, kind_layer, segs=8
):
    """Build closed two-manifold swept tube (curved claw / peg tooth / tongue) along spline."""
    rings = []
    n = len(spine_pts)
    for i, (pt, (rx, ry)) in enumerate(zip(spine_pts, radii)):
        if i == 0:
            tangent = (spine_pts[1] - spine_pts[0]).normalized()
        elif i == n - 1:
            tangent = (spine_pts[-1] - spine_pts[-2]).normalized()
        else:
            tangent = (spine_pts[i + 1] - spine_pts[i - 1]).normalized()
        up = (
            Vector((0.0, 0.0, 1.0)) if abs(tangent.z) < 0.9 else Vector((1.0, 0.0, 0.0))
        )
        side_a = tangent.cross(up).normalized()
        side_b = tangent.cross(side_a).normalized()
        ring = []
        for s in range(segs):
            ang = 2.0 * pi * s / segs
            v = bm.verts.new(pt + side_a * (cos(ang) * rx) + side_b * (sin(ang) * ry))
            v[bone_layer] = bone_id
            ring.append(v)
        rings.append(ring)

    # Cap base cleanly
    base_center = bm.verts.new(
        spine_pts[0] - (spine_pts[1] - spine_pts[0]).normalized() * (0.15 * radii[0][0])
    )
    base_center[bone_layer] = bone_id
    for s in range(segs):
        s1 = (s + 1) % segs
        f = bm.faces.new((base_center, rings[0][s1], rings[0][s]))
        f[kind_layer] = acc_kind

    for i in range(n - 1):
        for s in range(segs):
            s1 = (s + 1) % segs
            f = bm.faces.new(
                (rings[i][s], rings[i][s1], rings[i + 1][s1], rings[i + 1][s])
            )
            f[kind_layer] = acc_kind

    tip_center = bm.verts.new(
        spine_pts[-1]
        + (spine_pts[-1] - spine_pts[-2]).normalized() * (0.35 * radii[-1][0])
    )
    tip_center[bone_layer] = bone_id
    for s in range(segs):
        s1 = (s + 1) % segs
        f = bm.faces.new((rings[-1][s], rings[-1][s1], tip_center))
        f[kind_layer] = acc_kind


def build_keratin_and_tongue(landmarks, lod=0, name="Brontosaurus_Acc"):
    """Build teeth (LOD0-1), tongue (LOD0-1), and curved fore/hind keratin claws (LOD0-2)."""
    p = landmarks["params"]
    L, W, H = p["L"], p["W"], p["H"]
    bone_names = ["head", "jaw", "finger_l", "finger_r", "toe_l", "toe_r", "lids"]
    b_idx = {k: i for i, k in enumerate(bone_names)}

    bm = bmesh.new()
    b_layer = bm.verts.layers.int.new("cr_bone_id")
    k_layer = bm.faces.layers.int.new("cr_acc_kind")  # 0=tooth, 1=tongue, 2=claw

    if lod < 2:
        for side, sign in (("l", 1), ("r", -1)):
            eye = landmarks[f"eye_{side}"]
            head = b_idx["head"]
            # Cheek tissue encloses the back of the gape. The orbital folds sit over
            # the cornea with just a small, laterally facing iris visible at rest.
            cap = eye + Vector((sign * 0.019, 0, 0.043)) * L
            _add_uv_sphere(
                bm,
                cap,
                (0.028 * L, 0.048 * L, 0.029 * L),
                b_idx["lids"],
                b_layer,
                3,
                k_layer,
                segs=8,
                rings=4,
            )
            for top in (True, False):
                points = []
                radii = []
                for i in range(5):
                    u = i / 4
                    arc = sin(pi * u)
                    points.append(
                        eye
                        + Vector(
                            (
                                sign * (0.012 + 0.020 * arc),
                                -0.053 + 0.106 * u,
                                (0.037 if top else -0.032) * arc - 0.003,
                            )
                        )
                        * L
                    )
                    radii.append(((0.009 + 0.009 * arc) * L, (0.009 + 0.011 * arc) * L))
                _add_swept_tube(
                    bm,
                    points,
                    radii,
                    b_idx["lids"] if top else head,
                    b_layer,
                    3,
                    k_layer,
                    segs=5,
                )

    # 1. Forelimb medial thumb claw (`Digit I`) + subtle keratinous hoof-caps
    if lod <= 2:
        segs_c = {0: 8, 1: 6, 2: 5}[lod]
        for sgn, bname in ((1.0, "finger_l"), (-1.0, "finger_r")):
            fx = landmarks["fore_x"] * sgn
            fy = landmarks["fore_foot_y"]
            # Large apatosaurine medial thumb claw curving inward-forward
            root_p = Vector((fx - sgn * 0.25 * L * W, fy - 0.20 * L, 0.19 * L))
            mid_p = Vector((fx - sgn * 0.34 * L * W, fy - 0.38 * L, 0.11 * L))
            tip_p = Vector((fx - sgn * 0.38 * L * W, fy - 0.56 * L, 0.035 * L))
            _add_swept_tube(
                bm,
                [root_p, mid_p, tip_p],
                [
                    (0.095 * L, 0.115 * L),
                    (0.068 * L, 0.085 * L),
                    (0.022 * L, 0.028 * L),
                ],
                b_idx[bname],
                b_layer,
                2,
                k_layer,
                segs=segs_c,
            )

            # 3 curved outward-splaying hindlimb weight-bearing claws (`Digits I-III`) + 2 blunt hooves
            hx = landmarks["hind_x"] * sgn
            hy = landmarks["hind_foot_y"]
            hb = b_idx[f"toe_{'l' if sgn > 0 else 'r'}"]
            for ci, (lat_off, fw_off, splay_x, size_sc) in enumerate(
                (
                    (-0.22, -0.36, -0.24, 1.05),
                    (-0.04, -0.44, -0.08, 1.00),
                    (0.16, -0.40, 0.12, 0.88),
                )
            ):
                r0 = Vector((hx + sgn * lat_off * L * W, hy + fw_off * L, 0.17 * L))
                r1 = Vector(
                    (
                        hx + sgn * (lat_off + splay_x * 0.45) * L * W,
                        hy + (fw_off - 0.18) * L,
                        0.10 * L,
                    )
                )
                r2 = Vector(
                    (
                        hx + sgn * (lat_off + splay_x) * L * W,
                        hy + (fw_off - 0.36) * L,
                        0.03 * L,
                    )
                )
                _add_swept_tube(
                    bm,
                    [r0, r1, r2],
                    [
                        (0.09 * size_sc * L, 0.11 * size_sc * L),
                        (0.06 * size_sc * L, 0.075 * size_sc * L),
                        (0.018 * L, 0.022 * L),
                    ],
                    hb,
                    b_layer,
                    2,
                    k_layer,
                    segs=segs_c,
                )

    # 2. Anterior Diplodocid Peg Teeth + Tongue (LOD0 & LOD1 only)
    if lod <= 1:
        head_tip = landmarks["head_tip"]
        jaw_tip = landmarks["jaw_tip"]
        segs_t = 6 if lod == 0 else 4
        n_arc = 9 if lod == 0 else 5
        for side_t in range(n_arc):
            u = (side_t / max(1, n_arc - 1)) - 0.5  # [-0.5, +0.5]
            ang = u * 1.9
            ux = sin(ang) * 0.115 * L * H
            uy = -0.055 * cos(ang) * L * H
            # Upper pencil-like peg teeth
            up0 = head_tip + Vector((ux, uy + 0.13 * L * H, -0.001 * L * H))
            up1 = up0 + Vector((0.0, -0.015 * L * H, -0.036 * L * H))
            _add_swept_tube(
                bm,
                [up0, up1],
                [(0.013 * L * H, 0.011 * L * H), (0.005 * L * H, 0.005 * L * H)],
                b_idx["head"],
                b_layer,
                0,
                k_layer,
                segs=segs_t,
            )
            # Lower opposing peg teeth
            lp0 = jaw_tip + Vector((ux * 0.88, uy + 0.08 * L * H, 0.01 * L * H))
            lp1 = lp0 + Vector((0.0, -0.015 * L * H, 0.040 * L * H))
            _add_swept_tube(
                bm,
                [lp0, lp1],
                [(0.012 * L * H, 0.010 * L * H), (0.004 * L * H, 0.004 * L * H)],
                b_idx["jaw"],
                b_layer,
                0,
                k_layer,
                segs=segs_t,
            )

        # Tongue mass resting inside lower jaw arcade
        j_piv = landmarks["jaw_pivot"]
        t0 = j_piv.lerp(jaw_tip, 0.25) + Vector((0.0, 0.0, 0.03 * L * H))
        t1 = j_piv.lerp(jaw_tip, 0.62) + Vector((0.0, 0.0, 0.035 * L * H))
        t2 = j_piv.lerp(jaw_tip, 0.85) + Vector((0.0, 0.0, 0.025 * L * H))
        _add_swept_tube(
            bm,
            [t0, t1, t2],
            [
                (0.075 * L * H, 0.035 * L * H),
                (0.062 * L * H, 0.028 * L * H),
                (0.032 * L * H, 0.016 * L * H),
            ],
            b_idx["jaw"],
            b_layer,
            1,
            k_layer,
            segs=8 if lod == 0 else 6,
        )

    bmesh.ops.recalc_face_normals(bm, faces=list(bm.faces))
    mesh = bpy.data.meshes.new(name)
    bm.to_mesh(mesh)
    bm.free()
    obj = bpy.data.objects.new(name, mesh)
    bpy.context.collection.objects.link(obj)
    for poly in obj.data.polygons:
        poly.use_smooth = True
    return obj, bone_names


def build_eyeballs(landmarks, lod=0, name="Brontosaurus_Eyes"):
    """Build wet 3D closed-manifold eyeballs weighted cleanly to `eye_l` and `eye_r` at every LOD."""
    r = landmarks["eye_radius"]
    segs, rings = {0: (14, 9), 1: (10, 6), 2: (8, 5), 3: (4, 2)}[lod]

    bm = bmesh.new()
    b_layer = bm.verts.layers.int.new("cr_bone_id")  # 0=eye_l, 1=eye_r
    k_layer = bm.faces.layers.int.new("cr_eye_side")
    uv_layer = bm.loops.layers.uv.new("UVMap")

    for bid, key in ((0, "eye_l"), (1, "eye_r")):
        center = landmarks[key]
        _add_uv_sphere(
            bm,
            center,
            (r * 0.92, r, r),
            bid,
            b_layer,
            bid,
            k_layer,
            segs=segs,
            rings=rings,
        )

    bmesh.ops.recalc_face_normals(bm, faces=list(bm.faces))
    # Map forward -Y hemisphere cleanly onto centered 512px iris UVs
    for f in bm.faces:
        side_id = f[k_layer]
        c = landmarks["eye_l"] if side_id == 0 else landmarks["eye_r"]
        for loop in f.loops:
            rel = (loop.vert.co - c) / max(r, 1e-6)
            gaze = rel.y * 0.96 + abs(rel.x) * 0.13
            u = max(0.015, min(0.985, 0.5 + 0.46 * gaze))
            v = max(0.015, min(0.985, 0.5 + 0.48 * rel.z))
            loop[uv_layer].uv = (u, v)

    mesh = bpy.data.meshes.new(name)
    bm.to_mesh(mesh)
    bm.free()
    obj = bpy.data.objects.new(name, mesh)
    bpy.context.collection.objects.link(obj)
    for poly in obj.data.polygons:
        poly.use_smooth = True
    return obj
