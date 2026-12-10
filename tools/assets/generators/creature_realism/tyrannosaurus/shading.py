"""Multi-zone Raptor-grade biological PBR shader for Creature Realism Tyrannosaurus rex.

Uses semantic vertex-color layers (`CR_Zones` & `CR_Detail`) baked from `cr_region` plus
the shared `skin_biology` library to deliver true AAA hyperrealistic tyrant skin:
  1. Keratinized rugose nasal bridge & twin lacrimal brow bosses (`weathered_scale_rim`
     with dry bone-umber keratin crests, roughness `0.48..0.64`)
  2. Pebbled tyrannosaur micro-scales across flanks & thighs + larger irregular dorsal
     feature-scale clusters & swept armor scales (`shingled_dorsal_scales` + `voronoi_scales`)
  3. Scale-fragmented dark apex tiger dorsal cross-striping + warm ochre-amber facial/brow
     accent markings that break crisply along individual scale grooves!
  4. Ribbed transverse throat & gastralia belly scute bands (`ventral_scute_bands`)
  5. Transverse avian/reptilian metatarsus & toe scutes + dusty foot pads
  6. Wet burgundy-crimson oral mucosa (`roughness = 0.34`, strictly inside mouth!)
  7. 512 px wet golden-amber binocular vertical-slit predator eyes (`Tyrannosaurus_Eye`)
"""

from math import exp

import bmesh
import bpy
import numpy as np

from generators.creature_realism import skin_biology as bio
from generators.creature_realism.herbivores.cage_ops import (
    EYELID_NOSTRIL_REGIONS,
    ORAL_REGIONS,
    REGION_HEAD,
    REGION_HIND_FOOT_L,
    REGION_HIND_FOOT_R,
    REGION_HORN_BASE,
    REGION_JAW,
)
from generators.sculpt.bake import Nodes, color as _color


def tag_highpoly_zones(hp_obj, lm):
    """Write `CR_Zones` (`R=oral, G=eye, B=foot, A=joints`) & `CR_Detail` (`R=brow_crest, G=nasal, B=0, A=head`)."""
    mesh = hp_obj.data
    bm = bmesh.new()
    bm.from_mesh(mesh)
    reg_layer = bm.faces.layers.int.get("cr_region")
    z_layer = bm.loops.layers.color.get("CR_Zones") or bm.loops.layers.color.new("CR_Zones")
    d_layer = bm.loops.layers.color.get("CR_Detail") or bm.loops.layers.color.new("CR_Detail")

    bones = lm["bones"]
    sc = lm["scale"]
    sb = lm["skull_base"]
    fwd = lm["head_fwd"]
    up = lm["head_up"]
    hl = lm["head_len"]
    hw = lm["head_width"]
    hd = lm["head_depth"]

    n_verts = len(bm.verts)
    zr = np.zeros(n_verts, dtype=np.float64)
    zg = np.zeros(n_verts, dtype=np.float64)
    zb = np.zeros(n_verts, dtype=np.float64)
    za = np.zeros(n_verts, dtype=np.float64)
    dr = np.zeros(n_verts, dtype=np.float64)
    dg = np.zeros(n_verts, dtype=np.float64)
    da = np.zeros(n_verts, dtype=np.float64)
    vcnt = np.zeros(n_verts, dtype=np.float64)

    foot_ids = {REGION_HIND_FOOT_L, REGION_HIND_FOOT_R}
    head_ids = {REGION_HEAD, REGION_JAW, *EYELID_NOSTRIL_REGIONS, REGION_HORN_BASE}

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
            if rid == REGION_HORN_BASE:
                dr[idx] += 1.0
            if rid in head_ids:
                da[idx] += 1.0
            vcnt[idx] += 1.0

    inv_c = np.where(vcnt > 0.0, 1.0 / np.maximum(vcnt, 1.0), 0.0)
    for arr in (zg, zb, dr, da):
        arr *= inv_c

    # Tag rugose keratinized nasal bridge crest along dorsal snout top (`dg`)
    for v in bm.verts:
        if da[v.index] > 0.25 and zr[v.index] < 0.2:
            rel = v.co - sb
            al = float(rel.dot(fwd)) / max(hl, 1e-4)
            uf = float(rel.dot(up)) / max(hd, 1e-4)
            if 0.34 <= al <= 0.90 and uf > 0.22 and abs(v.co.x) < 0.24 * hw:
                dg[v.index] = max(dg[v.index], min(1.0, (uf - 0.22) / 0.14))

    # Joint crease zones tucked inside throat, groin, knee pit, ankle & armpits
    n_mid = 0.5 * (bones["neck_01"][1] + bones["neck_02"][1])
    joints = [(n_mid.x, n_mid.y, n_mid.z - 0.24 * sc, 0.52 * sc)]
    for suf, sgn in (("l", 1.0), ("r", -1.0)):
        th = bones[f"thigh_{suf}"][0]
        kn = bones[f"shin_{suf}"][0]
        ak = bones[f"foot_{suf}"][0]
        ar = bones[f"arm_{suf}"][0]
        joints.extend([
            (th.x - sgn * 0.18 * sc, th.y - 0.28 * sc, th.z - 0.42 * sc, 0.36 * sc),
            (kn.x, kn.y + 0.12 * sc, kn.z, 0.28 * sc),
            (ak.x, ak.y, ak.z, 0.22 * sc),
            (ar.x - sgn * 0.10 * sc, ar.y, ar.z, 0.20 * sc),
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

    zg = _feather(zg, 6)
    zb = _feather(zb, 6)
    dr = _feather(dr, 4)
    dg = _feather(dg, 4)
    da = _feather(da, 5)

    for f in bm.faces:
        for lp in f.loops:
            idx = lp.vert.index
            lp[z_layer] = (float(zr[idx]), float(zg[idx]), float(zb[idx]), float(za[idx]))
            lp[d_layer] = (float(dr[idx]), float(dg[idx]), 0.0, float(da[idx]))

    bm.to_mesh(mesh)
    bm.free()
    mesh.update()


def _cal_color(appearance, key, sat_pull=0.14):
    rec = _color(appearance, key)
    lum = 0.2126 * rec[0] + 0.7152 * rec[1] + 0.0722 * rec[2]
    out = []
    for c in rec[:3]:
        v = c * (1.0 - sat_pull) + lum * sat_pull
        out.append(max(0.008, min(0.92, v)))
    return tuple(out) + (1.0,)


def skin_material(appearance, lm, seed=4201):
    """Multi-zone Raptor-grade biological shader for Tyrannosaurus rex (13.13 m boss & 7.40 m mount)."""
    mat = bpy.data.materials.new("Tyrannosaurus_CR_HP_Skin")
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
    oral_mask = n.ramp(z_rgb.outputs["Red"], 0.18, 0.62)
    eye_mask = n.ramp(z_rgb.outputs["Green"], 0.14, 0.68)
    foot_mask = n.ramp(z_rgb.outputs["Blue"], 0.14, 0.68)
    joint_mask = n.ramp(zones.outputs["Alpha"], 0.18, 0.85)

    detail = n.new("ShaderNodeAttribute", _attribute_name="CR_Detail")
    d_rgb = n.new("ShaderNodeSeparateColor")
    n.link(detail.outputs["Color"], d_rgb.inputs["Color"])
    brow_mask = n.ramp(d_rgb.outputs["Red"], 0.16, 0.72)
    nasal_mask = n.ramp(d_rgb.outputs["Green"], 0.16, 0.72)
    crest_mask = n.math("MAXIMUM", brow_mask, nasal_mask)
    head_mask = n.ramp(detail.outputs["Alpha"], 0.16, 0.70)

    # Normalize biological scale frequency cleanly by `sc = length_m / 13.13`
    # (`inv_sc = 0.25 / sc` maps a 13.13 m T-Rex or 7.40 m mount into Raptor-grade ~3.2 m scale space!)
    sc = max(lm["scale"], 1e-4)
    inv_sc = 0.25 / sc
    shift = (seed % 997) * 0.017
    off = (shift, shift * 0.61, shift * 0.37)

    wcoords = bio.organic_warp(n, coords, scale=8.8 * inv_sc, amp=0.015 / inv_sc, detail=3.0)

    bones = lm["bones"]
    hip_z = bones["pelvis"][0].z
    knee_z = bones["shin_l"][0].z
    sh_y = bones["spine_03"][1].y
    n2_y = bones["neck_02"][1].y
    lip_z = lm["mouth_corner"].z

    dorsal_z_gate = n.math("MAXIMUM", head_mask, n.ramp(z, knee_z + 0.18 * sc, hip_z - 0.25 * sc))
    dorsal = n.math("MULTIPLY", n.ramp(nz, 0.08, 0.72), dorsal_z_gate)
    ventral = n.ramp(nz, -0.10, -0.72)
    neck_zone = n.math(
        "MULTIPLY",
        n.ramp(y, n2_y - 0.18 * sc, n2_y + 0.35 * sc),
        n.ramp(y, sh_y + 0.35 * sc, sh_y - 0.38 * sc),
    )
    nape = n.math("MULTIPLY", neck_zone, n.ramp(ny, 0.08, 0.68))
    throat = n.math("MULTIPLY", neck_zone, n.ramp(ny, -0.10, -0.72))
    belly_zone = n.math("MULTIPLY", ventral, n.math("SUBTRACT", 1.0, head_mask))
    throat_zone = n.math("MAXIMUM", belly_zone, throat)
    dors_armor = n.math("MAXIMUM", nape, n.math("MULTIPLY", dorsal, n.ramp(z, hip_z - 0.12 * sc, hip_z + 0.35 * sc)))

    # --- 1. TYRANNOSAUR BIOLOGICAL SCALE & TISSUE GENERATORS ---
    snout_m = n.math("MULTIPLY", head_mask, n.ramp(y, lm["skull_base"].y - 0.35 * sc, lm["skull_base"].y - 0.90 * sc))
    cheek_dome, cheek_grv, cheek_id = bio.voronoi_scales(
        n, bio.vec_scale(n, wcoords, 1.0, 0.78, 1.06, off), scale=76.0 * inv_sc, rand=0.78
    )
    snout_dome, snout_grv, snout_id = bio.voronoi_scales(
        n, bio.vec_scale(n, wcoords, 1.0, 0.85, 1.08, off), scale=125.0 * inv_sc, rand=0.80
    )
    face_dome = bio.lerp_f(n, snout_m, cheek_dome, snout_dome)
    face_grv = bio.lerp_f(n, snout_m, cheek_grv, snout_grv)
    face_id = n.mix(snout_m, cheek_id, snout_id)

    # Coarse keratinized nasal bridge & lacrimal brow plates
    crest_dome, crest_grv, crest_id = bio.voronoi_scales(
        n, bio.vec_scale(n, wcoords, 1.08, 0.66, 1.0, off), scale=54.0 * inv_sc, rand=0.72, groove_hi=0.18
    )

    # Swept shingled dorsal armor + fine pebbled tyrannosaur flank micro-scales + scattered feature tubercles
    dors_dome, dors_grv, dors_id = bio.shingled_dorsal_scales(
        n, wcoords, off, scale=82.0 * inv_sc, saw_scale=16.0 * inv_sc, aniso=(1.25, 0.56, 0.90), rand=0.76
    )
    flank_dome, flank_grv, flank_id = bio.voronoi_scales(
        n, bio.vec_scale(n, wcoords, 1.0, 0.78, 1.06, off), scale=108.0 * inv_sc, rand=0.86
    )
    osteo_vor = n.new("ShaderNodeTexVoronoi", _feature="F1", _voronoi_dimensions="3D")
    osteo_vor.inputs["Scale"].default_value = 24.0 * inv_sc
    osteo_vor.inputs["Randomness"].default_value = 0.88
    n.link(bio.vec_scale(n, wcoords, 1.12, 0.74, 1.0, off), osteo_vor.inputs["Vector"])
    osteo_cap = n.ramp(osteo_vor.outputs["Distance"], 0.22, 0.04)

    # Ribbed transverse throat & gastralia belly reptile scute bands
    belly_dome, belly_grv, _ = bio.ventral_scute_bands(
        n, x, y, z, wcoords, off, band_scale=20.0 * inv_sc, seg_scale=66.0 * inv_sc, z_tilt=-0.72
    )
    # Fine wrinkled joint & eyelid skin
    joint_h, fine_grv, _ = bio.joint_wrinkles(
        n, coords, wcoords, off, fine_scale=240.0 * inv_sc, crease_scale=42.0 * inv_sc
    )

    # Avian/reptilian transverse metatarsus & toe scutes!
    toe_scute = n.new("ShaderNodeTexWave", _wave_type="BANDS", _bands_direction="Y", Scale=30.0 * inv_sc, Distortion=1.1)
    n.link(bio.vec_scale(n, coords, 0.16, 1.0, 0.20, off), toe_scute.inputs["Vector"])
    meta_scute = n.new("ShaderNodeTexWave", _wave_type="BANDS", _bands_direction="Z", Scale=26.0 * inv_sc, Distortion=1.0)
    n.link(bio.vec_scale(n, coords, 0.16, 0.24, 1.0, off), meta_scute.inputs["Vector"])
    on_toes = n.math("MULTIPLY", foot_mask, n.math("MULTIPLY", n.ramp(z, 0.34 * sc, 0.15 * sc), n.ramp(nz, 0.20, 0.72)))
    on_meta = n.math(
        "MULTIPLY",
        n.math("MULTIPLY", n.ramp(z, 0.22 * sc, 0.38 * sc), n.ramp(z, 1.08 * sc, 0.82 * sc)),
        n.ramp(ny, -0.10, -0.68),
    )
    toe_band_h = n.math("POWER", n.ramp(toe_scute.outputs["Fac"], 0.08, 0.72), 0.50)
    meta_band_h = n.math("POWER", n.ramp(meta_scute.outputs["Fac"], 0.08, 0.72), 0.50)

    # --- 2. BLEND SCALE HEIGHT & GROOVE ---
    h = flank_dome
    grv = flank_grv
    osteo_zone = n.math("MULTIPLY", osteo_cap, n.math("MULTIPLY", n.ramp(nz, -0.05, 0.52), n.math("SUBTRACT", 1.0, head_mask)))
    h = n.math("ADD", h, n.math("MULTIPLY", osteo_zone, 0.26))
    h = bio.lerp_f(n, head_mask, h, face_dome)
    grv = bio.lerp_f(n, head_mask, grv, face_grv)
    h = bio.lerp_f(n, crest_mask, h, crest_dome)
    grv = bio.lerp_f(n, crest_mask, grv, crest_grv)
    h = bio.lerp_f(n, dors_armor, h, dors_dome)
    grv = bio.lerp_f(n, dors_armor, grv, dors_grv)
    h = bio.lerp_f(n, throat_zone, h, belly_dome)
    grv = bio.lerp_f(n, throat_zone, grv, belly_grv)
    h = bio.lerp_f(n, on_meta, h, meta_band_h)
    grv = bio.lerp_f(n, on_meta, grv, n.ramp(meta_scute.outputs["Fac"], 0.03, 0.25))
    h = bio.lerp_f(n, on_toes, h, toe_band_h)
    grv = bio.lerp_f(n, on_toes, grv, n.ramp(toe_scute.outputs["Fac"], 0.03, 0.25))
    h = bio.lerp_f(n, n.math("MAXIMUM", joint_mask, eye_mask), h, joint_h)
    grv = bio.lerp_f(n, n.math("MAXIMUM", joint_mask, eye_mask), grv, fine_grv)
    h = bio.micro_pores(n, coords, h, inv_sc=inv_sc, scale=320.0, weight=0.078)

    oral_n = n.new("ShaderNodeTexNoise", Scale=44.0 * inv_sc, Detail=3.5)
    n.link(coords, oral_n.inputs["Vector"])
    h = bio.lerp_f(n, oral_mask, h, n.math("MULTIPLY", oral_n.outputs["Fac"], 0.34))

    # --- 3. SCALE-FRAGMENTED APEX TYRANT PIGMENTATION ---
    # Deepen primal tyrant dorsal/flank pigments slightly so the apex predator reads rich and fierce!
    c_dorsal = tuple(v * 0.72 for v in _cal_color(appearance, "dorsal", sat_pull=0.12)[:3]) + (1.0,)
    c_flank = tuple(v * 0.76 for v in _cal_color(appearance, "flank", sat_pull=0.14)[:3]) + (1.0,)
    c_belly = tuple(v * 0.80 for v in _cal_color(appearance, "belly", sat_pull=0.18)[:3]) + (1.0,)
    c_taupe = tuple(0.62 * b + 0.38 * f for b, f in zip(c_belly[:3], c_flank[:3])) + (1.0,)
    c_pattern = tuple(v * 0.65 for v in _cal_color(appearance, "pattern", sat_pull=0.08)[:3]) + (1.0,)
    c_accent = _cal_color(appearance, "accent", sat_pull=0.14)
    c_crest = (0.062, 0.054, 0.042, 1.0)
    c_crest_rim = (0.24, 0.20, 0.14, 1.0)

    scale_id = n.mix(head_mask, flank_id, face_id)
    scale_id = n.mix(dors_armor, scale_id, dors_id)
    scale_id = n.mix(crest_mask, scale_id, crest_id)
    id_sep = n.new("ShaderNodeSeparateColor")
    n.link(scale_id, id_sep.inputs["Color"])
    per_scale = id_sep.outputs["Red"]

    tail_y0 = bones["tail_01"][1].y
    tail_y1 = bones["tail_03"][1].y
    island = bio.scale_fragmented_islands(
        n, coords, wcoords, y, head_mask, per_scale,
        inv_sc=inv_sc, body_scale=4.8, face_scale=28.0, band_scale=3.3,
        tail_y0=tail_y0, tail_y1=tail_y1, tilt_z=-0.42, frag_amp=0.088, lo=0.46, hi=0.60,
    )
    base = n.mix(island, c_dorsal, c_flank)

    # Dark tiger dorsal striping across neck, spine, hips & upper thighs
    pat_str = float(appearance.get("pattern_strength", 0.78))
    acc_str = float(appearance.get("accent_strength", 0.55))
    above_belly = n.ramp(nz, -0.18, 0.36)
    # Use denser, less meandering bars for patterned coats without changing the scale grain.
    band_style = float(appearance["pattern_style"])
    band_w = n.new("ShaderNodeTexWave", _wave_type="BANDS", _bands_direction="Y",
                   Scale=(3.0 + 0.33 * band_style) * inv_sc, Distortion=4.2 - 0.62 * band_style, Detail=2.6)
    n.link(bio.vec_scale(n, wcoords, 0.85, 1.0, 0.72, off), band_w.inputs["Vector"])
    band_thr = n.math("MULTIPLY_ADD", per_scale, 0.085, band_w.outputs["Fac"])
    band_m = n.math("MULTIPLY", n.ramp(band_thr, 0.46, 0.74), n.math("MULTIPLY", pat_str * 0.80, above_belly))
    base = n.mix(band_m, base, c_pattern)

    # Warm ochre-amber lacrimal brow & upper flank accents broken along scale edges
    brow_zone = n.math("MULTIPLY", head_mask, n.ramp(z, lip_z + 0.16 * sc, lip_z + 0.52 * sc))
    acc_mask = n.math("MAXIMUM", n.math("MULTIPLY", brow_zone, 0.56), n.math("MULTIPLY", osteo_zone, 0.34))
    base = n.mix(n.math("MULTIPLY", acc_mask, acc_str * 0.62), base, c_accent)

    # Countershading: scale-feathered lower flank, gastralia belly, lower jaw & throat
    z_jit = n.math("MULTIPLY_ADD", per_scale, 0.14 * sc, z)
    low_flank = n.math("MULTIPLY", n.ramp(z_jit, hip_z - 0.58 * sc, knee_z + 0.32 * sc), n.math("SUBTRACT", 1.0, head_mask))
    shank = n.ramp(z_jit, knee_z + 0.22 * sc, knee_z - 0.36 * sc)
    taupe_mask = n.math("MAXIMUM", n.math("MAXIMUM", n.math("MULTIPLY", low_flank, 0.72), belly_zone), n.math("MULTIPLY", shank, 0.58))
    base = n.mix(taupe_mask, base, c_taupe)
    cheek_low = n.math("MULTIPLY", head_mask, n.ramp(z, lip_z + 0.14 * sc, lip_z - 0.12 * sc))
    base = n.mix(n.math("MAXIMUM", n.math("MULTIPLY", cheek_low, 0.78), n.math("MULTIPLY", throat, 0.72)), base, c_belly)

    # Keratinized dark nasal crest & lacrimal brow bosses + weathered dry-keratin scale rims!
    base = n.mix(n.math("MULTIPLY", crest_mask, 0.82), base, c_crest)
    base = bio.weathered_scale_rim(n, grv, n.math("MAXIMUM", dors_armor, crest_mask), base, c_crest_rim, strength=0.40)

    # Ground dust patina on feet
    dust = n.math("MULTIPLY", foot_mask, n.ramp(z, 0.52 * sc, 0.05 * sc))
    base = n.mix(n.math("MULTIPLY", dust, 0.28), base, (0.22, 0.18, 0.13, 1.0))

    # Inter-scale mortar crevices, eyelid shadow, and ±21% per-scale luminance life!
    base = bio.apply_crevice_and_scale_variation(
        n, base, grv, per_scale, eye_mask, crevice_strength=0.42, eye_strength=0.52
    )

    # Wet crimson-burgundy oral mucosa strictly inside mouth
    c_oral = (0.19, 0.040, 0.042, 1.0)
    base = n.mix(oral_mask, base, c_oral)
    n.link(base, bsdf.inputs["Base Color"])

    # --- 4. BIOLOGICAL ROUGHNESS & TACTILE BUMP ---
    skin_r = n.math("MULTIPLY_ADD", h, -0.14, 0.68)
    skin_r = n.math("MULTIPLY_ADD", grv, -0.06, skin_r)
    skin_r = bio.lerp_f(n, crest_mask, skin_r, 0.48)
    skin_r = bio.lerp_f(n, foot_mask, skin_r, 0.78)
    skin_r = bio.lerp_f(n, oral_mask, skin_r, 0.34)
    n.link(n.math("MINIMUM", 0.90, n.math("MAXIMUM", 0.26, skin_r)), bsdf.inputs["Roughness"])
    bsdf.inputs["Metallic"].default_value = 0.0

    bump = n.new("ShaderNodeBump")
    bump.inputs["Strength"].default_value = 0.72
    bump.inputs["Distance"].default_value = 0.012 * sc
    n.link(h, bump.inputs["Height"])
    n.link(bump.outputs["Normal"], bsdf.inputs["Normal"])
    return mat


def build_eye_material(appearance, size=512):
    """Build wet golden-amber binocular vertical-slit predator eye (`Tyrannosaurus_Eye`)."""
    return bio.build_eye_material(
        appearance,
        name="Tyrannosaurus_Eye",
        size=size,
        pupil_shape="slit",
        slit_len=0.235,
        slit_w_max=0.042,
        cornea_rough=0.075,
        warm_tint=(1.04, 0.92, 0.72),
    )
