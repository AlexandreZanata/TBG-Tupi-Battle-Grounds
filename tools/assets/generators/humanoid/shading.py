"""Procedural paint for the base human's sculpt (AF06): skin, hair, clothing and face.

Object-space masks steered by warped landmarks; `sculpt.bake` turns the
graph into runtime textures. The clothing is an original prehistoric-fantasy
South American design: a sleeveless woven tunic over a wrap to mid-thigh,
with stepped red and black bands at the neckline and hem, a leather belt,
leather bracers and shin wraps over simple sandals, urucum-red paint on the
cheeks and upper arms, and a short black bowl cut.
"""

from math import pi

import bpy

from generators.sculpt.bake import Nodes, color as _color, linear

COLOR_SIZE = 1024
# Dry red-brown earth (display sRGB) dusting boots and trouser legs.
DUST = (0.46, 0.36, 0.26)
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


def _lerp(n, t, a, b):
    return n.math("MULTIPLY_ADD", t, n.math("SUBTRACT", b, a), a)


def _tint(n, mask, base, factor):
    """Multiply `base` by the colour `factor` where `mask` is 1: darkening or brightening what is there."""
    node = n.new("ShaderNodeMix", _data_type="RGBA", _blend_type="MULTIPLY")
    for socket, value in ((node.inputs[0], mask), (node.inputs[6], base), (node.inputs[7], factor)):
        if isinstance(value, tuple):
            socket.default_value = value
        else:
            n.link(value, socket)
    return node.outputs[2]


def _grey(value):
    return (value, value, value, 1.0)


def _reference(n, x, y, z, marks):
    """Reference-body coordinates and landmark heights: `skeleton.Warp` undone on the warped sculpt.

    Garment lines are authored in metres on the 1.75 m reference body (boot tops, apron, collar, knee
    wear). Undoing the variation lands them on the same garment parts at every height and frame: z and
    y scale with height, the torso's x also with the shoulder-to-hip width ramp, and the arms shift with
    the shoulder joint instead of scaling."""
    scale = marks["sandal_z"] / 0.050
    shoulders = marks["armhole_x"] / (0.150 * scale)
    # `torso_x` samples Warp.width at z = 1.2, where the shoulders' share is smooth(0.2 / 0.3).
    share = 20 / 27
    hips = (marks["torso_x"] / (0.215 * scale) - share * shoulders) / (1 - share)
    xs, yr, zr = (n.math("MULTIPLY", value, 1 / scale) for value in (x, y, z))
    width = n.math("MULTIPLY_ADD", n.ramp(zr, 1.0, 1.3), shoulders - hips, hips)
    arm = n.math("SUBTRACT", xs, n.math("MULTIPLY", n.math("SIGN", x), 0.185 * (shoulders - 1)))
    xr = _lerp(n, n.ramp(n.math("ABSOLUTE", xs), 0.20, 0.25), n.math("DIVIDE", xs, width), arm)
    reference = {key: marks[key] / scale for key in ("belt_z", "hem_z", "neck_y", "brow_z")}
    return xr, yr, zr, reference


def _seam(n, angle, radius, center, half):
    """A seam `half` metres either side of the line at `angle` around an axis `radius` away."""
    off = n.math("MULTIPLY", n.math("ABSOLUTE", n.math("SUBTRACT", angle, center)), radius)
    return n.ramp(off, half * 2.4, half), off


def _legwear(n, base, x, y, z, marks, outfit, coords, offset):
    """Trousers and boot shafts of every outfit, in reference metres, over whatever colour they carry.

    Flat-felled seams down the outer and inner leg and the crotch, knees rubbed pale and the seat
    polished, cloth bunched over the boot tops and creased at the knees, the boot leather creased at
    the ankle, scuffed at toe and heel, and red earth dust rising from the ground. The farm hands wear a
    patched knee. Returns colour, roughness offset and relief."""
    from .wardrobe import BOOT_TOP

    ax = n.math("ABSOLUTE", x)
    legs = n.math("MULTIPLY", n.ramp(z, marks["belt_z"] - 0.040, marks["belt_z"] - 0.057), n.ramp(ax, 0.25, 0.21))
    boot = n.math("MULTIPLY", n.ramp(z, BOOT_TOP[1], BOOT_TOP[0]), n.ramp(ax, 0.25, 0.21))
    cloth = n.math("MULTIPLY", legs, n.math("SUBTRACT", 1.0, boot))
    # Angle around each leg's axis: 0 at the front, +pi/2 outside, -pi/2 inside, pi behind.
    lateral = n.math("SUBTRACT", ax, 0.097)
    forward = n.math("SUBTRACT", 0.004, y)
    angle = n.math("ARCTAN2", lateral, forward)
    radius_xy = n.new("ShaderNodeCombineXYZ")
    n.link(lateral, radius_xy.inputs[0])
    n.link(forward, radius_xy.inputs[1])
    radius = n.new("ShaderNodeVectorMath", _operation="LENGTH")
    n.link(radius_xy.outputs[0], radius.inputs[0])
    radius = radius.outputs["Value"]
    outer, _ = _seam(n, angle, radius, pi / 2, 0.0018)
    inner, _ = _seam(n, angle, radius, -pi / 2, 0.0018)
    inner = n.math("MULTIPLY", inner, n.ramp(z, 0.86, 0.80))
    crotch = n.math("MULTIPLY", n.ramp(ax, 0.0045, 0.0018), n.ramp(z, 0.74, 0.80))
    seams = n.math("MULTIPLY", n.math("MAXIMUM", n.math("MAXIMUM", outer, inner), crotch), cloth)
    # The felled seam is a dark fold line between two raised rows of topstitching.
    outer_ridge, _ = _seam(n, angle, radius, pi / 2, 0.0042)
    inner_ridge, _ = _seam(n, angle, radius, -pi / 2, 0.0042)
    ridge = n.math("MULTIPLY", n.math("MAXIMUM", outer_ridge, n.math("MULTIPLY", inner_ridge, n.ramp(z, 0.86, 0.80))),
                   cloth)
    base = _tint(n, n.math("MULTIPLY", ridge, 0.35), base, _grey(1.10))
    base = _tint(n, n.math("MULTIPLY", seams, 0.80), base, _grey(0.66))

    front = n.ramp(n.math("ABSOLUTE", angle), 1.15, 0.45)
    wobble = _noise(n, coords, 9.0, detail=3.0, offset=offset)
    knees = n.math("MULTIPLY", n.math("MULTIPLY", front, _band(n, z, 0.45, 0.57, 0.05)), cloth)
    knees = n.math("MULTIPLY", knees, n.ramp(wobble, 0.30, 0.62))
    base = _tint(n, n.math("MULTIPLY", knees, 0.85), base, _grey(1.24))
    seat = n.math("MULTIPLY", n.math("MULTIPLY", n.ramp(y, 0.02, 0.07), _band(n, z, 0.80, 0.95, 0.05)), cloth)
    seat = n.math("MULTIPLY", seat, n.ramp(ax, 0.17, 0.13))
    base = _tint(n, n.math("MULTIPLY", seat, 0.70), base, _grey(1.14))

    ripple_at = n.math("MULTIPLY_ADD", wobble, 5.0, n.math("MULTIPLY", z, 175.0))
    ripple = n.math("SINE", ripple_at)
    bunch = n.math("MULTIPLY", _band(n, z, BOOT_TOP[1] + 0.004, BOOT_TOP[1] + 0.07, 0.02), cloth)
    knee_creases = n.math("MULTIPLY", n.math("MULTIPLY", _band(n, z, 0.47, 0.545, 0.02), front), cloth)
    creases = n.math("MULTIPLY", ripple, n.math("MAXIMUM", bunch, n.math("MULTIPLY", knee_creases, 0.6)))
    base = _tint(n, n.math("MULTIPLY", n.ramp(ripple, -0.3, -0.9), n.math("MAXIMUM", bunch, knee_creases)),
                 base, _grey(0.84))

    # Boot leather: deep creases where the ankle flexes, a softly slouched shaft, a rolled top edge
    # rubbed pale, and scuffs at the toe and heel.
    flex = n.math("MULTIPLY", n.math("MULTIPLY", _band(n, z, 0.095, 0.165, 0.02), n.ramp(y, 0.01, -0.03)), boot)
    slouch = n.math("MULTIPLY", _band(n, z, 0.17, BOOT_TOP[0] - 0.012, 0.02), boot)
    folds = n.math("SINE", n.math("MULTIPLY_ADD", wobble, 4.0, n.math("MULTIPLY", z, 120.0)))
    boot_relief = n.math("ADD", n.math("MULTIPLY", n.math("MULTIPLY", ripple, flex), 0.9),
                         n.math("MULTIPLY", n.math("MULTIPLY", folds, slouch), 0.45))
    base = _tint(n, n.math("MULTIPLY", n.math("MAXIMUM", flex, slouch), n.ramp(folds, -0.2, -0.9)), base,
                 _grey(0.78))
    rim = n.math("MULTIPLY", _band(n, z, BOOT_TOP[0] - 0.010, BOOT_TOP[0] + 0.002, 0.004), boot)
    scuff_noise = _noise(n, coords, 38.0, detail=4.0, offset=(offset[1], offset[2], offset[0]))
    ends = n.math("MAXIMUM", n.ramp(y, -0.10, -0.15), n.ramp(y, 0.04, 0.075))
    scuffs = n.math("MULTIPLY", n.math("MULTIPLY", n.ramp(z, 0.075, 0.035), ends), boot)
    scuffs = n.math("MAXIMUM", scuffs, n.math("MULTIPLY", n.ramp(scuff_noise, 0.62, 0.70), boot))
    scuffs = n.math("MAXIMUM", n.math("MULTIPLY", scuffs, n.ramp(scuff_noise, 0.40, 0.60)), rim)
    base = _tint(n, n.math("MULTIPLY", scuffs, 0.75), base, _grey(1.32))

    rough = n.math("ADD", n.math("MULTIPLY", knees, 0.04), n.math("MULTIPLY", scuffs, 0.14))
    rough = n.math("SUBTRACT", rough, n.math("MULTIPLY", seat, 0.08))
    relief = n.math("ADD", n.math("MULTIPLY", ridge, 0.40), n.math("MULTIPLY", seams, -0.55))
    relief = n.math("ADD", relief, n.math("MULTIPLY", creases, 0.55))
    relief = n.math("ADD", relief, boot_relief)

    if outfit in (3, 5):
        # A square of heavier cloth sewn over the left knee with a running stitch.
        side = n.ramp(x, 0.0, 0.01) if outfit == 3 else n.ramp(x, 0.0, -0.01)
        across = n.math("MULTIPLY", n.math("ABSOLUTE", angle), radius)
        patch = n.math("MULTIPLY", n.math("MULTIPLY", n.ramp(across, 0.047, 0.043), _band(n, z, 0.455, 0.56, 0.002)),
                       n.math("MULTIPLY", side, cloth))
        edge = n.math("MULTIPLY", patch, n.math("MAXIMUM", n.ramp(across, 0.038, 0.042),
                                                n.math("MAXIMUM", n.ramp(z, 0.464, 0.460), n.ramp(z, 0.551, 0.555))))
        dashes = n.math("LESS_THAN", n.math("FRACT", n.math("MULTIPLY", n.math("ADD", z, across), 160.0)), 0.5)
        base = _tint(n, patch, base, (1.20, 1.08, 0.92, 1.0))
        base = _tint(n, n.math("MULTIPLY", edge, dashes), base, _grey(1.45))
        relief = n.math("ADD", relief, n.math("MULTIPLY", patch, 0.35))
        relief = n.math("ADD", relief, n.math("MULTIPLY", n.math("MULTIPLY", edge, dashes), 0.45))

    dust_noise = _noise(n, coords, 14.0, detail=3.0, offset=(offset[2], offset[0], offset[1]))
    dust = n.math("MULTIPLY", n.ramp(z, 0.46, 0.06), n.math("MAXIMUM", legs, boot))
    dust = n.math("MULTIPLY", dust, n.ramp(dust_noise, 0.30, 0.66))
    base = n.mix(n.math("MULTIPLY", dust, 0.42), base, tuple(linear(c) for c in DUST) + (1.0,))
    rough = n.math("ADD", rough, n.math("MULTIPLY", dust, 0.10))
    return base, rough, relief


def _tunic_detail(n, base, x, y, z, tunic):
    """Side seams of the woven tunic and its sun-faded shoulders."""
    torso_xy = n.new("ShaderNodeCombineXYZ")
    n.link(x, torso_xy.inputs[0])
    n.link(y, torso_xy.inputs[1])
    radius = n.new("ShaderNodeVectorMath", _operation="LENGTH")
    n.link(torso_xy.outputs[0], radius.inputs[0])
    angle = n.math("ARCTAN2", n.math("ABSOLUTE", x), n.math("SUBTRACT", 0.0, y))
    seam, _ = _seam(n, angle, radius.outputs["Value"], pi / 2 + 0.08, 0.0018)
    seam = n.math("MULTIPLY", seam, tunic)
    base = _tint(n, n.math("MULTIPLY", seam, 0.75), base, _grey(0.68))
    sun = n.math("MULTIPLY", n.ramp(z, 1.30, 1.43), tunic)
    base = _tint(n, n.math("MULTIPLY", sun, 0.8), base, _grey(1.12))
    return base, seam


def _folds(n, x, y, z, marks):
    """Soft cloth folds in reference metres: pleats gathered above and below the belt, creases behind the
    knees and over the boot instep. Heights are 0-1 bumps for the bake; masks keep them off bare skin."""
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


def skin_material(appearance, marks, seed, skin_weight=False):
    """`marks` holds warped landmark heights and points (see __init__._landmarks).

    `skin_weight` bakes the skin weight instead of the colour: 1 on skin, 0 on cloth and leather (ART-016 mask).
    Outfit 6, the Living Identity starter, is a plain belted tunic over trousers and boots."""
    material = bpy.data.materials.new("Human SR sculpt")
    material.use_nodes = True
    n = Nodes(material)
    shader = n.nodes["Principled BSDF"]
    coords = n.new("ShaderNodeTexCoord").outputs["Object"]
    x, y, z = _xyz(n, coords)
    ax = n.math("ABSOLUTE", x)
    offset = ((seed % 101) * 0.37, (seed % 89) * 0.29, (seed % 83) * 0.31)
    xr, yr, zr, reference = _reference(n, x, y, z, marks)
    outfit = int(appearance["outfit"])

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
    diag_dist = n.math("ABSOLUTE", n.math("SUBTRACT", n.math("ADD", n.math("MULTIPLY", xr, 0.85),
                                                             n.math("MULTIPLY", n.math("SUBTRACT", zr, 1.21), 0.55)),
                                          0.02))
    # The scout (outfit 2) wears no chest strap: a strap between the breasts is the cliche she avoids.
    strap = 0.0 if outfit in (2, 6) else 1.0
    bandolier = n.math("MULTIPLY", n.math("MULTIPLY", tunic, n.ramp(diag_dist, 0.028, 0.020)), strap)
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
    if outfit == 6:
        # The plain starter has no shin wraps, bracers, arm band or face paint (paint is an overlay layer).
        shins = bracers = armband = cheeks = 0.0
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
    base, tunic_seams = _tunic_detail(n, base, xr, yr, zr, tunic)
    base, fabric, hide = wardrobe.surface(n, outfit, base, coords, xr, yr, zr, appearance, reference, bandolier,
                                          cloth_grain)
    base, wear, legwear = _legwear(n, base, xr, yr, zr, reference, outfit, coords, offset)
    cloth = n.math("MAXIMUM", n.math("MAXIMUM", tunic, n.math("MAXIMUM", hem, neckline)), fabric)
    worn = n.math("MAXIMUM", n.math("MAXIMUM", n.math("MAXIMUM", belt, bandolier), hide),
                  n.math("MAXIMUM", bracers, n.math("MAXIMUM", shins, sandals)))
    if skin_weight:
        base = n.math("SUBTRACT", 1.0, n.math("MAXIMUM", cloth, worn))
    n.link(base, shader.inputs["Base Color"])
    # Calibrated non-plastic PBR roughness: skin with a soft sheen (0.62-0.70), matte woven cloth and
    # cotton (0.84-0.94), oiled and worn leather (0.48-0.66), silky matte hair (0.68), glossy cornea (0.08).
    rough = n.math("MULTIPLY_ADD", pores, 0.08, 0.62)
    rough = _lerp(n, cloth, rough, n.math("MULTIPLY_ADD", cloth_grain, 0.08, 0.85))
    rough = _lerp(n, worn, rough, n.math("MULTIPLY_ADD", leather_grain, 0.16, 0.48))
    rough = n.math("ADD", rough, wear)
    rough = n.math("MULTIPLY_ADD", hair, -0.02, rough)
    rough = n.math("MULTIPLY_ADD", eye, -0.66, rough, clamp=True)
    n.link(rough, shader.inputs["Roughness"])
    shader.inputs["Metallic"].default_value = 0.0

    height = n.math("MULTIPLY", pores, 0.10)
    # The 3.5 mm weave is below the bake's texel size, so it stays in the colour; only the soft grain
    # and the folds give the cloth relief.
    height = n.math("ADD", height, n.math("MULTIPLY", n.math("MULTIPLY", cloth_grain, cloth), 0.22))
    height = n.math("ADD", height, n.math("MULTIPLY", _folds(n, xr, yr, zr, reference), 0.55))
    height = n.math("ADD", height, n.math("MULTIPLY", legwear, 0.80))
    height = n.math("SUBTRACT", height, n.math("MULTIPLY", tunic_seams, 0.40))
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
