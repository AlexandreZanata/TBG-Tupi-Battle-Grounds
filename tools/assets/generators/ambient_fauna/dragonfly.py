"""Sinaeschnidia, an aeshnid-like Yixian dragonfly (ENV12): body, rig, clips and builder.

Sinaeschnidia cretacea is known from wings and bodies about 7-8 cm long;
the body plan here follows living Aeshnidae (artistic interpretation, see
the fauna REPORT): large compound eyes meeting on top of the head, a short
thorax carrying four independent wings and six legs, a long thin abdomen.
Each wing is one rigid card on its own joint (insect wings carry no
muscles past the hinge); the outline, veins and pterostigma are painted
with an alpha mask. In flight the hind wings lead the fore wings by a
quarter beat, the legs fold forward into the flight basket.
"""

from math import cos, sin, tau

import bpy
from mathutils import Vector

from generators.ambient_fauna_family import SINAESCHNIDIA_PARENTS

from . import assemble, dragonfly_paint, geometry, rig
from .bird import mirrored
from .bird_motion import keys
from .rig import ACROSS, FORWARD, UP, mirror

WINGSPAN_M = 0.12
FPS = 120
FLAP_HZ = 20.0  # living aeshnids beat 25-40 Hz; slowed so the stroke still reads at a 60 Hz display
CRUISE_SPEED_M_S = 3.0
ATLAS_SIZES = (256, 128)

# Body stations along the mid-line: (y, z, radius up, radius across).
BODY = ((-0.0315, 0.0074, 0.0020, 0.0022), (-0.0285, 0.0074, 0.0040, 0.0034), (-0.0230, 0.0071, 0.0050, 0.0040),
        (-0.0170, 0.0069, 0.0046, 0.0037), (-0.0125, 0.0068, 0.0026, 0.0024), (-0.0090, 0.0068, 0.0022, 0.0021),
        (-0.0030, 0.0068, 0.0015, 0.0015), (0.0100, 0.0069, 0.0016, 0.0016), (0.0240, 0.0071, 0.0016, 0.0016),
        (0.0330, 0.0073, 0.0014, 0.0013), (0.0370, 0.0074, 0.0009, 0.0009))
EYE = ((0.0033, -0.0345, 0.0080), (0.0034, 0.0036, 0.0034))
FACE = ((0.0, -0.0375, 0.0062), (0.0024, 0.0016, 0.0022))
# Wings (left): root, tip, and per-station half-chords toward the leading edge and the trailing edge.
WINGS = {
    "fore": ((0.0018, -0.0225, 0.0098), (0.0600, -0.0215, 0.0098), (0.0012, 0.0032, 0.0012), (0.0030, 0.0048, 0.0018)),
    "hind": ((0.0018, -0.0168, 0.0094), (0.0570, -0.0150, 0.0094), (0.0012, 0.0031, 0.0012), (0.0080, 0.0060, 0.0018)),
}
LEG_Y = (-0.0265, -0.0235, -0.0205)


def bones():
    result = {
        "root": (Vector((0.0, 0.0, 0.0)), Vector((0.0, 0.006, 0.0))),
        "thorax": (Vector((0.0, -0.016, 0.0068)), Vector((0.0, -0.028, 0.0072))),
        "head": (Vector((0.0, -0.030, 0.0074)), Vector((0.0, -0.038, 0.0074))),
        "abdomen_01": (Vector((0.0, -0.012, 0.0068)), Vector((0.0, 0.004, 0.0068))),
        "abdomen_02": (Vector((0.0, 0.004, 0.0068)), Vector((0.0, 0.020, 0.0070))),
        "abdomen_03": (Vector((0.0, 0.020, 0.0070)), Vector((0.0, 0.037, 0.0074))),
    }
    for kind, (root, tip, _lead, _trail) in WINGS.items():
        for side, sign in (("l", 1.0), ("r", -1.0)):
            result[f"wing_{kind}_{side}"] = (Vector((sign * root[0], root[1], root[2])),
                                             Vector((sign * tip[0], tip[1], tip[2])))
    for index, y in enumerate(LEG_Y):
        result[f"legs_{index + 1}"] = (Vector((0.0, y, 0.0040)), Vector((0.0, y - 0.0008 * (1 - index), 0.0010)))
    return {name: result[name] for name in SINAESCHNIDIA_PARENTS}


def _body_weights(y):
    """Thorax, then three abdomen joints with soft seams."""
    seams = ((-0.012, "thorax", "abdomen_01"), (0.004, "abdomen_01", "abdomen_02"), (0.020, "abdomen_02", "abdomen_03"))
    for seam, before, after in seams:
        if y < seam - 0.003:
            return [(before, 1.0)]
        if y <= seam + 0.003:
            share = (y - seam + 0.003) / 0.006
            return [(before, 1.0 - share), (after, share)]
    return [("abdomen_03", 1.0)]


def parts(lod):
    body = geometry.Part(smooth=True)
    stations = BODY if lod == 0 else BODY[::2]
    path = [(0.0, y, z) for y, z, _up, _across in stations]
    radii = [(up, across) for _y, _z, up, across in stations]
    geometry.loft(body, path, radii, 6 if lod == 0 else 4, lambda _t, p: _body_weights(p[1]), "body",
                  up=(0.0, 0.0, 1.0))
    eyes = geometry.Part(smooth=True)
    rings, segments = (4, 6) if lod == 0 else (3, 5)
    geometry.ellipsoid(eyes, EYE[0], EYE[1], [("head", 1.0)], "eye", rings=rings, segments=segments)
    result = [body, eyes, mirrored(eyes)]
    if lod == 0:
        face = geometry.Part(smooth=True)
        geometry.ellipsoid(face, FACE[0], FACE[1], [("head", 1.0)], "face", rings=3, segments=5)
        result.append(face)
        legs = geometry.Part(smooth=True)
        for index, y in enumerate(LEG_Y):
            attach = (0.0012, y, 0.0038)
            knee = (0.0050, y - 0.0020 + 0.0015 * index, 0.0050)
            foot = (0.0075, y - 0.0045 + 0.0040 * index, 0.0003)
            geometry.loft(legs, [attach, knee, foot], [0.00045, 0.00035, 0.0], 3,
                          lambda _t, _p, bone=f"legs_{index + 1}": [(bone, 1.0)], "leg")
        result.extend([legs, mirrored(legs)])
    wings = geometry.Part(smooth=False)
    for kind, (root, tip, lead, trail) in WINGS.items():
        root, tip = Vector(root), Vector(tip)
        fractions = (0.0, 0.55, 1.0) if lod == 0 else (0.0, 1.0)
        pick = (0, 1, 2) if lod == 0 else (0, 2)
        spine = [root.lerp(tip, f) for f in fractions]
        # For the left wing `left` (normal x span) points backward: (left, right) = (trailing, leading).
        geometry.slab(wings, spine, [trail[i] for i in pick], [lead[i] for i in pick], (0.0, 0.0, 1.0), 0.0002,
                      lambda _t, _p, bone=f"wing_{kind}_l": [(bone, 1.0)], (f"wing_{kind}", f"wing_{kind}", "edge"))
    result.extend([wings, mirrored(wings)])
    return result


# ---------------------------------------------------------------- clips


def clips():
    def idle(pose, t, _frame):
        yaw, pitch = keys(((0.0, (0.0, 0.0)), (0.2, (0.0, 0.0)), (0.3, (22.0, 4.0)), (0.5, (22.0, 4.0)),
                           (0.62, (-16.0, -3.0)), (0.82, (-16.0, -3.0)), (0.92, (0.0, 0.0)), (1.0, (0.0, 0.0))), t)
        pose.turn("head", UP, yaw)
        pose.turn("head", ACROSS, pitch)
        pump = sin(tau * 3 * t)
        pose.turn("abdomen_01", ACROSS, -0.6 * pump)
        pose.turn("abdomen_02", ACROSS, 0.9 * pump)
        pose.turn("abdomen_03", ACROSS, 0.6 * pump)
        for kind in ("fore", "hind"):
            for side in ("l", "r"):
                pose.turn(f"wing_{kind}_{side}", FORWARD, mirror(side) * -3.0)

    beats = round(FLAP_HZ * 1.0)

    def fly(pose, t, _frame):
        phase = beats * t
        pose.turn("thorax", ACROSS, -4.0 + 1.0 * sin(tau * phase))
        pose.turn("head", UP, 6.0 * sin(tau * t))
        pose.turn("head", ACROSS, 4.0)
        sway = sin(tau * 2 * t)
        for index, name in enumerate(("abdomen_01", "abdomen_02", "abdomen_03")):
            pose.turn(name, ACROSS, -2.0 - 1.5 * sway * (index + 1) / 3)
            pose.turn(name, UP, 1.5 * sin(tau * (2 * t - 0.1 * index)))
        for index in range(3):
            pose.turn(f"legs_{index + 1}", ACROSS, -62.0 + 6.0 * index)
        for kind, lead in (("fore", 0.0), ("hind", 0.25)):
            stroke = tau * (phase + lead)
            elevation = 6.0 + 36.0 * cos(stroke)
            feather = 24.0 * sin(stroke)
            for side in ("l", "r"):
                pose.turn(f"wing_{kind}_{side}", FORWARD, mirror(side) * elevation)
                pose.turn(f"wing_{kind}_{side}", ACROSS, feather)

    return {"Idle": (round(3.0 * FPS), True, idle), "Fly": (round(1.0 * FPS), True, fly)}


def build_sinaeschnidia(recipe, out_dir=None):
    scale = recipe["sections"]["anatomy"]["wingspan_m"] / WINGSPAN_M
    rest = bones()
    rest_scaled = {name: (head * scale, tail * scale) for name, (head, tail) in rest.items()}
    root = bpy.data.objects.new("asset_root", None)
    bpy.context.collection.objects.link(root)
    armature = rig.create(root, rest_scaled, SINAESCHNIDIA_PARENTS, "Sinaeschnidia")
    rig.bake(armature, rest_scaled, clips(), FPS, moving=())
    levels = [assemble.Level(parts(lod), size, dragonfly_paint.layout(), dragonfly_paint.painters(recipe["seed"]),
                             alpha_cutoff=0.5, scale=scale)
              for lod, size in enumerate(ATLAS_SIZES)]
    return assemble.export_levels(armature, levels, out_dir, "Sinaeschnidia")
