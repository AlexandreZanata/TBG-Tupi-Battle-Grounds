"""Multi-zone biological PBR shader for Creature Realism Carnotaurus (CR04).

Uses semantic vertex-color layers (`CR_Zones` & `CR_Detail`) baked from `cr_region` plus
the shared Raptor-grade `skin_biology` library to deliver hyperrealistic abelisaurid skin
across all 3 variants (`carnotaurus_forest`, `carnotaurus_crimson`, `carnotaurus_obsidian`)
sharing 100% identical geometry, UVs, rig & animations:
  1. Rugose snout & cheek facial armor pebbles
  2. Rugose mineralized bony horn collars (`REGION_HORN_BASE`) grading smoothly into
     longitudinally fluted keratin bull horns (`REGION_HORN`, roughness 0.64 -> 0.34!)
  3. Swept shingled dorsal & nape armor with weathered dry-keratin rims
  4. Iconic *Carnotaurus* pebbled flank hide + conical osteoderm feature-scale bosses
  5. Crisp ribbed transverse ventral throat & belly reptile scute bands
  6. Transverse avian/reptilian metatarsus & toe scutes + dusty soles
  7. Wet burgundy-rose oral mucosa (`roughness = 0.34`, strictly inside mouth!)
  8. 512 px wet vertical-slit predator eyes (`Carnotaurus_Eye`, Material #2)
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
    REGION_HORN,
    REGION_HORN_BASE,
    REGION_JAW,
)
from generators.creature_realism.triceratops.shading import _compute_horn_t
from generators.sculpt.bake import Nodes, color as _color, linear as _linear


def tag_highpoly_zones(hp_obj, lm):
    """Write `CR_Zones` (`R=oral, G=eye, B=foot, A=joints`) & `CR_Detail` (`R=horn, G=collar, B=horn_t, A=head`)."""
    mesh = hp_obj.data
    bm = bmesh.new()
    bm.from_mesh(mesh)
    reg_layer = bm.faces.layers.int.get("cr_region")
    z_layer = bm.loops.layers.color.get("CR_Zones") or bm.loops.layers.color.new("CR_Zones")
    d_layer = bm.loops.layers.color.get("CR_Detail") or bm.loops.layers.color.new("CR_Detail")

    bones = lm["bones"]
    sc = lm["scale"]
    n_verts = len(bm.verts)
    pts = np.empty((n_verts, 3), dtype=np.float64)
    for i, v in enumerate(bm.verts):
        pts[i] = (v.co.x, v.co.y, v.co.z)

    zr = np.zeros(n_verts, dtype=np.float64)
    zg = np.zeros(n_verts, dtype=np.float64)
    zb = np.zeros(n_verts, dtype=np.float64)
    za = np.zeros(n_verts, dtype=np.float64)
    dr = np.zeros(n_verts, dtype=np.float64)
    dg = np.zeros(n_verts, dtype=np.float64)
    da = np.zeros(n_verts, dtype=np.float64)
    vcnt = np.zeros(n_verts, dtype=np.float64)

    foot_ids = {REGION_HIND_FOOT_L, REGION_HIND_FOOT_R}
    head_ids = {REGION_HEAD, REGION_JAW, *EYELID_NOSTRIL_REGIONS, REGION_HORN, REGION_HORN_BASE}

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
                dr[idx] += 1.0
            if rid == REGION_HORN_BASE:
                dg[idx] += 1.0
            if rid in head_ids:
                da[idx] += 1.0
            vcnt[idx] += 1.0

    inv_c = np.where(vcnt > 0.0, 1.0 / np.maximum(vcnt, 1.0), 0.0)
    for arr in (zg, zb, dr, dg, da):
        arr *= inv_c

    db = _compute_horn_t(pts, (lm["horn_l_stations"], lm["horn_r_stations"]))

    # Joint crease zones tucked inside throat, groin, knee pit & ankle (never blurring outer thigh/shoulder!)
    n_mid = 0.5 * (bones["neck_01"][1] + bones["spine_02"][1])
    joints = [(n_mid.x, n_mid.y - 0.04 * sc, n_mid.z - 0.06 * sc, 0.17 * sc)]
    for suf, sgn in (("l", 1.0), ("r", -1.0)):
        th = bones[f"thigh_{suf}"][0]
        kn = bones[f"shin_{suf}"][0]
        ak = bones[f"foot_{suf}"][0]
        ar = bones[f"arm_{suf}"][0]
        joints.extend([
            (th.x - sgn * 0.05 * sc, th.y - 0.10 * sc, th.z - 0.14 * sc, 0.12 * sc),
            (kn.x, kn.y + 0.04 * sc, kn.z, 0.09 * sc),
            (ak.x, ak.y, ak.z, 0.08 * sc),
            (ar.x - sgn * 0.03 * sc, ar.y, ar.z, 0.07 * sc),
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
    dr = _feather(dr, 3)
    dg = _feather(dg, 4)
    da = _feather(da, 5)

    for f in bm.faces:
        for lp in f.loops:
            idx = lp.vert.index
            lp[z_layer] = (float(zr[idx]), float(zg[idx]), float(zb[idx]), float(za[idx]))
            lp[d_layer] = (float(dr[idx]), float(dg[idx]), float(db[idx]), float(da[idx]))

    bm.to_mesh(mesh)
    bm.free()
    mesh.update()


def _cal_color(appearance, key, sat_pull=0.14, dark_lift=0.0):
    """Calibrate recipe sRGB colors into grounded natural AAA linear pigments (never neon!)."""
    rec = _color(appearance, key)
    lum = 0.2126 * rec[0] + 0.7152 * rec[1] + 0.0722 * rec[2]
    out = []
    for c in rec[:3]:
        v = c * (1.0 - sat_pull) + lum * sat_pull + dark_lift
        out.append(max(0.008, min(0.92, v)))
    return tuple(out) + (1.0,)


def skin_material(appearance, lm, seed=3102):
    """Multi-zone biological Carnotaurus shader calibrated for forest, crimson & obsidian variants."""
    mat = bpy.data.materials.new("Carnotaurus_CR_HP_Skin")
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
    horn_mask = n.ramp(d_rgb.outputs["Red"], 0.18, 0.72)
    collar_mask = n.ramp(d_rgb.outputs["Green"], 0.16, 0.68)
    horn_t = d_rgb.outputs["Blue"]
    head_mask = n.ramp(detail.outputs["Alpha"], 0.15, 0.68)

    sc = lm["scale"]
    inv_sc = 1.0 / max(sc, 0.5)
    shift = (seed % 997) * 0.017
    off = (shift, shift * 0.61, shift * 0.37)
    ax = n.math("ABSOLUTE", x)

    wcoords = bio.organic_warp(n, coords, scale=8.8 * inv_sc, amp=0.015 * sc, detail=3.0)

    bones = lm["bones"]
    hip_z = bones["pelvis"][0].z
    knee_z = bones["shin_l"][0].z
    sh_y = bones["spine_02"][1].y
    n2_y = bones["neck_02"][1].y
    lip_z = lm["mouth_corner"].z

    dorsal_z_gate = n.math("MAXIMUM", head_mask, n.ramp(z, knee_z + 0.08 * sc, hip_z - 0.10 * sc))
    dorsal = n.math("MULTIPLY", n.ramp(nz, 0.06, 0.72), dorsal_z_gate)
    ventral = n.ramp(nz, -0.10, -0.72)
    neck_zone = n.math("MULTIPLY", n.ramp(y, n2_y - 0.06 * sc, n2_y + 0.12 * sc), n.ramp(y, sh_y + 0.12 * sc, sh_y - 0.14 * sc))
    nape = n.math("MULTIPLY", neck_zone, n.ramp(ny, 0.08, 0.68))
    throat = n.math("MULTIPLY", neck_zone, n.ramp(ny, -0.10, -0.72))
    belly_zone = n.math("MULTIPLY", ventral, n.math("SUBTRACT", 1.0, head_mask))
    throat_zone = n.math("MAXIMUM", belly_zone, throat)
    crest_armor = n.math("MAXIMUM", nape, n.math("MULTIPLY", dorsal, n.ramp(z, hip_z - 0.04 * sc, hip_z + 0.16 * sc)))

    # --- 7 ABELISAURID BIOLOGICAL SCALE & TISSUE GENERATORS ---
    snout_m = n.math("MULTIPLY", head_mask, n.ramp(y, lm["skull_base"].y - 0.14 * sc, lm["skull_base"].y - 0.34 * sc))
    cheek_dome, cheek_grv, cheek_id = bio.voronoi_scales(
        n, bio.vec_scale(n, wcoords, 1.0, 0.76, 1.08, off), scale=72.0 * inv_sc, rand=0.76
    )
    snout_dome, snout_grv, snout_id = bio.voronoi_scales(
        n, bio.vec_scale(n, wcoords, 1.0, 0.86, 1.10, off), scale=138.0 * inv_sc, rand=0.80
    )
    face_dome = bio.lerp_f(n, snout_m, cheek_dome, snout_dome)
    face_grv = bio.lerp_f(n, snout_m, cheek_grv, snout_grv)
    face_id = n.mix(snout_m, cheek_id, snout_id)

    # Swept shingled dorsal armor + pebbled flank hide + scattered abelisaurid feature osteoderms!
    dors_dome, dors_grv, dors_id = bio.shingled_dorsal_scales(
        n, wcoords, off, scale=74.0 * inv_sc, saw_scale=15.5 * inv_sc, aniso=(1.30, 0.52, 0.88), rand=0.75
    )
    flank_dome, flank_grv, flank_id = bio.voronoi_scales(
        n, bio.vec_scale(n, wcoords, 1.0, 0.74, 1.08, off), scale=90.0 * inv_sc, rand=0.86
    )
    osteo_vor = n.new("ShaderNodeTexVoronoi", _feature="F1", _voronoi_dimensions="3D")
    osteo_vor.inputs["Scale"].default_value = 21.0 * inv_sc
    osteo_vor.inputs["Randomness"].default_value = 0.86
    n.link(bio.vec_scale(n, wcoords, 1.15, 0.72, 1.0, off), osteo_vor.inputs["Vector"])
    osteo_cap = n.ramp(osteo_vor.outputs["Distance"], 0.24, 0.04)

    # Crisp ribbed transverse throat & belly reptile scute bands (Raptor signature!)
    belly_dome, belly_grv, _ = bio.ventral_scute_bands(
        n, x, y, z, wcoords, off, band_scale=20.0 * inv_sc, seg_scale=66.0 * inv_sc, z_tilt=-0.76
    )

    # Ultra-fine wrinkled joint & eyelid skin
    joint_h, fine_grv, _ = bio.joint_wrinkles(
        n, coords, wcoords, off, fine_scale=245.0 * inv_sc, crease_scale=44.0 * inv_sc
    )

    # Avian/reptilian transverse metatarsus & toe scutes!
    toe_scute = n.new("ShaderNodeTexWave", _wave_type="BANDS", _bands_direction="Y", Scale=30.0 * inv_sc, Distortion=1.1)
    n.link(bio.vec_scale(n, coords, 0.16, 1.0, 0.20, off), toe_scute.inputs["Vector"])
    meta_scute = n.new("ShaderNodeTexWave", _wave_type="BANDS", _bands_direction="Z", Scale=26.0 * inv_sc, Distortion=1.0)
    n.link(bio.vec_scale(n, coords, 0.16, 0.24, 1.0, off), meta_scute.inputs["Vector"])
    on_toes = n.math("MULTIPLY", foot_mask, n.math("MULTIPLY", n.ramp(z, 0.11 * sc, 0.05 * sc), n.ramp(nz, 0.20, 0.72)))
    on_meta = n.math("MULTIPLY", n.math("MULTIPLY", n.ramp(z, 0.07 * sc, 0.13 * sc), n.ramp(z, 0.40 * sc, 0.30 * sc)), n.ramp(ny, -0.10, -0.68))
    toe_band_h = n.math("POWER", n.ramp(toe_scute.outputs["Fac"], 0.08, 0.72), 0.50)
    meta_band_h = n.math("POWER", n.ramp(meta_scute.outputs["Fac"], 0.08, 0.72), 0.50)

    # Fluted keratin brow horns + rugose bony base collar!
    horn_striae = n.new("ShaderNodeTexNoise", Scale=64.0 * inv_sc, Detail=5.5, Roughness=0.58)
    n.link(bio.vec_scale(n, coords, 1.8, 1.6, 0.50, off), horn_striae.inputs["Vector"])
    bone_rug = n.new("ShaderNodeTexNoise", Scale=86.0 * inv_sc, Detail=6.0, Roughness=0.68)
    n.link(coords, bone_rug.inputs["Vector"])

    # --- BLEND SCALE HEIGHT & GROOVE ---
    h = flank_dome
    grv = flank_grv
    osteo_zone = n.math("MULTIPLY", osteo_cap, n.math("MULTIPLY", n.ramp(nz, -0.12, 0.48), n.math("SUBTRACT", 1.0, head_mask)))
    h = n.math("ADD", h, n.math("MULTIPLY", osteo_zone, 0.32))
    h = bio.lerp_f(n, head_mask, h, face_dome)
    grv = bio.lerp_f(n, head_mask, grv, face_grv)
    h = bio.lerp_f(n, crest_armor, h, dors_dome)
    grv = bio.lerp_f(n, crest_armor, grv, dors_grv)
    h = bio.lerp_f(n, throat_zone, h, belly_dome)
    grv = bio.lerp_f(n, throat_zone, grv, belly_grv)
    h = bio.lerp_f(n, on_meta, h, meta_band_h)
    grv = bio.lerp_f(n, on_meta, grv, n.ramp(meta_scute.outputs["Fac"], 0.03, 0.25))
    h = bio.lerp_f(n, on_toes, h, toe_band_h)
    grv = bio.lerp_f(n, on_toes, grv, n.ramp(toe_scute.outputs["Fac"], 0.03, 0.25))
    h = bio.lerp_f(n, n.math("MAXIMUM", joint_mask, eye_mask), h, joint_h)
    grv = bio.lerp_f(n, n.math("MAXIMUM", joint_mask, eye_mask), grv, fine_grv)
    h = bio.micro_pores(n, coords, h, inv_sc=inv_sc, scale=320.0, weight=0.075)
    # Rugose horn base collar & fluted keratin bull horn!
    h = bio.lerp_f(n, collar_mask, h, bone_rug.outputs["Fac"])
    grv = bio.lerp_f(n, collar_mask, grv, 0.85)
    horn_smooth = n.ramp(horn_t, 0.90, 0.22)
    h = bio.lerp_f(n, horn_mask, h, n.math("MULTIPLY", horn_striae.outputs["Fac"], n.math("MULTIPLY_ADD", horn_smooth, 0.55, 0.22)))
    grv = bio.lerp_f(n, horn_mask, grv, 0.92)
    # Oral mucosa (strictly inside mouth!)
    oral_n = n.new("ShaderNodeTexNoise", Scale=44.0 * inv_sc, Detail=3.5)
    n.link(coords, oral_n.inputs["Vector"])
    h = bio.lerp_f(n, oral_mask, h, n.math("MULTIPLY", oral_n.outputs["Fac"], 0.34))

    # --- VARIANT-FAITHFUL RAPTOR-GRADE PREDATOR PIGMENTATION ---
    # Preserves forest (olive-moss), crimson (deep blood-rust/sienna) & obsidian (volcanic slate + ember)!
    c_dorsal = _cal_color(appearance, "dorsal", sat_pull=0.16)
    c_flank = _cal_color(appearance, "flank", sat_pull=0.18)
    c_belly = _cal_color(appearance, "belly", sat_pull=0.22)
    c_taupe = tuple(0.66 * b + 0.34 * f for b, f in zip(c_belly[:3], c_flank[:3])) + (1.0,)
    c_pattern = _cal_color(appearance, "pattern", sat_pull=0.12)
    c_accent = _cal_color(appearance, "accent", sat_pull=0.16)
    c_horn_base = tuple(v * 0.28 for v in _color(appearance, "horn")[:3]) + (1.0,)
    c_horn_tip = _cal_color(appearance, "horn", sat_pull=0.12)

    scale_id = n.mix(head_mask, flank_id, face_id)
    scale_id = n.mix(crest_armor, scale_id, dors_id)
    id_sep = n.new("ShaderNodeSeparateColor")
    n.link(scale_id, id_sep.inputs["Color"])
    per_scale = id_sep.outputs["Red"]

    tail_y0 = bones["tail_01"][1].y
    tail_y1 = bones["tail_03"][1].y
    island = bio.scale_fragmented_islands(
        n, coords, wcoords, y, head_mask, per_scale,
        inv_sc=inv_sc, body_scale=5.0, face_scale=29.0, band_scale=3.4,
        tail_y0=tail_y0, tail_y1=tail_y1, tilt_z=-0.43, frag_amp=0.085, lo=0.47, hi=0.60,
    )
    base = n.mix(island, c_dorsal, c_flank)

    # Variant pattern style (`0` forest bands, `1` crimson bold tiger stripes, `2` obsidian volcanic marbling + ember crest!)
    style = int(round(appearance.get("pattern_style", 0.0)))
    pat_str = float(appearance.get("pattern_strength", 0.72))
    acc_str = float(appearance.get("accent_strength", 0.45))

    above_belly = n.ramp(nz, -0.22, 0.34)
    stripe_scale = 3.2 if style == 1 else (2.6 if style == 0 else 2.2)
    band_w = n.new("ShaderNodeTexWave", _wave_type="BANDS", _bands_direction="Y", Scale=stripe_scale * inv_sc, Distortion=4.5, Detail=2.6)
    n.link(bio.vec_scale(n, wcoords, 0.85, 1.0, 0.72, off), band_w.inputs["Vector"])
    band_thr = n.math("MULTIPLY_ADD", per_scale, 0.08, band_w.outputs["Fac"])
    band_m = n.math(
        "MULTIPLY",
        n.ramp(band_thr, 0.48, 0.76),
        n.math("MULTIPLY", pat_str * (0.85 if style == 1 else 0.72), above_belly),
    )
    base = n.mix(band_m, base, c_pattern)

    # Subtle biological brow/snout/osteoderm accent (especially distinctive on crimson & obsidian!)
    brow_zone = n.math("MULTIPLY", head_mask, n.ramp(z, lip_z + 0.06 * sc, lip_z + 0.18 * sc))
    acc_mask = n.math("MAXIMUM", n.math("MULTIPLY", brow_zone, 0.52), n.math("MULTIPLY", osteo_zone, 0.55 if style == 2 else 0.30))
    base = n.mix(n.math("MULTIPLY", acc_mask, acc_str * 0.68), base, c_accent)

    # Natural countershading: scale-feathered lower flank/belly/shanks + warm jaw & throat!
    z_jit = n.math("MULTIPLY_ADD", per_scale, 0.048 * sc, z)
    low_flank = n.math("MULTIPLY", n.ramp(z_jit, hip_z - 0.22 * sc, knee_z + 0.12 * sc), n.math("SUBTRACT", 1.0, head_mask))
    shank = n.ramp(z_jit, knee_z + 0.08 * sc, knee_z - 0.14 * sc)
    taupe_mask = n.math("MAXIMUM", n.math("MAXIMUM", n.math("MULTIPLY", low_flank, 0.72), belly_zone), n.math("MULTIPLY", shank, 0.62))
    base = n.mix(taupe_mask, base, c_taupe)
    cheek_low = n.math("MULTIPLY", head_mask, n.ramp(z, lip_z + 0.05 * sc, lip_z - 0.04 * sc))
    base = n.mix(n.math("MAXIMUM", n.math("MULTIPLY", cheek_low, 0.80), n.math("MULTIPLY", throat, 0.75)), base, c_belly)

    # Weathered pale keratin shoulder rim on dorsal armor scales & conical osteoderm bosses!
    base = bio.weathered_scale_rim(n, grv, n.math("MAXIMUM", crest_armor, osteo_zone), base, c_belly, strength=0.34)

    # Ground dust patina on feet
    dust = n.math("MULTIPLY", foot_mask, n.ramp(z, 0.18 * sc, 0.02 * sc))
    base = n.mix(n.math("MULTIPLY", dust, 0.24), base, (0.24, 0.20, 0.15, 1.0))

    # Deep inter-scale crevices, dark recessed eyelid framing & vibrant Raptor ±21% per-scale life!
    skin_col = bio.apply_crevice_and_scale_variation(
        n, base, grv, per_scale, eye_mask,
        crevice_strength=0.40, eye_strength=0.52, var_amp=0.42, var_base=0.79,
    )

    # Rugose bony horn collars & fluted dark-to-ivory keratin bull horns!
    collar_col = n.mix(n.ramp(bone_rug.outputs["Fac"], 0.30, 0.72), c_horn_base, c_dorsal)
    skin_col = n.mix(collar_mask, skin_col, collar_col)
    horn_grad = n.ramp(horn_t, 0.08, 0.84)
    horn_col = n.mix(horn_grad, c_horn_base, c_horn_tip)
    groove_s = n.math("MULTIPLY", n.ramp(horn_striae.outputs["Fac"], 0.32, 0.72), n.math("MULTIPLY_ADD", horn_smooth, 0.40, 0.14))
    horn_col = n.mix(groove_s, horn_col, c_horn_base)
    skin_col = n.mix(horn_mask, skin_col, horn_col)

    # Wet burgundy-rose oral mucosa (100% strictly inside mouth!)
    deep_thr = n.ramp(y, lm["mouth_corner"].y - 0.10 * sc, lm["mouth_corner"].y + 0.06 * sc)
    gum_col = n.mix(deep_thr, (0.22, 0.072, 0.060, 1.0), (0.078, 0.025, 0.026, 1.0))
    gum_col = n.mix(n.math("MULTIPLY", oral_n.outputs["Fac"], 0.26), gum_col, (0.29, 0.095, 0.080, 1.0))
    final_col = n.mix(oral_mask, skin_col, gum_col)
    n.link(final_col, bsdf.inputs["Base Color"])

    # --- CALIBRATED NORMAL RELIEF ---
    bump = n.new("ShaderNodeBump")
    bump.inputs["Strength"].default_value = 0.84
    bump.inputs["Distance"].default_value = 0.0034 * sc
    n.link(h, bump.inputs["Height"])
    n.link(bump.outputs["Normal"], bsdf.inputs["Normal"])

    # --- CALIBRATED BIOLOGICAL ROUGHNESS (`Metallic = 0.0`) ---
    rough = n.math("MULTIPLY_ADD", grv, -0.19, 0.80)
    rough = n.math("MULTIPLY_ADD", crest_armor, -0.035, rough)
    rough = bio.lerp_f(n, collar_mask, rough, 0.70)
    horn_r = n.math("MULTIPLY_ADD", horn_grad, -0.30, 0.64)  # 0.64 rough base -> 0.34 polished tip!
    rough = bio.lerp_f(n, horn_mask, rough, horn_r)
    rough = n.math("MULTIPLY_ADD", dust, 0.16, rough)
    rough = bio.lerp_f(n, oral_mask, rough, 0.34)
    n.link(n.math("ADD", rough, 0.0, clamp=True), bsdf.inputs["Roughness"])
    bsdf.inputs["Metallic"].default_value = 0.0
    return mat


def build_eye_material(appearance, size=512):
    """Build fierce vertical-slit wet predator eye material for Carnotaurus (`Material #2`)."""
    return bio.build_eye_material(
        appearance,
        name="Carnotaurus_Eye",
        size=size,
        pupil_shape="slit",
        slit_len=0.228,
        slit_w_max=0.042,
        iris_r=0.322,
        cornea_rough=0.086,
        warm_tint=(1.04, 0.96, 0.88),
    )
