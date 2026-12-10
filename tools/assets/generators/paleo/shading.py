"""Procedural Prehistoric Wildlife hide on the sculpt, baked to textures by `sculpt.bake`.

Each sculpt vertex carries cover weights painted from its nearest masses
(`paint_cover`): feather, keratin (beaks, claws), shell and scute (osteoderms,
frond blades, feature scales), plus vane, plastron and claw details. One graph
then paints countershading, the species pattern, scales or plumage, horn,
shell plates, eyes, gums and teeth, and a height field for the normal bake.
Colors come from the recipe palette; everything is object space in meters.
"""

import bpy
import numpy as np

from generators.sculpt import sdf
from generators.sculpt.bake import Nodes, color as _color, linear as _linear

COLOR_SIZE = 1024
COVER = {"feather": 0, "keratin": 1, "shell": 2, "scute": 3}
DETAIL = ("vane", "plastron", "claw")


def paint_cover(mesh, prims, sharpness):
    """Write `paleo_cover` (feather, keratin, shell, scute) and `paleo_detail` (vane, plastron, claw)."""
    count = len(mesh.vertices)
    points = np.empty(count * 3)
    mesh.vertices.foreach_get("co", points)
    points = points.reshape(-1, 3)
    unions = [prim for prim in prims if not prim.subtract]
    nearest = np.full(count, np.inf)
    distances = []
    for prim in unions:
        distance = sdf.distance(prim, points).astype(np.float32)
        distances.append(distance)
        np.minimum(nearest, distance, out=nearest)
    cover = np.zeros((count, 4))
    detail = np.zeros((count, 4))
    total = np.zeros(count)
    for prim, distance in zip(unions, distances):
        weight = np.exp(-(distance - nearest) / sharpness)
        total += weight
        index = COVER.get(prim.tags.get("cover"))
        if index is not None:
            cover[:, index] += weight
        for slot, name in enumerate(DETAIL):
            if prim.tags.get(name):
                detail[:, slot] += weight
    cover /= total[:, None]
    detail /= total[:, None]
    for name, values in (("paleo_cover", cover), ("paleo_detail", detail)):
        layer = mesh.color_attributes.new(name, "FLOAT_COLOR", "POINT")
        layer.data.foreach_set("color", values.astype(np.float32).ravel())


def _attribute(n, name):
    node = n.new("ShaderNodeAttribute")
    node.attribute_name = name
    split = n.new("ShaderNodeSeparateColor")
    n.link(node.outputs["Color"], split.inputs["Color"])
    return (*split.outputs, node.outputs["Alpha"])


def _scaled(n, coords, factor, offset=(0.0, 0.0, 0.0)):
    vector = n.new("ShaderNodeVectorMath", _operation="MULTIPLY_ADD")
    n.link(coords, vector.inputs[0])
    vector.inputs[1].default_value = (factor, factor, factor)
    vector.inputs[2].default_value = offset
    return vector.outputs[0]


def _wave(n, vector, scale, distortion, direction="Y", detail=2.0):
    wave = n.new("ShaderNodeTexWave", _wave_type="BANDS", _bands_direction=direction)
    wave.inputs["Scale"].default_value = scale
    wave.inputs["Distortion"].default_value = distortion
    wave.inputs["Detail"].default_value = detail
    n.link(vector, wave.inputs["Vector"])
    return wave.outputs["Fac"]


def _noise(n, vector, scale, detail=4.0):
    noise = n.new("ShaderNodeTexNoise")
    noise.inputs["Scale"].default_value = scale
    noise.inputs["Detail"].default_value = detail
    n.link(vector, noise.inputs["Vector"])
    return noise


def _voronoi(n, vector, scale, feature="F1", randomness=1.0):
    cells = n.new("ShaderNodeTexVoronoi", _feature=feature, _voronoi_dimensions="3D")
    cells.inputs["Scale"].default_value = scale
    cells.inputs["Randomness"].default_value = randomness
    n.link(vector, cells.inputs["Vector"])
    return cells


def _pattern(n, unit, style):
    """Species markings on a size-normalized vector (one unit ~ the animal's length)."""
    warp = _noise(n, unit, 3.0, 3.0)
    bent = n.new("ShaderNodeVectorMath", _operation="MULTIPLY_ADD")
    n.link(warp.outputs["Color"], bent.inputs[0])
    bent.inputs[1].default_value = (0.08, 0.08, 0.08)
    n.link(unit, bent.inputs[2])
    vector = bent.outputs[0]
    if style == "dapple":
        spots = _voronoi(n, vector, 26.0)
        return n.math("MULTIPLY", n.ramp(spots.outputs["Distance"], 0.32, 0.18), n.ramp(warp.outputs["Fac"], 0.38, 0.6))
    if style == "mottle":
        blotch = _noise(n, vector, 9.0, 6.0)
        return n.ramp(blotch.outputs["Fac"], 0.52, 0.68)
    if style == "barred":
        return n.ramp(_wave(n, vector, 22.0, 3.0), 0.60, 0.80)
    if style == "bands":
        return n.math("MULTIPLY", n.ramp(_wave(n, vector, 9.0, 4.0), 0.55, 0.80), n.ramp(warp.outputs["Fac"], 0.3, 0.55))
    # Stripes: thin vertical flank stripes broken by noise.
    return n.math("MULTIPLY", n.ramp(_wave(n, vector, 16.0, 6.0), 0.66, 0.86), n.ramp(warp.outputs["Fac"], 0.32, 0.52))


def _distance_to(n, coords, point):
    delta = n.new("ShaderNodeVectorMath", _operation="DISTANCE")
    n.link(coords, delta.inputs[0])
    delta.inputs[1].default_value = tuple(float(v) for v in point)
    return delta.outputs["Value"]


def _eyes(n, coords, landmarks, slit):
    """Eyeball, iris rim, round or slit pupil, catchlight and the shaded socket around it."""
    radius = landmarks["eye_radius"]
    masks = {"eye": None, "rim": None, "pupil": None, "glint": None, "socket": None}
    for center, pupil_center in landmarks["eyes"]:
        distance = _distance_to(n, coords, center)
        eye = n.ramp(distance, radius * 1.05, radius * 0.92)
        socket = n.math("MULTIPLY", n.ramp(distance, radius * 2.0, radius * 1.1), n.math("SUBTRACT", 1.0, eye))
        offset = n.new("ShaderNodeVectorMath", _operation="SUBTRACT")
        n.link(coords, offset.inputs[0])
        offset.inputs[1].default_value = tuple(float(v) for v in pupil_center)
        parts = n.new("ShaderNodeSeparateXYZ")
        n.link(offset.outputs[0], parts.inputs[0])
        spread = n.math("ADD", n.math("POWER", parts.outputs[1], 2.0), n.math("POWER", parts.outputs[2], 2.0))
        rim = n.math("MULTIPLY", n.ramp(spread, (radius * 0.55) ** 2, (radius * 0.85) ** 2), eye)
        squeeze = 0.10 if slit else 1.0
        pupil_size = 0.22 if slit else 0.34
        iris = n.math("ADD", n.math("POWER", parts.outputs[1], 2.0),
                      n.math("MULTIPLY", n.math("POWER", parts.outputs[2], 2.0), squeeze))
        pupil = n.math("MULTIPLY", n.ramp(iris, (radius * pupil_size) ** 2, (radius * pupil_size * 0.6) ** 2), eye)
        glint_at = (pupil_center[0], pupil_center[1] - radius * 0.22, pupil_center[2] + radius * 0.28)
        glint = n.math("MULTIPLY", n.ramp(_distance_to(n, coords, glint_at), radius * 0.24, radius * 0.08), eye)
        for name, value in (("eye", eye), ("rim", rim), ("pupil", pupil), ("glint", glint), ("socket", socket)):
            masks[name] = value if masks[name] is None else n.math("MAXIMUM", masks[name], value)
    return masks


def _mouth(n, y, z, nx, ny, landmarks):
    """Gums inside the lip cut and, for predators, an ivory tooth row just below the upper lip."""
    low, high = landmarks["mouth_z"]
    depth = landmarks["head_depth"]
    corner_y, tip_y = landmarks["mouth_corner_y"], landmarks["snout"][1]
    along = n.math("MULTIPLY", n.ramp(y, corner_y + depth * 0.15, corner_y), n.ramp(y, tip_y - depth * 0.05,
                                                                                    tip_y + depth * 0.12))
    line = n.math("ADD", low, n.math("MULTIPLY", n.ramp(y, tip_y, corner_y), high - low))
    gap = n.math("SUBTRACT", z, line)
    inside = n.math("MULTIPLY", n.ramp(gap, -depth * 0.10, -depth * 0.04),
                    n.ramp(gap, depth * 0.10, depth * 0.04))
    facing = n.ramp(n.math("ABSOLUTE", nx), 0.75, 0.5)
    gums = n.math("MULTIPLY", n.math("MULTIPLY", inside, along), facing)
    teeth_band = n.math("MULTIPLY", n.ramp(gap, -depth * 0.13, -depth * 0.07), n.ramp(gap, -depth * 0.01,
                                                                                       -depth * 0.05))
    teeth = n.math("MULTIPLY", n.math("MULTIPLY", teeth_band, along), n.ramp(n.math("ABSOLUTE", nx), 0.35, 0.7))
    del ny
    return gums, teeth


def _lab(spec, layer, n, ctx, value):
    """Creature Lab hide layer (`generators.creature_lab.hide`); no production spec carries a `hide`."""
    hide = spec.get("hide")
    return value if hide is None else hide.layer(layer, n, ctx, value)


def skin_material(appearance, landmarks, spec, seed):
    """The baked hide graph for one species."""
    material = bpy.data.materials.new(f"{spec['label']} sculpt hide")
    material.use_nodes = True
    n = Nodes(material)
    shader = n.nodes["Principled BSDF"]
    coords = n.new("ShaderNodeTexCoord").outputs["Object"]
    split = n.new("ShaderNodeSeparateXYZ")
    n.link(coords, split.inputs[0])
    x, y, z = split.outputs
    normal = n.new("ShaderNodeSeparateXYZ")
    n.link(n.new("ShaderNodeNewGeometry").outputs["Normal"], normal.inputs[0])
    nx, ny, nz = normal.outputs
    feather, keratin, shell, scute = _attribute(n, "paleo_cover")
    vane, plastron, claw, _ = _attribute(n, "paleo_detail")
    length = landmarks["length"]
    shift = (seed % 997) * 0.017
    unit = _scaled(n, coords, 1.0 / length, (shift, shift * 0.61, shift * 0.37))

    dorsal = n.ramp(nz, -0.10, 0.70)
    belly = n.ramp(nz, -0.25, -0.80)
    base = n.mix(dorsal, _color(appearance, "flank"), _color(appearance, "dorsal"))
    blotch = _noise(n, unit, 14.0, 5.0)
    base = n.mix(n.math("MULTIPLY", n.ramp(blotch.outputs["Fac"], 0.40, 0.75), 0.35), base,
                 _color(appearance, "dorsal"))
    base = n.mix(belly, base, _color(appearance, "belly"))
    ctx = {"appearance": appearance, "landmarks": landmarks, "spec": spec, "coords": coords, "unit": unit,
           "xyz": (x, y, z), "normal": (nx, ny, nz), "cover": (feather, keratin, shell, scute),
           "detail": (vane, plastron, claw), "length": length, "shift": shift, "base": base}
    pattern = _lab(spec, "pattern", n, ctx, None)
    marks = n.math("MULTIPLY", _pattern(n, unit, spec["pattern"]) if pattern is None else pattern,
                   n.math("MULTIPLY", appearance["pattern_strength"], n.ramp(nz, -0.35, 0.30)))
    base = n.mix(marks, base, _color(appearance, "pattern"))
    ctx["base"] = base

    # Scales: cells sized in millimeters, darker grooves and a tonal jitter per scale.
    scale_mm = appearance["scale_size_mm"]
    offset = _scaled(n, coords, 1.0, (shift, shift * 0.6, shift * 0.3))
    edge = _voronoi(n, offset, 1000.0 / scale_mm, "DISTANCE_TO_EDGE", 0.8)
    tint = _voronoi(n, offset, 1000.0 / scale_mm, "F1", 0.8)
    groove = n.ramp(edge.outputs["Distance"], 0.0, 0.12)
    jitter = n.math("MULTIPLY_ADD", tint.outputs["Distance"], 0.14, 0.92)
    scaled = n.mix(n.math("MULTIPLY", n.math("SUBTRACT", 1.0, groove), 0.30), base, (0.03, 0.03, 0.025, 1.0))
    shade = n.new("ShaderNodeMix")
    shade.data_type = "RGBA"
    shade.blend_type = "MULTIPLY"
    shade.inputs[0].default_value = 1.0
    n.link(scaled, shade.inputs[6])
    value = n.new("ShaderNodeCombineColor")
    for socket in value.inputs[:3]:
        n.link(jitter, socket)
    n.link(value.outputs[0], shade.inputs[7])
    color = _lab(spec, "skin", n, ctx, shade.outputs[2])

    # Plumage: fine filaments along the body, barred vanes tipped with the accent color.
    filaments = _wave(n, _scaled(n, coords, 1.0), 1000.0 / (scale_mm * 1.6), 9.0, "Y", 4.0)
    plume = n.mix(n.math("MULTIPLY", n.ramp(filaments, 0.3, 0.9), 0.22), base, _color(appearance, "pattern"))
    bars = n.ramp(_wave(n, unit, 34.0, 1.2, "Y"), 0.55, 0.75)
    plume = n.mix(n.math("MULTIPLY", n.math("MULTIPLY", vane, bars), 0.8), plume, _color(appearance, "pattern"))
    plume = n.mix(n.math("MULTIPLY", vane, n.ramp(nz, 0.2, -0.6)), plume, _color(appearance, "accent"))
    color = n.mix(feather, color, plume)

    # Shell plates with seams and growth rings; a pale plastron.
    plates = _voronoi(n, _scaled(n, coords, 1.0 / length), 6.0, "DISTANCE_TO_EDGE", 0.35)
    rings = _voronoi(n, _scaled(n, coords, 1.0 / length), 6.0, "F1", 0.35)
    growth = n.math("SINE", n.math("MULTIPLY", rings.outputs["Distance"], 160.0))
    seam = n.ramp(plates.outputs["Distance"], 0.0, 0.03)
    carapace = n.mix(n.math("MULTIPLY", n.math("SUBTRACT", 1.0, seam), 0.7), base, _color(appearance, "belly"))
    carapace = n.mix(n.math("MULTIPLY_ADD", growth, 0.06, 0.06), carapace, _color(appearance, "pattern"))
    carapace = n.mix(plastron, carapace, _color(appearance, "belly"))
    color = n.mix(shell, color, _lab(spec, "shell", n, ctx, carapace))

    # Osteoderms and feature scales: pale, rugose bone under thin horn.
    rugose = _noise(n, _scaled(n, coords, 1.0), 1000.0 / (scale_mm * 0.8), 6.0)
    bone = n.mix(0.45, _color(appearance, "flank"), _color(appearance, "belly"))
    bone = n.mix(n.math("MULTIPLY", n.ramp(rugose.outputs["Fac"], 0.4, 0.7), 0.35), bone,
                 _color(appearance, "pattern"))
    color = n.mix(scute, color, bone)

    # Horn: beaks and claws, dark with fine streaks.
    streak = _noise(n, _scaled(n, coords, 1.0), 1000.0 / (scale_mm * 0.6), 2.0)
    horn = tuple(_linear(v) for v in (0.20, 0.17, 0.13)) + (1.0,)
    horn_tip = tuple(_linear(v) for v in (0.42, 0.36, 0.28)) + (1.0,)
    horn = n.mix(n.ramp(streak.outputs["Fac"], 0.35, 0.7), horn, horn_tip)
    color = n.mix(n.math("MAXIMUM", keratin, claw), color, horn)

    if spec.get("scars"):
        scar_lines = _wave(n, _scaled(n, coords, 1.0 / length), 40.0, 14.0, "X", 2.0)
        scar_zone = n.ramp(_noise(n, unit, 5.0, 2.0).outputs["Fac"], 0.62, 0.70)
        scars = n.math("MULTIPLY", n.ramp(scar_lines, 0.94, 0.99), scar_zone)
        color = n.mix(n.math("MULTIPLY", scars, 0.75), color, tuple(_linear(v) for v in (0.70, 0.58, 0.50)) + (1.0,))

    color = _lab(spec, "overlay", n, ctx, color)
    eyes = _eyes(n, coords, landmarks, spec["pupil"] == "slit")
    gums, teeth = _lab(spec, "mouth", n, ctx, _mouth(n, y, z, nx, ny, landmarks))
    ctx["eyes"] = eyes
    color = n.mix(n.math("MULTIPLY", eyes["socket"], 0.35), color, (0.035, 0.03, 0.025, 1.0))
    color = n.mix(gums, color, tuple(_linear(v) for v in (0.52, 0.24, 0.22)) + (1.0,))
    if spec["pupil"] == "slit":
        color = n.mix(teeth, color, tuple(_linear(v) for v in (0.88, 0.82, 0.66)) + (1.0,))
    iris = _color(appearance, "accent")
    color = n.mix(eyes["eye"], color, iris)
    color = n.mix(n.math("MULTIPLY", eyes["rim"], 0.7), color, (0.03, 0.02, 0.01, 1.0))
    color = n.mix(eyes["pupil"], color, (0.006, 0.006, 0.005, 1.0))
    color = n.mix(eyes["glint"], color, (0.92, 0.90, 0.85, 1.0))
    n.link(color, shader.inputs["Base Color"])

    skin_height = _lab(spec, "skin_height", n, ctx, n.math("POWER", groove, 0.6))
    feather_height = n.math("MULTIPLY", filaments, 0.6)
    shell_height = _lab(spec, "shell_height", n, ctx, n.math("ADD", seam, n.math("MULTIPLY", growth, 0.08)))
    height = n.mix(feather, skin_height, feather_height)
    height = n.mix(shell, height, shell_height)
    height = n.mix(n.math("MAXIMUM", scute, keratin), height, rugose.outputs["Fac"])
    height = _lab(spec, "height", n, ctx, height)
    height = n.math("MULTIPLY", height, n.math("SUBTRACT", 1.0, eyes["eye"]))
    bump = n.new("ShaderNodeBump")
    bump.inputs["Strength"].default_value = appearance["scale_relief"] * 0.6
    bump.inputs["Distance"].default_value = scale_mm * 0.00035
    n.link(height, bump.inputs["Height"])
    n.link(bump.outputs["Normal"], shader.inputs["Normal"])

    rough = n.math("MULTIPLY_ADD", groove, -0.10, 0.64)
    rough = n.math("MULTIPLY_ADD", feather, 0.10, rough)
    rough = n.math("MULTIPLY_ADD", n.math("MAXIMUM", keratin, claw), -0.24, rough)
    rough = n.math("MULTIPLY_ADD", shell, -0.14, rough)
    rough = n.math("MULTIPLY_ADD", gums, -0.30, rough)
    rough = n.math("MULTIPLY_ADD", eyes["eye"], -0.80, rough, clamp=True)
    n.link(_lab(spec, "roughness", n, ctx, rough), shader.inputs["Roughness"])
    shader.inputs["Metallic"].default_value = 0.0
    return material
