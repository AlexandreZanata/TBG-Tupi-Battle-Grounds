"""Three-pass digital sculpt for Frontier Fauna high-poly bodies (ADR-0069).

Catmull-Clark subdivision (L2 for the projection target, L3 for the bake source) keeps the
`cr_region` tags, then numpy passes displace along the normal, every amplitude measured
against the local body, limb or head size so one engine fits a 2 m ceratopsian and a 6 m
mammoth:
  1. cranial osteology: brow arch, temporal fossa, jugal bar, masseter / jaw adductors,
     mandible contour, nasal ridge, keratin beak rims;
  2. myology: nuchal and cervical straps, scapula and deltoid, triceps, forearm extensors,
     rib arcs, flank hollow, iliac crest, caudofemoralis or gluteals, quadriceps, patella,
     gastrocnemius and Achilles, tail myosepta, belly sag;
  3. integument: reptile dorsal tubercles and osteoderms, joint folds and toe scute bands
     (scales); flow-aligned clumped fur locks with a hanging skirt (fur); overlapping
     contour-feather shingles (feathers).
"""

import bmesh
import bpy
import numpy as np

from generators.creature_realism.herbivores.cage_ops import (EYELID_NOSTRIL_REGIONS, FOOT_REGIONS, ORAL_REGIONS,
                                                              REGION_BEAK_LOWER, REGION_BEAK_UPPER, REGION_BODY,
                                                              REGION_FORE_FOOT_L, REGION_FORE_FOOT_R, REGION_FORE_L,
                                                              REGION_FORE_R, REGION_FRILL, REGION_FRILL_RIM,
                                                              REGION_HEAD, REGION_HIND_FOOT_L, REGION_HIND_FOOT_R,
                                                              REGION_HIND_L, REGION_HIND_R, REGION_HORN, REGION_JAW,
                                                              REGION_TAIL)

from .head import REGION_EAR, REGION_TRUNK

LIMB_REGIONS = (REGION_HIND_L, REGION_HIND_R, REGION_FORE_L, REGION_FORE_R)


def gauss3(pts, center, radii):
    d = (pts - np.asarray(center, dtype=np.float64)) / np.asarray(radii, dtype=np.float64)
    return np.exp(-np.sum(d * d, axis=1))


def capsule(pts, a, b, radius):
    a = np.asarray(a, dtype=np.float64)
    b = np.asarray(b, dtype=np.float64)
    ab = b - a
    t = np.clip(((pts - a) @ ab) / max(float(ab @ ab), 1e-12), 0.0, 1.0)
    d2 = np.sum((pts - (a + t[:, None] * ab)) ** 2, axis=1)
    return np.exp(-d2 / (radius * radius)) * np.sin(np.pi * t) ** 0.65


def value_noise(p, freq, seed=0):
    """Smooth 3D value noise in [0, 1] (hash lattice + quintic fade), vectorised."""
    q = p * freq
    i = np.floor(q).astype(np.int64)
    f = q - i
    u = f * f * f * (f * (f * 6.0 - 15.0) + 10.0)

    def h(dx, dy, dz):
        x = (i[:, 0] + dx) * 73856093
        y = (i[:, 1] + dy) * 19349663
        z = (i[:, 2] + dz) * 83492791
        v = (x ^ y ^ z ^ (seed * 2654435761)) & 0xFFFFFF
        v = (v * 1103515245 + 12345) & 0xFFFFFF
        return v / float(0xFFFFFF)

    out = 0.0
    for dx in (0, 1):
        wx = u[:, 0] if dx else 1.0 - u[:, 0]
        for dy in (0, 1):
            wy = u[:, 1] if dy else 1.0 - u[:, 1]
            for dz in (0, 1):
                wz = u[:, 2] if dz else 1.0 - u[:, 2]
                out = out + wx * wy * wz * h(dx, dy, dz)
    return out


def fbm(p, freq, octaves=3, seed=0):
    total, amp, norm = 0.0, 1.0, 0.0
    for o in range(octaves):
        total = total + amp * value_noise(p, freq * (2.03 ** o), seed + o * 17)
        norm += amp
        amp *= 0.52
    return total / norm


def apply_subsurf(obj, levels):
    mod = obj.modifiers.new("CR_Subsurf", "SUBSURF")
    mod.subdivision_type = "CATMULL_CLARK"
    mod.levels = levels
    mod.render_levels = levels
    deps = bpy.context.evaluated_depsgraph_get()
    mesh = bpy.data.meshes.new_from_object(obj.evaluated_get(deps), preserve_all_data_layers=True, depsgraph=deps)
    old = obj.data
    obj.modifiers.clear()
    obj.data = mesh
    bpy.data.meshes.remove(old)
    for p in obj.data.polygons:
        p.use_smooth = True


def vertex_regions(mesh):
    """Per-vertex region by priority (oral > eyelid/nostril > keratin > feet > limbs > tail > body)."""
    bm = bmesh.new()
    bm.from_mesh(mesh)
    layer = bm.faces.layers.int.get("cr_region")
    n = len(bm.verts)
    reg = np.zeros(n, dtype=np.int32)
    if layer is not None:
        prio = {r: 10 for r in ORAL_REGIONS}
        prio.update({r: 9 for r in EYELID_NOSTRIL_REGIONS})
        prio.update({REGION_BEAK_UPPER: 8, REGION_BEAK_LOWER: 8, REGION_HORN: 8, REGION_FRILL: 7, REGION_EAR: 7,
                     REGION_TRUNK: 6, REGION_JAW: 6, REGION_HEAD: 5})
        prio.update({r: 4 for r in FOOT_REGIONS})
        prio.update({r: 3 for r in LIMB_REGIONS})
        prio[REGION_TAIL] = 2
        best = np.full(n, -1, dtype=np.int32)
        for f in bm.faces:
            rid = f[layer]
            p = prio.get(rid, 1)
            for v in f.verts:
                if p > best[v.index]:
                    best[v.index] = p
                    reg[v.index] = rid
    bm.free()
    return reg


def _station_radius(stations, y):
    """Body half-width / dorsal / ventral radii and centre z at `y` from the axial stations."""
    ys = np.array([s[1] for s in stations])
    order = np.argsort(ys)
    ys = ys[order]
    cols = [np.array([s[k] for s in stations])[order] for k in (2, 3, 4, 5)]
    return [np.interp(y, ys, c) for c in cols]


def _v(x):
    return np.asarray(x, dtype=np.float64)


def sculpt_highpoly(cage_obj, marks, levels=3, tertiary=True, name="Fauna_HP"):
    """Subdivide the cage and run the sculpt passes; returns `(hp_obj, min_z)` (ground at Z = 0)."""
    spec = marks["spec"]
    mesh = cage_obj.data.copy()
    mesh.name = name
    obj = bpy.data.objects.new(name, mesh)
    bpy.context.collection.objects.link(obj)
    apply_subsurf(obj, levels)
    mesh = obj.data
    n = len(mesh.vertices)
    pts = np.empty(n * 3)
    nrm = np.empty(n * 3)
    mesh.vertices.foreach_get("co", pts)
    mesh.vertices.foreach_get("normal", nrm)
    pts = pts.reshape((n, 3))
    nrm = nrm.reshape((n, 3))
    reg = vertex_regions(mesh)
    x, y, z = pts[:, 0], pts[:, 1], pts[:, 2]
    ax = np.abs(x)
    bones = marks["bones"]
    plan = marks["plan"]
    cover = spec["cover"]
    gain = spec.get("sculpt", {})
    mg = gain.get("muscle", 1.0)
    furry = cover == "fur"
    # Muscle relief reads softer under a coat.
    mg *= 0.55 if furry else 1.0

    is_oral = np.isin(reg, tuple(ORAL_REGIONS))
    is_eye = np.isin(reg, tuple(EYELID_NOSTRIL_REGIONS))
    outer = (~is_oral & ~is_eye).astype(np.float64)
    head_m = (np.isin(reg, (REGION_HEAD, REGION_BEAK_UPPER, REGION_TRUNK)) & ~is_eye).astype(np.float64)
    jaw_m = np.isin(reg, (REGION_JAW, REGION_BEAK_LOWER)).astype(np.float64)
    beak_m = np.isin(reg, (REGION_BEAK_UPPER, REGION_BEAK_LOWER)).astype(np.float64)
    body_m = np.isin(reg, (REGION_BODY, REGION_TAIL)).astype(np.float64) * outer
    limb_m = np.isin(reg, LIMB_REGIONS).astype(np.float64)
    foot_m = np.isin(reg, tuple(FOOT_REGIONS)).astype(np.float64)
    flesh = body_m + limb_m * 1.0

    sb = _v(marks["skull_base"])
    fwd = _v(marks["head_fwd"])
    up = _v(marks["head_up"])
    hlen, hd, hw = marks["head_len"], marks["head_depth"], marks["head_width"]

    def hpt(al, u_f, sx=0.0):
        return sb + fwd * (al * hlen) + up * (u_f * hd) + np.array((sx, 0.0, 0.0))

    cx, rx_b, rzt_b, rzb_b = _station_radius(marks["stations"], y)
    girth = np.maximum(rx_b, 1e-3)
    disp = np.zeros_like(pts)

    def push(weight, amount):
        disp[:] += nrm * (amount * weight)[:, None]

    # ---------------------------------------------------------------- 1. cranial osteology
    eye = marks["eye_radius"]
    for side in (1.0, -1.0):
        ec = _v(marks["eye_center_l" if side > 0 else "eye_center_r"])
        e_up = ec + up * (eye * 1.35)
        push(capsule(pts, e_up - fwd * eye * 1.8, e_up + fwd * eye * 1.6, eye * 0.9) * head_m, eye * 0.34 * mg)
        push(gauss3(pts, ec - fwd * eye * 2.6 + up * eye * 0.6, (eye * 1.4,) * 3) * head_m, -eye * 0.30)
        jug_a = ec - up * eye * 1.5 - fwd * eye * 1.2
        push(capsule(pts, jug_a, jug_a + fwd * hlen * 0.32, eye * 0.75) * head_m, eye * 0.26 * mg)
        mass = hpt(0.16, -0.30, side * hw * 0.42)
        push(gauss3(pts, mass, (hw * 0.32, hlen * 0.16, hd * 0.26)) * (head_m + jaw_m), hw * 0.055 * mg)
        push(capsule(pts, hpt(0.18, -0.58, side * hw * 0.30), hpt(0.80, -0.48, side * hw * 0.16), hd * 0.09)
             * jaw_m, hd * 0.025)
        rim_u = capsule(pts, hpt(0.62, -0.22, side * hw * 0.24), hpt(1.0, -0.34, side * hw * 0.04), hd * 0.06)
        push(rim_u * beak_m, hd * 0.018)
    push(capsule(pts, hpt(0.45, 0.55), hpt(0.95, 0.40), hw * 0.10) * head_m, hd * 0.012)

    # ---------------------------------------------------------------- 2. myology
    hip = _v(bones["pelvis"][0])
    sh = _v(bones["spine_02"][1])
    n1, n2 = _v(bones["neck_01"][1]), _v(bones["neck_02"][1])
    tail2, tail5 = _v(bones["tail_02"][0]), _v(bones["tail_05"][1])
    hip_rx = float(np.interp(hip[1], *zip(*sorted((s[1], s[3]) for s in marks["stations"]))))
    sh_rx = float(np.interp(sh[1], *zip(*sorted((s[1], s[3]) for s in marks["stations"]))))
    neck_r = float(np.interp(n1[1], *zip(*sorted((s[1], s[3]) for s in marks["stations"]))))
    fore = ("arm", "forearm", "hand") if plan == "biped" else ("upperarm", "forearm", "hand")
    hind_r = spec["limbs"]["hind"]["thigh"][0] * marks["scale"]
    fore_r = spec["limbs"]["fore"]["arm"][0] * marks["scale"]

    # Neck: nuchal crest, cervical straps, ventral trachea.
    push(capsule(pts, n2 + np.array((0, 0.2 * neck_r, 0.55 * neck_r)), sh + np.array((0, -0.4 * neck_r, 0.7 * neck_r)),
                 neck_r * 0.55) * body_m, neck_r * 0.06 * mg)
    push(capsule(pts, n2 + np.array((0, 0.0, -0.55 * neck_r)), sh + np.array((0, -0.3 * sh_rx, -0.9 * neck_r)),
                 neck_r * 0.42) * body_m, neck_r * 0.05 * mg)
    for side in (1.0, -1.0):
        s = "l" if side > 0 else "r"
        th_h, th_t = _v(bones[f"thigh_{s}"][0]), _v(bones[f"thigh_{s}"][1])
        shin_t = _v(bones[f"shin_{s}"][1])
        ua_h, ua_t = _v(bones[f"{fore[0]}_{s}"][0]), _v(bones[f"{fore[0]}_{s}"][1])
        fa_t = _v(bones[f"{fore[1]}_{s}"][1])
        lat = np.array((side, 0.0, 0.0))
        push(capsule(pts, n2 + lat * neck_r * 0.55 - np.array((0, 0, 0.2 * neck_r)),
                     ua_h + lat * fore_r * 0.3 + np.array((0, -0.4 * fore_r, 0.2 * fore_r)), neck_r * 0.36)
             * body_m, neck_r * 0.07 * mg)
        push(capsule(pts, n1 + lat * neck_r * 0.85, sh + lat * sh_rx * 0.8 + np.array((0, -0.3 * sh_rx, -0.1 * sh_rx)),
                     neck_r * 0.30) * body_m, -neck_r * 0.045 * mg)
        if plan != "biped":
            push(capsule(pts, sh + lat * sh_rx * 0.55 + np.array((0, 0.55 * sh_rx, 0.55 * sh_rx)),
                         ua_h + lat * fore_r * 0.6 + np.array((0, 0.0, 0.4 * fore_r)), sh_rx * 0.32)
                 * body_m, sh_rx * 0.05 * mg)
        push(gauss3(pts, ua_h + lat * fore_r * 0.7 - np.array((0, 0.2 * fore_r, 0)), (fore_r * 0.9,) * 3)
             * (body_m + limb_m), fore_r * 0.14 * mg)
        push(capsule(pts, ua_h + lat * fore_r * 0.5 + np.array((0, 0.5 * fore_r, -0.2 * fore_r)),
                     ua_t + np.array((0, 0.45 * fore_r, 0.2 * fore_r)), fore_r * 0.55) * limb_m, fore_r * 0.10 * mg)
        push(capsule(pts, ua_t + lat * fore_r * 0.3 - np.array((0, 0.3 * fore_r, 0)), ua_t * 0.4 + fa_t * 0.6,
                     fore_r * 0.42) * limb_m, fore_r * 0.08 * mg)
        # Ribs, flank hollow, iliac crest.
        for k in range(5):
            ry = sh[1] + (hip[1] - sh[1]) * (0.24 + 0.12 * k)
            rx_k = float(np.interp(ry, *zip(*sorted((s_[1], s_[3]) for s_ in marks["stations"]))))
            push(capsule(pts, (side * rx_k * 0.95, ry + 0.06 * rx_k, sh[2] - 0.1 * rx_k),
                         (side * rx_k * 0.92, ry - 0.10 * rx_k, sh[2] - 1.2 * rx_k), rx_k * 0.16) * body_m,
                 rx_k * 0.022 * mg * (0.4 if furry else 1.0))
        fl = gauss3(pts, (side * hip_rx * 1.0, hip[1] - 1.1 * hip_rx, hip[2] - 0.9 * hip_rx),
                    (hip_rx * 0.45, hip_rx * 0.65, hip_rx * 0.55)) * body_m
        disp[:, 0] -= side * hip_rx * 0.07 * mg * fl
        push(capsule(pts, hip + lat * hip_rx * 0.7 + np.array((0, -0.8 * hip_rx, 0.25 * hip_rx)),
                     hip + lat * hip_rx * 0.75 + np.array((0, 0.5 * hip_rx, 0.15 * hip_rx)), hip_rx * 0.30) * body_m,
             hip_rx * 0.06 * mg)
        # Caudofemoralis (reptiles, birds) or gluteal mass (mammals) into the thigh.
        push(capsule(pts, tail2 + lat * hip_rx * 0.5 - np.array((0, 0, 0.4 * hip_rx)),
                     th_h + lat * hind_r * 0.5 + np.array((0, 0.5 * hind_r, -0.4 * hind_r)), hind_r * 0.85)
             * (body_m + limb_m), hind_r * 0.14 * mg)
        push(capsule(pts, th_h + lat * hind_r * 0.2 - np.array((0, 0.5 * hind_r, 0.3 * hind_r)),
                     th_t - np.array((0, 0.45 * hind_r, -0.2 * hind_r)), hind_r * 0.62) * limb_m, hind_r * 0.13 * mg)
        push(capsule(pts, th_h + lat * hind_r * 0.85 + np.array((0, 0.2 * hind_r, -0.4 * hind_r)),
                     th_t + lat * hind_r * 0.55 + np.array((0, 0.1 * hind_r, 0.2 * hind_r)), hind_r * 0.26) * limb_m,
             -hind_r * 0.08 * mg)
        push(gauss3(pts, th_t - np.array((0, 0.55 * hind_r, 0)), (hind_r * 0.35,) * 3) * limb_m, hind_r * 0.07)
        calf_a = th_t + np.array((0, 0.45 * hind_r, -0.3 * hind_r))
        push(capsule(pts, calf_a, th_t * 0.45 + shin_t * 0.55 + np.array((0, 0.3 * hind_r, 0)), hind_r * 0.45)
             * limb_m, hind_r * 0.11 * mg)
        ach_a = th_t * 0.45 + shin_t * 0.55 + np.array((0, 0.28 * hind_r, 0))
        push(capsule(pts, ach_a, shin_t + np.array((0, 0.18 * hind_r, 0.05 * hind_r)), hind_r * 0.15) * limb_m,
             hind_r * 0.05)
        tr = float(np.interp(tail2[1], *zip(*sorted((s_[1], s_[3]) for s_ in marks["stations"]))))
        push(capsule(pts, tail2 + lat * tr * 0.9, tail5 + lat * tr * 0.3, tr * 0.22) * body_m, -tr * 0.05 * mg)
    # Belly sag between the limbs.
    mid = 0.5 * (hip + sh)
    push(gauss3(pts, (0.0, mid[1], mid[2] - 1.2 * hip_rx), (hip_rx * 1.1, abs(hip[1] - sh[1]) * 0.45, hip_rx * 0.6))
         * body_m * np.clip(-nrm[:, 2], 0.0, 1.0), hip_rx * 0.05)

    # ---------------------------------------------------------------- 3. integument
    if tertiary:
        seed = int(spec.get("seed", 7))
        size = marks["size"]
        if cover == "scale":
            dorsal = np.clip(nrm[:, 2], 0.0, 1.0) ** 1.5
            rows = spec.get("sculpt", {}).get("tubercles", 26)
            for k in range(rows):
                t = k / max(rows - 1, 1)
                sy = n2[1] + (tail5[1] - n2[1]) * t
                r_loc = float(np.interp(sy, *zip(*sorted((s_[1], s_[3]) for s_ in marks["stations"]))))
                w = np.exp(-((ax / (0.16 * r_loc)) ** 2 + ((y - sy) / (0.24 * r_loc)) ** 2))
                push(w * dorsal * body_m, r_loc * 0.035 * (1.0 + 0.2 * np.sin(k * 2.3)))
            osteo = spec.get("sculpt", {}).get("osteoderms", 0.0)
            if osteo:
                cell = fbm(pts, 1.0 / (0.022 * size), octaves=1, seed=seed)
                bumps = np.clip((cell - 0.58) / 0.2, 0.0, 1.0) ** 1.5
                push(bumps * dorsal * body_m, osteo * size * 0.0025)
            folds = np.sin((y * 0.8 + z * 0.6) * (2 * np.pi / (0.035 * size)))
            neck_w = gauss3(pts, 0.5 * (n1 + sh) - np.array((0, 0, neck_r * 0.6)), (neck_r * 1.4, neck_r * 1.6, neck_r))
            push(folds * neck_w * body_m * np.clip(-nrm[:, 2] + 0.3, 0.0, 1.0), neck_r * 0.025)
            push((0.5 + 0.5 * np.sin(y * (2 * np.pi / (0.012 * size)))) * foot_m * np.clip(nrm[:, 2], 0, 1),
                 0.0018 * size)
        elif cover == "fur":
            fur = spec["fur"]
            coat = fur["length"] * size
            # Hair flow: back-and-down over the body, down the limbs, back along the head.
            down = np.clip(np.abs(nrm[:, 0]) * 1.4 - 0.25, 0.0, 1.0)
            down = np.maximum(down, limb_m + foot_m)
            flow = np.zeros_like(pts)
            flow[:, 1] = 1.0 - down
            flow[:, 2] = -down
            flow /= np.linalg.norm(flow, axis=1)[:, None] + 1e-9
            along = np.sum(pts * flow, axis=1)
            q = pts - (along * (1.0 - 1.0 / fur.get("stretch", 3.2)))[:, None] * flow
            clump = fbm(q, 1.0 / (fur["clump"] * size), octaves=2, seed=seed)
            strand = value_noise(q, 1.0 / (fur["clump"] * size * 0.32), seed + 5)
            ridge = 1.0 - np.abs(2.0 * strand - 1.0)
            lock = 0.62 * clump + 0.38 * ridge ** 1.6
            amount = np.where(head_m > 0, fur.get("face", 0.35), 1.0)
            amount = np.where(limb_m + foot_m > 0, fur.get("legs", 0.7), amount)
            amount = amount * np.where(is_eye | is_oral, 0.0, 1.0) * np.where(reg == REGION_TRUNK, fur.get("trunk", 0.25), 1.0)
            amount = amount * (1.0 - np.isin(reg, (REGION_HORN, REGION_BEAK_UPPER, REGION_BEAK_LOWER)))
            amount = amount * np.clip(z / (0.06 * size) - 0.1, 0.0, 1.0) ** 0.5
            push(lock * amount, coat * 0.55)
            skirt = fur.get("skirt", 0.0)
            if skirt:
                belly_line = cx - rzb_b * 0.35
                hang = np.clip((belly_line - z) / (rzb_b * 0.65 + 1e-6), 0.0, 1.0) * body_m * np.clip(-nrm[:, 2] + 0.6, 0, 1)
                fringe = 0.55 + 0.45 * value_noise(pts * np.array((1.0, 1.0, 0.2)), 1.0 / (fur["clump"] * size), seed + 9)
                disp[:, 2] -= skirt * size * hang * fringe
                push(hang * fringe, coat * 0.4)
            mane = fur.get("mane", 0.0)
            if mane:
                ridge_w = np.exp(-(ax / (0.35 * girth)) ** 2) * np.clip(nrm[:, 2], 0, 1) * body_m
                ridge_w *= np.clip((y - n2[1]) / (0.2 * size), 0, 1) * np.clip((hip[1] - y) / (0.2 * size), 0, 1)
                push(ridge_w, mane * size)
        elif cover == "feather":
            fe = spec["feather"]
            pitch = fe["row"] * size
            dorsal = np.clip(nrm[:, 2] + 0.5, 0.0, 1.0)
            ph = ((y - 0.35 * z) / pitch + 0.15 * np.sin(x / (pitch * 1.7))) % 1.0
            shingle = (ph ** 0.8) * np.clip((1.0 - ph) / 0.18, 0.0, 1.0)
            vane = 0.5 + 0.5 * value_noise(pts, 1.0 / (pitch * 0.45), seed + 3)
            amount = (body_m + 0.5 * limb_m) * (1.0 - 0.6 * np.clip(-nrm[:, 2], 0, 1)) * dorsal
            push(shingle * vane * amount, fe["relief"] * size)
            fluff = fbm(pts, 1.0 / (pitch * 1.6), octaves=2, seed=seed)
            push(fluff * (body_m + limb_m), fe["relief"] * size * 0.8)
        if spec.get("scars"):
            for k, (a, b) in enumerate(spec["scars"]):
                push(capsule(pts, _v(a) * size, _v(b) * size, 0.006 * size) * flesh, -0.0016 * size)

    new = pts + disp
    min_z = float(new[:, 2].min())
    new[:, 2] -= min_z
    mesh.vertices.foreach_set("co", new.ravel())
    mesh.update()
    return obj, min_z
