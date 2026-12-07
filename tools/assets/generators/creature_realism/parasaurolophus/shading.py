"""Multi-zone biological PBR shader for Creature Realism Parasaurolophus ("Coroa Ancestral").

Avoids uniform Voronoi entirely by combining two semantic vertex-color layers baked
from `cr_region` (with sharp lip boundaries and 6-ring Laplacian feathered skin transitions):
  - `CR_Zones`:  R = oral mucosa (crisp), G = eyelid/nostril, B = lower leg/foot, A = joint creases
  - `CR_Detail`: R = keratin duck-bill,   G = cranial crest,  B = crest dorsal keel rim, A = head mask

Blends 9 distinct biological tissues & scale regimes:
  1. Fine polygonal facial/cheek scales
  2. Ultra-fine concentric wrinkled eyelid & nostril skin
  3. Smooth longitudinally-ribbed crest hide (amber-ochre warmth + dark mineralized keel rim)
  4. Hadrosaur pebble-rosette dorsal/flank hide (medium polygonal clusters + scattered feature tubercles)
  5. Soft pleated cream-sand ventral throat & belly hide
  6. Finely wrinkled flexible joint skin (neck pleats, shoulder/elbow, groin/knee/hock)
  7. Tough pebbled lower leg & foot hide with subtle ground weathering near Z=0
  8. Striated dark-keratin hadrosaur duck-bill with paler worn tomial cutting margin
  9. Damp burgundy-rose oral mucosa (100% strictly inside the mouth!)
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
    REGION_CREST,
    REGION_CREST_RIM,
    REGION_FORE_FOOT_L,
    REGION_FORE_FOOT_R,
    REGION_HEAD,
    REGION_HIND_FOOT_L,
    REGION_HIND_FOOT_R,
    REGION_JAW,
)
from generators.creature_realism import skin_biology as bio
from generators.sculpt.bake import Nodes, color as _color, linear as _linear


def tag_highpoly_zones(hp_obj, landmarks, stage):
    """Write `CR_Zones` and `CR_Detail` semantic masks onto the high-poly Parasaurolophus."""
    mesh = hp_obj.data
    bm = bmesh.new()
    bm.from_mesh(mesh)
    reg_layer = bm.faces.layers.int.get("cr_region")
    z_layer = bm.loops.layers.color.get("CR_Zones") or bm.loops.layers.color.new("CR_Zones")
    d_layer = bm.loops.layers.color.get("CR_Detail") or bm.loops.layers.color.new("CR_Detail")

    bones = landmarks["bones"]
    sc = landmarks["scale"]
    n_verts = len(bm.verts)

    # CR_Zones: R=oral (crisp!), G=eyelid/nostril, B=foot, A=joints
    zr = np.zeros(n_verts, dtype=np.float64)
    zg = np.zeros(n_verts, dtype=np.float64)
    zb = np.zeros(n_verts, dtype=np.float64)
    za = np.zeros(n_verts, dtype=np.float64)
    # CR_Detail: R=beak keratin, G=crest, B=crest rim keel, A=head/jaw
    dr = np.zeros(n_verts, dtype=np.float64)
    dg = np.zeros(n_verts, dtype=np.float64)
    db = np.zeros(n_verts, dtype=np.float64)
    da = np.zeros(n_verts, dtype=np.float64)
    vcnt = np.zeros(n_verts, dtype=np.float64)

    foot_ids = {REGION_HIND_FOOT_L, REGION_HIND_FOOT_R, REGION_FORE_FOOT_L, REGION_FORE_FOOT_R}
    beak_ids = {REGION_BEAK_UPPER, REGION_BEAK_LOWER}
    crest_ids = {REGION_CREST, REGION_CREST_RIM}
    head_ids = {REGION_HEAD, REGION_JAW, *EYELID_NOSTRIL_REGIONS, *beak_ids, *crest_ids}

    for f in bm.faces:
        rid = f[reg_layer] if reg_layer is not None else 0
        r_oral = 1.0 if rid in ORAL_REGIONS else 0.0
        g_eye = 1.0 if rid in EYELID_NOSTRIL_REGIONS else 0.0
        b_foot = 1.0 if rid in foot_ids else 0.0
        r_beak = 1.0 if rid in beak_ids else 0.0
        g_crest = 1.0 if rid in crest_ids else 0.0
        b_rim = 1.0 if rid == REGION_CREST_RIM else 0.0
        a_head = 1.0 if rid in head_ids else 0.0
        for v in f.verts:
            idx = v.index
            zr[idx] = max(zr[idx], r_oral)
            zg[idx] += g_eye
            zb[idx] += b_foot
            dr[idx] += r_beak
            dg[idx] += g_crest
            db[idx] += b_rim
            da[idx] += a_head
            vcnt[idx] += 1.0

    inv_c = np.where(vcnt > 0.0, 1.0 / np.maximum(vcnt, 1.0), 0.0)
    zg *= inv_c
    zb *= inv_c
    dr *= inv_c
    dg *= inv_c
    db *= inv_c
    da *= inv_c

    # Joint centers for fine wrinkled joint skin (A channel of CR_Zones)
    n_mid = 0.5 * (bones["neck_01"][1] + bones["spine_02"][1])
    joints = [
        (n_mid.x, n_mid.y, n_mid.z - 0.04 * sc, 0.22 * sc),
    ]
    for suf in ("l", "r"):
        for bname, rad in (
            (f"thigh_{suf}", 0.12 * sc),
            (f"shin_{suf}", 0.10 * sc),
            (f"foot_{suf}", 0.08 * sc),
            (f"upperarm_{suf}", 0.09 * sc),
            (f"forearm_{suf}", 0.08 * sc),
            (f"hand_{suf}", 0.07 * sc),
        ):
            p = bones[bname][0]
            # Tuck shoulder/hip flexion creases slightly medially toward armpit/groin so outer deltoid & thigh keep crisp scales!
            inward = -0.045 * sc if suf == "l" else 0.045 * sc
            dx = inward if bname.startswith(("upperarm_", "thigh_")) else 0.0
            joints.append((p.x + dx, p.y, p.z - (0.04 * sc if bname.startswith("upperarm_") else 0.0), rad))

    for v in bm.verts:
        p = v.co
        aj = 0.0
        for jx, jy, jz, jr in joints:
            d2 = ((p.x - jx) ** 2 + (p.y - jy) ** 2 + (p.z - jz) ** 2) / (jr * jr)
            if d2 < 3.0:
                aj = max(aj, exp(-d2))
        za[v.index] = aj

    # 6-ring vectorized Laplacian feathering on skin transitions (keep oral R 100% razor-crisp!)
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
    dr = _feather(dr, 4)   # smooth organic beak keratin margin
    dg = _feather(dg, 18)  # ultra-smooth organic skull-to-crest skin gradient (no sharp forehead cut!)
    db = _feather(db, 12)  # silky dorsal crest keel rim gradient (no abrupt color band!)
    da = _feather(da, 5)

    for f in bm.faces:
        for lp in f.loops:
            idx = lp.vert.index
            lp[z_layer] = (float(zr[idx]), float(zg[idx]), float(zb[idx]), float(za[idx]))
            lp[d_layer] = (float(dr[idx]), float(dg[idx]), float(db[idx]), float(da[idx]))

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


def _blend_color(appearance, key, target, target_weight=0.45):
    """Balance recipe identity with rich, grounded AAA biological pigment calibration."""
    rec = _color(appearance, key)
    return tuple(
        (1.0 - target_weight) * s + target_weight * _linear(r)
        for s, r in zip(rec, target)
    ) + (1.0,)


def skin_material(appearance, landmarks, stage, seed=5202):
    """Multi-zone biological Parasaurolophus shader for 2048px Cycles OptiX baking."""
    mat = bpy.data.materials.new(f"Parasaurolophus_S{stage}_HP_Skin")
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

    # Semantic masks (`CR_Zones` & `CR_Detail`)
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
    beak_mask = n.ramp(d_rgb.outputs["Red"], 0.20, 0.72)
    crest_mask = n.ramp(d_rgb.outputs["Green"], 0.14, 0.68)
    rim_mask = n.ramp(d_rgb.outputs["Blue"], 0.16, 0.65)
    head_mask = n.ramp(detail.outputs["Alpha"], 0.15, 0.68)

    sc = landmarks["scale"]
    inv_sc = 1.0 / max(sc, 0.5)
    shift = (seed % 997) * 0.017
    off = (shift, shift * 0.61, shift * 0.37)
    ax = n.math("ABSOLUTE", x)

    # Organic 3D coordinate warp so scale fields follow living skin flow (exact Raptor technique!)
    wcoords = bio.organic_warp(n, coords, scale=9.2 * inv_sc, amp=0.015 * sc, detail=3.0)

    # Anatomical orientation masks (gate dorsal pigment above the knees so popliteal crease never turns green!)
    knee_z = landmarks["bones"]["shin_l"][0].z
    hip_z = landmarks["bones"]["thigh_l"][0].z
    sh_y = landmarks["bones"]["spine_02"][1].y
    neck_y0 = landmarks["bones"]["neck_02"][1].y
    dorsal_z_gate = n.math("MAXIMUM", head_mask, n.ramp(z, knee_z + 0.08 * sc, hip_z - 0.04 * sc))
    dorsal = n.math("MULTIPLY", n.ramp(nz, 0.06, 0.72), dorsal_z_gate)
    ventral = n.ramp(nz, -0.11, -0.72)
    neck_zone = n.math("MULTIPLY", n.ramp(y, neck_y0 - 0.08 * sc, neck_y0 + 0.14 * sc), n.ramp(y, sh_y + 0.12 * sc, sh_y - 0.14 * sc))
    throat = n.math("MULTIPLY", neck_zone, n.ramp(ny, -0.10, -0.74))
    nape = n.math("MULTIPLY", neck_zone, n.ramp(ny, 0.08, 0.68))
    belly_zone = n.math("MULTIPLY", ventral, n.math("SUBTRACT", 1.0, head_mask))
    throat_zone = n.math("MAXIMUM", belly_zone, throat)
    spine_ridge = n.math("MULTIPLY", n.ramp(ax, 0.092 * sc, 0.012 * sc), n.ramp(nz, 0.30, 0.82))
    crest_armor = n.math("MAXIMUM", nape, n.math("MULTIPLY", dorsal, n.ramp(z, hip_z - 0.04 * sc, hip_z + 0.14 * sc)))

    # --- RAPTOR-GRADE MULTI-ZONE BIOLOGICAL SCALE GENERATORS ---
    # 1. Fine snout pebbles transitioning into larger cheek/jaw polygonal scales
    snout_y = landmarks["skull_base"].y - landmarks["head_len"] * 0.55
    snout_m = n.math("MULTIPLY", head_mask, n.ramp(y, snout_y + 0.14 * sc, snout_y - 0.16 * sc))
    cheek_dome, cheek_grv, cheek_id = bio.voronoi_scales(
        n, bio.vec_scale(n, wcoords, 1.0, 0.76, 1.08, off), scale=84.0 * inv_sc, rand=0.76
    )
    snout_dome, snout_grv, snout_id = bio.voronoi_scales(
        n, bio.vec_scale(n, wcoords, 1.0, 0.86, 1.10, off), scale=154.0 * inv_sc, rand=0.82
    )
    face_dome = bio.lerp_f(n, snout_m, cheek_dome, snout_dome)
    face_grv = bio.lerp_f(n, snout_m, cheek_grv, snout_grv)
    face_id = n.mix(snout_m, cheek_id, snout_id)

    # 2. Swept shingled dorsal hadrosaur armor scales (anisotropic + SAW overlap, matching Raptor!)
    dors_dome, dors_grv, dors_id = bio.shingled_dorsal_scales(
        n, wcoords, off, scale=76.0 * inv_sc, saw_scale=16.5 * inv_sc, aniso=(1.28, 0.54, 0.88), rand=0.75
    )

    # 3. Athletic directional flank pebble-rosette scales + scattered hadrosaur feature tubercles!
    flank_dome, flank_grv, flank_id = bio.voronoi_scales(
        n, bio.vec_scale(n, wcoords, 1.0, 0.74, 1.08, off), scale=96.0 * inv_sc, rand=0.86
    )
    tub_vor = n.new("ShaderNodeTexVoronoi", _feature="F1", _voronoi_dimensions="3D")
    tub_vor.inputs["Scale"].default_value = 22.0 * inv_sc
    tub_vor.inputs["Randomness"].default_value = 0.90
    n.link(wcoords, tub_vor.inputs["Vector"])
    tub_spot = n.ramp(tub_vor.outputs["Distance"], 0.22, 0.04)

    # 4. Crisp ribbed transverse ventral throat & belly reptile scute bands (Raptor signature!)
    belly_dome, belly_grv, _ = bio.ventral_scute_bands(
        n, x, y, z, wcoords, off, band_scale=21.0 * inv_sc, seg_scale=72.0 * inv_sc, z_tilt=-0.72
    )

    # 5. Ultra-fine wrinkled joint & eyelid skin (micro-pebbles + deep flexion creases)
    joint_h, fine_grv, _ = bio.joint_wrinkles(
        n, coords, wcoords, off, fine_scale=248.0 * inv_sc, crease_scale=42.0 * inv_sc
    )

    # 6. Longitudinal vascular ribbed cranial crest hide with fine tight scale grain
    crest_striae = n.new("ShaderNodeTexWave", _wave_type="BANDS", _bands_direction="X", Scale=34.0 * inv_sc, Distortion=2.4, Detail=2.5)
    n.link(bio.vec_scale(n, coords, 1.6, 0.25, 0.40, off), crest_striae.inputs["Vector"])
    crest_h = n.math("ADD", n.math("MULTIPLY", face_dome, 0.52), n.math("MULTIPLY", crest_striae.outputs["Fac"], 0.34))

    # 7. Dorsal toe scute bands & dorsal ridge osteoderms
    toe_scute = n.new("ShaderNodeTexWave", _wave_type="BANDS", _bands_direction="Y", Scale=32.0 * inv_sc, Distortion=1.1)
    n.link(bio.vec_scale(n, coords, 0.16, 1.0, 0.20, off), toe_scute.inputs["Vector"])
    on_toes = n.math("MULTIPLY", foot_mask, n.math("MULTIPLY", n.ramp(z, 0.12 * sc, 0.05 * sc), n.ramp(nz, 0.18, 0.72)))
    toe_band_h = n.math("POWER", n.ramp(toe_scute.outputs["Fac"], 0.08, 0.72), 0.50)
    osteo_dome, _, _ = bio.voronoi_scales(n, bio.vec_scale(n, coords, 0.80, 0.52, 1.0, off), scale=44.0 * inv_sc, rand=0.72)

    # 8. Striated keratin duck-bill (longitudinal keratin growth grain, ZERO scales!)
    beak_grain = n.new("ShaderNodeTexNoise", Scale=68.0 * inv_sc, Detail=5.0, Roughness=0.58)
    n.link(bio.vec_scale(n, coords, 2.2, 0.45, 1.1, off), beak_grain.inputs["Vector"])

    # --- BLEND SCALE HEIGHT & GROOVE SEAMLESSLY BY ANATOMICAL ZONE ---
    h = flank_dome
    grv = flank_grv
    # Raised hadrosaur feature tubercles on upper flanks & dorsum
    tub_mask = n.math("MULTIPLY", tub_spot, n.ramp(nz, -0.10, 0.48))
    h = n.math("ADD", h, n.math("MULTIPLY", tub_mask, 0.26))
    h = bio.lerp_f(n, head_mask, h, face_dome)
    grv = bio.lerp_f(n, head_mask, grv, face_grv)
    h = bio.lerp_f(n, crest_armor, h, dors_dome)
    grv = bio.lerp_f(n, crest_armor, grv, dors_grv)
    h = bio.lerp_f(n, crest_mask, h, crest_h)
    grv = bio.lerp_f(n, crest_mask, grv, n.math("MULTIPLY_ADD", face_grv, 0.55, 0.45))
    h = bio.lerp_f(n, throat_zone, h, belly_dome)
    grv = bio.lerp_f(n, throat_zone, grv, belly_grv)
    h = bio.lerp_f(n, on_toes, h, toe_band_h)
    grv = bio.lerp_f(n, on_toes, grv, n.ramp(toe_scute.outputs["Fac"], 0.03, 0.25))
    h = bio.lerp_f(n, n.math("MAXIMUM", joint_mask, eye_mask), h, joint_h)
    grv = bio.lerp_f(n, n.math("MAXIMUM", joint_mask, eye_mask), grv, fine_grv)
    h = n.math("ADD", h, n.math("MULTIPLY", n.math("MULTIPLY", spine_ridge, osteo_dome), 0.30))
    # Tactile micro-skin grain pores on every scale dome (Raptor hyperrealism pass!)
    h = bio.micro_pores(n, coords, h, inv_sc=inv_sc, scale=330.0, weight=0.075)
    # Keratin duck-bill replaces scales with sleek striated keratin
    h = bio.lerp_f(n, beak_mask, h, n.math("MULTIPLY", beak_grain.outputs["Fac"], 0.56))
    grv = bio.lerp_f(n, beak_mask, grv, 0.92)
    # Oral mucosa: damp fleshy soft palate/gums (ZERO scales!)
    oral_n = n.new("ShaderNodeTexNoise", Scale=42.0 * inv_sc, Detail=3.5)
    n.link(coords, oral_n.inputs["Vector"])
    h = bio.lerp_f(n, oral_mask, h, n.math("MULTIPLY", oral_n.outputs["Fac"], 0.32))

    # --- RAPTOR-CALIBRATED "COROA ANCESTRAL" HYPERREALISTIC PIGMENTATION ---
    # Deep charcoal-moss dark islands breaking crisply at individual scale edges against warm
    # olive-ochre flanks, weathered warm bone-taupe throat/belly, and amber-ochre cranial crest!
    c_dark_moss = _blend_color(appearance, "dorsal", (0.14, 0.21, 0.13), 0.52)
    c_olive = _blend_color(appearance, "flank", (0.44, 0.41, 0.25), 0.48)
    c_taupe = _blend_color(appearance, "belly", (0.54, 0.48, 0.37), 0.52)
    c_bone = _blend_color(appearance, "belly", (0.68, 0.62, 0.48), 0.55)
    c_pattern = _blend_color(appearance, "pattern", (0.12, 0.11, 0.08), 0.50)
    c_accent = _blend_color(appearance, "accent", (0.64, 0.44, 0.18), 0.40)
    c_keratin = tuple(_linear(v) for v in (0.14, 0.11, 0.085)) + (1.0,)
    c_keratin_tip = tuple(_linear(v) for v in (0.31, 0.26, 0.19)) + (1.0,)

    scale_id = n.mix(head_mask, flank_id, face_id)
    scale_id = n.mix(crest_armor, scale_id, dors_id)
    id_sep = n.new("ShaderNodeSeparateColor")
    n.link(scale_id, id_sep.inputs["Color"])
    per_scale = id_sep.outputs["Red"]

    # Diagonal flowing scale-fragmented pigment islands + fine facial mosaic + organic tail bands!
    tail_y0 = landmarks["bones"]["tail_01"][1].y
    tail_y1 = landmarks["bones"]["tail_03"][1].y
    island = bio.scale_fragmented_islands(
        n, coords, wcoords, y, head_mask, per_scale,
        inv_sc=inv_sc, body_scale=5.2, face_scale=30.0, band_scale=3.2,
        tail_y0=tail_y0, tail_y1=tail_y1, tilt_z=-0.43, frag_amp=0.085, lo=0.48, hi=0.60,
    )
    # Dorsal canopy carries rich dark forest-moss islands sweeping into warm olive-ochre lower flanks
    base = n.mix(island, c_dark_moss, c_olive)

    # Organic broken saddle/flank tiger stripes modulated by scale boundaries
    band_w = n.new("ShaderNodeTexWave", _wave_type="BANDS", _bands_direction="Y", Scale=2.8 * inv_sc, Distortion=4.4, Detail=2.5)
    n.link(bio.vec_scale(n, wcoords, 0.85, 1.0, 0.75, off), band_w.inputs["Vector"])
    above_belly = n.ramp(nz, -0.22, 0.34)
    band_thr = n.math("MULTIPLY_ADD", per_scale, 0.075, band_w.outputs["Fac"])
    band_m = n.math(
        "MULTIPLY",
        n.ramp(band_thr, 0.48, 0.76),
        n.math("MULTIPLY", appearance.get("band_strength", 0.42) * 0.82, n.math("MULTIPLY", above_belly, n.math("SUBTRACT", 1.0, head_mask))),
    )
    base = n.mix(band_m, base, c_pattern)

    # Natural countershading: scale-feathered warm taupe on lower flanks/shanks/belly, bright bone-cream on jaw/throat!
    z_jitter = n.math("MULTIPLY_ADD", per_scale, 0.045 * sc, z)
    low_flank = n.math("MULTIPLY", n.ramp(z_jitter, hip_z - 0.14 * sc, knee_z + 0.08 * sc), n.math("SUBTRACT", 1.0, head_mask))
    shank = n.ramp(z_jitter, knee_z + 0.10 * sc, knee_z - 0.12 * sc)
    taupe_mask = n.math("MAXIMUM", n.math("MAXIMUM", n.math("MULTIPLY", low_flank, 0.78), belly_zone), n.math("MULTIPLY", shank, 0.72))
    base = n.mix(taupe_mask, base, c_taupe)
    cheek_low = n.math("MULTIPLY", head_mask, n.ramp(nz, -0.02, -0.58))
    bone_mask = n.math("MAXIMUM", n.math("MULTIPLY", cheek_low, 0.85), n.math("MULTIPLY", throat, 0.75))
    base = n.mix(bone_mask, base, c_bone)

    # Weathered pale keratin rims along dorsal armor scales, nape shingles & raised feature tubercles!
    base = bio.weathered_scale_rim(n, grv, n.math("MAXIMUM", crest_armor, tub_mask), base, c_bone, strength=0.34)

    # Cranial Crest: warm regal amber-ochre glow, lengthwise vascular streaks & subtle darkened dorsal keel rim!
    crest_col = n.mix(0.60, base, c_accent)
    crest_col = n.mix(n.math("MULTIPLY", n.ramp(crest_striae.outputs["Fac"], 0.32, 0.82), 0.36), crest_col, c_pattern)
    rim_amt = n.math("MULTIPLY", rim_mask, 0.38 if stage >= 1 else 0.14)
    crest_col = n.mix(rim_amt, crest_col, c_pattern)
    base = n.mix(crest_mask, base, crest_col)

    # Ground dust patina on lower feet near Z=0
    dust = n.math("MULTIPLY", foot_mask, n.ramp(z, 0.16 * sc, 0.02 * sc))
    base = n.mix(n.math("MULTIPLY", dust, 0.24), base, (0.26, 0.22, 0.16, 1.0))

    # Deep dark inter-scale seams, dark recessed eyelid framing & vibrant Raptor ±21% per-scale life!
    skin_col = bio.apply_crevice_and_scale_variation(
        n, base, grv, per_scale, eye_mask,
        crevice_strength=0.40, eye_strength=0.50, var_amp=0.42, var_base=0.79,
    )

    # Keratin Duck-Bill: dark horn-umber base graduating to weathered paler worn cutting rim!
    beak_col = n.mix(n.ramp(beak_grain.outputs["Fac"], 0.28, 0.76), c_keratin, c_keratin_tip)
    beak_edge = n.ramp(nz, 0.25, -0.35)
    beak_col = n.mix(n.math("MULTIPLY", beak_edge, 0.35), beak_col, c_keratin_tip)
    skin_col = n.mix(beak_mask, skin_col, beak_col)

    # Oral Mucosa (100% strictly inside mouth via crisp `oral_mask`!)
    gum_col = n.mix(n.ramp(oral_n.outputs["Fac"], 0.30, 0.74), (0.20, 0.070, 0.062, 1.0), (0.11, 0.036, 0.034, 1.0))
    final_col = n.mix(oral_mask, skin_col, gum_col)
    n.link(final_col, bsdf.inputs["Base Color"])

    # --- CALIBRATED NORMAL RELIEF (MATCHING RAPTOR'S 0.83 MICRO-RELIEF STRENGTH!) ---
    bump = n.new("ShaderNodeBump")
    bump.inputs["Strength"].default_value = 0.84
    bump.inputs["Distance"].default_value = 0.0033 * sc
    n.link(h, bump.inputs["Height"])
    n.link(bump.outputs["Normal"], bsdf.inputs["Normal"])

    # --- CALIBRATED BIOLOGICAL ROUGHNESS (`Metallic = 0.0`) ---
    # Drier matte crevices (0.80) vs satin-leathery scale domes (0.61), ribbed crest (0.56),
    # keratin bill (0.38 — kept crisp past skin_finish!), dusty soles (0.88), wet oral mucosa (0.34).
    rough = n.math("MULTIPLY_ADD", grv, -0.19, 0.80)
    rough = n.math("MULTIPLY_ADD", crest_armor, -0.035, rough)
    rough = bio.lerp_f(n, crest_mask, rough, 0.56)
    rough = bio.lerp_f(n, rim_mask, rough, 0.44)
    rough = bio.lerp_f(n, beak_mask, rough, 0.38)
    rough = n.math("MULTIPLY_ADD", dust, 0.16, rough)
    rough = bio.lerp_f(n, oral_mask, rough, 0.34)
    n.link(n.math("ADD", rough, 0.0, clamp=True), bsdf.inputs["Roughness"])
    bsdf.inputs["Metallic"].default_value = 0.0
    return mat
