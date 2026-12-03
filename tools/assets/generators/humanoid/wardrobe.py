"""Sculpt each traveler's clothing and gear on the common riding landmarks."""

from math import cos, pi
from .flesh import _blob, _cone
from . import farmwear
from generators.sculpt.bake import color


def masses(style, tailored=False):
    gear = []
    # Boots: vamp, toe box and heel counter over the foot, and a shaft whose rounded top stays under the
    # turned-down cuff; survivor.boots adds the welted sole and the cuff. Equipment clears the saddle contact.
    for sign, side in ((1, "l"), (-1, "r")):
        foot, shin, toe, group = "foot_" + side, "shin_" + side, "toe_" + side, "leg_" + side
        gear += [_blob((sign * 0.103, -0.062, 0.056), (0.049, 0.098, 0.038), (foot,), k=0.022, group=group),
                 _blob((sign * 0.108, -0.150, 0.036), (0.043, 0.058, 0.028), (toe,), k=0.018, group=group),
                 _blob((sign * 0.099, 0.050, 0.052), (0.039, 0.040, 0.046), (foot,), k=0.020, group=group),
                 _cone((sign * 0.099, 0.018, 0.085), (sign * 0.100, 0.010, 0.258),
                       0.043, 0.0495, (shin,), k=0.020, group=group)]
    if style >= 3:
        return gear + farmwear.masses(style, tailored=tailored)
    if style == 1:
        gear += [_blob((0, 0.012, 1.712), (0.115, 0.120, 0.078), ("head",), k=0.015),
                 _blob((0, 0.010, 1.697), (0.119, 0.126, 0.025), ("head",), k=0.006),
                 _blob((0, 0.15, 1.235), (0.141, 0.105, 0.189), ("spine_02", "spine_03"), k=0.010)]
        if tailored:
            return gear
        gear += [_blob((0, -0.078, 1.262), (0.161, 0.073, 0.142), ("spine_02", "spine_03"), k=0.028)]
        for x in (-0.085, 0, 0.085):
            gear.append(_blob((x, -0.125, 1.208), (0.035, 0.042, 0.065), ("spine_02",), k=0.007))
    elif style == 2:
        for i in range(8):
            z = 1.632 - i * 0.030
            x = 0.006 * cos(i * pi) + 0.060 * i / 7
            gear.append(_blob((x, 0.102 + 0.028 * i / 7, z),
                              (0.028 - i * 0.0016, 0.031 - i * 0.0016, 0.035),
                              ("head", "spine_03") if i >= 5 else ("head",), k=0.007))
        gear.append(_blob((-0.132, 0.040, 1.014), (0.062, 0.051, 0.063), ("pelvis",), k=0.017))
    elif not tailored:
        # The tailored explorer carries a fitted bandolier and hip pouch (survivor.garments) instead of
        # these sculpted satchels, which the paint cannot tell from the tunic under them.
        gear.extend([_blob((0.091, -0.098, 1.145), (0.040, 0.032, 0.054), ("spine_02",), k=0.014),
                     _blob((-0.110, 0.085, 1.04), (0.051, 0.041, 0.056), ("pelvis",), k=0.014)])
    return gear


def surface(n, style, base, coords, x, y, z, appearance, marks, bandolier, cloth_grain):
    """World-metre clothing masks bake into the shared PBR atlas before animation."""
    leather = color(appearance, "leather")
    trousers = color(appearance, "pattern_dark")
    cloth = color(appearance, "tunic")
    trousers = n.mix(n.math("MULTIPLY", cloth_grain, 0.28), trousers, cloth)
    base = n.mix(n.ramp(z, marks["belt_z"] - 0.040, marks["belt_z"] - 0.057), base, trousers)
    boot = n.ramp(z, 0.315, 0.291)
    base = n.mix(boot, base, leather)
    if style >= 3:
        return farmwear.surface(n, style, base, coords, x, y, z, appearance, bandolier=bandolier, grain=cloth_grain)
    if style == 1:
        vector = n.new("ShaderNodeVectorMath", _operation="SCALE")
        n.link(coords, vector.inputs[0])
        vector.inputs["Scale"].default_value = 83.0
        cells = n.new("ShaderNodeVectorMath", _operation="FLOOR")
        n.link(vector.outputs[0], cells.inputs[0])
        pattern = n.new("ShaderNodeTexNoise")
        pattern.inputs["Scale"].default_value = 0.20
        pattern.inputs["Detail"].default_value = 1.0
        n.link(cells.outputs[0], pattern.inputs["Vector"])
        patches = n.mix(n.ramp(pattern.outputs["Fac"], 0.45, 0.46), cloth, color(appearance, "pattern"))
        patches = n.mix(n.ramp(pattern.outputs["Fac"], 0.60, 0.61), patches, color(appearance, "pattern_dark"))
        # The uniform closes in a collar around the neck instead of stopping at a fixed height.
        neck = n.new("ShaderNodeCombineXYZ")
        n.link(x, neck.inputs[0])
        n.link(n.math("SUBTRACT", y, marks["neck_y"] + 0.010), neck.inputs[1])
        ring = n.new("ShaderNodeVectorMath", _operation="LENGTH")
        n.link(neck.outputs[0], ring.inputs[0])
        collar = n.math("MULTIPLY", n.ramp(ring.outputs["Value"], 0.064, 0.069), n.ramp(z, 1.57, 1.53))
        coverage = n.math("MULTIPLY", n.math("MAXIMUM", collar, n.ramp(z, 1.48, 1.45)), n.ramp(z, 0.28, 0.32))
        coverage = n.math("MULTIPLY", coverage, n.ramp(n.math("ABSOLUTE", x), 0.32, 0.30))
        base = n.mix(coverage, base, patches)
        base = n.mix(n.ramp(z, marks["brow_z"] + 0.017, marks["brow_z"] + 0.022), base, patches)
        front_vest = n.math("MULTIPLY", n.ramp(y, -0.100, -0.133),
                            n.math("MULTIPLY", n.ramp(z, 1.08, 1.13), n.ramp(z, 1.44, 1.39)))
        base = n.mix(front_vest, base, color(appearance, "pattern_dark"))
        base = n.mix(n.ramp(y, 0.145, 0.17), base, cloth)
    if style == 2:
        braid = n.math("MULTIPLY", n.ramp(y, 0.095, 0.112), n.ramp(z, 1.34, 1.39))
        base = n.mix(braid, base, color(appearance, "hair"))
        base = n.mix(n.ramp(n.math("ABSOLUTE", x), 0.53, 0.56), base, leather)
    return n.mix(bandolier, base, leather)
