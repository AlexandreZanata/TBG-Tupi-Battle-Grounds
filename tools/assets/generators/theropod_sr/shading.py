"""Procedural raptor skin on the sculpt: scales, fine protofeathers/pelage, scutes, markings, eyes, gums (ART-009).

The graph uses object-space nodes only and is steered by recipe numbers.
`sculpt.bake` turns it into runtime textures (1024 px color/normal, 512 px ORM)
so fine reptilian scales and prehistoric downy pelage / protofeather filaments
add zero runtime shader or triangle overhead. Skin stays dielectric.
"""

import bpy

from generators.sculpt.bake import Nodes, color as _color, linear as _linear

COLOR_SIZE = 1024


def _stretched(n, coords, scale, stretch, offset):
    vector = n.new("ShaderNodeVectorMath", _operation="MULTIPLY_ADD")
    n.link(coords, vector.inputs[0])
    vector.inputs[1].default_value = tuple(scale * value for value in stretch)
    vector.inputs[2].default_value = offset
    return vector.outputs[0]


def _pelage(n, coords, x, y, z, nz, landmarks, offset):
    """Fine prehistoric hairs & downy protofeathers across the crown, nape, back,
    flanks, shoulders, upper thighs and tail base — transitioning cleanly into
    bare reptilian scales on the snout, shins, feet and tail tip.
    """
    snout_y = landmarks["snout"][1]
    skull_y = landmarks["skull_base"][1]
    # Keep snout and face front scaly; feathering begins behind the eyes/brows.
    behind_face = n.ramp(y, skull_y - 0.05, skull_y + 0.08)
    # Taper out toward the slender tail tip so the tail stays scaly.
    before_tail_tip = n.ramp(y, 1.35, 0.55)
    # Keep shins and feet scaly; cover torso, neck, crown and upper thighs.
    above_shins = n.ramp(z, 0.62, 0.88)
    # Stronger pelage on dorsal/upper flanks, fading softly toward the scaly belly.
    upper_body = n.ramp(nz, -0.30, 0.42)
    mask = n.math("MULTIPLY", n.math("MULTIPLY", behind_face, before_tail_tip),
                  n.math("MULTIPLY", above_shins, upper_body))

    # Fine downy hair filaments flowing front-to-back along the body axis (-Y -> +Y).
    fine_body = n.new("ShaderNodeTexNoise")
    fine_body.inputs["Detail"].default_value = 3.0
    fine_body.inputs["Roughness"].default_value = 0.62
    n.link(_stretched(n, coords, 260.0, (1.0, 0.12, 1.0), offset), fine_body.inputs["Vector"])

    # Downward-swept hair filaments along thighs & shoulders.
    thigh_zone = n.math("MULTIPLY", n.ramp(z, 1.15, 0.72), n.ramp(n.math("ABSOLUTE", x), 0.10, 0.22))
    fine_leg = n.new("ShaderNodeTexNoise")
    fine_leg.inputs["Detail"].default_value = 3.0
    fine_leg.inputs["Roughness"].default_value = 0.62
    n.link(_stretched(n, coords, 250.0, (1.0, 0.45, 0.14), offset), fine_leg.inputs["Vector"])
    strands = n.math("ADD",
                     n.math("MULTIPLY", fine_body.outputs["Fac"], n.math("SUBTRACT", 1.0, thigh_zone)),
                     n.math("MULTIPLY", fine_leg.outputs["Fac"], thigh_zone))
    strands = n.ramp(strands, 0.32, 0.74)

    # Coarse layered protofeather tufts & nape quills (wavy locks flowing back).
    tufts = n.new("ShaderNodeTexWave", _wave_type="BANDS", _bands_direction="X")
    tufts.inputs["Scale"].default_value = 36.0
    tufts.inputs["Distortion"].default_value = 8.5
    tufts.inputs["Detail"].default_value = 3.0
    n.link(_stretched(n, coords, 1.0, (1.0, 0.22, 1.0), offset), tufts.inputs["Vector"])
    locks = n.ramp(tufts.outputs["Fac"], 0.28, 0.82)

    # Thicker plumed ruff along the dorsal spine and neck crest.
    crest = n.math("MULTIPLY", n.ramp(n.math("ABSOLUTE", x), 0.14, 0.0), n.ramp(nz, 0.25, 0.85))
    density = n.math("MAXIMUM", n.math("MULTIPLY", mask, 0.82),
                     n.math("MULTIPLY", n.math("MULTIPLY", behind_face, crest), 1.0))
    return density, strands, locks


def skin_material(appearance, landmarks, seed):
    """The sculpt's procedural skin + prehistoric pelage: one graph, steered by recipe numbers."""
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
    nx, ny, nz = normal_xyz.outputs
    shift = (seed % 997) * 0.013
    offset = (shift, shift * 0.7, shift * 0.3)

    # Dorsal & ventral countershading masks.
    dorsal = n.ramp(nz, -0.10, 0.72)
    belly = n.ramp(nz, -0.22, -0.82)

    # Reptilian scales: interlocking Voronoi cells, coarser on dorsal/legs, finer on face/belly.
    scale_mm = appearance["scale_size_mm"]
    size = n.new("ShaderNodeMath", _operation="MULTIPLY_ADD")
    n.link(dorsal, size.inputs[0])
    size.inputs[1].default_value = 1000.0 / scale_mm * -0.32
    size.inputs[2].default_value = 1000.0 / scale_mm
    shifted = n.new("ShaderNodeVectorMath", _operation="ADD")
    n.link(coords, shifted.inputs[0])
    shifted.inputs[1].default_value = offset
    cells = n.new("ShaderNodeTexVoronoi", _feature="DISTANCE_TO_EDGE", _voronoi_dimensions="3D")
    cells.inputs["Randomness"].default_value = 0.86
    n.link(shifted.outputs[0], cells.inputs["Vector"])
    n.link(size.outputs[0], cells.inputs["Scale"])
    tint = n.new("ShaderNodeTexVoronoi", _feature="F1", _voronoi_dimensions="3D")
    tint.inputs["Randomness"].default_value = 0.86
    n.link(shifted.outputs[0], tint.inputs["Vector"])
    n.link(size.outputs[0], tint.inputs["Scale"])
    groove = n.ramp(cells.outputs["Distance"], 0.0, 0.10)

    # Dorsal scutes: raised osteoderm plates along back and tail ridge.
    scutes = n.new("ShaderNodeTexVoronoi", _feature="DISTANCE_TO_EDGE", _voronoi_dimensions="3D")
    scutes.inputs["Scale"].default_value = 1000.0 / (scale_mm * 2.5)
    n.link(shifted.outputs[0], scutes.inputs["Vector"])
    ridge = n.ramp(n.math("ABSOLUTE", x), 0.065, 0.0)
    plate = n.math("MULTIPLY", n.math("MULTIPLY", ridge, dorsal),
                   n.ramp(scutes.outputs["Distance"], 0.0, 0.14))

    # Fine prehistoric pelage / downy protofeathers on nape, back, flanks and haunches.
    pelage_mask, hair_strands, feather_locks = _pelage(n, coords, x, y, z, nz, landmarks, offset)

    # Throat and joint skin folds.
    folds_wave = n.new("ShaderNodeTexWave", _wave_type="BANDS", _bands_direction="Z")
    folds_wave.inputs["Scale"].default_value = 28.0
    folds_wave.inputs["Distortion"].default_value = 3.5
    folds_wave.inputs["Detail"].default_value = 2.0
    n.link(shifted.outputs[0], folds_wave.inputs["Vector"])
    throat = n.math("MULTIPLY", belly, n.ramp(y, -0.35, -0.78))
    folds = n.math("MULTIPLY", throat, folds_wave.outputs["Fac"])

    # Height for bump: crisp reptilian scale domes on bare skin, layered into directional
    # protofeather/hair filaments in feathered zones so both tactile textures read sharply.
    dome = n.math("POWER", groove, 0.55)
    scale_height = n.math("ADD", n.math("MULTIPLY", dome, 1.05), n.math("MULTIPLY", plate, 1.4))
    pelage_height = n.math("ADD", n.math("MULTIPLY", hair_strands, 0.95),
                           n.math("MULTIPLY", feather_locks, 0.65))
    height = n.math("ADD",
                    n.math("MULTIPLY", scale_height, n.math("SUBTRACT", 1.0, n.math("MULTIPLY", pelage_mask, 0.62))),
                    n.math("MULTIPLY", pelage_height, n.math("MULTIPLY", pelage_mask, 1.15)))
    height = n.math("SUBTRACT", height, n.math("MULTIPLY", folds, 0.75))

    # Natural organic camouflage markings: broken tiger stripes + subtle mottled saddles.
    style = appearance["pattern_style"]
    marks = _pattern(n, coords, x, y, z, style, shift)
    marks = n.math("MULTIPLY", marks, n.math("MULTIPLY", appearance["pattern_strength"],
                                                n.ramp(nz, -0.35, 0.32)))

    blotch = n.new("ShaderNodeTexNoise")
    blotch.inputs["Scale"].default_value = 3.6
    blotch.inputs["Detail"].default_value = 5.0
    n.link(shifted.outputs[0], blotch.inputs["Vector"])
    base = n.mix(dorsal, _color(appearance, "flank"), _color(appearance, "dorsal"))
    base = n.mix(n.math("MULTIPLY", n.ramp(blotch.outputs["Fac"], 0.34, 0.72), 0.42), base,
                 _color(appearance, "dorsal"))
    # Keep pale belly tone away from mouth corners.
    corner = n.math("SQRT", n.math("ADD", n.math("POWER", n.math("SUBTRACT", y, landmarks["mouth_corner_y"]), 2.0),
                                    n.math("POWER", n.math("SUBTRACT", z, landmarks["mouth_z"][1]), 2.0)))
    belly = n.math("MULTIPLY", belly, n.ramp(corner, 0.040, 0.075))
    base = n.mix(belly, base, _color(appearance, "belly"))
    base = n.mix(marks, base, _color(appearance, "pattern"))
    accent = _accent_mask(n, x, y, z, nz, landmarks)
    base = n.mix(n.math("MULTIPLY", accent, appearance["accent_strength"]), base, _color(appearance, "accent"))

    # Pelage color depth: deeper umber/olive under-down + sunlit ochre-tipped protofeathers.
    pelage_under = tuple(v * 0.42 for v in _color(appearance, "dorsal")[:3]) + (1.0,)
    pelage_tip = tuple(min(1.0, v * 1.38 + 0.025) for v in _color(appearance, "flank")[:3]) + (1.0,)
    under_mix = n.math("MULTIPLY", pelage_mask, n.math("MULTIPLY", n.math("SUBTRACT", 1.0, hair_strands), 0.46))
    tip_mix = n.math("MULTIPLY", pelage_mask,
                     n.math("MULTIPLY", n.math("MULTIPLY", hair_strands, feather_locks), 0.58))
    base = n.mix(under_mix, base, pelage_under)
    base = n.mix(tip_mix, base, pelage_tip)

    # Per-scale organic tonal variation + crisp dark grooves between scales on bare areas.
    jitter = n.math("MULTIPLY_ADD", tint.outputs["Distance"], 0.16, 0.90)
    bare = n.math("SUBTRACT", 1.0, n.math("MULTIPLY", pelage_mask, 0.7))
    base = n.mix(n.math("MULTIPLY", n.math("MULTIPLY", n.math("SUBTRACT", 1.0, groove), bare), 0.30),
                 base, (0.04, 0.038, 0.03, 1.0))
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
    # Subtle dark orbital shading frames the eye naturally.
    color = n.mix(n.math("MULTIPLY", socket_shade, 0.38), color, (0.05, 0.055, 0.035, 1.0))
    color = n.mix(mouth, color, (0.32, 0.11, 0.10, 1.0))
    color = n.mix(eye, color, _color(appearance, "eye"))
    color = n.mix(n.math("MULTIPLY", rim, 0.72), color, (0.04, 0.025, 0.008, 1.0))
    color = n.mix(pupil, color, (0.008, 0.007, 0.006, 1.0))
    color = n.mix(glint, color, (0.92, 0.90, 0.84, 1.0))
    n.link(color, shader.inputs["Base Color"])

    # Keep bump clear of the smooth eyeball cornea.
    height = n.math("MULTIPLY", height, n.math("SUBTRACT", 1.0, eye))
    bump = n.new("ShaderNodeBump")
    bump.inputs["Strength"].default_value = appearance["scale_relief"]
    bump.inputs["Distance"].default_value = 0.004
    n.link(height, bump.inputs["Height"])

    # Calibrated PBR roughness: leathery reptile scales (0.58-0.72), softer downy pelage (0.78-0.88),
    # damp inner mouth (0.42), glossy cornea eye (0.08).
    rough = n.math("MULTIPLY_ADD", groove, -0.14, 0.74)
    rough = n.math("MULTIPLY_ADD", plate, -0.10, rough)
    rough = n.math("MULTIPLY_ADD", pelage_mask, 0.14, rough)
    rough = n.math("MULTIPLY_ADD", hair_strands, -0.05, rough)
    rough = n.math("MULTIPLY_ADD", mouth, -0.32, rough)
    rough = n.math("MULTIPLY_ADD", eye, -0.78, rough, clamp=True)
    n.link(rough, shader.inputs["Roughness"])
    shader.inputs["Metallic"].default_value = 0.0
    n.link(bump.outputs["Normal"], shader.inputs["Normal"])
    return material


def _pattern(n, coords, x, y, z, style, offset):
    warp = n.new("ShaderNodeTexNoise")
    warp.inputs["Scale"].default_value = 2.4
    warp.inputs["Detail"].default_value = 3.5
    n.link(coords, warp.inputs["Vector"])
    if style < 0.5:
        bands = n.new("ShaderNodeTexWave", _wave_type="BANDS", _bands_direction="Y")
        bands.inputs["Scale"].default_value = 4.6
        bands.inputs["Distortion"].default_value = 7.2
        bands.inputs["Detail"].default_value = 3.0
        n.link(coords, bands.inputs["Vector"])
        return n.math("MULTIPLY", n.ramp(bands.outputs["Fac"], 0.56, 0.84), n.ramp(warp.outputs["Fac"], 0.34, 0.56))
    if style < 1.5:
        # Organic broken tiger-stripes blended with dorsal mottling (matches visual guide).
        bands = n.new("ShaderNodeTexWave", _wave_type="BANDS", _bands_direction="Y")
        bands.inputs["Scale"].default_value = 4.8
        bands.inputs["Distortion"].default_value = 6.5
        bands.inputs["Detail"].default_value = 3.0
        n.link(coords, bands.inputs["Vector"])
        stripes = n.math("MULTIPLY", n.ramp(bands.outputs["Fac"], 0.58, 0.84), n.ramp(warp.outputs["Fac"], 0.30, 0.55))
        bent = n.new("ShaderNodeVectorMath", _operation="MULTIPLY_ADD")
        n.link(warp.outputs["Color"], bent.inputs[0])
        bent.inputs[1].default_value = (0.16, 0.16, 0.16)
        n.link(coords, bent.inputs[2])
        stretched = n.new("ShaderNodeVectorMath", _operation="MULTIPLY")
        n.link(bent.outputs[0], stretched.inputs[0])
        stretched.inputs[1].default_value = (1.0, 0.55, 1.0)
        spots = n.new("ShaderNodeTexVoronoi", _feature="F1", _voronoi_dimensions="3D")
        spots.inputs["Scale"].default_value = 6.2
        spots.inputs["Randomness"].default_value = 1.0
        n.link(stretched.outputs[0], spots.inputs["Vector"])
        mottle = n.math("MULTIPLY", n.ramp(spots.outputs["Distance"], 0.40, 0.22),
                        n.ramp(warp.outputs["Fac"], 0.34, 0.54))
        return n.math("MAXIMUM", stripes, n.math("MULTIPLY", mottle, 0.72))
    bands = n.new("ShaderNodeTexWave", _wave_type="BANDS", _bands_direction="Y")
    bands.inputs["Scale"].default_value = 3.2
    bands.inputs["Distortion"].default_value = 2.8
    bands.inputs["Detail"].default_value = 1.5
    n.link(coords, bands.inputs["Vector"])
    return n.ramp(bands.outputs["Fac"], 0.54, 0.68)


def _distance_to(n, coords, point):
    delta = n.new("ShaderNodeVectorMath", _operation="DISTANCE")
    n.link(coords, delta.inputs[0])
    delta.inputs[1].default_value = tuple(point)
    return delta.outputs["Value"]


def _accent_mask(n, x, y, z, nz, landmarks):
    """Brow, crest, flank transition and thigh highlights for natural depth."""
    brow = n.ramp(z, landmarks["snout"][2] + 0.08, landmarks["snout"][2] + 0.14)
    head = n.ramp(y, landmarks["skull_base"][1] + 0.04, landmarks["skull_base"][1] - 0.12)
    crest = n.math("MULTIPLY", brow, head)
    flank_band = n.math("MULTIPLY", n.ramp(nz, -0.35, 0.05), n.ramp(nz, 0.45, 0.10))
    return n.math("MAXIMUM", n.math("MULTIPLY", crest, n.ramp(nz, 0.05, 0.6)),
                  n.math("MULTIPLY", flank_band, 0.55))


def _eye_masks(n, coords, landmarks):
    """Eyeball, darker iris rim, vertical slit pupil, cornea catchlight and orbital shade."""
    eye_mask = rim_mask = pupil_mask = glint_mask = socket_mask = None
    radius = landmarks["eye_radius"]
    for center, pupil_center in landmarks["eyes"]:
        distance = _distance_to(n, coords, center)
        eye = n.ramp(distance, radius + 0.0032, radius + 0.0008)
        socket = n.math("MULTIPLY", n.ramp(distance, radius * 2.1, radius * 1.15), n.math("SUBTRACT", 1.0, eye))
        offset = n.new("ShaderNodeVectorMath", _operation="SUBTRACT")
        n.link(coords, offset.inputs[0])
        offset.inputs[1].default_value = tuple(pupil_center)
        parts = n.new("ShaderNodeSeparateXYZ")
        n.link(offset.outputs[0], parts.inputs[0])
        spread = n.math("ADD", n.math("POWER", parts.outputs[1], 2.0), n.math("POWER", parts.outputs[2], 2.0))
        rim = n.math("MULTIPLY", n.ramp(spread, (radius * 0.55) ** 2, (radius * 0.85) ** 2), eye)
        slit = n.math("ADD", n.math("POWER", parts.outputs[1], 2.0),
                      n.math("MULTIPLY", n.math("POWER", parts.outputs[2], 2.0), 0.10))
        pupil = n.math("MULTIPLY", n.ramp(slit, (radius * 0.24) ** 2, (radius * 0.15) ** 2), eye)
        # Subtle upper-forward cornea specular catchlight.
        glint_pt = (pupil_center[0], pupil_center[1] - radius * 0.22, pupil_center[2] + radius * 0.26)
        glint = n.math("MULTIPLY", n.ramp(_distance_to(n, coords, glint_pt), radius * 0.22, radius * 0.08), eye)
        eye_mask = eye if eye_mask is None else n.math("MAXIMUM", eye_mask, eye)
        rim_mask = rim if rim_mask is None else n.math("MAXIMUM", rim_mask, rim)
        pupil_mask = pupil if pupil_mask is None else n.math("MAXIMUM", pupil_mask, pupil)
        glint_mask = glint if glint_mask is None else n.math("MAXIMUM", glint_mask, glint)
        socket_mask = socket if socket_mask is None else n.math("MAXIMUM", socket_mask, socket)
    return eye_mask, rim_mask, pupil_mask, glint_mask, socket_mask


def _mouth_mask(n, y, z, nx, ny, landmarks):
    """Gums and palate strictly inside the lip cut — never leaking onto the snout tip."""
    low, high = landmarks["mouth_z"]
    inside_z = n.math("MULTIPLY", n.ramp(z, low - 0.018, low - 0.008), n.ramp(z, high + 0.018, high + 0.008))
    behind_corner = n.ramp(y, landmarks["mouth_corner_y"] + 0.035, landmarks["mouth_corner_y"] + 0.015)
    # Stay strictly behind the rounded snout tip so pink gum tone never leaks onto the nose.
    behind_tip = n.ramp(y, landmarks["snout"][1] - 0.015, landmarks["snout"][1] + 0.030)
    # Only surfaces facing into the mouth cavity (up/down), never forward-facing snout skin.
    facing = n.math("MULTIPLY", n.ramp(n.math("ABSOLUTE", nx), 0.72, 0.48),
                    n.ramp(ny, -0.55, -0.20))
    return n.math("MULTIPLY", n.math("MULTIPLY", inside_z, behind_corner), n.math("MULTIPLY", behind_tip, facing))


def keratin_material(appearance, tooth_height):
    """Claws take the recipe color with ridge streaks; teeth (above `tooth_height`) are warm ivory."""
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
    color = n.mix(n.ramp(streak.outputs["Fac"], 0.35, 0.7), claw, tuple(v * 0.50 for v in claw[:3]) + (1.0,))
    tooth = n.ramp(parts.outputs[2], tooth_height - 0.02, tooth_height)
    color = n.mix(tooth, color, tuple(_linear(v) for v in (0.90, 0.85, 0.70)) + (1.0,))
    n.link(color, shader.inputs["Base Color"])
    shader.inputs["Roughness"].default_value = 0.34
    shader.inputs["Metallic"].default_value = 0.0
    return material
