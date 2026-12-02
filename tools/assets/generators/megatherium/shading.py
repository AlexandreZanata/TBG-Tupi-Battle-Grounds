"""Procedural AAA Megatherium shaggy prehistoric fur and giant grooved keratin claws.

Bakes into 1024 px color/normal and 512 px ORM textures via Cycles:
- Long directional shaggy fur clumps flowing down the massive shoulder cape, flanks,
  thighs, forearms and conical tripod tail
- Contrasting sandy facial mask framing soulful dark eyes and glossy umber nose pad
- Earth-stained dark paws & lower belly, plus ancient pale battle scars when `scar > 0`
- Calibrated matte dielectric fur roughness (0.80–0.92), wet nose (0.28), glossy cornea (0.08)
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


def _distance_to(n, coords, point):
    delta = n.new("ShaderNodeVectorMath", _operation="DISTANCE")
    n.link(coords, delta.inputs[0])
    delta.inputs[1].default_value = tuple(point)
    return delta.outputs["Value"]


def _shaggy_fur(n, coords, offset, leg):
    """Two-octave coarse shaggy prehistoric sloth hair clumps + fine guard-hair strands."""
    clump_body = n.new("ShaderNodeTexNoise")
    clump_body.inputs["Detail"].default_value = 3.5
    clump_body.inputs["Roughness"].default_value = 0.65
    n.link(_stretched(n, coords, 28.0, (1.2, 0.22, 0.42), offset), clump_body.inputs["Vector"])

    clump_leg = n.new("ShaderNodeTexNoise")
    clump_leg.inputs["Detail"].default_value = 3.5
    clump_leg.inputs["Roughness"].default_value = 0.65
    n.link(_stretched(n, coords, 28.0, (1.1, 1.1, 0.20), offset), clump_leg.inputs["Vector"])

    strand_body = n.new("ShaderNodeTexNoise")
    strand_body.inputs["Detail"].default_value = 1.8
    strand_body.inputs["Roughness"].default_value = 0.52
    n.link(_stretched(n, coords, 72.0, (1.2, 0.16, 0.45), offset), strand_body.inputs["Vector"])

    strand_leg = n.new("ShaderNodeTexNoise")
    strand_leg.inputs["Detail"].default_value = 1.8
    strand_leg.inputs["Roughness"].default_value = 0.52
    n.link(_stretched(n, coords, 72.0, (1.1, 1.1, 0.15), offset), strand_leg.inputs["Vector"])

    not_leg = n.math("SUBTRACT", 1.0, leg)
    clumps = n.math("ADD", n.math("MULTIPLY", clump_body.outputs["Fac"], not_leg),
                    n.math("MULTIPLY", clump_leg.outputs["Fac"], leg))
    strands = n.math("ADD", n.math("MULTIPLY", strand_body.outputs["Fac"], not_leg),
                     n.math("MULTIPLY", strand_leg.outputs["Fac"], leg))
    return n.ramp(clumps, 0.30, 0.78), n.ramp(strands, 0.34, 0.76)


def _eyes(n, coords, landmarks):
    radius = landmarks["eye_radius"]
    mask = shine = patch = None
    for center, front in landmarks["eyes"]:
        dist = _distance_to(n, coords, center)
        eye = n.ramp(dist, radius + 0.0055, radius + 0.0005)
        glint = n.ramp(_distance_to(n, coords, front), radius * 0.36, radius * 0.14)
        # Signature dark prehistoric sloth eye-band patch framing each eye!
        ring = n.ramp(dist, radius * 2.8, radius * 1.15)
        mask = eye if mask is None else n.math("MAXIMUM", mask, eye)
        shine = glint if shine is None else n.math("MAXIMUM", shine, glint)
        patch = ring if patch is None else n.math("MAXIMUM", patch, ring)
    return mask, n.math("MULTIPLY", shine, mask), patch


def hide_material(appearance, landmarks, seed):
    """Procedural shaggy Megatherium fur steered by recipe appearance colors."""
    material = bpy.data.materials.new("Megatherium shaggy fur")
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
    shift = (seed % 997) * 0.013
    offset = (shift, shift * 0.57, shift * 0.31)

    dorsal = n.ramp(nz, 0.02, 0.80)
    belly = n.ramp(nz, -0.22, -0.82)
    leg = n.ramp(z, landmarks["belly_z"], landmarks["belly_z"] - 0.14)
    # Softly feathered shaggy shoulder mantle / mane cape across chest & upper shoulders!
    mottle = n.new("ShaderNodeTexNoise")
    mottle.inputs["Scale"].default_value = 1.6
    mottle.inputs["Detail"].default_value = 4.0
    n.link(_stretched(n, coords, 1.0, (1.0, 1.0, 1.0), offset), mottle.inputs["Vector"])
    blotch = n.ramp(mottle.outputs["Fac"], 0.36, 0.70)

    # Perturb the mane boundary organically with macro noise so there is never a hard belt line!
    y_organic = n.math("ADD", y, n.math("MULTIPLY_ADD", mottle.outputs["Fac"], 0.34, -0.17))
    mane_y = n.math("MULTIPLY",
                    n.ramp(y_organic, landmarks["mane_y"][0] + 0.22, landmarks["mane_y"][0] - 0.32),
                    n.ramp(y_organic, landmarks["mane_y"][1] - 0.18, landmarks["mane_y"][1] + 0.28))
    mane = n.math("MULTIPLY", mane_y, n.ramp(z, landmarks["belly_z"] - 0.05, landmarks["shoulder_z"]))
    face = n.ramp(y, landmarks["face_y"] + 0.08, landmarks["face_y"] - 0.20)
    flank = n.math("MULTIPLY", n.ramp(n.math("ABSOLUTE", nx), 0.42, 0.84), n.math("SUBTRACT", 1.0, leg))
    # Bare wet umber nose pad across muzzle front.
    nose = n.math("MULTIPLY", n.ramp(y, landmarks["nose_y"] + 0.055, landmarks["nose_y"] - 0.005),
                  n.ramp(z, landmarks["mouth_z"] + 0.02, landmarks["mouth_z"] + 0.08))
    paws = n.ramp(z, landmarks["paw_z"], landmarks["paw_z"] - 0.06)

    clumps, strands = _shaggy_fur(n, coords, offset, leg)

    base = n.mix(dorsal, _color(appearance, "flank"), _color(appearance, "back"))
    base = n.mix(n.math("MULTIPLY", blotch, 0.42), base, _color(appearance, "back"))
    base = n.mix(n.math("MULTIPLY", mane, appearance["mane_strength"]), base, _color(appearance, "mane"))
    base = n.mix(belly, base, _color(appearance, "belly"))
    base = n.mix(n.math("MULTIPLY", face, 0.78), base, _color(appearance, "face"))
    # Deep shadow roots between shaggy fur clumps + bright sunlit tips!
    shadow_fur = tuple(v * 0.48 for v in _color(appearance, "back")[:3]) + (1.0,)
    tip_fur = tuple(min(1.0, v * 1.24) for v in _color(appearance, "mane")[:3]) + (1.0,)
    base = n.mix(n.math("MULTIPLY", n.math("SUBTRACT", 1.0, clumps), 0.42), base, shadow_fur)
    base = n.mix(n.math("MULTIPLY", strands, 0.24), base, tip_fur)

    if appearance["scar"] > 0.0:
        scar = _scars(n, lambda scale, stretch: _stretched(n, coords, scale, stretch, offset),
                      n.math("MAXIMUM", face, flank), appearance["scar"], 0.55)
        base = n.mix(scar, base, _color(appearance, "scar"))

    # Natural dark umber paws & muddy lower limbs.
    base = n.mix(n.math("MULTIPLY", paws, 0.78), base, _color(appearance, "nose"))
    # Warm dark natural lip seam (zero pitch-black smudge).
    mouth_band = n.math("MULTIPLY",
                        n.ramp(y, landmarks["nose_y"] + 0.18, landmarks["nose_y"] + 0.04),
                        n.math("MULTIPLY",
                               n.ramp(z, landmarks["mouth_z"] - 0.028, landmarks["mouth_z"] - 0.006),
                               n.ramp(z, landmarks["mouth_z"] + 0.024, landmarks["mouth_z"] + 0.005)))
    lip_tone = tuple(v * 0.44 for v in _color(appearance, "nose")[:3]) + (1.0,)
    base = n.mix(n.math("MULTIPLY", nose, 0.85), base, _color(appearance, "nose"))
    base = n.mix(n.math("MULTIPLY", mouth_band, 0.62), base, lip_tone)

    eye, glint, eye_patch = _eyes(n, coords, landmarks)
    # Dark sloth facial eye-patch framing bright expressive eyes!
    base = n.mix(n.math("MULTIPLY", eye_patch, 0.78), base, _color(appearance, "nose"))
    base = n.mix(eye, base, _color(appearance, "eye"))
    base = n.mix(glint, base, (0.96, 0.92, 0.84, 1.0))
    n.link(base, shader.inputs["Base Color"])

    fur_height = n.math("ADD", n.math("MULTIPLY", clumps, 0.68), n.math("MULTIPLY", strands, 0.32))
    fur_height = n.math("MULTIPLY", fur_height, n.math("SUBTRACT", 1.0, n.math("MAXIMUM", eye, nose)))
    bump = n.new("ShaderNodeBump")
    bump.inputs["Strength"].default_value = appearance["fur_relief"]
    bump.inputs["Distance"].default_value = 0.0065
    n.link(fur_height, bump.inputs["Height"])
    n.link(bump.outputs["Normal"], shader.inputs["Normal"])

    # Calibrated non-plastic matte fur (0.82-0.92), damp bare nose (0.28), glossy cornea (0.08).
    rough = n.math("MULTIPLY_ADD", clumps, -0.08, 0.90)
    rough = n.math("MULTIPLY_ADD", nose, -0.58, rough)
    rough = n.math("MULTIPLY_ADD", eye, -0.82, rough, clamp=True)
    n.link(rough, shader.inputs["Roughness"])
    shader.inputs["Metallic"].default_value = 0.0
    return material


def claw_material(appearance):
    """Grooved weathered ivory-to-dark keratin for Megatherium's colossal sickle claws."""
    material = bpy.data.materials.new("Megatherium giant claws")
    material.use_nodes = True
    n = Nodes(material)
    shader = n.nodes["Principled BSDF"]
    coords = n.new("ShaderNodeTexCoord").outputs["Object"]
    parts = n.new("ShaderNodeSeparateXYZ")
    n.link(coords, parts.inputs[0])
    _, _, z = parts.outputs

    streak = n.new("ShaderNodeTexNoise")
    streak.inputs["Scale"].default_value = 42.0
    n.link(coords, streak.inputs["Vector"])

    rings = n.new("ShaderNodeTexWave", _wave_type="BANDS", _bands_direction="Y")
    rings.inputs["Scale"].default_value = 18.0
    rings.inputs["Distortion"].default_value = 2.0
    n.link(coords, rings.inputs["Vector"])

    base = _color(appearance, "claw")
    dark_tip = tuple(v * 0.32 for v in base[:3]) + (1.0,)
    # Weathered bone-ivory root darkening toward earth-worn tips near ground.
    grad = n.ramp(z, 0.14, 0.02)
    col = n.mix(grad, base, dark_tip)
    col = n.mix(n.math("MULTIPLY", n.ramp(streak.outputs["Fac"], 0.35, 0.72), 0.35), col, dark_tip)
    n.link(col, shader.inputs["Base Color"])

    bump = n.new("ShaderNodeBump")
    bump.inputs["Strength"].default_value = 0.30
    bump.inputs["Distance"].default_value = 0.003
    n.link(rings.outputs["Fac"], bump.inputs["Height"])
    n.link(bump.outputs["Normal"], shader.inputs["Normal"])
    shader.inputs["Roughness"].default_value = 0.38
    shader.inputs["Metallic"].default_value = 0.0
    return material
