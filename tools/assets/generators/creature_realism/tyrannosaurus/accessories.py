"""Closed-manifold anatomical sub-shells for Creature Realism Tyrannosaurus rex.

Produces 100% outward-wound manifold sub-shells with exact bone ownership:
  1. Multi-layer 3D binocular predator eyeballs (`Material #2`, weighted to `eye_l`/`eye_r`)
  2. Thick banana-shaped bone-crushing Tyrannosaurus teeth (`11` upper + `9` lower per side)
  3. Massive curved grooved keratin toe talons (`digits II, III, IV + hallux`) & 2 forelimb claws
  4. Sculpted muscular predator tongue (`jaw`-weighted) nestled inside the lower oral cavity
"""

from math import cos, pi, sin, tau

import bmesh
import bpy
from mathutils import Vector

from generators.creature_realism.herbivores import eyes_and_keratin as ek
from generators.creature_realism.raptor.accessories import (
    _add_swept_tube,
    _curved_tooth_rings,
    _grooved_claw_rings,
)


def build_eyeballs(lm, name="Tyrannosaurus_Eyes", segs=16, rings=10):
    """Build closed 3D binocular predator eyeballs nested beneath the lacrimal brow bosses."""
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
    """Build closed manifold teeth (`1`), grooved talons & hand claws (`2`), and tongue (`3`)."""
    bm = bmesh.new()
    kind_layer = bm.faces.layers.int.new("cr_acc_kind")
    bone_names = ["head", "jaw", "toe_l", "toe_r", "finger_l", "finger_r"]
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

    # 1. THICK BANANA-SHAPED BONE-CRUSHING TYRANNOSAURUS TEETH (11 upper + 9 lower per side)
    # Seated strictly inside the open jaw cleft so NO tooth tip clips through the lower lip skin!
    t_sides = 8 if high_poly else 6
    for side in (1.0, -1.0):
        # Upper maxillary/premaxillary arcade (iconic giant mid-maxillary bone-crushers!)
        for i in range(11):
            t = i / 10.0
            al = 0.36 + 0.60 * t
            rx_arc = hw * (0.31 * (1.0 - t) + 0.145 * t) - 0.026 * sc
            uf = -0.175 - 0.012 * t
            base = hpt(al, uf + 0.026, side * rx_arc)
            size = (0.68 + 0.38 * sin(pi * (0.14 + 0.80 * t))) * (1.0 + 0.08 * sin(i * 2.4 + side))
            length = 0.118 * sc * size
            rings, tip = _curved_tooth_rings(
                base,
                Vector((0.0, 0.05, -1.0)),
                side,
                length,
                r_ap=0.030 * sc * size,
                r_lat=0.024 * sc * size,
                recurve=0.20,
                tilt_out=-0.04,
                sides=t_sides,
            )
            _tag(_add_swept_tube(bm, rings, tip), 1, "head")

        # Lower dentary arcade (tucked cleanly medial of upper row inside the jaw cleft!)
        for i in range(9):
            t = i / 8.0
            al = 0.40 + 0.52 * t
            rx_arc = hw * (0.24 * (1.0 - t) + 0.115 * t) - 0.028 * sc
            uf = -0.265 - 0.008 * t
            base = hpt(al, uf - 0.020, side * rx_arc)
            size = (0.65 + 0.34 * sin(pi * (0.15 + 0.80 * t))) * (1.0 + 0.08 * cos(i * 2.1 - side))
            length = 0.088 * sc * size
            rings, tip = _curved_tooth_rings(
                base,
                Vector((0.0, 0.04, 1.0)),
                side,
                length,
                r_ap=0.024 * sc * size,
                r_lat=0.019 * sc * size,
                recurve=0.18,
                tilt_out=-0.03,
                sides=t_sides,
            )
            _tag(_add_swept_tube(bm, rings, tip), 1, "jaw")

    # 2. MASSIVE GROOVED KERATIN TOE TALONS (3 forward weight-bearing toes + rear hallux)
    c_segs = 8 if high_poly else 5
    c_sides = 10 if high_poly else 7
    claw_cfg = (
        (0.25 * sc, 54.0, 0.96, "toe"),   # Digit III (central giant talon!)
        (0.20 * sc, 52.0, 0.94, "toe"),   # Digit II (medial)
        (0.19 * sc, 52.0, 0.94, "toe"),   # Digit IV (lateral)
        (0.11 * sc, 58.0, 0.92, "toe"),   # Hallux dewclaw
    )
    claw_anchors = lm.get("claw_anchors", {})
    for side, suf in ((1.0, "l"), (-1.0, "r")):
        anchors = claw_anchors.get(suf, [])
        for anchor, (clen, curl, r_mul, bpref) in zip(anchors, claw_cfg):
            tip_c, tip_dir, rx, rz_top, _ = anchor
            u = tip_dir.normalized()
            side_ax = u.cross(Vector((0.0, 0.0, 1.0)))
            if side_ax.length < 1e-4:
                side_ax = Vector((1.0, 0.0, 0.0))
            side_ax.normalize()
            if side_ax.cross(u).z > 0.0:
                side_ax = -side_ax
            base_pt = tip_c - u * (clen * 0.22)
            base_r = max(rx, rz_top) * r_mul
            rings, tip = _grooved_claw_rings(base_pt, u, side_ax, clen, curl, base_r, segs=c_segs, sides=c_sides)
            _tag(_add_swept_tube(bm, rings, tip), 2, f"{bpref}_{suf}")

        # 2b. Iconic twin hooked forelimb claws on the tiny 2-fingered Tyrannosaurus hands!
        hand_base = lm["bones"][f"hand_{suf}"][1]
        finger_tip = lm["bones"][f"finger_{suf}"][1]
        f_dir = (finger_tip - hand_base).normalized()
        for d_idx, lat_off in enumerate((-0.032 * sc, 0.032 * sc)):
            c_base = hand_base + Vector((side * lat_off, 0.0, -0.01 * sc))
            u = (f_dir + Vector((side * (0.14 if d_idx else -0.08), -0.25, -0.35))).normalized()
            side_ax = u.cross(Vector((0.0, 0.0, 1.0)))
            if side_ax.length < 1e-4:
                side_ax = Vector((1.0, 0.0, 0.0))
            side_ax.normalize()
            if side_ax.cross(u).z > 0.0:
                side_ax = -side_ax
            rings, tip = _grooved_claw_rings(c_base, u, side_ax, 0.125 * sc, 64.0, 0.024 * sc, segs=c_segs, sides=c_sides)
            _tag(_add_swept_tube(bm, rings, tip), 2, f"finger_{suf}")

    # 3. SCULPTED FLESHY PREDATOR TONGUE NESTLED IN LOWER ORAL FLOOR
    tg_sides = 10 if high_poly else 8
    tg_specs = (
        (0.24, -0.275, 0.140 * hw, 0.046 * hd),
        (0.42, -0.268, 0.132 * hw, 0.042 * hd),
        (0.60, -0.262, 0.110 * hw, 0.034 * hd),
        (0.76, -0.258, 0.075 * hw, 0.024 * hd),
        (0.86, -0.256, 0.038 * hw, 0.014 * hd),
    )
    tg_rings = []
    for al, uf, rx, rz in tg_specs:
        c = hpt(al, uf, 0.0)
        ring = []
        for k in range(tg_sides):
            ang = tau * k / tg_sides
            ring.append(c + Vector((rx * sin(ang), 0.0, rz * cos(ang))))
        tg_rings.append(ring)
    tg_tip = hpt(0.91, -0.256, 0.0)
    _tag(_add_swept_tube(bm, tg_rings, tg_tip), 3, "jaw")

    bmesh.ops.recalc_face_normals(bm, faces=list(bm.faces))
    name = "Tyrannosaurus_Acc_HP" if high_poly else "Tyrannosaurus_Acc_GR"
    mesh = bpy.data.meshes.new(name)
    bm.to_mesh(mesh)
    bm.free()
    for p in mesh.polygons:
        p.use_smooth = True
    obj = bpy.data.objects.new(name, mesh)
    bpy.context.collection.objects.link(obj)
    return obj, bone_names
