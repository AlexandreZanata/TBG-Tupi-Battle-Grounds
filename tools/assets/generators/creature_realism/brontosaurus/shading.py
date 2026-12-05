"""Multi-zone biological PBR shading and 512px procedural Eye generator for Brontosaurus excelsus.

Produces distinct regional skin characteristics across head, wrinkled flexible neck,
weathered dorsal osteoderm back, lighter pleated abdomen, columnar wrinkled legs & keratin feet,
supporting `ancient_forest`, `stoneback`, and `ancestral_titan` variants.
"""

from math import sqrt
import numpy as np
import bpy

from .. import common
from . import anatomy


def compute_zone_masks(pts, nrm, reg):
    """Return RGBA `CR_Zones` float masks: R=oral/nostril, G=belly/ventral, B=limb/foot, A=dorsal/armor."""
    n = len(pts)
    rgba = np.zeros((n, 4), dtype=np.float32)

    is_mouth = (reg == anatomy.REGION_MOUTH) | (reg == anatomy.REGION_NOSTRIL)
    is_belly = (reg == anatomy.REGION_BELLY) | ((reg == anatomy.REGION_NECK) & (nrm[:, 2] < -0.25)) | (
        (reg == anatomy.REGION_TAIL) & (nrm[:, 2] < -0.25)
    )
    is_limb = np.isin(reg, (
        anatomy.REGION_FORE_L, anatomy.REGION_FORE_R,
        anatomy.REGION_HIND_L, anatomy.REGION_HIND_R,
        anatomy.REGION_FOOT_FORE, anatomy.REGION_FOOT_HIND,
    ))
    is_foot = np.isin(reg, (anatomy.REGION_FOOT_FORE, anatomy.REGION_FOOT_HIND))
    is_dorsal = (reg == anatomy.REGION_BACK) | ((reg == anatomy.REGION_NECK) & (nrm[:, 2] > 0.35)) | (
        (reg == anatomy.REGION_TAIL) & (nrm[:, 2] > 0.35)
    ) | (reg == anatomy.REGION_HEAD)

    rgba[:, 0] = np.where(is_mouth, 1.0, 0.0)
    # Feather belly blend softly by vertical normal
    belly_soft = np.clip((-nrm[:, 2] + 0.15) / 0.85, 0.0, 1.0)
    rgba[:, 1] = np.where(is_belly, np.maximum(0.65, belly_soft), belly_soft * 0.35)
    rgba[:, 2] = np.where(is_foot, 1.0, np.where(is_limb, 0.60, 0.0))
    dors_soft = np.clip((nrm[:, 2] + 0.10) / 0.75, 0.0, 1.0)
    rgba[:, 3] = np.where(is_dorsal, np.maximum(0.65, dors_soft), dors_soft * 0.30)
    return rgba


def skin_material(appearance, landmarks, seed=4101):
    """Procedural multi-zone Cycles material separating head/neck/back/belly/leg hide textures."""
    mat = bpy.data.materials.new("Brontosaurus_HP_Skin")
    mat.use_nodes = True
    tree = mat.node_tree
    nodes = tree.nodes
    links = tree.links
    nodes.clear()

    out = nodes.new("ShaderNodeOutputMaterial")
    bsdf = nodes.new("ShaderNodeBsdfPrincipled")
    bsdf.inputs["IOR"].default_value = 1.46
    links.new(bsdf.outputs["BSDF"], out.inputs["Surface"])

    tex_coord = nodes.new("ShaderNodeTexCoord")
    attr = nodes.new("ShaderNodeAttribute")
    attr.attribute_name = "CR_Zones"
    sep_z = nodes.new("ShaderNodeSeparateColor")
    links.new(attr.outputs["Color"], sep_z.inputs["Color"])

    dorsal_c = (appearance["dorsal_r"], appearance["dorsal_g"], appearance["dorsal_b"], 1.0)
    flank_c = (appearance["flank_r"], appearance["flank_g"], appearance["flank_b"], 1.0)
    belly_c = (appearance["belly_r"], appearance["belly_g"], appearance["belly_b"], 1.0)
    pat_c = (appearance["pattern_r"], appearance["pattern_g"], appearance["pattern_b"], 1.0)
    acc_c = (appearance["accent_r"], appearance["accent_g"], appearance["accent_b"], 1.0)
    style = int(round(appearance.get("pattern_style", 0.0)))
    pat_str = float(appearance.get("pattern_strength", 0.65))
    acc_str = float(appearance.get("accent_strength", 0.45))

    # Multi-frequency organic scale/wrinkle generators normalized gently for temporal stability
    seed_off = Vector((float(seed % 97) * 0.37, float((seed // 7) % 89) * 0.41, 0.0))
    map_coarse = nodes.new("ShaderNodeMapping")
    map_coarse.inputs["Location"].default_value = tuple(seed_off)
    links.new(tex_coord.outputs["Object"], map_coarse.inputs["Vector"])

    # Macro mottled hide pigmentation (non-repeating world-scale Voronoi + organic FBM noise)
    noise_macro = nodes.new("ShaderNodeTexNoise")
    noise_macro.inputs["Scale"].default_value = 0.55 if style != 2 else 0.72
    noise_macro.inputs["Detail"].default_value = 5.0
    noise_macro.inputs["Roughness"].default_value = 0.58
    links.new(map_coarse.outputs["Vector"], noise_macro.inputs["Vector"])

    # Banded / blotchy camouflage pattern along spine/neck
    vor_scales = nodes.new("ShaderNodeTexVoronoi")
    vor_scales.feature = "DISTANCE_TO_EDGE"
    vor_scales.inputs["Scale"].default_value = 9.5
    vor_scales.inputs["Randomness"].default_value = 0.85
    links.new(map_coarse.outputs["Vector"], vor_scales.inputs["Vector"])

    # Fine neck & leg horizontal fold texture (anisotropic Z compression)
    map_folds = nodes.new("ShaderNodeMapping")
    map_folds.inputs["Scale"].default_value = (1.0, 1.0, 4.2)
    links.new(map_coarse.outputs["Vector"], map_folds.inputs["Vector"])
    noise_folds = nodes.new("ShaderNodeTexNoise")
    noise_folds.inputs["Scale"].default_value = 1.6
    noise_folds.inputs["Detail"].default_value = 3.0
    links.new(map_folds.outputs["Vector"], noise_folds.inputs["Vector"])

    # Blend flank -> dorsal via CR_Zones.Alpha (dorsal mask), then mix lighter belly via CR_Zones.Green
    mix_df = nodes.new("ShaderNodeMix")
    mix_df.data_type = "RGBA"
    mix_df.inputs["A"].default_value = flank_c
    mix_df.inputs["B"].default_value = dorsal_c
    links.new(sep_z.outputs["Blue"], mix_df.inputs["Factor"])  # initial modulate
    links.new(attr.outputs["Alpha"], mix_df.inputs["Factor"])

    mix_belly = nodes.new("ShaderNodeMix")
    mix_belly.data_type = "RGBA"
    mix_belly.inputs["B"].default_value = belly_c
    links.new(sep_z.outputs["Green"], mix_belly.inputs["Factor"])
    links.new(mix_df.outputs["Result"], mix_belly.inputs["A"])

    # Apply dorsal blotches / ancestral ridge accents
    ramp_pat = nodes.new("ShaderNodeValToRGB")
    ramp_pat.color_ramp.elements[0].position = 0.42
    ramp_pat.color_ramp.elements[1].position = 0.68
    links.new(noise_macro.outputs["Fac"], ramp_pat.inputs["Fac"])

    mul_pat = nodes.new("ShaderNodeMath")
    mul_pat.operation = "MULTIPLY"
    mul_pat.inputs[1].default_value = pat_str
    links.new(ramp_pat.outputs["Color"], mul_pat.inputs[0])

    mix_pat = nodes.new("ShaderNodeMix")
    mix_pat.data_type = "RGBA"
    mix_pat.inputs["B"].default_value = pat_c
    links.new(mul_pat.outputs["Value"], mix_pat.inputs["Factor"])
    links.new(mix_belly.outputs["Result"], mix_pat.inputs["A"])

    # Mineral/moss accents on dorsal tubercles & brow/shoulder ridges
    ramp_acc = nodes.new("ShaderNodeValToRGB")
    ramp_acc.color_ramp.elements[0].position = 0.60
    ramp_acc.color_ramp.elements[1].position = 0.82
    links.new(noise_macro.outputs["Fac"], ramp_acc.inputs["Fac"])

    mul_acc_mask = nodes.new("ShaderNodeMath")
    mul_acc_mask.operation = "MULTIPLY"
    links.new(ramp_acc.outputs["Color"], mul_acc_mask.inputs[0])
    links.new(attr.outputs["Alpha"], mul_acc_mask.inputs[1])

    mul_acc_str = nodes.new("ShaderNodeMath")
    mul_acc_str.operation = "MULTIPLY"
    mul_acc_str.inputs[1].default_value = acc_str
    links.new(mul_acc_mask.outputs["Value"], mul_acc_str.inputs[0])

    mix_acc = nodes.new("ShaderNodeMix")
    mix_acc.data_type = "RGBA"
    mix_acc.inputs["B"].default_value = acc_c
    links.new(mul_acc_str.outputs["Value"], mix_acc.inputs["Factor"])
    links.new(mix_pat.outputs["Result"], mix_acc.inputs["A"])

    # Subtle weathered crevice tint & feet mud grime (darker/rougher below ankles & between scales)
    mix_mud = nodes.new("ShaderNodeMix")
    mix_mud.data_type = "RGBA"
    mix_mud.inputs["B"].default_value = (pat_c[0] * 0.72, pat_c[1] * 0.68, pat_c[2] * 0.62, 1.0)
    mul_limb = nodes.new("ShaderNodeMath")
    mul_limb.operation = "MULTIPLY"
    mul_limb.inputs[1].default_value = 0.35
    links.new(sep_z.outputs["Blue"], mul_limb.inputs[0])
    links.new(mul_limb.outputs["Value"], mix_mud.inputs["Factor"])
    links.new(mix_acc.outputs["Result"], mix_mud.inputs["A"])

    # Crevice darkening between polygonal pebble scales
    ramp_crev = nodes.new("ShaderNodeValToRGB")
    ramp_crev.color_ramp.elements[0].position = 0.0
    ramp_crev.color_ramp.elements[0].color = (0.72, 0.70, 0.68, 1.0)
    ramp_crev.color_ramp.elements[1].position = 0.20
    ramp_crev.color_ramp.elements[1].color = (1.0, 1.0, 1.0, 1.0)
    links.new(vor_scales.outputs["Distance"], ramp_crev.inputs["Fac"])

    mix_crev = nodes.new("ShaderNodeMix")
    mix_crev.data_type = "RGBA"
    mix_crev.blend_type = "MULTIPLY"
    mix_crev.inputs["Factor"].default_value = 0.55
    links.new(mix_mud.outputs["Result"], mix_crev.inputs["A"])
    links.new(ramp_crev.outputs["Color"], mix_crev.inputs["B"])

    links.new(mix_crev.outputs["Result"], bsdf.inputs["Base Color"])

    # Calibrated hide roughness (`0.68..0.88`, AAA-VISUAL-POLISH-METHOD: zero plastic skin!)
    map_rgh = nodes.new("ShaderNodeMapRange")
    map_rgh.inputs["From Min"].default_value = 0.0
    map_rgh.inputs["From Max"].default_value = 1.0
    map_rgh.inputs["To Min"].default_value = 0.70
    map_rgh.inputs["To Max"].default_value = 0.88
    links.new(noise_macro.outputs["Fac"], map_rgh.inputs["Value"])
    links.new(map_rgh.outputs["Result"], bsdf.inputs["Roughness"])

    # Normal bump combining polygonal scales + subtle skin fold grain (restrained depth for zero shimmer)
    bump_comb = nodes.new("ShaderNodeMath")
    bump_comb.operation = "MULTIPLY_ADD"
    bump_comb.inputs[1].default_value = 0.70
    links.new(vor_scales.outputs["Distance"], bump_comb.inputs[0])
    links.new(noise_folds.outputs["Fac"], bump_comb.inputs[2])

    bump = nodes.new("ShaderNodeBump")
    bump.inputs["Strength"].default_value = 0.34
    bump.inputs["Distance"].default_value = 0.035
    links.new(bump_comb.outputs["Value"], bump.inputs["Height"])
    links.new(bump.outputs["Normal"], bsdf.inputs["Normal"])

    return mat


def accessories_material(appearance):
    """Material for Brontosaurus dentin peg teeth, wet tongue mucosa and keratin claws/hooves."""
    mat = bpy.data.materials.new("Brontosaurus_HP_Acc")
    mat.use_nodes = True
    tree = mat.node_tree
    nodes = tree.nodes
    links = tree.links
    nodes.clear()

    out = nodes.new("ShaderNodeOutputMaterial")
    bsdf = nodes.new("ShaderNodeBsdfPrincipled")
    links.new(bsdf.outputs["BSDF"], out.inputs["Surface"])

    # Attribute `cr_acc_mask` written onto vertex colors (`R=tooth, G=tongue, B=claw`)
    attr = nodes.new("ShaderNodeAttribute")
    attr.attribute_name = "CR_AccKind"
    sep = nodes.new("ShaderNodeSeparateColor")
    links.new(attr.outputs["Color"], sep.inputs["Color"])

    claw_c = (appearance["claw_r"], appearance["claw_g"], appearance["claw_b"], 1.0)
    tooth_c = (0.78, 0.73, 0.58, 1.0)
    tongue_c = (0.42, 0.16, 0.16, 1.0)

    mix_tt = nodes.new("ShaderNodeMix")
    mix_tt.data_type = "RGBA"
    mix_tt.inputs["A"].default_value = tooth_c
    mix_tt.inputs["B"].default_value = tongue_c
    links.new(sep.outputs["Green"], mix_tt.inputs["Factor"])

    mix_all = nodes.new("ShaderNodeMix")
    mix_all.data_type = "RGBA"
    mix_all.inputs["B"].default_value = claw_c
    links.new(sep.outputs["Blue"], mix_all.inputs["Factor"])
    links.new(mix_tt.outputs["Result"], mix_all.inputs["A"])
    links.new(mix_all.outputs["Result"], bsdf.inputs["Base Color"])

    # Roughness: teeth 0.38, wet tongue 0.24, keratin claws 0.56
    rgh_tt = nodes.new("ShaderNodeMapRange")
    rgh_tt.inputs["From Min"].default_value = 0.0
    rgh_tt.inputs["From Max"].default_value = 1.0
    rgh_tt.inputs["To Min"].default_value = 0.38
    rgh_tt.inputs["To Max"].default_value = 0.24
    links.new(sep.outputs["Green"], rgh_tt.inputs["Value"])

    rgh_final = nodes.new("ShaderNodeMix")
    rgh_final.data_type = "FLOAT"
    rgh_final.inputs["B"].default_value = 0.56
    links.new(sep.outputs["Blue"], rgh_final.inputs["Factor"])
    links.new(rgh_tt.outputs["Result"], rgh_final.inputs["A"])
    links.new(rgh_final.outputs["Result"], bsdf.inputs["Roughness"])

    return mat


def tag_accessories_vertex_colors(acc_obj):
    """Encode `cr_acc_kind` (`0=tooth, 1=tongue, 2=claw`) into float color `CR_AccKind`."""
    import bmesh
    bm = bmesh.new()
    bm.from_mesh(acc_obj.data)
    bm.verts.ensure_lookup_table()
    kl = bm.faces.layers.int.get("cr_acc_kind")
    v_kind = [0] * len(bm.verts)
    for i, v in enumerate(bm.verts):
        if kl is not None and v.link_faces:
            v_kind[i] = max(f[kl] for f in v.link_faces)
    bm.free()

    attr = acc_obj.data.color_attributes.new(name="CR_AccKind", type="FLOAT_COLOR", domain="POINT")
    for i, k in enumerate(v_kind):
        attr.data[i].color = (1.0 if k == 0 else 0.0, 1.0 if k == 1 else 0.0, 1.0 if k == 2 else 0.0, 1.0)


def build_eye_runtime_material(appearance, px=512):
    """Build procedural 512px wet eye material (`Brontosaurus_Eye`, packed ORM + Color)."""
    img_col = bpy.data.images.new("eye_color", width=px, height=px, alpha=False)
    img_col.colorspace_settings.name = "sRGB"
    img_orm = bpy.data.images.new("eye_orm", width=px, height=px, alpha=False)
    img_orm.colorspace_settings.name = "Non-Color"

    yy, xx = np.mgrid[0:px, 0:px]
    u = (xx + 0.5) / px * 2.0 - 1.0
    v = (yy + 0.5) / px * 2.0 - 1.0
    r = np.sqrt(u * u + v * v)
    ang = np.arctan2(v, u)

    iris_rgb = np.array([appearance["eye_r"], appearance["eye_g"], appearance["eye_b"]], dtype=np.float32)
    sclera = np.array([0.82, 0.78, 0.70], dtype=np.float32)
    pupil = np.array([0.025, 0.025, 0.030], dtype=np.float32)

    fibers = 0.85 + 0.15 * np.sin(ang * 38.0 + r * 14.0) * np.cos(ang * 19.0)
    col = np.empty((px, px, 4), dtype=np.float32)
    iris_mask = r < 0.76
    # Calm sauropod broad-oval pupil
    r_pup = np.sqrt((u / 0.24) ** 2 + (v / 0.21) ** 2)
    pup_mask = r_pup < 1.0
    limbus = np.exp(-((r - 0.74) ** 2) / (2.0 * 0.055 ** 2))

    for c in range(3):
        base = sclera[c] * (1.0 - 0.15 * np.clip(r - 0.72, 0.0, 1.0))
        iris_shaded = np.clip(iris_rgb[c] * fibers * (1.0 - 0.45 * limbus), 0.0, 1.0)
        ch = np.where(iris_mask, iris_shaded, base)
        ch = np.where(pup_mask, pupil[c], ch)
        col[:, :, c] = np.clip(ch, 0.0, 1.0)
    col[:, :, 3] = 1.0

    orm = np.empty((px, px, 4), dtype=np.float32)
    orm[:, :, 0] = 1.0  # AO
    orm[:, :, 1] = 0.075  # Wet cornea glossiness (`0.06-0.10`)
    orm[:, :, 2] = 0.0
    orm[:, :, 3] = 1.0

    img_col.pixels[:] = col.ravel()
    img_orm.pixels[:] = orm.ravel()
    img_col.pack()
    img_orm.pack()

    mat = bpy.data.materials.new("Brontosaurus_Eye")
    mat.use_backface_culling = True
    mat.use_nodes = True
    tree = mat.node_tree
    nodes = tree.nodes
    links = tree.links
    nodes.clear()

    out = nodes.new("ShaderNodeOutputMaterial")
    bsdf = nodes.new("ShaderNodeBsdfPrincipled")
    bsdf.inputs["IOR"].default_value = 1.48

    n_c = nodes.new("ShaderNodeTexImage")
    n_c.image = img_col
    n_o = nodes.new("ShaderNodeTexImage")
    n_o.image = img_orm
    sep = nodes.new("ShaderNodeSeparateColor")

    gltf_out = nodes.new("ShaderNodeGroup")
    group_name = "glTF Material Output"
    if group_name not in bpy.data.node_groups:
        ng = bpy.data.node_groups.new(group_name, "ShaderNodeTree")
        ng.interface.new_socket(name="Occlusion", in_out="INPUT", socket_type="NodeSocketFloat")
    gltf_out.node_tree = bpy.data.node_groups[group_name]

    links.new(n_c.outputs["Color"], bsdf.inputs["Base Color"])
    links.new(n_o.outputs["Color"], sep.inputs["Color"])
    links.new(sep.outputs["Red"], gltf_out.inputs["Occlusion"])
    links.new(sep.outputs["Green"], bsdf.inputs["Roughness"])
    links.new(sep.outputs["Blue"], bsdf.inputs["Metallic"])
    links.new(bsdf.outputs["BSDF"], out.inputs["Surface"])
    return mat
