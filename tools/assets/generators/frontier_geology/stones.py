"""Procedural sculpt materials of the biome rocks, baked to base colour, normal and ORM.

Object-space node graphs (Blender +Z up): sandstone with cross-bedded strata, desert
varnish streaks and dusty treads; columnar basalt with rust stains and ash-dusted tops;
frost-shattered granite with lichen, glaze ice and settled snow; vesicular cinder with
oxidised rinds and ash. Recipes author sRGB colours; `color` converts to linear.
"""

from generators.forest_kit.materials import _finish, _noise, _setup
from generators.sculpt.bake import color


def _scaled(n, coords, scale):
    node = n.new("ShaderNodeVectorMath", _operation="MULTIPLY")
    n.link(coords, node.inputs[0])
    node.inputs[1].default_value = scale
    return node.outputs[0]


def _cracks(n, coords, size, scale, width, distance=False):
    """Sparse, irregular joint cracks: Voronoi cell edges over noise-warped coordinates."""
    warp = n.new("ShaderNodeVectorMath", _operation="ADD")
    n.link(coords, warp.inputs[0])
    wobble = n.new("ShaderNodeTexNoise")
    wobble.inputs["Scale"].default_value = 1.6 / size * 2.0
    wobble.inputs["Detail"].default_value = 3.0
    n.link(coords, wobble.inputs["Vector"])
    offset = n.new("ShaderNodeVectorMath", _operation="SCALE")
    n.link(wobble.outputs["Color"], offset.inputs[0])
    offset.inputs["Scale"].default_value = 0.35 * size
    n.link(offset.outputs[0], warp.inputs[1])
    cells = n.new("ShaderNodeTexVoronoi", _feature="DISTANCE_TO_EDGE", _voronoi_dimensions="3D")
    cells.inputs["Scale"].default_value = scale
    n.link(warp.outputs[0], cells.inputs["Vector"])
    crack = n.math("SUBTRACT", 1.0, n.ramp(cells.outputs["Distance"], 0.0, width))
    return (cells, crack) if distance else crack


def _shade(rgb, factor):
    return tuple(min(1.0, v * factor) for v in rgb[:3]) + (1.0,)


def sandstone(params, landmarks):
    material, n, coords, (x, y, z), (nx, ny, nz) = _setup("Seamless sandstone")
    size = params["size_m"]
    bands = n.new("ShaderNodeTexWave", _wave_type="BANDS", _bands_direction="Z")
    bands.inputs["Scale"].default_value = 3.2 / size * 3.0
    bands.inputs["Distortion"].default_value = 3.0
    bands.inputs["Detail"].default_value = 3.0
    n.link(coords, bands.inputs["Vector"])
    fine = n.new("ShaderNodeTexWave", _wave_type="BANDS", _bands_direction="Z")
    fine.inputs["Scale"].default_value = 22.0 / size * 3.0
    fine.inputs["Distortion"].default_value = 6.0
    n.link(coords, fine.inputs["Vector"])
    base = color(params, "stone")
    cream = _shade(base, 1.35)
    rust = (base[0] * 1.08, base[1] * 0.72, base[2] * 0.6, 1.0)
    tone = n.mix(n.ramp(bands.outputs["Fac"], 0.2, 0.55), rust, base)
    tone = n.mix(n.ramp(bands.outputs["Fac"], 0.65, 0.9), tone, cream)
    tone = n.mix(n.math("MULTIPLY", n.ramp(fine.outputs["Fac"], 0.4, 0.9), 0.25), tone, _shade(base, 0.8))
    grain = _noise(n, coords, 40.0 / size * 3.0, 5.0)
    tone = n.mix(n.math("MULTIPLY", n.ramp(grain, 0.3, 0.8), 0.3), tone, _shade(base, 1.15))
    # Desert varnish: dark streaks hanging down the cliffs from the rims.
    streak = _noise(n, _scaled(n, coords, (9.0 / size * 3.0, 9.0 / size * 3.0, 0.5 / size * 3.0)), 1.0, 4.0)
    cliff = n.math("SUBTRACT", 1.0, n.ramp(nz, 0.35, 0.8))
    varnish = n.math("MULTIPLY", n.ramp(streak, 0.55, 0.75), cliff)
    tone = n.mix(n.math("MULTIPLY", varnish, 0.75), tone, (0.09, 0.05, 0.03, 1.0))
    joints = n.new("ShaderNodeTexVoronoi", _feature="DISTANCE_TO_EDGE", _voronoi_dimensions="3D")
    joints.inputs["Scale"].default_value = 1.4 / size * 3.0
    n.link(_scaled(n, coords, (1.0, 1.0, 0.35)), joints.inputs["Vector"])
    crack = n.ramp(joints.outputs["Distance"], 0.0, 0.03)
    crack = n.math("SUBTRACT", 1.0, crack)
    tone = n.mix(n.math("MULTIPLY", crack, 0.7), tone, (0.05, 0.03, 0.02, 1.0))
    # Wind-blown sand settles on every tread and ledge.
    dust = n.math("MULTIPLY", n.ramp(nz, 0.55, 0.85), params["cover"])
    tone = n.mix(dust, tone, _shade(base, 1.25))
    height = n.math("ADD", n.math("MULTIPLY", bands.outputs["Fac"], 0.5), n.math("MULTIPLY", grain, 0.35))
    height = n.math("SUBTRACT", height, n.math("MULTIPLY", crack, 0.9))
    rough = n.math("MULTIPLY_ADD", varnish, -0.15, 0.9)
    return _finish(n, material, tone, height, rough, 1.0)


def basalt(params, landmarks):
    material, n, coords, (x, y, z), (nx, ny, nz) = _setup("Seamless basalt")
    size = params["size_m"]
    base = color(params, "stone")
    fractures = n.new("ShaderNodeTexWave", _wave_type="BANDS", _bands_direction="Z")
    fractures.inputs["Scale"].default_value = 14.0 / size * 4.0
    fractures.inputs["Distortion"].default_value = 4.0
    n.link(coords, fractures.inputs["Vector"])
    chip = n.ramp(fractures.outputs["Fac"], 0.88, 0.98)
    grain = _noise(n, coords, 60.0 / size * 4.0, 4.0)
    tone = n.mix(n.ramp(grain, 0.3, 0.8), _shade(base, 0.8), _shade(base, 1.2))
    rust_mask = n.math("MULTIPLY", n.ramp(_noise(n, coords, 2.5 / size * 4.0, 4.0, 0.5), 0.58, 0.78),
                       n.math("SUBTRACT", 1.0, n.ramp(nz, 0.5, 0.8)))
    rust = (base[0] * 2.4 + 0.04, base[1] * 1.3 + 0.01, base[2] * 0.7, 1.0)
    tone = n.mix(n.math("MULTIPLY", rust_mask, 0.8), tone, rust)
    tone = n.mix(n.math("MULTIPLY", chip, 0.6), tone, (0.012, 0.012, 0.013, 1.0))
    ash = n.math("MULTIPLY", n.ramp(nz, 0.6, 0.9), params["cover"])
    tone = n.mix(ash, tone, (0.30, 0.29, 0.28, 1.0))
    height = n.math("ADD", n.math("MULTIPLY", grain, 0.35), n.math("MULTIPLY", chip, -0.6))
    rough = n.math("MULTIPLY_ADD", ash, 0.1, 0.78)
    return _finish(n, material, tone, height, rough, 0.9)


def granite_snow(params, landmarks):
    material, n, coords, (x, y, z), (nx, ny, nz) = _setup("Seamless frost granite")
    size = params["size_m"]
    base = color(params, "stone")
    speck = _noise(n, coords, 70.0 / size * 2.0, 3.0)
    grain = _noise(n, coords, 16.0 / size * 2.0, 5.0)
    tone = n.mix(n.ramp(grain, 0.3, 0.8), _shade(base, 0.78), _shade(base, 1.15))
    tone = n.mix(n.math("MULTIPLY", n.ramp(speck, 0.62, 0.8), 0.6), tone, (0.85, 0.82, 0.78, 1.0))
    tone = n.mix(n.math("MULTIPLY", n.math("SUBTRACT", 1.0, n.ramp(speck, 0.12, 0.28)), 0.5), tone,
                 (0.03, 0.03, 0.035, 1.0))
    lichen = n.math("MULTIPLY", n.ramp(_noise(n, coords, 3.0 / size * 2.0, 5.0, 0.4), 0.62, 0.72),
                    n.ramp(nz, -0.2, 0.4))
    tone = n.mix(n.math("MULTIPLY", lichen, 0.8), tone, (0.52, 0.48, 0.30, 1.0))
    crack = _cracks(n, coords, size, 1.0 / size * 2.0, 0.01)
    tone = n.mix(n.math("MULTIPLY", crack, 0.75), tone, (0.03, 0.03, 0.03, 1.0))
    # Glaze ice on the steep faces below the snow line; settled snow where the surface faces up.
    glaze = n.math("MULTIPLY", n.ramp(_noise(n, coords, 1.5 / size * 2.0, 3.0), 0.55, 0.7),
                   n.math("SUBTRACT", 1.0, n.ramp(nz, 0.2, 0.5)))
    tone = n.mix(n.math("MULTIPLY", glaze, 0.55), tone, (0.55, 0.66, 0.78, 1.0))
    # Snow where the sculpt's drape blanket stands off the bare rock (point attribute `drape`),
    # plus a dusting in the up-facing hollows below it.
    blanket = n.new("ShaderNodeAttribute")
    blanket.attribute_name = "drape"
    drift = _noise(n, coords, 4.0 / size * 2.0, 3.0)
    dusting = n.math("MULTIPLY", n.ramp(nz, 0.6, 0.9), n.math("MULTIPLY", drift, params["cover"] * 0.9))
    snow = n.math("MAXIMUM", blanket.outputs["Fac"], dusting)
    snow = n.ramp(snow, 0.35, 0.6)
    snow_tone = n.mix(n.ramp(drift, 0.3, 0.7), (0.66, 0.73, 0.84, 1.0), (0.9, 0.92, 0.95, 1.0))
    tone = n.mix(snow, tone, snow_tone)
    height = n.math("ADD", n.math("MULTIPLY", grain, 0.4), n.math("MULTIPLY", crack, -0.9))
    height = n.math("MULTIPLY", height, n.math("SUBTRACT", 1.0, n.math("MULTIPLY", snow, 0.85)))
    rough = n.math("MULTIPLY_ADD", glaze, -0.5, 0.86)
    rough = n.mix(snow, rough, (0.55, 0.55, 0.55, 1.0))
    return _finish(n, material, tone, height, rough, 1.0)


def cinder(params, landmarks):
    material, n, coords, (x, y, z), (nx, ny, nz) = _setup("Seamless cinder")
    size = params["size_m"]
    base = color(params, "stone")
    vesicles = n.new("ShaderNodeTexVoronoi", _feature="F1", _voronoi_dimensions="3D")
    vesicles.inputs["Scale"].default_value = 26.0 / size * 2.0
    vesicles.inputs["Randomness"].default_value = 1.0
    n.link(coords, vesicles.inputs["Vector"])
    pit = n.math("SUBTRACT", 1.0, n.ramp(vesicles.outputs["Distance"], 0.05, 0.22))
    grain = _noise(n, coords, 30.0 / size * 2.0, 5.0)
    tone = n.mix(n.ramp(grain, 0.3, 0.8), _shade(base, 0.7), _shade(base, 1.35))
    oxide = n.ramp(_noise(n, coords, 2.0 / size * 2.0, 4.0, 0.6), 0.55, 0.75)
    tone = n.mix(n.math("MULTIPLY", oxide, 0.75), tone, (0.20, 0.06, 0.03, 1.0))
    tone = n.mix(n.math("MULTIPLY", pit, 0.85), tone, (0.008, 0.007, 0.007, 1.0))
    # A few long, irregular cooling cracks (warped cells), dark with an oxidised lip.
    heat, crack = _cracks(n, coords, size, 1.1 / size * 2.0, 0.014, distance=True)
    lip = n.math("SUBTRACT", 1.0, n.ramp(heat.outputs["Distance"], 0.01, 0.06))
    tone = n.mix(n.math("MULTIPLY", lip, 0.35), tone, (0.16, 0.05, 0.025, 1.0))
    tone = n.mix(n.math("MULTIPLY", crack, 0.9), tone, (0.02, 0.012, 0.01, 1.0))
    # Ash settles only on the flattest tops, as a fine grey crust.
    ash = n.math("MULTIPLY", n.ramp(nz, 0.72, 0.95), params["cover"] * 1.3)
    ash = n.math("MULTIPLY", ash, n.ramp(_noise(n, coords, 5.0 / size * 2.0, 6.0), 0.4, 0.62))
    ash = n.math("MINIMUM", ash, 0.9)
    tone = n.mix(ash, tone, (0.27, 0.26, 0.245, 1.0))
    height = n.math("SUBTRACT", n.math("MULTIPLY", grain, 0.4), n.math("MULTIPLY", pit, 0.7))
    height = n.math("SUBTRACT", height, n.math("MULTIPLY", crack, 0.5))
    rough = n.math("MULTIPLY_ADD", ash, 0.08, 0.84)
    return _finish(n, material, tone, height, rough, 1.1)


MATERIALS = {"mesa": sandstone, "outcrop": sandstone, "hoodoo": sandstone, "basalt": basalt, "snowcap": granite_snow, "cinder": cinder}
