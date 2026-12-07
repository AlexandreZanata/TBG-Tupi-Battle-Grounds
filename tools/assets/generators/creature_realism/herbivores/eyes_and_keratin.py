"""Wet 3D herbivore eyeballs, procedural iris PBR, sculpted tongue and keratin hoof shells.

Produces 100% closed, outward-wound sub-shells matching the Raptor Creature Realism
standard adapted for prehistoric ornithischians (Parasaurolophus & Triceratops):
  - Multi-layer 3D eyeballs (dedicated Material #2) with physical corneal dome,
    calm intelligent horizontal-oval herbivore pupil, radial fibrous amber/hazel iris,
    rich dark limbal ring, smoky dark sclera, and moist glossy cornea (`roughness ~ 0.082`)
  - Sculpted fleshy herbivore tongue (`jaw`-weighted) nestled inside the oral cavity
  - Sculpted blunt weight-bearing keratin hoof unguals (`toe_l/r`, `finger_l/r`) seated
    cleanly onto the distal toes/mittens so hoof keratin never bleeds into surrounding hide
"""

from math import cos, pi, sin, tau

import bmesh
import bpy
import numpy as np
from mathutils import Vector

from generators.sculpt.bake import Nodes, color as _color, linear as _linear, new_image, pack, runtime_material, store


def _add_swept_tube(bm, rings, tip_pt=None, cap_base=True, cap_tip=True):
    """Add a closed outward-wound swept shell into `bm` from equal-length point rings."""
    n_rings = len(rings)
    sides = len(rings[0])
    v_rings = [[bm.verts.new(p) for p in ring] for ring in rings]
    faces = []

    if cap_base:
        bc = sum((v.co for v in v_rings[0]), Vector()) / sides
        bv = bm.verts.new(bc)
        for k in range(sides):
            kn = (k + 1) % sides
            faces.append(bm.faces.new((bv, v_rings[0][kn], v_rings[0][k])))

    for r in range(n_rings - 1):
        for k in range(sides):
            kn = (k + 1) % sides
            faces.append(bm.faces.new((v_rings[r][k], v_rings[r][kn], v_rings[r + 1][kn], v_rings[r + 1][k])))

    if tip_pt is not None and cap_tip:
        tv = bm.verts.new(tip_pt)
        for k in range(sides):
            kn = (k + 1) % sides
            faces.append(bm.faces.new((v_rings[-1][k], v_rings[-1][kn], tv)))
    elif cap_tip:
        tc = sum((v.co for v in v_rings[-1]), Vector()) / sides
        tv = bm.verts.new(tc)
        for k in range(sides):
            kn = (k + 1) % sides
            faces.append(bm.faces.new((v_rings[-1][k], v_rings[-1][kn], tv)))
    return faces


def build_herbivore_eyeballs(
    eye_center_l,
    eye_center_r,
    gaze_l,
    gaze_r,
    radius,
    head_up=Vector((0.0, 0.0, 1.0)),
    name="Herbivore_Eyes",
    segs=16,
    rings=10,
):
    """Build closed 3D herbivore eyeballs with corneal apex dome and centered iris UVs."""
    bm = bmesh.new()
    uv_layer = bm.loops.layers.uv.new("UVMap")

    for center, gaze_raw in ((eye_center_l, gaze_l), (eye_center_r, gaze_r)):
        gaze = gaze_raw.normalized()
        fwd_h = head_up.cross(gaze).normalized()
        if fwd_h.y > 0.0:
            fwd_h = -fwd_h
        true_up = gaze.cross(fwd_h).normalized()
        if true_up.z < 0.0:
            true_up = -true_up

        front_pole = center + gaze * (radius * 1.075)
        back_pole = center - gaze * radius
        lat_rings = []
        for r in range(1, rings):
            theta = pi * r / rings
            st, ct = sin(theta), cos(theta)
            cornea_lift = 0.075 * (max(0.0, cos(theta * 2.2)) ** 2) if theta < 0.65 else 0.0
            rad_eff = radius * (1.0 + cornea_lift)
            ring_pts = [
                center + gaze * (ct * rad_eff) + (fwd_h * cos(tau * k / segs) + true_up * sin(tau * k / segs)) * (st * radius)
                for k in range(segs)
            ]
            lat_rings.append(ring_pts)

        fp_v = bm.verts.new(front_pole)
        bp_v = bm.verts.new(back_pole)
        v_rings = [[bm.verts.new(p) for p in ring] for ring in lat_rings]

        def _eye_uv(p):
            rel = (p - center).normalized()
            u = 0.5 + 0.48 * rel.dot(fwd_h) * (1.0 if rel.dot(gaze) >= 0.0 else 1.02)
            v = 0.5 + 0.48 * rel.dot(true_up) * (1.0 if rel.dot(gaze) >= 0.0 else 1.02)
            if rel.dot(gaze) < 0.0:
                u = 0.04 if u < 0.5 else 0.96
                v = 0.04 if v < 0.5 else 0.96
            return (max(0.01, min(0.99, u)), max(0.01, min(0.99, v)))

        def _face(verts):
            f = bm.faces.new(verts)
            for lp in f.loops:
                lp[uv_layer].uv = _eye_uv(lp.vert.co)

        for k in range(segs):
            kn = (k + 1) % segs
            _face((fp_v, v_rings[0][k], v_rings[0][kn]))
        for r in range(len(v_rings) - 1):
            for k in range(segs):
                kn = (k + 1) % segs
                _face((v_rings[r][k], v_rings[r + 1][k], v_rings[r + 1][kn], v_rings[r][kn]))
        for k in range(segs):
            kn = (k + 1) % segs
            _face((v_rings[-1][k], bp_v, v_rings[-1][kn]))

    bmesh.ops.recalc_face_normals(bm, faces=list(bm.faces))
    mesh = bpy.data.meshes.new(name)
    bm.to_mesh(mesh)
    bm.free()
    for p in mesh.polygons:
        p.use_smooth = True
    obj = bpy.data.objects.new(name, mesh)
    bpy.context.collection.objects.link(obj)
    return obj


def build_herbivore_eye_material(
    appearance,
    name="Herbivore_Eye",
    size=512,
    pupil_rx=0.145,
    pupil_ry=0.095,
    iris_r=0.335,
    warm_tint=(1.05, 0.90, 0.72),
):
    """Synthesize a crisp wet multi-layer herbivore Eye PBR texture set (`color`, `normal`, `orm`).

    Herbivore pupil is a calm, natural rounded horizontal-oval (slightly wider than tall)
    surrounded by a rich radial fibrous amber/hazel/bronze iris, dark limbal ring, and
    weathered dark sclera beneath a glossy moist cornea (`roughness = 0.082`).
    """
    yy, xx = np.mgrid[0:size, 0:size].astype(np.float64)
    u = (xx + 0.5) / size - 0.5
    v = (yy + 0.5) / size - 0.5
    r = np.hypot(u, v)
    ang = np.arctan2(v, u)

    # Rich multi-frequency radial iris stroma fibers + delicate crypt mottling
    fibers = (
        0.46 * np.sin(ang * 36.0 + 1.6 * np.sin(r * 38.0))
        + 0.32 * np.sin(ang * 73.0 - 2.0 * np.cos(r * 62.0) + 1.1)
        + 0.22 * np.cos(ang * 137.0 + r * 84.0)
    )
    fibers = 0.5 + 0.5 * np.clip(fibers, -1.0, 1.0)
    flecks = 0.5 + 0.5 * np.sin(ang * 21.0 + np.sin(r * 52.0) * 2.8) * np.cos(r * 74.0 + ang * 6.0)

    # Softly rounded horizontal-oval herbivore pupil (superellipse p=2.3)
    p_dist = np.power(np.abs(u / pupil_rx) ** 2.3 + np.abs(v / pupil_ry) ** 2.3, 1.0 / 2.3)
    pupil_edge = np.clip((1.0 - p_dist) / 0.065, 0.0, 1.0)

    limbal = np.clip((r - (iris_r - 0.065)) / 0.060, 0.0, 1.0)
    sclera = np.clip((r - iris_r) / 0.032, 0.0, 1.0)
    collarette = np.exp(-((r - 0.165) / 0.055) ** 2) * (1.0 - pupil_edge)

    eye_srgb = np.array([
        appearance.get("eye_r", 0.78),
        appearance.get("eye_g", 0.54),
        appearance.get("eye_b", 0.18),
    ], dtype=np.float64)
    eye_lin = np.array([_linear(c) for c in eye_srgb], dtype=np.float64) * np.asarray(warm_tint, dtype=np.float64)
    # Keep eyes rich, natural, and NEVER glowing neon!
    inner_col = np.clip(eye_lin * np.array([1.12, 0.76, 0.42]), 0.0, 0.85)
    outer_col = np.clip(eye_lin * np.array([0.62, 0.58, 0.44]), 0.0, 0.65)
    limbal_col = np.array([0.020, 0.014, 0.009], dtype=np.float64)
    sclera_col = np.array([0.042, 0.035, 0.026], dtype=np.float64)
    pupil_col = np.array([0.003, 0.003, 0.004], dtype=np.float64)

    rgb = outer_col[None, None, :] * (0.64 + 0.56 * fibers[..., None])
    rgb = rgb * (1.0 - 0.30 * flecks[..., None] * np.clip((r - 0.15) / 0.18, 0.0, 1.0)[..., None])
    rgb = rgb * (1.0 - collarette[..., None] * 0.55) + inner_col[None, None, :] * (collarette[..., None] * 0.55)
    rgb = rgb * (1.0 - limbal[..., None] * 0.85) + limbal_col[None, None, :] * (limbal[..., None] * 0.85)
    rgb = rgb * (1.0 - sclera[..., None]) + sclera_col[None, None, :] * sclera[..., None]
    rgb = rgb * (1.0 - pupil_edge[..., None]) + pupil_col[None, None, :] * pupil_edge[..., None]

    def _to_srgb(arr):
        return np.where(arr <= 0.0031308, arr * 12.92, 1.055 * np.power(np.clip(arr, 1e-8, 1.0), 1.0 / 2.4) - 0.055)

    col_rgba = np.ones((size, size, 4), dtype=np.float32)
    col_rgba[..., :3] = np.clip(_to_srgb(rgb), 0.0, 1.0)

    iris_h = fibers * (1.0 - sclera) * (1.0 - pupil_edge) * 0.26
    dh_du = np.gradient(iris_h, axis=1)
    dh_dv = np.gradient(iris_h, axis=0)
    nx_m = -dh_du * 1.25
    ny_m = -dh_dv * 1.25
    nz_m = np.ones_like(nx_m)
    inv_l = 1.0 / np.sqrt(nx_m * nx_m + ny_m * ny_m + nz_m * nz_m)
    nrm_rgba = np.ones((size, size, 4), dtype=np.float32)
    nrm_rgba[..., 0] = np.clip(nx_m * inv_l * 0.5 + 0.5, 0.0, 1.0)
    nrm_rgba[..., 1] = np.clip(ny_m * inv_l * 0.5 + 0.5, 0.0, 1.0)
    nrm_rgba[..., 2] = np.clip(nz_m * inv_l * 0.5 + 0.5, 0.0, 1.0)

    osize = max(32, size // 2)
    orm_rgba = np.ones((osize, osize, 4), dtype=np.float32)
    sclera_dn = sclera.reshape(osize, size // osize, osize, size // osize).mean(axis=(1, 3))
    orm_rgba[..., 0] = 0.93 - 0.14 * sclera_dn
    orm_rgba[..., 1] = 0.085 + 0.15 * sclera_dn
    orm_rgba[..., 2] = 0.0

    imgs = {
        "color": new_image(f"{name}_color", size, "sRGB"),
        "normal": new_image(f"{name}_normal", size, "Non-Color"),
        "orm": new_image(f"{name}_orm", osize, "Non-Color"),
    }
    store(imgs["color"], col_rgba)
    store(imgs["normal"], nrm_rgba)
    store(imgs["orm"], orm_rgba)
    pack(imgs)

    mat = runtime_material(imgs)
    mat.name = name
    return mat


def _hoof_rings(center, fwd_dir, rx, rz_top, rz_bot, length, segs=4, sides=8):
    """Build a blunt, weight-bearing beveled keratin ungual hoof shell."""
    u = fwd_dir.normalized()
    up_hint = Vector((0.0, 0.0, 1.0))
    if abs(u.dot(up_hint)) > 0.92:
        up_hint = Vector((0.0, -1.0, 0.0))
    side_v = u.cross(up_hint).normalized()
    up_v = side_v.cross(u).normalized()
    if up_v.z < 0.0:
        up_v = -up_v

    rings = []
    # Start slightly tucked inside the fleshy distal toe sheath so the hoof emerges organically!
    start = center - u * (length * 0.25)
    t_vals = [i / segs for i in range(segs + 1)]
    for idx, t in enumerate(t_vals):
        # Broad blunt horseshoe-like hoof profile, sloping smoothly down to a ground-contact front bevel!
        w_s = 1.05 * (1.0 - 0.22 * (t ** 1.8))
        if idx == 0:
            w_s *= 0.92
        top_s = 1.02 * (1.0 - 0.62 * (t ** 1.35))
        bot_s = 0.96 * (1.0 - 0.18 * t)
        drop = -rz_bot * 0.15 * (t ** 1.3)
        pt = start + u * (length * t) + up_v * drop
        ring = []
        for k in range(sides):
            a = tau * k / sides
            ca = cos(a)  # +1 dorsal hoof wall, -1 flat ground sole
            sa = sin(a)  # ±1 lateral hoof walls
            # Flatten bottom sole cleanly (`ca < -0.25`) while curving rounded horseshoe dorsal wall!
            if ca >= 0.0:
                lz = (ca ** 0.82) * rz_top * top_s
                lx = (1.0 if sa >= 0 else -1.0) * (abs(sa) ** 0.85) * rx * w_s
            else:
                lz = -min(0.85, abs(ca) ** 0.72) * rz_bot * bot_s
                lx = (1.0 if sa >= 0 else -1.0) * (abs(sa) ** 0.75) * rx * w_s * 1.04
            ring.append(pt + side_v * lx + up_v * lz)
        rings.append(ring)
    tip = start + u * (length * 1.08) - up_v * (rz_bot * 0.45)
    return rings, tip


def build_herbivore_accessories(tongue_stations, tongue_tip, hoof_entries, high_poly=False, name_prefix="Herbivore"):
    """Build closed manifold sculpted tongue + keratin hoof unguals with exact bone ownership.

    `tongue_stations`: list of `(center_vec, fwd_dir, half_w, thick_up, thick_dn)`.
    `hoof_entries`: list of `(bone_name, center, fwd_dir, rx, rz_top, rz_bot, length)`.
    Returns `(obj, bone_names)` with vertex layer `cr_bone_id` and face layer `cr_acc_kind`
    (`1` = keratin hoof, `2` = fleshy tongue).
    """
    bm = bmesh.new()
    kind_layer = bm.faces.layers.int.new("cr_acc_kind")
    bone_names = ["jaw", "toe_l", "toe_r", "finger_l", "finger_r", "head"]
    bone_layer = bm.verts.layers.int.new("cr_bone_id")

    def _tag(faces, kind_id, bname):
        bid = bone_names.index(bname)
        for f in faces:
            f[kind_layer] = kind_id
            for v in f.verts:
                v[bone_layer] = bid

    # 1. Sculpted fleshy herbivore tongue (`jaw`-weighted)
    tg_sides = 12 if high_poly else 8
    tg_rings = []
    for c_pt, fwd, hw, tu, td in tongue_stations:
        u = fwd.normalized()
        lat = Vector((1.0, 0.0, 0.0))
        up = lat.cross(u).normalized()
        if up.z < 0.0:
            up = -up
        ring = []
        for k in range(tg_sides):
            a = tau * k / tg_sides
            sx, cz = sin(a), cos(a)
            sulcus = -0.15 * (max(0.0, cz) ** 3) * (1.0 - min(1.0, abs(sx) * 2.4))
            pz = tu * (cz + sulcus) if cz >= 0.0 else td * cz
            ring.append(c_pt + lat * (sx * hw) + up * pz)
        tg_rings.append(ring)
    if tg_rings:
        _tag(_add_swept_tube(bm, tg_rings, tongue_tip), 2, "jaw")

    # 2. Sculpted blunt keratin hoof unguals seated on every digit
    h_segs = 5 if high_poly else 3
    h_sides = 10 if high_poly else 8
    for bname, center, fwd_dir, rx, rz_top, rz_bot, length in hoof_entries:
        rings, tip = _hoof_rings(center, fwd_dir, rx, rz_top, rz_bot, length, segs=h_segs, sides=h_sides)
        _tag(_add_swept_tube(bm, rings, tip), 1, bname)

    bmesh.ops.recalc_face_normals(bm, faces=list(bm.faces))
    bad = [e for e in bm.edges if not e.is_manifold]
    if bad:
        raise RuntimeError(f"{name_prefix} accessories have {len(bad)} non-manifold edges!")

    mesh = bpy.data.meshes.new(f"{name_prefix}_Acc_{'HP' if high_poly else 'GR'}")
    bm.to_mesh(mesh)
    bm.free()
    for p in mesh.polygons:
        p.use_smooth = True
    obj = bpy.data.objects.new(mesh.name, mesh)
    bpy.context.collection.objects.link(obj)
    return obj, bone_names


def tag_accessories_kind(acc_obj):
    """Transfer `cr_acc_kind` face layer onto color attribute `CR_AccKind` (`R=hoof, G=tongue`)."""
    mesh = acc_obj.data
    bm = bmesh.new()
    bm.from_mesh(mesh)
    kl = bm.faces.layers.int.get("cr_acc_kind")
    col = bm.loops.layers.color.get("CR_AccKind") or bm.loops.layers.color.new("CR_AccKind")
    for f in bm.faces:
        k = f[kl] if kl is not None else 1
        val = (1.0, 0.0, 0.0, 1.0) if k == 1 else (0.0, 1.0, 0.0, 1.0)
        for lp in f.loops:
            lp[col] = val
    bm.to_mesh(mesh)
    bm.free()
    mesh.update()


def accessories_material(appearance, name="Herbivore_Acc_HP"):
    """Biological Cycles material for keratin hoof unguals & moist fleshy tongue."""
    mat = bpy.data.materials.new(name)
    mat.use_nodes = True
    n = Nodes(mat)
    bsdf = n.nodes["Principled BSDF"]

    coords = n.new("ShaderNodeTexCoord").outputs["Object"]
    xyz = n.new("ShaderNodeSeparateXYZ")
    n.link(coords, xyz.inputs[0])
    _, _, z = xyz.outputs

    kind = n.new("ShaderNodeAttribute", _attribute_name="CR_AccKind")
    k_rgb = n.new("ShaderNodeSeparateColor")
    n.link(kind.outputs["Color"], k_rgb.inputs["Color"])
    is_hoof = k_rgb.outputs["Red"]
    is_tongue = k_rgb.outputs["Green"]

    # Vertical keratin growth striae on hoof walls + dusty ground edge near Z=0
    scale_vec = n.new("ShaderNodeVectorMath", _operation="MULTIPLY")
    n.link(coords, scale_vec.inputs[0])
    scale_vec.inputs[1].default_value = (2.4, 2.4, 0.55)
    striae = n.new("ShaderNodeTexNoise")
    striae.inputs["Scale"].default_value = 72.0
    striae.inputs["Detail"].default_value = 5.0
    n.link(scale_vec.outputs[0], striae.inputs["Vector"])

    c_dark = tuple(_linear(v) for v in (0.14, 0.11, 0.09)) + (1.0,)
    c_mid = tuple(_linear(v) for v in (0.26, 0.21, 0.16)) + (1.0,)
    c_dust = tuple(_linear(v) for v in (0.34, 0.29, 0.22)) + (1.0,)
    hoof_base = n.mix(n.ramp(striae.outputs["Fac"], 0.30, 0.74), c_dark, c_mid)
    ground_wear = n.ramp(z, 0.042, 0.008)
    hoof_col = n.mix(n.math("MULTIPLY", ground_wear, 0.36), hoof_base, c_dust)

    # Moist herbivore tongue (warm muted rose-terracotta with fine papillae)
    pap = n.new("ShaderNodeTexNoise")
    pap.inputs["Scale"].default_value = 160.0
    pap.inputs["Detail"].default_value = 4.0
    n.link(coords, pap.inputs["Vector"])
    tongue_col = n.mix(
        n.ramp(pap.outputs["Fac"], 0.30, 0.72),
        (0.36, 0.125, 0.115, 1.0),
        (0.24, 0.080, 0.075, 1.0),
    )

    col = n.mix(is_tongue, hoof_col, tongue_col)
    n.link(col, bsdf.inputs["Base Color"])

    # Hoof keratin: semi-matte weathered 0.48 (dusty bottom 0.64); tongue: wet 0.28
    hoof_r = n.math("MULTIPLY_ADD", ground_wear, 0.16, 0.46)
    rough = n.math("ADD", n.math("MULTIPLY", is_hoof, hoof_r), n.math("MULTIPLY", is_tongue, 0.28), clamp=True)
    n.link(rough, bsdf.inputs["Roughness"])
    bsdf.inputs["Metallic"].default_value = 0.0

    bump_h = n.math("ADD", n.math("MULTIPLY", is_hoof, striae.outputs["Fac"]),
                    n.math("MULTIPLY", is_tongue, n.math("MULTIPLY", pap.outputs["Fac"], 0.35)))
    bump = n.new("ShaderNodeBump")
    bump.inputs["Strength"].default_value = 0.34
    bump.inputs["Distance"].default_value = 0.0022
    n.link(bump_h, bump.inputs["Height"])
    n.link(bump.outputs["Normal"], bsdf.inputs["Normal"])
    return mat
