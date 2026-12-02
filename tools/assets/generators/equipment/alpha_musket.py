"""Mosquete Cacador de Alfa (Alpha Hunter Musket): heavy big-game sniper musket.

Authoring space is Blender's (+Z up, front toward -Y, left toward +X) with the
origin at the right-hand grip behind the trigger, matching `socket_weapon_right`
and every humanoid ranged clip (`Aim`, `Shoot`, `Reload`, `RideAim`, `RideShoot`,
`RideReload`) without a per-pair offset.

Signature silhouette and crafting identity:
- Extra-long heavy octagonal-to-round darkened forged-iron sniper barrel with
  crowned muzzle and recessed hollow bore (~1.40 m total weapon length)
- Heavy sculpted tropical hardwood sniper buttstock with raised cheek comb,
  carved Tupi geometric inlays and thick curved Toxodon-bone buttplate
- Prominent ribbed Toxodon-bone armor plates reinforcing both barrel flanks
  and an under-forend bone recoil jaw
- Burnished frontier brass long-tube diopter sniper sight on twin brass mounts
  plus a raised brass hooded front sniper sight, heavy brass barrel bands and
  scrolled trigger guard
- Stitched Capybara-leather grip and forend wraps
- Side flintlock plate, brass flashpan, upright frizzen, cocked hammer and flint
- Full-length under-barrel wooden ramrod with flared brass rammer tip

All shells are closed, outward-wound and stay comfortably under the 800-tri budget.
"""

from math import tau

from mathutils import Vector

from .blunderbuss import Builder, circle_ring, rect_ring


def _heavy_stock(build):
    """Heavy big-game sniper buttstock with raised cheek comb and long armored forend."""
    # Stations from rear heavy butt (+Y) to forend nose (-Y): (y, z_bot, z_top, half_w)
    stations = (
        (0.312, -0.116, 0.020, 0.0235),  # heavy broad sniper buttstock
        (0.215, -0.088, 0.032, 0.0225),  # raised sniper cheek-comb flank (Tupi inlays!)
        (0.095, -0.048, 0.028, 0.0175),  # stout pistol-grip wrist
        (0.005, -0.030, 0.032, 0.0185),  # right-hand grip center (origin!)
        (-0.085, -0.018, 0.050, 0.0230), # reinforced heavy receiver bedding
        (-0.320, -0.004, 0.048, 0.0215), # support-hand forend
        (-0.635, 0.008, 0.046, 0.0185),  # elongated sniper forend nose
    )
    rings = [rect_ring(y, zb, zt, hw, bevel=0.005) for y, zb, zt, hw in stations]
    build.tube(rings, "wood")


def _toxodon_bone_armor(build):
    """Massive curved Toxodon-bone buttplate, lateral barrel armor plates and forend jaw."""
    # Thick armored curved Toxodon-bone buttplate with pronounced lower heel.
    butt = (
        (0.308, -0.118, 0.022, 0.0250),
        (0.334, -0.122, 0.017, 0.0242),
        (0.348, -0.110, 0.006, 0.0180),
    )
    build.tube([rect_ring(y, zb, zt, hw, bevel=0.0045) for y, zb, zt, hw in butt], "bone")

    # Twin prominent sculpted Toxodon-bone armor reinforcement plates hugging both flanks
    # of the heavy sniper barrel & upper forend (signature Alpha Hunter Musket silhouette!).
    for sign in (-1.0, 1.0):
        x_in = sign * 0.0155
        x_taper = sign * 0.0235
        x_outer = sign * 0.0305
        plate_spec = (
            (-0.340, 0.024, 0.068, x_in, x_taper),
            (-0.465, 0.020, 0.078, x_in, x_outer),
            (-0.620, 0.028, 0.070, x_in, x_taper),
        )
        rings = []
        for y, zb, zt, xi, xo in plate_spec:
            # Ordered ring in X-Z so outward winding stays consistent on both flanks.
            if sign > 0:
                rings.append([
                    Vector((xi, y, zb)),
                    Vector((xo, y, zb + 0.008)),
                    Vector((xo, y, zt - 0.008)),
                    Vector((xi, y, zt)),
                ])
            else:
                rings.append([
                    Vector((xo, y, zb + 0.008)),
                    Vector((xi, y, zb)),
                    Vector((xi, y, zt)),
                    Vector((xo, y, zt - 0.008)),
                ])
        build.tube(rings, "bone")

    # Under-forend carved Toxodon-bone heavy recoil lug / stabilizer jaw.
    jaw = (
        (-0.445, -0.014, 0.016, 0.0245),
        (-0.585, -0.004, 0.018, 0.0225),
    )
    build.tube([rect_ring(y, zb, zt, hw, bevel=0.004) for y, zb, zt, hw in jaw], "bone")


def _leather_wraps(build):
    """Stitched Capybara-leather grip wrap and support-hand forend sleeve."""
    bands = (
        (-0.024, 0.036, -0.032, 0.036, 0.0215),  # pistol grip leather wrap
        (-0.260, -0.348, -0.006, 0.052, 0.0242), # left support-hand leather wrap
    )
    for y0, y1, zb, zt, hw in bands:
        build.tube([rect_ring(y0, zb, zt, hw, bevel=0.005), rect_ring(y1, zb, zt, hw, bevel=0.005)], "leather")


def _long_sniper_barrel(build):
    """Extra-long octagonal-to-round darkened iron sniper barrel with crowned hollow bore."""
    zc = 0.058
    sides = 8
    phase = tau / (2 * sides)
    profile = (
        (0.018, 0.022, 0.022),    # heavy breech plug
        (-0.022, 0.0245, 0.0245), # thick octagonal breech reinforce
        (-0.415, 0.0205, 0.0205), # octagonal-to-round mid transition
        (-0.840, 0.0175, 0.0175), # extended long-range sniper tube
        (-1.046, 0.0172, 0.0172), # pre-crown waist
        (-1.072, 0.0205, 0.0205), # flared heavy crowned sniper muzzle
        (-1.070, 0.0122, 0.0122), # inner bore lip
        (-0.990, 0.0102, 0.0102), # deep recessed shadowed rifled bore
    )
    rings = [circle_ring(y, zc, rx, rz, sides=sides, phase=phase) for y, rx, rz in profile]
    build.tube(rings, "metal")


def _brass_sights_and_fittings(build):
    """Antique frontier brass sniper sight tube, ramped front sight fin, barrel bands and guard."""
    zc = 0.058
    scope_z = 0.099

    # Antique frontier burnished-brass long-tube diopter/spyglass sight mounted cleanly
    # atop the breech with recessed objective hood.
    scope_profile = (
        (-0.082, 0.0155, 0.0155),  # flared ocular eyepiece rim
        (-0.115, 0.0120, 0.0120),  # rear sight tube
        (-0.340, 0.0125, 0.0125),  # slender brass spyglass body
        (-0.388, 0.0172, 0.0172),  # flared front objective hood
        (-0.386, 0.0125, 0.0125),  # recessed inner rim
        (-0.355, 0.0112, 0.0112),  # recessed shadow aperture
    )
    build.tube([circle_ring(y, scope_z, rx, rz, sides=8) for y, rx, rz in scope_profile], "brass")

    # Twin sculpted brass bridge mounts securing the sight tube to the heavy barrel.
    build.box(-0.0082, 0.0082, -0.148, -0.124, 0.072, 0.094, "brass")
    build.box(-0.0082, 0.0082, -0.326, -0.302, 0.072, 0.094, "brass")

    # Sleek tapered brass sniper front sight fin near the crowned muzzle.
    front_sight = (
        (-0.992, 0.072, 0.080, 0.0050),
        (-1.018, 0.072, 0.099, 0.0042),
        (-1.038, 0.072, 0.078, 0.0034),
    )
    build.tube([rect_ring(y, zb, zt, hw, bevel=0.0012) for y, zb, zt, hw in front_sight], "brass")

    # Breech brass reinforce collar.
    build.tube(
        [circle_ring(-0.016, zc, 0.0265, 0.0265, sides=8), circle_ring(-0.048, zc, 0.0258, 0.0258, sides=8)],
        "brass",
    )
    # Heavy brass clamp band strapping the Toxodon-bone armor plates onto the barrel.
    build.tube(
        [
            rect_ring(-0.465, -0.008, 0.082, 0.0315, bevel=0.006),
            rect_ring(-0.495, -0.006, 0.082, 0.0315, bevel=0.006),
        ],
        "brass",
    )
    # Forend nose-cap brass ferrule + forward barrel band near muzzle.
    build.tube(
        [
            rect_ring(-0.620, 0.006, 0.080, 0.0255, bevel=0.0055),
            rect_ring(-0.652, 0.009, 0.079, 0.0245, bevel=0.0055),
        ],
        "brass",
    )
    # Scrolled heavy frontier brass trigger guard loop beneath the receiver.
    pts = (
        Vector((0.0, -0.092, -0.010)),
        Vector((0.0, -0.086, -0.056)),
        Vector((0.0, -0.034, -0.064)),
        Vector((0.0, 0.022, -0.054)),
        Vector((0.0, 0.046, -0.032)),
    )
    rings = []
    for i, p in enumerate(pts):
        nxt = pts[min(i + 1, len(pts) - 1)]
        prv = pts[max(i - 1, 0)]
        tangent = (nxt - prv).normalized()
        up = tangent.cross(Vector((1.0, 0.0, 0.0))).normalized()
        rings.append([
            p + Vector((-0.0085, 0.0, 0.0)) - up * 0.0045,
            p + Vector((0.0085, 0.0, 0.0)) - up * 0.0045,
            p + Vector((0.0085, 0.0, 0.0)) + up * 0.0045,
            p + Vector((-0.0085, 0.0, 0.0)) + up * 0.0045,
        ])
    build.tube(rings, "brass")
    # Forged iron sniper trigger blade.
    build.box(-0.0038, 0.0038, -0.040, -0.028, -0.046, -0.010, "metal")


def _flintlock_and_ramrod(build):
    """Side flintlock plate, brass flashpan, upright frizzen, cocked hammer and full ramrod."""
    build.box(-0.030, -0.019, -0.102, 0.024, 0.018, 0.058, "metal")
    build.box(-0.039, -0.024, -0.072, -0.048, 0.046, 0.060, "brass")
    build.box(-0.037, -0.026, -0.092, -0.078, 0.052, 0.088, "metal")
    h_pts = (
        Vector((-0.034, -0.020, 0.040)),
        Vector((-0.035, 0.002, 0.065)),
        Vector((-0.035, -0.006, 0.094)),
        Vector((-0.035, -0.026, 0.102)),
    )
    h_rings = [
        [
            p + Vector((-0.0048, -0.0065, -0.0048)),
            p + Vector((0.0048, -0.0065, -0.0048)),
            p + Vector((0.0048, 0.0065, 0.0048)),
            p + Vector((-0.0048, 0.0065, 0.0048)),
        ]
        for p in h_pts
    ]
    build.tube(h_rings, "metal")
    build.box(-0.039, -0.030, -0.042, -0.022, 0.090, 0.103, "bone")

    # Full-length under-barrel hardwood ramrod with gleaming flared brass rammer tip.
    build.tube(
        [circle_ring(-0.635, 0.031, 0.0052, sides=4), circle_ring(-1.015, 0.031, 0.0052, sides=4)],
        "wood",
    )
    build.tube(
        [circle_ring(-1.012, 0.031, 0.0075, sides=6), circle_ring(-1.042, 0.031, 0.0088, sides=6)],
        "brass",
    )


def mesh():
    """Complete Mosquete Cacador de Alfa as one closed triangulated bmesh."""
    build = Builder()
    _heavy_stock(build)
    _toxodon_bone_armor(build)
    _leather_wraps(build)
    _long_sniper_barrel(build)
    _brass_sights_and_fittings(build)
    _flintlock_and_ramrod(build)
    return build.finish()
