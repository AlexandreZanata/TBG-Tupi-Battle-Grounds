"""Besta Tupi: starter Tupi carbine-crossbow (ADR-0028, ART-008, ART-010).

Authoring space is Blender's (+Z up, front toward -Y, left toward +X) with the
origin at the right-hand grip behind the trigger, so `socket_weapon_right`
places it without a per-pair offset (ART-007-I02).

Modeled directly from the owner's Besta Tupi reference sheet:
- Carved hardwood carbine stock and grooved tiller rail
- Carved bone buttplate and recurved bone bow-limb tips
- Stitched leather grip, stock and prod wraps
- Forged dark iron lock receiver, trigger guard, trigger and front bracket
- Recurved iron-and-wood bow limbs (prod)
- Braided plant-fiber bowstring drawn to the receiver lock
- Loaded wooden bolt tipped with a forged leaf-shaped broadhead

Every part is a closed, outward-wound shell (ART-003-I01) sharing one 512 px
PBR atlas (Color + Normal + ORM with metallic mask on iron parts), staying
below the 800-triangle equipment budget.
"""

from math import cos, sin, tau

import bmesh
from mathutils import Vector

# Atlas regions (u0, v0, u1, v1) matched in `crossbow_texture.py`.
REGIONS = {
    "wood": (0.0, 0.5, 0.5, 1.0),
    "leather": (0.5, 0.5, 1.0, 1.0),
    "bone": (0.0, 0.0, 0.34, 0.5),
    "metal": (0.34, 0.0, 0.68, 0.5),
    "fiber": (0.68, 0.0, 1.0, 0.5),
}


class Builder:
    """Accumulate closed shells into one bmesh with a single UV layer."""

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
        """Axis-aligned closed hexahedron mapped cleanly onto `region`."""
        rings = [
            [Vector((x0, y0, z0)), Vector((x1, y0, z0)), Vector((x1, y0, z1)), Vector((x0, y0, z1))],
            [Vector((x0, y1, z0)), Vector((x1, y1, z0)), Vector((x1, y1, z1)), Vector((x0, y1, z1))],
        ]
        self.tube(rings, region)

    def finish(self):
        bmesh.ops.recalc_face_normals(self.mesh, faces=list(self.mesh.faces))
        bmesh.ops.triangulate(self.mesh, faces=list(self.mesh.faces), quad_method="FIXED", ngon_method="EAR_CLIP")
        return self.mesh


def _rect_ring(y, z_bot, z_top, half_w, bevel=0.004):
    """Six-sided chamfered rectangular cross-section in X-Z at station `y`."""
    w = max(half_w, bevel + 0.001)
    b = min(bevel, (z_top - z_bot) * 0.25)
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


def _oval_ring(center, side_vec, up_vec, rx, rz, sides=6):
    return [
        center + side_vec * (cos(tau * k / sides) * rx) + up_vec * (sin(tau * k / sides) * rz)
        for k in range(sides)
    ]


def _stock_and_tiller(build):
    """Carved wooden carbine buttstock transitioning cleanly into the tiller rail."""
    # Stations from rear butt (+Y) to front nose (-Y): (y, z_bot, z_top, half_w)
    stations = (
        (0.255, -0.088, 0.014, 0.020),   # rear buttstock before bone buttplate
        (0.165, -0.068, 0.018, 0.019),   # mid stock (carved Tupi geometric zone)
        (0.070, -0.044, 0.024, 0.017),   # wrist neck behind grip
        (0.010, -0.028, 0.028, 0.017),   # right-hand grip center (origin!)
        (-0.055, -0.016, 0.040, 0.020),  # receiver bedding under lock
        (-0.145, -0.004, 0.044, 0.021),  # rear forend
        (-0.285, 0.004, 0.045, 0.020),   # forward forend (left support hand)
        (-0.395, 0.008, 0.044, 0.022),   # prod block nose
    )
    rings = [_rect_ring(y, zb, zt, hw, bevel=0.005) for y, zb, zt, hw in stations]
    build.tube(rings, "wood")


def _buttplate(build):
    """Carved ivory-bone buttplate capping the rear of the wooden stock."""
    stations = (
        (0.252, -0.090, 0.016, 0.021),
        (0.274, -0.092, 0.013, 0.020),
        (0.286, -0.084, 0.006, 0.015),
    )
    rings = [_rect_ring(y, zb, zt, hw, bevel=0.004) for y, zb, zt, hw in stations]
    build.tube(rings, "bone")


def _leather_wraps(build):
    """Stitched leather reinforcement bands on the stock, grip and front collar."""
    bands = (
        (0.185, 0.235, -0.082, 0.019, 0.0225),   # rear stock strap wrap
        (-0.025, 0.032, -0.030, 0.035, 0.0215),  # pistol grip leather wrap
        (-0.330, -0.375, 0.004, 0.048, 0.0245),  # front tiller collar wrap
    )
    for y0, y1, zb, zt, hw in bands:
        rings = [
            _rect_ring(y0, zb, zt, hw, bevel=0.005),
            _rect_ring(y1, zb, zt, hw, bevel=0.005),
        ]
        build.tube(rings, "leather")


def _receiver_and_trigger(build):
    """Forged iron lock mechanism, trigger guard, trigger and front prod bracket."""
    # Main lock receiver housing on top of the stock above the grip.
    build.box(-0.023, 0.023, -0.082, 0.036, 0.038, 0.066, "metal")
    # Raised rear sight / bolt-retention yoke.
    build.box(-0.018, 0.018, 0.005, 0.032, 0.064, 0.078, "metal")
    # Front iron prod mounting stirrup / nose clamp.
    build.box(-0.028, 0.028, -0.405, -0.360, 0.004, 0.052, "metal")
    # Curved trigger guard loop beneath the receiver.
    pts = (
        Vector((0.0, -0.072, -0.006)),
        Vector((0.0, -0.068, -0.044)),
        Vector((0.0, -0.032, -0.052)),
        Vector((0.0, 0.004, -0.040)),
        Vector((0.0, 0.012, -0.018)),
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
    build.tube(rings, "metal")
    # Trigger blade inside the guard.
    build.box(-0.0035, 0.0035, -0.034, -0.024, -0.038, -0.008, "metal")


def _bow_limbs(build):
    """Recurved composite limbs: forged iron root -> leather wrap -> carved bone tips."""
    for sign in (1.0, -1.0):
        # Sweeping recurve centerline from front nose block outward & backward.
        # Points: (x, y, z, half_w_y, half_h_z)
        iron_pts = (
            (sign * 0.020, -0.382, 0.030, 0.020, 0.018),
            (sign * 0.095, -0.372, 0.030, 0.018, 0.016),
            (sign * 0.168, -0.335, 0.030, 0.015, 0.014),
        )
        wrap_pts = (
            (sign * 0.155, -0.342, 0.030, 0.018, 0.017),
            (sign * 0.212, -0.298, 0.030, 0.016, 0.015),
        )
        bone_pts = (
            (sign * 0.205, -0.304, 0.030, 0.013, 0.013),
            (sign * 0.258, -0.254, 0.030, 0.011, 0.011),
            (sign * 0.296, -0.208, 0.031, 0.0085, 0.009),
            (sign * 0.308, -0.194, 0.032, 0.0055, 0.006),
        )

        def limb_rings(spec):
            out = []
            for idx, (x, y, z, ry, rz) in enumerate(spec):
                p = Vector((x, y, z))
                p0 = Vector(spec[max(0, idx - 1)][:3])
                p1 = Vector(spec[min(len(spec) - 1, idx + 1)][:3])
                along = (p1 - p0).normalized()
                up = Vector((0.0, 0.0, 1.0))
                normal = up.cross(along).normalized()
                out.append([
                    p - normal * ry - up * rz,
                    p + normal * ry - up * rz,
                    p + normal * ry + up * rz,
                    p - normal * ry + up * rz,
                ])
            return out

        build.tube(limb_rings(iron_pts), "metal")
        build.tube(limb_rings(wrap_pts), "leather")
        build.tube(limb_rings(bone_pts), "bone")


def _bowstring(build):
    """Braided plant-fiber bowstring drawn from both bone tips to the receiver lock."""
    nock_l = Vector((0.296, -0.208, 0.034))
    lock = Vector((0.0, -0.056, 0.056))
    nock_r = Vector((-0.296, -0.208, 0.034))
    radius = 0.0042
    for start, end in ((nock_l, lock), (lock, nock_r)):
        axis = (end - start).normalized()
        up = Vector((0.0, 0.0, 1.0))
        side = axis.cross(up).normalized()
        uvec = side.cross(axis).normalized()
        build.tube(
            [_oval_ring(start, side, uvec, radius, radius, sides=4),
             _oval_ring(end, side, uvec, radius, radius, sides=4)],
            "fiber",
        )


def _loaded_bolt(build):
    """Wooden bolt resting along the top rail with a forged iron broadhead."""
    shaft_z = 0.056
    # Shaft from lock (-0.055) past prod nose (-0.435).
    shaft_rings = [
        _oval_ring(Vector((0.0, y, shaft_z)), Vector((1.0, 0.0, 0.0)), Vector((0.0, 0.0, 1.0)),
                   0.0052, 0.0052, sides=4)
        for y in (-0.052, -0.432)
    ]
    build.tube(shaft_rings, "wood")
    # Leaf-shaped forged iron broadhead tip (-0.425 to -0.520).
    head_rings = (
        (Vector((0.0, -0.424, shaft_z)), 0.007, 0.006),
        (Vector((0.0, -0.452, shaft_z)), 0.020, 0.005),
        (Vector((0.0, -0.520, shaft_z)), 0.0018, 0.0018),
    )
    rings = [
        [c + Vector((-rx, 0.0, 0.0)), c + Vector((0.0, 0.0, -rz)),
         c + Vector((rx, 0.0, 0.0)), c + Vector((0.0, 0.0, rz))]
        for c, rx, rz in head_rings
    ]
    build.tube(rings, "metal")


def mesh():
    """The complete Besta Tupi as one closed, triangulated bmesh with one UV layer."""
    build = Builder()
    _stock_and_tiller(build)
    _buttplate(build)
    _leather_wraps(build)
    _receiver_and_trigger(build)
    _bow_limbs(build)
    _bowstring(build)
    _loaded_bolt(build)
    return build.finish()
