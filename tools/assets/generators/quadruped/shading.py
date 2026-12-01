"""Shared hide details for sculpted quadrupeds (SR13)."""


def scars(n, stretched, where, strength, spacing):
    """A few long pale scars: sparse, thin, wavy diagonal streaks inside `where`.

    `stretched(scale, stretch)` returns object coordinates squeezed per axis
    (with the asset's seed offset); `spacing` is the mean distance between
    scar lines in meters. Most of each line is masked away, so single scars
    remain instead of a regular pattern.
    """
    lines = n.new("ShaderNodeTexWave", _wave_type="BANDS", _bands_direction="DIAGONAL")
    lines.inputs["Scale"].default_value = 1.0 / spacing
    lines.inputs["Distortion"].default_value = 7.0
    lines.inputs["Detail"].default_value = 2.0
    lines.inputs["Detail Scale"].default_value = 1.5
    n.link(stretched(1.0, (1.0, 0.8, 1.6)), lines.inputs["Vector"])
    line = n.ramp(lines.outputs["Fac"], 0.975, 0.996)
    segments = n.new("ShaderNodeTexNoise")
    segments.inputs["Scale"].default_value = 0.9 / spacing
    segments.inputs["Detail"].default_value = 1.0
    n.link(stretched(1.0, (1.0, 1.0, 1.0)), segments.inputs["Vector"])
    sparse = n.ramp(segments.outputs["Fac"], 0.60, 0.68)
    return n.math("MULTIPLY", n.math("MULTIPLY", n.math("MULTIPLY", line, sparse), where), strength)
