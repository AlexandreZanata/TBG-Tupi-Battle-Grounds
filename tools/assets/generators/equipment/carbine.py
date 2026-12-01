"""Carabina de Explorador: Dino-Storm-inspired Tupi frontier precision carbine (ART-008, ART-010).

Authoring space is Blender's (+Z up, front toward -Y, left toward +X) with the
origin at the right-hand grip behind the trigger, matching `socket_weapon_right`
and every humanoid ranged clip (`Aim`, `Shoot`, `Reload`, `RideAim`, `RideShoot`,
`RideReload`) without a per-pair offset.

Signature silhouette and crafting identity:
- Long slender octagonal-to-round darkened forged-iron rifle barrel with recessed bore
- Tall carved ivory-bone front sight blade and forged rear buckhorn sight
- Slim carved tropical hardwood rifle stock with Tupi geometric inlays and bone buttplate
- Burnished frontier brass receiver collar, barrel bands, nose cap and lever-loop guard
- Side flintlock plate, cocked hammer gripping flint stone, brass flashpan and frizzen
- Full under-barrel loading ramrod with brass tip
- Twin sculpted barred Terror Bird feathers lashed beneath the forend with leather cord

All shells are closed, outward-wound and stay comfortably under the 800-tri budget.
"""

from math import cos, sin, tau

from mathutils import Vector

from .blunderbuss import Builder, circle_ring, rect_ring


def _stock(build):
    """Slender frontier explorer rifle stock with subtle cheek comb and long forend."""
    # Stations from rear butt (+Y) to forend nose (-Y): (y, z_bot, z_top, half_w)
    stations = (
        (0.265, -0.092, 0.012, 0.019),   # classic slim rifle butt
        (0.175, -0.068, 0.020, 0.018),   # carved Tupi cheek-comb flank
        (0.075, -0.040, 0.025, 0.0155),  # slender grip wrist
        (0.005, -0.026, 0.030, 0.0165),  # right-hand grip center (origin!)
        (-0.075, -0.016, 0.044, 0.0195), # receiver bedding
        (-0.220, -0.004, 0.044, 0.0185), # rear forend
        (-0.385, 0.004, 0.044, 0.0170),  # support-hand forend
        (-0.515, 0.010, 0.044, 0.0155),  # tapered forend tip
    )
    rings = [rect_ring(y, zb, zt, hw, bevel=0.0045) for y, zb, zt, hw in stations]
    build.tube(rings, "wood")


def _bone_parts(build):
    """Curved ivory-bone buttplate and prominent carved bone front sight blade."""
    butt = (
        (0.262, -0.094, 0.014, 0.0205),
        (0.284, -0.095, 0.010, 0.0195),
        (0.296, -0.086, 0.002, 0.0145),
    )
    build.tube([rect_ring(y, zb, zt, hw, bevel=0.004) for y, zb, zt, hw in butt], "bone")
    # Prominent carved bone front sight fin near the muzzle (crisp white accent on dark iron!).
    sight = (
        (-0.775, 0.066, 0.076, 0.0045),
        (-0.798, 0.066, 0.094, 0.0038),
        (-0.816, 0.066, 0.074, 0.0032),
    )
    build.tube([rect_ring(y, zb, zt, hw, bevel=0.001) for y, zb, zt, hw in sight], "bone")


def _leather_wraps(build):
    """Stitched leather wraps at the grip wrist, support hand, and feather-tie band."""
    bands = (
        (-0.022, 0.036, -0.028, 0.034, 0.0195),  # pistol grip leather wrap
        (-0.255, -0.345, -0.004, 0.048, 0.0210), # left support-hand leather wrap
        (-0.448, -0.492, 0.006, 0.062, 0.0205),  # leather thong band securing Terror Bird plumes
    )
    for y0, y1, zb, zt, hw in bands:
        build.tube([rect_ring(y0, zb, zt, hw, bevel=0.0045), rect_ring(y1, zb, zt, hw, bevel=0.0045)], "leather")


def _precision_barrel_and_sights(build):
    """Long octagonal-to-round darkened iron rifle barrel with recessed bore and rear sight."""
    zc = 0.056
    sides = 8
    # Phase pi/8 aligns flat faces vertically/horizontally like an authentic octagonal frontier barrel!
    phase = tau / (2 * sides)
    profile = (
        (0.015, 0.019, 0.019),    # breech plug
        (-0.020, 0.0205, 0.0205), # heavy octagonal breech
        (-0.310, 0.0175, 0.0175), # octagonal-to-round transition wedding ring
        (-0.620, 0.0155, 0.0155), # slender mid barrel
        (-0.835, 0.0145, 0.0145), # precision crowned muzzle
        (-0.833, 0.0095, 0.0095), # inner bore lip
        (-0.775, 0.0080, 0.0080), # recessed dark rifled bore
    )
    rings = [circle_ring(y, zc, rx, rz, sides=sides, phase=phase) for y, rx, rz in profile]
    build.tube(rings, "metal")
    # Forged iron rear buckhorn sight ears behind the forend.
    build.box(-0.013, -0.005, -0.205, -0.175, 0.070, 0.086, "metal")
    build.box(0.005, 0.013, -0.205, -0.175, 0.070, 0.086, "metal")


def _brass_fittings_and_lever(build):
    """Frontier brass barrel bands, forend cap, breech bolster and cowboy lever-loop guard."""
    zc = 0.056
    # Receiver/breech brass collar.
    build.tube(
        [circle_ring(-0.012, zc, 0.0225, 0.0225, sides=8), circle_ring(-0.044, zc, 0.0218, 0.0218, sides=8)],
        "brass",
    )
    # Mid-forend brass barrel band.
    build.tube(
        [
            rect_ring(-0.352, 0.002, 0.075, 0.020, bevel=0.005),
            rect_ring(-0.378, 0.003, 0.075, 0.020, bevel=0.005),
        ],
        "brass",
    )
    # Forend nose-cap brass ferrule.
    build.tube(
        [
            rect_ring(-0.502, 0.008, 0.073, 0.0185, bevel=0.005),
            rect_ring(-0.532, 0.010, 0.072, 0.0175, bevel=0.005),
        ],
        "brass",
    )
    # Extended frontier lever-loop brass trigger guard (classic Dino Storm carbine silhouette!).
    pts = (
        Vector((0.0, -0.084, -0.008)),
        Vector((0.0, -0.078, -0.052)),
        Vector((0.0, -0.028, -0.060)),
        Vector((0.0, 0.036, -0.052)),
        Vector((0.0, 0.070, -0.036)),
        Vector((0.0, 0.056, -0.024)),
    )
    rings = []
    for i, p in enumerate(pts):
        nxt = pts[min(i + 1, len(pts) - 1)]
        prv = pts[max(i - 1, 0)]
        tangent = (nxt - prv).normalized()
        up = tangent.cross(Vector((1.0, 0.0, 0.0))).normalized()
        rings.append([
            p + Vector((-0.007, 0.0, 0.0)) - up * 0.004,
            p + Vector((0.007, 0.0, 0.0)) - up * 0.004,
            p + Vector((0.007, 0.0, 0.0)) + up * 0.004,
            p + Vector((-0.007, 0.0, 0.0)) + up * 0.004,
        ])
    build.tube(rings, "brass")
    # Forged iron trigger blade.
    build.box(-0.0035, 0.0035, -0.038, -0.028, -0.042, -0.008, "metal")


def _flintlock_and_ramrod(build):
    """Side flintlock plate, swept hammer gripping flint, frizzen pan, and long ramrod."""
    build.box(-0.026, -0.016, -0.095, 0.022, 0.018, 0.054, "metal")
    build.box(-0.034, -0.020, -0.068, -0.046, 0.044, 0.056, "brass")
    build.box(-0.032, -0.022, -0.086, -0.074, 0.050, 0.084, "metal")
    h_pts = (
        Vector((-0.030, -0.018, 0.038)),
        Vector((-0.031, 0.002, 0.062)),
        Vector((-0.031, -0.006, 0.090)),
        Vector((-0.031, -0.024, 0.096)),
    )
    h_rings = [
        [
            p + Vector((-0.0045, -0.006, -0.0045)),
            p + Vector((0.0045, -0.006, -0.0045)),
            p + Vector((0.0045, 0.006, 0.0045)),
            p + Vector((-0.0045, 0.006, 0.0045)),
        ]
        for p in h_pts
    ]
    build.tube(h_rings, "metal")
    build.box(-0.035, -0.027, -0.038, -0.020, 0.085, 0.097, "bone")
    # Slender under-barrel wooden ramrod + brass tip extending cleanly toward the muzzle.
    build.tube(
        [circle_ring(-0.515, 0.030, 0.0045, sides=4), circle_ring(-0.790, 0.030, 0.0045, sides=4)],
        "wood",
    )
    build.tube(
        [circle_ring(-0.788, 0.030, 0.0065, sides=4), circle_ring(-0.812, 0.030, 0.0072, sides=4)],
        "brass",
    )


def _terror_bird_feathers(build):
    """Twin sculpted barred Terror Bird plumes tied beneath the forend leather thong."""
    # Each plume is a thin closed 4-sided diamond ribbon sweeping gently down and aft.
    plumes = (
        # Primary long scarlet-ochre Terror Bird plume (draping on the outward `-X` side).
        (
            (Vector((-0.014, -0.470, 0.012)), 0.004, 0.003),
            (Vector((-0.022, -0.452, -0.025)), 0.015, 0.0035),
            (Vector((-0.028, -0.424, -0.068)), 0.019, 0.0030),
            (Vector((-0.031, -0.390, -0.106)), 0.012, 0.0022),
            (Vector((-0.032, -0.365, -0.130)), 0.0025, 0.0015),
        ),
        # Secondary shorter companion plume fanned slightly backward & on `+X` side.
        (
            (Vector((0.014, -0.472, 0.012)), 0.004, 0.003),
            (Vector((0.020, -0.448, -0.020)), 0.013, 0.0032),
            (Vector((0.025, -0.415, -0.056)), 0.015, 0.0028),
            (Vector((0.027, -0.382, -0.088)), 0.009, 0.0020),
            (Vector((0.028, -0.360, -0.106)), 0.0022, 0.0014),
        ),
    )
    for spec in plumes:
        rings = []
        for idx, (pt, half_w, half_t) in enumerate(spec):
            p0 = spec[max(0, idx - 1)][0]
            p1 = spec[min(len(spec) - 1, idx + 1)][0]
            along = (p1 - p0).normalized()
            side = Vector((1.0, 0.0, 0.0))
            width_dir = along.cross(side).normalized()
            thick_dir = width_dir.cross(along).normalized()
            rings.append([
                pt - width_dir * half_w,
                pt - thick_dir * half_t,
                pt + width_dir * half_w,
                pt + thick_dir * half_t,
            ])
        build.tube(rings, "feather")


def mesh():
    """Complete Carabina de Explorador as one closed triangulated bmesh."""
    build = Builder()
    _stock(build)
    _bone_parts(build)
    _leather_wraps(build)
    _precision_barrel_and_sights(build)
    _brass_fittings_and_lever(build)
    _flintlock_and_ramrod(build)
    _terror_bird_feathers(build)
    return build.finish()
