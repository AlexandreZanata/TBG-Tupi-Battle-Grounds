"""Multi-zone Raptor-grade biological PBR shader & wet 3D eyes for Creature Realism Brontosaurus.

Replaces the blurry 1024 px `titan_hide` shader with our unified `skin_biology` hyperrealism:
  1. Coarse polygonal sauropod/pachyderm pebble armor tiles across back, flanks & soaring neck
     with crisp dark inter-scale mortar crevices, ±21% per-scale luminance life & `micro_pores`
  2. Swept dorsal ridge armor + scattered large dorsal/shoulder osteoderm bosses with
     weathered dry-keratin rims (`weathered_scale_rim`)
  3. Deep transverse ribbed ventral cervical & abdominal skin folds (`ventral_scute_bands`)
     grading softly into warm weathered cream-olive underside
  4. Heavy elephantine columnar leg & joint flexion wrinkles (`joint_wrinkles`) + dusty
     weathered mud-patinated foot pads
  5. Scale-fragmented forest-olive, slate-moss & ancient-bark mottling + broken tail banding
     (`scale_fragmented_islands`) — ZERO blurry airbrushing!
  6. 512 px wet calm herbivore oval-pupil eyes (`Brontosaurus_Eye`, Material #2)
"""

from math import exp

import bmesh
import bpy
import numpy as np

from generators.creature_realism import skin_biology as bio
from generators.sculpt.bake import Nodes, color as _color

from . import anatomy


def tag_highpoly_zones(hp_obj, landmarks):
    """Write `CR_Zones` (`R=oral, G=eye, B=foot, A=joints`) & `CR_Detail` (`R=dorsal, G=neck, B=belly, A=head`)."""
    mesh = hp_obj.data
    bm = bmesh.new()
    bm.from_mesh(mesh)
    reg_layer = bm.faces.layers.int.get("cr_region")
    z_layer = bm.loops.layers.color.get("CR_Zones") or bm.loops.layers.color.new("CR_Zones")
    d_layer = bm.loops.layers.color.get("CR_Detail") or bm.loops.layers.color.new("CR_Detail")

    bones = landmarks["bones"]
    L = landmarks["params"]["L"]
    n_verts = len(bm.verts)

    zr = np.zeros(n_verts, dtype=np.float64)
    zg = np.zeros(n_verts, dtype=np.float64)
    zb = np.zeros(n_verts, dtype=np.float64)
    za = np.zeros(n_verts, dtype=np.float64)
    dr = np.zeros(n_verts, dtype=np.float64)
    dg = np.zeros(n_verts, dtype=np.float64)
    db = np.zeros(n_verts, dtype=np.float64)
    da = np.zeros(n_verts, dtype=np.float64)
    vcnt = np.zeros(n_verts, dtype=np.float64)

    for f in bm.faces:
        rid = f[reg_layer] if reg_layer is not None else 0
        for v in f.verts:
            idx = v.index
            if rid == anatomy.REGION_MOUTH:
                zr[idx] = 1.0
            if rid in (anatomy.REGION_EYE_SOCKET, anatomy.REGION_NOSTRIL):
                zg[idx] += 1.0
            if rid in (anatomy.REGION_FOOT_FORE, anatomy.REGION_FOOT_HIND):
                zb[idx] += 1.0
            if rid == anatomy.REGION_BACK:
                dr[idx] += 1.0
            if rid == anatomy.REGION_NECK:
                dg[idx] += 1.0
            if rid == anatomy.REGION_BELLY:
                db[idx] += 1.0
            if rid in (anatomy.REGION_HEAD, anatomy.REGION_JAW, anatomy.REGION_EYE_SOCKET, anatomy.REGION_NOSTRIL):
                da[idx] += 1.0
            vcnt[idx] += 1.0

    inv_c = np.where(vcnt > 0.0, 1.0 / np.maximum(vcnt, 1.0), 0.0)
    for arr in (zg, zb, dr, dg, db, da):
        arr *= inv_c

    # Elephantine joint crease zones around elbow, wrist, knee, ankle, armpits & lower neck folds
    joints = []
    for suf in ("l", "r"):
        for bname, rad in (
            (f"forearm_{suf}", 0.58 * L),
            (f"hand_{suf}", 0.48 * L),
            (f"shin_{suf}", 0.64 * L),
            (f"foot_{suf}", 0.52 * L),
        ):
            pt = bones[bname][0]
            joints.append((float(pt.x), float(pt.y), float(pt.z), rad))
    for nb in ("neck_01", "neck_02", "neck_03"):
        pt = bones[nb][0]
        joints.append((float(pt.x), float(pt.y), float(pt.z - 0.55 * L), 0.82 * L))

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
    zb = _feather(zb, 6)
    dr = _feather(dr, 5)
    dg = _feather(dg, 5)
    db = _feather(db, 5)
    da = _feather(da, 5)

    for f in bm.faces:
        for lp in f.loops:
            idx = lp.vert.index
            lp[z_layer] = (float(zr[idx]), float(zg[idx]), float(zb[idx]), float(za[idx]))
            lp[d_layer] = (float(dr[idx]), float(dg[idx]), float(db[idx]), float(da[idx]))

    bm.to_mesh(mesh)
    bm.free()
    mesh.update()


def _cal_color(appearance, key, sat_pull=0.16):
    rec = _color(appearance, key)
    lum = 0.2126 * rec[0] + 0.7152 * rec[1] + 0.0722 * rec[2]
    out = []
    for c in rec[:3]:
        v = c * (1.0 - sat_pull) + lum * sat_pull
        out.append(max(0.008, min(0.92, v)))
    return tuple(out) + (1.0,)


def skin_material(appearance, landmarks, seed=4101):
    """Multi-zone Raptor-grade biological sauropod shader (30 m wild boss & 12.6 m mount)."""
    mat = bpy.data.materials.new("Brontosaurus_CR_HP_Skin")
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
    back_mask = n.ramp(d_rgb.outputs["Red"], 0.15, 0.70)
    neck_mask = n.ramp(d_rgb.outputs["Green"], 0.15, 0.70)
    belly_attr = n.ramp(d_rgb.outputs["Blue"], 0.15, 0.70)
    head_mask = n.ramp(detail.outputs["Alpha"], 0.16, 0.70)

    # Normalize biological scale frequency cleanly by `L = length_m / 30.0`!
    # (`inv_sc = 0.13 / L` maps a 30 m sauropod or 12.6 m mount into crisp Raptor-grade scale space!)
    L = max(landmarks["params"]["L"], 1e-4)
    inv_sc = 0.13 / L
    shift = (seed % 997) * 0.017
    off = (shift, shift * 0.61, shift * 0.37)

    wcoords = bio.organic_warp(n, coords, scale=8.5 * inv_sc, amp=0.016 / inv_sc, detail=3.0)

    bones = landmarks["bones"]
    hip_z = bones["pelvis"][0].z
    knee_z = bones["shin_l"][0].z

    dorsal = n.math("MAXIMUM", back_mask, n.ramp(nz, 0.20, 0.75))
    ventral = n.math("MAXIMUM", belly_attr, n.ramp(nz, -0.18, -0.75))
    throat = n.math("MULTIPLY", neck_mask, n.ramp(nz, -0.05, -0.68))
    vent_zone = n.math("MAXIMUM", ventral, throat)

    # --- 1. SAUROPOD PACHYDERM / REPTILIAN SCALE GENERATORS ---
    # 1a. Coarse polygonal sauropod flank/shoulder/neck pebble tiles
    flank_dome, flank_grv, flank_id = bio.voronoi_scales(
        n, bio.vec_scale(n, wcoords, 1.0, 0.82, 1.06, off), scale=92.0 * inv_sc, rand=0.84, groove_hi=0.16
    )
    # 1b. Swept overlapping dorsal ridge armor + conical spinal osteoderm bosses!
    dors_dome, dors_grv, dors_id = bio.shingled_dorsal_scales(
        n, wcoords, off, scale=68.0 * inv_sc, saw_scale=14.0 * inv_sc, aniso=(1.18, 0.58, 0.90), rand=0.76
    )
    osteo_vor = n.new("ShaderNodeTexVoronoi", _feature="F1", _voronoi_dimensions="3D")
    osteo_vor.inputs["Scale"].default_value = 22.0 * inv_sc
    osteo_vor.inputs["Randomness"].default_value = 0.86
    n.link(bio.vec_scale(n, wcoords, 1.08, 0.68, 1.0, off), osteo_vor.inputs["Vector"])
    osteo_cap = n.ramp(osteo_vor.outputs["Distance"], 0.23, 0.04)
    osteo_zone = n.math("MULTIPLY", osteo_cap, n.math("MULTIPLY", n.ramp(nz, 0.12, 0.65), n.math("SUBTRACT", 1.0, head_mask)))

    # 1c. Fine intricate diplodocid facial & snout scales
    face_dome, face_grv, face_id = bio.voronoi_scales(
        n, bio.vec_scale(n, wcoords, 1.0, 0.86, 1.08, off), scale=148.0 * inv_sc, rand=0.80
    )

    # 1d. Transverse ribbed ventral throat & belly hide bands (`ventral_scute_bands`)
    belly_dome, belly_grv, _ = bio.ventral_scute_bands(
        n, x, y, z, wcoords, off, band_scale=18.0 * inv_sc, seg_scale=62.0 * inv_sc, z_tilt=-0.62
    )

    # 1e. Deep elephantine columnar leg & neck flexion wrinkles (`joint_wrinkles`)
    joint_h, fine_grv, _ = bio.joint_wrinkles(
        n, coords, wcoords, off, fine_scale=185.0 * inv_sc, crease_scale=38.0 * inv_sc, distortion=5.8
    )

    # 1f. Thick crackled elephantine foot pad hide
    foot_dome, foot_grv, _ = bio.voronoi_scales(
        n, bio.vec_scale(n, wcoords, 1.0, 1.0, 0.72, off), scale=64.0 * inv_sc, rand=0.88, groove_hi=0.20
    )

    # --- 2. BLEND SCALE HEIGHT & GROOVE ---
    h = flank_dome
    grv = flank_grv
    h = n.math("ADD", h, n.math("MULTIPLY", osteo_zone, 0.34))
    h = bio.lerp_f(n, dorsal, h, dors_dome)
    grv = bio.lerp_f(n, dorsal, grv, dors_grv)
    h = bio.lerp_f(n, vent_zone, h, belly_dome)
    grv = bio.lerp_f(n, vent_zone, grv, belly_grv)
    h = bio.lerp_f(n, head_mask, h, face_dome)
    grv = bio.lerp_f(n, head_mask, grv, face_grv)
    h = bio.lerp_f(n, foot_mask, h, foot_dome)
    grv = bio.lerp_f(n, foot_mask, grv, foot_grv)
    fold_m = n.math("MAXIMUM", n.math("MULTIPLY", joint_mask, 0.82), eye_mask)
    h = bio.lerp_f(n, fold_m, h, joint_h)
    grv = bio.lerp_f(n, fold_m, grv, fine_grv)
    h = bio.micro_pores(n, coords, h, inv_sc=inv_sc, scale=300.0, weight=0.082)

    oral_n = n.new("ShaderNodeTexNoise", Scale=42.0 * inv_sc, Detail=3.5)
    n.link(coords, oral_n.inputs["Vector"])
    h = bio.lerp_f(n, oral_mask, h, n.math("MULTIPLY", oral_n.outputs["Fac"], 0.30))

    # --- 3. SCALE-FRAGMENTED ANCIENT SAUROPOD PIGMENTATION ---
    c_dorsal = _cal_color(appearance, "dorsal", sat_pull=0.18)
    c_flank = _cal_color(appearance, "flank", sat_pull=0.18)
    c_belly = _cal_color(appearance, "belly", sat_pull=0.22)
    c_taupe = tuple(0.62 * b + 0.38 * f for b, f in zip(c_belly[:3], c_flank[:3])) + (1.0,)
    c_pattern = _cal_color(appearance, "pattern", sat_pull=0.14)
    c_accent = _cal_color(appearance, "accent", sat_pull=0.18)
    c_rim = (0.36, 0.33, 0.25, 1.0)

    scale_id = n.mix(head_mask, flank_id, face_id)
    scale_id = n.mix(dorsal, scale_id, dors_id)
    id_sep = n.new("ShaderNodeSeparateColor")
    n.link(scale_id, id_sep.inputs["Color"])
    per_scale = id_sep.outputs["Red"]

    tail_y0 = bones["tail_01"][1].y
    tail_y1 = bones["tail_04"][1].y
    island = bio.scale_fragmented_islands(
        n, coords, wcoords, y, head_mask, per_scale,
        inv_sc=inv_sc, body_scale=4.2, face_scale=26.0, band_scale=2.8,
        tail_y0=tail_y0, tail_y1=tail_y1, tilt_z=-0.38, frag_amp=0.090, lo=0.45, hi=0.61,
    )
    base = n.mix(island, c_dorsal, c_flank)

    # Organic forest-dappled dorsal saddles & neck/tail striping breaking along individual scales
    pat_str = float(appearance.get("pattern_strength", 0.65))
    acc_str = float(appearance.get("accent_strength", 0.45))
    above_belly = n.ramp(nz, -0.12, 0.42)
    # Use denser, less meandering bars for patterned coats without changing the scale grain.
    band_style = float(appearance["pattern_style"])
    band_w = n.new("ShaderNodeTexWave", _wave_type="BANDS", _bands_direction="Y",
                   Scale=(2.4 + 0.26 * band_style) * inv_sc, Distortion=4.6 - 0.62 * band_style, Detail=2.8)
    n.link(bio.vec_scale(n, wcoords, 0.86, 1.0, 0.72, off), band_w.inputs["Vector"])
    band_thr = n.math("MULTIPLY_ADD", per_scale, 0.09, band_w.outputs["Fac"])
    band_m = n.math("MULTIPLY", n.ramp(band_thr, 0.48, 0.76), n.math("MULTIPLY", pat_str * 0.78, above_belly))
    base = n.mix(band_m, base, c_pattern)

    # Warm lichen/sandstone osteoderm & upper-shoulder dappling
    acc_m = n.math("MAXIMUM", n.math("MULTIPLY", osteo_zone, 0.55), n.math("MULTIPLY", neck_mask, n.math("MULTIPLY", island, 0.28)))
    base = n.mix(n.math("MULTIPLY", acc_m, acc_str * 0.65), base, c_accent)

    # Countershading: scale-feathered belly, underside of neck, lower columnar legs
    z_jit = n.math("MULTIPLY_ADD", per_scale, 0.35 * L, z)
    low_flank = n.math("MULTIPLY", n.ramp(z_jit, hip_z - 1.25 * L, knee_z + 0.35 * L), n.math("SUBTRACT", 1.0, head_mask))
    taupe_m = n.math("MAXIMUM", n.math("MULTIPLY", low_flank, 0.52), n.math("MULTIPLY", vent_zone, 0.76))
    base = n.mix(taupe_m, base, c_taupe)
    base = n.mix(n.math("MULTIPLY", throat, 0.62), base, c_belly)

    # Dry weathered pale-keratin shoulder rim along dorsal armor & spinal osteoderms!
    base = bio.weathered_scale_rim(n, grv, n.math("MAXIMUM", dorsal, osteo_zone), base, c_rim, strength=0.38)

    # Earthy mud/dust patina rising softly up the massive columnar feet & ankles!
    wear = float(appearance["age_wear"])
    dirt_noise = n.new("ShaderNodeTexNoise", Scale=14.0 * inv_sc, Detail=3.0, Roughness=0.65)
    n.link(wcoords, dirt_noise.inputs["Vector"])
    stained_height = n.math("MULTIPLY_ADD", dirt_noise.outputs["Fac"], 0.72 * L, z)
    mud = n.ramp(stained_height, (0.72 + 0.75 * wear) * L, 0.36 * L)
    dust = n.math("MAXIMUM", n.math("MULTIPLY", foot_mask, 0.46), mud)
    base = n.mix(n.math("MULTIPLY", dust, 0.26 + 0.24 * wear), base, (0.20, 0.17, 0.12, 1.0))

    # Crisp inter-scale mortar crevices, orbital shadow & ±21% per-scale life!
    base = bio.apply_crevice_and_scale_variation(
        n, base, grv, per_scale, eye_mask, crevice_strength=0.44, eye_strength=0.48
    )

    # Wet rosy-umber oral mucosa strictly inside mouth
    base = n.mix(oral_mask, base, (0.17, 0.058, 0.052, 1.0))
    n.link(base, bsdf.inputs["Base Color"])

    # --- 4. BIOLOGICAL ROUGHNESS & TACTILE BUMP ---
    skin_r = n.math("MULTIPLY_ADD", h, -0.14, 0.74)
    skin_r = n.math("MULTIPLY_ADD", grv, -0.05, skin_r)
    skin_r = bio.lerp_f(n, foot_mask, skin_r, 0.84)
    skin_r = bio.lerp_f(n, oral_mask, skin_r, 0.36)
    n.link(n.math("MINIMUM", 0.92, n.math("MAXIMUM", 0.28, skin_r)), bsdf.inputs["Roughness"])
    bsdf.inputs["Metallic"].default_value = 0.0

    bump = n.new("ShaderNodeBump")
    bump.inputs["Strength"].default_value = 0.78
    bump.inputs["Distance"].default_value = 0.025 * L
    n.link(h, bump.inputs["Height"])
    n.link(bump.outputs["Normal"], bsdf.inputs["Normal"])
    return mat


def build_eye_runtime_material(appearance, px=512):
    """Build razor-sharp wet calm herbivore oval-pupil eye (`Brontosaurus_Eye`) via `skin_biology`."""
    return bio.build_eye_material(
        appearance,
        name="Brontosaurus_Eye",
        size=px,
        pupil_shape="oval",
        pupil_rx=0.145,
        pupil_ry=0.110,
        cornea_rough=0.072,
        warm_tint=(1.02, 0.94, 0.80),
    )
