"""Bacamarte de Silex / Trabuco de Cacador: primitive frontier blunderbuss (ART-008, ART-010).

Authoring space is Blender's (+Z up, front toward -Y, left toward +X) with the
origin at the right-hand grip behind the trigger, matching `socket_weapon_right`
and every humanoid ranged clip (`Aim`, `Shoot`, `Reload`, `RideAim`, `RideShoot`,
`RideReload`) without a per-pair offset.

Signature silhouette and crafting identity:
- Heavy carved hardwood stock with Tupi stepped-diamond inlays
- Thick curved Toxodon-bone buttplate and under-forend bone reinforcement plate
- Stitched Capybara-leather grip and barrel-lashing wraps
- Short darkened forged-iron barrel flaring dramatically into a hollow bell muzzle
- Burnished frontier brass muzzle collar, mid-barrel band and heavy trigger guard
- Side-mounted flintlock plate, S-curved hammer gripping a flint stone, and frizzen
- Compact under-barrel wooden ramrod with brass tip

All shells are closed, outward-wound and stay comfortably under the 800-tri budget.
"""

from math import cos, sin, tau

import bmesh
from mathutils import Vector

from .firearm_texture import REGIONS


class Builder:
    """Accumulate closed shells into one bmesh sharing `firearm_texture.REGIONS`."""

    def __init__(self):
        self.mesh = bmesh.new()
        self.uv = self.mesh.loops.layers.uv.new("UVMap")

    def _face(self, verts, uvs):
        face = self.mesh.faces.new(verts)
        for loop, uv in zip(face.loops, uvs):
            loop[self.uv].uv = uv
        return face

    def tube(self, rings, region, closed_loop=False):
        """Join equal-length rings in order; cap open ends to keep a closed shell."""
        u0, v0, u1, v1 = REGIONS[region]
        count, sides = len(rings), len(rings[0])
        verts = [[self.mesh.verts.new(point) for point in ring] for ring in rings]
        spans = count if closed_loop else count - 1
        for i in range(spans):
            a, b = verts[i], verts[(i + 1) % count]
            for j in range(sides):
                k = (j + 1) % sides
                uvs = [
                    (u0 + (u1 - u0) * j / sides, v0 + (v1 - v0) * i / spans),
                    (u0 + (u1 - u0) * (j + 1) / sides, v0 + (v1 - v0) * i / spans),
                    (u0 + (u1 - u0) * (j + 1) / sides, v0 + (v1 - v0) * (i + 1) / spans),
                    (u0 + (u1 - u0) * j / sides, v0 + (v1 - v0) * (i + 1) / spans),
                ]
                self._face([a[j], a[k], b[k], b[j]], uvs)
        if not closed_loop:
            center = ((u0 + u1) * 0.5, (v0 + v1) * 0.5)
            self._face(list(reversed(verts[0])), [center] * sides)
            self._face(list(verts[-1]), [center] * sides)

    def box(self, x0, x1, y0, y1, z0, z1, region):
        rings = [
            [Vector((x0, y0, z0)), Vector((x1, y0, z0)), Vector((x1, y0, z1)), Vector((x0, y0, z1))],
            [Vector((x0, y1, z0)), Vector((x1, y1, z0)), Vector((x1, y1, z1)), Vector((x0, y1, z1))],
        ]
        self.tube(rings, region)

    def finish(self):
        bmesh.ops.recalc_face_normals(self.mesh, faces=list(self.mesh.faces))
        bmesh.ops.triangulate(self.mesh, faces=list(self.mesh.faces), quad_method="FIXED", ngon_method="EAR_CLIP")
        return self.mesh


def rect_ring(y, z_bot, z_top, half_w, bevel=0.0045):
    """Eight-sided chamfered rectangular cross-section in X-Z at station `y`."""
    w = max(half_w, bevel + 0.001)
    b = min(bevel, (z_top - z_bot) * 0.28)
    return [
        Vector((-w + b, y, z_bot)),
        Vector((w - b, y, z_bot)),
        Vector((w, y, z_bot + b)),
        Vector((w, y, z_top - b)),
        Vector((w - b, y, z_top)),
        Vector((-w + b, y, z_top)),
        Vector((-w, y, z_top - b)),
        Vector((-w, y, z_bot + b)),
    ]


def circle_ring(y, z_center, rx, rz=None, sides=10, x_center=0.0, phase=0.0):
    """Circular or elliptical ring perpendicular to the barrel axis (-Y)."""
    rz = rx if rz is None else rz
    return [
        Vector((x_center + cos(tau * k / sides + phase) * rx, y, z_center + sin(tau * k / sides + phase) * rz))
        for k in range(sides)
    ]


def _stock(build):
    """Chunky curved frontier blunderbuss buttstock and stout forend."""
    # Stations from rear butt (+Y) to front forend nose (-Y): (y, z_bot, z_top, half_w)
    stations = (
        (0.245, -0.098, 0.014, 0.023),   # thick flared butt end
        (0.155, -0.074, 0.020, 0.021),   # carved Tupi cheek zone
        (0.065, -0.044, 0.026, 0.018),   # grip wrist
        (0.005, -0.028, 0.032, 0.019),   # right-hand grip center (origin!)
        (-0.070, -0.016, 0.048, 0.024),  # heavy breech bedding
        (-0.195, -0.006, 0.046, 0.024),  # mid forend (support hand)
        (-0.345, 0.002, 0.046, 0.023),   # blunt forend nose behind bell flare
    )
    rings = [rect_ring(y, zb, zt, hw, bevel=0.0055) for y, zb, zt, hw in stations]
    build.tube(rings, "wood")


def _bone_parts(build):
    """Thick Toxodon-bone buttplate and carved bone reinforcement plaque under the forend."""
    butt = (
        (0.242, -0.100, 0.016, 0.0245),
        (0.268, -0.102, 0.012, 0.0235),
        (0.282, -0.092, 0.004, 0.0180),
    )
    build.tube([rect_ring(y, zb, zt, hw, bevel=0.0045) for y, zb, zt, hw in butt], "bone")
    # Toxodon-bone under-forend reinforcement jaw/guard.
    plaque = (
        (-0.240, -0.014, 0.012, 0.0265),
        (-0.325, -0.006, 0.016, 0.0255),
    )
    build.tube([rect_ring(y, zb, zt, hw, bevel=0.004) for y, zb, zt, hw in plaque], "bone")


def _leather_wraps(build):
    """Stitched Capybara-leather wraps on the grip, stock and forend lashing."""
    bands = (
        (0.175, 0.222, -0.088, 0.020, 0.0255),   # rear butt leather cuff
        (-0.024, 0.034, -0.032, 0.036, 0.0225),  # pistol grip leather wrap
        (-0.155, -0.235, -0.010, 0.052, 0.0270), # heavy forend barrel-lashing wrap
    )
    for y0, y1, zb, zt, hw in bands:
        build.tube([rect_ring(y0, zb, zt, hw, bevel=0.005), rect_ring(y1, zb, zt, hw, bevel=0.005)], "leather")


def _flared_barrel(build):
    """Iconic short dark forged-iron blunderbuss barrel with dramatic hollow trumpet bell."""
    zc = 0.062
    sides = 10
    # Outer profile from heavy breech (+0.015) -> slight waist -> massive flared bell (-0.495),
    # then folds inward along the lip to carve a genuine shadowed bore cavity!
    profile = (
        (0.018, 0.027, 0.027),   # rounded breech plug
        (-0.020, 0.030, 0.030),  # heavy breech reinforce
        (-0.140, 0.025, 0.025),  # mid barrel
        (-0.285, 0.023, 0.023),  # narrow waist before trumpet flare
        (-0.395, 0.033, 0.033),  # widening bell cone
        (-0.478, 0.051, 0.051),  # bold trumpet flare mouth
        (-0.496, 0.054, 0.054),  # thick rolled outer muzzle lip
        (-0.494, 0.041, 0.041),  # inner bore lip
        (-0.415, 0.020, 0.020),  # recessed hollow cannon bore!
    )
    rings = [circle_ring(y, zc, rx, rz, sides=sides) for y, rx, rz in profile]
    build.tube(rings, "metal")


def _brass_fittings(build):
    """Burnished frontier brass muzzle collar, barrel clamp band, breech ring and trigger guard."""
    zc = 0.062
    # Heavy hollow brass collar hugging the trumpet flare just behind the rolled muzzle lip
    # (`closed_loop=True` keeps the shell watertight without capping the hollow barrel bore!).
    build.tube(
        [
            circle_ring(-0.442, zc, 0.045, 0.045, sides=10),
            circle_ring(-0.482, zc, 0.055, 0.055, sides=10),
            circle_ring(-0.482, zc, 0.047, 0.047, sides=10),
            circle_ring(-0.442, zc, 0.037, 0.037, sides=10),
        ],
        "brass",
        closed_loop=True,
    )
    # Mid-barrel brass clamp binding barrel and forend together.
    build.tube(
        [
            rect_ring(-0.318, -0.003, 0.088, 0.028, bevel=0.007),
            rect_ring(-0.352, 0.000, 0.089, 0.028, bevel=0.007),
        ],
        "brass",
    )
    # Breech brass bolster ring.
    build.tube(
        [
            circle_ring(-0.018, zc, 0.0325, 0.0325, sides=8),
            circle_ring(-0.052, zc, 0.0315, 0.0315, sides=8),
        ],
        "brass",
    )
    # Curved heavy frontier brass trigger guard loop beneath the breech.
    pts = (
        Vector((0.0, -0.082, -0.008)),
        Vector((0.0, -0.074, -0.050)),
        Vector((0.0, -0.032, -0.058)),
        Vector((0.0, 0.010, -0.044)),
        Vector((0.0, 0.020, -0.020)),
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
    # Forged iron trigger blade.
    build.box(-0.004, 0.004, -0.038, -0.026, -0.044, -0.010, "metal")


def _flintlock_and_ramrod(build):
    """Side flintlock plate, cocked hammer gripping flint stone, frizzen pan, and ramrod."""
    # Right-side lock plate (outward-facing `-X` side when held in right hand).
    build.box(-0.031, -0.020, -0.095, 0.025, 0.020, 0.058, "metal")
    # Brass priming flashpan beside the breech.
    build.box(-0.040, -0.024, -0.068, -0.044, 0.048, 0.062, "brass")
    # Upright L-shaped frizzen steel strike plate in front of the pan.
    build.box(-0.038, -0.026, -0.088, -0.074, 0.054, 0.092, "metal")
    # Swept S-curved flintlock hammer/cock pulled back ready to strike.
    h_pts = (
        Vector((-0.035, -0.016, 0.040)),
        Vector((-0.036, 0.006, 0.064)),
        Vector((-0.036, -0.004, 0.096)),
        Vector((-0.036, -0.026, 0.104)),
    )
    h_rings = [
        [
            p + Vector((-0.005, -0.007, -0.005)),
            p + Vector((0.005, -0.007, -0.005)),
            p + Vector((0.005, 0.007, 0.005)),
            p + Vector((-0.005, 0.007, 0.005)),
        ]
        for p in h_pts
    ]
    build.tube(h_rings, "metal")
    # Chipped pale flint stone clamped inside the hammer jaws!
    build.box(-0.041, -0.031, -0.042, -0.022, 0.092, 0.106, "bone")
    # Compact under-barrel wooden loading ramrod + brass rammer head.
    build.tube(
        [circle_ring(-0.290, 0.018, 0.006, sides=4), circle_ring(-0.420, 0.018, 0.006, sides=4)],
        "wood",
    )
    build.tube(
        [circle_ring(-0.418, 0.018, 0.0085, sides=6), circle_ring(-0.442, 0.018, 0.010, sides=6)],
        "brass",
    )


def mesh():
    """Complete Bacamarte de Silex as one closed triangulated bmesh."""
    build = Builder()
    _stock(build)
    _bone_parts(build)
    _leather_wraps(build)
    _flared_barrel(build)
    _brass_fittings(build)
    _flintlock_and_ramrod(build)
    return build.finish()
