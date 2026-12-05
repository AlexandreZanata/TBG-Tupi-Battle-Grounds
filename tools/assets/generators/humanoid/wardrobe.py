"""Sculpt each traveler's clothing and gear on the common riding landmarks."""

from math import cos, pi
from .flesh import _blob, _cone
from . import farmwear
from generators.sculpt.bake import color

# Reference heights over which the painted boot shaft gives way to the trousers.
BOOT_TOP = (0.291, 0.315)


def masses(style, tailored=False, female=0.0, shoulders=1.0):
    """`shoulders` is the recipe shoulder scale: the body variation widens head gear with the chest,
    and the pilot's skull keeps its own breadth (survivor.head), so head gear is authored narrower."""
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
    if 3 <= style <= 5:
        return gear + farmwear.masses(style, tailored=tailored, female=female)
    if style == 1:
        across = 1.0 / shoulders if tailored else 1.0
        gear += [_blob((0, 0.012, 1.712), (0.115 * across, 0.120, 0.078), ("head",), k=0.015),
                 _blob((0, 0.010, 1.697), (0.119 * across, 0.126, 0.025), ("head",), k=0.006),
                 _blob((0, 0.15, 1.235), (0.141, 0.105, 0.189), ("spine_02", "spine_03"), k=0.010)]
        if tailored:
            return gear
        gear += [_blob((0, -0.078, 1.262), (0.161, 0.073, 0.142), ("spine_02", "spine_03"), k=0.028)]
        for x in (-0.085, 0, 0.085):
            gear.append(_blob((x, -0.125, 1.208), (0.035, 0.042, 0.065), ("spine_02",), k=0.007))
    elif style == 2 and tailored:
        # The pilot scout wears her braid as a hair patch (survivor.hair); only the hip pouch is sculpted.
        gear.append(_blob((-0.132, 0.040, 1.014), (0.062, 0.051, 0.063), ("pelvis",), k=0.017))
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
    """Reference-metre clothing masks (shading._reference) bake into the shared PBR atlas before animation.

    Returns the colour and the masks of cloth and of leather, which the roughness and relief bakes read."""
    leather = color(appearance, "leather")
    trousers = color(appearance, "pattern_dark")
    cloth = color(appearance, "tunic")
    trousers = n.mix(n.math("MULTIPLY", cloth_grain, 0.28), trousers, cloth)
    legs = n.ramp(z, marks["belt_z"] - 0.040, marks["belt_z"] - 0.057)
    base = n.mix(legs, base, trousers)
    boot = n.ramp(z, BOOT_TOP[1], BOOT_TOP[0])
    base = n.mix(boot, base, leather)
    fabric = n.math("MULTIPLY", legs, n.math("SUBTRACT", 1.0, boot))
    if 3 <= style <= 5:
        base, worn, woven = farmwear.surface(n, style, base, coords, x, y, z, appearance, bandolier=bandolier,
                                             grain=cloth_grain)
        return base, n.math("MAXIMUM", fabric, woven), n.math("MAXIMUM", boot, worn)
    hide = boot
    if style == 1:
        # A hand-dyed cotton field shirt: broad, soft dye mottling and sun-faded patches over the weave.
        # Never a printed or pixel camouflage, which would read as a modern uniform.
        mottle = n.new("ShaderNodeTexNoise")
        mottle.inputs["Scale"].default_value = 5.5
        mottle.inputs["Detail"].default_value = 3.0
        mottle.inputs["Roughness"].default_value = 0.55
        n.link(coords, mottle.inputs["Vector"])
        faded = tuple(min(1.0, c * 1.30 + 0.012) for c in cloth[:3]) + (1.0,)
        patches = n.mix(n.math("MULTIPLY", n.ramp(mottle.outputs["Fac"], 0.42, 0.70), 0.75), cloth, faded)
        deep = tuple(c * 0.78 for c in cloth[:3]) + (1.0,)
        patches = n.mix(n.math("MULTIPLY", n.ramp(mottle.outputs["Fac"], 0.40, 0.25), 0.6), patches, deep)
        patches = n.mix(n.math("MULTIPLY", cloth_grain, 0.30), patches, deep)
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
        fabric = n.math("MAXIMUM", fabric, n.math("MULTIPLY", coverage, n.math("SUBTRACT", 1.0, boot)))
        # Turned sleeve hems, and a front placket closed with bone toggles down to the belt.
        ax = n.math("ABSOLUTE", x)
        hems = n.math("MULTIPLY", n.math("MULTIPLY", n.ramp(ax, 0.288, 0.296), n.ramp(ax, 0.316, 0.308)),
                      n.ramp(z, 1.20, 1.25))
        placket = n.math("MULTIPLY", n.math("MULTIPLY", n.ramp(ax, 0.013, 0.009), n.ramp(y, -0.07, -0.09)),
                         n.math("MULTIPLY", n.ramp(z, marks["belt_z"] + 0.02, marks["belt_z"] + 0.03),
                                n.ramp(z, 1.47, 1.45)))
        trim = tuple(c * 0.62 for c in cloth[:3]) + (1.0,)
        base = n.mix(n.math("MULTIPLY", n.math("MAXIMUM", hems, placket), coverage), base, trim)
        spacing = n.math("ABSOLUTE", n.math("SUBTRACT", n.math("FRACT", n.math("MULTIPLY", z, 1 / 0.068)), 0.5))
        toggles = n.math("MULTIPLY", n.math("MULTIPLY", placket, n.ramp(spacing, 0.10, 0.06)),
                         n.ramp(ax, 0.006, 0.004))
        base = n.mix(toggles, base, (0.58, 0.50, 0.34, 1.0))
        # A boiled-leather helmet with a woven band, not a cloth-covered modern shell.
        helmet = n.mix(n.math("MULTIPLY", cloth_grain, 0.45), leather, tuple(c * 0.72 for c in leather[:3]) + (1.0,))
        helmet = n.mix(n.math("MULTIPLY", n.ramp(z, marks["brow_z"] + 0.036, marks["brow_z"] + 0.031),
                              n.ramp(z, marks["brow_z"] + 0.020, marks["brow_z"] + 0.025)), helmet,
                       color(appearance, "pattern"))
        cap = n.ramp(z, marks["brow_z"] + 0.017, marks["brow_z"] + 0.022)
        base = n.mix(cap, base, helmet)
        hide = n.math("MAXIMUM", hide, cap)
        front_vest = n.math("MULTIPLY", n.ramp(y, -0.100, -0.133),
                            n.math("MULTIPLY", n.ramp(z, 1.08, 1.13), n.ramp(z, 1.44, 1.39)))
        base = n.mix(front_vest, base, color(appearance, "pattern_dark"))
        base = n.mix(n.ramp(y, 0.145, 0.17), base, cloth)
    if style == 2:
        gloves = n.ramp(n.math("ABSOLUTE", x), 0.53, 0.56)
        base = n.mix(gloves, base, leather)
        # The scout's top carries no chest strap: her kit rides on the belt and hip.
        return base, fabric, n.math("MAXIMUM", hide, gloves)
    return n.mix(bandolier, base, leather), fabric, hide
