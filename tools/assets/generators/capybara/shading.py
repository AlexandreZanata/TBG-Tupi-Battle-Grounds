"""Procedural capybara coat on the sculpt: coarse strands, countershading, wet nose (SR12).

Object-space nodes only, steered by recipe numbers; `sculpt.bake` turns the
graph into runtime textures. Hair runs from the head toward the rump on the
body and down the legs; strands are streaks stretched along that flow, with
lighter grizzled tips over a darker undercoat.
"""

import bpy

from generators.quadruped.shading import scars as _scars
from generators.sculpt.bake import Nodes, color as _color, linear as _linear

COLOR_SIZE = 1024


def _stretched(n, coords, scale, stretch, offset):
    """A coordinate field squeezed along one axis so noise reads as strands."""
    vector = n.new("ShaderNodeVectorMath", _operation="MULTIPLY_ADD")
    n.link(coords, vector.inputs[0])
    vector.inputs[1].default_value = tuple(scale * value for value in stretch)
    vector.inputs[2].default_value = offset
    return vector.outputs[0]


def _strands(n, coords, size_mm, offset, leg):
    """Fine overlapping fur hairs: short micro-strokes along back/flanks and legs."""
    density = 1000.0 / (size_mm * 0.85)
    body = n.new("ShaderNodeTexNoise")
    body.inputs["Detail"].default_value = 5.5
    body.inputs["Roughness"].default_value = 0.68
    n.link(_stretched(n, coords, density, (1.0, 0.24, 1.0), offset), body.inputs["Vector"])
    legs = n.new("ShaderNodeTexNoise")
    legs.inputs["Detail"].default_value = 5.5
    legs.inputs["Roughness"].default_value = 0.68
    n.link(_stretched(n, coords, density, (1.0, 1.0, 0.24), offset), legs.inputs["Vector"])
    strand = n.math("ADD", n.math("MULTIPLY", body.outputs["Fac"], n.math("SUBTRACT", 1.0, leg)),
                    n.math("MULTIPLY", legs.outputs["Fac"], leg))
    return n.ramp(strand, 0.30, 0.72)


def _clumps(n, coords, offset, leg):
    """Organic fluffy fur tufts using isotropic + mild-flow 3D noise (never wave rings)."""
    tuft_b = n.new("ShaderNodeTexNoise")
    tuft_b.inputs["Scale"].default_value = 58.0
    tuft_b.inputs["Detail"].default_value = 4.5
    tuft_b.inputs["Roughness"].default_value = 0.62
    n.link(_stretched(n, coords, 1.0, (1.0, 0.42, 1.0), offset), tuft_b.inputs["Vector"])
    tuft_l = n.new("ShaderNodeTexNoise")
    tuft_l.inputs["Scale"].default_value = 58.0
    tuft_l.inputs["Detail"].default_value = 4.5
    tuft_l.inputs["Roughness"].default_value = 0.62
    n.link(_stretched(n, coords, 1.0, (1.0, 1.0, 0.42), offset), tuft_l.inputs["Vector"])
    tuft = n.math("ADD", n.math("MULTIPLY", tuft_b.outputs["Fac"], n.math("SUBTRACT", 1.0, leg)),
                  n.math("MULTIPLY", tuft_l.outputs["Fac"], leg))
    return n.ramp(tuft, 0.32, 0.74)


def _distance_to(n, coords, point):
    delta = n.new("ShaderNodeVectorMath", _operation="DISTANCE")
    n.link(coords, delta.inputs[0])
    delta.inputs[1].default_value = tuple(point)
    return delta.outputs["Value"]


def _eyes(n, coords, landmarks):
    radius = landmarks["eye_radius"]
    mask = shine = None
    for center, front in landmarks["eyes"]:
        eye = n.ramp(_distance_to(n, coords, center), radius + 0.0030, radius + 0.0006)
        glint = n.ramp(_distance_to(n, coords, front), radius * 0.30, radius * 0.12)
        mask = eye if mask is None else n.math("MAXIMUM", mask, eye)
        shine = glint if shine is None else n.math("MAXIMUM", shine, glint)
    return mask, n.math("MULTIPLY", shine, mask)


def coat_material(appearance, landmarks, seed):
    material = bpy.data.materials.new("Capybara SR sculpt coat")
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
    nx, _, nz = normal.outputs
    shift = (seed % 997) * 0.011
    offset = (shift, shift * 0.6, shift * 0.3)

    dorsal = n.ramp(nz, 0.05, 0.85)
    belly = n.ramp(nz, -0.20, -0.80)
    leg = n.ramp(z, landmarks["belly_z"], landmarks["belly_z"] - 0.08)
    face = n.ramp(y, landmarks["face_y"], landmarks["face_y"] - 0.06)
    # Softly blended dark rhinarium & nose bridge (natural gradient, never a hard square patch).
    front = n.ramp(y, landmarks["nose_y"] + 0.024, landmarks["nose_y"] - 0.008)
    band = n.math("MULTIPLY", n.ramp(z, landmarks["nostril_z"] - 0.044, landmarks["nostril_z"] - 0.014),
                  n.ramp(z, landmarks["nostril_z"] + 0.044, landmarks["nostril_z"] + 0.016))
    nose = n.math("MULTIPLY", n.math("MULTIPLY", front, band), n.ramp(n.math("ABSOLUTE", x), 0.068, 0.026))
    strands = _strands(n, coords, appearance["fur_strand_mm"], offset, leg)
    clumps = _clumps(n, coords, offset, leg)
    mottle = n.new("ShaderNodeTexNoise")
    mottle.inputs["Scale"].default_value = 2.4
    mottle.inputs["Detail"].default_value = 3.5
    n.link(_stretched(n, coords, 1.0, (1.0, 1.0, 1.0), offset), mottle.inputs["Vector"])

    base = n.mix(dorsal, _color(appearance, "flank"), _color(appearance, "back"))
    base = n.mix(n.math("MULTIPLY", n.ramp(mottle.outputs["Fac"], 0.36, 0.72), 0.34), base, _color(appearance, "back"))
    base = n.mix(belly, base, _color(appearance, "belly"))
    base = n.mix(n.math("MULTIPLY", face, 0.72), base, _color(appearance, "face"))
    base = n.mix(n.math("MULTIPLY", leg, 0.58), base, _color(appearance, "back"))
    # Rich dark warm undercoat + sunlit golden-tan guard hair tips (matches visual guide).
    under = tuple(value * 0.42 for value in _color(appearance, "back")[:3]) + (1.0,)
    base = n.mix(n.math("MULTIPLY", n.math("SUBTRACT", 1.0, strands), 0.50), base, under)
    tips = tuple(min(1.0, value * 1.48 + 0.03) for value in _color(appearance, "flank")[:3]) + (1.0,)
    sun_tips = n.math("MULTIPLY", n.math("MULTIPLY", strands, clumps),
                      n.math("ADD", appearance["grizzle"] * 0.85, n.math("MULTIPLY", dorsal, 0.25)))
    base = n.mix(sun_tips, base, tips)
    scar = None
    if appearance["scar"] > 0.0:
        # Elders (SR13): old scars on the face and flanks.
        flanks = n.ramp(n.math("ABSOLUTE", nx), 0.45, 0.85)
        scar = _scars(n, lambda scale, stretch: _stretched(n, coords, scale, stretch, offset),
                      n.math("MAXIMUM", face, flanks), appearance["scar"], 0.22)
        base = n.mix(scar, base, _color(appearance, "scar"))
    base = n.mix(n.math("MULTIPLY", nose, 0.85), base, _color(appearance, "nose"))
    eye, glint = _eyes(n, coords, landmarks)
    base = n.mix(eye, base, _color(appearance, "eye"))
    base = n.mix(glint, base, (0.65, 0.62, 0.56, 1.0))
    n.link(base, shader.inputs["Base Color"])

    rough = n.math("MULTIPLY_ADD", strands, -0.14, 0.88)
    rough = n.math("MULTIPLY_ADD", nose, -0.44, rough)
    rough = n.math("MULTIPLY_ADD", eye, -0.80, rough, clamp=True)
    n.link(rough, shader.inputs["Roughness"])
    shader.inputs["Metallic"].default_value = 0.0

    height = n.math("ADD", n.math("MULTIPLY", strands, 0.95), n.math("MULTIPLY", clumps, 0.85))
    if scar is not None:
        height = n.math("SUBTRACT", height, n.math("MULTIPLY", scar, 1.2))
    height = n.math("MULTIPLY", height, n.math("SUBTRACT", 1.0, n.math("MAXIMUM", nose, eye)))
    bump = n.new("ShaderNodeBump")
    bump.inputs["Strength"].default_value = appearance["fur_relief"]
    bump.inputs["Distance"].default_value = 0.0035
    n.link(height, bump.inputs["Height"])
    n.link(bump.outputs["Normal"], shader.inputs["Normal"])
    return material


def incisor_material():
    """Rodent incisors: orange-stained enamel in front, paler behind."""
    material = bpy.data.materials.new("Capybara SR incisors")
    material.use_nodes = True
    shader = material.node_tree.nodes["Principled BSDF"]
    shader.inputs["Base Color"].default_value = tuple(_linear(v) for v in (0.86, 0.58, 0.26)) + (1.0,)
    shader.inputs["Roughness"].default_value = 0.30
    shader.inputs["Metallic"].default_value = 0.0
    return material
