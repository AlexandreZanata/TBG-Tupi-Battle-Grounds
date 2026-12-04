"""Procedural sculpt materials for the forest kit, baked like the raptor's skin (ART-009)."""

import bpy

from generators.sculpt.bake import Nodes, color

def _setup(name):
    material = bpy.data.materials.new(name)
    material.use_nodes = True
    n = Nodes(material)
    coords = n.new("ShaderNodeTexCoord").outputs["Object"]
    parts = n.new("ShaderNodeSeparateXYZ")
    n.link(coords, parts.inputs[0])
    geometry = n.new("ShaderNodeNewGeometry")
    normal = n.new("ShaderNodeSeparateXYZ")
    n.link(geometry.outputs["Normal"], normal.inputs[0])
    return material, n, coords, parts.outputs, normal.outputs


def _noise(n, coords, scale, detail=4.0, distortion=0.0):
    node = n.new("ShaderNodeTexNoise")
    node.inputs["Scale"].default_value = scale
    node.inputs["Detail"].default_value = detail
    node.inputs["Distortion"].default_value = distortion
    n.link(coords, node.inputs["Vector"])
    return node.outputs["Fac"]


def _bark(n, coords, params):
    """Vertical fissured bark: stretched noise grooves and darker cracks."""
    stretch = n.new("ShaderNodeVectorMath", _operation="MULTIPLY")
    n.link(coords, stretch.inputs[0])
    stretch.inputs[1].default_value = (7.0, 7.0, 1.2)
    fissures = n.new("ShaderNodeTexVoronoi", _feature="DISTANCE_TO_EDGE", _voronoi_dimensions="3D")
    fissures.inputs["Scale"].default_value = 3.0
    n.link(stretch.outputs[0], fissures.inputs["Vector"])
    groove = n.ramp(fissures.outputs["Distance"], 0.0, 0.12)
    grain = _noise(n, stretch.outputs[0], 6.0, 6.0, 1.5)
    base = color(params, "bark")
    tone = n.mix(n.ramp(grain, 0.3, 0.75), tuple(v * 0.7 for v in base[:3]) + (1.0,), base)
    tone = n.mix(n.math("SUBTRACT", 1.0, groove), tone, (0.03, 0.025, 0.02, 1.0))
    height = n.math("ADD", groove, n.math("MULTIPLY", grain, 0.3))
    return tone, height, n.math("MULTIPLY_ADD", groove, -0.1, 0.92)


def _stone(n, coords, nz, params):
    strata = n.new("ShaderNodeTexWave", _wave_type="BANDS", _bands_direction="Z")
    strata.inputs["Scale"].default_value = 4.2
    strata.inputs["Distortion"].default_value = 6.5
    strata.inputs["Detail"].default_value = 4.0
    n.link(coords, strata.inputs["Vector"])
    cracks = n.new("ShaderNodeTexVoronoi", _feature="DISTANCE_TO_EDGE", _voronoi_dimensions="3D")
    cracks.inputs["Scale"].default_value = 2.6
    n.link(coords, cracks.inputs["Vector"])
    crack = n.math("MULTIPLY", n.ramp(cracks.outputs["Distance"], 0.0, 0.045), 0.65)
    grain = _noise(n, coords, 18.0, 6.0)
    speck = _noise(n, coords, 55.0, 3.0)
    raw_base = color(params, "stone")
    # Rich darker river-basalt & mossy jungle granite stone tone (avoids chalky pale gray!)
    base = (raw_base[0] * 0.62, raw_base[1] * 0.61, raw_base[2] * 0.57, 1.0)
    tone = n.mix(n.ramp(strata.outputs["Fac"], 0.25, 0.8), tuple(v * 0.65 for v in base[:3]) + (1.0,), base)
    tone = n.mix(n.ramp(grain, 0.35, 0.8), tone, tuple(min(1.0, v * 1.18) for v in base[:3]) + (1.0,))
    tone = n.mix(n.math("MULTIPLY", n.ramp(speck, 0.58, 0.86), 0.24), tone,
                 tuple(min(1.0, v * 1.28) for v in base[:3]) + (1.0,))
    tone = n.mix(n.math("SUBTRACT", 0.65, crack), tone, (0.025, 0.023, 0.020, 1.0))
    height = n.math("ADD", n.math("MULTIPLY", crack, 0.95), n.math("MULTIPLY", grain, 0.45))
    return tone, height, n.math("MULTIPLY_ADD", grain, 0.10, 0.84)


def _moss(n, coords, nz, tone, rough, params):
    patches = _noise(n, coords, 2.8, 5.0, 0.7)
    fine = _noise(n, coords, 28.0, 3.0)
    # Lush velvety moss clinging to upper slopes and rock crevices (matches visual guide).
    cover = n.math("MULTIPLY", n.ramp(nz, 0.22, 0.72), n.ramp(patches, 0.56 - 0.32 * params["moss"], 0.72))
    cover = n.math("MULTIPLY", cover, min(1.0, params["moss"] * 1.85))
    moss_base = color(params, "moss")
    moss_tone = n.mix(n.ramp(fine, 0.35, 0.75),
                      tuple(v * 0.62 for v in moss_base[:3]) + (1.0,),
                      tuple(min(1.0, v * 1.28) for v in moss_base[:3]) + (1.0,))
    tone = n.mix(cover, tone, moss_tone)
    return tone, n.math("MULTIPLY_ADD", cover, 0.08, rough), cover


def _finish(n, material, tone, height, rough, strength):
    shader = n.nodes["Principled BSDF"]
    bump = n.new("ShaderNodeBump")
    bump.inputs["Strength"].default_value = strength
    bump.inputs["Distance"].default_value = 0.01
    n.link(height, bump.inputs["Height"])
    n.link(tone, shader.inputs["Base Color"])
    n.link(rough, shader.inputs["Roughness"])
    n.link(bump.outputs["Normal"], shader.inputs["Normal"])
    shader.inputs["Metallic"].default_value = 0.0
    return material


def rock(params, landmarks):
    material, n, coords, _, (nx, ny, nz) = _setup("Forest kit rock")
    tone, height, rough = _stone(n, coords, nz, params)
    tone, rough, _ = _moss(n, coords, nz, tone, rough, params)
    return _finish(n, material, tone, height, rough, 1.15)


def log(params, landmarks):
    material, n, coords, (x, y, z), (nx, ny, nz) = _setup("Forest kit log")
    tone, height, rough = _bark(n, coords, params)
    tone, rough, _ = _moss(n, coords, nz, tone, rough, params)
    # End grain on the jagged split faces: rings around the log's axis.
    radial = n.math("SQRT", n.math("ADD", n.math("POWER", y, 2.0),
                                    n.math("POWER", n.math("SUBTRACT", z, landmarks["radius"] * 0.7), 2.0)))
    rings = n.math("SINE", n.math("MULTIPLY", radial, 160.0))
    end = n.ramp(n.math("ABSOLUTE", nx), 0.6, 0.85)
    wood = n.mix(n.ramp(rings, -0.4, 0.8), color(params, "bark"), (0.58, 0.42, 0.24, 1.0))
    tone = n.mix(end, tone, wood)
    return _finish(n, material, tone, height, rough, 1.10)
