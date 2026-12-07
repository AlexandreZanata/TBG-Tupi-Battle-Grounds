"""Multi-zone biological PBR shader for Creature Realism Triceratops ("Guardião da Fronteira").

Combines two semantic vertex-color layers baked from `cr_region` (sharp lip border,
Laplacian-feathered skin zones, exact per-vertex horn base-to-tip `t` parameter):
  - `CR_Zones`:  R = oral mucosa (crisp), G = eyelid/nostril, B = lower leg/foot, A = dermal folds
  - `CR_Detail`: R = horn/beak keratin,   G = frill shield,   B = horn_t (0..1) / epoccipital rim, A = rugose bone collar

Blends 9 distinct biological tissues & scale regimes (ZERO uniform Voronoi, ZERO polka dots!):
  1. Rugose scaly facial/snout hide
  2. Ultra-fine concentric wrinkled eyelid & orbital skin
  3. Stretched leathery vascular cranial frill hide (organic earthy terracotta/sienna mottling,
     radiating vascular sheen variation, aged dark border, weathered pale epoccipital caps)
  4. Striated keratin horns (`horn_t` 0 -> 1): dark charcoal-umber mineralized collar ->
     fluted dark horn shaft -> burnished pale worn ivory-amber tips (roughness 0.70 -> 0.34!)
  5. Dark striated hooked parrot keratin beak with worn pale cutting margin (`roughness ~ 0.40`)
  6. Heavy ceratopsian dorsal/flank hide: irregular polygonal scales accented by iconic larger
     rosette tubercle bosses (earthy umber, muted olive-moss flanks, warm stone-gray weathering!)
  7. Deep leathery neck/shoulder/groin dermal fold creases & warm sand-taupe ventral belly
  8. Tough elephantine lower legs & feet with natural ground dust patina near Z = 0
  9. Damp burgundy-rose oral mucosa strictly inside the mouth (zero cheek bleed!)
"""

from math import exp

import bmesh
import bpy
import numpy as np

from generators.creature_realism.herbivores.cage_ops import (
    EYELID_NOSTRIL_REGIONS,
    ORAL_REGIONS,
    REGION_BEAK_LOWER,
    REGION_BEAK_UPPER,
    REGION_FORE_FOOT_L,
    REGION_FORE_FOOT_R,
    REGION_FRILL,
    REGION_FRILL_RIM,
    REGION_HEAD,
    REGION_HIND_FOOT_L,
    REGION_HIND_FOOT_R,
    REGION_HORN,
    REGION_HORN_BASE,
    REGION_JAW,
)
from generators.creature_realism import skin_biology as bio
from generators.sculpt.bake import Nodes, color as _color, linear as _linear


def _compute_horn_t(pts, horn_lists):
    """For each vertex, compute normalized `t in [0, 1]` along the nearest horn centerline."""
    n = len(pts)
    best_d2 = np.full(n, 1e18, dtype=np.float64)
    best_t = np.zeros(n, dtype=np.float64)
    for stations in horn_lists:
        for i in range(len(stations) - 1):
            a = np.asarray(stations[i][0], dtype=np.float64)
            b = np.asarray(stations[i + 1][0], dtype=np.float64)
            ta, tb = stations[i][3], stations[i + 1][3]
            ab = b - a
            len2 = max(float(ab @ ab), 1e-12)
            u = np.clip(((pts - a) @ ab) / len2, 0.0, 1.0)
            proj = a + u[:, None] * ab
            d2 = np.sum((pts - proj) ** 2, axis=1)
            closer = d2 < best_d2
            if closer.any():
                best_d2[closer] = d2[closer]
                best_t[closer] = ta + (tb - ta) * u[closer]
    return best_t


def tag_highpoly_zones(hp_obj, landmarks, stage):
    """Write `CR_Zones`, `CR_Detail`, and `CR_Extra` semantic masks onto high-poly Triceratops."""
    mesh = hp_obj.data
    bm = bmesh.new()
    bm.from_mesh(mesh)
    reg_layer = bm.faces.layers.int.get("cr_region")
    z_layer = bm.loops.layers.color.get("CR_Zones") or bm.loops.layers.color.new("CR_Zones")
    d_layer = bm.loops.layers.color.get("CR_Detail") or bm.loops.layers.color.new("CR_Detail")
    e_layer = bm.loops.layers.color.get("CR_Extra") or bm.loops.layers.color.new("CR_Extra")

    bones = landmarks["bones"]
    sc = landmarks["scale"]
    n_verts = len(bm.verts)

    pts = np.empty((n_verts, 3), dtype=np.float64)
    for i, v in enumerate(bm.verts):
        pts[i] = (v.co.x, v.co.y, v.co.z)

    # CR_Zones:  R=oral (crisp!), G=eyelid/nostril, B=foot, A=joints/folds
    zr = np.zeros(n_verts, dtype=np.float64)
    zg = np.zeros(n_verts, dtype=np.float64)
    zb = np.zeros(n_verts, dtype=np.float64)
    za = np.zeros(n_verts, dtype=np.float64)
    # CR_Detail: R=horn shaft, G=frill face, B=frill rim/epoccipitals, A=rugose horn collar/epijugal
    dr = np.zeros(n_verts, dtype=np.float64)
    dg = np.zeros(n_verts, dtype=np.float64)
    db = np.zeros(n_verts, dtype=np.float64)
    da = np.zeros(n_verts, dtype=np.float64)
    # CR_Extra:  R=beak keratin, G=horn_t (0..1 base-to-tip!), B=head_mask, A=1.0
    er = np.zeros(n_verts, dtype=np.float64)
    eb = np.zeros(n_verts, dtype=np.float64)
    vcnt = np.zeros(n_verts, dtype=np.float64)

    foot_ids = {REGION_HIND_FOOT_L, REGION_HIND_FOOT_R, REGION_FORE_FOOT_L, REGION_FORE_FOOT_R}
    beak_ids = {REGION_BEAK_UPPER, REGION_BEAK_LOWER}
    head_ids = {REGION_HEAD, REGION_JAW, *EYELID_NOSTRIL_REGIONS, *beak_ids, REGION_HORN, REGION_HORN_BASE, REGION_FRILL, REGION_FRILL_RIM}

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
            if rid in (REGION_FRILL, REGION_FRILL_RIM):
                dg[idx] += 1.0
            if rid == REGION_FRILL_RIM:
                db[idx] += 1.0
            if rid == REGION_HORN_BASE:
                da[idx] += 1.0
            if rid in beak_ids:
                er[idx] += 1.0
            if rid in head_ids:
                eb[idx] += 1.0
            vcnt[idx] += 1.0

    inv_c = np.where(vcnt > 0.0, 1.0 / np.maximum(vcnt, 1.0), 0.0)
    for arr in (zg, zb, dr, dg, db, da, er, eb):
        arr *= inv_c

    # Compute exact horn base-to-tip parameter `eg in [0, 1]`!
    eg = _compute_horn_t(
        pts,
        (landmarks["brow_l_stations"], landmarks["brow_r_stations"], landmarks["nasal_stations"]),
    )

    n_mid = 0.5 * (bones["neck_01"][1] + bones["spine_02"][1])
    joints = [(n_mid.x, n_mid.y, n_mid.z, 0.28 * sc)]
    for suf in ("l", "r"):
        for bname, rad in (
            (f"thigh_{suf}", 0.14 * sc),
            (f"shin_{suf}", 0.11 * sc),
            (f"foot_{suf}", 0.09 * sc),
            (f"upperarm_{suf}", 0.11 * sc),
            (f"forearm_{suf}", 0.10 * sc),
            (f"hand_{suf}", 0.08 * sc),
        ):
            p = bones[bname][0]
            inward = -0.065 * sc if suf == "l" else 0.065 * sc
            dx = inward if bname.startswith(("upperarm_", "thigh_")) else 0.0
            joints.append((p.x + dx, p.y, p.z - (0.06 * sc if bname.startswith("upperarm_") else 0.0), rad))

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
    dg = _feather(dg, 5)
    db = _feather(db, 4)
    da = _feather(da, 4)
    er = _feather(er, 3)
    eb = _feather(eb, 5)

    for f in bm.faces:
        for lp in f.loops:
            idx = lp.vert.index
            lp[z_layer] = (float(zr[idx]), float(zg[idx]), float(zb[idx]), float(za[idx]))
            lp[d_layer] = (float(dr[idx]), float(dg[idx]), float(db[idx]), float(da[idx]))
            lp[e_layer] = (float(er[idx]), float(eg[idx]), float(eb[idx]), 1.0)

    bm.to_mesh(mesh)
    bm.free()
    mesh.update()


def _vec_scale(n, vec, sx, sy, sz, offset=(0.0, 0.0, 0.0)):
    node = n.new("ShaderNodeVectorMath", _operation="MULTIPLY_ADD")
    n.link(vec, node.inputs[0])
    node.inputs[1].default_value = (sx, sy, sz)
    node.inputs[2].default_value = offset
    return node.outputs[0]


def _voronoi_cell(n, vec, scale, rand=0.84):
    edge = n.new("ShaderNodeTexVoronoi", _feature="DISTANCE_TO_EDGE", _voronoi_dimensions="3D")
    edge.inputs["Scale"].default_value = scale
    edge.inputs["Randomness"].default_value = rand
    n.link(vec, edge.inputs["Vector"])

    f1 = n.new("ShaderNodeTexVoronoi", _feature="F1", _voronoi_dimensions="3D")
    f1.inputs["Scale"].default_value = scale
    f1.inputs["Randomness"].default_value = rand
    n.link(vec, f1.inputs["Vector"])

    groove = n.ramp(edge.outputs["Distance"], 0.0, 0.15)
    dome = n.math("POWER", groove, 0.56)
    return dome, groove, f1.outputs["Color"]


def _blend_color(appearance, key, target, target_weight=0.44):
    rec = _color(appearance, key)
    return tuple(
        (1.0 - target_weight) * s + target_weight * _linear(r)
        for s, r in zip(rec, target)
    ) + (1.0,)


def skin_material(appearance, landmarks, stage, seed=5212):
    """Multi-zone biological Triceratops shader for 2048px Cycles OptiX baking."""
    mat = bpy.data.materials.new(f"Triceratops_S{stage}_HP_Skin")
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

    # Semantic masks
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
    frill_mask = n.ramp(d_rgb.outputs["Green"], 0.14, 0.68)
    rim_mask = n.ramp(d_rgb.outputs["Blue"], 0.18, 0.70)
    boss_mask = n.ramp(detail.outputs["Alpha"], 0.16, 0.68)

    extra = n.new("ShaderNodeAttribute", _attribute_name="CR_Extra")
    e_rgb = n.new("ShaderNodeSeparateColor")
    n.link(extra.outputs["Color"], e_rgb.inputs["Color"])
    beak_mask = n.ramp(e_rgb.outputs["Red"], 0.18, 0.72)
    horn_t = e_rgb.outputs["Green"]
    head_mask = n.ramp(e_rgb.outputs["Blue"], 0.15, 0.68)

    sc = landmarks["scale"]
    inv_sc = 1.0 / max(sc, 0.5)
    shift = (seed % 997) * 0.017
    off = (shift, shift * 0.61, shift * 0.37)

    wcoords = bio.organic_warp(n, coords, scale=8.2 * inv_sc, amp=0.017 * sc, detail=3.0)

    # Gate dorsal umber above knees so popliteal crease never gets a dark patch!
    knee_z = landmarks["bones"]["shin_l"][0].z
    hip_z = landmarks["bones"]["thigh_l"][0].z
    sh_y = landmarks["bones"]["spine_02"][1].y
    neck_y0 = landmarks["bones"]["neck_01"][1].y
    dorsal_z_gate = n.math("MAXIMUM", head_mask, n.ramp(z, knee_z + 0.08 * sc, hip_z - 0.04 * sc))
    dorsal = n.math("MULTIPLY", n.ramp(nz, 0.04, 0.70), dorsal_z_gate)
    ventral = n.ramp(nz, -0.13, -0.72)
    neck_zone = n.math("MULTIPLY", n.ramp(y, neck_y0 - 0.10 * sc, neck_y0 + 0.12 * sc), n.ramp(y, sh_y + 0.12 * sc, sh_y - 0.12 * sc))
    throat = n.math("MULTIPLY", neck_zone, n.ramp(ny, -0.10, -0.72))
    belly_zone = n.math("MULTIPLY", ventral, n.math("SUBTRACT", 1.0, head_mask))
    throat_zone = n.math("MAXIMUM", belly_zone, throat)
    dors_armor = n.math("MULTIPLY", dorsal, n.ramp(z, hip_z - 0.06 * sc, hip_z + 0.14 * sc))

    # --- RAPTOR-GRADE MULTI-ZONE CERATOPSIAN SCALE & TISSUE GENERATORS ---
    # 1. Facial / snout armor scales (fine nasal pebbles + larger rugose cheek armor)
    snout_y = landmarks["skull_base"].y - landmarks["head_len"] * 0.50
    snout_m = n.math("MULTIPLY", head_mask, n.ramp(y, snout_y + 0.16 * sc, snout_y - 0.18 * sc))
    cheek_dome, cheek_grv, cheek_id = bio.voronoi_scales(
        n, bio.vec_scale(n, wcoords, 1.0, 0.80, 1.06, off), scale=72.0 * inv_sc, rand=0.76
    )
    snout_dome, snout_grv, snout_id = bio.voronoi_scales(
        n, bio.vec_scale(n, wcoords, 1.0, 0.88, 1.08, off), scale=124.0 * inv_sc, rand=0.80
    )
    face_dome = bio.lerp_f(n, snout_m, cheek_dome, snout_dome)
    face_grv = bio.lerp_f(n, snout_m, cheek_grv, snout_grv)
    face_id = n.mix(snout_m, cheek_id, snout_id)

    # 2. Swept shingled dorsal ceratopsian armor hide (SAW overlap, matching Raptor!)
    dors_dome, dors_grv, dors_id = bio.shingled_dorsal_scales(
        n, wcoords, off, scale=68.0 * inv_sc, saw_scale=13.5 * inv_sc, aniso=(1.18, 0.62, 0.94), rand=0.78
    )

    # 3. Heavy polygonal flank scales + iconic ceratopsian large rosette tubercle bosses!
    flank_dome, flank_grv, flank_id = bio.voronoi_scales(
        n, bio.vec_scale(n, wcoords, 1.0, 0.80, 1.04, off), scale=84.0 * inv_sc, rand=0.85
    )
    rosette = n.new("ShaderNodeTexVoronoi", _feature="F1", _voronoi_dimensions="3D")
    rosette.inputs["Scale"].default_value = 16.0 * inv_sc
    rosette.inputs["Randomness"].default_value = 0.88
    n.link(wcoords, rosette.inputs["Vector"])
    rosette_cap = n.ramp(rosette.outputs["Distance"], 0.24, 0.04)
    rosette_ring = n.math("MULTIPLY", n.ramp(rosette.outputs["Distance"], 0.21, 0.30), n.ramp(rosette.outputs["Distance"], 0.38, 0.28))

    # 4. Crisp ribbed transverse throat & belly reptile scute bands (Raptor signature!)
    belly_dome, belly_grv, _ = bio.ventral_scute_bands(
        n, x, y, z, wcoords, off, band_scale=17.5 * inv_sc, seg_scale=64.0 * inv_sc, z_tilt=-0.65
    )

    # 5. Heavy wrinkled joint & dermal-fold skin (micro-pebble + rhino-like flexion creases!)
    joint_h, fine_grv, _ = bio.joint_wrinkles(
        n, coords, wcoords, off, fine_scale=210.0 * inv_sc, crease_scale=30.0 * inv_sc, distortion=5.6
    )

    # 6. Stretched leathery vascular frill hide (organic polygonal armor pebbles + radiating dermal veins!)
    frill_peb, frill_grv, frill_id = bio.voronoi_scales(
        n, bio.vec_scale(n, wcoords, 1.0, 0.85, 1.0, off), scale=76.0 * inv_sc, rand=0.82
    )
    frill_grain = n.new("ShaderNodeTexNoise", Scale=42.0 * inv_sc, Detail=6.0, Roughness=0.64)
    n.link(wcoords, frill_grain.inputs["Vector"])
    frill_veins = n.new("ShaderNodeTexNoise", Scale=11.0 * inv_sc, Detail=5.0, Roughness=0.68)
    n.link(bio.vec_scale(n, wcoords, 1.4, 0.75, 1.4, off), frill_veins.inputs["Vector"])
    frill_h = n.math("ADD", n.math("MULTIPLY", frill_peb, 0.54), n.math("MULTIPLY", frill_grain.outputs["Fac"], 0.38))

    # 7. Longitudinal keratin horn growth striae & worn ridge texture (NO scales on horns!)
    horn_striae = n.new("ShaderNodeTexNoise", Scale=64.0 * inv_sc, Detail=5.5, Roughness=0.58)
    n.link(bio.vec_scale(n, coords, 2.8, 0.45, 1.8, off), horn_striae.inputs["Vector"])

    # 8. Rugose pitted bone texture for horn collars, epijugals & epoccipital tips!
    bone_rug = n.new("ShaderNodeTexNoise", Scale=88.0 * inv_sc, Detail=6.0, Roughness=0.68)
    n.link(coords, bone_rug.inputs["Vector"])

    # 9. Hooked parrot-beak striated keratin
    beak_grain = n.new("ShaderNodeTexNoise", Scale=74.0 * inv_sc, Detail=5.0, Roughness=0.56)
    n.link(bio.vec_scale(n, coords, 2.4, 0.65, 1.2, off), beak_grain.inputs["Vector"])

    # --- BLEND SCALE HEIGHT & GROOVE SEAMLESSLY BY ANATOMICAL ZONE ---
    h = flank_dome
    grv = flank_grv
    # Add prominent ceratopsian rosette bosses with subtle recessed basal troughs!
    ros_mask = n.math("MULTIPLY", rosette_cap, n.ramp(nz, -0.14, 0.50))
    h = n.math("ADD", h, n.math("MULTIPLY", ros_mask, 0.34))
    grv = n.math("MULTIPLY", grv, n.math("SUBTRACT", 1.0, n.math("MULTIPLY", rosette_ring, 0.55)))
    h = bio.lerp_f(n, dors_armor, h, dors_dome)
    grv = bio.lerp_f(n, dors_armor, grv, dors_grv)
    h = bio.lerp_f(n, head_mask, h, face_dome)
    grv = bio.lerp_f(n, head_mask, grv, face_grv)
    h = bio.lerp_f(n, throat_zone, h, belly_dome)
    grv = bio.lerp_f(n, throat_zone, grv, belly_grv)
    h = bio.lerp_f(n, n.math("MAXIMUM", joint_mask, eye_mask), h, joint_h)
    grv = bio.lerp_f(n, n.math("MAXIMUM", joint_mask, eye_mask), grv, fine_grv)
    # Frill stretched leathery vascular armor relief
    h = bio.lerp_f(n, frill_mask, h, frill_h)
    grv = bio.lerp_f(n, frill_mask, grv, n.math("MULTIPLY_ADD", frill_grv, 0.65, 0.35))
    # Tactile micro-skin grain pores across all living skin & frill scales (Raptor hyperrealism!)
    h = bio.micro_pores(n, coords, h, inv_sc=inv_sc, scale=310.0, weight=0.075)
    # Rugose bone collars & epoccipital tips
    bone_m = n.math("MAXIMUM", boss_mask, n.math("MULTIPLY", rim_mask, 0.65))
    h = bio.lerp_f(n, bone_m, h, bone_rug.outputs["Fac"])
    grv = bio.lerp_f(n, bone_m, grv, 0.85)
    # Striated keratin horns (strongest at base/shaft, burnished smoother toward worn tip!)
    horn_smooth = n.ramp(horn_t, 0.92, 0.25)
    h = bio.lerp_f(n, horn_mask, h, n.math("MULTIPLY", horn_striae.outputs["Fac"], n.math("MULTIPLY_ADD", horn_smooth, 0.55, 0.20)))
    grv = bio.lerp_f(n, horn_mask, grv, 0.92)
    # Hooked keratin beak
    h = bio.lerp_f(n, beak_mask, h, n.math("MULTIPLY", beak_grain.outputs["Fac"], 0.58))
    grv = bio.lerp_f(n, beak_mask, grv, 0.92)
    # Oral mucosa (strictly inside mouth!)
    oral_n = n.new("ShaderNodeTexNoise", Scale=40.0 * inv_sc, Detail=3.5)
    n.link(coords, oral_n.inputs["Vector"])
    h = bio.lerp_f(n, oral_mask, h, n.math("MULTIPLY", oral_n.outputs["Fac"], 0.28))

    # --- RAPTOR-CALIBRATED EARTHY CERATOPSIAN HYPERREALISTIC PIGMENTATION ---
    c_dorsal = _blend_color(appearance, "dorsal", (0.20, 0.16, 0.12), 0.50)
    c_flank = _blend_color(appearance, "flank", (0.37, 0.35, 0.23), 0.48)
    c_taupe = _blend_color(appearance, "belly", (0.50, 0.45, 0.36), 0.52)
    c_bone = _blend_color(appearance, "belly", (0.65, 0.59, 0.47), 0.52)
    c_pattern = _blend_color(appearance, "pattern", (0.12, 0.09, 0.07), 0.50)
    c_accent = _blend_color(appearance, "accent", (0.31, 0.17, 0.10), 0.62)
    c_keratin = _blend_color(appearance, "keratin", (0.16, 0.13, 0.10), 0.45)
    c_keratin_tip = _blend_color(appearance, "keratin_tip", (0.70, 0.64, 0.50), 0.42)
    c_warm_gray = tuple(_linear(v) for v in (0.38, 0.35, 0.30)) + (1.0,)

    scale_id = n.mix(head_mask, flank_id, face_id)
    scale_id = n.mix(dors_armor, scale_id, dors_id)
    scale_id = n.mix(frill_mask, scale_id, frill_id)
    id_sep = n.new("ShaderNodeSeparateColor")
    n.link(scale_id, id_sep.inputs["Color"])
    per_scale = id_sep.outputs["Red"]

    # Diagonal flowing scale-fragmented pigment islands + fine head mosaic + broken tail banding!
    tail_y0 = landmarks["bones"]["tail_01"][1].y
    tail_y1 = landmarks["bones"]["tail_03"][1].y
    island = bio.scale_fragmented_islands(
        n, coords, wcoords, y, head_mask, per_scale,
        inv_sc=inv_sc, body_scale=4.6, face_scale=28.0, band_scale=2.9,
        tail_y0=tail_y0, tail_y1=tail_y1, tilt_z=-0.40, frag_amp=0.085, lo=0.47, hi=0.60,
    )
    # Deep earthy umber breaking sharply across scales into muted olive-moss & warm stone-gray flanks!
    base = n.mix(island, c_dorsal, c_flank)
    mottle_n = n.new("ShaderNodeTexNoise", Scale=3.6 * inv_sc, Detail=3.0, Roughness=0.62)
    n.link(bio.vec_scale(n, wcoords, 1.0, 0.80, 1.15, off), mottle_n.inputs["Vector"])
    gray_thr = n.math("MULTIPLY_ADD", per_scale, 0.08, mottle_n.outputs["Fac"])
    base = n.mix(n.math("MULTIPLY", n.ramp(gray_thr, 0.52, 0.74), 0.36), base, c_warm_gray)

    # Organic scale-broken dark dorsal/flank saddle bands
    above_belly = n.ramp(nz, -0.24, 0.32)
    band_w = n.new("ShaderNodeTexWave", _wave_type="BANDS", _bands_direction="Y", Scale=2.4 * inv_sc, Distortion=5.0, Detail=2.5)
    n.link(wcoords, band_w.inputs["Vector"])
    band_thr = n.math("MULTIPLY_ADD", per_scale, 0.075, band_w.outputs["Fac"])
    band_m = n.math(
        "MULTIPLY",
        n.ramp(band_thr, 0.50, 0.78),
        n.math("MULTIPLY", appearance.get("band_strength", 0.32) * 0.85, n.math("MULTIPLY", above_belly, n.math("SUBTRACT", 1.0, head_mask))),
    )
    base = n.mix(band_m, base, c_pattern)

    # Natural countershading: scale-feathered warm taupe belly/lower flanks/shanks + pale bone-sand chin & throat!
    z_jitter = n.math("MULTIPLY_ADD", per_scale, 0.055 * sc, z)
    low_flank = n.math("MULTIPLY", n.ramp(z_jitter, hip_z - 0.16 * sc, knee_z + 0.08 * sc), n.math("SUBTRACT", 1.0, head_mask))
    shank = n.ramp(z_jitter, knee_z + 0.08 * sc, knee_z - 0.12 * sc)
    taupe_mask = n.math("MAXIMUM", n.math("MAXIMUM", n.math("MULTIPLY", low_flank, 0.74), belly_zone), n.math("MULTIPLY", shank, 0.66))
    base = n.mix(taupe_mask, base, c_taupe)
    cheek_low = n.math("MULTIPLY", head_mask, n.ramp(nz, -0.05, -0.60))
    base = n.mix(n.math("MAXIMUM", n.math("MULTIPLY", cheek_low, 0.72), n.math("MULTIPLY", throat, 0.72)), base, c_bone)

    # Weathered pale keratin highlight on raised ceratopsian rosette bosses + armor scale rims!
    base = n.mix(n.math("MULTIPLY", ros_mask, 0.32), base, c_bone)
    base = bio.weathered_scale_rim(n, grv, n.math("MAXIMUM", dors_armor, ros_mask), base, c_bone, strength=0.34)

    # --- CRANIAL FRILL DISPLAY PIGMENTATION (SCALE-FRAGMENTED WEATHERED EARTHY SHIELD!) ---
    frill_pat = n.new("ShaderNodeTexNoise", Scale=3.8 * inv_sc, Detail=4.5, Roughness=0.66)
    n.link(bio.vec_scale(n, wcoords, 1.0, 0.72, 1.0, off), frill_pat.inputs["Vector"])
    frill_thr = n.math("MULTIPLY_ADD", per_scale, 0.075, frill_pat.outputs["Fac"])
    frill_col = n.mix(n.ramp(frill_thr, 0.46, 0.74), c_dorsal, c_accent)
    frill_col = n.mix(n.math("MULTIPLY", n.ramp(frill_veins.outputs["Fac"], 0.42, 0.76), 0.44), frill_col, c_pattern)
    frill_col = n.mix(n.math("MULTIPLY", n.ramp(gray_thr, 0.56, 0.78), 0.30), frill_col, c_warm_gray)
    frill_col = bio.weathered_scale_rim(n, grv, frill_mask, frill_col, c_bone, strength=0.22)
    ep_dark = n.ramp(rim_mask, 0.12, 0.48)
    ep_tip = n.ramp(rim_mask, 0.54, 0.88)
    frill_col = n.mix(n.math("MULTIPLY", ep_dark, 0.54), frill_col, c_pattern)
    frill_col = n.mix(n.math("MULTIPLY", ep_tip, 0.64), frill_col, c_bone)
    base = n.mix(frill_mask, base, frill_col)

    # Ground dust weathering on heavy elephantine feet
    dust = n.math("MULTIPLY", foot_mask, n.ramp(z, 0.18 * sc, 0.02 * sc))
    base = n.mix(n.math("MULTIPLY", dust, 0.28), base, (0.24, 0.20, 0.15, 1.0))

    # Deep dark inter-scale seams, dark recessed eyelid framing & vibrant Raptor ±20% per-scale life!
    skin_col = bio.apply_crevice_and_scale_variation(
        n, base, grv, per_scale, eye_mask,
        crevice_strength=0.42, eye_strength=0.50, var_amp=0.40, var_base=0.80,
    )

    # --- RUGOSE BONY HORN COLLARS & EPIJUGALS ---
    collar_col = n.mix(n.ramp(bone_rug.outputs["Fac"], 0.30, 0.72), c_keratin, c_warm_gray)
    skin_col = n.mix(boss_mask, skin_col, collar_col)

    # --- STRIATED KERATIN HORNS (DARK MINERALIZED BASE -> STRIATED SHAFT -> WORN IVORY TIPS!) ---
    horn_grad = n.ramp(horn_t, 0.10, 0.86)
    horn_col = n.mix(horn_grad, c_keratin, c_keratin_tip)
    groove_s = n.math("MULTIPLY", n.ramp(horn_striae.outputs["Fac"], 0.32, 0.72), n.math("MULTIPLY_ADD", horn_smooth, 0.38, 0.14))
    horn_col = n.mix(groove_s, horn_col, c_keratin)
    skin_col = n.mix(horn_mask, skin_col, horn_col)

    # --- HOOKED PARROT KERATIN BEAK (DARK WEATHERED HORN-UMBER WITH SUBTLE WORN CUTTING MARGIN!) ---
    c_beak_dark = tuple(_linear(v) for v in (0.14, 0.11, 0.085)) + (1.0,)
    c_beak_worn = tuple(_linear(v) for v in (0.34, 0.28, 0.21)) + (1.0,)
    beak_col = n.mix(n.ramp(beak_grain.outputs["Fac"], 0.28, 0.74), c_beak_dark, c_beak_worn)
    skin_col = n.mix(beak_mask, skin_col, beak_col)

    # --- ORAL MUCOSA (100% STRICTLY INSIDE MOUTH — ZERO CHEEK BLEED!) ---
    gum_col = n.mix(n.ramp(oral_n.outputs["Fac"], 0.30, 0.74), (0.20, 0.068, 0.060, 1.0), (0.10, 0.032, 0.030, 1.0))
    final_col = n.mix(oral_mask, skin_col, gum_col)
    n.link(final_col, bsdf.inputs["Base Color"])

    # --- CALIBRATED NORMAL RELIEF (MATCHING RAPTOR MICRO-RELIEF CLARITY!) ---
    bump = n.new("ShaderNodeBump")
    bump.inputs["Strength"].default_value = 0.86
    bump.inputs["Distance"].default_value = 0.0036 * sc
    n.link(h, bump.inputs["Height"])
    n.link(bump.outputs["Normal"], bsdf.inputs["Normal"])

    # --- CALIBRATED BIOLOGICAL ROUGHNESS (`Metallic = 0.0`) ---
    # Drier matte crevices (0.82) vs satin-leathery domes (0.62), leathery frill (0.62),
    # rugose horn collar (0.72), horn shaft grading from rough base (0.62) -> polished tip (0.34!),
    # hooked keratin beak (0.38 — kept crisp past skin_finish!), dusty soles (0.88), wet oral mucosa (0.34).
    rough = n.math("MULTIPLY_ADD", grv, -0.20, 0.82)
    rough = n.math("MULTIPLY_ADD", dors_armor, -0.035, rough)
    rough = bio.lerp_f(n, frill_mask, rough, 0.62)
    rough = bio.lerp_f(n, boss_mask, rough, 0.72)
    horn_r = n.math("MULTIPLY_ADD", horn_grad, -0.28, 0.62)
    rough = bio.lerp_f(n, horn_mask, rough, horn_r)
    rough = bio.lerp_f(n, beak_mask, rough, 0.38)
    rough = n.math("MULTIPLY_ADD", dust, 0.14, rough)
    rough = bio.lerp_f(n, oral_mask, rough, 0.34)
    n.link(n.math("ADD", rough, 0.0, clamp=True), bsdf.inputs["Roughness"])
    bsdf.inputs["Metallic"].default_value = 0.0
    return mat
