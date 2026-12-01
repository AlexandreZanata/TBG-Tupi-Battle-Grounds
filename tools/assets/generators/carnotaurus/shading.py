"""Procedural AAA Carnotaurus hide: pebbled abelisaurid scales, dermal osteoderms, predator striping, eyes, and fluted horns.

Bakes into 1024 px color/normal and 512 px ORM textures via Cycles so rich
armored reptile relief adds zero runtime shader or triangle overhead.
"""

import bpy

from generators.sculpt.bake import Nodes, color as _color, linear as _linear
from generators.theropod_sr.shading import _eye_masks, _mouth_mask, _pattern

COLOR_SIZE = 1024


def _osteoderm_studs(n, coords, x, y, z, nz, landmarks, offset):
    """Authentic Carnotaurus dermal osteoderm rows: spaced conical scale bosses
    along the nape, upper shoulders, flanks, and tail, leaving the saddle seat smooth.
    """
    skull_y = landmarks["skull_base"][1]
    behind_skull = n.ramp(y, skull_y - 0.04, skull_y + 0.14)
    before_tip = n.ramp(y, 2.35, 1.45)
    above_knees = n.ramp(z, 0.90, 1.18)
    upper_flanks = n.ramp(nz, -0.18, 0.45)

    # Clear the immediate dorsal saddle patch so osteoderm bumps stay out of the seat.
    abs_x = n.math("ABSOLUTE", x)
    saddle_y_dist = n.math("ABSOLUTE", n.math("SUBTRACT", y, 0.12))
    clear_saddle = n.math(
        "MAXIMUM",
        n.ramp(abs_x, 0.14, 0.24),
        n.ramp(saddle_y_dist, 0.22, 0.34),
    )

    zone = n.math(
        "MULTIPLY",
        n.math("MULTIPLY", behind_skull, before_tip),
        n.math("MULTIPLY", n.math("MULTIPLY", above_knees, upper_flanks), clear_saddle),
    )

    # Stretched Voronoi F1 produces spaced conical osteoderm bosses aligned in rows.
    vec = n.new("ShaderNodeVectorMath", _operation="MULTIPLY_ADD")
    n.link(coords, vec.inputs[0])
    vec.inputs[1].default_value = (13.0, 9.5, 13.0)
    vec.inputs[2].default_value = offset
    bosses = n.new("ShaderNodeTexVoronoi", _feature="F1", _voronoi_dimensions="3D")
    bosses.inputs["Randomness"].default_value = 0.55
    n.link(vec.outputs[0], bosses.inputs["Vector"])
    stud = n.ramp(bosses.outputs["Distance"], 0.34, 0.06)
    stud = n.math("POWER", stud, 1.35)
    return n.math("MULTIPLY", stud, zone)


def _nape_bristles(n, coords, x, y, z, nz, landmarks, offset):
    """Subtle prehistoric coarse bristles strictly along the dorsal neck crest."""
    skull_y = landmarks["skull_base"][1]
    neck_zone = n.math(
        "MULTIPLY",
        n.ramp(y, skull_y - 0.02, skull_y + 0.08),
        n.ramp(y, -0.25, -0.45),
    )
    mid_ridge = n.math("MULTIPLY", n.ramp(n.math("ABSOLUTE", x), 0.11, 0.0), n.ramp(nz, 0.42, 0.88))
    mask = n.math("MULTIPLY", neck_zone, mid_ridge)

    vec = n.new("ShaderNodeVectorMath", _operation="MULTIPLY_ADD")
    n.link(coords, vec.inputs[0])
    vec.inputs[1].default_value = (210.0, 26.0, 210.0)
    vec.inputs[2].default_value = offset
    noise = n.new("ShaderNodeTexNoise")
    noise.inputs["Detail"].default_value = 3.0
    noise.inputs["Roughness"].default_value = 0.6
    n.link(vec.outputs[0], noise.inputs["Vector"])
    strands = n.ramp(noise.outputs["Fac"], 0.34, 0.74)
    return mask, strands


def skin_material(appearance, landmarks, seed):
    """Procedural Carnotaurus armored hide steered strictly by recipe appearance parameters."""
    material = bpy.data.materials.new("Carnotaurus sculpt skin")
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
    shift = (seed % 997) * 0.017
    offset = (shift, shift * 0.67, shift * 0.31)

    dorsal = n.ramp(nz, -0.10, 0.70)
    belly = n.ramp(nz, -0.22, -0.82)

    # Interlocking pebbled abelisaurid scales (larger on torso/legs, finer on bulldog snout).
    scale_mm = appearance["scale_size_mm"]
    size = n.new("ShaderNodeMath", _operation="MULTIPLY_ADD")
    n.link(dorsal, size.inputs[0])
    size.inputs[1].default_value = 1000.0 / scale_mm * -0.28
    size.inputs[2].default_value = 1000.0 / scale_mm
    shifted = n.new("ShaderNodeVectorMath", _operation="ADD")
    n.link(coords, shifted.inputs[0])
    shifted.inputs[1].default_value = offset
    cells = n.new("ShaderNodeTexVoronoi", _feature="DISTANCE_TO_EDGE", _voronoi_dimensions="3D")
    cells.inputs["Randomness"].default_value = 0.88
    n.link(shifted.outputs[0], cells.inputs["Vector"])
    n.link(size.outputs[0], cells.inputs["Scale"])
    tint = n.new("ShaderNodeTexVoronoi", _feature="F1", _voronoi_dimensions="3D")
    tint.inputs["Randomness"].default_value = 0.88
    n.link(shifted.outputs[0], tint.inputs["Vector"])
    n.link(size.outputs[0], tint.inputs["Scale"])
    groove = n.ramp(cells.outputs["Distance"], 0.0, 0.11)

    # Prominent dorsal spine scutes + authentic lateral osteoderm stud rows.
    scutes = n.new("ShaderNodeTexVoronoi", _feature="DISTANCE_TO_EDGE", _voronoi_dimensions="3D")
    scutes.inputs["Scale"].default_value = 1000.0 / (scale_mm * 2.6)
    n.link(shifted.outputs[0], scutes.inputs["Vector"])
    ridge = n.ramp(n.math("ABSOLUTE", x), 0.085, 0.0)
    plate = n.math(
        "MULTIPLY",
        n.math("MULTIPLY", ridge, dorsal),
        n.ramp(scutes.outputs["Distance"], 0.0, 0.14),
    )
    osteoderms = _osteoderm_studs(n, coords, x, y, z, nz, landmarks, offset)
    bristle_mask, bristle_strands = _nape_bristles(n, coords, x, y, z, nz, landmarks, offset)

    # Heavy bull-neck throat & shoulder skin folds.
    folds_wave = n.new("ShaderNodeTexWave", _wave_type="BANDS", _bands_direction="Z")
    folds_wave.inputs["Scale"].default_value = 22.0
    folds_wave.inputs["Distortion"].default_value = 3.8
    folds_wave.inputs["Detail"].default_value = 2.0
    n.link(shifted.outputs[0], folds_wave.inputs["Vector"])
    throat = n.math("MULTIPLY", belly, n.ramp(y, -0.45, -0.95))
    folds = n.math("MULTIPLY", throat, folds_wave.outputs["Fac"])

    # Layered height field: pebbled scale domes + raised osteoderm bosses + dorsal scutes + neck bristles.
    dome = n.math("POWER", groove, 0.56)
    height = n.math("ADD", n.math("MULTIPLY", dome, 1.05), n.math("MULTIPLY", plate, 1.35))
    height = n.math("ADD", height, n.math("MULTIPLY", osteoderms, 1.85))
    height = n.math("ADD", height, n.math("MULTIPLY", n.math("MULTIPLY", bristle_mask, bristle_strands), 0.85))
    height = n.math("SUBTRACT", height, n.math("MULTIPLY", folds, 0.72))

    # Predator camouflage markings + macro tonal depth.
    marks = _pattern(n, coords, x, y, z, appearance["pattern_style"], shift)
    marks = n.math(
        "MULTIPLY",
        marks,
        n.math("MULTIPLY", appearance["pattern_strength"], n.ramp(nz, -0.32, 0.34)),
    )
    blotch = n.new("ShaderNodeTexNoise")
    blotch.inputs["Scale"].default_value = 3.2
    blotch.inputs["Detail"].default_value = 5.0
    n.link(shifted.outputs[0], blotch.inputs["Vector"])

    base = n.mix(dorsal, _color(appearance, "flank"), _color(appearance, "dorsal"))
    base = n.mix(
        n.math("MULTIPLY", n.ramp(blotch.outputs["Fac"], 0.34, 0.72), 0.44),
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
    belly = n.math("MULTIPLY", belly, n.ramp(corner, 0.050, 0.095))
    base = n.mix(belly, base, _color(appearance, "belly"))
    base = n.mix(marks, base, _color(appearance, "pattern"))

    # Bold brow/horn-base + osteoderm accent highlights (reads sharply from elevated game camera!).
    brow_z = n.ramp(z, landmarks["snout"][2] + 0.08, landmarks["snout"][2] + 0.22)
    head_y = n.ramp(y, landmarks["skull_base"][1] + 0.06, landmarks["skull_base"][1] - 0.14)
    brow_accent = n.math("MULTIPLY", n.math("MULTIPLY", brow_z, head_y), n.ramp(nz, -0.1, 0.55))
    accent_mask = n.math(
        "MAXIMUM",
        brow_accent,
        n.math("MULTIPLY", osteoderms, 0.78),
    )
    base = n.mix(
        n.math("MULTIPLY", accent_mask, appearance["accent_strength"]),
        base,
        _color(appearance, "accent"),
    )

    # Darken bony horn base smoothly toward the keratin horn sheath transition.
    horn_fade = n.math(
        "MULTIPLY",
        n.ramp(z, landmarks["horn_z"] - 0.06, landmarks["horn_z"] + 0.05),
        n.ramp(n.math("ABSOLUTE", x), 0.075, 0.145),
    )
    horn_col = _color(appearance, "horn")
    base = n.mix(n.math("MULTIPLY", horn_fade, 0.85), base, horn_col)

    # Per-scale organic tonal variation + crisp dark grooves between scales.
    jitter = n.math("MULTIPLY_ADD", tint.outputs["Distance"], 0.16, 0.90)
    base = n.mix(
        n.math("MULTIPLY", n.math("SUBTRACT", 1.0, groove), 0.34),
        base,
        (0.035, 0.032, 0.028, 1.0),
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
    color = n.mix(n.math("MULTIPLY", socket_shade, 0.42), color, (0.045, 0.040, 0.035, 1.0))
    # Warm dark fleshy-terracotta gums strictly inside mouth seam (never black stain!).
    color = n.mix(mouth, color, (0.34, 0.12, 0.11, 1.0))
    color = n.mix(eye, color, _color(appearance, "eye"))
    color = n.mix(n.math("MULTIPLY", rim, 0.76), color, (0.04, 0.02, 0.008, 1.0))
    color = n.mix(pupil, color, (0.008, 0.007, 0.006, 1.0))
    color = n.mix(glint, color, (0.94, 0.92, 0.86, 1.0))
    n.link(color, shader.inputs["Base Color"])

    height = n.math("MULTIPLY", height, n.math("SUBTRACT", 1.0, eye))
    bump = n.new("ShaderNodeBump")
    bump.inputs["Strength"].default_value = appearance["scale_relief"]
    bump.inputs["Distance"].default_value = 0.0045
    n.link(height, bump.inputs["Height"])

    # Calibrated dielectric PBR roughness: rugged leathery scales (0.56-0.74), slightly burnished
    # osteoderm bosses (0.48), damp gums (0.42), glossy cornea eye (0.08).
    rough = n.math("MULTIPLY_ADD", groove, -0.15, 0.74)
    rough = n.math("MULTIPLY_ADD", osteoderms, -0.14, rough)
    rough = n.math("MULTIPLY_ADD", plate, -0.08, rough)
    rough = n.math("MULTIPLY_ADD", mouth, -0.30, rough)
    rough = n.math("MULTIPLY_ADD", eye, -0.78, rough, clamp=True)
    n.link(rough, shader.inputs["Roughness"])
    shader.inputs["Metallic"].default_value = 0.0
    n.link(bump.outputs["Normal"], shader.inputs["Normal"])
    return material


def keratin_material(appearance, tooth_z, horn_z):
    """Three-zone rigid keratin: dark streaked claws, ivory teeth, and fluted dark-tipped bull horns."""
    material = bpy.data.materials.new("Carnotaurus keratin")
    material.use_nodes = True
    n = Nodes(material)
    shader = n.nodes["Principled BSDF"]
    coords = n.new("ShaderNodeTexCoord").outputs["Object"]
    parts = n.new("ShaderNodeSeparateXYZ")
    n.link(coords, parts.inputs[0])
    _, _, z = parts.outputs

    streak = n.new("ShaderNodeTexNoise")
    streak.inputs["Scale"].default_value = 55.0
    n.link(coords, streak.inputs["Vector"])

    # Growth rings along the twin brow horns.
    rings = n.new("ShaderNodeTexWave", _wave_type="BANDS", _bands_direction="Z")
    rings.inputs["Scale"].default_value = 24.0
    rings.inputs["Distortion"].default_value = 2.6
    rings.inputs["Detail"].default_value = 2.5
    n.link(coords, rings.inputs["Vector"])

    claw = _color(appearance, "claw")
    color = n.mix(
        n.ramp(streak.outputs["Fac"], 0.35, 0.72),
        claw,
        tuple(v * 0.48 for v in claw[:3]) + (1.0,),
    )

    # Ivory teeth inside the jaws (between tooth_z and horn_z).
    tooth_mask = n.math(
        "MULTIPLY",
        n.ramp(z, tooth_z - 0.04, tooth_z),
        n.ramp(z, horn_z + 0.02, horn_z - 0.04),
    )
    color = n.mix(tooth_mask, color, tuple(_linear(v) for v in (0.91, 0.86, 0.72)) + (1.0,))

    # Fluted twin brow horns: weathered bone-horn base darkening dramatically toward tips!
    horn_mask = n.ramp(z, horn_z - 0.02, horn_z + 0.03)
    horn_base = _color(appearance, "horn")
    horn_tip = tuple(v * 0.24 for v in horn_base[:3]) + (1.0,)
    tip_grad = n.ramp(z, horn_z + 0.04, horn_z + 0.24)
    horn_col = n.mix(tip_grad, horn_base, horn_tip)
    horn_col = n.mix(
        n.math("MULTIPLY", n.ramp(rings.outputs["Fac"], 0.30, 0.75), 0.35),
        horn_col,
        tuple(v * 0.55 for v in horn_base[:3]) + (1.0,),
    )
    color = n.mix(horn_mask, color, horn_col)

    n.link(color, shader.inputs["Base Color"])
    bump = n.new("ShaderNodeBump")
    bump.inputs["Strength"].default_value = 0.28
    bump.inputs["Distance"].default_value = 0.003
    n.link(n.math("MULTIPLY", horn_mask, rings.outputs["Fac"]), bump.inputs["Height"])
    n.link(bump.outputs["Normal"], shader.inputs["Normal"])
    shader.inputs["Roughness"].default_value = 0.38
    shader.inputs["Metallic"].default_value = 0.0
    return material
