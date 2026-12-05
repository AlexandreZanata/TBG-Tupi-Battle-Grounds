"""Procedural hide of the ridden ornithischians, painted on the sculpt and baked by `sculpt.bake`.

Each sculpt vertex carries cover weights from its nearest masses (`paint_cover`):
keratin (beaks, hooves), horn sheath, crest skin and frill in `herb_cover`, and the rim
(crest keel, frill margin), hoof, rugose bone and the base-to-tip share of a horn in
`herb_detail`. One graph then paints natural countershading, soft transverse bands, the
species pattern, scales, the crest with its keratin rim, the frill, horn sheaths that
pale toward worn tips, eyes and gums, healed scars, and a height field for the normal
bake. Colors come from the recipe; everything is object space in meters.
"""

import bpy
import numpy as np

from generators.paleo.shading import _attribute, _eyes, _mouth, _noise, _pattern, _scaled, _voronoi, _wave
from generators.sculpt import sdf
from generators.sculpt.bake import Nodes, color as _color

COLOR_SIZE = 1024
COVER = {"keratin": 0, "horn": 1, "crest": 2, "frill": 3}
DETAIL = ("rim", "hoof", "boss")


def _horn_share(prim, points):
    a, b = np.asarray(prim.a), np.asarray(prim.b)
    axis = b - a
    t = np.clip(((points - a) @ axis) / max(float(axis @ axis), 1e-12), 0.0, 1.0)
    first, last = prim.tags["horn"]
    return first + (last - first) * t


def paint_cover(mesh, prims, sharpness):
    """Write `herb_cover` (keratin, horn, crest, frill) and `herb_detail` (rim, hoof, boss, horn share)."""
    count = len(mesh.vertices)
    points = np.empty(count * 3)
    mesh.vertices.foreach_get("co", points)
    points = points.reshape(-1, 3)
    unions = [prim for prim in prims if not prim.subtract]
    distances = [sdf.distance(prim, points).astype(np.float32) for prim in unions]
    nearest = np.min(distances, axis=0)
    cover, detail = np.zeros((count, 4)), np.zeros((count, 4))
    total, horn_weight = np.zeros(count), np.zeros(count)
    for prim, distance in zip(unions, distances):
        weight = np.exp(-(distance - nearest) / sharpness)
        total += weight
        index = COVER.get(prim.tags.get("cover"))
        if index is not None:
            cover[:, index] += weight
        if prim.tags.get("cover") == "boss":
            detail[:, 2] += weight
        for slot, name in enumerate(DETAIL[:2]):
            if prim.tags.get(name):
                detail[:, slot] += weight
        if "horn" in prim.tags:
            detail[:, 3] += weight * _horn_share(prim, points)
            horn_weight += weight
    cover /= total[:, None]
    detail[:, :3] /= total[:, None]
    detail[:, 3] = np.divide(detail[:, 3], horn_weight, out=np.zeros(count), where=horn_weight > 1e-9)
    for name, values in (("herb_cover", cover), ("herb_detail", detail)):
        layer = mesh.color_attributes.new(name, "FLOAT_COLOR", "POINT")
        layer.data.foreach_set("color", values.astype(np.float32).ravel())


def _bands(n, unit):
    """Soft transverse bands that break up on the flanks and fade under the belly."""
    waves = _wave(n, unit, 6.0, 2.6, "Y", 3.0)
    breakup = _noise(n, unit, 6.0, 3.0)
    return n.math("MULTIPLY", n.ramp(waves, 0.66, 0.92), n.ramp(breakup.outputs["Fac"], 0.30, 0.55))


def skin_material(appearance, landmarks, spec, seed):
    """The baked hide graph for one form."""
    material = bpy.data.materials.new(f"{spec['label']} sculpt hide")
    material.use_nodes = True
    n = Nodes(material)
    shader = n.nodes["Principled BSDF"]
    coords = n.new("ShaderNodeTexCoord").outputs["Object"]
    split = n.new("ShaderNodeSeparateXYZ")
    n.link(coords, split.inputs[0])
    _, y, z = split.outputs
    normal = n.new("ShaderNodeSeparateXYZ")
    n.link(n.new("ShaderNodeNewGeometry").outputs["Normal"], normal.inputs[0])
    nx, ny, nz = normal.outputs
    keratin, horn, crest, frill = _attribute(n, "herb_cover")[:4]
    rim, hoof, boss, horn_share = _attribute(n, "herb_detail")[:4]
    length = landmarks["length"]
    shift = (seed % 997) * 0.017
    unit = _scaled(n, coords, 1.0 / length, (shift, shift * 0.61, shift * 0.37))
    fine = _scaled(n, coords, 1.0, (shift, shift * 0.6, shift * 0.3))

    # Natural countershading: darker back, warm flanks, pale belly.
    dorsal = n.ramp(nz, -0.30, 0.60)
    # A lowered head faces its snout down: keep the belly tone off the face so it reads
    # in the body's colors, not as pale underside.
    skull_y = landmarks["skull_base"][1]
    face = n.ramp(y, skull_y + 0.15, skull_y - 0.10)
    belly = n.math("MULTIPLY", n.ramp(nz, -0.20, -0.78), n.math("MULTIPLY_ADD", face, -0.75, 1.0))
    base = n.mix(dorsal, _color(appearance, "flank"), _color(appearance, "dorsal"))
    blotch = _noise(n, unit, 13.0, 5.0)
    base = n.mix(n.math("MULTIPLY", n.ramp(blotch.outputs["Fac"], 0.42, 0.76), 0.30), base,
                 _color(appearance, "dorsal"))
    flank_glow = n.math("MULTIPLY", n.ramp(nz, 0.55, 0.05), n.ramp(nz, -0.55, -0.05))
    base = n.mix(n.math("MULTIPLY", flank_glow, 0.15), base, _color(appearance, "accent"))
    base = n.mix(belly, base, _color(appearance, "belly"))
    above_belly = n.ramp(nz, -0.40, 0.25)
    bands = n.math("MULTIPLY", _bands(n, unit), n.math("MULTIPLY", appearance["band_strength"],
                                                                    above_belly))
    base = n.mix(bands, base, _color(appearance, "pattern"))
    marks = n.math("MULTIPLY", _pattern(n, unit, spec["pattern"]),
                   n.math("MULTIPLY", appearance["pattern_strength"], above_belly))
    base = n.mix(marks, base, _color(appearance, "pattern"))

    # Crest skin: the head's color with lengthwise streaks; the keel darkens to keratin.
    streaks = _wave(n, _scaled(n, coords, 1.0 / length), 90.0, 3.0, "X", 2.0)
    crest_skin = n.mix(0.35, base, _color(appearance, "accent"))
    crest_skin = n.mix(n.math("MULTIPLY", n.ramp(streaks, 0.4, 0.9), 0.25), crest_skin, _color(appearance, "pattern"))
    crest_skin = n.mix(n.math("MULTIPLY", n.ramp(rim, 0.25, 0.65), appearance["rim_strength"]), crest_skin,
                       _color(appearance, "keratin"))
    base = n.mix(crest, base, crest_skin)

    # Frill: radiating vascular grooves, pale spots and a darker margin band.
    spots = _voronoi(n, _scaled(n, coords, 1.0 / length), 34.0)
    frill_skin = n.mix(0.30, base, _color(appearance, "accent"))
    frill_skin = n.mix(n.math("MULTIPLY", n.ramp(spots.outputs["Distance"], 0.20, 0.08), 0.45), frill_skin,
                       _color(appearance, "belly"))
    frill_skin = n.mix(n.math("MULTIPLY", n.ramp(rim, 0.15, 0.55), appearance["rim_strength"]), frill_skin,
                       _color(appearance, "pattern"))
    base = n.mix(frill, base, frill_skin)

    # Scales: millimeter cells with darker grooves and a tonal jitter per scale.
    scale_mm = appearance["scale_size_mm"]
    edge = _voronoi(n, fine, 1000.0 / scale_mm, "DISTANCE_TO_EDGE", 0.8)
    tint = _voronoi(n, fine, 1000.0 / scale_mm, "F1", 0.8)
    groove = n.ramp(edge.outputs["Distance"], 0.0, 0.12)
    jitter = n.math("MULTIPLY_ADD", tint.outputs["Distance"], 0.08, 0.96)
    # Light grooves: at 1024 px the cells are near texel size, so the normal map carries them.
    scaled = n.mix(n.math("MULTIPLY", n.math("SUBTRACT", 1.0, groove), 0.15), base, (0.03, 0.03, 0.025, 1.0))
    shade = n.new("ShaderNodeMix")
    shade.data_type = "RGBA"
    shade.blend_type = "MULTIPLY"
    shade.inputs[0].default_value = 1.0
    n.link(scaled, shade.inputs[6])
    value = n.new("ShaderNodeCombineColor")
    for socket in value.inputs[:3]:
        n.link(jitter, socket)
    n.link(value.outputs[0], shade.inputs[7])
    color = shade.outputs[2]

    # Rugose bone: horn bases, epoccipitals and cheek points.
    rugose = _noise(n, fine, 1000.0 / (scale_mm * 0.7), 6.0)
    bone = n.mix(0.5, _color(appearance, "belly"), _color(appearance, "keratin_tip"))
    bone = n.mix(n.math("MULTIPLY", n.ramp(rugose.outputs["Fac"], 0.4, 0.7), 0.40), bone, _color(appearance, "keratin"))
    color = n.mix(boss, color, bone)

    # Horn sheaths: dark keratin at the base paling to the tip, with long striations.
    striae = _noise(n, _scaled(n, coords, 1.0), 1000.0 / (scale_mm * 0.5), 2.0)
    sheath = n.mix(n.ramp(horn_share, 0.15, 0.95), _color(appearance, "keratin"), _color(appearance, "keratin_tip"))
    sheath = n.mix(n.math("MULTIPLY", n.ramp(striae.outputs["Fac"], 0.35, 0.7), 0.30), sheath,
                   _color(appearance, "keratin"))
    color = n.mix(horn, color, sheath)

    # Beak and hooves: dark keratin with fine streaks and a paler worn edge.
    beak = n.mix(n.math("MULTIPLY", n.ramp(striae.outputs["Fac"], 0.30, 0.75), 0.45), _color(appearance, "keratin"),
                 _color(appearance, "keratin_tip"))
    color = n.mix(n.math("MAXIMUM", keratin, hoof), color, beak)

    if spec.get("scars"):
        scar_lines = _wave(n, _scaled(n, coords, 1.0 / length), 38.0, 14.0, "X", 2.0)
        scar_zone = n.ramp(_noise(n, unit, 5.0, 2.0).outputs["Fac"], 0.60, 0.70)
        scars = n.math("MULTIPLY", n.math("MULTIPLY", n.ramp(scar_lines, 0.93, 0.99), scar_zone),
                       appearance["scar_strength"])
        color = n.mix(scars, color, (0.42, 0.33, 0.28, 1.0))
    else:
        scars = n.math("MULTIPLY", 0.0, 0.0)

    eyes = _eyes(n, coords, landmarks, False)
    gums, _ = _mouth(n, y, z, nx, ny, landmarks)
    color = n.mix(n.math("MULTIPLY", eyes["socket"], 0.35), color, (0.035, 0.03, 0.025, 1.0))
    color = n.mix(gums, color, (0.24, 0.07, 0.06, 1.0))
    color = n.mix(eyes["eye"], color, _color(appearance, "eye"))
    color = n.mix(n.math("MULTIPLY", eyes["rim"], 0.7), color, (0.03, 0.02, 0.01, 1.0))
    color = n.mix(eyes["pupil"], color, (0.006, 0.006, 0.005, 1.0))
    color = n.mix(eyes["glint"], color, (0.92, 0.90, 0.85, 1.0))
    n.link(color, shader.inputs["Base Color"])

    skin_height = n.math("POWER", groove, 0.6)
    keratin_height = n.math("MULTIPLY", striae.outputs["Fac"], 0.7)
    height = n.mix(n.math("MAXIMUM", horn, n.math("MAXIMUM", keratin, hoof)), skin_height, keratin_height)
    height = n.mix(n.math("MULTIPLY", crest, 0.5), height, n.math("MULTIPLY", streaks, 0.5))
    height = n.mix(boss, height, rugose.outputs["Fac"])
    height = n.math("ADD", height, n.math("MULTIPLY", scars, 0.6))
    height = n.math("MULTIPLY", height, n.math("SUBTRACT", 1.0, eyes["eye"]))
    bump = n.new("ShaderNodeBump")
    bump.inputs["Strength"].default_value = appearance["scale_relief"] * 0.6
    bump.inputs["Distance"].default_value = scale_mm * 0.00035
    n.link(height, bump.inputs["Height"])
    n.link(bump.outputs["Normal"], shader.inputs["Normal"])

    rough = n.math("MULTIPLY_ADD", groove, -0.10, 0.66)
    rough = n.math("MULTIPLY_ADD", n.math("MAXIMUM", horn, n.math("MAXIMUM", keratin, hoof)), -0.12, rough)
    rough = n.math("MULTIPLY_ADD", boss, 0.08, rough)
    rough = n.math("MULTIPLY_ADD", gums, -0.30, rough)
    rough = n.math("MULTIPLY_ADD", eyes["eye"], -0.80, rough, clamp=True)
    n.link(rough, shader.inputs["Roughness"])
    shader.inputs["Metallic"].default_value = 0.0
    return material
