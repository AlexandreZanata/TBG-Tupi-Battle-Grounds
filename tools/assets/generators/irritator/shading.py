"""Procedural AAA Irritator hide: crocodilian river scales, striped neural sail, cranial crest, and wet sheen.

Bakes into 1024 px color/normal and 512 px ORM textures via Cycles so rich
semi-aquatic crocodilian scale armor and vibrant sail striping add zero runtime
shader or triangle overhead.
"""

import bpy

from generators.sculpt.bake import Nodes, color as _color, linear as _linear
from generators.theropod_sr.shading import _eye_masks, _mouth_mask, _pattern

COLOR_SIZE = 1024


def _sail_mask(n, x, y, z, landmarks):
    """Isolate the thin vertical neural dorsal sail and tall swimming tail fin."""
    thin_mid = n.ramp(n.math("ABSOLUTE", x), 0.072, 0.018)
    above_back = n.ramp(z, landmarks["sail_z_low"], landmarks["sail_z_high"])
    along_body = n.math(
        "MULTIPLY",
        n.ramp(y, landmarks["shoulder_y"] - 0.14, landmarks["shoulder_y"] + 0.06),
        n.ramp(y, landmarks["tail_end_y"] + 0.05, landmarks["tail_end_y"] - 0.35),
    )
    return n.math("MULTIPLY", n.math("MULTIPLY", thin_mid, above_back), along_body)


def _crest_mask(n, x, y, z, landmarks):
    """Highlight the swept sagittal cranial crest crowning the narrow snout."""
    thin_mid = n.ramp(n.math("ABSOLUTE", x), 0.058, 0.015)
    high_head = n.ramp(z, landmarks["crest_z"] - 0.04, landmarks["crest_z"] + 0.05)
    head_y = n.math(
        "MULTIPLY",
        n.ramp(y, landmarks["skull_base"][1] + 0.08, landmarks["skull_base"][1] - 0.04),
        n.ramp(y, landmarks["snout"][1] + 0.18, landmarks["snout"][1] + 0.36),
    )
    return n.math("MULTIPLY", n.math("MULTIPLY", thin_mid, high_head), head_y)


def skin_material(appearance, landmarks, seed):
    """Procedural semi-aquatic crocodilian Irritator hide steered by recipe colors."""
    material = bpy.data.materials.new("Irritator sculpt skin")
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
    offset = (shift, shift * 0.63, shift * 0.29)

    dorsal = n.ramp(nz, -0.08, 0.68)
    belly = n.ramp(nz, -0.22, -0.82)

    # Interlocking semi-aquatic crocodilian scales.
    scale_mm = appearance["scale_size_mm"]
    size = n.new("ShaderNodeMath", _operation="MULTIPLY_ADD")
    n.link(dorsal, size.inputs[0])
    size.inputs[1].default_value = 1000.0 / scale_mm * -0.32
    size.inputs[2].default_value = 1000.0 / scale_mm
    shifted = n.new("ShaderNodeVectorMath", _operation="ADD")
    n.link(coords, shifted.inputs[0])
    shifted.inputs[1].default_value = offset

    cells = n.new("ShaderNodeTexVoronoi", _feature="DISTANCE_TO_EDGE", _voronoi_dimensions="3D")
    cells.inputs["Randomness"].default_value = 0.78
    n.link(shifted.outputs[0], cells.inputs["Vector"])
    n.link(size.outputs[0], cells.inputs["Scale"])
    tint = n.new("ShaderNodeTexVoronoi", _feature="F1", _voronoi_dimensions="3D")
    tint.inputs["Randomness"].default_value = 0.78
    n.link(shifted.outputs[0], tint.inputs["Vector"])
    n.link(size.outputs[0], tint.inputs["Scale"])
    groove = n.ramp(cells.outputs["Distance"], 0.0, 0.11)

    # Heavy crocodilian scute plates running down dorsal back flanks & tail.
    scutes = n.new("ShaderNodeTexVoronoi", _feature="DISTANCE_TO_EDGE", _voronoi_dimensions="3D")
    scutes.inputs["Scale"].default_value = 1000.0 / (scale_mm * 2.5)
    scutes.inputs["Randomness"].default_value = 0.42
    n.link(shifted.outputs[0], scutes.inputs["Vector"])
    back_ridge = n.ramp(n.math("ABSOLUTE", x), 0.14, 0.02)
    plate = n.math(
        "MULTIPLY",
        n.math("MULTIPLY", back_ridge, dorsal),
        n.ramp(scutes.outputs["Distance"], 0.0, 0.16),
    )

    # Bold vertical ribbed neural-spine stripes across the dorsal sail & swimming tail!
    sail = _sail_mask(n, x, y, z, landmarks)
    crest = _crest_mask(n, x, y, z, landmarks)
    sail_ribs = n.new("ShaderNodeTexWave", _wave_type="BANDS", _bands_direction="Y")
    sail_ribs.inputs["Scale"].default_value = 6.2
    sail_ribs.inputs["Distortion"].default_value = 1.6
    sail_ribs.inputs["Detail"].default_value = 2.0
    n.link(shifted.outputs[0], sail_ribs.inputs["Vector"])
    rib_stripe = n.ramp(sail_ribs.outputs["Fac"], 0.44, 0.72)

    # Height field: crocodilian scales + dorsal scute armor + neural sail ribs.
    dome = n.math("POWER", groove, 0.56)
    height = n.math("ADD", n.math("MULTIPLY", dome, 1.00), n.math("MULTIPLY", plate, 1.45))
    height = n.math("ADD", height, n.math("MULTIPLY", n.math("MULTIPLY", sail, sail_ribs.outputs["Fac"]), 1.15))

    # Predator river-bank camouflage stripes + organic blotching.
    marks = _pattern(n, coords, x, y, z, appearance["pattern_style"], shift)
    marks = n.math(
        "MULTIPLY",
        marks,
        n.math("MULTIPLY", appearance["pattern_strength"], n.ramp(nz, -0.32, 0.36)),
    )
    blotch = n.new("ShaderNodeTexNoise")
    blotch.inputs["Scale"].default_value = 2.8
    blotch.inputs["Detail"].default_value = 4.5
    n.link(shifted.outputs[0], blotch.inputs["Vector"])

    base = n.mix(dorsal, _color(appearance, "flank"), _color(appearance, "dorsal"))
    base = n.mix(
        n.math("MULTIPLY", n.ramp(blotch.outputs["Fac"], 0.36, 0.72), 0.42),
        base,
        _color(appearance, "dorsal"),
    )

    # Keep pale belly countershading strictly away from mouth corners.
    corner = n.math(
        "SQRT",
        n.math(
            "ADD",
            n.math("POWER", n.math("SUBTRACT", y, landmarks["mouth_corner_y"]), 2.0),
            n.math("POWER", n.math("SUBTRACT", z, landmarks["mouth_z"][1]), 2.0),
        ),
    )
    belly = n.math("MULTIPLY", belly, n.ramp(corner, 0.045, 0.090))
    base = n.mix(belly, base, _color(appearance, "belly"))
    base = n.mix(marks, base, _color(appearance, "pattern"))

    # Vivid striped neural sail + bright sagittal cranial crest accent!
    sail_color = n.mix(rib_stripe, _color(appearance, "sail"), _color(appearance, "pattern"))
    base = n.mix(n.math("MULTIPLY", sail, appearance["accent_strength"]), base, sail_color)
    base = n.mix(n.math("MULTIPLY", crest, appearance["accent_strength"]), base, _color(appearance, "sail"))

    # Per-scale organic tonal variation + crisp dark inter-scale grooves.
    jitter = n.math("MULTIPLY_ADD", tint.outputs["Distance"], 0.16, 0.90)
    base = n.mix(
        n.math("MULTIPLY", n.math("SUBTRACT", 1.0, groove), 0.34),
        base,
        (0.032, 0.035, 0.030, 1.0),
    )
    shade = n.new("ShaderNodeMix")
    shade.data_type = "RGBA"
    shade.blend_type = "MULTIPLY"
    shade.inputs[0].default_value = 1.0
    n.link(base, shade.inputs[6])
    value = n.new("ShaderNodeCombineColor")
    for socket in value.inputs[:3]:
        n.link(jitter, socket)
    n.link(value.outputs[0], shade.inputs[7])
    color = shade.outputs[2]

    eye, rim, pupil, glint, socket_shade = _eye_masks(n, coords, landmarks)
    mouth = _mouth_mask(n, y, z, nx, ny, landmarks)
    color = n.mix(n.math("MULTIPLY", socket_shade, 0.40), color, (0.04, 0.04, 0.035, 1.0))
    # Warm dark fleshy-terracotta gums strictly inside mouth seam (zero black stain!).
    color = n.mix(mouth, color, (0.34, 0.13, 0.12, 1.0))
    color = n.mix(eye, color, _color(appearance, "eye"))
    color = n.mix(n.math("MULTIPLY", rim, 0.76), color, (0.04, 0.02, 0.008, 1.0))
    color = n.mix(pupil, color, (0.008, 0.007, 0.006, 1.0))
    color = n.mix(glint, color, (0.94, 0.92, 0.86, 1.0))
    n.link(color, shader.inputs["Base Color"])

    height = n.math("MULTIPLY", height, n.math("SUBTRACT", 1.0, eye))
    bump = n.new("ShaderNodeBump")
    bump.inputs["Strength"].default_value = appearance["scale_relief"]
    bump.inputs["Distance"].default_value = 0.0042
    n.link(height, bump.inputs["Height"])

    # Semi-aquatic river-predator PBR roughness: subtly damp crocodile hide (0.48-0.66),
    # slightly sleeker wet lower flanks/tail, glossy eye cornea (0.08).
    wet_low = n.ramp(z, landmarks["wet_z_high"], landmarks["wet_z_low"])
    rough = n.math("MULTIPLY_ADD", groove, -0.14, 0.66)
    rough = n.math("MULTIPLY_ADD", plate, -0.10, rough)
    rough = n.math("MULTIPLY_ADD", wet_low, -0.12, rough)
    rough = n.math("MULTIPLY_ADD", mouth, -0.26, rough)
    rough = n.math("MULTIPLY_ADD", eye, -0.78, rough, clamp=True)
    n.link(rough, shader.inputs["Roughness"])
    shader.inputs["Metallic"].default_value = 0.0
    n.link(bump.outputs["Normal"], shader.inputs["Normal"])
    return material


def keratin_material(appearance, tooth_z):
    """Two-zone rigid keratin: dark-streaked fishing/toe claws and sharp ivory crocodile teeth."""
    material = bpy.data.materials.new("Irritator keratin")
    material.use_nodes = True
    n = Nodes(material)
    shader = n.nodes["Principled BSDF"]
    coords = n.new("ShaderNodeTexCoord").outputs["Object"]
    parts = n.new("ShaderNodeSeparateXYZ")
    n.link(coords, parts.inputs[0])
    _, _, z = parts.outputs

    streak = n.new("ShaderNodeTexNoise")
    streak.inputs["Scale"].default_value = 52.0
    n.link(coords, streak.inputs["Vector"])

    claw = _color(appearance, "claw")
    color = n.mix(
        n.ramp(streak.outputs["Fac"], 0.35, 0.72),
        claw,
        tuple(v * 0.45 for v in claw[:3]) + (1.0,),
    )
    tooth_mask = n.ramp(z, tooth_z - 0.06, tooth_z + 0.02)
    color = n.mix(tooth_mask, color, tuple(_linear(v) for v in (0.93, 0.89, 0.76)) + (1.0,))

    n.link(color, shader.inputs["Base Color"])
    shader.inputs["Roughness"].default_value = 0.34
    shader.inputs["Metallic"].default_value = 0.0
    return material
