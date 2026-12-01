"""Procedural Cycles PBR armored carapace, hide and bony tail-club shading for Ankylosaurus.

Object-space shaders baked into 1024 px color/normal + 512 px ORM maps:
- `hide_material`: polygonal dorsal carapace armor plates, weathered edge highlights
  (iron sheen / jungle moss-lichen / glowing volcanic ember crust), pebbled reptilian
  flank and pillar-leg scales, paler tough belly, dark herbivore beak, weathered bony
  war-club tail tip (`club_y`), and piercing amber/gold eyes.
- `armor_material`: fluted weathered bone/keratin material for rigid skull horns,
  sweeping flank spikes, dorsal keel osteoderms and blunt elephantine claws.
"""

import bpy

from generators.sculpt.bake import Nodes, color as _color

COLOR_SIZE = 1024


def _stretched(n, coords, scale, stretch, offset):
    vec = n.new("ShaderNodeVectorMath", _operation="MULTIPLY_ADD")
    n.link(coords, vec.inputs[0])
    vec.inputs[1].default_value = tuple(scale * s for s in stretch)
    vec.inputs[2].default_value = offset
    return vec.outputs[0]


def _distance_to(n, coords, point):
    delta = n.new("ShaderNodeVectorMath", _operation="DISTANCE")
    n.link(coords, delta.inputs[0])
    delta.inputs[1].default_value = tuple(point)
    return delta.outputs["Value"]


def _armor_plates(n, coords, offset):
    """Broad interlocking polygonal ankylosaur scute tiles + fine pebbly reptilian hide."""
    plates = n.new("ShaderNodeTexVoronoi", _feature="DISTANCE_TO_EDGE")
    plates.inputs["Scale"].default_value = 9.5
    plates.inputs["Randomness"].default_value = 0.65
    n.link(_stretched(n, coords, 1.0, (1.15, 0.90, 1.0), offset), plates.inputs["Vector"])

    pebble = n.new("ShaderNodeTexVoronoi", _feature="F1")
    pebble.inputs["Scale"].default_value = 48.0
    pebble.inputs["Randomness"].default_value = 0.85
    n.link(_stretched(n, coords, 1.0, (1.0, 1.0, 1.0), offset), pebble.inputs["Vector"])

    grooves = n.ramp(plates.outputs["Distance"], 0.015, 0.14)
    tile_dome = n.ramp(plates.outputs["Distance"], 0.0, 0.35)
    micro = n.ramp(pebble.outputs["Distance"], 0.12, 0.72)
    return grooves, tile_dome, micro


def _eyes(n, coords, landmarks):
    radius = landmarks["eye_radius"]
    mask = pupil = glint = None
    for center, front in landmarks["eyes"]:
        eye = n.ramp(_distance_to(n, coords, center), radius + 0.010, radius + 0.001)
        iris = n.ramp(_distance_to(n, coords, front), radius * 0.46, radius * 0.20)
        shine = n.ramp(_distance_to(n, coords, front), radius * 0.24, radius * 0.08)
        mask = eye if mask is None else n.math("MAXIMUM", mask, eye)
        pupil = iris if pupil is None else n.math("MAXIMUM", pupil, iris)
        glint = shine if glint is None else n.math("MAXIMUM", glint, shine)
    return mask, n.math("MULTIPLY", pupil, mask), n.math("MULTIPLY", glint, mask)


def hide_material(appearance, landmarks, seed):
    material = bpy.data.materials.new("Ankylosaurus sculpt armor hide")
    material.use_nodes = True
    n = Nodes(material)
    shader = n.nodes["Principled BSDF"]
    coords = n.new("ShaderNodeTexCoord").outputs["Object"]
    geometry = n.new("ShaderNodeNewGeometry")

    parts = n.new("ShaderNodeSeparateXYZ")
    n.link(coords, parts.inputs[0])
    x, y, z = parts.outputs
    normal = n.new("ShaderNodeSeparateXYZ")
    n.link(geometry.outputs["Normal"], normal.inputs[0])
    _, _, nz = normal.outputs

    shift = (seed % 997) * 0.017
    offset = (shift, shift * 0.7, shift * 0.4)

    # Spatial zones in final scaled meters
    carapace = n.math(
        "MULTIPLY",
        n.ramp(z, landmarks["carapace_z"] - 0.14, landmarks["carapace_z"] + 0.06),
        n.ramp(nz, -0.05, 0.42),
    )
    # Keep pale belly strictly on downward-facing underside (never painting vertical armored legs!).
    belly = n.ramp(nz, -0.25, -0.78)
    # Massive bony tail club zone at the distal tail (`y > club_y`)
    club_mask = n.ramp(y, landmarks["club_y"] - 0.10, landmarks["club_y"] + 0.06)
    # Tough horny herbivore beak tip (`y < beak_y`)
    beak_mask = n.ramp(y, landmarks["beak_y"] + 0.08, landmarks["beak_y"] - 0.04)
    # Heavy armored feet base
    foot_mask = n.ramp(z, landmarks["foot_z"] + 0.05, landmarks["foot_z"] - 0.02)

    grooves, tile_dome, pebble = _armor_plates(n, coords, offset)

    # Organic mottling / weathering / moss / ember crust breakup
    mottle = n.new("ShaderNodeTexNoise")
    mottle.inputs["Scale"].default_value = 3.8
    mottle.inputs["Detail"].default_value = 5.0
    mottle.inputs["Roughness"].default_value = 0.62
    n.link(_stretched(n, coords, 1.0, (1.0, 1.0, 1.0), offset), mottle.inputs["Vector"])

    # Transverse armor band stripes across the carapace (classic Ankylosaurus banding!)
    bands = n.new("ShaderNodeTexWave", _wave_type="BANDS", _bands_direction="Y")
    bands.inputs["Scale"].default_value = 3.2
    bands.inputs["Distortion"].default_value = 2.6
    bands.inputs["Detail"].default_value = 3.0
    n.link(_stretched(n, coords, 1.0, (1.0, 1.0, 1.0), offset), bands.inputs["Vector"])
    band_mask = n.math("MULTIPLY", n.ramp(bands.outputs["Fac"], 0.42, 0.84), carapace)

    # Accent highlight on raised plate rims, transverse armor crests & tail club ridges
    accent_strength = appearance["accent_strength"]
    ridge_accent = n.math(
        "MULTIPLY",
        n.math("MAXIMUM", n.math("MULTIPLY", tile_dome, band_mask), n.math("MULTIPLY", club_mask, tile_dome)),
        n.math("MULTIPLY", n.ramp(mottle.outputs["Fac"], 0.32, 0.72), accent_strength),
    )

    # Color mixing chain
    flank_col = _color(appearance, "flank")
    plate_col = _color(appearance, "plate")
    belly_col = _color(appearance, "belly")
    pattern_col = _color(appearance, "pattern")
    accent_col = _color(appearance, "accent")
    club_col = _color(appearance, "spike")
    beak_col = _color(appearance, "claw")
    eye_col = _color(appearance, "eye")

    base = n.mix(n.math("MULTIPLY", belly, 0.85), flank_col, belly_col)
    # Armored dorsal carapace shell color
    base = n.mix(n.math("MULTIPLY", carapace, 0.92), base, plate_col)
    # Darken inter-plate seams & transverse armor bands for deep sculptural pop!
    seam_dark = n.math("MULTIPLY", n.math("SUBTRACT", 1.0, grooves), carapace)
    base = n.mix(n.math("MULTIPLY", seam_dark, 0.72), base, pattern_col)
    base = n.mix(n.math("MULTIPLY", band_mask, appearance["pattern_strength"] * 0.48), base, pattern_col)
    # Weathering / moss / volcanic ember accents along raised armor ridges!
    base = n.mix(ridge_accent, base, accent_col)
    # Massive bony tail club painted as fossilized bone/armor mace with natural weathered seams!
    club_tone = n.mix(0.62, plate_col, club_col)
    club_detail = n.mix(n.ramp(grooves, 0.0, 0.35), pattern_col, club_tone)
    base = n.mix(n.math("MULTIPLY", club_mask, 0.85), base, club_detail)
    # Horny beak & dark armored foot soles
    beak_foot = n.math("MAXIMUM", n.math("MULTIPLY", beak_mask, 0.82), n.math("MULTIPLY", foot_mask, 0.65))
    base = n.mix(beak_foot, base, beak_col)
    # Subtle micro-scale tonal variation
    scale_mod = n.math("ADD", 0.88, n.math("MULTIPLY", pebble, 0.24))
    tint = n.new("ShaderNodeMix", _data_type="RGBA", _blend_type="MULTIPLY")
    tint.inputs[0].default_value = 0.55
    n.link(base, tint.inputs[6])
    n.link(scale_mod, tint.inputs[7])
    base = tint.outputs[2]

    # Eyes
    eye_mask, pupil_mask, glint_mask = _eyes(n, coords, landmarks)
    base = n.mix(eye_mask, base, eye_col)
    base = n.mix(n.math("MULTIPLY", pupil_mask, 0.92), base, (0.015, 0.012, 0.010, 1.0))
    base = n.mix(n.math("MULTIPLY", glint_mask, 0.85), base, (0.98, 0.96, 0.92, 1.0))
    n.link(base, shader.inputs["Base Color"])

    # PBR Roughness: satin bony carapace & club (0.52..0.64), matte pebbled skin (0.76), glossy eyes (0.08)
    rough = n.math("SUBTRACT", 0.78, n.math("MULTIPLY", carapace, 0.20))
    rough = n.math("SUBTRACT", rough, n.math("MULTIPLY", club_mask, 0.14))
    rough = n.math("ADD", rough, n.math("MULTIPLY", seam_dark, 0.16))
    rough = n.math("SUBTRACT", rough, n.math("MULTIPLY", eye_mask, 0.64))
    n.link(rough, shader.inputs["Roughness"])

    # Multi-scale bump: bold armor plate grooves + pebbly reptilian hide!
    bump_h = n.math(
        "ADD",
        n.math("MULTIPLY", n.math("MULTIPLY", tile_dome, carapace), 0.70),
        n.math("MULTIPLY", pebble, 0.30),
    )
    bump = n.new("ShaderNodeBump")
    bump.inputs["Strength"].default_value = 0.58 * appearance["plate_relief"]
    bump.inputs["Distance"].default_value = 0.014
    n.link(bump_h, bump.inputs["Height"])
    n.link(bump.outputs["Normal"], shader.inputs["Normal"])
    return material


def armor_material(appearance, landmarks, seed):
    """Weathered fluted bone/mineral keratin shader for rigid skull horns, spikes, scutes and claws."""
    material = bpy.data.materials.new("Ankylosaurus rigid armor")
    material.use_nodes = True
    n = Nodes(material)
    shader = n.nodes["Principled BSDF"]
    coords = n.new("ShaderNodeTexCoord").outputs["Object"]
    parts = n.new("ShaderNodeSeparateXYZ")
    n.link(coords, parts.inputs[0])
    x, y, z = parts.outputs

    shift = (seed % 997) * 0.019
    offset = (shift, shift * 0.5, shift * 0.3)

    # Distance from midline drives clean root-to-tip gradient on lateral spikes and horns!
    outward = n.ramp(n.math("ABSOLUTE", x), 0.24, 0.56)
    dorsal_tip = n.ramp(z, landmarks["carapace_z"] + 0.08, landmarks["carapace_z"] + 0.22)
    tip_factor = n.math("MAXIMUM", outward, dorsal_tip)
    claw_zone = n.ramp(z, landmarks["foot_z"] + 0.06, landmarks["foot_z"] - 0.01)

    flutes = n.new("ShaderNodeTexNoise")
    flutes.inputs["Scale"].default_value = 26.0
    flutes.inputs["Detail"].default_value = 4.0
    n.link(_stretched(n, coords, 1.0, (0.35, 1.8, 1.8), offset), flutes.inputs["Vector"])

    plate_col = _color(appearance, "plate")
    spike_col = _color(appearance, "spike")
    accent_col = _color(appearance, "accent")
    claw_col = _color(appearance, "claw")

    # Blend armor roots seamlessly from carapace `plate` color into weathered bony `spike` tips!
    col = n.mix(n.math("MULTIPLY", tip_factor, 0.82), plate_col, spike_col)
    # Accent highlight on dorsal osteoderm ridges (ember glow / moss weathering / iron sheen)
    col = n.mix(n.math("MULTIPLY", dorsal_tip, appearance["accent_strength"] * 0.65), col, accent_col)
    col = n.mix(claw_zone, col, claw_col)
    n.link(col, shader.inputs["Base Color"])

    rough = n.math("SUBTRACT", 0.62, n.math("MULTIPLY", tip_factor, 0.22))
    n.link(rough, shader.inputs["Roughness"])

    bump = n.new("ShaderNodeBump")
    bump.inputs["Strength"].default_value = 0.42
    bump.inputs["Distance"].default_value = 0.010
    n.link(flutes.outputs["Fac"], bump.inputs["Height"])
    n.link(bump.outputs["Normal"], shader.inputs["Normal"])
    return material
