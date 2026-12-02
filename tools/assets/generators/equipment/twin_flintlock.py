"""Pistola de Silex Dupla (Twin-Barrel Flintlock): fast-fire cavalry sidearm.

Authoring space is Blender's (+Z up, front toward -Y, left toward +X) with the
origin at the right-hand grip behind the triggers, matching `socket_weapon_right`
and every humanoid ranged clip without a per-pair offset.

Signature silhouette and crafting identity:
- Twin side-by-side short burnished-brass barrels with crowned hollow bores
- Dark forged-iron central sighting rib, breech collar, forend band and ramrod pipe
- Carved tropical hardwood body and swept cavalry bird's-head grip with Tupi inlays
- Stitched Capybara-leather curved grip wrap and flared brass pommel cap
- Mirrored dual flintlock plates, brass flashpans, frizzens, cocked hammers and flints
- Wide frontier brass trigger guard housing twin forged-iron triggers
- Compact under-barrel wooden ramrod with brass rammer tip

All shells are closed, outward-wound and stay comfortably under the 800-tri budget.
"""

from math import tau

from mathutils import Vector

from .blunderbuss import Builder, circle_ring, rect_ring


def _stock(build):
    """Carved hardwood twin-barrel forend sweeping into a curved cavalry pistol grip."""
    # Stations run from front forend nose (-Y) to rear bird's-head butt (+Y) so the
    # Tupi stepped-diamond wood carving (v = 10%..42%) sits prominently along the wide
    # exposed forend flanks while the leather wrap hugs the curved pistol grip.
    stations = (
        (-0.268, 0.012, 0.044, 0.028),   # tapered twin-barrel forend nose
        (-0.165, 0.002, 0.046, 0.032),   # sculpted carved mid-forend
        (-0.055, -0.010, 0.046, 0.033),  # wide twin-breech lock bedding
        (0.010, -0.030, 0.028, 0.0175),  # right-hand grip neck (origin!)
        (0.056, -0.068, -0.010, 0.0180), # swept curved cavalry grip
        (0.094, -0.104, -0.048, 0.0205), # flared bird's-head butt end
    )
    rings = [rect_ring(y, zb, zt, hw, bevel=0.0045) for y, zb, zt, hw in stations]
    build.tube(rings, "wood")


def _pommel_and_leather_grip(build):
    """Flared brass bird's-head pommel cap and stitched Capybara-leather grip wrap."""
    pommel = (
        (0.088, -0.106, -0.046, 0.0218),
        (0.110, -0.114, -0.056, 0.0225),
        (0.122, -0.106, -0.064, 0.0165),
    )
    build.tube([rect_ring(y, zb, zt, hw, bevel=0.0045) for y, zb, zt, hw in pommel], "brass")

    # Contoured stitched Capybara-leather wrap following the curved grip around origin.
    grip_wrap = (
        (-0.014, -0.024, 0.034, 0.0215),
        (0.014, -0.036, 0.026, 0.0210),
        (0.048, -0.064, -0.004, 0.0212),
        (0.074, -0.088, -0.030, 0.0218),
    )
    build.tube([rect_ring(y, zb, zt, hw, bevel=0.005) for y, zb, zt, hw in grip_wrap], "leather")


def _twin_barrels(build):
    """Side-by-side short burnished-brass barrels with recessed dark hollow bores."""
    zc = 0.056
    sides = 8
    phase = tau / (2 * sides)
    profile = (
        (0.012, 0.0145, 0.0145),   # rounded breech plug
        (-0.022, 0.0165, 0.0165),  # reinforced breech
        (-0.185, 0.0145, 0.0145),  # tapered mid barrel
        (-0.336, 0.0168, 0.0168),  # subtle cavalry muzzle flare
        (-0.354, 0.0176, 0.0176),  # rolled outer muzzle crown
        (-0.352, 0.0112, 0.0112),  # inner bore lip
        (-0.295, 0.0092, 0.0092),  # recessed shadowed hollow bore
    )
    for x_center in (-0.0175, 0.0175):
        rings = [circle_ring(y, zc, rx, rz, sides=sides, x_center=x_center, phase=phase) for y, rx, rz in profile]
        build.tube(rings, "brass")

    # Central darkened forged-iron sighting rib uniting both brass barrels.
    build.box(-0.006, 0.006, -0.344, 0.008, 0.058, 0.073, "metal")
    # Crisp carved ivory-bone front bead sight atop the rib.
    build.box(-0.0035, 0.0035, -0.342, -0.326, 0.072, 0.084, "bone")


def _bands_and_guard(build):
    """Dark iron barrel-binding bands, heavy brass trigger guard and twin triggers."""
    # Heavy forged-iron breech bolster band anchoring the twin barrels cleanly behind the pans.
    build.tube(
        [
            rect_ring(-0.008, 0.030, 0.075, 0.0355, bevel=0.006),
            rect_ring(-0.036, 0.030, 0.075, 0.0355, bevel=0.006),
        ],
        "metal",
    )
    # Forward forged-iron barrel-binding band wrapping twin barrels and carved forend.
    build.tube(
        [
            rect_ring(-0.228, 0.004, 0.075, 0.0365, bevel=0.0065),
            rect_ring(-0.258, 0.007, 0.075, 0.0360, bevel=0.0065),
        ],
        "metal",
    )

    # Wide burnished-brass double-trigger guard beneath the lock bedding.
    pts = (
        Vector((0.0, -0.094, -0.002)),
        Vector((0.0, -0.088, -0.048)),
        Vector((0.0, -0.042, -0.058)),
        Vector((0.0, 0.004, -0.048)),
        Vector((0.0, 0.016, -0.022)),
    )
    rings = []
    for i, p in enumerate(pts):
        nxt = pts[min(i + 1, len(pts) - 1)]
        prv = pts[max(i - 1, 0)]
        tangent = (nxt - prv).normalized()
        up = tangent.cross(Vector((1.0, 0.0, 0.0))).normalized()
        rings.append([
            p + Vector((-0.013, 0.0, 0.0)) - up * 0.004,
            p + Vector((0.013, 0.0, 0.0)) - up * 0.004,
            p + Vector((0.013, 0.0, 0.0)) + up * 0.004,
            p + Vector((-0.013, 0.0, 0.0)) + up * 0.004,
        ])
    build.tube(rings, "brass")

    # Twin side-by-side forged-iron triggers (one per barrel).
    build.box(-0.010, -0.003, -0.046, -0.036, -0.044, -0.008, "metal")
    build.box(0.003, 0.010, -0.034, -0.024, -0.042, -0.008, "metal")


def _dual_flintlocks_and_ramrod(build):
    """Mirrored left/right flintlock plates, pans, curved frizzens, cocked hammers, and ramrod."""
    for sign in (-1.0, 1.0):
        x0, x1 = sorted((sign * 0.030, sign * 0.037))
        build.box(x0, x1, -0.090, 0.014, 0.018, 0.050, "metal")
        px0, px1 = sorted((sign * 0.034, sign * 0.045))
        build.box(px0, px1, -0.068, -0.046, 0.044, 0.056, "brass")
        # Swept L-curved forged-iron frizzen steel strike plate seated above the flashpan.
        fx = sign * 0.040
        f_pts = (
            Vector((fx, -0.078, 0.052)),
            Vector((fx, -0.074, 0.066)),
            Vector((fx, -0.066, 0.078)),
        )
        f_rings = [
            [
                p + Vector((-0.0032, -0.0045, -0.003)),
                p + Vector((0.0032, -0.0045, -0.003)),
                p + Vector((0.0032, 0.0045, 0.003)),
                p + Vector((-0.0032, 0.0045, 0.003)),
            ]
            for p in f_pts
        ]
        build.tube(f_rings, "metal")

        hx = sign * 0.040
        h_pts = (
            Vector((hx, -0.018, 0.038)),
            Vector((hx, 0.001, 0.058)),
            Vector((hx, -0.008, 0.080)),
            Vector((hx, -0.025, 0.086)),
        )
        h_rings = [
            [
                p + Vector((-0.0038, -0.0052, -0.0038)),
                p + Vector((0.0038, -0.0052, -0.0038)),
                p + Vector((0.0038, 0.0052, 0.0038)),
                p + Vector((-0.0038, 0.0052, 0.0038)),
            ]
            for p in h_pts
        ]
        build.tube(h_rings, "metal")
        # Tapered wedge-chipped flint stone clamped inside the hammer jaws pointing at the frizzen.
        flint_rings = [
            [
                Vector((hx - 0.0038, -0.020, 0.078)),
                Vector((hx + 0.0038, -0.020, 0.078)),
                Vector((hx + 0.0038, -0.020, 0.089)),
                Vector((hx - 0.0038, -0.020, 0.089)),
            ],
            [
                Vector((hx - 0.0022, -0.040, 0.081)),
                Vector((hx + 0.0022, -0.040, 0.081)),
                Vector((hx + 0.0022, -0.040, 0.086)),
                Vector((hx - 0.0022, -0.040, 0.086)),
            ],
        ]
        build.tube(flint_rings, "bone")

    # Compact under-rib loading ramrod nestled cleanly beneath the twin barrels.
    build.tube(
        [circle_ring(-0.240, 0.024, 0.0048, sides=4), circle_ring(-0.324, 0.024, 0.0048, sides=4)],
        "wood",
    )
    build.tube(
        [circle_ring(-0.322, 0.024, 0.0072, sides=6), circle_ring(-0.342, 0.024, 0.0082, sides=6)],
        "brass",
    )
    # Dark forged-iron under-barrel ramrod pipe collar.
    build.box(-0.009, 0.009, -0.296, -0.264, 0.016, 0.035, "metal")


def mesh():
    """Complete Pistola de Silex Dupla as one closed triangulated bmesh."""
    build = Builder()
    _stock(build)
    _pommel_and_leather_grip(build)
    _twin_barrels(build)
    _bands_and_guard(build)
    _dual_flintlocks_and_ramrod(build)
    return build.finish()
