"""Procedural raptor skin on the sculpt: scales, scutes, folds, markings, eyes, gums (ART-009).

The graph uses object-space nodes only and is steered by recipe numbers.
`sculpt.bake` turns it into runtime textures. Skin stays dielectric.
"""

import bpy

from generators.sculpt.bake import Nodes, color as _color, linear as _linear

COLOR_SIZE = 1024


def skin_material(appearance, landmarks, seed):
    """The sculpt's procedural skin: one graph, steered by recipe numbers."""
    material = bpy.data.materials.new("Theropod SR sculpt skin")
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
    nx, _, nz = normal_xyz.outputs
    offset = (seed % 997) * 0.013

    # Dorsal mask: up-facing skin plus a band along the spine.
    dorsal = n.ramp(nz, -0.15, 0.75)
    belly = n.ramp(nz, -0.25, -0.85)

    # Scales: Voronoi cells, larger on the back, finer on belly and face.
    scale_mm = appearance["scale_size_mm"]
    size = n.new("ShaderNodeMath", _operation="MULTIPLY_ADD")
    n.link(dorsal, size.inputs[0])
    size.inputs[1].default_value = 1000.0 / scale_mm * -0.35
    size.inputs[2].default_value = 1000.0 / scale_mm
    shifted = n.new("ShaderNodeVectorMath", _operation="ADD")
    n.link(coords, shifted.inputs[0])
    shifted.inputs[1].default_value = (offset, offset * 0.7, offset * 0.3)
    cells = n.new("ShaderNodeTexVoronoi", _feature="DISTANCE_TO_EDGE", _voronoi_dimensions="3D")
    cells.inputs["Randomness"].default_value = 0.85
    n.link(shifted.outputs[0], cells.inputs["Vector"])
    n.link(size.outputs[0], cells.inputs["Scale"])
    tint = n.new("ShaderNodeTexVoronoi", _feature="F1", _voronoi_dimensions="3D")
    tint.inputs["Randomness"].default_value = 0.85
    n.link(shifted.outputs[0], tint.inputs["Vector"])
    n.link(size.outputs[0], tint.inputs["Scale"])
    groove = n.ramp(cells.outputs["Distance"], 0.0, 0.09)

    # Dorsal scutes: a coarse row of raised plates along the back and tail.
    scutes = n.new("ShaderNodeTexVoronoi", _feature="DISTANCE_TO_EDGE", _voronoi_dimensions="3D")
    scutes.inputs["Scale"].default_value = 1000.0 / (scale_mm * 2.6)
    n.link(shifted.outputs[0], scutes.inputs["Vector"])
    ridge = n.ramp(n.math("ABSOLUTE", x), 0.07, 0.0)
    plate = n.math("MULTIPLY", n.math("MULTIPLY", ridge, dorsal),
                   n.ramp(scutes.outputs["Distance"], 0.0, 0.12))

    # Folds: bands across the throat and behind the knees and ankles.
    folds_wave = n.new("ShaderNodeTexWave", _wave_type="BANDS", _bands_direction="Z")
    folds_wave.inputs["Scale"].default_value = 28.0
    folds_wave.inputs["Distortion"].default_value = 3.5
    folds_wave.inputs["Detail"].default_value = 2.0
    n.link(shifted.outputs[0], folds_wave.inputs["Vector"])
    throat = n.math("MULTIPLY", belly, n.ramp(y, -0.35, -0.75))
    folds = n.math("MULTIPLY", throat, folds_wave.outputs["Fac"])

    # Height for bump: scale domes, grooves, plates and folds.
    dome = n.math("POWER", groove, 0.6)
    height = n.math("ADD", n.math("MULTIPLY", dome, 1.0), n.math("MULTIPLY", plate, 1.6))
    height = n.math("SUBTRACT", height, n.math("MULTIPLY", folds, 0.8))
    bump = n.new("ShaderNodeBump")
    bump.inputs["Strength"].default_value = appearance["scale_relief"]
    bump.inputs["Distance"].default_value = 0.004
    n.link(height, bump.inputs["Height"])

    # Markings: pattern style 0 = broken stripes, 1 = mottled spots, 2 = bold bands.
    style = appearance["pattern_style"]
    marks = _pattern(n, coords, x, y, z, style, offset)
    marks = n.math("MULTIPLY", marks, n.math("MULTIPLY", appearance["pattern_strength"],
                                                n.ramp(nz, -0.35, 0.35)))

    blotch = n.new("ShaderNodeTexNoise")
    blotch.inputs["Scale"].default_value = 3.2
    blotch.inputs["Detail"].default_value = 4.0
    n.link(shifted.outputs[0], blotch.inputs["Vector"])
    base = n.mix(dorsal, _color(appearance, "flank"), _color(appearance, "dorsal"))
    base = n.mix(n.math("MULTIPLY", n.ramp(blotch.outputs["Fac"], 0.35, 0.75), 0.35), base,
                 _color(appearance, "dorsal"))
    # The runtime mesh folds into the mouth corner; keep belly tone away from it.
    corner = n.math("SQRT", n.math("ADD", n.math("POWER", n.math("SUBTRACT", y, landmarks["mouth_corner_y"]), 2.0),
                                    n.math("POWER", n.math("SUBTRACT", z, landmarks["mouth_z"][1]), 2.0)))
    belly = n.math("MULTIPLY", belly, n.ramp(corner, 0.035, 0.06))
    base = n.mix(belly, base, _color(appearance, "belly"))
    base = n.mix(marks, base, _color(appearance, "pattern"))
    accent = _accent_mask(n, x, y, z, nz, landmarks)
    base = n.mix(n.math("MULTIPLY", accent, appearance["accent_strength"]), base, _color(appearance, "accent"))
    # Per-scale value jitter and darker grooves keep the surface organic.
    jitter = n.math("MULTIPLY_ADD", tint.outputs["Distance"], 0.14, 0.90)
    base = n.mix(n.math("MULTIPLY", n.math("SUBTRACT", 1.0, groove), 0.22), base, (0.05, 0.045, 0.04, 1.0))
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

    eye, rim, pupil = _eye_masks(n, coords, landmarks)
    mouth = _mouth_mask(n, y, z, nx, landmarks)
    color = n.mix(mouth, color, (0.36, 0.13, 0.12, 1.0))
    color = n.mix(eye, color, _color(appearance, "eye"))
    color = n.mix(n.math("MULTIPLY", rim, 0.65), color, (0.06, 0.035, 0.01, 1.0))
    color = n.mix(pupil, color, (0.012, 0.010, 0.008, 1.0))
    n.link(color, shader.inputs["Base Color"])

    rough = n.math("MULTIPLY_ADD", groove, -0.12, 0.86)
    rough = n.math("MULTIPLY_ADD", plate, -0.10, rough)
    rough = n.math("MULTIPLY_ADD", mouth, -0.35, rough)
    rough = n.math("MULTIPLY_ADD", eye, -0.72, rough, clamp=True)
    n.link(rough, shader.inputs["Roughness"])
    shader.inputs["Metallic"].default_value = 0.0
    n.link(bump.outputs["Normal"], shader.inputs["Normal"])
    return material


def _pattern(n, coords, x, y, z, style, offset):
    warp = n.new("ShaderNodeTexNoise")
    warp.inputs["Scale"].default_value = 2.2
    warp.inputs["Detail"].default_value = 3.0
    n.link(coords, warp.inputs["Vector"])
    if style < 0.5:
        bands = n.new("ShaderNodeTexWave", _wave_type="BANDS", _bands_direction="Y")
        bands.inputs["Scale"].default_value = 4.2
        bands.inputs["Distortion"].default_value = 7.5
        bands.inputs["Detail"].default_value = 3.0
        n.link(coords, bands.inputs["Vector"])
        broken = n.math("MULTIPLY", n.ramp(bands.outputs["Fac"], 0.62, 0.86), n.ramp(warp.outputs["Fac"], 0.38, 0.55))
        return broken
    if style < 1.5:
        # Irregular blotches: noise-displaced, stretched along the body axis.
        bent = n.new("ShaderNodeVectorMath", _operation="MULTIPLY_ADD")
        n.link(warp.outputs["Color"], bent.inputs[0])
        bent.inputs[1].default_value = (0.18, 0.18, 0.18)
        n.link(coords, bent.inputs[2])
        stretched = n.new("ShaderNodeVectorMath", _operation="MULTIPLY")
        n.link(bent.outputs[0], stretched.inputs[0])
        stretched.inputs[1].default_value = (1.0, 0.55, 1.0)
        spots = n.new("ShaderNodeTexVoronoi", _feature="F1", _voronoi_dimensions="3D")
        spots.inputs["Scale"].default_value = 6.5
        spots.inputs["Randomness"].default_value = 1.0
        n.link(stretched.outputs[0], spots.inputs["Vector"])
        dark = n.ramp(spots.outputs["Distance"], 0.42, 0.24)
        return n.math("MULTIPLY", dark, n.ramp(warp.outputs["Fac"], 0.32, 0.52))
    bands = n.new("ShaderNodeTexWave", _wave_type="BANDS", _bands_direction="Y")
    bands.inputs["Scale"].default_value = 3.0
    bands.inputs["Distortion"].default_value = 2.5
    bands.inputs["Detail"].default_value = 1.0
    n.link(coords, bands.inputs["Vector"])
    return n.ramp(bands.outputs["Fac"], 0.55, 0.68)


def _distance_to(n, coords, point):
    delta = n.new("ShaderNodeVectorMath", _operation="DISTANCE")
    n.link(coords, delta.inputs[0])
    delta.inputs[1].default_value = tuple(point)
    return delta.outputs["Value"]


def _accent_mask(n, x, y, z, nz, landmarks):
    """Brow, crest and shoulder markings used by the bolder variants."""
    brow = n.ramp(z, landmarks["snout"][2] + 0.10, landmarks["snout"][2] + 0.14)
    head = n.ramp(y, landmarks["skull_base"][1] + 0.02, landmarks["skull_base"][1] - 0.10)
    crest = n.math("MULTIPLY", brow, head)
    return n.math("MULTIPLY", crest, n.ramp(nz, 0.1, 0.6))


def _eye_masks(n, coords, landmarks):
    """Eyeball, darker iris rim and a vertical slit pupil on the outward face."""
    eye_mask = rim_mask = pupil_mask = None
    radius = landmarks["eye_radius"]
    for center, pupil_center in landmarks["eyes"]:
        distance = _distance_to(n, coords, center)
        eye = n.ramp(distance, radius + 0.0035, radius + 0.0008)
        offset = n.new("ShaderNodeVectorMath", _operation="SUBTRACT")
        n.link(coords, offset.inputs[0])
        offset.inputs[1].default_value = tuple(pupil_center)
        parts = n.new("ShaderNodeSeparateXYZ")
        n.link(offset.outputs[0], parts.inputs[0])
        spread = n.math("ADD", n.math("POWER", parts.outputs[1], 2.0), n.math("POWER", parts.outputs[2], 2.0))
        rim = n.math("MULTIPLY", n.ramp(spread, (radius * 0.55) ** 2, (radius * 0.85) ** 2), eye)
        slit = n.math("ADD", n.math("POWER", parts.outputs[1], 2.0),
                      n.math("MULTIPLY", n.math("POWER", parts.outputs[2], 2.0), 0.10))
        pupil = n.math("MULTIPLY", n.ramp(slit, (radius * 0.24) ** 2, (radius * 0.16) ** 2), eye)
        eye_mask = eye if eye_mask is None else n.math("MAXIMUM", eye_mask, eye)
        rim_mask = rim if rim_mask is None else n.math("MAXIMUM", rim_mask, rim)
        pupil_mask = pupil if pupil_mask is None else n.math("MAXIMUM", pupil_mask, pupil)
    return eye_mask, rim_mask, pupil_mask


def _mouth_mask(n, y, z, nx, landmarks):
    """Gums and palate: inside the lip cut, facing up or down rather than out."""
    low, high = landmarks["mouth_z"]
    inside = n.math("MULTIPLY", n.ramp(z, low - 0.022, low - 0.010), n.ramp(z, high + 0.022, high + 0.010))
    # The lip line continues a little behind the corner so the fold stays dark.
    inside = n.math("MULTIPLY", inside, n.ramp(y, landmarks["mouth_corner_y"] + 0.045,
                                                 landmarks["mouth_corner_y"] + 0.020))
    # Everything in the lip cut that does not face sideways is mouth: palate,
    # gums and the corner's end walls, which the runtime bake can see into.
    facing = n.ramp(n.math("ABSOLUTE", nx), 0.80, 0.55)
    return n.math("MULTIPLY", inside, facing)


def keratin_material(appearance, tooth_height):
    """Claws take the recipe color; teeth (above `tooth_height`) are ivory."""
    material = bpy.data.materials.new("Theropod SR keratin")
    material.use_nodes = True
    n = Nodes(material)
    shader = n.nodes["Principled BSDF"]
    coords = n.new("ShaderNodeTexCoord").outputs["Object"]
    parts = n.new("ShaderNodeSeparateXYZ")
    n.link(coords, parts.inputs[0])
    streak = n.new("ShaderNodeTexNoise")
    streak.inputs["Scale"].default_value = 60.0
    n.link(coords, streak.inputs["Vector"])
    claw = _color(appearance, "claw")
    color = n.mix(n.ramp(streak.outputs["Fac"], 0.35, 0.7), claw, tuple(v * 0.55 for v in claw[:3]) + (1.0,))
    tooth = n.ramp(parts.outputs[2], tooth_height - 0.02, tooth_height)
    color = n.mix(tooth, color, tuple(_linear(v) for v in (0.88, 0.84, 0.72)) + (1.0,))
    n.link(color, shader.inputs["Base Color"])
    shader.inputs["Roughness"].default_value = 0.36
    shader.inputs["Metallic"].default_value = 0.0
    return material
