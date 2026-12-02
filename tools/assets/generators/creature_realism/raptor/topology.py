"""Controlled quad-flow BMesh anatomical cage for the refined Raptor (CR01 / CR03).

Builds a 100% closed, symmetrical, outward-wound quad manifold directly in
Blender BMesh with dedicated anatomical edge loops around:
  - recessed orbital eye sockets & concentric eyelids
  - recessed teardrop nostrils
  - articulated upper maxilla + vaulted palate + lower mandible + oral floor + cheek rictus
  - S-curve neck, saddle contact waist, seamless pelvis-to-caudofemoralis tail root
  - stitched 16-loop hindlimbs (3 knee loops, 3 ankle loops, foot pad, digits II/III/IV + hallux)
  - stitched 10-loop forelimbs (3 elbow loops, palm, 3 inward-facing avian fingers)

Semantic face/vertex region tags are preserved as integer layers on the mesh so
subsequent sculpting, UV seams, shader masks and skin weights know exact
anatomical boundaries (such as outer lip vs inner oral cavity) without heuristic leaks.
"""

from math import cos, pi, radians, sin, tau
import bmesh
import bpy
from mathutils import Matrix, Quaternion, Vector

from .anatomy import AXIAL_STATIONS, arm_stations, leg_stations, rostrum_y, shaped_ring_offset


# Semantic region IDs stored in custom BMesh face layer `cr_region`.
REGION_BODY = 0
REGION_HEAD = 1
REGION_JAW = 2
REGION_ORAL_UPPER = 3
REGION_ORAL_LOWER = 4
REGION_ORAL_THROAT = 5
REGION_EYELID = 6
REGION_NOSTRIL = 7
REGION_LEG_L = 8
REGION_LEG_R = 9
REGION_FOOT_L = 10
REGION_FOOT_R = 11
REGION_ARM_L = 12
REGION_ARM_R = 13
REGION_TAIL = 14

SPINE_SIDES = 32  # 0=dorsal midline, 1..15=left (+X), 16=ventral midline, 17..31=right (-X)
SKULL_SIDES = 24  # 13 outer upper arc + 11 internal palate/throat bridge
JAW_SIDES = 24    # 13 outer lower arc + 11 internal oral-floor/throat bridge


def _smoothstep(a, b, x):
    t = max(0.0, min(1.0, (x - a) / max(b - a, 1e-8)))
    return t * t * (3.0 - 2.0 * t)


def _new_face(bm, verts, region_layer, region_id):
    """Create a quad/polygon and tag its semantic region."""
    f = bm.faces.new(verts)
    f[region_layer] = region_id
    return f


def _ring_points_axial(cy, cz, rx, rz_top, rz_bot, pitch_deg, shape):
    """Generate `SPINE_SIDES` symmetric points around an axial spine station."""
    rot = Quaternion(Vector((1.0, 0.0, 0.0)), radians(pitch_deg))
    pts = []
    for k in range(SPINE_SIDES):
        angle = tau * k / SPINE_SIDES
        x, z = shaped_ring_offset(angle, rx, rz_top, rz_bot, **shape)
        # Rotate vertical section slightly around X to align with curved spine/neck.
        p = rot @ Vector((x, 0.0, z))
        pts.append(Vector((p.x, cy + p.y, cz + p.z)))
    return pts


def _bridge_rings(bm, ring_a, ring_b, region_layer, region_id):
    """Bridge two equal-length closed vertex loops with quads."""
    n = len(ring_a)
    faces = []
    for k in range(n):
        kn = (k + 1) % n
        faces.append(_new_face(bm, (ring_a[k], ring_a[kn], ring_b[kn], ring_b[k]), region_layer, region_id))
    return faces


def _cap_tail_tip(bm, ring, tip_y, tip_z, region_layer):
    """Close the tail tip cleanly using symmetric quads (no star pole)."""
    # Shrink one tight rounded tip ring first, then pair k with N-k across X=0.
    n = len(ring)
    inner = []
    for v in ring:
        p = Vector((v.co.x * 0.42, tip_y - 0.012, tip_z + (v.co.z - tip_z) * 0.45))
        inner.append(bm.verts.new(p))
    _bridge_rings(bm, inner, ring, region_layer, REGION_TAIL)
    # Pair left (1..n/2-1) and right (n-1..n/2+1) into clean quads; tiny dorsal/ventral end tris.
    half = n // 2
    _new_face(bm, (inner[0], inner[n - 1], inner[1]), region_layer, REGION_TAIL)
    for k in range(1, half - 1):
        _new_face(bm, (inner[k], inner[n - k], inner[n - k - 1], inner[k + 1]), region_layer, REGION_TAIL)
    _new_face(bm, (inner[half - 1], inner[half + 1], inner[half]), region_layer, REGION_TAIL)


def _extract_patch_loop(bm, grid_rings, r0, r1, c0, c1, face_lookup):
    """Delete an interior rectangular grid of quads and return the ordered boundary loop.

    `grid_rings[r][c]` gives the vertex at ring `r`, column `c`.
    Deletes faces covering rings `[r0, r1)` and columns `[c0, c1)`.
    Returns boundary vertices ordered around the hole perimeter.
    """
    to_del = []
    for r in range(r0, r1):
        for c in range(c0, c1):
            f = face_lookup.get((r, c))
            if f is not None and f.is_valid:
                to_del.append(f)
    bmesh.ops.delete(bm, geom=to_del, context="FACES_ONLY")
    # Also delete orphaned interior vertices inside (r0+1..r1-1, c0+1..c1-1).
    interior = []
    for r in range(r0 + 1, r1):
        for c in range(c0 + 1, c1):
            v = grid_rings[r][c % SPINE_SIDES]
            if v.is_valid and not v.link_faces:
                interior.append(v)
    if interior:
        bmesh.ops.delete(bm, geom=interior, context="VERTS")
    # Walk perimeter clockwise/counterclockwise consistently:
    # top edge (r0, c0..c1), right edge (r0+1..r1, c1), bottom edge (r1, c1-1..c0), left edge (r1-1..r0+1, c0).
    loop = []
    for c in range(c0, c1 + 1):
        loop.append(grid_rings[r0][c % SPINE_SIDES])
    for r in range(r0 + 1, r1 + 1):
        loop.append(grid_rings[r][c1 % SPINE_SIDES])
    for c in range(c1 - 1, c0 - 1, -1):
        loop.append(grid_rings[r1][c % SPINE_SIDES])
    for r in range(r1 - 1, r0, -1):
        loop.append(grid_rings[r][c0 % SPINE_SIDES])
    return loop


def _align_loop_to_ring(loop_verts, target_pts):
    """Find best cyclic shift and orientation matching `loop_verts` to `target_pts` (minimum twist)."""
    n = len(loop_verts)
    best_cost = 1e18
    best_pts = target_pts
    for rev in (False, True):
        cand = list(reversed(target_pts)) if rev else list(target_pts)
        for shift in range(n):
            shifted = cand[shift:] + cand[:shift]
            cost = sum((v.co - p).length_squared for v, p in zip(loop_verts, shifted))
            if cost < best_cost:
                best_cost = cost
                best_pts = shifted
    return best_pts


def _limb_ring_points(center, axis_dir, side, n_verts, rx_lat, ry_ap, front_ridge=0.0, rear_bulge=0.0):
    """Build an anatomically shaped limb cross-section perpendicular to `axis_dir`."""
    u = axis_dir.normalized()
    # Anterior direction (-Y projected perpendicular to limb axis).
    ant_hint = Vector((0.0, -1.0, 0.0))
    if abs(ant_hint.dot(u)) > 0.92:
        ant_hint = Vector((0.0, 0.0, 1.0))
    fwd = (ant_hint - u * ant_hint.dot(u)).normalized()
    lat = u.cross(fwd).normalized()
    if lat.x * side < 0.0:
        lat = -lat
    pts = []
    for k in range(n_verts):
        a = tau * k / n_verts
        ca = cos(a)  # +1 = anterior (front), -1 = posterior (back)
        sa = sin(a)  # +1 = lateral (outer), -1 = medial (inner)
        r_ap = ry_ap * (1.0 + front_ridge * max(0.0, ca) ** 2.2 + rear_bulge * max(0.0, -ca) ** 2.0)
        # Slightly flatter medial thigh/shin surface so legs clear smoothly.
        r_lat = rx_lat * (1.04 if sa >= 0.0 else 0.90)
        p = center + fwd * (ca * r_ap) + lat * (sa * r_lat)
        pts.append(p)
    return pts


def _build_skull_and_jaw(bm, occiput_ring, region_layer):
    """Split the 32-vert occiput cleanly into sculpted Upper Skull (24) & Lower Jaw (24).

    Occiput ring `k = 0..31`:
      - Upper outer arc: `k = 24..31, 0, 1..8` (17 verts; k=8 left cheek, k=24 right cheek)
      - Lower outer arc: `k = 8, 9..16..23, 24` (17 verts; k=16 throat midline)
    We bridge an internal pharynx row of `7` vertices (`p1..p7`) between `k=8` and `k=24`:
      - Upper loop = `k=0..8` (9) + `p1..p7` (7) + `k=24..31` (8) = **24 vertices**!
      - Lower loop = `k=8` (1) + `p1..p7` (7) + `k=24..9` (16) = **24 vertices**!
    Every edge on the pharynx bridge has exact valence 2 -> 100% closed quad manifold!
    """
    # Place the internal pharynx crease inside the back of the mouth (behind jaw hinge).
    pharynx = []
    left_c = occiput_ring[8].co
    right_c = occiput_ring[24].co
    for i in range(1, 8):
        t = i / 8.0  # 0 = left cheek (k=8), 1 = right cheek (k=24)
        # Smooth arch recessed slightly inward & backward into the throat pocket.
        x = left_c.x * (1.0 - t) + right_c.x * t
        arch = sin(pi * t)
        y = -0.828 + 0.022 * arch
        z = 1.568 + 0.014 * arch
        pharynx.append(bm.verts.new(Vector((x, y, z))))

    # Upper skull loop (24 verts):
    # idx 0 = dorsal midline (k=0), 1..8 = left cranium/cheek (k=1..8),
    # 9..15 = internal palate left-to-right (p1..p7, idx 12 = palate midline!),
    # 16..23 = right cheek/cranium (k=24..31).
    upper_start = [occiput_ring[k] for k in range(0, 9)] + pharynx + [occiput_ring[k] for k in range(24, 32)]

    # Lower jaw loop (24 verts):
    # idx 0 = oral floor midline (p4), 1..3 = left oral floor (p3, p2, p1), 4 = left mouth corner (k=8),
    # 5..11 = left mandible outer wall (k=9..15), 12 = chin/throat ventral midline (k=16),
    # 13..19 = right mandible outer wall (k=17..23), 20 = right mouth corner (k=24),
    # 21..23 = right oral floor (p7, p6, p5).
    lower_start = (
        [pharynx[3], pharynx[2], pharynx[1], pharynx[0], occiput_ring[8]]
        + [occiput_ring[k] for k in range(9, 25)]
        + [pharynx[6], pharynx[5], pharynx[4]]
    )

    # Carry a raised nasal bridge into a blunt premaxilla and a deep cheek.
    # Preserve the existing stations around the inset loops and the jaw pivot.
    upper_stations = [
        ("cr_post",   -0.805, 1.769, 1.579, 0.079, 0.102, 0.010, 0.000, 0.036),
        ("cr_temp",   -0.862, 1.794, 1.568, 0.090, 0.117, 0.021, 0.000, 0.043),
        ("cr_orb_b",  -0.912, 1.798, 1.567, 0.094, 0.110, 0.025, 0.000, 0.046),
        ("cr_orb_m",  -0.958, 1.796, 1.564, 0.090, 0.104, 0.027, 0.000, 0.046),
        ("cr_orb_f",  -1.004, 1.778, 1.561, 0.078, 0.094, 0.024, 0.004, 0.043),
        ("sn_ant_b",  -1.055, 1.752, 1.553, 0.069, 0.084, 0.015, 0.011, 0.038),
        ("sn_ant_m",  -1.110, 1.736, 1.542, 0.059, 0.074, 0.009, 0.011, 0.034),
        ("sn_ant_f",  -1.164, 1.725, 1.536, 0.054, 0.067, 0.005, 0.008, 0.029),
        ("sn_nar_b",  -1.214, 1.715, 1.533, 0.050, 0.062, 0.002, 0.005, 0.024),
        ("sn_nar_m",  -1.260, 1.701, 1.532, 0.048, 0.058, 0.000, 0.000, 0.019),
        ("sn_premax", -1.302, 1.679, 1.532, 0.044, 0.053, 0.000, 0.000, 0.014),
        ("sn_tip",    -1.335, 1.635, 1.535, 0.033, 0.040, 0.000, 0.000, 0.009),
    ]

    upper_rings = [upper_start]
    upper_face_grid = {}  # (ring_idx, col_idx) -> face for eye/nostril socket insertion!
    for r_idx, (tag, y, z_top, z_lip, w_top, w_lip, brow, ant_in, vault) in enumerate(upper_stations):
        pts = [None] * 24
        # Dorsal midline (0)
        pts[0] = Vector((0.0, y, z_top))
        # Left outer cranial profile (cols 1..8: dorsal ridge -> brow -> cheek/antorbital -> maxilla -> lip edge)
        # Normalized vertical drop fractions from roof (0) to lip edge (1):
        fracs = (0.04, 0.14, 0.28, 0.44, 0.62, 0.78, 0.91, 1.00)
        w_prof = (0.34, 0.68, 0.92, 0.98, 0.96, 0.98, 1.00, 0.97)
        for j in range(1, 9):
            f = fracs[j - 1]
            # Interpolate width from narrow nasal bridge (top) to wider maxillary shelf (lip).
            w_base = (w_top * (1.0 - f) + w_lip * f) * w_prof[j - 1]
            # Supraorbital / lacrimal brow crest jutting outward at col 2..3!
            if j in (2, 3):
                w_base += brow * (1.0 if j == 2 else 0.75)
            # Antorbital fenestra hollow carving inward on snout cheek at cols 4..5!
            if j in (4, 5):
                w_base -= ant_in * (1.0 if j == 4 else 0.75)
            # Crisp maxillary lip shelf jutting out slightly at cols 7..8!
            if j == 7:
                w_base += 0.0025
            z = z_top * (1.0 - f) + z_lip * f
            # Brow arch lifts slightly over col 2.
            if j == 2:
                z += brow * 0.42
            # Subtle forward curve of lip arch near snout tip.
            y_off = -0.006 * (1.0 - f) if tag in ("sn_premax", "sn_tip") else 0.0
            pts[j] = Vector((w_base, y + y_off, z))
            pts[24 - j] = Vector((-w_base, y + y_off, z))

        # Internal palate & gingival gum ridge (cols 9..15; col 12 = palate midline!)
        # col 9 = left gingival inner gum wall, col 10 = gum-palate trough, col 11..12 = vaulted hard palate!
        inner_lip_w = max(0.005, w_lip * 0.84)
        palate_specs = (
            (9,   0.86, 0.22),   # inner maxillary gum rim (left)
            (10,  0.60, 0.58),   # tooth socket / gum ridge inner slope
            (11,  0.30, 0.92),   # vaulted palate arch
            (12,  0.00, 1.00),   # palatal midline roof
        )
        for col, wx, vz in palate_specs:
            px = inner_lip_w * wx
            pz = z_lip + vault * vz
            pts[col] = Vector((px, y, pz))
            if col != 12:
                pts[24 - col] = Vector((-px, y, pz))

        ring = [bm.verts.new(p) for p in pts]
        prev = upper_rings[-1]
        for k in range(24):
            kn = (k + 1) % 24
            # Exterior skull faces vs interior oral palate faces!
            if 8 <= k <= 15:
                reg = REGION_ORAL_THROAT if r_idx == 0 else REGION_ORAL_UPPER
            else:
                reg = REGION_HEAD
            f = _new_face(bm, (prev[k], prev[kn], ring[kn], ring[k]), region_layer, reg)
            upper_face_grid[(r_idx, k)] = f
        upper_rings.append(ring)

    # Close snout tip cleanly (24-vert ring -> symmetric pairs across X=0).
    tip = upper_rings[-1]
    tip_front = [bm.verts.new(Vector((v.co.x * 0.60, v.co.y - 0.012, v.co.z * 0.84 + 1.553 * 0.16))) for v in tip]
    for k in range(24):
        kn = (k + 1) % 24
        reg = REGION_ORAL_UPPER if 8 <= k <= 15 else REGION_HEAD
        _new_face(bm, (tip[k], tip[kn], tip_front[kn], tip_front[k]), region_layer, reg)
    _new_face(bm, (tip_front[0], tip_front[1], tip_front[23]), region_layer, REGION_HEAD)
    for k in range(1, 11):
        reg = REGION_ORAL_UPPER if k >= 8 else REGION_HEAD
        _new_face(bm, (tip_front[k], tip_front[k + 1], tip_front[23 - k], tip_front[24 - k]), region_layer, reg)
    _new_face(bm, (tip_front[11], tip_front[12], tip_front[13]), region_layer, REGION_ORAL_UPPER)

    # Recalculate outward normals BEFORE eye-socket & nostril insets so `depth` signs are exact!
    bmesh.ops.recalc_face_normals(bm, faces=list(bm.faces))

    # --- REAL RECESSED 3D EYE SOCKETS & CONCENTRIC EYELID RINGS (Left & Right!) ---
    # Align socket strictly to exact eyeball center (±0.062, -0.942, 1.716), radius 0.027 m!
    # r_idx = 2, 3 spans y = -0.862 -> -0.958, cols 3..4 on left (19..20 on right) sit right over the orbit!
    for side, cols in ((1, (3, 4)), (-1, (19, 20))):
        eye_faces = [upper_face_grid[(r, c)] for r in (2, 3) for c in cols if upper_face_grid[(r, c)].is_valid]
        eye_center = Vector((side * 0.062, -0.942, 1.716))
        # First center the 2x2 orbital patch around eye_center so eyelids wrap symmetrically!
        outer_verts = {v for f in eye_faces for v in f.verts}
        # Find the central interior vertex shared by all 4 faces and place it dead-center on the eye!
        center_v = [v for v in outer_verts if sum(1 for f in v.link_faces if f in eye_faces) == 4]
        if center_v:
            center_v[0].co = Vector((eye_center.x + side * 0.022, eye_center.y, eye_center.z))
        # Shape outer orbital ring smoothly around eye_center (~0.036 m radius)
        for v in outer_verts:
            if center_v and v == center_v[0]:
                continue
            rel = v.co - eye_center
            mag = max((rel.y * rel.y + rel.z * rel.z) ** 0.5, 1e-4)
            dy, dz = rel.y / mag, rel.z / mag
            # Fierce overhanging upper brow arch & sculpted zygomatic lower orbital rim!
            r_outer = 0.038 if dz > 0.2 else 0.034
            brow_lift = 0.005 * max(0.0, dz)
            v.co.y = eye_center.y + dy * r_outer * 1.18
            v.co.z = eye_center.z + dz * r_outer * 0.90 + brow_lift
            v.co.x = eye_center.x + side * (0.026 if dz > 0.35 else 0.021)

        # Pass 1: Sculpted fleshy outer eyelid ridge wrapping smoothly over the eyeball!
        res1 = bmesh.ops.inset_region(bm, faces=eye_faces, thickness=0.0075, depth=0.0048,
                                      use_boundary=True, use_even_offset=True)
        for f in res1["faces"]:
            f[region_layer] = REGION_EYELID
        # Round the outer eyelid fold cleanly around eye_center (eliminates straight anterior vertical edge!)
        mid_verts = {v for f in eye_faces for v in f.verts}
        for v in mid_verts:
            if center_v and v == center_v[0]:
                continue
            rel = v.co - eye_center
            mag = max((rel.y * rel.y + rel.z * rel.z) ** 0.5, 1e-4)
            dy, dz = rel.y / mag, rel.z / mag
            v.co.y = eye_center.y + dy * 0.0305 * 1.18
            v.co.z = eye_center.z + dz * 0.0255 + 0.003 * max(0.0, dz)
            v.co.x = eye_center.x + side * (0.0245 if dz > 0.2 else 0.0218)
        # Pass 2: Inner eyelid lip margin hugging the eyeball dome (~0.022 m predatory almond opening!)
        res2 = bmesh.ops.inset_region(bm, faces=eye_faces, thickness=0.0065, depth=-0.0030,
                                      use_boundary=True, use_even_offset=True)
        for f in res2["faces"]:
            f[region_layer] = REGION_EYELID
        rim_verts = {v for f in eye_faces for v in f.verts}
        for v in rim_verts:
            if center_v and v == center_v[0]:
                continue
            rel = v.co - eye_center
            mag = max((rel.y * rel.y + rel.z * rel.z) ** 0.5, 1e-4)
            dy, dz = rel.y / mag, rel.z / mag
            # Smooth teardrop-almond predatory aperture: front tear duct tapers gently forward!
            scowl = -0.0045 * max(0.0, -dy) * max(0.0, dz)
            tear_taper = 0.0032 * max(0.0, -dy) ** 2
            v.co.y = eye_center.y + dy * (0.0245 * 1.18) - tear_taper
            v.co.z = eye_center.z + dz * 0.0180 + scowl
            v.co.x = eye_center.x + side * (0.0218 if dz > 0.2 else 0.0192)
        # Pass 3: Deep recessed dark orbital socket cup tucked cleanly BEHIND the eyeball!
        res3 = bmesh.ops.inset_region(bm, faces=eye_faces, thickness=0.005, depth=-0.016,
                                      use_boundary=True, use_even_offset=True)
        for f in res3["faces"]:
            f[region_layer] = REGION_EYELID
        for f in eye_faces:
            f[region_layer] = REGION_EYELID
            for v in f.verts:
                v.co.x = eye_center.x - side * 0.016

    # Recess each naris on a six-vertex perimeter so it reads as an oblique oval.
    for side, col in ((1, 3), (-1, 20)):
        faces = [upper_face_grid[(row, col)] for row in (8, 9)]
        center = (faces[0].calc_center_median() + faces[1].calc_center_median()) * 0.5
        inset = bmesh.ops.inset_region(bm, faces=faces, thickness=0.004, depth=0.0,
                                      use_boundary=True, use_even_offset=True)
        for face in inset["faces"]:
            face[region_layer] = REGION_NOSTRIL
        for vertex in {v for face in faces for v in face.verts}:
            delta = vertex.co - center
            dy, dz = delta.y / 0.039, delta.z / 0.012
            radius = max((dy * dy + dz * dz) ** 0.5, 1e-4)
            vertex.co.y = center.y + 0.022 * dy / radius
            vertex.co.z = center.z + (0.0085 * dz + 0.0045 * dy) / radius
            vertex.co.x -= side * 0.0025
        pit = bmesh.ops.inset_region(bm, faces=faces, thickness=0.0034, depth=-0.0065,
                                    use_boundary=True, use_even_offset=True)
        for face in [*pit["faces"], *faces]:
            face[region_layer] = REGION_NOSTRIL

    # A deep angular heel carries the lower edge into a stronger, rounded dentary.
    # The narrower lower tooth arcade interlocks inside the upper lips in rest pose.
    lower_stations = [
        ("jw_hinge",  -0.835, 1.563, 1.458, 0.104, 0.071, 0.032),
        ("jw_surang", -0.895, 1.566, 1.444, 0.103, 0.077, 0.035),
        ("jw_mid_b",  -0.960, 1.562, 1.457, 0.097, 0.071, 0.036),
        ("jw_mid",    -1.028, 1.555, 1.465, 0.085, 0.058, 0.034),
        ("jw_dent_b", -1.096, 1.544, 1.470, 0.073, 0.050, 0.030),
        ("jw_dent_m", -1.162, 1.537, 1.472, 0.065, 0.045, 0.024),
        ("jw_dent_f", -1.224, 1.533, 1.473, 0.059, 0.042, 0.018),
        ("jw_chin",   -1.280, 1.532, 1.477, 0.051, 0.036, 0.013),
        ("jw_tip",    -1.333, 1.535, 1.490, 0.035, 0.027, 0.008),
    ]

    lower_rings = [lower_start]
    for r_idx, (tag, y, z_lip, z_bot, w_lip, w_bot, depth) in enumerate(lower_stations):
        pts = [None] * 24
        # Oral floor midline (0), left floor (1..3), left lower lip edge (4)
        inner_w = max(0.004, w_lip * 0.80)
        floor_specs = (
            (0, 0.00, 1.00),  # oral floor midline
            (1, 0.30, 0.94),  # tongue trough
            (2, 0.62, 0.56),  # inner mandibular gum wall
            (3, 0.86, 0.16),  # mandibular gum crest
            (4, 1.00, 0.00),  # outer lower lip edge
        )
        for col, wx, dz in floor_specs:
            px = (w_lip if col == 4 else inner_w) * wx
            pz = z_lip - depth * dz
            pts[col] = Vector((px, y, pz))
            if col != 0:
                pts[24 - col] = Vector((-px, y, pz))

        # Outer mandible wall: left cols 5..11 (lip -> jaw corner -> underside -> chin midline col 12)
        fracs = (0.14, 0.30, 0.48, 0.66, 0.82, 0.93, 0.98, 1.00)
        w_mult = (1.02, 1.00, 0.96, 0.90, 0.78, 0.58, 0.32, 0.00)
        for idx, col in enumerate(range(5, 13)):
            f = fracs[idx]
            w = (w_lip * (1.0 - f) + w_bot * f) * w_mult[idx]
            z = z_lip * (1.0 - f) + z_bot * f
            pts[col] = Vector((w, y, z))
            if col != 12:
                pts[24 - col] = Vector((-w, y, z))

        ring = [bm.verts.new(p) for p in pts]
        prev = lower_rings[-1]
        for k in range(24):
            kn = (k + 1) % 24
            # Oral floor indices: 0..3 and 20..23
            if k <= 3 or k >= 20:
                reg = REGION_ORAL_THROAT if r_idx == 0 else REGION_ORAL_LOWER
            else:
                reg = REGION_JAW
            # Notice winding! `lower_start` runs opposite to `upper_start` around X-Z so outward normals face out!
            _new_face(bm, (prev[k], ring[k], ring[kn], prev[kn]), region_layer, reg)
        lower_rings.append(ring)

    # Close chin tip cleanly with symmetric quads.
    ltip = lower_rings[-1]
    ltip_f = [bm.verts.new(Vector((v.co.x * 0.56, v.co.y - 0.011, v.co.z * 0.86 + 1.508 * 0.14))) for v in ltip]
    for k in range(24):
        kn = (k + 1) % 24
        reg = REGION_ORAL_LOWER if (k <= 3 or k >= 20) else REGION_JAW
        _new_face(bm, (ltip[k], ltip_f[k], ltip_f[kn], ltip[kn]), region_layer, reg)
    _new_face(bm, (ltip_f[0], ltip_f[23], ltip_f[1]), region_layer, REGION_ORAL_LOWER)
    for k in range(1, 11):
        reg = REGION_ORAL_LOWER if k <= 3 else REGION_JAW
        _new_face(bm, (ltip_f[k], ltip_f[24 - k], ltip_f[23 - k], ltip_f[k + 1]), region_layer, reg)
    _new_face(bm, (ltip_f[11], ltip_f[13], ltip_f[12]), region_layer, REGION_JAW)


def _extrude_toe(bm, base_faces, path_specs, region_layer, region_id):
    """Extrude a structured articulated digit with phalangeal knuckle rings and plantar pads."""
    cur_faces = list(base_faces)
    for center, fwd_dir, rx, rz_top, rz_bot in path_specs:
        # Collect boundary edges + faces so extrude_face_region pulls a clean tube with zero internal caps.
        geom_in = list(cur_faces) + list({e for f in cur_faces for e in f.edges}) + list({v for f in cur_faces for v in f.verts})
        ext = bmesh.ops.extrude_face_region(bm, geom=geom_in)
        tip_verts = [g for g in ext["geom"] if isinstance(g, bmesh.types.BMVert)]
        tip_set = set(tip_verts)
        ext_faces = [g for g in ext["geom"] if isinstance(g, bmesh.types.BMFace)]
        for f in ext_faces:
            f[region_layer] = region_id
        # extrude_face_region with faces+edges+verts removes old bulkhead faces automatically!
        # Project ONLY the newly extruded tip ring cleanly onto an anatomical oval around `center`.
        u = fwd_dir.normalized()
        up_hint = Vector((0.0, 0.0, 1.0))
        if abs(u.dot(up_hint)) > 0.92:
            up_hint = Vector((0.0, -1.0, 0.0))
        side_v = u.cross(up_hint).normalized()
        up_v = side_v.cross(u).normalized()
        old_c = sum((v.co for v in tip_verts), Vector()) / max(len(tip_verts), 1)
        for v in tip_verts:
            d = v.co - old_c
            lx = d.dot(side_v)
            lz = d.dot(up_v)
            mag = max((lx * lx + lz * lz) ** 0.5, 1e-4)
            cx, cz = lx / mag, lz / mag
            rz = rz_top if cz >= 0.0 else rz_bot
            v.co = center + side_v * (cx * rx) + up_v * (cz * rz)
        # Advance only the new tip cap faces (all vertices inside `tip_set`).
        cur_faces = [f for f in ext_faces if f.is_valid and all(v in tip_set for v in f.verts)]
    return cur_faces


def _build_leg_and_foot(bm, hip_loop, side, region_layer):
    """Loft a 16-vert clean hindlimb with 3 knee loops, 3 ankle loops, foot pad & 4 toes."""
    s = float(side)
    reg_leg = REGION_LEG_L if side > 0 else REGION_LEG_R
    reg_foot = REGION_FOOT_L if side > 0 else REGION_FOOT_R
    stations = leg_stations(side)
    n = len(hip_loop)  # 16 vertices!

    # Compute smooth tangent axes along leg chain.
    centers = [st[1] for st in stations]
    axes = []
    for i in range(len(centers)):
        if i == 0:
            a = centers[1] - centers[0]
        elif i == len(centers) - 1:
            a = centers[-1] - centers[-2]
        else:
            a = centers[i + 1] - centers[i - 1]
        axes.append(a.normalized())

    rings = [hip_loop]
    prev_verts = hip_loop
    for idx, (tag, center, rx, ry, fr, rb) in enumerate(stations):
        pts = _limb_ring_points(center, axes[idx], side, n, rx, ry, fr, rb)
        aligned = _align_loop_to_ring(prev_verts, pts)
        ring = [bm.verts.new(p) for p in aligned]
        _bridge_rings(bm, prev_verts, ring, region_layer, reg_foot if idx >= 11 else reg_leg)
        rings.append(ring)
        prev_verts = ring

    # --- STRUCTURED FOOT BALL & PLANTAR SOLE PAD (16-vert ring -> 4x4 grid cap!) ---
    # Reorder the final `ball_top` ring cleanly into canonical polar order around `ball_c`
    # so the front wall has 3 dedicated clean quads for Digits II (inner), III (center), IV (outer)!
    ball_top = rings[-1]
    ball_c = Vector((s * 0.167, 0.332, 0.044))
    # Add 2 foot-ball elevation rings (`ball_mid` at z=0.042, `ball_sole` at z=0.010)
    # shaped like a sturdy trapezoidal avian-theropod foot pad!
    def _foot_ring(z_val, scale_x, scale_y, y_shift=0.0):
        # 16 vertices on a rounded rectangle:
        # Front edge (5 verts: inner->outer), outer edge (3), rear heel (5), inner edge (3)
        rx_f = 0.052 * scale_x
        ry_f = 0.056 * scale_y
        out = []
        for k in range(16):
            # k=0..4 front (-Y), 5..7 outer (+s*X), 8..12 rear (+Y), 13..15 inner (-s*X)
            a = tau * k / 16.0
            # Superellipse (n=2.6) gives flat-ish front/sides for clean toe bases!
            ca, sa = cos(a), sin(a)
            sx = (1.0 if sa >= 0 else -1.0) * (abs(sa) ** 0.78) * rx_f * s
            sy = -(1.0 if ca >= 0 else -1.0) * (abs(ca) ** 0.78) * ry_f
            out.append(Vector((ball_c.x + sx, ball_c.y + y_shift + sy, z_val)))
        return out

    # Align `ball_mid` to `ball_top`, then preserve exact canonical indexing on `ball_mid` and `ball_sole`!
    mid_pts_canon = _foot_ring(0.044, 1.04, 1.06, y_shift=-0.010)
    sole_pts_canon = _foot_ring(0.008, 1.00, 1.00, y_shift=-0.006)
    # Find canonical rotation that matches `ball_top` best, then apply SAME shift to `ball_mid` and `ball_sole`
    best_cost, best_shift, best_rev = 1e18, 0, False
    for rev in (False, True):
        cand = list(reversed(mid_pts_canon)) if rev else list(mid_pts_canon)
        for sh in range(16):
            sh_c = cand[sh:] + cand[:sh]
            cost = sum((v.co - p).length_squared for v, p in zip(ball_top, sh_c))
            if cost < best_cost:
                best_cost, best_shift, best_rev = cost, sh, rev

    def _apply_order(lst):
        c = list(reversed(lst)) if best_rev else list(lst)
        return c[best_shift:] + c[:best_shift]

    def _unorder(lst):
        # Invert shift/reverse so index 0 is ALWAYS exact front-center!
        un = lst[-best_shift:] + lst[:-best_shift]
        return list(reversed(un)) if best_rev else un

    ball_mid_ordered = [bm.verts.new(p) for p in _apply_order(mid_pts_canon)]
    ball_sole_ordered = [bm.verts.new(p) for p in _apply_order(sole_pts_canon)]
    upper_foot_faces = _bridge_rings(bm, ball_top, ball_mid_ordered, region_layer, reg_foot)
    lower_foot_faces = _bridge_rings(bm, ball_mid_ordered, ball_sole_ordered, region_layer, reg_foot)

    # Close plantar sole cleanly with a 5x5 -> 16-perimeter quad pad!
    sole_c = _unorder(ball_sole_ordered)
    mid_c = _unorder(ball_mid_ordered)
    top_c = _unorder(ball_top)
    # In canonical order: 0=front-center, 1..2=front-outer, 3..5=outer, 6..8=rear, 9..10=rear-inner, 11..13=inner, 14..15=front-inner!
    # Close bottom of `sole_c` (16 verts -> 3x3 interior quad grid = 4x4 vertices? Perimeter of 4x4 grid is 12; perimeter of 5x5 grid is 16!!).
    # Let's place 9 interior plantar pad verts (`3 x 3` grid) with fleshy convex downward pad cushion (`z = 0.002`)!
    # Map 16 perimeter vertices onto a 5x5 boundary:
    # row 0 (front):  14, 15,  0,  1,  2
    # col 4 (outer):   2,  3,  4,  5,  6
    # row 4 (rear):   10,  9,  8,  7,  6
    # col 0 (inner):  14, 13, 12, 11, 10
    grid = [[None] * 5 for _ in range(5)]
    grid[0] = [sole_c[14], sole_c[15], sole_c[0], sole_c[1], sole_c[2]]
    grid[4] = [sole_c[10], sole_c[9], sole_c[8], sole_c[7], sole_c[6]]
    for r in range(1, 4):
        grid[r][0] = sole_c[14 - r]
        grid[r][4] = sole_c[2 + r]
    for r in range(1, 4):
        for c in range(1, 4):
            # Bilinear interpolation of boundary with subtle convex fleshy pad dome (`z = 0.001`).
            u, v_f = c / 4.0, r / 4.0
            top_p = grid[0][c].co
            bot_p = grid[4][c].co
            p = top_p.lerp(bot_p, v_f)
            p.z = 0.002 - 0.002 * sin(pi * u) * sin(pi * v_f)
            grid[r][c] = bm.verts.new(p)
    for r in range(4):
        for c in range(4):
            _new_face(bm, (grid[r][c], grid[r][c + 1], grid[r + 1][c + 1], grid[r + 1][c]), region_layer, reg_foot)

    # Helper to find the quad connecting canonical indices (i0, i1) between two canonical rings.
    def _find_band_face(ring_a_c, ring_b_c, i0, i1):
        vs = {ring_a_c[i0], ring_a_c[i1], ring_b_c[i1], ring_b_c[i0]}
        for f in ring_a_c[i0].link_faces:
            if set(f.verts) == vs:
                return f
        return None

    # --- EXTRUDE 3 SIGNATURE DROMAEOSAURID TOES + REAR HALLUX WITH REAL KNUCKLES & CLAW SHEATHS! ---
    # Digit III (longest central grounded running toe: phalanx 1 -> knuckle 1 -> phalanx 2 -> knuckle 2 -> sheath!)
    f_toe3 = [f for f in (_find_band_face(mid_c, sole_c, 15, 0), _find_band_face(mid_c, sole_c, 0, 1)) if f]
    if f_toe3:
        _extrude_toe(bm, f_toe3, [
            (Vector((s * 0.168, 0.258, 0.028)), Vector((0.0, -1.0, -0.06)), 0.026, 0.026, 0.024),
            (Vector((s * 0.169, 0.222, 0.023)), Vector((0.0, -1.0, -0.02)), 0.021, 0.020, 0.020),  # inter-joint taper
            (Vector((s * 0.171, 0.186, 0.026)), Vector((0.0, -1.0,  0.02)), 0.023, 0.024, 0.022),  # knuckle 1 bulge + pad!
            (Vector((s * 0.173, 0.146, 0.021)), Vector((0.0, -1.0, -0.04)), 0.019, 0.019, 0.018),  # phalanx 2
            (Vector((s * 0.175, 0.112, 0.023)), Vector((0.0, -1.0, -0.04)), 0.020, 0.022, 0.018),  # flared claw sheath hood!
            (Vector((s * 0.175, 0.092, 0.021)), Vector((0.0, -1.0, -0.10)), 0.012, 0.013, 0.011),
        ], region_layer, reg_foot)

    # Digit IV (outer weight-bearing toe with articulated knuckles & sheath hood!)
    f_toe4 = [f for f in (_find_band_face(mid_c, sole_c, 2, 3), _find_band_face(mid_c, sole_c, 3, 4)) if f]
    if f_toe4:
        _extrude_toe(bm, f_toe4, [
            (Vector((s * 0.200, 0.275, 0.025)), Vector((s * 0.28, -0.96, -0.05)), 0.023, 0.022, 0.021),
            (Vector((s * 0.218, 0.232, 0.021)), Vector((s * 0.26, -0.96, -0.02)), 0.018, 0.018, 0.018),
            (Vector((s * 0.232, 0.192, 0.023)), Vector((s * 0.25, -0.96,  0.00)), 0.020, 0.021, 0.019),  # knuckle bulge!
            (Vector((s * 0.244, 0.158, 0.021)), Vector((s * 0.23, -0.96, -0.04)), 0.018, 0.019, 0.016),  # claw sheath hood!
            (Vector((s * 0.251, 0.140, 0.019)), Vector((s * 0.22, -0.96, -0.08)), 0.011, 0.012, 0.010),
        ], region_layer, reg_foot)

    # Digit II (ICONIC RAISED SICKLE TOE: muscular elevated arch -> prominent knuckle -> flared sheath hood!)
    f_toe2 = [f for f in (_find_band_face(top_c, mid_c, 12, 13), _find_band_face(top_c, mid_c, 13, 14)) if f]
    if f_toe2:
        _extrude_toe(bm, f_toe2, [
            (Vector((s * 0.132, 0.285, 0.068)), Vector((-s * 0.24, -0.88, 0.40)), 0.024, 0.025, 0.021),
            (Vector((s * 0.120, 0.248, 0.092)), Vector((-s * 0.20, -0.88, 0.42)), 0.020, 0.021, 0.018),
            (Vector((s * 0.112, 0.214, 0.110)), Vector((-s * 0.14, -0.92, 0.34)), 0.022, 0.024, 0.019),  # muscular sickle knuckle!
            (Vector((s * 0.108, 0.194, 0.115)), Vector((-s * 0.10, -0.94, 0.24)), 0.019, 0.021, 0.016),  # sheath collar wrapping sickle base!
            (Vector((s * 0.106, 0.184, 0.116)), Vector((-s * 0.08, -0.96, 0.12)), 0.012, 0.014, 0.011),
        ], region_layer, reg_foot)

    # Hallux (elevated tiny rear inner dewclaw on lower metatarsus):
    f_hal = [f for f in (_find_band_face(top_c, mid_c, 9, 10),) if f]
    if f_hal:
        _extrude_toe(bm, f_hal, [
            (Vector((s * 0.140, 0.376, 0.072)), Vector((-s * 0.35, 0.85, -0.35)), 0.012, 0.012, 0.011),
            (Vector((s * 0.128, 0.398, 0.058)), Vector((-s * 0.35, 0.85, -0.40)), 0.008, 0.008, 0.008),
        ], region_layer, reg_foot)


def _build_arm_and_hand(bm, shoulder_loop, side, region_layer):
    """Loft a 10-vert muscular forelimb with 3 elbow loops, palm & 3 grasping fingers."""
    s = float(side)
    reg = REGION_ARM_L if side > 0 else REGION_ARM_R
    stations = arm_stations(side)
    n = len(shoulder_loop)  # 10 vertices!

    centers = [st[1] for st in stations]
    axes = []
    for i in range(len(centers)):
        if i == 0:
            a = centers[1] - centers[0]
        elif i == len(centers) - 1:
            a = centers[-1] - centers[-2]
        else:
            a = centers[i + 1] - centers[i - 1]
        axes.append(a.normalized())

    rings = [shoulder_loop]
    prev_verts = shoulder_loop
    for idx, (tag, center, rx, ry) in enumerate(stations):
        pts = _limb_ring_points(center, axes[idx], side, n, rx, ry, 0.08, 0.10)
        aligned = _align_loop_to_ring(prev_verts, pts)
        ring = [bm.verts.new(p) for p in aligned]
        _bridge_rings(bm, prev_verts, ring, region_layer, reg)
        rings.append(ring)
        prev_verts = ring

    # Close palm (`10`-vert ring -> `4 x 2` rectangular cap of 3 side-by-side quads for the 3 grasping fingers!)
    palm = rings[-1]
    palm_c = stations[-1][1]
    # Canonical palm order around palm axis (down-forward (-0.15*s, -0.78, -0.60)):
    # 10 verts = 4 along outer/dorsal side (0,1,2,3), 1 bottom (4), 4 along inner/palmar side (5,6,7,8), 1 top (9)
    u = Vector((-s * 0.16, -0.78, -0.60)).normalized()
    up_v = Vector((-s * 0.18, -0.58, 0.79)).normalized()
    lat_v = u.cross(up_v).normalized()
    if lat_v.x * s < 0.0:
        lat_v = -lat_v
    # Place 10 vertices on a sleek flattened 3-finger hand endcap (perimeter of a 3x1 quad strip = 8? Wait: 3x2 = 10 verts!!):
    # A 3-tall x 2-wide grid (4 rows x 3 cols) has perimeter = 2*(3+2) = 10 vertices!!
    # Let's build the exact 10-vert perimeter of a 3-finger hand (3 vertical finger rows x 2 columns = 6 quads on the palm tip!)
    hand_tip_c = palm_c + u * 0.036
    # Perimeter order (10 verts):
    # top edge (r=0, c=0,1,2): idx 0, 1, 2
    # outer edge (r=1,2,3, c=2): idx 3, 4, 5
    # bottom edge (r=3, c=1,0): idx 6, 7
    # inner edge (r=2,1, c=0): idx 8, 9
    w_lat = 0.015
    h_span = 0.028
    def _hp(r, c):
        # r in 0..3 (top digit I -> middle digit II -> bottom digit III), c in 0..2 (inner palm -> mid -> outer back)
        t_h = 1.0 - 2.0 * r / 3.0
        t_w = -1.0 + 2.0 * c / 2.0
        bulge = 0.008 * (1.0 - abs(t_h) * 0.5)
        return hand_tip_c + up_v * (t_h * h_span) + lat_v * (t_w * w_lat) + u * bulge

    perim_pts = [
        _hp(0, 0), _hp(0, 1), _hp(0, 2),
        _hp(1, 2), _hp(2, 2), _hp(3, 2),
        _hp(3, 1), _hp(3, 0),
        _hp(2, 0), _hp(1, 0),
    ]
    # Align palm_end to `palm` with minimal twist
    best_cost, best_shift, best_rev = 1e18, 0, False
    for rev in (False, True):
        cand = list(reversed(perim_pts)) if rev else list(perim_pts)
        for sh in range(10):
            sh_c = cand[sh:] + cand[:sh]
            cost = sum((v.co - p).length_squared for v, p in zip(palm, sh_c))
            if cost < best_cost:
                best_cost, best_shift, best_rev = cost, sh, rev

    def _app(lst):
        c = list(reversed(lst)) if best_rev else list(lst)
        return c[best_shift:] + c[:best_shift]

    def _un(lst):
        un = lst[-best_shift:] + lst[:-best_shift]
        return list(reversed(un)) if best_rev else un

    tip_ring = [bm.verts.new(p) for p in _app(perim_pts)]
    _bridge_rings(bm, palm, tip_ring, region_layer, reg)
    tc = _un(tip_ring)
    # Build 4x3 vertex grid on the palm end (`2` interior verts at `(1,1)` and `(2,1)`).
    g = [
        [tc[0], tc[1], tc[2]],
        [tc[9], bm.verts.new(_hp(1, 1)), tc[3]],
        [tc[8], bm.verts.new(_hp(2, 1)), tc[4]],
        [tc[7], tc[6], tc[5]],
    ]
    finger_rows = []
    for r in range(3):
        row_faces = [
            _new_face(bm, (g[r][0], g[r][1], g[r + 1][1], g[r + 1][0]), region_layer, reg),
            _new_face(bm, (g[r][1], g[r][2], g[r + 1][2], g[r + 1][1]), region_layer, reg),
        ]
        finger_rows.append(row_faces)

    # Extrude 3 slender articulated avian grasping fingers (palms facing inward!).
    finger_specs = (
        # Digit I (inner/upper shorter thumb-like grasping finger)
        (0, Vector((s * 0.148, -0.602, 0.788)), Vector((s * 0.132, -0.630, 0.748)), 0.011, 0.008),
        # Digit II (longest central predatory grappling finger)
        (1, Vector((s * 0.160, -0.616, 0.762)), Vector((s * 0.145, -0.654, 0.710)), 0.011, 0.008),
        # Digit III (slender outer finger)
        (2, Vector((s * 0.174, -0.604, 0.744)), Vector((s * 0.162, -0.634, 0.702)), 0.0095, 0.007),
    )
    for r_idx, mid_p, tip_p, r_mid, r_tip in finger_specs:
        d = (tip_p - mid_p).normalized()
        _extrude_toe(bm, finger_rows[r_idx], [
            (mid_p, d, r_mid, r_mid, r_mid),
            (tip_p, d, r_tip, r_tip, r_tip),
        ], region_layer, reg)


def build_cage(name="Raptor_Cage"):
    """Construct the complete closed quad-flow Raptor anatomical cage in Blender."""
    bm = bmesh.new()
    region_layer = bm.faces.layers.int.new("cr_region")

    # 1. Build main axial spine loft (tail tip -> tail root -> pelvis -> torso -> S-neck -> occiput).
    axial_rings = []
    face_lookup = {}
    for idx, (tag, cy, cz, rx, rzt, rzb, pitch, shape) in enumerate(AXIAL_STATIONS):
        pts = _ring_points_axial(cy, cz, rx, rzt, rzb, pitch, shape)
        ring = [bm.verts.new(p) for p in pts]
        axial_rings.append(ring)
        if idx > 0:
            prev = axial_rings[idx - 1]
            reg = REGION_TAIL if idx <= 12 else REGION_BODY
            for k in range(SPINE_SIDES):
                kn = (k + 1) % SPINE_SIDES
                face_lookup[(idx - 1, k)] = _new_face(
                    bm, (prev[k], prev[kn], ring[kn], ring[k]), region_layer, reg
                )

    # 2. Cap the tail tip cleanly.
    _cap_tail_tip(bm, axial_rings[0], AXIAL_STATIONS[0][1] + 0.028, AXIAL_STATIONS[0][2] + 0.003, region_layer)

    # 3. Split occiput into sculpted Upper Skull (+ eye sockets + nostrils) & articulated Lower Jaw + oral cavity!
    _build_skull_and_jaw(bm, axial_rings[-1], region_layer)

    # 4. Stitch Left & Right Hindlimbs (`4 x 4` patch = 16-vert hip loop across pelvis rings 12..16!).
    # Rings 12..16 span y = 0.470 -> 0.145 (right over the hip & caudofemoralis root!),
    # Columns 7..11 on left flank (`+X`, lower-lateral pelvis), mirrored columns 21..25 on right flank!
    hip_loop_l = _extract_patch_loop(bm, axial_rings, 12, 16, 7, 11, face_lookup)
    hip_loop_r = _extract_patch_loop(bm, axial_rings, 12, 16, 21, 25, face_lookup)
    _build_leg_and_foot(bm, hip_loop_l, +1, region_layer)
    _build_leg_and_foot(bm, hip_loop_r, -1, region_layer)

    # 5. Stitch Left & Right Forelimbs (`2 x 3` patch = 10-vert shoulder loop across chest rings 20..22!).
    # Rings 20..22 span y = -0.295 -> -0.468 (exact glenoid shoulder pocket!),
    # Columns 9..12 on left chest, mirrored columns 20..23 on right chest!
    arm_loop_l = _extract_patch_loop(bm, axial_rings, 20, 22, 9, 12, face_lookup)
    arm_loop_r = _extract_patch_loop(bm, axial_rings, 20, 22, 20, 23, face_lookup)
    _build_arm_and_hand(bm, arm_loop_l, +1, region_layer)
    _build_arm_and_hand(bm, arm_loop_r, -1, region_layer)

    # 6. Gentle localized smoothing on limb sockets (shoulder, hip), foot instep & rear-knee transitions
    # so arms, thighs, toe roots and knee crease flow seamlessly like living stretched skin!
    smooth_tight = [
        v for v in bm.verts
        if (0.25 <= v.co.y <= 0.34 and 0.015 <= v.co.z <= 0.095)
        or (0.06 <= v.co.y <= 0.20 and 0.63 <= v.co.z <= 0.77)
    ]
    if smooth_tight:
        bmesh.ops.smooth_vert(bm, verts=smooth_tight, factor=0.42, use_axis_x=True, use_axis_y=True, use_axis_z=True)

    # Relax shoulder-to-chest & hip-to-pelvis socket boundaries (3 organic iterations -> zero boxy ledge or hip notch!)
    socket_verts = [
        v for v in bm.verts
        if (abs(v.co.x) > 0.115 and -0.49 <= v.co.y <= -0.26 and 0.90 <= v.co.z <= 1.24)
        or (abs(v.co.x) > 0.125 and 0.10 <= v.co.y <= 0.49 and 0.94 <= v.co.z <= 1.30)
    ]
    if socket_verts:
        for _ in range(3):
            bmesh.ops.smooth_vert(bm, verts=socket_verts, factor=0.45, use_axis_x=True, use_axis_y=True, use_axis_z=True)

    for vert in bm.verts:
        vert.co.y = rostrum_y(vert.co.y, vert.co.x, vert.co.z)

    # 7. Ensure strictly consistent outward winding and clean normals!
    bmesh.ops.recalc_face_normals(bm, faces=list(bm.faces))

    # Verify manifold integrity immediately so topology bugs can never leak downstream.
    non_manifold = [e for e in bm.edges if not e.is_manifold]
    if non_manifold:
        raise RuntimeError(f"Raptor cage has {len(non_manifold)} non-manifold edges!")

    mesh = bpy.data.meshes.new(name)
    bm.to_mesh(mesh)
    bm.free()
    mesh.validate(clean_customdata=False)
    for poly in mesh.polygons:
        poly.use_smooth = True
    obj = bpy.data.objects.new(name, mesh)
    bpy.context.collection.objects.link(obj)
    return obj
