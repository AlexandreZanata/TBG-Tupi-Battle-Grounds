"""Closed two-manifold quad-flow cage builder for Brontosaurus excelsus (LOD0..LOD3).

Builds pure quad rings (`SPINE_SIDES` = 28/20/12/8 by LOD) with explicit face tags
(`cr_region`), true quad-port bridged shoulder & hip muscle slings, a closed manifold
pharynx split for skull & mandible animation, recessed nostrils/eye sockets, and
sauropod crescentic forefeet / 3-claw plantigrade hindfeet.
"""

from math import cos, pi, sin
import bpy
import bmesh
from mathutils import Vector

from . import anatomy

# Ring resolution profiles indexed by LOD (keeps triangles within ART-010 ceilings: 10k / 5k / 2k / 600)
LOD_PROFILES = {
    0: {"spine_sides": 32, "limb_sides": 16, "port_w": 4, "port_h": 4, "jaw_steps": 8},
    1: {"spine_sides": 20, "limb_sides": 12, "port_w": 3, "port_h": 3, "jaw_steps": 5},
    2: {"spine_sides": 12, "limb_sides": 8, "port_w": 2, "port_h": 2, "jaw_steps": 4},
    3: {"spine_sides": 6, "limb_sides": 4, "port_w": 1, "port_h": 1, "jaw_steps": 2},
}


def _face(bm, verts, layer, region):
    try:
        f = bm.faces.new(verts)
        f[layer] = region
        return f
    except ValueError:
        return None


def _cap_ring_grid(bm, ring, flip, layer, region):
    """Cap a `2n`-vertex closed ring cleanly using mirrored quads (zero N-gons or polar spikes)."""
    n = len(ring)
    half = n // 2
    # Pair dorsal-to-ventral chords across left & right halves
    created = []
    for k in range(half):
        k_next = (k + 1) % n
        opp = (n - k) % n
        opp_next = (n - k_next) % n
        if k == 0:
            tri = [ring[0], ring[1], ring[n - 1]]
            created.append(_face(bm, tri[::-1] if flip else tri, layer, region))
        elif k_next == half:
            tri = [ring[k], ring[half], ring[opp]]
            created.append(_face(bm, tri[::-1] if flip else tri, layer, region))
        else:
            q = [ring[k], ring[k_next], ring[opp_next], ring[opp]]
            created.append(_face(bm, q[::-1] if flip else q, layer, region))
    return created


def _bridge_loops(bm, loop_a, loop_b, layer, region, offset=0):
    """Connect two same-length ordered vertex rings with clean quads."""
    n = len(loop_a)
    faces = []
    for k in range(n):
        a0 = loop_a[k]
        a1 = loop_a[(k + 1) % n]
        b0 = loop_b[(k + offset) % n]
        b1 = loop_b[(k + 1 + offset) % n]
        faces.append(_face(bm, (a0, b0, b1, a1), layer, region))
    return faces


def _find_best_alignment(bm, hole_verts, limb_ring):
    """Rotate/reverse limb ring order so quad bridges never twist."""
    hc = sum((v.co for v in hole_verts), Vector()) / len(hole_verts)
    lc = sum((v.co for v in limb_ring), Vector()) / len(limb_ring)
    n = len(hole_verts)
    best_off, best_rev, best_cost = 0, False, 1e18
    for rev in (False, True):
        cand = list(reversed(limb_ring)) if rev else limb_ring
        for off in range(n):
            cost = sum((hole_verts[k].co - cand[(k + off) % n].co).length for k in range(n))
            # Prefer matching normal orientation around ring center
            if cost < best_cost:
                best_cost = cost
                best_off = off
                best_rev = rev
    ordered = list(reversed(limb_ring)) if best_rev else limb_ring
    return [ordered[(k + best_off) % n] for k in range(n)]


def _extract_ordered_boundary(faces_to_remove):
    """Delete a patch of faces and return the ordered boundary vertex loop."""
    edge_set = set()
    for f in faces_to_remove:
        for e in f.edges:
            edge_set.add(e)
    for f in list(faces_to_remove):
        if f.is_valid:
            faces_to_remove_bm = f
            break
    # Collect perimeter edges belonging to exactly 1 face in `faces_to_remove`
    remove_set = set(faces_to_remove)
    perim_edges = [e for e in edge_set if sum(1 for lf in e.link_faces if lf in remove_set) == 1]
    adj = {}
    for e in perim_edges:
        v0, v1 = e.verts[0], e.verts[1]
        adj.setdefault(v0, []).append(v1)
        adj.setdefault(v1, []).append(v0)

    start = perim_edges[0].verts[0]
    loop = [start]
    prev = None
    cur = start
    while True:
        nbrs = [nv for nv in adj[cur] if nv is not prev]
        if not nbrs or nbrs[0] is start:
            break
        prev, cur = cur, nbrs[0]
        loop.append(cur)
    return loop


def _select_stations_for_lod(stations, lod):
    """Keep all limb-port spans + essential neck/tail rings while coarsening long mid-spans for LOD3."""
    if lod <= 1:
        return stations
    if lod == 2:
        drop = {1, 3, 5, 22, 24}
        return [s for i, s in enumerate(stations) if i not in drop]
    # LOD 3: coarse structural silhouette keeping pelvis & shoulder spans >= 2 axial segs each
    keep_indices = {0, 4, 8, 9, 10, 12, 14, 16, 17, 19, 21, 24, 27, 28}
    return [s for i, s in enumerate(stations) if i in keep_indices and i < len(stations)]


def _subselect_limb_stations(stations, lod):
    if lod <= 2:
        return stations
    # Keep shoulder/hip, mid, knee/elbow, ankle/wrist, sole (5 rings)
    return [stations[i] for i in (0, 2, 5, 7, 9)]


def _build_limb(bm, stations, sides, sgn, is_hind, p, layer, limb_region, foot_region):
    """Loft a columnar sauropod limb from upper socket down to crescentic/3-toed foot sole."""
    L, W = p["L"], p["W"]
    rings = []
    # Orient ring index 0 toward outward flank (`+sgn * X`), rotating CCW from above
    n_st = len(stations)
    for si, (cx, cy, cz, rx, ry, heel_pad) in enumerate(stations):
        ring = []
        foot_blend = max(0.0, (si - (n_st - 4)) / 3.0)
        for k in range(sides):
            ang = 2.0 * pi * k / sides
            dx = cos(ang) * rx
            dy = sin(ang) * ry
            # Sauropod feet flare anteriorly (-Y) and push a bulbous heel pad posteriorly (+Y)
            if foot_blend > 0.0:
                if sin(ang) < 0.0:
                    # Anterior toe arc / 3-claw or thumb-claw silhouette
                    lobe = 1.0 + (0.16 if is_hind else 0.12) * abs(sin(3.0 * ang)) * foot_blend
                    dy *= lobe
                else:
                    # Cushion heel pad behind metacarpals/metatarsals
                    dy += heel_pad * sin(ang) * foot_blend
            # Slight anterior knee patella forward pinch
            if is_hind and si in (2, 3) and sin(ang) < -0.5:
                dy -= 0.05 * L * (-sin(ang) - 0.5)
            ring.append(bm.verts.new((cx + dx, cy + dy, cz)))
        rings.append(ring)

    for i in range(n_st - 1):
        reg = foot_region if i >= n_st - 4 else limb_region
        _bridge_loops(bm, rings[i], rings[i + 1], layer, reg)

    _cap_ring_grid(bm, rings[-1], flip=False, layer=layer, region=foot_region)
    return rings[0]


def _build_diplodocid_head_and_jaw(bm, occiput_ring, landmarks, p, lod, layer):
    """Split occiput ring cleanly across closed-manifold pharynx into upper skull/snout and lower jaw."""
    L, H = p["L"], p["H"]
    sides = len(occiput_ring)
    corner_l = max(2, sides // 4)
    corner_r = sides - corner_l
    mouth_l = occiput_ring[corner_l]
    mouth_r = occiput_ring[corner_r]

    # Pharynx bridge vertices (`L -> R`, odd count >= 3 for symmetric palatal midline)
    ph_count = max(3, (sides // 4) | 1)
    if ph_count % 2 == 0:
        ph_count += 1
    pharynx = []
    for i in range(ph_count):
        t = (i + 1) / (ph_count + 1)
        pos = mouth_l.co.lerp(mouth_r.co, t)
        pos.y += 0.04 * L * H
        pos.z -= 0.015 * L * H
        pharynx.append(bm.verts.new(pos))

    # Upper skull loop (`+Z -> +X corner_l -> palate L..R -> -X corner_r -> +Z`)
    upper_loop = (
        [occiput_ring[k] for k in range(0, corner_l + 1)]
        + pharynx
        + [occiput_ring[k] for k in range(corner_r, sides)]
    )
    # Lower mandible loop (`-X corner_r -> floor R..L -> +X corner_l -> chin -Z -> -X corner_r`)
    lower_loop = (
        [mouth_r]
        + list(reversed(pharynx))
        + [occiput_ring[k] for k in range(corner_l, corner_r)]
    )

    head_o = landmarks["head_origin"]
    head_tip = landmarks["head_tip"]
    jaw_p = landmarks["jaw_pivot"]
    jaw_t = landmarks["jaw_tip"]
    n_steps = LOD_PROFILES[lod]["jaw_steps"]

    # Precompute loop parameterizations `(kind, param)` for clean untwisted skull lofting
    upper_left_n = corner_l
    upper_pal_n = ph_count + 2  # includes mouth_l and mouth_r anchors
    u_rings = [upper_loop]
    for st in range(1, n_steps + 1):
        t = st / n_steps
        center = head_o.lerp(head_tip, t * 0.94)
        rx = (0.24 - 0.09 * (t ** 0.85)) * L * H
        rz_top = (0.22 - 0.135 * t) * L * H
        # Slight diplodocid forehead rise near eyes (`t ~ 0.35`) and sloping rounded muzzle
        brow_bump = 0.028 * L * H * max(0.0, 1.0 - abs(t - 0.34) / 0.22)
        ring = []
        for k in range(len(upper_loop)):
            if k <= upper_left_n:
                ang = (pi * 0.5) * (k / max(1, upper_left_n))
                sx, cz = sin(ang), cos(ang)
                px = center.x + sx * rx
                py = center.y - 0.05 * cz * L * H
                pz = center.z + cz * (rz_top + brow_bump)
            elif k <= upper_left_n + ph_count:
                # Interior pharynx -> palatal roof (`+X` -> `-X`), vaulted slightly upward inside mouth
                frac = (k - upper_left_n) / (ph_count + 1)
                arch_x = 1.0 - 2.0 * frac
                px = center.x + arch_x * rx * 0.92
                py = center.y + 0.02 * L * H
                pz = center.z + 0.025 * (1.0 - arch_x * arch_x) * L * H
            else:
                k_right = k - (upper_left_n + ph_count)
                right_total = sides - corner_r
                ang = (pi * 0.5) * (1.0 - (k_right - 1) / max(1, right_total))
                sx, cz = -sin(ang), cos(ang)
                px = center.x + sx * rx
                py = center.y - 0.05 * cz * L * H
                pz = center.z + cz * (rz_top + brow_bump)
            # Carve dorsal retracted nostril pockets at t in [0.46, 0.72]
            if 0.44 <= t <= 0.76 and 0.15 * rx < abs(px - center.x) < 0.65 * rx and pz > center.z + 0.45 * rz_top:
                pz -= 0.024 * L * H
            ring.append(bm.verts.new((px, py, pz)))
        u_rings.append(ring)

    for i in range(len(u_rings) - 1):
        _bridge_loops(bm, u_rings[i], u_rings[i + 1], layer, anatomy.REGION_HEAD)
    _cap_ring_grid(bm, u_rings[-1], flip=False, layer=layer, region=anatomy.REGION_HEAD)

    l_rings = [lower_loop]
    n_lsteps = max(3, n_steps)
    jaw_arch_count = corner_r - corner_l
    for st in range(1, n_lsteps + 1):
        t = st / n_lsteps
        center = jaw_p.lerp(jaw_t, t * 0.96)
        rx = (0.205 - 0.08 * (t ** 0.85)) * L * H
        rz_bot = (0.14 - 0.06 * t) * L * H
        ring = []
        for k in range(len(lower_loop)):
            if k <= ph_count + 1:
                # Oral floor & tongue bed: `mouth_r` (`-X`) -> `mouth_l` (`+X`)
                frac = k / (ph_count + 1)
                arch_x = -1.0 + 2.0 * frac
                px = center.x + arch_x * rx * 0.92
                py = center.y + 0.015 * L * H
                pz = center.z - 0.02 * (1.0 - arch_x * arch_x) * L * H
            else:
                # Outer mandible arch: `+X mouth_l` -> ventral chin (`-Z`) -> `-X mouth_r`
                k_arc = k - (ph_count + 1)
                ang = pi * k_arc / max(1, jaw_arch_count)
                px = center.x + cos(ang) * rx
                py = center.y - 0.02 * sin(ang) * L * H
                pz = center.z - sin(ang) * rz_bot
            ring.append(bm.verts.new((px, py, pz)))
        l_rings.append(ring)

    for i in range(len(l_rings) - 1):
        _bridge_loops(bm, l_rings[i], l_rings[i + 1], layer, anatomy.REGION_JAW)
    _cap_ring_grid(bm, l_rings[-1], flip=False, layer=layer, region=anatomy.REGION_JAW)


def build_cage(landmarks, lod=0, name="Brontosaurus_Cage"):
    """Build closed two-manifold quad-flow cage for `Brontosaurus excelsus` at requested LOD."""
    p = landmarks["params"]
    prof = LOD_PROFILES[lod]
    sides = prof["spine_sides"]
    limb_sides = prof["limb_sides"]

    bm = bmesh.new()
    layer = bm.faces.layers.int.new("cr_region")

    all_stations = anatomy.axial_stations(p)
    stations = _select_stations_for_lod(all_stations, lod)

    rings = []
    for st in stations:
        pts = anatomy.shaped_axial_ring(st, sides)
        ring = [bm.verts.new(pt) for pt in pts]
        rings.append((ring, st[-1]))

    # Track pelvis & shoulder axial span indices in `stations` carefully
    # Notice `pelvis` ends near y ~ 1.70*L, `shoulder` ends near y ~ -2.90*L
    ring_faces = []
    for i in range(len(rings) - 1):
        r0, reg0 = rings[i]
        r1, reg1 = rings[i + 1]
        reg = reg1 if reg0 == anatomy.REGION_TAIL and reg1 != anatomy.REGION_TAIL else reg0
        row = _bridge_loops(bm, r0, r1, layer, reg)
        ring_faces.append(row)

    # Cap whip tail tip cleanly
    _cap_ring_grid(bm, rings[0][0], flip=True, layer=layer, region=anatomy.REGION_TAIL)

    # Find ring indices centered around pelvis (y ~ 2.38*L) and shoulder (y ~ -2.25*L)
    ys = [st[0] for st in stations]
    pelvis_y = landmarks["pelvis_center_y"]
    shoulder_y = landmarks["shoulder_center_y"]
    p_seg_center = min(range(len(ring_faces)), key=lambda idx: abs((ys[idx] + ys[idx + 1]) * 0.5 - pelvis_y))
    s_seg_center = min(range(len(ring_faces)), key=lambda idx: abs((ys[idx] + ys[idx + 1]) * 0.5 - shoulder_y))

    def _open_and_bridge_limb(seg_c, limb_st, sgn, is_hind, reg_limb, reg_foot):
        pw = min(prof["port_w"], len(ring_faces) - 2)
        ph = prof["port_h"]
        start_seg = max(1, min(len(ring_faces) - ph - 1, seg_c - ph // 2))
        axial_ids = range(start_seg, start_seg + ph)
        k_center = int(round(sides * (0.31 if sgn > 0 else 0.69)))
        k_start = k_center - pw // 2
        patch_faces = []
        for s_idx in axial_ids:
            row = ring_faces[s_idx]
            for dk in range(pw):
                f = row[(k_start + dk) % sides]
                if f is not None and f.is_valid:
                    patch_faces.append(f)
        hole_loop = _extract_ordered_boundary(patch_faces)
        bmesh.ops.delete(bm, geom=patch_faces, context="FACES_ONLY")

        limb_top = _build_limb(bm, _subselect_limb_stations(limb_st, lod), limb_sides, sgn, is_hind, p, layer, reg_limb, reg_foot)
        if len(hole_loop) == len(limb_top):
            aligned = _find_best_alignment(bm, hole_loop, limb_top)
            _bridge_loops(bm, hole_loop, aligned, layer, reg_limb)

    for sgn, fl_reg, hl_reg in (
        (1.0, anatomy.REGION_FORE_L, anatomy.REGION_HIND_L),
        (-1.0, anatomy.REGION_FORE_R, anatomy.REGION_HIND_R),
    ):
        _open_and_bridge_limb(
            s_seg_center, anatomy.forelimb_stations(p, sgn), sgn, False, fl_reg, anatomy.REGION_FOOT_FORE
        )
        _open_and_bridge_limb(
            p_seg_center, anatomy.hindlimb_stations(p, sgn), sgn, True, hl_reg, anatomy.REGION_FOOT_HIND
        )

    # Split anterior occiput ring cleanly into Upper Skull/Snout & Lower Jaw
    _build_diplodocid_head_and_jaw(bm, rings[-1][0], landmarks, p, lod, layer)

    # Remove orphaned interior edges/verts left by quad port removal
    loose_edges = [e for e in bm.edges if not e.link_faces]
    if loose_edges:
        bmesh.ops.delete(bm, geom=loose_edges, context="EDGES")
    loose_verts = [v for v in bm.verts if not v.link_faces]
    if loose_verts:
        bmesh.ops.delete(bm, geom=loose_verts, context="VERTS")

    # Tag dorsal vs belly regions cleanly across body torso for shading masks
    bm.faces.ensure_lookup_table()
    bm.normal_update()
    for f in bm.faces:
        if f[layer] == anatomy.REGION_BODY:
            c = f.calc_center_median()
            if f.normal.z > 0.35:
                f[layer] = anatomy.REGION_BACK
            elif f.normal.z < -0.25 or c.z < 2.65 * p["L"]:
                f[layer] = anatomy.REGION_BELLY

    bmesh.ops.recalc_face_normals(bm, faces=list(bm.faces))

    mesh = bpy.data.meshes.new(name)
    bm.to_mesh(mesh)
    bm.free()
    obj = bpy.data.objects.new(name, mesh)
    bpy.context.collection.objects.link(obj)
    for poly in obj.data.polygons:
        poly.use_smooth = True
    return obj
