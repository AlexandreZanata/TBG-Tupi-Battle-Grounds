"""Casa da Montaria (Mount Stable) modular timber-and-thatch shelter for Explorer Outpost.

Open-fronted toward Blender -Y (which maps to glTF +Z, facing south toward the
central plaza when placed in the NE expansion plot), featuring river-stone post
plinths, 3 dinosaur bays with plank dividers, golden thatched roof, feed & water
troughs, saddle rack, coiled rope, wooden hitching rail, and hanging crest board.
"""

from .builder import OutpostBuilder
from . import city_fittings


def _stone_plinth(build, x, y):
    build.box((x, y, 0.14), (0.44, 0.44, 0.28), "stone", taper_top=0.86)


def _post_and_braces(build, x, y, top_z, brace_x=0.0, brace_y=0.0):
    _stone_plinth(build, x, y)
    build.post((x, y, 0.24), (x, y, top_z), 0.128, 0.118, "timber", sides=8)
    if brace_x != 0.0:
        build.post((x, y, top_z - 0.65), (x + brace_x * 0.62, y, top_z - 0.06), 0.068, 0.068, "timber", sides=6)
    if brace_y != 0.0:
        build.post((x, y, top_z - 0.65), (x, y + brace_y * 0.62, top_z - 0.06), 0.068, 0.068, "timber", sides=6)


def _stall_walls(build):
    """Rear plank windbreak wall and two half-height bay dividers creating 3 dino stalls."""
    build.box((0.0, 2.18, 0.18), (6.90, 0.40, 0.36), "stone", taper_top=0.92)
    for row in range(6):
        z = 0.54 + row * 0.36
        build.box((0.0, 2.18, z), (6.68, 0.12, 0.33), "planks")
    for sx in (-3.30, 3.30):
        build.box((sx, 0.48, 0.16), (0.36, 3.60, 0.32), "stone", taper_top=0.90)
        for row in range(3):
            z = 0.48 + row * 0.34
            build.box((sx, 0.48, z), (0.12, 3.35, 0.30), "planks")
        build.box((sx, 0.48, 1.38), (0.18, 3.45, 0.10), "timber")
    for dx in (-1.10, 1.10):
        build.post((dx, -0.55, 0.0), (dx, -0.55, 1.38), 0.095, 0.090, "timber", sides=8)
        for row in range(3):
            z = 0.38 + row * 0.32
            build.box((dx, 0.80, z), (0.09, 2.65, 0.24), "planks")
        build.box((dx, 0.80, 1.28), (0.14, 2.75, 0.09), "timber")


def _roof(build):
    """Sloped frontier golden-thatch stable roof overhanging front and rear."""
    build.box((0.0, -1.65, 3.16), (7.10, 0.22, 0.22), "timber")
    build.box((0.0, 2.18, 2.52), (7.10, 0.22, 0.22), "timber")
    build.box((0.0, 0.26, 2.84), (7.10, 0.18, 0.18), "timber")
    for x in (-3.30, -1.10, 1.10, 3.30):
        build.post((x, -2.15, 3.30), (x, 2.68, 2.48), 0.088, 0.088, "timber", sides=6)
    roof_profile = [
        (-2.32, 3.28),
        (2.85, 2.42),
        (2.90, 2.76),
        (-2.36, 3.64),
    ]
    build.prism_x(roof_profile, -3.82, 3.82, "thatch")
    build.box((0.0, -2.30, 3.46), (7.72, 0.26, 0.34), "thatch")
    build.box((0.0, -1.86, 3.04), (7.28, 0.10, 0.20), "planks")
    for x in (-3.30, -1.10, 1.10, 3.30):
        build.rope_wrap((x, -1.65, 3.00), (0.0, 0.0, 1.0), 0.142, 0.14, turns=2, tube_r=0.022)


def _props_and_hitching(build):
    """Feed trough with hay, water barrel, saddle rack, hitching rail, and hanging sign."""
    build.box((0.0, 1.72, 0.42), (1.72, 0.56, 0.44), "planks")
    build.box((0.0, 1.72, 0.66), (1.56, 0.42, 0.24), "thatch", taper_top=0.82)
    build.box((-2.20, 1.70, 0.36), (1.42, 0.54, 0.42), "planks")
    build.barrel((-2.78, 0.42, 0.40), radius=0.31, height=0.80)
    build.box((2.20, 1.50, 0.54), (0.95, 0.36, 0.12), "timber")
    for sx in (1.82, 2.58):
        build.post((sx, 1.24, 0.0), (sx, 1.50, 0.56), 0.048, 0.048, "timber", sides=6)
        build.post((sx, 1.76, 0.0), (sx, 1.50, 0.56), 0.048, 0.048, "timber", sides=6)
    build.box((2.20, 1.50, 0.65), (0.76, 0.46, 0.14), "leather", taper_top=0.86)
    build.crate((2.76, -0.98, 0.34), (0.64, 0.64, 0.68), yaw=0.22)

    # Front timber hitching rail (where players pull up to swap dinosaurs!).
    for hx in (-2.55, -0.85):
        build.post((hx, -2.55, 0.0), (hx, -2.55, 1.05), 0.088, 0.080, "timber", sides=8)
    build.post((-2.70, -2.55, 0.92), (-0.70, -2.55, 0.92), 0.068, 0.068, "timber", sides=8)
    build.rope_wrap((-1.70, -2.55, 0.92), (1.0, 0.0, 0.0), 0.080, 0.12, turns=2, tube_r=0.018)

    # Hanging wooden stable plaque suspended cleanly under the front center beam!
    build.box((0.0, -1.86, 2.56), (1.76, 0.10, 0.50), "sign")
    build.box((0.0, -1.86, 2.82), (1.84, 0.13, 0.07), "timber")
    build.box((0.0, -1.86, 2.30), (1.84, 0.13, 0.07), "timber")
    for sx in (-0.64, 0.64):
        build.box((sx, -1.86, 2.96), (0.05, 0.05, 0.28), "iron")
    for sx in (-3.30, 3.30):
        build.box((sx, -1.86, 2.45), (0.08, 0.42, 0.08), "iron")
        build.box((sx, -2.02, 2.26), (0.18, 0.18, 0.28), "iron", taper_top=0.84)


def mesh(_seed=0):
    """Build Casa da Montaria (Mount Stable) as one closed triangulated BMesh."""
    build = OutpostBuilder()
    _post_and_braces(build, -3.30, -1.65, 3.16, brace_x=1.0, brace_y=1.0)
    _post_and_braces(build, -1.10, -1.65, 3.16, brace_x=0.0, brace_y=1.0)
    _post_and_braces(build, 1.10, -1.65, 3.16, brace_x=0.0, brace_y=1.0)
    _post_and_braces(build, 3.30, -1.65, 3.16, brace_x=-1.0, brace_y=1.0)
    _post_and_braces(build, -3.30, 2.18, 2.52, brace_x=1.0, brace_y=-1.0)
    _post_and_braces(build, 3.30, 2.18, 2.52, brace_x=-1.0, brace_y=-1.0)

    _stall_walls(build)
    _roof(build)
    _props_and_hitching(build)
    city_fittings.stable(build)
    return build.finish()
