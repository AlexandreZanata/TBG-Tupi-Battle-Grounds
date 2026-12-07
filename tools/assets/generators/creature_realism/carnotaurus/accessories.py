"""Closed-manifold anatomical sub-shells for Creature Realism Carnotaurus (CR04).

Produces 100% outward-wound manifold sub-shells with exact bone ownership:
  1. Multi-layer 3D predator eyeballs (Material #2 `Carnotaurus_Eye` with corneal dome)
  2. 36 stout recurved abelisaurid teeth (`10` upper + `8` lower per side) seated inside gums
  3. Heavy grounded grooved keratin toe talons (`digits II, III, IV + rear hallux`)
  4. Sculpted fleshy predator tongue (`jaw`-weighted) nestled inside the lower oral floor
"""

from math import cos, pi, radians, sin, tau

import bmesh
import bpy
from mathutils import Quaternion, Vector

from generators.creature_realism.herbivores import eyes_and_keratin as ek
from generators.creature_realism.raptor.accessories import _add_swept_tube, _curved_tooth_rings, _grooved_claw_rings


def build_eyeballs(lm, name="Carnotaurus_Eyes", segs=16, rings=10):
    """Build closed 3D predator eyeballs nested deep beneath the supraorbital horn brows."""
    return ek.build_herbivore_eyeballs(
        lm["eye_center_l"],
        lm["eye_center_r"],
        lm["gaze_l"],
        lm["gaze_r"],
        lm["eye_radius"],
        head_up=lm["head_up"],
        name=name,
        segs=segs,
        rings=rings,
    )


def build_keratin_and_tongue(lm, high_poly=False):
    """Build closed manifold teeth (`1`), grooved toe claws (`2`), and fleshy tongue (`3`)."""
    bm = bmesh.new()
    kind_layer = bm.faces.layers.int.new("cr_acc_kind")
    bone_names = ["head", "jaw", "toe_l", "toe_r", "foot_l", "foot_r"]
    bone_layer = bm.verts.layers.int.new("cr_bone_id")

    def _tag(faces, kind_id, bname):
        bid = bone_names.index(bname)
        for f in faces:
            f[kind_layer] = kind_id
            for v in f.verts:
                v[bone_layer] = bid

    sc = lm["scale"]
    sb = lm["skull_base"]
    fwd = lm["head_fwd"]
    up = lm["head_up"]
    hl = lm["head_len"]
    hw = lm["head_width"]
    hd = lm["head_depth"]

    def hpt(al, uf, sx=0.0):
        return sb + fwd * (al * hl) + up * (uf * hd) + Vector((sx, 0.0, 0.0))

    # 1. STOUT RECURVED ABELISAURID TEETH (10 upper + 8 lower per side, interlocking cleanly!)
    t_sides = 8 if high_poly else 6
    for side in (1.0, -1.0):
        # Upper maxillary/premaxillary arcade (10 teeth per side)
        for i in range(10):
            t = i / 9.0
            al = 0.42 + 0.56 * t
            # Follow upper maxillary width smoothly inset 9 mm inside outer lip
            rx_arc = hw * (0.43 * (1.0 - t) + 0.17 * t) - 0.011 * sc
            uf = -0.175 - 0.020 * t
            base = hpt(al, uf + 0.025, side * rx_arc)
            # Dominant mid-maxillary fangs tapering cleanly front & back + subtle organic variation
            size = (0.72 + 0.36 * sin(pi * (0.15 + 0.80 * t))) * (1.0 + 0.08 * sin(i * 2.3 + side))
            length = 0.036 * sc * size
            rings, tip = _curved_tooth_rings(
                base,
                Vector((0.0, 0.06, -1.0)),
                side,
                length,
                r_ap=0.0085 * sc * size,
                r_lat=0.0068 * sc * size,
                recurve=0.20,
                tilt_out=-0.03,
                sides=t_sides,
            )
            _tag(_add_swept_tube(bm, rings, tip), 1, "head")

        # Lower dentary arcade (8 teeth per side, tucked cleanly medial of upper row!)
        for i in range(8):
            t = i / 7.0
            al = 0.45 + 0.50 * t
            rx_arc = hw * (0.37 * (1.0 - t) + 0.14 * t) - 0.018 * sc
            uf = -0.235 - 0.015 * t
            base = hpt(al, uf - 0.022, side * rx_arc)
            size = (0.68 + 0.32 * sin(pi * (0.15 + 0.80 * t))) * (1.0 + 0.08 * cos(i * 2.1 - side))
            length = 0.028 * sc * size
            rings, tip = _curved_tooth_rings(
                base,
                Vector((0.0, 0.04, 1.0)),
                side,
                length,
                r_ap=0.0072 * sc * size,
                r_lat=0.0058 * sc * size,
                recurve=0.16,
                tilt_out=-0.05,
                sides=t_sides,
            )
            _tag(_add_swept_tube(bm, rings, tip), 1, "jaw")

    # 2. HEAVY GROOVED ABELISAURID TOE TALONS (Digits III, II, IV + hallux per foot!)
    c_segs = 8 if high_poly else 5
    c_sides = 10 if high_poly else 7
    claw_cfg = (
        # (length_m, curl_deg, radius_scale, bone_prefix)
        (0.095 * sc, 54.0, 0.96, "toe"),   # Digit III central talon
        (0.078 * sc, 52.0, 0.94, "toe"),   # Digit II inner talon
        (0.076 * sc, 52.0, 0.94, "toe"),   # Digit IV outer talon
        (0.036 * sc, 58.0, 0.92, "foot"),  # Rear medial hallux dewclaw
    )
    for suf, side in (("l", 1.0), ("r", -1.0)):
        anchors = lm.get("claw_anchors", {}).get(suf, [])
        for idx, (anchor, (clen, curl, r_mul, bpref)) in enumerate(zip(anchors, claw_cfg)):
            tip_c, tip_dir, rx, rz_top, _ = anchor
            u = tip_dir.normalized()
            side_ax = u.cross(Vector((0.0, 0.0, 1.0)))
            if side_ax.length < 1e-4:
                side_ax = Vector((1.0, 0.0, 0.0))
            side_ax.normalize()
            # Ensure +curl_deg curls DOWNWARD toward -Z (side_ax × u must point toward -Z!)
            if side_ax.cross(u).z > 0.0:
                side_ax = -side_ax
            base_pt = tip_c - u * (clen * 0.22)
            base_r = max(rx, rz_top) * r_mul
            rings, tip = _grooved_claw_rings(base_pt, u, side_ax, clen, curl, base_r, segs=c_segs, sides=c_sides)
            _tag(_add_swept_tube(bm, rings, tip), 2, f"{bpref}_{suf}")

    # 3. SCULPTED FLESHY PREDATOR TONGUE (`jaw`-weighted)
    tg_sides = 12 if high_poly else 8
    tg_specs = (
        (0.24, -0.31, 0.068 * sc, 0.020 * sc, 0.015 * sc),
        (0.42, -0.30, 0.060 * sc, 0.018 * sc, 0.014 * sc),
        (0.60, -0.29, 0.048 * sc, 0.015 * sc, 0.012 * sc),
        (0.76, -0.28, 0.034 * sc, 0.011 * sc, 0.009 * sc),
        (0.88, -0.28, 0.018 * sc, 0.007 * sc, 0.006 * sc),
    )
    tg_rings = []
    for al, uf, hw_t, tu, td in tg_specs:
        c_pt = hpt(al, uf, 0.0)
        lat = Vector((1.0, 0.0, 0.0))
        ring = []
        for k in range(tg_sides):
            a = tau * k / tg_sides
            sx, cz = sin(a), cos(a)
            sulcus = -0.16 * (max(0.0, cz) ** 3) * (1.0 - min(1.0, abs(sx) * 2.4))
            pz = tu * (cz + sulcus) if cz >= 0.0 else td * cz
            ring.append(c_pt + lat * (sx * hw_t) + up * pz)
        tg_rings.append(ring)
    tg_tip = hpt(0.94, -0.28, 0.0)
    _tag(_add_swept_tube(bm, tg_rings, tg_tip), 3, "jaw")

    bmesh.ops.recalc_face_normals(bm, faces=list(bm.faces))
    bad = [e for e in bm.edges if not e.is_manifold]
    if bad:
        raise RuntimeError(f"Carnotaurus accessories have {len(bad)} non-manifold edge(s)!")

    mesh = bpy.data.meshes.new(f"Carnotaurus_Acc_{'HP' if high_poly else 'GR'}")
    bm.to_mesh(mesh)
    bm.free()
    for p in mesh.polygons:
        p.use_smooth = True
    obj = bpy.data.objects.new(mesh.name, mesh)
    bpy.context.collection.objects.link(obj)
    return obj, bone_names
