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
    """Fine strand streaks: along the body on the trunk, along the leg below the belly."""
    density = 1000.0 / size_mm
    body = n.new("ShaderNodeTexNoise")
    body.inputs["Detail"].default_value = 2.0
    body.inputs["Roughness"].default_value = 0.6
    n.link(_stretched(n, coords, density, (1.0, 0.11, 1.0), offset), body.inputs["Vector"])
    legs = n.new("ShaderNodeTexNoise")
    legs.inputs["Detail"].default_value = 2.0
    legs.inputs["Roughness"].default_value = 0.6
    n.link(_stretched(n, coords, density, (1.0, 1.0, 0.12), offset), legs.inputs["Vector"])
    strand = n.math("ADD", n.math("MULTIPLY", body.outputs["Fac"], n.math("SUBTRACT", 1.0, leg)),
                    n.math("MULTIPLY", legs.outputs["Fac"], leg))
    return n.ramp(strand, 0.30, 0.72)


def _clumps(n, coords, offset):
    """Coarse locks: bands broken by noise so the coat reads as guard hair, not felt."""
    wave = n.new("ShaderNodeTexWave", _wave_type="BANDS", _bands_direction="X")
    wave.inputs["Scale"].default_value = 34.0
    wave.inputs["Distortion"].default_value = 9.0
    wave.inputs["Detail"].default_value = 3.0
    n.link(_stretched(n, coords, 1.0, (1.0, 0.35, 1.0), offset), wave.inputs["Vector"])
    return n.ramp(wave.outputs["Fac"], 0.25, 0.85)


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
    # The bare, wet rhinarium: the upper front of the muzzle around the nostrils.
    front = n.ramp(y, landmarks["nose_y"] + 0.010, landmarks["nose_y"] - 0.004)
    band = n.math("MULTIPLY", n.ramp(z, landmarks["nostril_z"] - 0.040, landmarks["nostril_z"] - 0.022),
                  n.ramp(z, landmarks["nostril_z"] + 0.040, landmarks["nostril_z"] + 0.024))
    nose = n.math("MULTIPLY", n.math("MULTIPLY", front, band), n.ramp(n.math("ABSOLUTE", x), 0.060, 0.044))
    strands = _strands(n, coords, appearance["fur_strand_mm"], offset, leg)
    clumps = _clumps(n, coords, offset)
    mottle = n.new("ShaderNodeTexNoise")
    mottle.inputs["Scale"].default_value = 2.6
    mottle.inputs["Detail"].default_value = 3.0
    n.link(_stretched(n, coords, 1.0, (1.0, 1.0, 1.0), offset), mottle.inputs["Vector"])

    base = n.mix(dorsal, _color(appearance, "flank"), _color(appearance, "back"))
    base = n.mix(n.math("MULTIPLY", n.ramp(mottle.outputs["Fac"], 0.4, 0.7), 0.30), base, _color(appearance, "back"))
    base = n.mix(belly, base, _color(appearance, "belly"))
    base = n.mix(n.math("MULTIPLY", face, 0.75), base, _color(appearance, "face"))
    base = n.mix(n.math("MULTIPLY", leg, 0.55), base, _color(appearance, "back"))
    # Strands: dark undercoat between hairs, grizzled light tips on the coarse locks.
    under = tuple(value * 0.45 for value in _color(appearance, "back")[:3]) + (1.0,)
    base = n.mix(n.math("MULTIPLY", n.math("SUBTRACT", 1.0, strands), 0.55), base, under)
    tips = tuple(min(1.0, value * 1.35 + 0.02) for value in _color(appearance, "flank")[:3]) + (1.0,)
    base = n.mix(n.math("MULTIPLY", n.math("MULTIPLY", strands, clumps), appearance["grizzle"]), base, tips)
    scar = None
    if appearance["scar"] > 0.0:
        # Elders (SR13): old scars on the face and flanks.
        flanks = n.ramp(n.math("ABSOLUTE", nx), 0.45, 0.85)
        scar = _scars(n, lambda scale, stretch: _stretched(n, coords, scale, stretch, offset),
                      n.math("MAXIMUM", face, flanks), appearance["scar"], 0.22)
        base = n.mix(scar, base, _color(appearance, "scar"))
    base = n.mix(nose, base, _color(appearance, "nose"))
    eye, glint = _eyes(n, coords, landmarks)
    base = n.mix(eye, base, _color(appearance, "eye"))
    base = n.mix(glint, base, (0.40, 0.38, 0.35, 1.0))
    n.link(base, shader.inputs["Base Color"])

    rough = n.math("MULTIPLY_ADD", strands, -0.10, 0.92)
    rough = n.math("MULTIPLY_ADD", nose, -0.48, rough)
    rough = n.math("MULTIPLY_ADD", eye, -0.80, rough, clamp=True)
    n.link(rough, shader.inputs["Roughness"])
    shader.inputs["Metallic"].default_value = 0.0

    height = n.math("ADD", n.math("MULTIPLY", strands, 1.0), n.math("MULTIPLY", clumps, 0.7))
    if scar is not None:
        height = n.math("SUBTRACT", height, n.math("MULTIPLY", scar, 1.2))
    height = n.math("MULTIPLY", height, n.math("SUBTRACT", 1.0, n.math("MAXIMUM", nose, eye)))
    bump = n.new("ShaderNodeBump")
    bump.inputs["Strength"].default_value = appearance["fur_relief"]
    bump.inputs["Distance"].default_value = 0.003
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
