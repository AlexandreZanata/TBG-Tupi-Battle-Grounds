"""Procedural toxodon hide on the sculpt: thick folded skin, sparse hair, mottling, scars (SR13).

Object-space nodes only, steered by recipe numbers; `sculpt.bake` turns the
graph into runtime textures. The hide is grey-brown with a darker mottled
back and a lighter belly; a fine crackle reads as thick skin, short sparse
hairs run from head to rump and down the legs, and fold creases ring the
neck and the leg joints. Ancestral animals add pale scars across the face
and flanks (`scar` > 0).
"""

import bpy

from generators.quadruped.shading import scars as _scars
from generators.sculpt.bake import Nodes, color as _color

COLOR_SIZE = 1024


def _stretched(n, coords, scale, stretch, offset):
    vector = n.new("ShaderNodeVectorMath", _operation="MULTIPLY_ADD")
    n.link(coords, vector.inputs[0])
    vector.inputs[1].default_value = tuple(scale * value for value in stretch)
    vector.inputs[2].default_value = offset
    return vector.outputs[0]


def _crackle(n, coords, offset):
    """Layered thick-skin pebble grain: broad hide plates + fine leathery micro-pores."""
    coarse = n.new("ShaderNodeTexVoronoi", _feature="DISTANCE_TO_EDGE")
    coarse.inputs["Scale"].default_value = 46.0
    coarse.inputs["Randomness"].default_value = 0.88
    n.link(_stretched(n, coords, 1.0, (1.0, 1.0, 1.0), offset), coarse.inputs["Vector"])
    fine = n.new("ShaderNodeTexVoronoi", _feature="DISTANCE_TO_EDGE")
    fine.inputs["Scale"].default_value = 115.0
    fine.inputs["Randomness"].default_value = 0.85
    n.link(_stretched(n, coords, 1.0, (1.0, 1.0, 1.0), offset), fine.inputs["Vector"])
    c_mask = n.ramp(coarse.outputs["Distance"], 0.0, 0.075)
    f_mask = n.ramp(fine.outputs["Distance"], 0.0, 0.09)
    return n.math("ADD", n.math("MULTIPLY", c_mask, 0.65), n.math("MULTIPLY", f_mask, 0.35))


def _hair(n, coords, offset, leg):
    """Short coarse pachyderm bristles: directional streaks along back/flanks and down legs."""
    body = n.new("ShaderNodeTexNoise")
    body.inputs["Detail"].default_value = 2.0
    body.inputs["Roughness"].default_value = 0.6
    n.link(_stretched(n, coords, 160.0, (1.0, 0.09, 1.0), offset), body.inputs["Vector"])
    legs = n.new("ShaderNodeTexNoise")
    legs.inputs["Detail"].default_value = 2.0
    legs.inputs["Roughness"].default_value = 0.6
    n.link(_stretched(n, coords, 160.0, (1.0, 1.0, 0.09), offset), legs.inputs["Vector"])
    streak = n.math("ADD", n.math("MULTIPLY", body.outputs["Fac"], n.math("SUBTRACT", 1.0, leg)),
                    n.math("MULTIPLY", legs.outputs["Fac"], leg))
    return n.ramp(streak, 0.56, 0.78)


def _bands(n, axis_value, frequency, distortion, offset):
    """Fold creases as distorted bands across one axis."""
    wave = n.new("ShaderNodeTexWave", _wave_type="BANDS", _bands_direction="X")
    wave.inputs["Scale"].default_value = frequency
    wave.inputs["Distortion"].default_value = distortion
    wave.inputs["Detail"].default_value = 2.0
    combine = n.new("ShaderNodeCombineXYZ")
    n.link(n.math("ADD", axis_value, offset), combine.inputs[0])
    n.link(combine.outputs[0], wave.inputs["Vector"])
    return n.ramp(wave.outputs["Fac"], 0.70, 0.96)


def _distance_to(n, coords, point):
    delta = n.new("ShaderNodeVectorMath", _operation="DISTANCE")
    n.link(coords, delta.inputs[0])
    delta.inputs[1].default_value = tuple(point)
    return delta.outputs["Value"]


def _eyes(n, coords, landmarks):
    radius = landmarks["eye_radius"]
    mask = shine = None
    for center, front in landmarks["eyes"]:
        eye = n.ramp(_distance_to(n, coords, center), radius + 0.0040, radius + 0.0008)
        glint = n.ramp(_distance_to(n, coords, front), radius * 0.30, radius * 0.12)
        mask = eye if mask is None else n.math("MAXIMUM", mask, eye)
        shine = glint if shine is None else n.math("MAXIMUM", shine, glint)
    return mask, n.math("MULTIPLY", shine, mask)


def hide_material(appearance, landmarks, seed):
    material = bpy.data.materials.new("Toxodon SR sculpt hide")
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
    leg = n.ramp(z, landmarks["belly_z"], landmarks["belly_z"] - 0.10)
    face = n.ramp(y, landmarks["face_y"], landmarks["face_y"] - 0.10)
    neck = n.math("MULTIPLY", n.ramp(y, landmarks["neck_y"][0], landmarks["neck_y"][0] - 0.05),
                  n.ramp(y, landmarks["neck_y"][1], landmarks["neck_y"][1] + 0.05))
    flank = n.math("MULTIPLY", n.ramp(n.math("ABSOLUTE", nx), 0.45, 0.85), n.math("SUBTRACT", 1.0, leg))
    # The broad bare nose pad across the front of the muzzle.
    nose = n.math("MULTIPLY", n.ramp(y, landmarks["nose_y"] + 0.05, landmarks["nose_y"] - 0.005),
                  n.ramp(z, landmarks["mouth_z"] + 0.03, landmarks["mouth_z"] + 0.09))
    hoof = n.ramp(z, landmarks["hoof_z"], landmarks["hoof_z"] - 0.02)
    tuft = n.ramp(_distance_to(n, coords, landmarks["tuft"]), landmarks["tuft_radius"] * 1.6,
                  landmarks["tuft_radius"] * 0.9)

    crackle = _crackle(n, coords, offset)
    hair = _hair(n, coords, offset, leg)
    # Broad anatomical skin creases at neck and ankles only (low frequency avoids woodgrain rings).
    folds = n.math("MAXIMUM", n.math("MULTIPLY", _bands(n, y, 10.0, 1.8, shift), neck),
                   n.math("MULTIPLY", n.math("MULTIPLY", _bands(n, z, 7.5, 1.4, shift), leg), 0.35))
    folds = n.math("MULTIPLY", folds, appearance["folds"])
    mottle = n.new("ShaderNodeTexNoise")
    mottle.inputs["Scale"].default_value = 1.1
    mottle.inputs["Detail"].default_value = 4.0
    n.link(_stretched(n, coords, 1.0, (1.0, 1.0, 1.0), offset), mottle.inputs["Vector"])
    blotch = n.ramp(mottle.outputs["Fac"], 0.45, 0.60)

    base = n.mix(dorsal, _color(appearance, "flank"), _color(appearance, "back"))
    base = n.mix(n.math("MULTIPLY", n.math("MULTIPLY", blotch, dorsal), appearance["mottle"]), base,
                 _color(appearance, "back"))
    # Dark blotches reach down the flanks, fading toward the belly.
    base = n.mix(n.math("MULTIPLY", n.math("MULTIPLY", blotch, n.math("SUBTRACT", 1.0, belly)),
                        appearance["mottle"] * 0.55), base, _color(appearance, "back"))
    base = n.mix(belly, base, _color(appearance, "belly"))
    base = n.mix(n.math("MULTIPLY", face, 0.70), base, _color(appearance, "face"))
    crease = tuple(value * 0.55 for value in _color(appearance, "back")[:3]) + (1.0,)
    base = n.mix(n.math("ADD", n.math("MULTIPLY", n.math("SUBTRACT", 1.0, crackle), 0.30),
                        n.math("MULTIPLY", folds, 0.55)), base, crease)
    base = n.mix(n.math("MULTIPLY", hair, 0.25), base, crease)
    scar = None
    if appearance["scar"] > 0.0:
        scar = _scars(n, lambda scale, stretch: _stretched(n, coords, scale, stretch, offset),
                      n.math("MAXIMUM", face, flank), appearance["scar"], 0.55)
        base = n.mix(scar, base, _color(appearance, "scar"))
    # Soft natural lip line: warm dark umber along the mouth groove (never pitch-black).
    mouth_band = n.math("MULTIPLY",
                        n.ramp(y, landmarks["nose_y"] + 0.24, landmarks["nose_y"] + 0.06),
                        n.math("MULTIPLY",
                               n.ramp(z, landmarks["mouth_z"] - 0.032, landmarks["mouth_z"] - 0.008),
                               n.ramp(z, landmarks["mouth_z"] + 0.026, landmarks["mouth_z"] + 0.005)))
    lip_tone = tuple(value * 0.42 for value in _color(appearance, "nose")[:3]) + (1.0,)
    base = n.mix(n.math("MULTIPLY", nose, 0.82), base, _color(appearance, "nose"))
    base = n.mix(n.math("MULTIPLY", mouth_band, 0.65), base, lip_tone)
    base = n.mix(hoof, base, _color(appearance, "hoof"))
    base = n.mix(tuft, base, _color(appearance, "hoof"))
    eye, glint = _eyes(n, coords, landmarks)
    base = n.mix(eye, base, _color(appearance, "eye"))
    base = n.mix(glint, base, (0.48, 0.44, 0.40, 1.0))
    n.link(base, shader.inputs["Base Color"])

    rough = n.math("MULTIPLY_ADD", crackle, 0.08, 0.78)
    rough = n.math("MULTIPLY_ADD", hair, 0.06, rough)
    rough = n.math("MULTIPLY_ADD", nose, -0.24, rough)
    rough = n.math("MULTIPLY_ADD", hoof, -0.28, rough)
    rough = n.math("MULTIPLY_ADD", eye, -0.78, rough, clamp=True)
    n.link(rough, shader.inputs["Roughness"])
    shader.inputs["Metallic"].default_value = 0.0

    height = n.math("ADD", n.math("MULTIPLY", crackle, 0.75), n.math("MULTIPLY", hair, 0.45))
    height = n.math("SUBTRACT", height, n.math("MULTIPLY", folds, 1.3))
    if scar is not None:
        height = n.math("SUBTRACT", height, n.math("MULTIPLY", scar, 0.8))
    # Keep fine natural skin texture on the nose pad without harsh noise spikes.
    height = n.math("MULTIPLY", height, n.math("SUBTRACT", 1.0, n.math("MAXIMUM", n.math("MULTIPLY", nose, 0.45), eye)))
    bump = n.new("ShaderNodeBump")
    bump.inputs["Strength"].default_value = appearance["skin_relief"]
    bump.inputs["Distance"].default_value = 0.0035
    n.link(height, bump.inputs["Height"])
    n.link(bump.outputs["Normal"], shader.inputs["Normal"])
    return material
