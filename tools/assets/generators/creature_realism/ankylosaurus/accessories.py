"""Closed-manifold anatomical sub-shells for Creature Realism Ankylosaurus (CR05).

Produces 100% outward-wound manifold sub-shells with exact bone ownership:
  1. Multi-layer 3D horizontal-oval herbivore eyeballs (Material #2 `Ankylosaurus_Eye`)
  2. Organically curved, fluted, thick-rooted lateral flank & tail osteoderm defensive spines
     seated deeply into raised dermal collars sculpted on the carapace (ZERO glued triangles,
     and 100% clear of the rider's stirrup channel!)
  3. 12 broad blunt elephantine keratin hoof-claws across all 4 tank feet
  4. Sculpted fleshy herbivore tongue (`jaw`-weighted) inside lower oral cavity
"""

from math import cos, pi, sin, tau

import bmesh
import bpy
from mathutils import Vector

from generators.creature_realism.herbivores import eyes_and_keratin as ek
from generators.creature_realism.raptor.accessories import _add_swept_tube

# Lateral defensive spine specs in authoring coordinates:
# (base_xyz, mid_xyz, tip_xyz, r_base, flatten, bone_name)
# Seated deeply into raised dermal collars on shoulder shield, pelvic shield & tail shaft
# while leaving the `spine_01` saddle stirrup channel (`y in [-0.15..+0.12]`) 100% clear!
LATERAL_SPINES = (
    # Cervical half-ring flank hornlets
    ((0.116, -0.405, 0.488), (0.165, -0.395, 0.506), (0.200, -0.372, 0.518), 0.027, 0.62, "neck"),
    # Forward armored shoulder ram-blade (ahead of rider knees!)
    ((0.168, -0.312, 0.478), (0.246, -0.320, 0.496), (0.308, -0.292, 0.508), 0.050, 0.56, "spine_02"),
    # Rear shoulder shield defensive osteoderm blade
    ((0.172, -0.205, 0.486), (0.242, -0.194, 0.504), (0.288, -0.166, 0.514), 0.044, 0.56, "spine_02"),
    # Forward pelvic shield defensive blade (behind rider legs!)
    ((0.180,  0.168, 0.488), (0.256,  0.188, 0.508), (0.312,  0.220, 0.518), 0.050, 0.56, "pelvis"),
    # Broad swept rear pelvic osteoderm blade
    ((0.182,  0.296, 0.474), (0.254,  0.335, 0.488), (0.302,  0.376, 0.494), 0.046, 0.56, "pelvis"),
    # Armored lateral tail keels leading into the massive bony tail club!
    ((0.104,  0.485, 0.414), (0.162,  0.530, 0.418), (0.200,  0.576, 0.420), 0.036, 0.52, "tail_01"),
    ((0.068,  0.705, 0.362), (0.118,  0.748, 0.364), (0.150,  0.788, 0.366), 0.028, 0.52, "tail_02"),
)


def build_eyeballs(lm, name="Ankylosaurus_Eyes", segs=14, rings=8):
    """Build closed 3D herbivore eyeballs tucked safely beneath the armored brow hoods."""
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


def _osteoderm_blade_rings(p0, p1, p2, r_base, flatten, segs=6, sides=10):
    """Build an organically flared, grooved, teardrop-sectioned biological osteoderm spine."""
    rings = []
    for s in range(segs):
        t = s / float(segs)
        u = 1.0 - t
        c = (u * u) * p0 + (2.0 * u * t) * p1 + (t * t) * p2
        tang = (2.0 * u * (p1 - p0) + 2.0 * t * (p2 - p1)).normalized()
        up_h = Vector((0.0, 0.0, 1.0)) if abs(tang.z) < 0.85 else Vector((0.0, -1.0, 0.0))
        side_v = tang.cross(up_h).normalized()
        up_v = side_v.cross(tang).normalized()
        # Flared biological root collar (`t=0`) tapering naturally to an organic blunt-keeled apex!
        flare = 1.18 if s == 0 else (1.0 + 0.10 * max(0.0, 0.35 - t))
        r = max(0.004, r_base * flare * ((1.0 - t) ** 0.78))
        ring = []
        for k in range(sides):
            a = tau * k / sides
            ca, sa = cos(a), sin(a)
            # Subtle osteoderm longitudinal keel flute along anterior/posterior edges + organic ridges
            keel = 1.0 + 0.16 * (abs(ca) ** 3) + 0.05 * sin(a * 3.0) * (1.0 - 0.5 * t)
            pt = c + side_v * (ca * r * keel) + up_v * (sa * r * flatten * (1.0 + 0.12 * max(0.0, sa)))
            ring.append(pt)
        rings.append(ring)
    return rings, p2


def build_armor_claws_and_tongue(lm, high_poly=False):
    """Build closed manifold lateral osteoderm blades (`1`), hoof claws (`2`), and tongue (`3`)."""
    bm = bmesh.new()
    kind_layer = bm.faces.layers.int.new("cr_acc_kind")
    bone_names = ["neck", "spine_02", "pelvis", "tail_01", "tail_02", "jaw",
                  "toe_l", "toe_r", "finger_l", "finger_r"]
    bone_layer = bm.verts.layers.int.new("cr_bone_id")

    def _tag(faces, kind_id, bname):
        bid = bone_names.index(bname)
        for f in faces:
            f[kind_layer] = kind_id
            for v in f.verts:
                v[bone_layer] = bid

    sc = lm["scale"]
    xf = lm["xf"]

    # 1. ORGANICALLY ROOTED CURVED LATERAL OSTEODERM BLADES (`kind = 1` = biological bone-keratin!)
    sp_segs = 7 if high_poly else 4
    sp_sides = 12 if high_poly else 8
    spine_roots = []
    for side in (1.0, -1.0):
        for b_raw, m_raw, t_raw, r_raw, flat, bname in LATERAL_SPINES:
            p0 = xf((side * b_raw[0], b_raw[1], b_raw[2]))
            p1 = xf((side * m_raw[0], m_raw[1], m_raw[2]))
            p2 = xf((side * t_raw[0], t_raw[1], t_raw[2]))
            # Pull root slightly inward into body cage so dermal collar wraps 100% seamlessly!
            root_in = p0 - (p1 - p0).normalized() * (0.018 * sc)
            rings, tip = _osteoderm_blade_rings(root_in, p1, p2, r_raw * sc, flat, segs=sp_segs, sides=sp_sides)
            _tag(_add_swept_tube(bm, rings, tip), 1, bname)
            spine_roots.append((p0, (p1 - p0).normalized(), r_raw * sc))
    if not high_poly:
        lm["spine_roots"] = spine_roots

    # 2. HEAVY BROAD BLUNT KERATIN HOOF-CLAWS ON ALL 4 ELEPHANTINE FEET (`kind = 2`)
    c_segs = 6 if high_poly else 3
    c_sides = 10 if high_poly else 7
    for limb, pref in (("hind", "toe"), ("fore", "finger")):
        for suf in ("l", "r"):
            anchors = lm.get("hoof_anchors", {}).get(f"{limb}_{suf}", [])
            for tip_c, tip_dir, rx, rz_top, rz_bot in anchors:
                u = tip_dir.normalized()
                lat = u.cross(Vector((0.0, 0.0, 1.0)))
                if lat.length < 1e-4:
                    lat = Vector((1.0, 0.0, 0.0))
                lat.normalize()
                up_v = Vector((0.0, 0.0, 1.0))
                clen = max(rx, rz_top) * 1.48
                rings = []
                for s in range(c_segs):
                    t = s / float(c_segs)
                    c_pt = tip_c + u * (clen * (t - 0.25)) + Vector((0.0, 0.0, -clen * 0.24 * (t * t)))
                    w_r = rx * (1.05 - 0.50 * t)
                    h_t = rz_top * (1.02 - 0.56 * t)
                    h_b = rz_bot * (0.95 - 0.65 * t)
                    ring = []
                    for k in range(c_sides):
                        a = tau * k / c_sides
                        sx, cz = sin(a), cos(a)
                        pz = h_t * cz if cz >= 0.0 else h_b * cz
                        ring.append(c_pt + lat * (sx * w_r) + up_v * pz)
                    rings.append(ring)
                tip = tip_c + u * (clen * 0.85) + Vector((0.0, 0.0, -clen * 0.30))
                _tag(_add_swept_tube(bm, rings, tip), 2, f"{pref}_{suf}")

    # 3. SCULPTED FLESHY HERBIVORE TONGUE (`kind = 3`, `jaw`-weighted)
    sb = lm["skull_base"]
    fwd = lm["head_fwd"]
    up = lm["head_up"]
    hl, hd = lm["head_len"], lm["head_depth"]

    def hpt(al, uf):
        return sb + fwd * (al * hl) + up * (uf * hd)

    tg_sides = 10 if high_poly else 7
    tg_rings = []
    for al, uf, hw_t, tu, td in (
        (0.24, -0.34, 0.044 * sc, 0.013 * sc, 0.010 * sc),
        (0.46, -0.33, 0.038 * sc, 0.012 * sc, 0.009 * sc),
        (0.68, -0.32, 0.028 * sc, 0.010 * sc, 0.008 * sc),
        (0.86, -0.31, 0.016 * sc, 0.007 * sc, 0.005 * sc),
    ):
        c_pt = hpt(al, uf)
        ring = []
        for k in range(tg_sides):
            a = tau * k / tg_sides
            sx, cz = sin(a), cos(a)
            pz = tu * cz if cz >= 0.0 else td * cz
            ring.append(c_pt + Vector((sx * hw_t, 0.0, 0.0)) + up * pz)
        tg_rings.append(ring)
    _tag(_add_swept_tube(bm, tg_rings, hpt(0.94, -0.30)), 3, "jaw")

    bmesh.ops.recalc_face_normals(bm, faces=list(bm.faces))
    bad = [e for e in bm.edges if not e.is_manifold]
    if bad:
        raise RuntimeError(f"Ankylosaurus accessories have {len(bad)} non-manifold edge(s)!")

    mesh = bpy.data.meshes.new(f"Ankylosaurus_Acc_{'HP' if high_poly else 'GR'}")
    bm.to_mesh(mesh)
    bm.free()
    for p in mesh.polygons:
        p.use_smooth = True
    obj = bpy.data.objects.new(mesh.name, mesh)
    bpy.context.collection.objects.link(obj)
    return obj, bone_names
