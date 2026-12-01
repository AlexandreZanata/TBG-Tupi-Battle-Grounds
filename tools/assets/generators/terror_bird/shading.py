"""Procedural AAA Terror Bird (Phorusrhacos) shader: layered avian plumage, hooked keratin beak,
naked caracara facial skin, scaly bird legs, and piercing eagle eyes.
"""

import bpy

from generators.sculpt.bake import Nodes, color as _color, linear as _linear
from generators.theropod_sr.shading import _eye_masks, _mouth_mask

COLOR_SIZE = 1024


def _stretched(n, coords, scale, stretch, offset):
    vec = n.new("ShaderNodeVectorMath", _operation="MULTIPLY_ADD")
    n.link(coords, vec.inputs[0])
    vec.inputs[1].default_value = tuple(scale * s for s in stretch)
    vec.inputs[2].default_value = offset
    return vec.outputs[0]


def skin_material(appearance, landmarks, seed):
    """Multi-zone avian shader baked into 1024 px color/normal + 512 px ORM."""
    material = bpy.data.materials.new("Terror Bird sculpt plumage")
    material.use_nodes = True
    n = Nodes(material)
    shader = n.nodes["Principled BSDF"]
    coords = n.new("ShaderNodeTexCoord").outputs["Object"]
    geometry = n.new("ShaderNodeNewGeometry")
    separate = n.new("ShaderNodeSeparateXYZ")
    n.link(coords, separate.inputs[0])
    x, y, z = separate.outputs
    normal_xyz = n.new("ShaderNodeSeparateXYZ")
    n.link(geometry.outputs["Normal"], normal_xyz.inputs[0])
    nx, ny, nz = normal_xyz.outputs
    shift = (seed % 997) * 0.019
    offset = (shift, shift * 0.61, shift * 0.29)

    beak_start_y = landmarks["beak_start_y"]
    beak_tip_y = landmarks["beak_tip"][1]
    knee_z = landmarks["knee_z"]
    skull_z = landmarks["skull_base"][2]

    # ---- Anatomical Zone Masks ----
    # 1. Hooked keratin beak (everything strictly forward of beak_start_y on the head).
    head_height = n.ramp(z, skull_z - 0.16, skull_z - 0.08)
    beak_mask = n.math("MULTIPLY", head_height, n.ramp(y, beak_start_y + 0.025, beak_start_y - 0.025))
    # 2. Bare scaly bird shins & feet (clean cuff transition just below the feathered drumstick!).
    leg_mask = n.ramp(z, knee_z + 0.03, knee_z - 0.05)
    # 3. Bare caracara-style facial skin ring around the eyes (between beak base and skull back).
    face_y = n.math(
        "MULTIPLY",
        n.ramp(y, beak_start_y - 0.03, beak_start_y + 0.03),
        n.ramp(y, landmarks["skull_base"][1] + 0.01, landmarks["skull_base"][1] - 0.08),
    )
    face_z = n.math("MULTIPLY", n.ramp(z, skull_z - 0.04, skull_z + 0.01), n.ramp(z, skull_z + 0.10, skull_z + 0.05))
    face_mask = n.math("MULTIPLY", n.math("MULTIPLY", face_y, face_z), n.math("SUBTRACT", 1.0, beak_mask))
    # 4. Feathered plumage covers everything else (body, neck, crown crest, wings, drumsticks, tail fan).
    non_plumage = n.math("MAXIMUM", beak_mask, n.math("MAXIMUM", leg_mask, face_mask))
    plumage_mask = n.math("SUBTRACT", 1.0, non_plumage)

    # ---- Layered Avian Plumage Texture ----
    dorsal = n.ramp(nz, -0.15, 0.72)
    breast = n.math("MULTIPLY", n.ramp(nz, 0.15, -0.65), n.ramp(y, 0.25, -0.45))

    # Scalloped overlapping feather rows (stretched along Y flow)
    feathers = n.new("ShaderNodeTexVoronoi", _feature="F1", _voronoi_dimensions="3D")
    feathers.inputs["Randomness"].default_value = 0.65
    n.link(_stretched(n, coords, 26.0, (1.15, 0.55, 1.15), offset), feathers.inputs["Vector"])
    feather_scallop = n.ramp(feathers.outputs["Distance"], 0.12, 0.78)

    # Fine directional feather barb filaments flowing front-to-back
    barbs = n.new("ShaderNodeTexNoise")
    barbs.inputs["Detail"].default_value = 3.5
    barbs.inputs["Roughness"].default_value = 0.62
    n.link(_stretched(n, coords, 240.0, (1.0, 0.10, 1.0), offset), barbs.inputs["Vector"])
    barb_strands = n.ramp(barbs.outputs["Fac"], 0.28, 0.78)

    # Bold bird-of-prey barring across wings, tail fan, and back!
    wing_tail_zone = n.math(
        "MAXIMUM",
        n.ramp(y, 0.28, 0.52),
        n.math("MULTIPLY", n.ramp(n.math("ABSOLUTE", x), 0.16, 0.23), n.ramp(z, 0.90, 1.15)),
    )
    bars_wave = n.new("ShaderNodeTexWave", _wave_type="BANDS", _bands_direction="Y")
    bars_wave.inputs["Scale"].default_value = 8.5
    bars_wave.inputs["Distortion"].default_value = 2.6
    bars_wave.inputs["Detail"].default_value = 2.0
    n.link(coords, bars_wave.inputs["Vector"])
    bars = n.math("MULTIPLY", n.ramp(bars_wave.outputs["Fac"], 0.50, 0.78),
                  n.math("MAXIMUM", n.math("MULTIPLY", wing_tail_zone, 0.95), n.math("MULTIPLY", dorsal, 0.48)))

    # Vivid swept-back erectile crown crest & upper nape hackle accent!
    crest_z = n.ramp(z, skull_z + 0.04, skull_z + 0.14)
    crest_y = n.ramp(y, beak_start_y, landmarks["skull_base"][1] + 0.06)
    crest_mask = n.math("MULTIPLY", crest_z, crest_y)
    hackle_accent = n.math(
        "MAXIMUM",
        crest_mask,
        n.math("MULTIPLY", n.ramp(z, 1.25, 1.75), n.math("MULTIPLY", n.ramp(y, -0.25, -0.45), 0.35)),
    )

    # Compose plumage color
    plumage_col = n.mix(dorsal, _color(appearance, "flank"), _color(appearance, "dorsal"))
    plumage_col = n.mix(breast, plumage_col, _color(appearance, "belly"))
    plumage_col = n.mix(n.math("MULTIPLY", bars, appearance["pattern_strength"]), plumage_col, _color(appearance, "pattern"))
    plumage_col = n.mix(n.math("MULTIPLY", hackle_accent, appearance["accent_strength"]), plumage_col, _color(appearance, "accent"))

    # Feather overlap depth (darker feather root shadow + sunlit feather barb tips)
    under_col = tuple(v * 0.42 for v in _color(appearance, "dorsal")[:3]) + (1.0,)
    tip_col = tuple(min(1.0, v * 1.32 + 0.03) for v in _color(appearance, "flank")[:3]) + (1.0,)
    plumage_col = n.mix(n.math("MULTIPLY", n.math("SUBTRACT", 1.0, feather_scallop), 0.40), plumage_col, under_col)
    plumage_col = n.mix(n.math("MULTIPLY", n.math("MULTIPLY", feather_scallop, barb_strands), 0.38), plumage_col, tip_col)

    # ---- Hooked Keratin Beak Shading ----
    beak_grain = n.new("ShaderNodeTexNoise")
    beak_grain.inputs["Scale"].default_value = 38.0
    n.link(_stretched(n, coords, 1.0, (2.2, 0.35, 1.4), offset), beak_grain.inputs["Vector"])
    # Gradient from colored base/cere -> bone/gold blade -> dark razor hook tip!
    tip_grad = n.ramp(y, beak_start_y - 0.14, beak_tip_y + 0.03)
    cere_grad = n.ramp(y, beak_start_y - 0.10, beak_start_y + 0.01)
    beak_col = n.mix(tip_grad, _color(appearance, "beak"), _color(appearance, "beak_tip"))
    beak_col = n.mix(n.math("MULTIPLY", cere_grad, 0.85), beak_col, _color(appearance, "face"))
    beak_col = n.mix(n.math("MULTIPLY", beak_grain.outputs["Fac"], 0.18), beak_col,
                     tuple(v * 0.55 for v in _color(appearance, "beak")[:3]) + (1.0,))

    # ---- Bare Scaly Avian Legs (Horizontal Tarsus Scutes) ----
    scute_bands = n.new("ShaderNodeTexWave", _wave_type="BANDS", _bands_direction="Z")
    scute_bands.inputs["Scale"].default_value = 34.0
    scute_bands.inputs["Distortion"].default_value = 1.4
    scute_bands.inputs["Detail"].default_value = 1.5
    n.link(coords, scute_bands.inputs["Vector"])
    leg_cells = n.new("ShaderNodeTexVoronoi", _feature="DISTANCE_TO_EDGE", _voronoi_dimensions="3D")
    leg_cells.inputs["Scale"].default_value = 120.0
    n.link(coords, leg_cells.inputs["Vector"])
    leg_groove = n.ramp(leg_cells.outputs["Distance"], 0.0, 0.12)
    leg_col = _color(appearance, "leg")
    leg_col = n.mix(n.math("MULTIPLY", n.math("SUBTRACT", 1.0, leg_groove), 0.36), leg_col, (0.06, 0.05, 0.04, 1.0))

    # ---- Blend All Zones Together ----
    color = plumage_col
    color = n.mix(face_mask, color, _color(appearance, "face"))
    color = n.mix(beak_mask, color, beak_col)
    color = n.mix(leg_mask, color, leg_col)

    # Eyes + clean warm inner mouth cavity (zero black stain!)
    eye, rim, pupil, glint, socket_shade = _eye_masks(n, coords, landmarks)
    mouth = _mouth_mask(n, y, z, nx, ny, landmarks)
    color = n.mix(n.math("MULTIPLY", socket_shade, 0.35), color, (0.06, 0.04, 0.03, 1.0))
    color = n.mix(mouth, color, (0.36, 0.13, 0.12, 1.0))
    color = n.mix(eye, color, _color(appearance, "eye"))
    color = n.mix(n.math("MULTIPLY", rim, 0.72), color, (0.04, 0.025, 0.01, 1.0))
    color = n.mix(pupil, color, (0.008, 0.007, 0.006, 1.0))
    color = n.mix(glint, color, (0.95, 0.94, 0.88, 1.0))
    n.link(color, shader.inputs["Base Color"])

    # ---- Layered Bump Height per Zone ----
    plumage_h = n.math("ADD", n.math("MULTIPLY", feather_scallop, 0.85), n.math("MULTIPLY", barb_strands, 0.70))
    beak_h = n.math("MULTIPLY", beak_grain.outputs["Fac"], 0.25)
    leg_h = n.math("ADD", n.math("MULTIPLY", leg_groove, 0.85), n.math("MULTIPLY", scute_bands.outputs["Fac"], 0.55))
    height = n.math("MULTIPLY", plumage_h, plumage_mask)
    height = n.math("ADD", height, n.math("MULTIPLY", beak_h, beak_mask))
    height = n.math("ADD", height, n.math("MULTIPLY", leg_h, leg_mask))
    height = n.math("MULTIPLY", height, n.math("SUBTRACT", 1.0, eye))

    bump = n.new("ShaderNodeBump")
    bump.inputs["Strength"].default_value = appearance["feather_relief"]
    bump.inputs["Distance"].default_value = 0.004
    n.link(height, bump.inputs["Height"])

    # ---- Calibrated Dielectric PBR Roughness ----
    # Soft matte feathers (0.82), satin-glossy keratin beak (0.34), scaly bird legs (0.62), glossy eye (0.08).
    rough = n.math("MULTIPLY_ADD", plumage_mask, 0.10, 0.72)
    rough = n.math("MULTIPLY_ADD", beak_mask, -0.42, rough)
    rough = n.math("MULTIPLY_ADD", leg_mask, -0.14, rough)
    rough = n.math("MULTIPLY_ADD", mouth, -0.30, rough)
    rough = n.math("MULTIPLY_ADD", eye, -0.78, rough, clamp=True)
    n.link(rough, shader.inputs["Roughness"])
    shader.inputs["Metallic"].default_value = 0.0
    n.link(bump.outputs["Normal"], shader.inputs["Normal"])
    return material


def keratin_material(appearance):
    """Dark razor-curved avian raptor talons."""
    material = bpy.data.materials.new("Terror Bird talons")
    material.use_nodes = True
    n = Nodes(material)
    shader = n.nodes["Principled BSDF"]
    coords = n.new("ShaderNodeTexCoord").outputs["Object"]
    streak = n.new("ShaderNodeTexNoise")
    streak.inputs["Scale"].default_value = 65.0
    n.link(coords, streak.inputs["Vector"])
    claw = _color(appearance, "claw")
    col = n.mix(n.ramp(streak.outputs["Fac"], 0.35, 0.72), claw, tuple(v * 0.45 for v in claw[:3]) + (1.0,))
    n.link(col, shader.inputs["Base Color"])
    shader.inputs["Roughness"].default_value = 0.32
    shader.inputs["Metallic"].default_value = 0.0
    return material
