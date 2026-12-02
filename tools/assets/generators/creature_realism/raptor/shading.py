"""Region-specific biological PBR shaders for the High-Poly Raptor (CR02).

Strictly avoids a single uniform Voronoi across the creature. Instead, uses
exact semantic vertex-color region masks (`CR_Zones`) baked from the quad cage's
anatomical face IDs to blend 7 distinct biological scale/skin zones:
  1. Fine polygonal labial & facial armor scales (snout, lips, brow)
  2. Ultra-fine concentric wrinkled eyelid skin (recessed orbital folds)
  3. Larger directional keeled dorsal scutes & raised osteoderms (nape/back/tail)
  4. Medium flow-aligned muscular flank scales with organic forest predator camo
  5. Broad smooth transverse ventral throat & belly plates
  6. Fine wrinkled flexible joint skin (throat curve, armpit, groin, knee, ankle)
  7. Transverse avian/reptilian metatarsus & toe scutes + pebbly plantar pads

Oral cavity (gums/palate/throat/tongue), teeth, grooved claws, and dedicated
wet multi-layered reptilian eyes each receive calibrated biological PBR roughness
with zero baked directional lighting and zero plastic/metallic sheen.
"""

from math import exp
import bmesh
import bpy
import numpy as np

from generators.sculpt.bake import Nodes, color as _color, linear as _linear, new_image, pack, store
from .topology import (
    REGION_EYELID,
    REGION_FOOT_L,
    REGION_FOOT_R,
    REGION_HEAD,
    REGION_JAW,
    REGION_NOSTRIL,
    REGION_ORAL_LOWER,
    REGION_ORAL_THROAT,
    REGION_ORAL_UPPER,
)

# 2048 px main skin/oral/keratin maps (unlocked by the 4x owner-authorized asset budget!)
BODY_TEX_SIZE = 2048
EYE_TEX_SIZE = 512


def tag_highpoly_zones(hp_obj):
    """Write exact anatomical region masks into color attribute `CR_Zones` on the high-poly mesh.

    Channels:
      R = oral cavity mucosa (palate, gums, oral floor, throat) -> 1.0 strictly inside mouth
      G = eyelid & nostril delicate skin -> 1.0 around orbital folds & nostrils
      B = foot/metatarsus/toe scutes & plantar pads -> 1.0 on lower leg & feet
      A = flexible joint crease zones -> 1.0 at throat fold, armpits, groin, knees, ankles
    """
    mesh = hp_obj.data
    bm = bmesh.new()
    bm.from_mesh(mesh)
    reg_layer = bm.faces.layers.int.get("cr_region")
    col_layer = bm.loops.layers.color.get("CR_Zones") or bm.loops.layers.color.new("CR_Zones")

    oral_ids = {REGION_ORAL_UPPER, REGION_ORAL_LOWER, REGION_ORAL_THROAT}
    eye_ids = {REGION_EYELID, REGION_NOSTRIL}
    foot_ids = {REGION_FOOT_L, REGION_FOOT_R}

    # Joint centers for flexible fine-wrinkle skin mask (A channel).
    joints = (
        (0.0, -0.60, 1.38, 0.14),    # neck throat curve
        (0.15, -0.35, 1.02, 0.10),   # armpit L
        (-0.15, -0.35, 1.02, 0.10),  # armpit R
        (0.16, 0.16, 0.88, 0.12),    # groin L
        (-0.16, 0.16, 0.88, 0.12),   # groin R
        (0.18, 0.12, 0.70, 0.09),    # knee L
        (-0.18, 0.12, 0.70, 0.09),   # knee R
        (0.17, 0.44, 0.28, 0.07),    # ankle L
        (-0.17, 0.44, 0.28, 0.07),   # ankle R
    )

    # Build per-vertex values first so we can softly blur G (eyelid) and B (foot) transitions
    # across high-poly rings while keeping R (oral cavity lip line) 100% crisp!
    n_verts = len(bm.verts)
    vr = np.zeros(n_verts, dtype=np.float64)
    vg = np.zeros(n_verts, dtype=np.float64)
    vb = np.zeros(n_verts, dtype=np.float64)
    va = np.zeros(n_verts, dtype=np.float64)
    vcnt = np.zeros(n_verts, dtype=np.float64)

    for f in bm.faces:
        rid = f[reg_layer] if reg_layer is not None else 0
        r_oral = 1.0 if rid in oral_ids else 0.0
        g_eye = 1.0 if rid in eye_ids else 0.0
        b_foot = 1.0 if rid in foot_ids else 0.0
        for v in f.verts:
            idx = v.index
            vr[idx] = max(vr[idx], r_oral)
            vg[idx] += g_eye
            vb[idx] += b_foot
            vcnt[idx] += 1.0
    inv_c = np.where(vcnt > 0.0, 1.0 / np.maximum(vcnt, 1.0), 0.0)
    vg *= inv_c
    vb *= inv_c

    for v in bm.verts:
        p = v.co
        a_joint = 0.0
        for jx, jy, jz, jr in joints:
            d2 = ((p.x - jx) ** 2 + (p.y - jy) ** 2 + (p.z - jz) ** 2) / (jr * jr)
            if d2 < 3.0:
                a_joint = max(a_joint, exp(-d2))
        va[v.index] = a_joint

    # Feather G (eyelid/nostril) & B (foot) transitions across 6 high-poly rings -> ZERO hard border!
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
    for _ in range(6):
        acc_g = np.zeros(n_verts, dtype=np.float64)
        acc_b = np.zeros(n_verts, dtype=np.float64)
        np.add.at(acc_g, src, vg[dst])
        np.add.at(acc_b, src, vb[dst])
        vg = 0.35 * vg + 0.65 * (acc_g * inv_d)
        vb = 0.35 * vb + 0.65 * (acc_b * inv_d)

    for f in bm.faces:
        for lp in f.loops:
            idx = lp.vert.index
            lp[col_layer] = (float(vr[idx]), float(vg[idx]), float(vb[idx]), float(va[idx]))

    bm.to_mesh(mesh)
    bm.free()
    mesh.update()


def _vec_scale(n, vec, sx, sy, sz, offset=(0.0, 0.0, 0.0)):
    node = n.new("ShaderNodeVectorMath", _operation="MULTIPLY_ADD")
    n.link(vec, node.inputs[0])
    node.inputs[1].default_value = (sx, sy, sz)
    node.inputs[2].default_value = offset
    return node.outputs[0]


def _voronoi_cell(n, vec, scale, rand=0.82):
    """Return (edge_distance_ramp_dome, cell_f1_id) for crisp reptile scales."""
    edge = n.new("ShaderNodeTexVoronoi", _feature="DISTANCE_TO_EDGE", _voronoi_dimensions="3D")
    edge.inputs["Scale"].default_value = scale
    edge.inputs["Randomness"].default_value = rand
    n.link(vec, edge.inputs["Vector"])

    f1 = n.new("ShaderNodeTexVoronoi", _feature="F1", _voronoi_dimensions="3D")
    f1.inputs["Scale"].default_value = scale
    f1.inputs["Randomness"].default_value = rand
    n.link(vec, f1.inputs["Vector"])

    groove = n.ramp(edge.outputs["Distance"], 0.0, 0.14)
    dome = n.math("POWER", groove, 0.52)
    return dome, groove, f1.outputs["Color"]


def _forest_color(appearance, key, target):
    """Keep recipe hue variation inside the charcoal, olive and taupe reference palette."""
    recipe = _color(appearance, key)
    return tuple(0.17 * source + 0.83 * _linear(reference)
                 for source, reference in zip(recipe, target)) + (1.0,)


def _moss_pigment(n, coords, warped, y, head, scale_variation):
    """Pigment islands share diagonal body flow and separate into bands along the tail."""
    body_noise = n.new("ShaderNodeTexNoise", Scale=5.7, Detail=2.1, Roughness=0.62)
    flow = n.new("ShaderNodeVectorMath", _operation="MULTIPLY_ADD")
    n.link(warped, flow.inputs[0])
    flow.inputs[1].default_value = (1.2, 0.78, 1.35)
    # Tilt the longitudinal sampling axis so the olive islands sweep over the ribs and thigh.
    split = n.new("ShaderNodeSeparateXYZ")
    n.link(warped, split.inputs[0])
    tilt = n.new("ShaderNodeCombineXYZ")
    n.link(n.math("MULTIPLY", split.outputs["Z"], -0.43), tilt.inputs["Y"])
    n.link(tilt.outputs[0], flow.inputs[2])
    n.link(flow.outputs[0], body_noise.inputs["Vector"])

    face_noise = n.new("ShaderNodeTexNoise", Scale=32.0, Detail=1.7, Roughness=0.65)
    n.link(_vec_scale(n, warped, 0.86, 1.0, 0.78), face_noise.inputs["Vector"])
    mosaic = n.mix(head, body_noise.outputs["Color"], face_noise.outputs["Color"])
    intensity = n.new("ShaderNodeRGBToBW")
    n.link(mosaic, intensity.inputs["Color"])

    # Color boundaries fragment at the scale level without resembling stamped spots.
    threshold = n.math("MULTIPLY_ADD", scale_variation, 0.075, intensity.outputs[0])
    island = n.ramp(threshold, 0.50, 0.61)
    bands = n.new("ShaderNodeTexWave", _wave_type="BANDS", _bands_direction="Y",
                  Scale=3.7, Distortion=4.2, Detail=2.6)
    n.link(_vec_scale(n, coords, 0.85, 1.0, 0.75), bands.inputs["Vector"])
    bands = n.ramp(bands.outputs["Fac"], 0.31, 0.75)
    tail = n.ramp(y, 0.39, 1.15)
    tail_pigment = n.math("MULTIPLY", bands, n.math("MULTIPLY_ADD", island, 0.42, 0.56))
    return n.math("MULTIPLY_ADD", tail, n.math("SUBTRACT", tail_pigment, island), island)


def skin_material(appearance, landmarks, seed=1701):
    """Multi-zone biological reptilian skin & oral mucosa shader for Cycles 2048 px baking."""
    mat = bpy.data.materials.new("Raptor_CR_HighPoly_Skin")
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

    # Read exact semantic masks (`R`=oral, `G`=eyelid/nostril, `B`=foot/toe, `A`=joints)
    zones = n.new("ShaderNodeAttribute", _attribute_name="CR_Zones")
    z_rgb = n.new("ShaderNodeSeparateColor")
    n.link(zones.outputs["Color"], z_rgb.inputs["Color"])
    oral_mask = n.ramp(z_rgb.outputs["Red"], 0.18, 0.65)
    eye_skin_mask = n.ramp(z_rgb.outputs["Green"], 0.15, 0.65)
    foot_mask = n.ramp(z_rgb.outputs["Blue"], 0.15, 0.65)
    joint_mask = n.ramp(zones.outputs["Alpha"], 0.15, 0.85)

    shift = (seed % 997) * 0.017
    off = (shift, shift * 0.61, shift * 0.37)
    ax = n.math("ABSOLUTE", x)

    # Organic spatial warp so scale rows and stripes never look mathematically rigid!
    micro_warp = n.new("ShaderNodeTexNoise")
    micro_warp.inputs["Scale"].default_value = 9.5
    micro_warp.inputs["Detail"].default_value = 3.0
    n.link(coords, micro_warp.inputs["Vector"])
    warped = n.new("ShaderNodeVectorMath", _operation="MULTIPLY_ADD")
    n.link(micro_warp.outputs["Color"], warped.inputs[0])
    warped.inputs[1].default_value = (0.014, 0.014, 0.014)
    n.link(coords, warped.inputs[2])
    wcoords = warped.outputs[0]

    # --- ANATOMICAL REGION MASKS ---
    head_mask = n.ramp(y, -0.72, -0.88)
    dorsal = n.ramp(nz, 0.08, 0.74)
    ventral = n.ramp(nz, -0.11, -0.74)
    neck = n.math("MULTIPLY", n.ramp(y, -0.84, -0.66), n.ramp(y, -0.36, -0.55))
    nape = n.math("MULTIPLY", neck, n.ramp(ny, 0.08, 0.69))
    throat = n.math("MULTIPLY", neck, n.ramp(ny, -0.12, -0.76))
    spine_ridge = n.math("MULTIPLY", n.ramp(ax, 0.068, 0.008), n.ramp(nz, 0.30, 0.82))
    # Belly scales stay off the head snout/jaw (head gets labial/facial scales instead!)
    belly_zone = n.math("MULTIPLY", ventral, n.math("SUBTRACT", 1.0, head_mask))
    throat_zone = n.math("MAXIMUM", belly_zone, throat)

    lip_height = landmarks["mouth_corner"].z
    brow_line = n.math("MULTIPLY_ADD", y, 0.32, lip_height + 0.465)
    brow_distance = n.math("ABSOLUTE", n.math("SUBTRACT", z, brow_line))
    brow_band = n.math("MULTIPLY", head_mask, n.ramp(brow_distance, 0.035, 0.014))
    crest = n.math("MAXIMUM", nape, n.math("MULTIPLY", dorsal, n.ramp(z, 1.15, 1.30)))

    # --- 7 REGION-SPECIFIC BIOLOGICAL SCALE GENERATORS ---
    # Larger scales along the jaw and brow break up the fine irregular snout pebbles.
    cheek_scale, cheek_groove, cheek_id = _voronoi_cell(
        n, _vec_scale(n, wcoords, 1.0, 0.74, 1.08, off), scale=75.0, rand=0.76
    )
    snout_scale, snout_groove, snout_id = _voronoi_cell(
        n, _vec_scale(n, wcoords, 1.0, 0.86, 1.10, off), scale=156.0, rand=0.82
    )
    snout = n.ramp(y, -0.96, -1.20)
    # Coarse dorsal armor is swept back and narrow across the animal.
    dors_dome, dors_grv, dors_id = _voronoi_cell(
        n, _vec_scale(n, wcoords, 1.32, 0.51, 0.88, off), scale=81.0, rand=0.74
    )
    brow_dome, brow_grv, brow_id = _voronoi_cell(
        n, _vec_scale(n, wcoords, 0.72, 1.19, 0.69, off), scale=76.0, rand=0.58
    )
    sweep = n.new("ShaderNodeTexWave", _wave_type="BANDS", _bands_direction="Y",
                  _wave_profile="SAW", Scale=17.0, Distortion=2.0, Detail=2.0)
    n.link(_vec_scale(n, wcoords, 1.0, 0.86, 1.40), sweep.inputs["Vector"])
    dors_dome = n.math("MULTIPLY", dors_dome,
                       n.math("MULTIPLY_ADD", sweep.outputs["Fac"], 0.28, 0.74))
    # 3. Medium athletic flank scales (teardrop pebble flow!)
    flank_dome, flank_grv, flank_id = _voronoi_cell(
        n, _vec_scale(n, wcoords, 1.0, 0.74, 1.08, off), scale=94.0, rand=0.87
    )
    # 4. Broad transverse ventral throat & belly plates (clean reptile scute bands!)
    belly_wave = n.new("ShaderNodeTexWave", _wave_type="BANDS", _bands_direction="Y")
    belly_wave.inputs["Scale"].default_value = 22.0
    belly_wave.inputs["Distortion"].default_value = 2.4
    belly_wave.inputs["Detail"].default_value = 2.0
    belly_axis = n.new("ShaderNodeCombineXYZ")
    n.link(x, belly_axis.inputs["X"])
    n.link(n.math("MULTIPLY_ADD", z, -0.76, y), belly_axis.inputs["Y"])
    n.link(z, belly_axis.inputs["Z"])
    n.link(belly_axis.outputs[0], belly_wave.inputs["Vector"])
    belly_dome = n.math("POWER", n.ramp(belly_wave.outputs["Fac"], 0.08, 0.72), 0.55)
    belly_grv = n.ramp(belly_wave.outputs["Fac"], 0.02, 0.22)
    segment_dome, segment_grv, _ = _voronoi_cell(
        n, _vec_scale(n, wcoords, 0.99, 0.91, 1.06, off), scale=69.0, rand=0.71
    )
    belly_dome = n.math("MULTIPLY", belly_dome,
                        n.math("MULTIPLY_ADD", segment_dome, 0.36, 0.64))
    belly_grv = n.math("MULTIPLY", belly_grv,
                       n.math("MULTIPLY_ADD", segment_grv, 0.35, 0.65))
    # 5. Ultra-fine wrinkled joint & eyelid skin (granular micro-pebble + flexion creases!)
    fine_dome, fine_grv, _ = _voronoi_cell(
        n, _vec_scale(n, wcoords, 1.0, 1.0, 1.0, off), scale=265.0, rand=0.90
    )
    crease_wave = n.new("ShaderNodeTexWave", _wave_type="BANDS", _bands_direction="Z")
    crease_wave.inputs["Scale"].default_value = 46.0
    crease_wave.inputs["Distortion"].default_value = 5.5
    crease_wave.inputs["Detail"].default_value = 3.0
    n.link(coords, crease_wave.inputs["Vector"])
    joint_h = n.math("ADD", n.math("MULTIPLY", fine_dome, 0.55),
                     n.math("MULTIPLY", crease_wave.outputs["Fac"], 0.45))
    # 6. Avian/reptilian transverse metatarsus (horizontal along Z on front of ankle) &
    # dorsal toe scutes (horizontal along Y on tops of toes) + pebbled lateral/plantar foot scales!
    toe_scute = n.new("ShaderNodeTexWave", _wave_type="BANDS", _bands_direction="Y")
    toe_scute.inputs["Scale"].default_value = 34.0
    toe_scute.inputs["Distortion"].default_value = 1.1
    n.link(_vec_scale(n, coords, 0.15, 1.0, 0.20, off), toe_scute.inputs["Vector"])
    meta_scute = n.new("ShaderNodeTexWave", _wave_type="BANDS", _bands_direction="Z")
    meta_scute.inputs["Scale"].default_value = 28.0
    meta_scute.inputs["Distortion"].default_value = 1.0
    n.link(_vec_scale(n, coords, 0.15, 0.25, 1.0, off), meta_scute.inputs["Vector"])

    on_toes = n.math("MULTIPLY", foot_mask, n.math("MULTIPLY", n.ramp(z, 0.085, 0.045), n.ramp(nz, 0.20, 0.72)))
    metatarsus = n.math("MULTIPLY", n.ramp(z, 0.056, 0.102), n.ramp(z, 0.345, 0.260))
    on_meta_front = n.math("MULTIPLY", metatarsus, n.ramp(ny, -0.10, -0.68))
    sole_mask = n.math("MULTIPLY", foot_mask, n.ramp(nz, -0.10, -0.58))
    toe_band_h = n.math("POWER", n.ramp(toe_scute.outputs["Fac"], 0.08, 0.72), 0.50)
    meta_band_h = n.math("POWER", n.ramp(meta_scute.outputs["Fac"], 0.08, 0.72), 0.50)
    # 7. Dorsal osteoderm micro-ridge detail along spine crest
    osteo_dome, _, _ = _voronoi_cell(n, _vec_scale(n, coords, 0.8, 0.52, 1.0, off), scale=44.0, rand=0.72)

    # --- BLEND SCALE HEIGHT & GROOVE SEAMLESSLY BY ANATOMICAL ZONE ---
    def _lerp_f(fac, a, b):
        return n.math("ADD", n.math("MULTIPLY", a, n.math("SUBTRACT", 1.0, fac)),
                      n.math("MULTIPLY", b, fac))

    face_dome = _lerp_f(snout, cheek_scale, snout_scale)
    face_grv = _lerp_f(snout, cheek_groove, snout_groove)
    face_id = n.mix(snout, cheek_id, snout_id)
    h = flank_dome
    grv = flank_grv
    h = _lerp_f(head_mask, h, face_dome)
    grv = _lerp_f(head_mask, grv, face_grv)
    h = _lerp_f(crest, h, dors_dome)
    grv = _lerp_f(crest, grv, dors_grv)
    h = _lerp_f(brow_band, h, brow_dome)
    grv = _lerp_f(brow_band, grv, brow_grv)
    h = _lerp_f(throat_zone, h, belly_dome)
    grv = _lerp_f(throat_zone, grv, belly_grv)
    # Foot sides keep crisp pebbled reptile scales; front of metatarsus & dorsal toes get clean scute plates!
    h = _lerp_f(on_meta_front, h, meta_band_h)
    grv = _lerp_f(on_meta_front, grv, n.ramp(meta_scute.outputs["Fac"], 0.03, 0.25))
    h = _lerp_f(on_toes, h, toe_band_h)
    grv = _lerp_f(on_toes, grv, n.ramp(toe_scute.outputs["Fac"], 0.03, 0.25))
    h = _lerp_f(sole_mask, h, fine_dome)
    h = _lerp_f(n.math("MAXIMUM", joint_mask, eye_skin_mask), h, joint_h)
    grv = _lerp_f(n.math("MAXIMUM", joint_mask, eye_skin_mask), grv, fine_grv)
    # Emphasize raised osteoderm scute caps along dorsal ridge!
    h = n.math("ADD", h, n.math("MULTIPLY", n.math("MULTIPLY", spine_ridge, osteo_dome), 0.31))

    # Micro-skin grain pores on top of scales so nothing ever reads smooth/plastic!
    micro_grain = n.new("ShaderNodeTexNoise")
    micro_grain.inputs["Scale"].default_value = 340.0
    micro_grain.inputs["Detail"].default_value = 4.0
    n.link(coords, micro_grain.inputs["Vector"])
    h = n.math("ADD", h, n.math("MULTIPLY", micro_grain.outputs["Fac"], 0.07))

    # Oral mucosa relief (soft fleshy ridges on palate, smooth wet gums — ZERO reptile scales!)
    oral_noise = n.new("ShaderNodeTexNoise")
    oral_noise.inputs["Scale"].default_value = 48.0
    oral_noise.inputs["Detail"].default_value = 4.0
    n.link(coords, oral_noise.inputs["Vector"])
    h = _lerp_f(oral_mask, h, n.math("MULTIPLY", oral_noise.outputs["Fac"], 0.35))

    scale_id = n.mix(head_mask, flank_id, face_id)
    scale_id = n.mix(crest, scale_id, dors_id)
    scale_id = n.mix(brow_band, scale_id, brow_id)
    id_sep = n.new("ShaderNodeSeparateColor")
    n.link(scale_id, id_sep.inputs["Color"])
    per_scale = id_sep.outputs["Red"]
    scale_var = n.math("MULTIPLY_ADD", per_scale, 0.44, 0.79)

    charcoal = _forest_color(appearance, "dorsal", (0.23, 0.23, 0.21))
    olive = _forest_color(appearance, "flank", (0.44, 0.42, 0.30))
    taupe = _forest_color(appearance, "belly", (0.50, 0.45, 0.37))
    bone = _forest_color(appearance, "belly", (0.64, 0.58, 0.48))
    olive_island = _moss_pigment(n, coords, wcoords, y, head_mask, per_scale)
    base = n.mix(olive_island, charcoal, olive)

    # Jaw, throat, lower flank and hocks share warm pigmentation independent of lighting.
    cheek = n.math("MULTIPLY", head_mask, n.ramp(z, lip_height + 0.085, lip_height - 0.008))
    low_flank = n.math("MULTIPLY", n.ramp(y, -0.50, -0.28), n.ramp(y, 0.71, 0.47))
    low_flank = n.math("MULTIPLY", low_flank, n.ramp(z, 1.15, 0.88))
    shank = n.ramp(z, 0.72, 0.50)
    taupe_mask = n.math("MAXIMUM", n.math("MAXIMUM", low_flank, belly_zone), shank)
    base = n.mix(taupe_mask, base, taupe)
    bone_mask = n.math("MAXIMUM", n.math("MULTIPLY", cheek, 0.88), n.math("MULTIPLY", throat, 0.73))
    base = n.mix(n.math("MAXIMUM", bone_mask, n.math("MULTIPLY", brow_band, 0.51)), base, bone)

    # A narrow weathered rim around armor scales preserves the natural dark seam.
    crevice = n.math("SUBTRACT", 1.0, grv)
    base = n.mix(n.math("MULTIPLY", crevice, 0.38), base, (0.020, 0.018, 0.014, 1.0))
    rim = n.math("MULTIPLY", n.ramp(grv, 0.06, 0.24), n.ramp(grv, 0.82, 0.41))
    rim = n.math("MULTIPLY", rim, n.math("MAXIMUM", crest, brow_band))
    base = n.mix(n.math("MULTIPLY", rim, 0.34), base, bone)
    base = n.mix(n.math("MULTIPLY", eye_skin_mask, 0.51), base, (0.025, 0.023, 0.018, 1.0))
    dust = n.math("MULTIPLY", foot_mask, n.ramp(z, 0.14, 0.015))

    mult = n.new("ShaderNodeMix")
    mult.data_type = "RGBA"
    mult.blend_type = "MULTIPLY"
    mult.inputs[0].default_value = 1.0
    n.link(base, mult.inputs[6])
    comb = n.new("ShaderNodeCombineColor")
    for channel in comb.inputs[:3]:
        n.link(scale_var, channel)
    n.link(comb.outputs[0], mult.inputs[7])
    skin_col = mult.outputs[2]

    # --- ORAL CAVITY MUCOSA (100% strictly inside mouth via `oral_mask`!) ---
    # Deep pharynx gets darker burgundy; gums & palate are rich fleshy rose-terracotta!
    deep_throat = n.ramp(y, -0.96, -0.82)
    gum_col = n.mix(deep_throat, (0.22, 0.072, 0.060, 1.0), (0.076, 0.025, 0.026, 1.0))
    gum_col = n.mix(n.math("MULTIPLY", oral_noise.outputs["Fac"], 0.25), gum_col, (0.29, 0.095, 0.080, 1.0))
    final_col = n.mix(oral_mask, skin_col, gum_col)
    n.link(final_col, bsdf.inputs["Base Color"])

    # --- BUMP / NORMAL HEIGHT ---
    bump = n.new("ShaderNodeBump")
    bump.inputs["Strength"].default_value = 0.83
    bump.inputs["Distance"].default_value = 0.0031
    n.link(h, bump.inputs["Height"])
    n.link(bump.outputs["Normal"], bsdf.inputs["Normal"])

    # Drier scale caps frame the wetter mouth and eye surfaces.
    rough = n.math("MULTIPLY_ADD", grv, -0.18, 0.80)
    rough = n.math("MULTIPLY_ADD", crest, -0.035, rough)
    rough = n.math("MULTIPLY_ADD", dust, 0.18, rough)
    rough = _lerp_f(oral_mask, rough, 0.34)
    n.link(n.math("ADD", rough, 0.0, clamp=True), bsdf.inputs["Roughness"])
    bsdf.inputs["Metallic"].default_value = 0.0
    return mat


def accessories_material(appearance):
    """Multi-zone material for Teeth (aged ivory), Claws (grooved keratin) & Tongue (wet mucosa).

    Uses face attribute `cr_acc_kind` transferred to color attribute `CR_AccKind`
    (R=tooth, G=claw, B=tongue) so each tissue gets its exact biological PBR response!
    """
    mat = bpy.data.materials.new("Raptor_CR_HighPoly_Acc")
    mat.use_nodes = True
    n = Nodes(mat)
    bsdf = n.nodes["Principled BSDF"]

    coords = n.new("ShaderNodeTexCoord").outputs["Object"]
    xyz = n.new("ShaderNodeSeparateXYZ")
    n.link(coords, xyz.inputs[0])
    _, y, z = xyz.outputs

    kind = n.new("ShaderNodeAttribute", _attribute_name="CR_AccKind")
    k_rgb = n.new("ShaderNodeSeparateColor")
    n.link(kind.outputs["Color"], k_rgb.inputs["Color"])
    is_tooth = k_rgb.outputs["Red"]
    is_claw = k_rgb.outputs["Green"]
    is_tongue = k_rgb.outputs["Blue"]

    # Longitudinal keratin ridges on claws!
    streak = n.new("ShaderNodeTexNoise")
    streak.inputs["Scale"].default_value = 95.0
    streak.inputs["Detail"].default_value = 5.0
    n.link(_vec_scale(n, coords, 2.5, 0.45, 0.65), streak.inputs["Vector"])

    # Claw color: dark horn-umber with longitudinal wear streaks & slightly dusty sheath base
    c_claw = _color(appearance, "claw")
    claw_dark = tuple(v * 0.42 for v in c_claw[:3]) + (1.0,)
    claw_col = n.mix(n.ramp(streak.outputs["Fac"], 0.30, 0.74), c_claw, claw_dark)

    # Tooth color: warm aged ivory enamel (slightly darker mineralized base near gums -> bright ivory tip)
    enamel_n = n.new("ShaderNodeTexNoise")
    enamel_n.inputs["Scale"].default_value = 120.0
    n.link(coords, enamel_n.inputs["Vector"])
    ivory_tip = tuple(_linear(v) for v in (0.91, 0.86, 0.71)) + (1.0,)
    ivory_root = tuple(_linear(v) for v in (0.64, 0.54, 0.38)) + (1.0,)
    tooth_col = n.mix(n.ramp(enamel_n.outputs["Fac"], 0.32, 0.72), ivory_tip, ivory_root)

    # Tongue color: rich moist rose-terracotta with fine papillae texture!
    papillae = n.new("ShaderNodeTexNoise")
    papillae.inputs["Scale"].default_value = 180.0
    papillae.inputs["Detail"].default_value = 4.0
    n.link(coords, papillae.inputs["Vector"])
    tongue_col = n.mix(n.ramp(papillae.outputs["Fac"], 0.30, 0.72),
                       (0.42, 0.125, 0.115, 1.0), (0.30, 0.080, 0.075, 1.0))

    col = n.mix(is_tooth, claw_col, tooth_col)
    col = n.mix(is_tongue, col, tongue_col)
    n.link(col, bsdf.inputs["Base Color"])

    # Calibrated roughness: claws 0.34, ivory teeth 0.26, wet fleshy tongue 0.25!
    rough = n.math("ADD", n.math("MULTIPLY", is_claw, 0.35),
                   n.math("ADD", n.math("MULTIPLY", is_tooth, 0.26),
                          n.math("MULTIPLY", is_tongue, 0.24)), clamp=True)
    n.link(rough, bsdf.inputs["Roughness"])
    bsdf.inputs["Metallic"].default_value = 0.0

    # Grooved claw ridges & subtle tongue papillae normal relief
    bump_h = n.math("ADD", n.math("MULTIPLY", is_claw, streak.outputs["Fac"]),
                    n.math("MULTIPLY", is_tongue, n.math("MULTIPLY", papillae.outputs["Fac"], 0.45)))
    bump = n.new("ShaderNodeBump")
    bump.inputs["Strength"].default_value = 0.38
    bump.inputs["Distance"].default_value = 0.0020
    n.link(bump_h, bump.inputs["Height"])
    n.link(bump.outputs["Normal"], bsdf.inputs["Normal"])
    return mat


def tag_accessories_kind(acc_obj):
    """Transfer face `cr_acc_kind` integer layer onto color attribute `CR_AccKind`."""
    mesh = acc_obj.data
    bm = bmesh.new()
    bm.from_mesh(mesh)
    kl = bm.faces.layers.int.get("cr_acc_kind")
    col = bm.loops.layers.color.get("CR_AccKind") or bm.loops.layers.color.new("CR_AccKind")
    for f in bm.faces:
        k = f[kl] if kl is not None else 2
        val = (1.0, 0.0, 0.0, 1.0) if k == 1 else ((0.0, 1.0, 0.0, 1.0) if k == 2 else (0.0, 0.0, 1.0, 1.0))
        for lp in f.loops:
            lp[col] = val
    bm.to_mesh(mesh)
    bm.free()
    mesh.update()


def build_eye_runtime_material(appearance, size=EYE_TEX_SIZE):
    """Synthesize a razor-sharp procedural 512 px PBR texture set for Material #2 (`Raptor_Eye`).

    Produces a genuinely alive multi-layered reptilian predator eye:
      - Tapered vertical slit velvet-black pupil
      - Warm burnt-amber inner collarette ring
      - Radial golden-amber fibrous iris stroma with organic dark crypt flecks
      - Crisp dark smoky-umber outer limbal ring & dark recessed sclera
      - Subtle iris-fiber normal map beneath moist cornea (`roughness = 0.092`)
    """
    yy, xx = np.mgrid[0:size, 0:size].astype(np.float64)
    u = (xx + 0.5) / size - 0.5  # horizontal (-0.5 .. +0.5)
    v = (yy + 0.5) / size - 0.5  # vertical (-0.5 .. +0.5)
    r = np.hypot(u, v)
    ang = np.arctan2(v, u)

    # Multi-frequency radial iris stroma fibers (organic non-repeating predator iris!)
    fibers = (
        0.48 * np.sin(ang * 38.0 + 1.8 * np.sin(r * 42.0))
        + 0.30 * np.sin(ang * 79.0 - 2.2 * np.cos(r * 65.0) + 1.3)
        + 0.22 * np.cos(ang * 141.0 + r * 90.0)
    )
    fibers = 0.5 + 0.5 * np.clip(fibers, -1.0, 1.0)

    # Organic radial flecks / pigment crypts near outer iris!
    flecks = 0.5 + 0.5 * np.sin(ang * 23.0 + np.sin(r * 55.0) * 3.0) * np.cos(r * 78.0 + ang * 7.0)

    # Tapered vertical slit reptilian pupil (sharp pointed cat/raptor slit!)
    # Half-width pinches smoothly to zero at v = ±0.215!
    slit_len = 0.225
    slit_w_max = 0.044
    t_v = np.clip(np.abs(v) / slit_len, 0.0, 1.0)
    half_w = slit_w_max * np.power(np.maximum(0.0, 1.0 - t_v * t_v), 1.35)
    pupil_edge = np.clip((half_w - np.abs(u)) / 0.0065, 0.0, 1.0) * (np.abs(v) < slit_len).astype(np.float64)

    # Iris radius = 0.315; dark limbal ring 0.275..0.335; smoky dark sclera > 0.335
    iris_r = 0.320
    limbal = np.clip((r - 0.255) / 0.055, 0.0, 1.0)
    sclera = np.clip((r - iris_r) / 0.032, 0.0, 1.0)
    collarette = np.exp(-((r - 0.11) / 0.055) ** 2) * (1.0 - pupil_edge)

    # Recipe-driven golden-amber eye color (in linear space for Blender RGBA buffer)
    eye_srgb = np.array([
        appearance.get("eye_r", 0.90),
        appearance.get("eye_g", 0.66),
        appearance.get("eye_b", 0.14),
    ], dtype=np.float64)
    eye_lin = np.array([_linear(c) for c in eye_srgb], dtype=np.float64)
    inner_fire = np.clip(eye_lin * np.array([1.28, 0.72, 0.35]), 0.0, 1.0)
    outer_amber = np.clip(eye_lin * np.array([0.78, 0.85, 0.65]), 0.0, 1.0)
    limbal_col = np.array([0.024, 0.016, 0.008], dtype=np.float64)
    sclera_col = np.array([0.038, 0.032, 0.022], dtype=np.float64)
    pupil_col = np.array([0.003, 0.003, 0.004], dtype=np.float64)

    # Compose linear RGB iris color (sRGB encoded cleanly on pack via Blender sRGB image!)
    rgb = outer_amber[None, None, :] * (0.68 + 0.54 * fibers[..., None])
    rgb = rgb * (1.0 - 0.28 * flecks[..., None] * np.clip((r - 0.12) / 0.18, 0.0, 1.0)[..., None])
    rgb = rgb * (1.0 - collarette[..., None] * 0.58) + inner_fire[None, None, :] * (collarette[..., None] * 0.58)
    rgb = rgb * (1.0 - limbal[..., None] * 0.82) + limbal_col[None, None, :] * (limbal[..., None] * 0.82)
    rgb = rgb * (1.0 - sclera[..., None]) + sclera_col[None, None, :] * sclera[..., None]
    rgb = rgb * (1.0 - pupil_edge[..., None]) + pupil_col[None, None, :] * pupil_edge[..., None]

    # Convert linear -> display sRGB because `pack()` writes raw image pixel floats directly to 8-bit PNG!
    def _to_srgb(arr):
        return np.where(arr <= 0.0031308, arr * 12.92, 1.055 * np.power(np.clip(arr, 1e-8, 1.0), 1.0 / 2.4) - 0.055)

    col_rgba = np.ones((size, size, 4), dtype=np.float32)
    col_rgba[..., :3] = np.clip(_to_srgb(rgb), 0.0, 1.0)

    # Subtle radial iris fiber normal map (cornea itself stays sleek & glossy!)
    iris_h = fibers * (1.0 - sclera) * (1.0 - pupil_edge) * 0.30
    dh_du = np.gradient(iris_h, axis=1)
    dh_dv = np.gradient(iris_h, axis=0)
    nx_m = -dh_du * 1.4
    ny_m = -dh_dv * 1.4
    nz_m = np.ones_like(nx_m)
    inv_l = 1.0 / np.sqrt(nx_m * nx_m + ny_m * ny_m + nz_m * nz_m)
    nrm_rgba = np.ones((size, size, 4), dtype=np.float32)
    nrm_rgba[..., 0] = np.clip(nx_m * inv_l * 0.5 + 0.5, 0.0, 1.0)
    nrm_rgba[..., 1] = np.clip(ny_m * inv_l * 0.5 + 0.5, 0.0, 1.0)
    nrm_rgba[..., 2] = np.clip(nz_m * inv_l * 0.5 + 0.5, 0.0, 1.0)

    # ORM (half-res 256 px): R=AO (~0.92), G=roughness (0.092 on cornea, 0.23 on sclera), B=0.0
    osize = size // 2
    orm_rgba = np.ones((osize, osize, 4), dtype=np.float32)
    sclera_dn = sclera.reshape(osize, 2, osize, 2).mean(axis=(1, 3))
    orm_rgba[..., 0] = 0.94 - 0.12 * sclera_dn
    orm_rgba[..., 1] = 0.092 + 0.14 * sclera_dn
    orm_rgba[..., 2] = 0.0

    imgs = {
        "color": new_image("eye_color", size, "sRGB"),
        "normal": new_image("eye_normal", size, "Non-Color"),
        "orm": new_image("eye_orm", osize, "Non-Color"),
    }
    store(imgs["color"], col_rgba)
    store(imgs["normal"], nrm_rgba)
    store(imgs["orm"], orm_rgba)
    pack(imgs)

    # Build glTF-compatible runtime eye material!
    from generators.sculpt.bake import runtime_material
    mat = runtime_material(imgs)
    mat.name = "Raptor_Eye"
    return mat
