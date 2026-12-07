"""Shared closed-manifold BMesh quad-flow primitives for Creature Realism herbivores.

Provides reusable, 100% outward-wound topological building blocks adapted from the
Raptor Creature Realism methodology for quadrupedal ornithischian body plans:
  - Parametric anatomically shaped axial cross-sections
  - Symmetric quad tip caps (tail, snout, crest, horn — zero polar spikes)
  - Torso rectangular patch extraction + zero-twist limb-loop bridging
  - 3-pass recessed 3D eye sockets with rounded concentric eyelid rings
  - Recessed oblique oval nostrils with proud fleshy hoods
  - Manifold articulated digits & sturdy 3-/4-toed hoofed quadruped feet
"""

from math import cos, pi, radians, sin, tau

import bmesh
from mathutils import Quaternion, Vector


# Semantic face region IDs preserved across Catmull-Clark SUBSURF (`cr_region` layer).
REGION_BODY = 0
REGION_HEAD = 1
REGION_JAW = 2
REGION_ORAL_UPPER = 3
REGION_ORAL_LOWER = 4
REGION_ORAL_THROAT = 5
REGION_EYELID = 6
REGION_NOSTRIL = 7
REGION_HIND_L = 8
REGION_HIND_R = 9
REGION_HIND_FOOT_L = 10
REGION_HIND_FOOT_R = 11
REGION_FORE_L = 12
REGION_FORE_R = 13
REGION_FORE_FOOT_L = 14
REGION_FORE_FOOT_R = 15
REGION_TAIL = 16
REGION_CREST = 17
REGION_CREST_RIM = 18
REGION_FRILL = 19
REGION_FRILL_RIM = 20
REGION_HORN_BASE = 21
REGION_HORN = 22
REGION_BEAK_UPPER = 23
REGION_BEAK_LOWER = 24
REGION_HOOF = 25

ORAL_REGIONS = frozenset((REGION_ORAL_UPPER, REGION_ORAL_LOWER, REGION_ORAL_THROAT))
EYELID_NOSTRIL_REGIONS = frozenset((REGION_EYELID, REGION_NOSTRIL))
HEAD_RIGID_REGIONS = frozenset((
    REGION_HEAD,
    REGION_ORAL_UPPER,
    REGION_EYELID,
    REGION_NOSTRIL,
    REGION_CREST,
    REGION_CREST_RIM,
    REGION_FRILL,
    REGION_FRILL_RIM,
    REGION_HORN_BASE,
    REGION_HORN,
    REGION_BEAK_UPPER,
))
JAW_RIGID_REGIONS = frozenset((REGION_JAW, REGION_ORAL_LOWER, REGION_BEAK_LOWER))
FOOT_REGIONS = frozenset((
    REGION_HIND_FOOT_L,
    REGION_HIND_FOOT_R,
    REGION_FORE_FOOT_L,
    REGION_FORE_FOOT_R,
    REGION_HOOF,
))


def smoothstep(a, b, x):
    t = max(0.0, min(1.0, (x - a) / max(b - a, 1e-8)))
    return t * t * (3.0 - 2.0 * t)


def new_face(bm, verts, region_layer, region_id):
    f = bm.faces.new(verts)
    f[region_layer] = region_id
    return f


def shaped_ring_offset(
    angle,
    rx,
    rz_top,
    rz_bot,
    top_keel=0.0,
    bot_keel=0.0,
    dorsal_groove=0.0,
    upper_shelf=0.0,
    flank_bulge=0.0,
    lower_tuck=0.0,
    belly_flat=0.0,
):
    """Organic bilateral cross-section offset `(x, z)` for `angle = 0` at dorsal midline.

    `angle` runs CCW when viewed from the rear (+Y -> -Y):
      0 = dorsal midline, pi/2 = animal left (+X), pi = ventral midline, 3pi/2 = right (-X).
    """
    sx = sin(angle)
    cz = cos(angle)
    ax = abs(sx)

    # Asymmetric dorsal arch vs ventral belly/sternum depth
    rz = rz_top if cz >= 0.0 else rz_bot
    z = cz * rz

    # Dorsal neural-spine keel & twin epaxial back muscle groove
    if cz > 0.0:
        z += top_keel * rz_top * (cz ** 3.2)
        if dorsal_groove > 0.0:
            # Subtle twin epaxial swell at ax ~ 0.35 with midline valley at ax = 0
            epaxial = sin(min(1.0, ax * 2.2) * pi) * (cz ** 1.6)
            z += dorsal_groove * rz_top * (epaxial - 0.32 * ((1.0 - ax) ** 3.0) * (cz ** 2.2))
    else:
        neg_c = -cz
        z -= bot_keel * rz_bot * (neg_c ** 2.8)
        if belly_flat > 0.0:
            z += belly_flat * rz_bot * (neg_c ** 2.4) * (1.0 - 0.5 * ax)

    # Lateral ribcage / upper epaxial shelf / abdominal tuck
    w_mult = 1.0
    if cz > 0.0:
        w_mult += upper_shelf * (cz ** 1.2) * (ax ** 1.1)
    else:
        w_mult -= lower_tuck * ((-cz) ** 1.5) * (ax ** 0.9)
    w_mult += flank_bulge * (ax ** 2.2) * (1.0 - abs(cz) ** 1.6)

    x = sx * rx * max(0.25, w_mult)
    return x, z


def ring_points_axial(cy, cz, rx, rz_top, rz_bot, pitch_deg, shape, sides=32):
    """Generate `sides` symmetric points around an axial spine/neck/tail station."""
    rot = Quaternion(Vector((1.0, 0.0, 0.0)), radians(pitch_deg))
    pts = []
    for k in range(sides):
        angle = tau * k / sides
        x, z = shaped_ring_offset(angle, rx, rz_top, rz_bot, **shape)
        p = rot @ Vector((x, 0.0, z))
        pts.append(Vector((p.x, cy + p.y, cz + p.z)))
    return pts


def bridge_rings(bm, ring_a, ring_b, region_layer, region_id):
    """Bridge two equal-length closed loops with quads."""
    n = len(ring_a)
    faces = []
    for k in range(n):
        kn = (k + 1) % n
        faces.append(new_face(bm, (ring_a[k], ring_a[kn], ring_b[kn], ring_b[k]), region_layer, region_id))
    return faces


def cap_symmetric_ring(bm, ring, tip_center, region_layer, region_id, flip=False, shrink=0.45):
    """Close an even-length bilateral ring cleanly via mirrored quads (no star poles)."""
    n = len(ring)
    half = n // 2
    ring_c = sum((v.co for v in ring), Vector()) / n
    inner = []
    for v in ring:
        p = tip_center + (v.co - ring_c) * shrink
        inner.append(bm.verts.new(p))
    if flip:
        bridge_rings(bm, ring, inner, region_layer, region_id)
    else:
        bridge_rings(bm, inner, ring, region_layer, region_id)

    def _f(vs):
        return new_face(bm, tuple(reversed(vs)) if flip else vs, region_layer, region_id)

    _f((inner[0], inner[n - 1], inner[1]))
    for k in range(1, half - 1):
        _f((inner[k], inner[n - k], inner[n - k - 1], inner[k + 1]))
    _f((inner[half - 1], inner[half + 1], inner[half]))
    return inner


def extract_patch_loop(bm, grid_rings, r0, r1, c0, c1, face_lookup, ring_sides):
    """Delete rectangular torso patch `[r0..r1) x [c0..c1)` and return ordered perimeter loop."""
    to_del = []
    for r in range(r0, r1):
        for c in range(c0, c1):
            f = face_lookup.get((r, c % ring_sides))
            if f is not None and f.is_valid:
                to_del.append(f)
    bmesh.ops.delete(bm, geom=to_del, context="FACES_ONLY")
    interior = []
    for r in range(r0 + 1, r1):
        for c in range(c0 + 1, c1):
            v = grid_rings[r][c % ring_sides]
            if v.is_valid and not v.link_faces:
                interior.append(v)
    if interior:
        bmesh.ops.delete(bm, geom=interior, context="VERTS")
    loop = []
    for c in range(c0, c1 + 1):
        loop.append(grid_rings[r0][c % ring_sides])
    for r in range(r0 + 1, r1 + 1):
        loop.append(grid_rings[r][c1 % ring_sides])
    for c in range(c1 - 1, c0 - 1, -1):
        loop.append(grid_rings[r1][c % ring_sides])
    for r in range(r1 - 1, r0, -1):
        loop.append(grid_rings[r][c0 % ring_sides])
    return loop


def align_loop_to_ring(loop_verts, target_pts):
    """Find cyclic shift & reversal minimizing squared distance (guarantees zero twist)."""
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


def limb_ring_points(
    center,
    axis_dir,
    side,
    n_verts,
    rx_lat,
    ry_ap,
    front_ridge=0.0,
    rear_bulge=0.0,
    medial_flat=0.90,
):
    """Build an anatomically shaped limb cross-section perpendicular to `axis_dir`."""
    u = axis_dir.normalized()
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
        ca = cos(a)  # +1 = anterior, -1 = posterior
        sa = sin(a)  # +1 = lateral, -1 = medial
        r_ap = ry_ap * (1.0 + front_ridge * max(0.0, ca) ** 2.2 + rear_bulge * max(0.0, -ca) ** 2.0)
        r_lat = rx_lat * (1.04 if sa >= 0.0 else medial_flat)
        pts.append(center + fwd * (ca * r_ap) + lat * (sa * r_lat))
    return pts


def carve_eye_socket(
    bm,
    eye_faces,
    eye_center,
    gaze_dir,
    head_up,
    eye_radius,
    region_layer,
    *,
    brow_lift_scale=0.18,
    lid_open_v=0.80,
    lid_open_h=1.12,
    scowl=0.06,
):
    """Carve a 3-pass recessed 3D orbital eye socket with rounded concentric eyelid rings.

    IMPORTANT: Caller MUST run `bmesh.ops.recalc_face_normals` before calling so
    `inset_region` depth signs push outward (+) and inward (-) accurately!
    """
    eye_faces = [f for f in eye_faces if f.is_valid]
    if not eye_faces:
        return
    gaze = gaze_dir.normalized()
    fwd_h = head_up.cross(gaze).normalized()
    if fwd_h.y > 0.0:
        fwd_h = -fwd_h
    up_v = gaze.cross(fwd_h).normalized()
    if up_v.z < 0.0:
        up_v = -up_v

    outer_verts = {v for f in eye_faces for v in f.verts}
    center_vs = [v for v in outer_verts if sum(1 for f in v.link_faces if f in eye_faces) == len(eye_faces)]
    center_v = center_vs[0] if center_vs else None

    if center_v is not None:
        center_v.co = eye_center + gaze * (eye_radius * 0.85)

    def _shape_ring(verts, r_h, r_v, out_top, out_bot, brow_boost=0.0, teardrop=0.0, scowl_f=0.0):
        for v in verts:
            if center_v is not None and v == center_v:
                continue
            rel = v.co - eye_center
            dh = rel.dot(fwd_h)
            dv = rel.dot(up_v)
            mag = max((dh * dh + dv * dv) ** 0.5, 1e-5)
            uh, uv = dh / mag, dv / mag
            brow_extra = brow_boost * max(0.0, uv)
            scowl_dip = -scowl_f * max(0.0, uh) * max(0.0, uv)
            tear = teardrop * (max(0.0, uh) ** 2)
            out = out_top if uv > 0.15 else out_bot
            v.co = (
                eye_center
                + fwd_h * (uh * r_h + tear)
                + up_v * (uv * r_v + brow_extra + scowl_dip)
                + gaze * out
            )

    # Outer orbital rim (sculpted supraorbital brow + zygomatic cheek rim)
    _shape_ring(
        outer_verts,
        r_h=eye_radius * 1.48,
        r_v=eye_radius * 1.26,
        out_top=eye_radius * 0.94,
        out_bot=eye_radius * 0.80,
        brow_boost=eye_radius * brow_lift_scale,
    )

    # Pass 1: Fleshy outer eyelid fold wrapping smoothly around the eyeball
    res1 = bmesh.ops.inset_region(
        bm, faces=eye_faces, thickness=eye_radius * 0.22, depth=eye_radius * 0.14,
        use_boundary=True, use_even_offset=True,
    )
    for f in res1["faces"]:
        f[region_layer] = REGION_EYELID
    _shape_ring(
        {v for f in eye_faces for v in f.verts},
        r_h=eye_radius * 1.24,
        r_v=eye_radius * 1.02,
        out_top=eye_radius * 0.94,
        out_bot=eye_radius * 0.84,
        brow_boost=eye_radius * brow_lift_scale * 0.45,
    )

    # Pass 2: Contoured inner eyelid margin hugging the glossy eyeball dome
    res2 = bmesh.ops.inset_region(
        bm, faces=eye_faces, thickness=eye_radius * 0.20, depth=-eye_radius * 0.10,
        use_boundary=True, use_even_offset=True,
    )
    for f in res2["faces"]:
        f[region_layer] = REGION_EYELID
    _shape_ring(
        {v for f in eye_faces for v in f.verts},
        r_h=eye_radius * lid_open_h,
        r_v=eye_radius * lid_open_v,
        out_top=eye_radius * 0.86,
        out_bot=eye_radius * 0.78,
        teardrop=eye_radius * 0.08,
        scowl_f=eye_radius * scowl,
    )

    # Pass 3: Deep recessed dark orbital socket cup cleanly BEHIND the eyeball!
    res3 = bmesh.ops.inset_region(
        bm, faces=eye_faces, thickness=eye_radius * 0.18, depth=-eye_radius * 0.56,
        use_boundary=True, use_even_offset=True,
    )
    for f in res3["faces"]:
        f[region_layer] = REGION_EYELID
    for f in eye_faces:
        f[region_layer] = REGION_EYELID
        for v in f.verts:
            rel = v.co - eye_center
            dh = rel.dot(fwd_h)
            dv = rel.dot(up_v)
            v.co = eye_center + fwd_h * (dh * 0.58) + up_v * (dv * 0.58) - gaze * (eye_radius * 0.62)


def smooth_limb_collar(bm, socket_loop, first_ring_pts, side, reg_layer, region_id):
    """Insert an organic convex muscular collar ring between a torso patch loop and upper limb."""
    # Round the 4 rectangular patch corners of a 16-vert socket loop into an oval before lofting
    # (prevents sharp 90-deg corner folds on hip/shoulder during high-poly bake & walk deformation!)
    n = len(socket_loop)
    soc_c = sum((v.co for v in socket_loop), Vector()) / max(n, 1)
    if n == 16:
        for ci in (0, 4, 8, 12):
            v_prev = socket_loop[(ci - 1) % n]
            v_next = socket_loop[(ci + 1) % n]
            avg = 0.5 * (v_prev.co + v_next.co)
            socket_loop[ci].co = socket_loop[ci].co.lerp(avg, 0.34)
    aligned_first = align_loop_to_ring(socket_loop, first_ring_pts)
    collar_pts = []
    for v, p_dst in zip(socket_loop, aligned_first):
        mid = v.co.lerp(p_dst, 0.46)
        # Keep upper-outer collar convex with the flank so hip/shoulder never folds underneath itself!
        up_f = max(0.0, (v.co.z - soc_c.z) / max(abs(v.co.z - soc_c.z) + 0.08, 1e-4))
        mid.x += side * (0.016 + 0.014 * up_f)
        collar_pts.append(mid)
    collar_ring = [bm.verts.new(p) for p in collar_pts]
    bridge_rings(bm, socket_loop, collar_ring, reg_layer, region_id)
    first_ring = [bm.verts.new(p) for p in aligned_first]
    bridge_rings(bm, collar_ring, first_ring, reg_layer, region_id)
    return collar_ring, first_ring


def carve_nostril(bm, nostril_faces, side, region_layer, r_long=0.024, r_short=0.011, tilt=0.30, pit_depth=0.012):
    """Recess a fleshy-rimmed oblique oval nostril cleanly into the muzzle wall."""
    nostril_faces = [f for f in nostril_faces if f.is_valid]
    if not nostril_faces:
        return
    center = sum((f.calc_center_median() for f in nostril_faces), Vector()) / len(nostril_faces)
    n_avg = sum((f.normal for f in nostril_faces), Vector()).normalized()
    # Pass 1: proud subtle fleshy narial hood rim
    inset = bmesh.ops.inset_region(
        bm, faces=nostril_faces, thickness=r_short * 0.40, depth=r_short * 0.16,
        use_boundary=True, use_even_offset=True,
    )
    for f in inset["faces"]:
        f[region_layer] = REGION_NOSTRIL
    for v in {v for f in nostril_faces for v in f.verts}:
        d = v.co - center
        dy = d.y / max(r_long * 1.4, 1e-4)
        dz = d.z / max(r_short * 1.4, 1e-4)
        rad = max((dy * dy + dz * dz) ** 0.5, 1e-4)
        v.co.y = center.y + r_long * (dy / rad)
        v.co.z = center.z + r_short * (dz / rad) + r_short * tilt * (dy / rad)
        v.co -= n_avg * (pit_depth * 0.20)
    # Pass 2: deep shadowed narial pit
    pit = bmesh.ops.inset_region(
        bm, faces=nostril_faces, thickness=r_short * 0.34, depth=-pit_depth,
        use_boundary=True, use_even_offset=True,
    )
    for f in [*pit["faces"], *nostril_faces]:
        f[region_layer] = REGION_NOSTRIL
    for v in {v for f in nostril_faces for v in f.verts}:
        v.co = v.co.lerp(center, 0.35) - n_avg * (pit_depth * 0.55)


def extrude_digit(bm, base_faces, path_specs, region_layer, region_id):
    """Extrude a closed manifold toe/horn/crest segment passing faces+edges+verts (zero bulkheads)."""
    cur_faces = [f for f in base_faces if f.is_valid]
    for center, fwd_dir, rx, rz_top, rz_bot in path_specs:
        if not cur_faces:
            break
        geom_in = (
            list(cur_faces)
            + list({e for f in cur_faces for e in f.edges})
            + list({v for f in cur_faces for v in f.verts})
        )
        ext = bmesh.ops.extrude_face_region(bm, geom=geom_in)
        tip_verts = [g for g in ext["geom"] if isinstance(g, bmesh.types.BMVert)]
        tip_set = set(tip_verts)
        ext_faces = [g for g in ext["geom"] if isinstance(g, bmesh.types.BMFace)]
        for f in ext_faces:
            f[region_layer] = region_id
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
            mag = max((lx * lx + lz * lz) ** 0.5, 1e-5)
            cx, cz = lx / mag, lz / mag
            rz = rz_top if cz >= 0.0 else rz_bot
            v.co = center + side_v * (cx * rx) + up_v * (cz * rz)
        cur_faces = [f for f in ext_faces if f.is_valid and all(v in tip_set for v in f.verts)]
    return cur_faces


def build_quadruped_foot(
    bm,
    ball_top_ring,
    ball_center,
    side,
    rx_pad,
    ry_pad,
    pad_height,
    toe_specs,
    region_layer,
    foot_region,
    sole_z=0.008,
):
    """Close a 16-vert ankle ring into a cushioned weight-bearing quadruped foot + extruded toes.

    `toe_specs` is a list of `(band_pairs, path_specs)` where `band_pairs` lists `(i0, i1)`
    indices on the canonical 16-vert foot perimeter (`0` = front-center, `1..2` = front-outer,
    `3..5` = outer, `6..10` = heel, `11..13` = inner, `14..15` = front-inner).
    Returns a list of `(tip_center, tip_dir, rx, rz)` for each extruded toe so matching
    keratin hoof shells can be seated cleanly onto every digit!
    """
    s = float(side)
    n = len(ball_top_ring)
    assert n == 16, f"Expected 16-vert foot ring, got {n}"

    def _foot_ring(z_val, sx_scale, sy_scale, y_shift=0.0):
        out = []
        for k in range(16):
            a = tau * k / 16.0
            ca, sa = cos(a), sin(a)
            sx = (1.0 if sa >= 0 else -1.0) * (abs(sa) ** 0.78) * rx_pad * sx_scale * s
            sy = -(1.0 if ca >= 0 else -1.0) * (abs(ca) ** 0.78) * ry_pad * sy_scale
            out.append(Vector((ball_center.x + sx, ball_center.y + y_shift + sy, z_val)))
        return out

    z_mid = sole_z + pad_height * 0.56
    mid_canon = _foot_ring(z_mid, 1.05, 1.06, y_shift=-ry_pad * 0.14)
    sole_canon = _foot_ring(sole_z, 1.02, 1.00, y_shift=-ry_pad * 0.08)

    best_cost, best_shift, best_rev = 1e18, 0, False
    for rev in (False, True):
        cand = list(reversed(mid_canon)) if rev else list(mid_canon)
        for sh in range(16):
            sh_c = cand[sh:] + cand[:sh]
            cost = sum((v.co - p).length_squared for v, p in zip(ball_top_ring, sh_c))
            if cost < best_cost:
                best_cost, best_shift, best_rev = cost, sh, rev

    def _apply(lst):
        c = list(reversed(lst)) if best_rev else list(lst)
        return c[best_shift:] + c[:best_shift]

    def _unorder(lst):
        un = lst[-best_shift:] + lst[:-best_shift]
        return list(reversed(un)) if best_rev else un

    ball_mid = [bm.verts.new(p) for p in _apply(mid_canon)]
    ball_sole = [bm.verts.new(p) for p in _apply(sole_canon)]
    bridge_rings(bm, ball_top_ring, ball_mid, region_layer, foot_region)
    bridge_rings(bm, ball_mid, ball_sole, region_layer, foot_region)

    sole_c = _unorder(ball_sole)
    mid_c = _unorder(ball_mid)

    # Close plantar sole cleanly with a 5x5 quad pad grid (9 interior cushioned sole verts)
    grid = [[None] * 5 for _ in range(5)]
    grid[0] = [sole_c[14], sole_c[15], sole_c[0], sole_c[1], sole_c[2]]
    grid[4] = [sole_c[10], sole_c[9], sole_c[8], sole_c[7], sole_c[6]]
    for r in range(1, 4):
        grid[r][0] = sole_c[14 - r]
        grid[r][4] = sole_c[2 + r]
    for r in range(1, 4):
        for c in range(1, 4):
            u, v_f = c / 4.0, r / 4.0
            p = grid[0][c].co.lerp(grid[4][c].co, v_f)
            p.z = sole_z - 0.004 * sin(pi * u) * sin(pi * v_f)
            grid[r][c] = bm.verts.new(p)
    for r in range(4):
        for c in range(4):
            new_face(bm, (grid[r][c], grid[r][c + 1], grid[r + 1][c + 1], grid[r + 1][c]), region_layer, foot_region)

    def _find_band_face(ring_a_c, ring_b_c, i0, i1):
        vs = {ring_a_c[i0], ring_a_c[i1], ring_b_c[i1], ring_b_c[i0]}
        for f in ring_a_c[i0].link_faces:
            if set(f.verts) == vs:
                return f
        return None

    hoof_anchors = []
    for band_pairs, path_specs in toe_specs:
        faces = [f for i0, i1 in band_pairs if (f := _find_band_face(mid_c, sole_c, i0, i1)) is not None]
        if faces:
            extrude_digit(bm, faces, path_specs, region_layer, foot_region)
            last_c, last_dir, last_rx, last_rz_top, last_rz_bot = path_specs[-1]
            hoof_anchors.append((last_c, last_dir.normalized(), last_rx, last_rz_top, last_rz_bot))
    return hoof_anchors


def assert_manifold(bm, label="cage"):
    """Fail immediately if the BMesh cage has any non-manifold or wire edges."""
    bad = [e for e in bm.edges if not e.is_manifold]
    if bad:
        raise RuntimeError(f"{label} has {len(bad)} non-manifold edge(s)!")
