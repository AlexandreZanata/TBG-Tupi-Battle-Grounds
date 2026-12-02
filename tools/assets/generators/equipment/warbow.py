"""Arco Longo de Ipe (Ipe Warbow): silent Tupi recurved hunting warbow.

Authoring space is Blender's (+Z up, front toward -Y, left toward +X) with the
origin at the right-hand string draw anchor (`socket_weapon_right`) and the bow
riser seated forward at `y = -0.265` (`socket_grip_left`), matching every
humanoid ranged clip (`Aim`, `Shoot`, `RideAim`, `RideShoot`) so the right hand
draws the braided string & fletched arrow while the extended left hand grips the
Capybara-leather riser wrap.

A 24-degree mounted-archer cant sweeps the lower recurved limb outward (`-X`) so
it clears Raptor and Carnotaurus saddles/necks cleanly while delivering a bold,
athletic silhouette from every camera angle.

Signature silhouette and crafting identity:
- Tall recurved golden-brown Ipe hardwood limbs with carved Tupi chevron bands
- Contoured stitched Capybara-leather riser grip and carved Toxodon-bone arrow shelf
- Braided plant-fiber sinew limb bindings and taut drawn braided bowstring
- Sculpted curved Toxodon-bone limb tip nocks (siyahs)
- Nocked Ipe hunting arrow with forged iron leaf-broadhead and triple barred
  Terror Bird feather fletchings

All shells are closed, outward-wound and stay comfortably under the 800-tri budget.
"""

from math import cos, radians, sin, tau

import bmesh
from mathutils import Vector

from .warbow_texture import REGIONS

# Mounted-archer cant in degrees: top limb tilts outward (-X) keeping the hunter's
# face and sightline 100% clear, while the compact cavalry lower limb clears the
# Raptor/Carnotaurus neck cleanly with daylight beneath the lower bone tip.
CANT_DEG = -16.0
CANT_RAD = radians(CANT_DEG)
BOW_UP = Vector((sin(CANT_RAD), 0.0, cos(CANT_RAD))).normalized()
BOW_SIDE = Vector((cos(CANT_RAD), 0.0, -sin(CANT_RAD))).normalized()
RISER_CENTER = Vector((0.0, -0.265, -0.008))


class Builder:
    """Accumulate closed shells into one bmesh sharing `warbow_texture.REGIONS`."""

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

    def finish(self):
        bmesh.ops.recalc_face_normals(self.mesh, faces=list(self.mesh.faces))
        bmesh.ops.triangulate(self.mesh, faces=list(self.mesh.faces), quad_method="FIXED", ngon_method="EAR_CLIP")
        return self.mesh


def _bow_point(arc_s, forward_y_offset):
    """Map (height along canted bow axis, offset toward -Y/+Y) into authoring space."""
    return RISER_CENTER + BOW_UP * arc_s + Vector((0.0, forward_y_offset, 0.0))


def _d_ring(center, normal_y, side_vec, half_w, half_thick, sides=8):
    """Smooth D-section warbow cross-section: flat-crowned back (-Y), rounded belly (+Y)."""
    pts = []
    for k in range(sides):
        angle = tau * k / sides
        ca, sa = cos(angle), sin(angle)
        # Flatten the bow back slightly while rounding the working belly.
        depth = sa * half_thick * (0.78 if sa < 0.0 else 1.15)
        pts.append(center + side_vec * (ca * half_w) + normal_y * depth)
    return pts


def _oval_ring(center, vec_a, vec_b, ra, rb, sides=6):
    return [
        center + vec_a * (cos(tau * k / sides) * ra) + vec_b * (sin(tau * k / sides) * rb)
        for k in range(sides)
    ]


def _frame_from_points(points, idx):
    """Compute local tangent along the bow limb and in-plane depth normal."""
    p0 = points[max(0, idx - 1)]
    p1 = points[min(len(points) - 1, idx + 1)]
    tangent = (p1 - p0).normalized()
    normal_y = tangent.cross(BOW_SIDE).normalized()
    return tangent, normal_y


def _ipe_stave(build):
    """Asymmetric cavalry-recurved Ipe warbow stave (15 stations, smooth 8-sided D-section)."""
    # (arc_s along canted bow axis, y_offset from riser center, half_width, half_depth)
    # Slightly shorter lower limb (-0.415) and longer sweeping upper limb (+0.520) follow
    # authentic mounted warbow ergonomics so the lower tip clears dinosaur necks cleanly.
    stave_spec = (
        (-0.365, 0.124, 0.0110, 0.0095),  # lower recurve transition into bone siyah
        (-0.332, 0.110, 0.0125, 0.0105),  # lower recurve knee
        (-0.275, 0.074, 0.0150, 0.0118),  # lower outer working limb
        (-0.205, 0.036, 0.0175, 0.0130),  # lower mid working limb
        (-0.138, 0.009, 0.0195, 0.0145),  # lower carved Tupi chevron zone
        (-0.082, -0.002, 0.0205, 0.0175), # lower riser fade
        (-0.040, -0.004, 0.0180, 0.0195), # lower grip waist
        (0.000, -0.005, 0.0175, 0.0200),  # riser center (left hand!)
        (0.055, -0.004, 0.0185, 0.0195),  # upper grip & arrow pass
        (0.105, -0.002, 0.0205, 0.0175),  # upper riser fade
        (0.195, 0.014, 0.0195, 0.0145),   # upper carved Tupi chevron zone
        (0.300, 0.050, 0.0175, 0.0130),   # upper mid working limb
        (0.400, 0.098, 0.0150, 0.0118),   # upper outer working limb
        (0.480, 0.140, 0.0125, 0.0105),   # upper recurve knee
        (0.520, 0.154, 0.0110, 0.0095),   # upper recurve transition into bone siyah
    )
    pts = [_bow_point(s, y_off) for s, y_off, _, _ in stave_spec]
    rings = []
    for idx, (_, _, hw, hd) in enumerate(stave_spec):
        _, normal_y = _frame_from_points(pts, idx)
        rings.append(_d_ring(pts[idx], normal_y, BOW_SIDE, hw, hd, sides=8))
    build.tube(rings, "wood")


def _riser_grip_and_bone_shelf(build):
    """Stitched Capybara-leather riser wrap, carved Toxodon-bone arrow shelf, and sinew bindings."""
    grip_spec = (
        (-0.074, -0.003, 0.0215, 0.0225),
        (-0.024, -0.005, 0.0205, 0.0235),
        (0.026, -0.005, 0.0205, 0.0235),
        (0.074, -0.003, 0.0215, 0.0225),
    )
    pts = [_bow_point(s, y_off) for s, y_off, _, _ in grip_spec]
    rings = []
    for idx, (_, _, hw, hd) in enumerate(grip_spec):
        _, normal_y = _frame_from_points(pts, idx)
        rings.append(_d_ring(pts[idx], normal_y, BOW_SIDE, hw, hd, sides=8))
    build.tube(rings, "leather")

    # Carved ivory-bone arrow-rest shelf seated on the archer's inner (+BOW_SIDE) riser
    # directly beneath the nocked arrow shaft.
    shelf_c = _bow_point(0.012, -0.004) + BOW_SIDE * 0.021
    shelf_rings = [
        _oval_ring(shelf_c + Vector((0.0, y, 0.0)), BOW_SIDE, BOW_UP, 0.012, 0.006, sides=4)
        for y in (-0.022, 0.018)
    ]
    build.tube(shelf_rings, "bone")

    # Four braided plant-fiber sinew binding collars reinforcing the riser fades & limb recurves.
    collars = (
        (-0.098, -0.072, 0.000, 0.0225, 0.0198),
        (0.082, 0.112, 0.000, 0.0225, 0.0198),
        (-0.352, -0.324, 0.112, 0.0145, 0.0125),
        (0.470, 0.502, 0.142, 0.0145, 0.0125),
    )
    for s0, s1, y_off, hw, hd in collars:
        p0, p1 = _bow_point(s0, y_off), _bow_point(s1, y_off)
        tangent = (p1 - p0).normalized()
        ny = tangent.cross(BOW_SIDE).normalized()
        build.tube([_oval_ring(p0, BOW_SIDE, ny, hw, hd, sides=6),
                    _oval_ring(p1, BOW_SIDE, ny, hw, hd, sides=6)], "fiber")


def _bone_siyah_tips(build):
    """Curved Toxodon ivory-bone limb tips (siyahs) with bold hooked recurve silhouette."""
    nocks = []
    for sign in (-1.0, 1.0):
        base_s = 0.520 if sign > 0 else -0.365
        y_base = 0.152 if sign > 0 else 0.122
        spec = (
            (base_s - sign * 0.012, y_base, 0.0125, 0.0110),
            (base_s + sign * 0.028, y_base + 0.010, 0.0112, 0.0102),
            (base_s + sign * 0.066, y_base - 0.006, 0.0090, 0.0084),  # forward recurve hook!
            (base_s + sign * 0.094, y_base - 0.026, 0.0050, 0.0050),  # tapered carved ivory finial
        )
        pts = [_bow_point(s, y_off) for s, y_off, _, _ in spec]
        rings = []
        for idx, (_, _, hw, hd) in enumerate(spec):
            _, ny = _frame_from_points(pts, idx)
            rings.append(_oval_ring(pts[idx], BOW_SIDE, ny, hw, hd, sides=6))
        build.tube(rings, "bone")
        nocks.append(pts[2])
    return nocks[0], nocks[1]


def _braided_bowstring(build, lower_nock, upper_nock):
    """Taut braided plant-fiber bowstring aligned squarely into the carved arrow nock."""
    draw_anchor = Vector((0.016, 0.014, 0.022))
    radius = 0.0040
    for start, end in ((lower_nock, draw_anchor), (draw_anchor, upper_nock)):
        axis = (end - start).normalized()
        side = axis.cross(Vector((0.0, -1.0, 0.0)))
        if side.length < 1e-4:
            side = Vector((1.0, 0.0, 0.0))
        else:
            side.normalize()
        uvec = side.cross(axis).normalized()
        build.tube(
            [_oval_ring(start, side, uvec, radius, radius, sides=4),
             _oval_ring(end, side, uvec, radius, radius, sides=4)],
            "fiber",
        )
    # Reinforced leather center string serving around the nock anchor.
    serv_up = (upper_nock - lower_nock).normalized()
    serv_side = serv_up.cross(Vector((0.0, -1.0, 0.0))).normalized()
    serv_fwd = serv_side.cross(serv_up).normalized()
    build.tube(
        [_oval_ring(draw_anchor - serv_up * 0.036, serv_side, serv_fwd, 0.0056, 0.0056, sides=4),
         _oval_ring(draw_anchor + serv_up * 0.036, serv_side, serv_fwd, 0.0056, 0.0056, sides=4)],
        "leather",
    )


def _terror_bird_arrow(build):
    """Nocked Ipe hunting arrow with forged iron leaf-broadhead and triple Terror Bird fletchings."""
    # Arrow rests cleanly on the inner carved bone shelf and meets the string anchor dead-center.
    arrow_x = 0.016
    arrow_z = 0.022
    side_x = Vector((1.0, 0.0, 0.0))
    up_z = Vector((0.0, 0.0, 1.0))

    # Slender tapered Ipe hardwood arrow shaft from right-hand nock (+0.012) to broadhead (-0.478).
    shaft_stations = ((0.012, 0.0046), (-0.240, 0.0052), (-0.476, 0.0048))
    build.tube(
        [_oval_ring(Vector((arrow_x, y, arrow_z)), side_x, up_z, r, r, sides=6) for y, r in shaft_stations],
        "wood",
    )

    # Carved ivory-bone arrow nock seated onto the braided bowstring.
    build.tube(
        [_oval_ring(Vector((arrow_x, 0.025, arrow_z)), side_x, up_z, 0.0058, 0.0062, sides=4),
         _oval_ring(Vector((arrow_x, 0.006, arrow_z)), side_x, up_z, 0.0052, 0.0054, sides=4)],
        "bone",
    )

    # Sinew fletching whip-finish collar wraps fore and aft of the feathers.
    for y0, y1 in ((-0.012, -0.026), (-0.154, -0.168)):
        build.tube(
            [_oval_ring(Vector((arrow_x, y0, arrow_z)), side_x, up_z, 0.0060, 0.0060, sides=4),
             _oval_ring(Vector((arrow_x, y1, arrow_z)), side_x, up_z, 0.0060, 0.0060, sides=4)],
            "fiber",
        )

    # Wicked leaf-shaped forged-iron broadhead with ferrule collar (-0.466 to -0.576).
    build.tube(
        [_oval_ring(Vector((arrow_x, -0.464, arrow_z)), side_x, up_z, 0.0068, 0.0068, sides=4),
         _oval_ring(Vector((arrow_x, -0.484, arrow_z)), side_x, up_z, 0.0064, 0.0064, sides=4)],
        "metal",
    )
    head_spec = (
        (Vector((arrow_x, -0.478, arrow_z)), 0.0075, 0.0055),
        (Vector((arrow_x, -0.508, arrow_z)), 0.0215, 0.0048),  # flared razor barbs!
        (Vector((arrow_x, -0.576, arrow_z)), 0.0018, 0.0018),  # needle point
    )
    head_rings = [
        [c - side_x * rx, c - up_z * rz, c + side_x * rx, c + up_z * rz]
        for c, rx, rz in head_spec
    ]
    build.tube(head_rings, "metal")

    # Triple sculpted barred Terror Bird feather fletchings at 120-degree radial spacing!
    for angle_deg in (90.0, 210.0, 330.0):
        ang = radians(angle_deg)
        rad_dir = Vector((cos(ang), 0.0, sin(ang)))
        tan_dir = Vector((-sin(ang), 0.0, cos(ang)))
        # Bold parabolic Terror Bird hunting vanes sweeping crisply from the shaft.
        vane_spec = (
            (-0.156, 0.0055, 0.0020, 0.0018),
            (-0.124, 0.0185, 0.0135, 0.0022),
            (-0.062, 0.0240, 0.0190, 0.0022),
            (-0.022, 0.0200, 0.0150, 0.0018),
            (-0.014, 0.0060, 0.0020, 0.0015),
        )
        rings = []
        for y, r_mid, half_h, half_t in vane_spec:
            center = Vector((arrow_x, y, arrow_z)) + rad_dir * r_mid
            rings.append([
                center - rad_dir * half_h,
                center - tan_dir * half_t,
                center + rad_dir * half_h,
                center + tan_dir * half_t,
            ])
        build.tube(rings, "feather")


def mesh():
    """Complete Arco Longo de Ipe as one closed triangulated bmesh."""
    build = Builder()
    _ipe_stave(build)
    _riser_grip_and_bone_shelf(build)
    lower_nock, upper_nock = _bone_siyah_tips(build)
    _braided_bowstring(build, lower_nock, upper_nock)
    _terror_bird_arrow(build)
    return build.finish()
