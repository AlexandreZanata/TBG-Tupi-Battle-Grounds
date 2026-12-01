"""Procedural paint for the base human's sculpt (AF06): skin, hair, clothing and face.

Object-space masks steered by warped landmarks; `sculpt.bake` turns the
graph into runtime textures. The clothing is an original prehistoric-fantasy
South American design: a sleeveless woven tunic over a wrap to mid-thigh,
with stepped red and black bands at the neckline and hem, a leather belt,
leather bracers and shin wraps over simple sandals, urucum-red paint on the
cheeks and upper arms, and a short black bowl cut.
"""

import bpy

from generators.sculpt.bake import Nodes, color as _color

COLOR_SIZE = 1024


def _xyz(n, coords):
    parts = n.new("ShaderNodeSeparateXYZ")
    n.link(coords, parts.inputs[0])
    return parts.outputs


def _band(n, value, low, high, soft):
    """1 between `low` and `high`, fading over `soft` on both sides."""
    return n.math("MULTIPLY", n.ramp(value, low - soft, low), n.ramp(value, high + soft, high))


def _distance_to(n, coords, point):
    delta = n.new("ShaderNodeVectorMath", _operation="DISTANCE")
    n.link(coords, delta.inputs[0])
    delta.inputs[1].default_value = tuple(point)
    return delta.outputs["Value"]


def _noise(n, coords, scale, stretch=(1.0, 1.0, 1.0), detail=2.0, offset=(0.0, 0.0, 0.0)):
    vector = n.new("ShaderNodeVectorMath", _operation="MULTIPLY_ADD")
    n.link(coords, vector.inputs[0])
    vector.inputs[1].default_value = tuple(scale * value for value in stretch)
    vector.inputs[2].default_value = offset
    noise = n.new("ShaderNodeTexNoise")
    noise.inputs["Detail"].default_value = detail
    n.link(vector.outputs[0], noise.inputs["Vector"])
    return noise.outputs["Fac"]


def _weave(n, x, z, pitch):
    """An over-under weave: alternate cells of `pitch` meters raised."""
    cells = []
    for value in (x, z):
        scaled = n.math("MULTIPLY", value, 1.0 / pitch)
        cells.append(n.math("MODULO", n.math("FLOOR", scaled), 2.0))
    return n.math("ABSOLUTE", n.math("SUBTRACT", cells[0], cells[1]))


def _steps(n, x, z, center, size):
    """A stepped-diamond motif band around the body: 1 on the motif, 0 off it."""
    across = n.math("MULTIPLY", x, 1.0 / size)
    phase = n.math("ABSOLUTE", n.math("SUBTRACT", n.math("FRACT", across), 0.5))
    height = n.math("ABSOLUTE", n.math("MULTIPLY", n.math("SUBTRACT", z, center), 1.0 / size))
    stepped = n.math("FLOOR", n.math("MULTIPLY", n.math("ADD", phase, height), 6.0))
    return n.math("LESS_THAN", stepped, 3.0)


def skin_material(appearance, marks, seed):
    """`marks` holds warped landmark heights and points (see __init__._landmarks)."""
    material = bpy.data.materials.new("Human SR sculpt")
    material.use_nodes = True
    n = Nodes(material)
    shader = n.nodes["Principled BSDF"]
    coords = n.new("ShaderNodeTexCoord").outputs["Object"]
    x, y, z = _xyz(n, coords)
    ax = n.math("ABSOLUTE", x)
    offset = ((seed % 101) * 0.37, (seed % 89) * 0.29, (seed % 83) * 0.31)

    # Torso-only masks: clothing never reaches the arms in the A-pose.
    torso = n.ramp(ax, marks["torso_x"] + 0.02, marks["torso_x"] - 0.01)
    tunic = n.math("MULTIPLY", torso, _band(n, z, marks["hem_z"], marks["neck_z"] + 0.05, 0.004))
    sleeveless = n.ramp(ax, marks["armhole_x"] + 0.01, marks["armhole_x"] - 0.01)
    tunic = n.math("MULTIPLY", tunic, n.math("MAXIMUM", sleeveless, n.ramp(z, marks["armpit_z"] + 0.01,
                                                                           marks["armpit_z"] - 0.01)))
    # A round neck: the tunic stops at a ring around the neck, trimmed with the woven band.
    neck_xy = n.new("ShaderNodeVectorMath", _operation="LENGTH")
    combine = n.new("ShaderNodeCombineXYZ")
    n.link(x, combine.inputs[0])
    n.link(n.math("SUBTRACT", y, marks["neck_y"]), combine.inputs[1])
    n.link(combine.outputs[0], neck_xy.inputs[0])
    ring = neck_xy.outputs["Value"]
    above = n.ramp(z, marks["neck_z"] - 0.06, marks["neck_z"] - 0.03)
    hole = n.math("MULTIPLY", above, n.ramp(ring, marks["neck_r"] + 0.004, marks["neck_r"]))
    tunic = n.math("MULTIPLY", tunic, n.math("SUBTRACT", 1.0, hole))
    hem = n.math("MULTIPLY", tunic, _band(n, z, marks["hem_z"], marks["hem_z"] + 0.055, 0.002))
    neckline = n.math("MULTIPLY", n.math("MULTIPLY", tunic, above),
                      n.ramp(ring, marks["neck_r"] + 0.034, marks["neck_r"] + 0.026))
    belt = n.math("MULTIPLY", torso, _band(n, z, marks["belt_z"] - 0.022, marks["belt_z"] + 0.022, 0.003))
    legs = n.ramp(z, marks["hem_z"], marks["hem_z"] - 0.01)
    shins = n.math("MULTIPLY", n.math("MULTIPLY", legs, torso),
                   _band(n, z, marks["wrap_low_z"], marks["wrap_high_z"], 0.004))
    sandals = n.math("MULTIPLY", torso, n.ramp(z, marks["sandal_z"] + 0.004, marks["sandal_z"] - 0.004))
    arms = n.ramp(ax, marks["torso_x"] + 0.06, marks["torso_x"] + 0.09)
    bracers = n.math("MULTIPLY", arms, n.math("MULTIPLY", _band(n, ax, marks["bracer_x"][0], marks["bracer_x"][1],
                                                                  0.004),
                                              n.ramp(ax, marks["bracer_x"][1] + 0.01, marks["bracer_x"][1])))
    armband = n.math("MULTIPLY", arms, _band(n, ax, marks["armband_x"] - 0.012, marks["armband_x"] + 0.012, 0.003))

    # Head: hairline lower at the back, eyebrows, lips, eyes, cheek paint.
    head = n.ramp(z, marks["chin_z"] + 0.02, marks["chin_z"] + 0.05)
    behind = n.ramp(y, marks["face_y"] + 0.02, marks["face_y"] + 0.11)
    hairline = n.math("SUBTRACT", marks["hair_front_z"],
                      n.math("MULTIPLY", behind, marks["hair_front_z"] - marks["hair_back_z"]))
    hair = n.math("MULTIPLY", head, n.ramp(n.math("SUBTRACT", z, hairline), -0.002, 0.004))
    for ear in marks["ears"]:
        hair = n.math("MULTIPLY", hair, n.ramp(_distance_to(n, coords, ear), 0.024, 0.032))
    brow_band = _band(n, z, marks["brow_z"] - 0.004, marks["brow_z"] + 0.004, 0.002)
    brows = n.math("MULTIPLY", n.math("MULTIPLY", brow_band, _band(n, ax, 0.014, 0.052, 0.004)),
                   n.ramp(y, marks["face_y"] + 0.03, marks["face_y"] + 0.01))
    mouth = _distance_to(n, coords, marks["mouth"])
    lips = n.ramp(mouth, 0.020, 0.012)
    line = n.math("MULTIPLY", _band(n, ax, 0.0, 0.020, 0.004),
                  _band(n, z, marks["mouth"][2] - 0.0012, marks["mouth"][2] + 0.0012, 0.0008))
    line = n.math("MULTIPLY", line, n.ramp(y, marks["face_y"] + 0.02, marks["face_y"]))
    cheeks = n.math("MULTIPLY", n.math("MULTIPLY", _band(n, ax, 0.030, 0.062, 0.003),
                                       _band(n, z, marks["cheek_z"] - 0.010, marks["cheek_z"] - 0.004, 0.0015)),
                    n.ramp(y, marks["face_y"] + 0.05, marks["face_y"] + 0.02))
    cheeks = n.math("MAXIMUM", cheeks, n.math("MULTIPLY", n.math("MULTIPLY", _band(n, ax, 0.030, 0.062, 0.003),
                                                                 _band(n, z, marks["cheek_z"] - 0.022,
                                                                       marks["cheek_z"] - 0.016, 0.0015)),
                                              n.ramp(y, marks["face_y"] + 0.05, marks["face_y"] + 0.02)))
    eye = sclera = None
    for center, front in marks["eyes"]:
        ball = n.ramp(_distance_to(n, coords, center), marks["eye_radius"] + 0.0025, marks["eye_radius"] + 0.0006)
        iris = n.ramp(_distance_to(n, coords, front), marks["eye_radius"] * 0.80, marks["eye_radius"] * 0.66)
        eye = ball if eye is None else n.math("MAXIMUM", eye, ball)
        sclera = iris if sclera is None else n.math("MAXIMUM", sclera, iris)

    pores = _noise(n, coords, 180.0, offset=offset)
    blotch = _noise(n, coords, 6.0, offset=offset)
    weave = _weave(n, n.math("ADD", x, y), z, 0.004)
    hem_motif = _steps(n, n.math("ADD", x, n.math("MULTIPLY", y, 0.6)), z, marks["hem_z"] + 0.0275, 0.05)
    neck_motif = _steps(n, n.math("ADD", x, n.math("MULTIPLY", y, 0.6)), z, marks["neck_z"] - 0.0175, 0.035)
    strands = _noise(n, coords, 260.0, stretch=(1.0, 0.25, 0.25), offset=offset)
    straps = n.math("LESS_THAN", n.math("FRACT", n.math("MULTIPLY", n.math("ADD", z, n.math("MULTIPLY", ax, 0.5)),
                                                         70.0)), 0.30)

    skin = _color(appearance, "skin")
    base = n.mix(n.math("MULTIPLY", blotch, 0.25), skin, tuple(v * 0.85 for v in skin[:3]) + (1.0,))
    base = n.mix(n.math("MULTIPLY", cheeks, 0.9), base, _color(appearance, "paint"))
    base = n.mix(n.math("MULTIPLY", armband, 0.85), base, _color(appearance, "paint"))
    tunic_color = n.mix(n.math("MULTIPLY", weave, 0.22), _color(appearance, "tunic"),
                        tuple(v * 0.80 for v in _color(appearance, "tunic")[:3]) + (1.0,))
    base = n.mix(tunic, base, tunic_color)
    for band, motif in ((hem, hem_motif), (neckline, neck_motif)):
        base = n.mix(band, base, _color(appearance, "pattern_dark"))
        base = n.mix(n.math("MULTIPLY", band, motif), base, _color(appearance, "pattern"))
    leather = _color(appearance, "leather")
    for mask in (belt, bracers, shins, sandals):
        base = n.mix(mask, base, leather)
    base = n.mix(n.math("MULTIPLY", n.math("MAXIMUM", shins, bracers), straps), base,
                 tuple(v * 0.6 for v in leather[:3]) + (1.0,))
    base = n.mix(n.math("MULTIPLY", lips, 0.55), base, _color(appearance, "lip"))
    base = n.mix(n.math("MULTIPLY", line, 0.8), base, tuple(v * 0.4 for v in _color(appearance, "lip")[:3]) + (1.0,))
    hair_color = _color(appearance, "hair")
    base = n.mix(n.math("MAXIMUM", hair, brows), base,
                 n.mix(n.math("MULTIPLY", strands, 0.35), hair_color,
                       tuple(min(1.0, v * 1.8 + 0.006) for v in hair_color[:3]) + (1.0,)))
    base = n.mix(eye, base, (0.62, 0.56, 0.50, 1.0))
    base = n.mix(n.math("MULTIPLY", eye, sclera), base, _color(appearance, "eye"))
    n.link(base, shader.inputs["Base Color"])

    cloth = n.math("MAXIMUM", tunic, n.math("MAXIMUM", hem, neckline))
    worn = n.math("MAXIMUM", n.math("MAXIMUM", belt, bracers), n.math("MAXIMUM", shins, sandals))
    rough = n.math("MULTIPLY_ADD", pores, 0.10, 0.50)
    rough = n.math("ADD", rough, n.math("MULTIPLY", cloth, 0.38))
    rough = n.math("ADD", rough, n.math("MULTIPLY", worn, 0.12))
    rough = n.math("MULTIPLY_ADD", eye, -0.50, rough, clamp=True)
    n.link(rough, shader.inputs["Roughness"])
    shader.inputs["Metallic"].default_value = 0.0

    height = n.math("MULTIPLY", pores, 0.15)
    height = n.math("ADD", height, n.math("MULTIPLY", n.math("MULTIPLY", weave, cloth), 0.6))
    height = n.math("ADD", height, n.math("MULTIPLY", n.math("MAXIMUM", hem, neckline), 0.5))
    height = n.math("ADD", height, n.math("MULTIPLY", worn, 0.8))
    height = n.math("SUBTRACT", height, n.math("MULTIPLY", n.math("MULTIPLY", n.math("MAXIMUM", shins, bracers),
                                                                   straps), 0.5))
    height = n.math("ADD", height, n.math("MULTIPLY", n.math("MULTIPLY", hair, strands), 1.2))
    height = n.math("MULTIPLY", height, n.math("SUBTRACT", 1.0, eye))
    bump = n.new("ShaderNodeBump")
    bump.inputs["Strength"].default_value = 0.55
    bump.inputs["Distance"].default_value = 0.0025
    n.link(height, bump.inputs["Height"])
    n.link(bump.outputs["Normal"], shader.inputs["Normal"])
    return material
