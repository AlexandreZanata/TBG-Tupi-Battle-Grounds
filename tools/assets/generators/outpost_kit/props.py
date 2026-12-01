"""Modular reusable props for Explorer Outpost (fence, gatepost, crates, signpost).

Every prop is grounded cleanly at Z=0 (with a 5 cm skirt below grade so terrain
transitions never expose gaps), authored in Blender space (+Z up, front -Y),
and shares the exact frontier visual language of `Explorer Lodge`.
"""

import random
from math import radians

from mathutils import Euler

from .builder import OutpostBuilder


def fence_mesh(seed=2001):
    """Modular 3.0 m rustic split-rail pasture fence segment with rope lashings."""
    rng = random.Random(seed)
    b = OutpostBuilder()
    # Two stout hand-hewn cedar posts spaced 2.70 m apart (rails extend to +-1.52 m
    # so adjacent placed 3.0 m segments overlap seamlessly into continuous fencing).
    for px in (-1.35, 1.35):
        b.post((px, 0.0, -0.06), (px, 0.0, 1.26), 0.105, 0.092, "timber", sides=8, segments=3, crook=0.018, rng=rng)
        # Beveled weathered post cap.
        b.box((px, 0.0, 1.29), (0.20, 0.20, 0.07), "timber", taper_top=0.65)
        # Stone collar chunks stabilizing post base.
        b.stone_block((px + 0.06, -0.08, 0.06), (0.24, 0.22, 0.16), rng)
        # Hemp rope lashings tying rails to each post.
        b.rope_wrap((px, 0.0, 0.96), (0.0, 0.0, 1.0), 0.118, 0.12, 2, 0.022)
        b.rope_wrap((px, 0.0, 0.46), (0.0, 0.0, 1.0), 0.120, 0.12, 2, 0.022)
    # Two horizontal split timber rails (slightly staggered in Y for rustic joinery).
    b.post((-1.54, -0.07, 0.96), (1.54, -0.07, 0.98), 0.068, 0.064, "timber", sides=6, segments=3, crook=0.02, rng=rng)
    b.post((-1.54, 0.06, 0.46), (1.54, 0.06, 0.44), 0.068, 0.064, "timber", sides=6, segments=3, crook=0.02, rng=rng)
    # Subtle mid-span vertical brace slat tying rails together.
    b.post((0.0, -0.01, 0.34), (0.0, -0.01, 1.06), 0.045, 0.042, "planks", sides=6)
    return b.finish()


def gate_post_mesh(seed=2002):
    """Modular frontier gateway pillar with stone footing, cross-arm & hanging trail plaque."""
    rng = random.Random(seed)
    b = OutpostBuilder()
    # River-stone footing plinth collar.
    for dx, dy in ((-0.20, -0.20), (0.20, -0.20), (-0.20, 0.20), (0.20, 0.20)):
        b.stone_block((dx, dy, 0.16), (0.38, 0.38, 0.40), rng)
    # Stout vertical hewn timber gateway post (2.45 m tall).
    b.post((0.0, 0.0, -0.06), (0.0, 0.0, 2.42), 0.175, 0.155, "timber", sides=8, segments=4, crook=0.02, rng=rng)
    b.box((0.0, 0.0, 2.48), (0.36, 0.36, 0.12), "timber", taper_top=0.58)
    # Leather wrap band + braided rope lashings.
    b.rope_wrap((0.0, 0.0, 2.08), (0.0, 0.0, 1.0), 0.175, 0.22, 3, 0.026)
    b.rope_wrap((0.0, 0.0, 0.52), (0.0, 0.0, 1.0), 0.190, 0.14, 2, 0.024)
    # Projecting cross-arm beam & diagonal strut supporting hanging trail emblem plaque.
    b.post((-0.14, 0.0, 2.12), (0.86, 0.0, 2.12), 0.068, 0.058, "timber", sides=6)
    b.post((0.08, 0.0, 1.62), (0.52, 0.0, 2.10), 0.048, 0.044, "timber", sides=6)
    # Forged iron rings + hanging carved wooden trail sign.
    b.box((0.36, 0.0, 1.96), (0.05, 0.04, 0.22), "iron")
    b.box((0.70, 0.0, 1.96), (0.05, 0.04, 0.22), "iron")
    b.box((0.53, 0.0, 1.68), (0.56, 0.08, 0.42), "sign")
    b.box((0.53, 0.0, 1.90), (0.60, 0.11, 0.05), "timber")
    b.box((0.53, 0.0, 1.46), (0.60, 0.11, 0.05), "timber")
    # Leather banner pennant tied below cross-arm.
    b.box((-0.20, 0.0, 1.56), (0.08, 0.28, 0.62), "leather", rot=Euler((0.0, radians(6.0), 0.0), "XYZ"))
    return b.finish()


def crates_mesh(seed=2003):
    """Modular frontier supply stack: pallet, twin crates, hooped barrel, leather tarp & rope."""
    b = OutpostBuilder()
    # Low weathered timber pallet base (sunk 4 cm so always grounded).
    for dy in (-0.42, 0.0, 0.42):
        b.box((0.0, dy, 0.03), (1.46, 0.14, 0.12), "timber")
    for dx in (-0.56, -0.18, 0.18, 0.56):
        b.box((dx, 0.0, 0.10), (0.30, 1.02, 0.05), "planks")
    # Large supply crate + smaller offset crate + hooped barrel.
    b.crate((-0.26, 0.06, 0.50), (0.76, 0.68, 0.72), yaw=radians(7.0))
    b.crate((-0.24, 0.02, 1.08), (0.50, 0.48, 0.44), yaw=radians(-16.0))
    b.barrel((0.44, -0.06, 0.52), radius=0.29, height=0.80)
    # Leather supply tarp folded snugly over the left side of the main crate + coiled rope on barrel.
    b.box((-0.44, 0.06, 0.88), (0.42, 0.66, 0.06), "leather", rot=Euler((0.0, 0.0, radians(7.0)), "XYZ"))
    b.box((-0.66, 0.04, 0.66), (0.06, 0.62, 0.44), "leather", rot=Euler((0.0, radians(6.0), radians(7.0)), "XYZ"))
    b.rope_wrap((0.44, -0.06, 0.96), (0.0, 0.0, 1.0), 0.17, 0.11, 2, 0.030)
    return b.finish()


def signpost_mesh(seed=2004):
    """Modular crossroads direction signpost with river-stone collar & dual carved arrows."""
    rng = random.Random(seed)
    b = OutpostBuilder()
    # Stone stabilizer collar around base.
    for dx, dy in ((-0.16, -0.14), (0.16, -0.14), (-0.14, 0.16), (0.16, 0.16)):
        b.stone_block((dx, dy, 0.13), (0.30, 0.28, 0.32), rng)
    # Hand-hewn central timber post (2.35 m tall).
    b.post((0.0, 0.0, -0.06), (0.0, 0.0, 2.34), 0.115, 0.095, "timber", sides=8, segments=3, crook=0.02, rng=rng)
    b.box((0.0, 0.0, 2.38), (0.24, 0.24, 0.08), "timber", taper_top=0.60)
    b.rope_wrap((0.0, 0.0, 1.38), (0.0, 0.0, 1.0), 0.118, 0.16, 3, 0.022)
    # Upper directional arrow board pointing +X (East -> Outer Forest) in Blender/glTF.
    arrow_east = [
        (-0.20, 1.90), (0.68, 1.90), (0.90, 2.04), (0.68, 2.18), (-0.20, 2.18),
    ]
    b.prism(arrow_east, -0.11, -0.03, "sign")
    b.box((0.0, -0.12, 2.04), (0.07, 0.04, 0.07), "iron")
    # Lower directional arrow board pointing SW (toward Explorer Hunting Farm), clearly visible from front.
    arrow_sw = [
        (-0.88, 1.66), (-0.64, 1.52), (0.20, 1.52), (0.20, 1.80), (-0.64, 1.80),
    ]
    b.prism(arrow_sw, -0.09, -0.01, "sign", rot=Euler((0.0, 0.0, radians(28.0)), "XYZ"), pivot=(0.0, -0.05, 1.66))
    b.box((0.0, -0.10, 1.66), (0.07, 0.04, 0.07), "iron")
    return b.finish()
