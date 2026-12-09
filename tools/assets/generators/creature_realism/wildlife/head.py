"""Closed quad-flow skull, jaw, trunk and cranial features for Frontier Fauna (ADR-0069).

Generalises the Raptor/Parasaurolophus manifold skull split: the 32-vert occiput ring is
bridged by seven pharynx vertices into a 24-vert upper skull loop and a 24-vert lower jaw
loop, then each is lofted through species `head` stations (skin, keratin beak or trunk).
Ring columns: 0 = dorsal midline, 1..8 = left side down to the lip, 9..15 = palate,
16..23 = right side. Eye sockets, nostrils, ears, horns, crests and frills are carved or
extruded from named faces, so every species keeps a closed, outward-wound manifold.
"""

from math import cos, pi, radians, sin, tau

import bmesh
from mathutils import Quaternion, Vector

from generators.creature_realism.herbivores import cage_ops
from generators.creature_realism.herbivores.cage_ops import bridge_rings, carve_eye_socket, carve_nostril, new_face

from .anatomy import head_basis

REGION_TRUNK = 26
REGION_EAR = 27
UPPER_FRACS = (0.05, 0.16, 0.30, 0.46, 0.63, 0.79, 0.91, 1.00)
UPPER_WPROF = (0.38, 0.72, 0.92, 0.98, 1.00, 1.03, 1.00, 0.95)
LOWER_FRACS = (0.14, 0.30, 0.48, 0.66, 0.82, 0.93, 0.98, 1.00)
LOWER_WMULT = (1.02, 1.00, 0.96, 0.89, 0.78, 0.58, 0.32, 0.00)
KIND_REGION = {"skin": cage_ops.REGION_HEAD, "beak": cage_ops.REGION_BEAK_UPPER, "trunk": REGION_TRUNK}
FEATURE_REGION = {"horn": cage_ops.REGION_HORN, "frill": cage_ops.REGION_FRILL, "crest": cage_ops.REGION_CREST,
                  "ear": REGION_EAR}


class HeadFrame:
    """Head-space helper: `pt(along, up, x)` in head length / depth / meters."""

    def __init__(self, frame):
        spec, sc = frame["spec"], frame["scale"]
        self.sb, self.sn, self.fwd, self.up, self.hlen = head_basis(frame["bones"])
        head = spec["skeleton"]["head"]
        self.depth = head["depth"] * sc
        self.width = head["width"] * sc
        self.sc = sc

    def pt(self, along, up_f, x=0.0):
        return self.sb + self.fwd * (along * self.hlen) + self.up * (up_f * self.depth) + Vector((x, 0.0, 0.0))

    def vec(self, along, up, x):
        return (self.fwd * along + self.up * up + Vector((x, 0.0, 0.0))).normalized()


def _upper_ring(hf, st):
    along, zt, zl, wt, wl, brow, cheek, vault = st[:8]
    kind = st[8]
    pts = [None] * 24
    pts[0] = hf.pt(along, zt)
    for j in range(1, 9):
        f = UPPER_FRACS[j - 1]
        w = (wt * (1.0 - f) + wl * f) * UPPER_WPROF[j - 1] * hf.width
        if j in (2, 3):
            w += brow * hf.width * (1.0 if j == 2 else 0.75)
        if j in (5, 6):
            w += cheek * hf.width
        zf = zt * (1.0 - f) + zl * f + (brow * 0.25 if j == 2 else 0.0)
        pts[j] = hf.pt(along, zf, w)
        pts[24 - j] = hf.pt(along, zf, -w)
    inner = max(0.004 * hf.sc, wl * hf.width * 0.82)
    for col, wx, vz in ((9, 0.85, 0.20), (10, 0.58, 0.56), (11, 0.28, 0.90), (12, 0.00, 1.00)):
        zf = zl + vault * vz
        pts[col] = hf.pt(along, zf, inner * wx)
        if col != 12:
            pts[24 - col] = hf.pt(along, zf, -inner * wx)
    return pts, kind


def _tube_ring(hf, center, tangent, radius, flat=1.0):
    """24-vert circular ring (col 0 dorsal, increasing toward +X) perpendicular to `tangent`."""
    t = tangent.normalized()
    lat = Vector((1.0, 0.0, 0.0))
    up = t.cross(lat).normalized()
    if up.dot(hf.up) < 0.0:
        up = -up
    lat = up.cross(t).normalized()
    if lat.x < 0.0:
        lat = -lat
    return [center + lat * (sin(tau * j / 24) * radius) + up * (cos(tau * j / 24) * radius * flat) for j in range(24)]


def _close_tip(bm, ring, hf, reg_layer, outer, inner_cols, inner_region, push):
    c = sum((v.co for v in ring), Vector()) / 24.0 + hf.fwd * push
    front = [bm.verts.new(v.co.lerp(c, 0.38) + hf.fwd * (push * 0.6)) for v in ring]
    for k in range(24):
        kn = (k + 1) % 24
        reg = inner_region if k in inner_cols else outer
        new_face(bm, (ring[k], ring[kn], front[kn], front[k]), reg_layer, reg)
    return front


def build_upper(bm, occ, frame, reg_layer):
    """Split the occiput, loft the upper skull (and trunk), close it; return rings and face grid."""
    hf = HeadFrame(frame)
    spec = frame["spec"]["head"]
    left_c, right_c = occ[8].co, occ[24].co
    pharynx = []
    for i in range(1, 8):
        t = i / 8.0
        arch = sin(pi * t)
        pharynx.append(bm.verts.new(left_c.lerp(right_c, t) - hf.fwd * (0.02 * hf.depth * arch)
                                    + hf.up * (0.10 * hf.depth * arch)))
    upper_start = [occ[k] for k in range(0, 9)] + pharynx + [occ[k] for k in range(24, 32)]
    lower_start = ([pharynx[3], pharynx[2], pharynx[1], pharynx[0], occ[8]] + [occ[k] for k in range(9, 25)]
                   + [pharynx[6], pharynx[5], pharynx[4]])

    rings, grid, kinds, lips = [upper_start], {}, [], []
    for r_idx, st in enumerate(spec["upper"]):
        pts, kind = _upper_ring(hf, st)
        lips.append((pts[8].copy(), pts[16].copy(), st[0]))
        ring = [bm.verts.new(p) for p in pts]
        prev = rings[-1]
        for k in range(24):
            kn = (k + 1) % 24
            if 8 <= k <= 15:
                reg = cage_ops.REGION_ORAL_THROAT if r_idx == 0 else cage_ops.REGION_ORAL_UPPER
            else:
                reg = KIND_REGION[kind]
            grid[(r_idx, k)] = new_face(bm, (prev[k], prev[kn], ring[kn], ring[k]), reg_layer, reg)
        rings.append(ring)
        kinds.append(kind)

    trunk = spec.get("trunk", ())
    trunk_centers = []
    if trunk:
        last_mouth = sum((v.co for v in rings[-1]), Vector()) / 24.0
        if spec.get("trunk_space") == "world":
            # (forward m, down m, radius m) from the premaxilla ring centre, authored size.
            centers = [last_mouth + Vector((0.0, -a * hf.sc, -u * hf.sc)) for a, u, _ in trunk]
        else:
            centers = [hf.pt(a, u) for a, u, _ in trunk]
        chain = [last_mouth] + centers
        for i, (a, u, rad) in enumerate(trunk):
            tangent = chain[i + 2] - chain[i] if i + 2 < len(chain) else chain[i + 1] - chain[i]
            pts = _tube_ring(hf, centers[i], tangent, rad * hf.sc, flat=0.92)
            ring = [bm.verts.new(p) for p in pts]
            bridge_rings(bm, rings[-1], ring, reg_layer, REGION_TRUNK)
            rings.append(ring)
            trunk_centers.append(centers[i])
        tip = rings[-1]
        tc = sum((v.co for v in tip), Vector()) / 24.0
        t_dir = (centers[-1] - centers[-2]).normalized()
        front = [bm.verts.new(v.co.lerp(tc, 0.40) + t_dir * (trunk[-1][2] * hf.sc * 0.35)) for v in tip]
        for k in range(24):
            new_face(bm, (tip[k], tip[(k + 1) % 24], front[(k + 1) % 24], front[k]), reg_layer, REGION_TRUNK)
        _fill_cap(bm, front, reg_layer, lambda k: cage_ops.REGION_NOSTRIL if 3 <= k <= 9 else REGION_TRUNK)
    else:
        tip_kind = KIND_REGION[kinds[-1]]
        front = _close_tip(bm, rings[-1], hf, reg_layer, tip_kind, range(8, 16), cage_ops.REGION_ORAL_UPPER,
                           0.018 * hf.hlen)
        _fill_cap(bm, front, reg_layer, lambda k: cage_ops.REGION_ORAL_UPPER if k >= 8 else tip_kind)
    return {"rings": rings, "grid": grid, "lower_start": lower_start, "hf": hf, "trunk_centers": trunk_centers,
            "upper_lips": lips}


def _fill_cap(bm, front, reg_layer, region_of):
    """Close a 24-vert bilateral ring with mirrored quad strips (no star pole)."""
    new_face(bm, (front[0], front[1], front[23]), reg_layer, region_of(0))
    for k in range(1, 11):
        new_face(bm, (front[k], front[k + 1], front[23 - k], front[24 - k]), reg_layer, region_of(k))
    new_face(bm, (front[11], front[12], front[13]), reg_layer, region_of(11))


def build_lower(bm, lower_start, frame, reg_layer):
    """Loft the mandible, oral floor and (optional) lower beak; return lip lines."""
    hf = HeadFrame(frame)
    rings = [lower_start]
    lips = []
    for r_idx, (along, zl, zb, wl, wb, fdepth, kind) in enumerate(frame["spec"]["head"]["lower"]):
        pts = [None] * 24
        inner = max(0.004 * hf.sc, wl * hf.width * 0.78)
        for col, wx, dz in ((0, 0.00, 1.00), (1, 0.30, 0.92), (2, 0.60, 0.54), (3, 0.85, 0.15), (4, 1.00, 0.00)):
            px = (wl * hf.width if col == 4 else inner) * wx
            pts[col] = hf.pt(along, zl - fdepth * dz, px)
            if col:
                pts[24 - col] = hf.pt(along, zl - fdepth * dz, -px)
        for idx, col in enumerate(range(5, 13)):
            f = LOWER_FRACS[idx]
            wv = (wl * (1.0 - f) + wb * f) * LOWER_WMULT[idx] * hf.width
            pts[col] = hf.pt(along, zl * (1.0 - f) + zb * f, wv)
            if col != 12:
                pts[24 - col] = hf.pt(along, zl * (1.0 - f) + zb * f, -wv)
        ring = [bm.verts.new(p) for p in pts]
        prev = rings[-1]
        outer = cage_ops.REGION_BEAK_LOWER if kind == "beak" else cage_ops.REGION_JAW
        for k in range(24):
            kn = (k + 1) % 24
            if k <= 3 or k >= 20:
                reg = cage_ops.REGION_ORAL_THROAT if r_idx == 0 else cage_ops.REGION_ORAL_LOWER
            else:
                reg = outer
            new_face(bm, (prev[k], ring[k], ring[kn], prev[kn]), reg_layer, reg)
        rings.append(ring)
        lips.append((pts[4].copy(), pts[20].copy(), along))
    tip = rings[-1]
    c = sum((v.co for v in tip), Vector()) / 24.0 + hf.fwd * (0.012 * hf.hlen)
    front = [bm.verts.new(v.co.lerp(c, 0.38) + hf.fwd * (0.008 * hf.hlen)) for v in tip]
    last_kind = frame["spec"]["head"]["lower"][-1][6]
    outer = cage_ops.REGION_BEAK_LOWER if last_kind == "beak" else cage_ops.REGION_JAW
    for k in range(24):
        kn = (k + 1) % 24
        reg = cage_ops.REGION_ORAL_LOWER if (k <= 3 or k >= 20) else outer
        new_face(bm, (tip[k], front[k], front[kn], tip[kn]), reg_layer, reg)
    new_face(bm, (front[0], front[23], front[1]), reg_layer, cage_ops.REGION_ORAL_LOWER)
    for k in range(1, 11):
        reg = cage_ops.REGION_ORAL_LOWER if k <= 3 else outer
        new_face(bm, (front[k], front[24 - k], front[23 - k], front[k + 1]), reg_layer, reg)
    new_face(bm, (front[11], front[13], front[12]), reg_layer, outer)
    return lips


def extrude_feature(bm, faces, segments, reg_layer, region):
    """Extrude a face strip through `(center, axis_a, ra, axis_b, rb)` ellipses (closed, no bulkheads)."""
    cur = [f for f in faces if f.is_valid]
    for center, axis_a, ra, axis_b, rb in segments:
        geom = cur + list({e for f in cur for e in f.edges}) + list({v for f in cur for v in f.verts})
        ext = bmesh.ops.extrude_face_region(bm, geom=geom)
        tip_verts = [g for g in ext["geom"] if isinstance(g, bmesh.types.BMVert)]
        new_faces = [g for g in ext["geom"] if isinstance(g, bmesh.types.BMFace)]
        for f in new_faces:
            f[reg_layer] = region
        tip_set = set(tip_verts)
        for f in bm.faces:
            if f.is_valid and all(v in tip_set for v in f.verts):
                f[reg_layer] = region
        c0 = sum((v.co for v in tip_verts), Vector()) / max(len(tip_verts), 1)
        for v in tip_verts:
            d = v.co - c0
            a, b = d.dot(axis_a), d.dot(axis_b)
            mag = max((a * a + b * b) ** 0.5, 1e-6)
            v.co = center + axis_a * (a / mag * ra) + axis_b * (b / mag * rb)
        cur = [f for f in new_faces if f.is_valid and all(v in tip_set for v in f.verts)]
    return cur


def _rotated(vec, axis, deg):
    return Quaternion(axis, radians(deg)) @ vec


def carve_features(bm, upper, frame, reg_layer):
    """Eye sockets, nostrils and extruded ears/horns/crests/frills from the spec's face lists."""
    hf, grid = upper["hf"], upper["grid"]
    head = frame["spec"]["head"]
    skel_head = frame["spec"]["skeleton"]["head"]
    bmesh.ops.recalc_face_normals(bm, faces=list(bm.faces))
    landmarks = {}

    feats = head.get("features", [])
    for feat in feats:
        for side in ((1, -1) if feat.get("paired", True) else (1,)):
            faces = []
            for r, c in feat["faces"]:
                col = c if side > 0 else 23 - c
                if (r, col) in grid and grid[(r, col)].is_valid:
                    faces.append(grid[(r, col)])
            base = sum((f.calc_center_median() for f in faces), Vector()) / max(len(faces), 1)
            segs = []
            world = feat.get("space") == "world"
            fwd = Vector((0.0, -1.0, 0.0)) if world else hf.fwd
            upv = Vector((0.0, 0.0, 1.0)) if world else hf.up
            for along, up_f, out_f, ra, rb in feat["path"]:
                d = fwd * (along * hf.hlen) + upv * (up_f * hf.depth) + Vector((side * out_f * hf.width, 0, 0))
                segs.append(base + d)
            axis_spec = feat.get("axes", "x")
            segments = []
            for i, (center, (_, _, _, ra, rb)) in enumerate(zip(segs, feat["path"])):
                tangent = (segs[min(i + 1, len(segs) - 1)] - (segs[i - 1] if i else base)).normalized()
                a = Vector((1.0, 0.0, 0.0)) if axis_spec == "x" else hf.fwd.copy()
                a = (a - tangent * a.dot(tangent)).normalized()
                b = tangent.cross(a).normalized()
                segments.append((center, a, ra * hf.width, b, rb * hf.width))
            extrude_feature(bm, faces, segments, reg_layer, FEATURE_REGION[feat["kind"]])
            landmarks.setdefault(f"feature_{feat['kind']}", []).append((base, segs[-1]))

    bmesh.ops.recalc_face_normals(bm, faces=list(bm.faces))
    eye = head["eye"]
    rad = skel_head["eye_radius"] * hf.sc
    rows, cols = eye["rows"], eye["cols"]
    for side in (1, -1):
        cs = cols if side > 0 else tuple(23 - c for c in cols)
        faces = [grid[(r, c)] for r in rows for c in cs if (r, c) in grid]
        center_v = upper["rings"][rows[0] + 1][max(cs) if side > 0 else max(cs)]
        gaze = (Vector((side * eye.get("lateral", 0.92), 0.0, 0.0)) + hf.fwd * eye.get("forward", 0.30)
                + hf.up * eye.get("up", 0.04)).normalized()
        center = center_v.co.copy() + gaze * (rad * eye.get("bulge", 0.10)) - gaze * (rad * 0.85)
        carve_eye_socket(bm, faces, center, gaze, hf.up, rad, reg_layer,
                         brow_lift_scale=eye.get("brow", 0.18), lid_open_v=eye.get("open_v", 0.80),
                         lid_open_h=eye.get("open_h", 1.10), scowl=eye.get("scowl", 0.04))
        key = "l" if side > 0 else "r"
        landmarks[f"eye_center_{key}"] = center
        landmarks[f"eye_gaze_{key}"] = gaze
    landmarks["eye_radius"] = rad

    nos = head.get("nostril")
    if nos:
        for side in (1, -1):
            col = nos["col"] if side > 0 else 23 - nos["col"]
            faces = [grid[(r, col)] for r in nos["rows"] if (r, col) in grid and grid[(r, col)].is_valid]
            carve_nostril(bm, faces, side, reg_layer, r_long=nos["long"] * hf.depth, r_short=nos["short"] * hf.depth,
                          tilt=nos.get("tilt", 0.25), pit_depth=nos["short"] * hf.depth * 0.9)
    return landmarks
