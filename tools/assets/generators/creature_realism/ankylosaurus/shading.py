"""Multi-zone biological PBR shader for Creature Realism Ankylosaurus (CR05).

Uses semantic vertex-color layers (`CR_Zones` & `CR_Detail`) baked from `cr_region` +
the exact 3D sculpted carapace osteoderm field (`evaluate_osteoderm_field`) + the shared
Raptor-grade `skin_biology` library so armor reads as 100% living mineralized bone-keratin
grown inside folded pebbled hide — NEVER metal (`Metallic = 0.0` ALWAYS!), NEVER plastic,
and NEVER cartoon giraffe-cracked bowling balls!

Preserves all 3 distinct biological variants on one shared anatomical base:
  - `ankylosaurus_moss`: weathered jungle-olive osteoderm carapace with subtle pale lichen
    keels, dark moss-umber interstitial hide, warm tan-ochre belly & ivory-bone horns/club
  - `ankylosaurus_iron`: dark volcanic-basalt / iron-slate mineralized bone plates with pale
    granite-ash worn keels, charcoal-taupe flexible skin & weathered stone-bone horns/club
  - `ankylosaurus_ember`: charcoal-obsidian biological osteoderms with warm natural burnt-
    sienna / terracotta keratin keel ridges, smoky-umber flexible hide & charred ash-bone club
"""

from math import exp

import bmesh
import bpy
import numpy as np

from generators.creature_realism import skin_biology as bio
from generators.creature_realism.herbivores.cage_ops import (
    EYELID_NOSTRIL_REGIONS,
    ORAL_REGIONS,
    REGION_BEAK_LOWER,
    REGION_BEAK_UPPER,
    REGION_FORE_FOOT_L,
    REGION_FORE_FOOT_R,
    REGION_HEAD,
    REGION_HIND_FOOT_L,
    REGION_HIND_FOOT_R,
    REGION_HORN,
    REGION_HORN_BASE,
    REGION_JAW,
)
from generators.creature_realism.triceratops.shading import _compute_horn_t
from generators.sculpt.bake import Nodes, color as _color, linear as _linear

from .sculpt_detail import evaluate_osteoderm_field


def tag_highpoly_zones(hp_obj, lm):
    """Write `CR_Zones` (`R=oral, G=eye, B=foot, A=joints`) & `CR_Detail` (`R=osteo_keel, G=horn/club, B=beak, A=head`)."""
    mesh = hp_obj.data
    bm = bmesh.new()
    bm.from_mesh(mesh)
    reg_layer = bm.faces.layers.int.get("cr_region")
    z_layer = bm.loops.layers.color.get("CR_Zones") or bm.loops.layers.color.new("CR_Zones")
    d_layer = bm.loops.layers.color.get("CR_Detail") or bm.loops.layers.color.new("CR_Detail")
    m_layer = bm.loops.layers.color.get("CR_Armor") or bm.loops.layers.color.new("CR_Armor")

    bones = lm["bones"]
    sc = lm["scale"]
    n_verts = len(bm.verts)
    pts = np.empty((n_verts, 3), dtype=np.float64)
    nrm = np.empty((n_verts, 3), dtype=np.float64)
    for i, v in enumerate(bm.verts):
        pts[i] = (v.co.x, v.co.y, v.co.z)
        nrm[i] = (v.normal.x, v.normal.y, v.normal.z)

    zr = np.zeros(n_verts, dtype=np.float64)
    zg = np.zeros(n_verts, dtype=np.float64)
    zb = np.zeros(n_verts, dtype=np.float64)
    za = np.zeros(n_verts, dtype=np.float64)
    is_horn = np.zeros(n_verts, dtype=np.float64)
    is_collar = np.zeros(n_verts, dtype=np.float64)
    is_beak = np.zeros(n_verts, dtype=np.float64)
    is_head = np.zeros(n_verts, dtype=np.float64)
    vcnt = np.zeros(n_verts, dtype=np.float64)

    foot_ids = {REGION_HIND_FOOT_L, REGION_HIND_FOOT_R, REGION_FORE_FOOT_L, REGION_FORE_FOOT_R}
    beak_ids = {REGION_BEAK_UPPER, REGION_BEAK_LOWER}
    head_ids = {REGION_HEAD, REGION_JAW, *EYELID_NOSTRIL_REGIONS, REGION_HORN, REGION_HORN_BASE, *beak_ids}

    for f in bm.faces:
        rid = f[reg_layer] if reg_layer is not None else 0
        for v in f.verts:
            idx = v.index
            if rid in ORAL_REGIONS:
                zr[idx] = 1.0
            if rid in EYELID_NOSTRIL_REGIONS:
                zg[idx] += 1.0
            if rid in foot_ids:
                zb[idx] += 1.0
            if rid == REGION_HORN:
                is_horn[idx] += 1.0
            if rid == REGION_HORN_BASE:
                is_collar[idx] += 1.0
            if rid in beak_ids:
                is_beak[idx] += 1.0
            if rid in head_ids:
                is_head[idx] += 1.0
            vcnt[idx] += 1.0

    inv_c = np.where(vcnt > 0.0, 1.0 / np.maximum(vcnt, 1.0), 0.0)
    for arr in (zg, zb, is_horn, is_collar, is_beak, is_head):
        arr *= inv_c

    # Exact 3D sculpted carapace osteoderm keels & recessed moats + bony tail club!
    _, osteo_keel, osteo_moat = evaluate_osteoderm_field(pts, nrm, lm)
    horn_t = _compute_horn_t(pts, lm["horn_stations"])
    club_neck_y = float(lm["club_neck_y"])
    club_m = np.clip((pts[:, 1] - (club_neck_y - 0.015 * sc)) / (0.045 * sc), 0.0, 1.0)

    # Joint crease zones tucked inside throat, axilla, groin, elbows & knees (never blurring armor!)
    neck_p = 0.5 * (bones["neck"][0] + bones["neck"][1])
    joints = [(neck_p.x, neck_p.y, neck_p.z - 0.08 * sc, 0.11 * sc)]
    for suf, sgn in (("l", 1.0), ("r", -1.0)):
        th = bones[f"thigh_{suf}"][0]
        kn = bones[f"shin_{suf}"][0]
        ua = bones[f"upperarm_{suf}"][0]
        el = bones[f"forearm_{suf}"][0]
        joints.extend([
            (th.x - sgn * 0.03 * sc, th.y - 0.05 * sc, th.z - 0.07 * sc, 0.08 * sc),
            (kn.x, kn.y + 0.02 * sc, kn.z, 0.065 * sc),
            (ua.x - sgn * 0.03 * sc, ua.y + 0.05 * sc, ua.z - 0.06 * sc, 0.08 * sc),
            (el.x, el.y + 0.02 * sc, el.z, 0.065 * sc),
        ])
    for v in bm.verts:
        p = v.co
        aj = 0.0
        for jx, jy, jz, jr in joints:
            d2 = ((p.x - jx) ** 2 + (p.y - jy) ** 2 + (p.z - jz) ** 2) / (jr * jr)
            if d2 < 3.0:
                aj = max(aj, exp(-d2))
        za[v.index] = aj

    edges_u, edges_v = [], []
    for e in bm.edges:
        edges_u.append(e.verts[0].index)
        edges_v.append(e.verts[1].index)
    eu = np.asarray(edges_u, dtype=np.int64)
    ev = np.asarray(edges_v, dtype=np.int64)
    src = np.concatenate([eu, ev])
    dst = np.concatenate([ev, eu])
    deg = np.bincount(src, minlength=n_verts).astype(np.float64)
    inv_d = np.where(deg > 0.0, 1.0 / np.maximum(deg, 1.0), 0.0)

    def _feather(arr, iters):
        for _ in range(iters):
            acc = np.zeros(n_verts, dtype=np.float64)
            np.add.at(acc, src, arr[dst])
            arr = 0.35 * arr + 0.65 * (acc * inv_d)
        return arr

    zg = _feather(zg, 5)
    zb = _feather(zb, 5)
    is_horn = _feather(is_horn, 3)
    is_collar = _feather(is_collar, 4)
    is_beak = _feather(is_beak, 3)
    is_head = _feather(is_head, 5)

    for f in bm.faces:
        for lp in f.loops:
            idx = lp.vert.index
            lp[z_layer] = (float(zr[idx]), float(zg[idx]), float(zb[idx]), float(za[idx]))
            lp[d_layer] = (float(is_horn[idx]), float(is_collar[idx]), float(is_beak[idx]), float(is_head[idx]))
            lp[m_layer] = (float(osteo_keel[idx]), float(osteo_moat[idx]), float(club_m[idx]), float(horn_t[idx]))

    bm.to_mesh(mesh)
    bm.free()
    mesh.update()


def _cal_color(appearance, key, sat_pull=0.18, val_mul=1.0):
    """Calibrate recipe sRGB colors into grounded natural biological linear pigments."""
    rec = _color(appearance, key)
    lum = 0.2126 * rec[0] + 0.7152 * rec[1] + 0.0722 * rec[2]
    out = []
    for c in rec[:3]:
        v = (c * (1.0 - sat_pull) + lum * sat_pull) * val_mul
        out.append(max(0.008, min(0.90, v)))
    return tuple(out) + (1.0,)


def skin_material(appearance, lm, seed=4102):
    """Multi-zone biological Ankylosaurus shader (carapace osteoderms, pebbled skin, bone club & horns)."""
    mat = bpy.data.materials.new("Ankylosaurus_CR_HP_Skin")
    mat.use_nodes = True
    n = Nodes(mat)
    bsdf = n.nodes["Principled BSDF"]

    coords = n.new("ShaderNodeTexCoord").outputs["Object"]
    geom = n.new("ShaderNodeNewGeometry")
    xyz = n.new("ShaderNodeSeparateXYZ")
    n.link(coords, xyz.inputs[0])
    x, y, z = xyz.outputs
    nrm_xyz = n.new("ShaderNodeSeparateXYZ")
    n.link(geom.outputs["Normal"], nrm_xyz.inputs[0])
    _, ny, nz = nrm_xyz.outputs

    zones = n.new("ShaderNodeAttribute", _attribute_name="CR_Zones")
    z_rgb = n.new("ShaderNodeSeparateColor")
    n.link(zones.outputs["Color"], z_rgb.inputs["Color"])
    oral_mask = n.math(
        "MULTIPLY",
        n.ramp(z_rgb.outputs["Red"], 0.18, 0.62),
        n.ramp(z, lm["eye_center_l"].z - 0.025 * lm["scale"], lm["mouth_corner"].z + 0.015 * lm["scale"]),
    )
    eye_mask = n.ramp(z_rgb.outputs["Green"], 0.14, 0.68)
    foot_mask = n.ramp(z_rgb.outputs["Blue"], 0.14, 0.68)
    joint_mask = n.ramp(zones.outputs["Alpha"], 0.18, 0.85)

    detail = n.new("ShaderNodeAttribute", _attribute_name="CR_Detail")
    d_rgb = n.new("ShaderNodeSeparateColor")
    n.link(detail.outputs["Color"], d_rgb.inputs["Color"])
    horn_mask = n.ramp(d_rgb.outputs["Red"], 0.16, 0.70)
    collar_mask = n.ramp(d_rgb.outputs["Green"], 0.15, 0.68)
    beak_mask = n.ramp(d_rgb.outputs["Blue"], 0.16, 0.68)
    head_mask = n.ramp(detail.outputs["Alpha"], 0.15, 0.68)

    armor = n.new("ShaderNodeAttribute", _attribute_name="CR_Armor")
    a_rgb = n.new("ShaderNodeSeparateColor")
    n.link(armor.outputs["Color"], a_rgb.inputs["Color"])
    osteo_keel = n.ramp(a_rgb.outputs["Red"], 0.08, 0.72)
    osteo_moat = n.ramp(a_rgb.outputs["Green"], 0.15, 0.78)
    club_mask = n.ramp(a_rgb.outputs["Blue"], 0.12, 0.72)
    horn_t = armor.outputs["Alpha"]

    sc = lm["scale"]
    inv_sc = 1.0 / max(sc, 0.5)
    shift = (seed % 997) * 0.017
    off = (shift, shift * 0.67, shift * 0.41)

    wcoords = bio.organic_warp(n, coords, scale=7.6 * inv_sc, amp=0.012 * sc, detail=3.0)

    bones = lm["bones"]
    hip_z = bones["pelvis"][0].z
    knee_z = bones["shin_l"][0].z
    carapace_z = lm["xf"]((0.0, 0.0, 0.45)).z
    lip_z = lm["mouth_corner"].z

    # Carapace upper dome zone (excludes belly, under-flanks, legs & club!)
    carapace_zone = n.math(
        "MULTIPLY",
        n.math("MULTIPLY", n.ramp(z, carapace_z - 0.08 * sc, carapace_z + 0.05 * sc), n.ramp(nz, 0.02, 0.56)),
        n.math("SUBTRACT", 1.0, club_mask),
    )
    belly_zone = n.math("MULTIPLY", n.ramp(nz, -0.14, -0.72), n.math("SUBTRACT", 1.0, head_mask))
    throat_zone = n.math("MAXIMUM", belly_zone, n.math("MULTIPLY", n.ramp(z, carapace_z - 0.10 * sc, knee_z + 0.04 * sc), n.ramp(ny, -0.15, -0.70)))

    # --- 7 BIOLOGICAL ANKYLOSAUR TISSUE GENERATORS ---
    # 1. Interlocking polygonal mineralized carapace osteoderm tiles (varied organic sizes, NOT uniform grid!)
    plate_dome, plate_grv, plate_id = bio.voronoi_scales(
        n, bio.vec_scale(n, wcoords, 1.05, 0.85, 1.0, off), scale=28.0 * inv_sc, rand=0.80
    )
    # Fine mineralized bone-grain porosity over osteoderm plates & keels!
    bone_grain = n.new("ShaderNodeTexNoise", Scale=95.0 * inv_sc, Detail=6.0, Roughness=0.68)
    n.link(bio.vec_scale(n, coords, 1.0, 0.72, 1.0, off), bone_grain.inputs["Vector"])
    carapace_h = n.math("ADD", n.math("MULTIPLY", plate_dome, 0.76), n.math("MULTIPLY", bone_grain.outputs["Fac"], 0.24))

    # 2. Cranial fused *caputegulae* polygonal armor tiles on skull & cheeks
    skull_dome, skull_grv, skull_id = bio.voronoi_scales(
        n, bio.vec_scale(n, wcoords, 1.0, 0.90, 1.05, off), scale=44.0 * inv_sc, rand=0.78
    )

    # 3. Flexible pebbled reptilian interstitial hide on lower flanks, legs & joints (Raptor-grade!)
    flank_dome, flank_grv, flank_id = bio.voronoi_scales(
        n, bio.vec_scale(n, wcoords, 1.0, 0.80, 1.05, off), scale=72.0 * inv_sc, rand=0.86
    )

    # 4. Ribbed transverse ventral throat & belly reptile scute bands!
    belly_dome, belly_grv, _ = bio.ventral_scute_bands(
        n, x, y, z, wcoords, off, band_scale=18.0 * inv_sc, seg_scale=54.0 * inv_sc, z_tilt=-0.42
    )

    # 5. Ultra-fine wrinkled joint & eyelid hide
    joint_h, fine_grv, _ = bio.joint_wrinkles(
        n, coords, wcoords, off, fine_scale=185.0 * inv_sc, crease_scale=36.0 * inv_sc
    )

    # 6. Longitudinal fibrous/vascular bone-keratin striations on skull horns, osteoderm keels & tail club!
    horn_striae = n.new("ShaderNodeTexNoise", Scale=52.0 * inv_sc, Detail=6.0, Roughness=0.60)
    n.link(bio.vec_scale(n, coords, 1.6, 0.55, 1.6, off), horn_striae.inputs["Vector"])
    club_striae = n.new("ShaderNodeTexNoise", Scale=38.0 * inv_sc, Detail=6.5, Roughness=0.66)
    n.link(bio.vec_scale(n, coords, 1.35, 0.48, 1.35, off), club_striae.inputs["Vector"])
    club_pits = n.new("ShaderNodeTexVoronoi", _feature="F1", _voronoi_dimensions="3D", Scale=34.0 * inv_sc, Randomness=0.92)
    n.link(coords, club_pits.inputs["Vector"])
    club_h = n.math(
        "ADD",
        n.math("MULTIPLY", club_striae.outputs["Fac"], 0.62),
        n.math("MULTIPLY", n.ramp(club_pits.outputs["Distance"], 0.08, 0.65), 0.38),
    )

    # 7. Striated keratin herbivore beak + heavy elephantine leg scales
    beak_striae = n.new("ShaderNodeTexNoise", Scale=48.0 * inv_sc, Detail=5.0, Roughness=0.58)
    n.link(bio.vec_scale(n, coords, 1.4, 0.45, 1.8, off), beak_striae.inputs["Vector"])

    # --- BLEND MULTI-ZONE SURFACE HEIGHT & CREVICES ---
    h = flank_dome
    grv = flank_grv
    h = bio.lerp_f(n, carapace_zone, h, carapace_h)
    grv = bio.lerp_f(n, carapace_zone, grv, plate_grv)
    # Raised 3D keeled osteoderm bosses switch cleanly from interstitial pebbles to striated mineralized bone!
    h = bio.lerp_f(n, osteo_keel, h, n.math("ADD", n.math("MULTIPLY", bone_grain.outputs["Fac"], 0.55), n.math("MULTIPLY", horn_striae.outputs["Fac"], 0.45)))
    grv = bio.lerp_f(n, osteo_keel, grv, 0.88)
    # Recessed dermal moats around every osteoderm plate stay dark, pebbled & creased!
    grv = n.math("MULTIPLY", grv, n.math("SUBTRACT", 1.0, n.math("MULTIPLY", osteo_moat, 0.62)))

    h = bio.lerp_f(n, head_mask, h, skull_dome)
    grv = bio.lerp_f(n, head_mask, grv, skull_grv)
    h = bio.lerp_f(n, throat_zone, h, belly_dome)
    grv = bio.lerp_f(n, throat_zone, grv, belly_grv)
    h = bio.lerp_f(n, n.math("MAXIMUM", joint_mask, eye_mask), h, joint_h)
    grv = bio.lerp_f(n, n.math("MAXIMUM", joint_mask, eye_mask), grv, fine_grv)
    h = bio.micro_pores(n, coords, h, inv_sc=inv_sc, scale=260.0, weight=0.075)

    # Bony tail club, horn collars, 4 skull horns, beak & wet oral mucosa!
    h = bio.lerp_f(n, club_mask, h, club_h)
    grv = bio.lerp_f(n, club_mask, grv, n.ramp(club_striae.outputs["Fac"], 0.14, 0.62))
    h = bio.lerp_f(n, collar_mask, h, bone_grain.outputs["Fac"])
    grv = bio.lerp_f(n, collar_mask, grv, 0.80)
    horn_smooth = n.ramp(horn_t, 0.88, 0.22)
    h = bio.lerp_f(n, horn_mask, h, n.math("MULTIPLY", horn_striae.outputs["Fac"], n.math("MULTIPLY_ADD", horn_smooth, 0.55, 0.22)))
    grv = bio.lerp_f(n, horn_mask, grv, 0.90)
    h = bio.lerp_f(n, beak_mask, h, n.math("MULTIPLY", beak_striae.outputs["Fac"], 0.52))
    grv = bio.lerp_f(n, beak_mask, grv, 0.88)
    oral_n = n.new("ShaderNodeTexNoise", Scale=38.0 * inv_sc, Detail=3.5)
    n.link(coords, oral_n.inputs["Vector"])
    h = bio.lerp_f(n, oral_mask, h, n.math("MULTIPLY", oral_n.outputs["Fac"], 0.32))

    # --- VARIANT-FAITHFUL BIOLOGICAL ANKYLOSAUR PIGMENTATION (ZERO METALLIC!) ---
    c_plate = _cal_color(appearance, "plate", sat_pull=0.16)
    c_flank = _cal_color(appearance, "flank", sat_pull=0.18)
    c_belly = _cal_color(appearance, "belly", sat_pull=0.22)
    c_pattern = _cal_color(appearance, "pattern", sat_pull=0.12)
    # Keep volcanic ember / moss lichen / granite ash grounded & biological (never neon!)
    c_accent = _cal_color(appearance, "accent", sat_pull=0.28, val_mul=0.78)
    c_spike = _cal_color(appearance, "spike", sat_pull=0.14)
    c_spike_base = tuple(0.45 * p + 0.55 * pat for p, pat in zip(c_plate[:3], c_pattern[:3])) + (1.0,)
    c_beak_dark = _cal_color(appearance, "claw", sat_pull=0.12)
    c_beak_edge = tuple(0.55 * s + 0.45 * b for s, b in zip(c_spike[:3], c_beak_dark[:3])) + (1.0,)
    c_taupe = tuple(0.62 * b + 0.38 * f for b, f in zip(c_belly[:3], c_flank[:3])) + (1.0,)

    scale_id = n.mix(carapace_zone, flank_id, plate_id)
    scale_id = n.mix(head_mask, scale_id, skull_id)
    id_sep = n.new("ShaderNodeSeparateColor")
    n.link(scale_id, id_sep.inputs["Color"])
    per_scale = id_sep.outputs["Red"]

    # Organic scale-fragmented pigment islands across flexible hide & carapace plates!
    island = bio.scale_fragmented_islands(
        n, coords, wcoords, y, head_mask, per_scale,
        inv_sc=inv_sc, body_scale=4.2, face_scale=18.0, band_scale=2.8,
        tail_y0=bones["tail_01"][1].y, tail_y1=bones["tail_02"][1].y,
        tilt_z=-0.35, frag_amp=0.085, lo=0.45, hi=0.60,
    )
    base = n.mix(island, c_plate, c_flank)

    # Transverse armored camouflage bands across carapace + dark inter-plate dermal troughs!
    pat_str = float(appearance.get("pattern_strength", 0.78))
    acc_str = float(appearance.get("accent_strength", 0.62))
    bands = n.new("ShaderNodeTexWave", _wave_type="BANDS", _bands_direction="Y", Scale=2.4 * inv_sc, Distortion=3.2, Detail=2.8)
    n.link(bio.vec_scale(n, wcoords, 0.90, 1.0, 0.85, off), bands.inputs["Vector"])
    band_m = n.math("MULTIPLY", n.ramp(n.math("MULTIPLY_ADD", per_scale, 0.08, bands.outputs["Fac"]), 0.44, 0.78),
                    n.math("MULTIPLY", carapace_zone, pat_str * 0.56))
    base = n.mix(band_m, base, c_pattern)

    # Mineralized dorsal osteoderm plates grade subtly from carapace base into weathered worn keels (no polka-dots!)
    keel_wear = n.math("MULTIPLY", osteo_keel, n.ramp(bone_grain.outputs["Fac"], 0.34, 0.82))
    keel_col = n.mix(0.32, c_plate, n.mix(0.45, c_accent, c_spike))
    base = n.mix(n.math("MULTIPLY", keel_wear, 0.28 + 0.24 * acc_str), base, keel_col)

    # Subtle natural weathering/lichen/ash accent along raised carapace tiles & skull caputegulae!
    mottle = n.new("ShaderNodeTexNoise", Scale=4.2 * inv_sc, Detail=4.5, Roughness=0.62)
    n.link(wcoords, mottle.inputs["Vector"])
    ridge_acc = n.math("MULTIPLY", n.math("MAXIMUM", n.math("MULTIPLY", carapace_zone, plate_dome), n.math("MULTIPLY", head_mask, skull_dome)),
                       n.math("MULTIPLY", n.ramp(mottle.outputs["Fac"], 0.42, 0.78), acc_str * 0.34))
    base = n.mix(ridge_acc, base, c_accent)

    # Dark recessed skin moats around every 3D osteoderm scute so armor looks deeply embedded in hide!
    base = n.mix(n.math("MULTIPLY", osteo_moat, 0.58), base, c_pattern)

    # Natural scale-feathered ventral countershading on underbelly, throat & lower chin!
    z_jit = n.math("MULTIPLY_ADD", per_scale, 0.032 * sc, z)
    low_flank = n.math("MULTIPLY", n.ramp(z_jit, hip_z - 0.10 * sc, knee_z + 0.06 * sc),
                       n.math("SUBTRACT", 1.0, n.math("MAXIMUM", head_mask, club_mask)))
    base = n.mix(n.math("MAXIMUM", n.math("MULTIPLY", low_flank, 0.58), belly_zone), base, c_taupe)
    chin_m = n.math("MULTIPLY", head_mask, n.ramp(z, lip_z + 0.02 * sc, lip_z - 0.04 * sc))
    base = n.mix(n.math("MAXIMUM", n.math("MULTIPLY", chin_m, 0.62), n.math("MULTIPLY", throat_zone, 0.65)), base, c_belly)

    # Weathered dry-keratin rim highlights on carapace tiles & skull caputegulae!
    base = bio.weathered_scale_rim(n, grv, n.math("MAXIMUM", carapace_zone, head_mask), base, c_spike, strength=0.28)

    # Ground dust patina on elephantine feet & lower pillar legs
    dust = n.math("MULTIPLY", foot_mask, n.ramp(z, 0.14 * sc, 0.015 * sc))
    base = n.mix(n.math("MULTIPLY", dust, 0.28), base, (0.26, 0.22, 0.17, 1.0))

    # Deep inter-scale crevices, recessed eyelid shadows & vibrant Raptor ±21% per-scale life!
    skin_col = bio.apply_crevice_and_scale_variation(
        n, base, grv, per_scale, eye_mask,
        crevice_strength=0.42, eye_strength=0.52, var_amp=0.40, var_base=0.80,
    )

    # MASSIVE VASCULAR BONY TAIL CLUB (grounded weathered ossified carapace-bone + vascular sutures!)
    c_club_mid = tuple(0.54 * p + 0.46 * s for p, s in zip(c_plate[:3], c_spike[:3])) + (1.0,)
    club_bone = n.mix(n.ramp(club_striae.outputs["Fac"], 0.26, 0.74), c_spike_base, c_club_mid)
    club_bone = n.mix(n.math("MULTIPLY", n.ramp(club_pits.outputs["Distance"], 0.24, 0.04), 0.60), club_bone, c_pattern)
    club_bone = n.mix(n.math("MULTIPLY", n.ramp(nz, 0.22, 0.78), acc_str * 0.28), club_bone, c_accent)
    skin_col = n.mix(club_mask, skin_col, club_bone)

    # Four integrated fluted corner skull horns + rugose bony collars!
    collar_col = n.mix(n.ramp(bone_grain.outputs["Fac"], 0.30, 0.72), c_spike_base, c_plate)
    skin_col = n.mix(collar_mask, skin_col, collar_col)
    horn_grad = n.ramp(horn_t, 0.08, 0.84)
    horn_col = n.mix(horn_grad, c_spike_base, c_club_mid)
    horn_col = n.mix(n.math("MULTIPLY", n.ramp(horn_striae.outputs["Fac"], 0.32, 0.72), 0.42), horn_col, c_pattern)
    skin_col = n.mix(horn_mask, skin_col, horn_col)

    # Dark striated keratin herbivore beak (weathered charcoal-horn, never chalky white!)
    c_beak_worn = tuple(0.74 * d + 0.26 * s for d, s in zip(c_beak_dark[:3], c_club_mid[:3])) + (1.0,)
    beak_col = n.mix(n.ramp(beak_striae.outputs["Fac"], 0.34, 0.78), c_beak_dark, c_beak_worn)
    skin_col = n.mix(beak_mask, skin_col, beak_col)

    # Wet rose-mauve herbivore oral mucosa (100% strictly inside mouth!)
    gum_col = n.mix(n.ramp(oral_n.outputs["Fac"], 0.30, 0.72), (0.20, 0.080, 0.072, 1.0), (0.27, 0.115, 0.102, 1.0))
    final_col = n.mix(oral_mask, skin_col, gum_col)
    n.link(final_col, bsdf.inputs["Base Color"])

    # --- CALIBRATED NORMAL RELIEF ---
    bump = n.new("ShaderNodeBump")
    bump.inputs["Strength"].default_value = 0.84
    bump.inputs["Distance"].default_value = 0.0036 * sc
    n.link(h, bump.inputs["Height"])
    n.link(bump.outputs["Normal"], bsdf.inputs["Normal"])

    # --- BIOLOGICAL ROUGHNESS (`Metallic = 0.0` ALWAYS!) ---
    # Flexible pebbled skin: 0.62..0.82 | Mineralized osteoderms/carapace: 0.50..0.64 |
    # Weathered tail club: 0.46..0.60 | Fluted horns & beak: 0.36..0.56 | Oral mucosa: 0.34
    rough = n.math("MULTIPLY_ADD", grv, -0.18, 0.82)
    rough = n.math("MULTIPLY_ADD", carapace_zone, -0.08, rough)
    rough = bio.lerp_f(n, osteo_keel, rough, 0.52)
    rough = n.math("MULTIPLY_ADD", osteo_moat, 0.10, rough)
    rough = bio.lerp_f(n, club_mask, rough, n.math("MULTIPLY_ADD", club_striae.outputs["Fac"], -0.14, 0.58))
    rough = bio.lerp_f(n, collar_mask, rough, 0.66)
    rough = bio.lerp_f(n, horn_mask, rough, n.math("MULTIPLY_ADD", horn_grad, -0.24, 0.60))
    rough = bio.lerp_f(n, beak_mask, rough, 0.42)
    rough = n.math("MULTIPLY_ADD", dust, 0.16, rough)
    rough = bio.lerp_f(n, oral_mask, rough, 0.34)
    n.link(n.math("ADD", rough, 0.0, clamp=True), bsdf.inputs["Roughness"])
    bsdf.inputs["Metallic"].default_value = 0.0
    return mat


def accessories_material(appearance, lm, seed=4102):
    """Biological bone-keratin shader for lateral osteoderm spines (`R`), blunt hoof claws (`G`) & tongue (`B`)."""
    mat = bpy.data.materials.new("Ankylosaurus_CR_HP_Acc")
    mat.use_nodes = True
    n = Nodes(mat)
    bsdf = n.nodes["Principled BSDF"]

    coords = n.new("ShaderNodeTexCoord").outputs["Object"]
    xyz = n.new("ShaderNodeSeparateXYZ")
    n.link(coords, xyz.inputs[0])
    x, _, _ = xyz.outputs
    sc = lm["scale"]
    inv_sc = 1.0 / max(sc, 0.5)

    kind = n.new("ShaderNodeAttribute", _attribute_name="CR_AccKind")
    k_rgb = n.new("ShaderNodeSeparateColor")
    n.link(kind.outputs["Color"], k_rgb.inputs["Color"])
    is_spike = k_rgb.outputs["Red"]
    is_claw = k_rgb.outputs["Green"]
    is_tongue = k_rgb.outputs["Blue"]

    # Root-to-tip bone-keratin gradient along lateral osteoderm blades (`|x|` outward!)
    outward = n.ramp(n.math("ABSOLUTE", x), 0.14 * sc, 0.29 * sc)
    flutes = n.new("ShaderNodeTexNoise", Scale=54.0 * inv_sc, Detail=5.5, Roughness=0.58)
    n.link(bio.vec_scale(n, coords, 0.45, 1.8, 1.8), flutes.inputs["Vector"])

    c_plate = _cal_color(appearance, "plate", sat_pull=0.16)
    c_pattern = _cal_color(appearance, "pattern", sat_pull=0.12)
    c_spike = _cal_color(appearance, "spike", sat_pull=0.14)
    c_accent = _cal_color(appearance, "accent", sat_pull=0.28, val_mul=0.78)
    c_claw = _cal_color(appearance, "claw", sat_pull=0.12)
    c_claw_dark = tuple(v * 0.48 for v in c_claw[:3]) + (1.0,)

    # Lateral osteoderm spines blend organically from carapace hide/plate base -> weathered bone-keratin tip!
    spike_base = n.mix(0.45, c_plate, c_pattern)
    spike_tip = tuple(0.35 * p + 0.65 * s for p, s in zip(c_plate[:3], c_spike[:3])) + (1.0,)
    spike_col = n.mix(outward, spike_base, spike_tip)
    spike_col = n.mix(n.math("MULTIPLY", n.ramp(flutes.outputs["Fac"], 0.30, 0.72), 0.34), spike_col, c_pattern)
    acc_str = float(appearance.get("accent_strength", 0.62))
    spike_col = n.mix(n.math("MULTIPLY", outward, acc_str * 0.22), spike_col, c_accent)

    claw_col = n.mix(n.ramp(flutes.outputs["Fac"], 0.30, 0.72), c_claw, c_claw_dark)

    papillae = n.new("ShaderNodeTexNoise", Scale=140.0 * inv_sc, Detail=4.0)
    n.link(coords, papillae.inputs["Vector"])
    tongue_col = n.mix(n.ramp(papillae.outputs["Fac"], 0.30, 0.72), (0.36, 0.13, 0.12, 1.0), (0.25, 0.085, 0.080, 1.0))

    col = n.mix(is_spike, claw_col, spike_col)
    col = n.mix(is_tongue, col, tongue_col)
    n.link(col, bsdf.inputs["Base Color"])

    spike_r = n.math("MULTIPLY_ADD", outward, -0.22, 0.62)  # rough bony base -> worn satin-bone tip!
    rough = n.math(
        "ADD",
        n.math("MULTIPLY", is_spike, spike_r),
        n.math("ADD", n.math("MULTIPLY", is_claw, 0.40), n.math("MULTIPLY", is_tongue, 0.26)),
        clamp=True,
    )
    n.link(rough, bsdf.inputs["Roughness"])
    bsdf.inputs["Metallic"].default_value = 0.0

    bump_h = n.math(
        "ADD",
        n.math("MULTIPLY", n.math("MAXIMUM", is_spike, is_claw), flutes.outputs["Fac"]),
        n.math("MULTIPLY", is_tongue, n.math("MULTIPLY", papillae.outputs["Fac"], 0.42)),
    )
    bump = n.new("ShaderNodeBump")
    bump.inputs["Strength"].default_value = 0.44
    bump.inputs["Distance"].default_value = 0.0025 * sc
    n.link(bump_h, bump.inputs["Height"])
    n.link(bump.outputs["Normal"], bsdf.inputs["Normal"])
    return mat


def tag_accessories_kind(acc_obj):
    """Transfer face `cr_acc_kind` (`1=spike, 2=claw, 3=tongue`) onto `CR_AccKind` color attribute."""
    mesh = acc_obj.data
    bm = bmesh.new()
    bm.from_mesh(mesh)
    kl = bm.faces.layers.int.get("cr_acc_kind")
    col = bm.loops.layers.color.get("CR_AccKind") or bm.loops.layers.color.new("CR_AccKind")
    for f in bm.faces:
        k = f[kl] if kl is not None else 1
        val = (1.0, 0.0, 0.0, 1.0) if k == 1 else ((0.0, 1.0, 0.0, 1.0) if k == 2 else (0.0, 0.0, 1.0, 1.0))
        for lp in f.loops:
            lp[col] = val
    bm.to_mesh(mesh)
    bm.free()
    mesh.update()


def build_eye_material(appearance, size=512):
    """Build wet horizontal-oval herbivore eye material for Ankylosaurus (`Material #2`)."""
    return bio.build_eye_material(
        appearance,
        name="Ankylosaurus_Eye",
        size=size,
        pupil_shape="oval",
        pupil_rx=0.145,
        pupil_ry=0.100,
        iris_r=0.315,
        cornea_rough=0.088,
        warm_tint=(1.02, 0.94, 0.82),
    )
