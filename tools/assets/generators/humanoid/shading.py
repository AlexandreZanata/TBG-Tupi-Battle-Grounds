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
# The armhole is the plane through (armhole_x, armhole_z) with this (x, z) normal: the arm side is skin.
# It runs from the top of the shoulder down to the armpit; garments.tunic_edges rolls a hem along it.
ARMHOLE_NORMAL = (0.966, 0.258)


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


def _folds(n, x, y, z, marks):
    """Soft cloth folds: pleats gathered above and below the belt, creases behind the knees and over the
    boot instep. Heights are 0-1 bumps for the bake; masks keep them off bare skin."""
    angle = n.math("ARCTAN2", x, y)
    pleats = n.math("MULTIPLY", n.math("SINE", n.math("MULTIPLY", angle, 22.0)), 0.5)
    near_belt = n.math("MAXIMUM", _band(n, z, marks["belt_z"] + 0.03, marks["belt_z"] + 0.11, 0.03),
                       _band(n, z, marks["hem_z"] + 0.06, marks["belt_z"] - 0.03, 0.03))
    torso = n.ramp(n.math("ABSOLUTE", x), 0.20, 0.17)
    belt_folds = n.math("MULTIPLY", n.math("MULTIPLY", pleats, near_belt), torso)
    ripple = n.math("SINE", n.math("MULTIPLY", z, 260.0))
    knees = n.math("MULTIPLY", _band(n, z, 0.47, 0.56, 0.03), n.ramp(y, 0.0, 0.04))
    ankles = n.math("MULTIPLY", _band(n, z, 0.075, 0.13, 0.015), n.ramp(y, 0.0, -0.03))
    creases = n.math("MULTIPLY", n.math("MULTIPLY", ripple, n.math("MAXIMUM", knees, ankles)), 0.6)
    return n.math("ADD", belt_folds, creases)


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
    tunic = n.math("MULTIPLY", torso, _band(n, z, marks["hem_z"], marks["neck_z"] + 0.16, 0.004))
    armhole = n.math("ADD", n.math("MULTIPLY", n.math("SUBTRACT", ax, marks["armhole_x"]), ARMHOLE_NORMAL[0]),
                     n.math("MULTIPLY", n.math("SUBTRACT", z, marks["armhole_z"]), ARMHOLE_NORMAL[1]))
    tunic = n.math("MULTIPLY", tunic, n.ramp(armhole, 0.004, -0.004))
    # A round neck: the tunic stops at a ring around the neck, trimmed with the woven band.
    neck_xy = n.new("ShaderNodeVectorMath", _operation="LENGTH")
    combine = n.new("ShaderNodeCombineXYZ")
    n.link(x, combine.inputs[0])
    n.link(n.math("SUBTRACT", y, marks["neck_y"]), combine.inputs[1])
    n.link(combine.outputs[0], neck_xy.inputs[0])
    ring = neck_xy.outputs["Value"]
    above = n.ramp(z, marks["neck_z"] - 0.10, marks["neck_z"] - 0.07)
    hole = n.math("MULTIPLY", above, n.ramp(ring, marks["neck_r"] + 0.004, marks["neck_r"]))
    tunic = n.math("MULTIPLY", tunic, n.math("SUBTRACT", 1.0, hole))
    hem = n.math("MULTIPLY", tunic, _band(n, z, marks["hem_z"], marks["hem_z"] + 0.055, 0.002))
    neckline = n.math("MULTIPLY", n.math("MULTIPLY", tunic, above),
                      n.ramp(ring, marks["neck_r"] + 0.018, marks["neck_r"] + 0.013))
    belt = n.math("MULTIPLY", torso, _band(n, z, marks["belt_z"] - 0.028, marks["belt_z"] + 0.028, 0.003))
    # Diagonal stitched leather bandolier strap across chest & back (left shoulder to right hip).
    diag_dist = n.math("ABSOLUTE", n.math("SUBTRACT", n.math("ADD", n.math("MULTIPLY", x, 0.85),
                                                             n.math("MULTIPLY", n.math("SUBTRACT", z, 1.21), 0.55)),
                                          0.02))
    bandolier = n.math("MULTIPLY", tunic, n.ramp(diag_dist, 0.028, 0.020))
    # Lower hip-wrap skirt cloth with distinct darker weathered earth tone below belt.
    wrap = n.math("MULTIPLY", tunic, n.ramp(z, marks["belt_z"], marks["belt_z"] - 0.015))
    legs = n.ramp(z, marks["hem_z"], marks["hem_z"] - 0.01)
    shins = n.math("MULTIPLY", n.math("MULTIPLY", legs, torso),
                   _band(n, z, marks["wrap_low_z"], marks["wrap_high_z"], 0.004))
    sandals = n.math("MULTIPLY", torso, n.ramp(z, marks["sandal_z"] + 0.004, marks["sandal_z"] - 0.004))
    arms = n.ramp(ax, marks["torso_x"] + 0.06, marks["torso_x"] + 0.09)
    bracers = n.math("MULTIPLY", arms, n.math("MULTIPLY", _band(n, ax, marks["bracer_x"][0], marks["bracer_x"][1],
                                                                  0.004),
                                              n.ramp(ax, marks["bracer_x"][1] + 0.01, marks["bracer_x"][1])))
    armband = n.math("MULTIPLY", arms, _band(n, ax, marks["armband_x"] - 0.016, marks["armband_x"] + 0.016, 0.003))

    # Head: swept-back warrior hairline, gently arched brows, sculpted lips, eyes, cheek paint.
    head = n.ramp(z, marks["chin_z"] + 0.02, marks["chin_z"] + 0.05)
    behind = n.ramp(y, marks["face_y"] + 0.015, marks["face_y"] + 0.11)
    hairline = n.math("SUBTRACT", marks["hair_front_z"] + 0.004,
                      n.math("MULTIPLY", behind, marks["hair_front_z"] - marks["hair_back_z"]))
    hair = n.math("MULTIPLY", head, n.ramp(n.math("SUBTRACT", z, hairline), -0.002, 0.005))
    for ear in marks["ears"]:
        hair = n.math("MULTIPLY", hair, n.ramp(_distance_to(n, coords, ear), 0.023, 0.031))
    # Gently arched brows (curved upward slightly toward outer temple).
    brow_arch = n.math("SUBTRACT", marks["brow_z"], n.math("MULTIPLY", n.math("POWER", n.math("SUBTRACT", ax, 0.032), 2.0), 6.0))
    brow_band = _band(n, n.math("SUBTRACT", z, brow_arch), -0.0032, 0.0032, 0.0018)
    brows = n.math("MULTIPLY", n.math("MULTIPLY", brow_band, _band(n, ax, 0.014, 0.050, 0.004)),
                   n.ramp(y, marks["face_y"] + 0.03, marks["face_y"] + 0.01))
    mouth = _distance_to(n, coords, marks["mouth"])
    lips = n.ramp(mouth, 0.019, 0.011)
    line = n.math("MULTIPLY", _band(n, ax, 0.0, 0.019, 0.004),
                  _band(n, z, marks["mouth"][2] - 0.0012, marks["mouth"][2] + 0.0012, 0.0008))
    line = n.math("MULTIPLY", line, n.ramp(y, marks["face_y"] + 0.02, marks["face_y"]))
    cheeks = n.math("MULTIPLY", n.math("MULTIPLY", _band(n, ax, 0.030, 0.060, 0.003),
                                       _band(n, z, marks["cheek_z"] - 0.009, marks["cheek_z"] - 0.004, 0.0015)),
                    n.ramp(y, marks["face_y"] + 0.05, marks["face_y"] + 0.02))
    cheeks = n.math("MAXIMUM", cheeks, n.math("MULTIPLY", n.math("MULTIPLY", _band(n, ax, 0.030, 0.060, 0.003),
                                                                 _band(n, z, marks["cheek_z"] - 0.020,
                                                                       marks["cheek_z"] - 0.015, 0.0015)),
                                              n.ramp(y, marks["face_y"] + 0.05, marks["face_y"] + 0.02)))
    eye = sclera = glint = None
    for center, front in marks["eyes"]:
        ball = n.ramp(_distance_to(n, coords, center), marks["eye_radius"] + 0.0024, marks["eye_radius"] + 0.0006)
        iris = n.ramp(_distance_to(n, coords, front), marks["eye_radius"] * 0.74, marks["eye_radius"] * 0.58)
        shine_pt = (front[0] + 0.0022, front[1], front[2] + 0.0026)
        shine = n.ramp(_distance_to(n, coords, shine_pt), marks["eye_radius"] * 0.24, marks["eye_radius"] * 0.10)
        eye = ball if eye is None else n.math("MAXIMUM", eye, ball)
        sclera = iris if sclera is None else n.math("MAXIMUM", sclera, iris)
        glint = shine if glint is None else n.math("MAXIMUM", glint, shine)

    pores = _noise(n, coords, 200.0, detail=3.0, offset=offset)
    blotch = _noise(n, coords, 7.0, detail=3.0, offset=offset)
    cloth_grain = _noise(n, coords, 45.0, detail=4.0, offset=offset)
    leather_grain = _noise(n, coords, 85.0, detail=4.0, offset=offset)
    weave = _weave(n, n.math("ADD", x, y), z, 0.0035)
    hem_motif = _steps(n, n.math("ADD", x, n.math("MULTIPLY", y, 0.6)), z, marks["hem_z"] + 0.0275, 0.048)
    # Combed hair strands flowing front-to-back over the skull toward the nape knot.
    strands = _noise(n, coords, 180.0, stretch=(1.0, 0.14, 0.45), detail=3.0, offset=offset)
    straps = n.math("LESS_THAN", n.math("FRACT", n.math("MULTIPLY", n.math("ADD", z, n.math("MULTIPLY", ax, 0.5)),
                                                         70.0)), 0.30)

    skin = _color(appearance, "skin")
    base = n.mix(n.math("MULTIPLY", blotch, 0.22), skin, tuple(v * 0.84 for v in skin[:3]) + (1.0,))
    base = n.mix(n.math("MULTIPLY", pores, 0.10), base, tuple(v * 0.90 for v in skin[:3]) + (1.0,))
    base = n.mix(n.math("MULTIPLY", cheeks, 0.85), base, _color(appearance, "paint"))
    base = n.mix(n.math("MULTIPLY", armband, 0.82), base, _color(appearance, "paint"))

    tunic_raw = _color(appearance, "tunic")
    tunic_color = n.mix(n.math("MULTIPLY", weave, 0.28), tunic_raw,
                        tuple(v * 0.76 for v in tunic_raw[:3]) + (1.0,))
    tunic_color = n.mix(n.math("MULTIPLY", cloth_grain, 0.24), tunic_color,
                        tuple(v * 0.82 for v in tunic_raw[:3]) + (1.0,))
    # Darker earthy cloth on the lower hip-wrap for silhouette separation.
    wrap_color = tuple(v * 0.68 for v in tunic_raw[:3]) + (1.0,)
    tunic_color = n.mix(wrap, tunic_color, wrap_color)
    base = n.mix(tunic, base, tunic_color)
    base = n.mix(hem, base, _color(appearance, "pattern_dark"))
    base = n.mix(n.math("MULTIPLY", hem, hem_motif), base, _color(appearance, "pattern"))
    # The scooped neckline curves over the shoulders, where a stepped motif would distort.
    base = n.mix(neckline, base, _color(appearance, "pattern_dark"))

    leather = _color(appearance, "leather")
    leather_worn = n.mix(n.math("MULTIPLY", leather_grain, 0.30), leather,
                         tuple(v * 0.72 for v in leather[:3]) + (1.0,))
    for mask in (belt, bandolier, bracers, shins, sandals):
        base = n.mix(mask, base, leather_worn)
    base = n.mix(n.math("MULTIPLY", n.math("MAXIMUM", shins, bracers), straps), base,
                 tuple(v * 0.52 for v in leather[:3]) + (1.0,))
    base = n.mix(n.math("MULTIPLY", lips, 0.55), base, _color(appearance, "lip"))
    base = n.mix(n.math("MULTIPLY", line, 0.72), base, tuple(v * 0.42 for v in _color(appearance, "lip")[:3]) + (1.0,))
    hair_color = _color(appearance, "hair")
    base = n.mix(n.math("MAXIMUM", hair, brows), base,
                 n.mix(n.math("MULTIPLY", strands, 0.38), hair_color,
                       tuple(min(1.0, v * 1.9 + 0.008) for v in hair_color[:3]) + (1.0,)))
    base = n.mix(eye, base, (0.72, 0.67, 0.61, 1.0))
    base = n.mix(n.math("MULTIPLY", eye, sclera), base, _color(appearance, "eye"))
    base = n.mix(n.math("MULTIPLY", eye, glint), base, (0.94, 0.92, 0.88, 1.0))
    from . import wardrobe
    base = wardrobe.surface(n, int(appearance["outfit"]), base, coords, x, y, z, appearance, marks, bandolier, cloth_grain)
    n.link(base, shader.inputs["Base Color"])

    cloth = n.math("MAXIMUM", tunic, n.math("MAXIMUM", hem, neckline))
    worn = n.math("MAXIMUM", n.math("MAXIMUM", belt, bandolier),
                  n.math("MAXIMUM", bracers, n.math("MAXIMUM", shins, sandals)))
    # Calibrated non-plastic PBR roughness: skin with a soft sheen (0.62-0.70), matte woven cloth (0.90+),
    # oiled saddle leather (0.58), silky matte hair (0.68), glossy cornea eye (0.08).
    rough = n.math("MULTIPLY_ADD", pores, 0.08, 0.62)
    rough = n.math("ADD", rough, n.math("MULTIPLY", cloth, 0.28))
    rough = n.math("SUBTRACT", rough, n.math("MULTIPLY", worn, 0.10))
    rough = n.math("MULTIPLY_ADD", hair, -0.02, rough)
    rough = n.math("MULTIPLY_ADD", eye, -0.66, rough, clamp=True)
    n.link(rough, shader.inputs["Roughness"])
    shader.inputs["Metallic"].default_value = 0.0

    height = n.math("MULTIPLY", pores, 0.10)
    # The 3.5 mm weave is below the bake's texel size, so it stays in the colour; only the soft grain
    # and the folds give the cloth relief.
    height = n.math("ADD", height, n.math("MULTIPLY", n.math("MULTIPLY", cloth_grain, cloth), 0.22))
    height = n.math("ADD", height, n.math("MULTIPLY", _folds(n, x, y, z, marks), 0.55))
    height = n.math("ADD", height, n.math("MULTIPLY", n.math("MAXIMUM", hem, neckline), 0.45))
    height = n.math("ADD", height, n.math("MULTIPLY", worn, 0.95))
    height = n.math("ADD", height, n.math("MULTIPLY", n.math("MULTIPLY", leather_grain, worn), 0.30))
    height = n.math("SUBTRACT", height, n.math("MULTIPLY", n.math("MULTIPLY", n.math("MAXIMUM", shins, bracers),
                                                                   straps), 0.55))
    height = n.math("ADD", height, n.math("MULTIPLY", n.math("MULTIPLY", hair, strands), 0.75))
    height = n.math("MULTIPLY", height, n.math("SUBTRACT", 1.0, eye))
    bump = n.new("ShaderNodeBump")
    bump.inputs["Strength"].default_value = 0.52
    bump.inputs["Distance"].default_value = 0.0025
    n.link(height, bump.inputs["Height"])
    n.link(bump.outputs["Normal"], shader.inputs["Normal"])
    return material
