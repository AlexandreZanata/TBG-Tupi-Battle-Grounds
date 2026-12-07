"""Three-level digital sculpting engine for Creature Realism Ankylosaurus (CR05).

Applies Catmull-Clark Subdivision (`levels=3` -> ~185k smooth quads) preserving
`cr_region` face tags, then runs 3 biological armored-dinosaur sculpting passes:
  - Pass 1 (Cranial Caputegulae Armor, Beak & 4 Fluted Skull Horns):
      * Sculpted polygonal dermal armor tiles fused onto skull roof, cheeks & snout
      * Heavy overhanging armored brow hoods shielding the recessed orbital sockets
      * Longitudinal keratin flutes & basal growth rings on all 4 extruded skull horns
      * Crisp keratin herbivore beak ridge & mandibular dermal bossing
  - Pass 2 (Living-Fortress Carapace Osteoderms, Cervical Half-Rings & Tail Club):
      * Organically embedded 3D keeled teardrop/oval osteoderm scutes arranged across twin
        cervical half-rings, wide shoulder carapace, broad pelvic dome & upper tail — each
        seated inside a recessed dermal moat so armor reads as living bone grown inside skin!
      * Strictly guards the contoured `spine_01` saddle cradle so `ankylosaurus_saddle` fits
        with zero clipping or lump interference
      * Sculpted asymmetric twin-lobed vascular bony tail club (`tail_03`) with central
        suture groove, weathered bone ridges, impact pits & thick skin-to-bone neck collar
      * Heavy scapular/pelvic/pillar-leg myology & rhino-like flexion pleats
  - Pass 3 (Dermal Spike Collars, Interstitial Armor Nodules & Battle Wear):
      * Raised folded hide collars wrapping every lateral osteoderm spine root seamlessly
      * Fine polygonal leg armor scutes & ancient battle scars on shoulder dome & tail club
"""

from math import cos, pi, sin

import bmesh
import bpy
import numpy as np

from generators.creature_realism.herbivores.cage_ops import (
    EYELID_NOSTRIL_REGIONS,
    ORAL_REGIONS,
    REGION_BEAK_LOWER,
    REGION_BEAK_UPPER,
    REGION_FORE_FOOT_L,
    REGION_FORE_FOOT_R,
    REGION_HEAD,
    REGION_HIND_FOOT_L,
    REGION_HIND_FOOT_R,
    REGION_HORN,
    REGION_HORN_BASE,
    REGION_JAW,
)
from generators.creature_realism.triceratops.sculpt_detail import _sculpt_horn_flutes

from .accessories import LATERAL_SPINES

# Sculpted 3D dorsal carapace osteoderm scutes in authoring space:
# (x_abs, y, z_approx, rx, ry, height, keel_tilt_y, mirrored)
# Strictly clears the contoured `spine_01` saddle cradle (`y in [-0.14..+0.12]`)!
CARAPACE_OSTEODERMS = (
    # Cervical half-ring 2 (rear neck collar, `y = -0.405`)
    (0.000, -0.405, 0.545, 0.036, 0.030, 0.022,  0.10, False),
    (0.068, -0.402, 0.532, 0.036, 0.032, 0.024,  0.10, True),
    # Cervical half-ring 1 (front neck collar, `y = -0.474`)
    (0.000, -0.474, 0.522, 0.030, 0.024, 0.017,  0.10, False),
    (0.056, -0.472, 0.512, 0.030, 0.025, 0.018,  0.10, True),
    # Shoulder carapace shield (`spine_02`, ahead of saddle!)
    (0.044, -0.328, 0.605, 0.042, 0.050, 0.030,  0.15, True),
    (0.118, -0.305, 0.578, 0.040, 0.048, 0.027,  0.12, True),
    (0.048, -0.224, 0.620, 0.046, 0.054, 0.033,  0.18, True),
    (0.132, -0.210, 0.582, 0.042, 0.050, 0.028,  0.14, True),
    (0.000, -0.275, 0.620, 0.034, 0.042, 0.022,  0.15, False),
    # Broad pelvic dome carapace (`pelvis`, behind saddle!)
    (0.052,  0.185, 0.630, 0.048, 0.056, 0.035,  0.18, True),
    (0.138,  0.205, 0.592, 0.044, 0.052, 0.030,  0.15, True),
    (0.000,  0.255, 0.638, 0.038, 0.048, 0.026,  0.16, False),
    (0.058,  0.295, 0.630, 0.048, 0.058, 0.034,  0.18, True),
    (0.148,  0.305, 0.588, 0.044, 0.052, 0.029,  0.14, True),
    (0.046,  0.398, 0.578, 0.038, 0.046, 0.026,  0.16, True),
    (0.112,  0.405, 0.545, 0.034, 0.042, 0.022,  0.12, True),
    # Armored upper tail osteoderm pairs leading toward the bony war club!
    (0.044,  0.515, 0.500, 0.032, 0.042, 0.022,  0.18, True),
    (0.036,  0.635, 0.448, 0.026, 0.036, 0.018,  0.18, True),
    (0.028,  0.750, 0.415, 0.022, 0.030, 0.014,  0.16, True),
)


def _gauss3(pts, center, radii):
    d = (pts - np.asarray(center, dtype=np.float64)) / np.asarray(radii, dtype=np.float64)
    return np.exp(-np.sum(d * d, axis=1))


def _capsule(pts, a, b, radius):
    a = np.asarray(a, dtype=np.float64)
    b = np.asarray(b, dtype=np.float64)
    ab = b - a
    len2 = max(float(ab @ ab), 1e-12)
    t = np.clip(((pts - a) @ ab) / len2, 0.0, 1.0)
    proj = a + t[:, None] * ab
    d2 = np.sum((pts - proj) ** 2, axis=1)
    belly = np.sin(np.pi * t) ** 0.65
    return np.exp(-d2 / (radius * radius)) * belly, t


def _apply_subsurf(obj, levels=3):
    mod = obj.modifiers.new("CR_Subsurf", "SUBSURF")
    mod.subdivision_type = "CATMULL_CLARK"
    mod.levels = levels
    mod.render_levels = levels
    deps = bpy.context.evaluated_depsgraph_get()
    ev = obj.evaluated_get(deps)
    mesh = bpy.data.meshes.new_from_object(ev, preserve_all_data_layers=True, depsgraph=deps)
    old = obj.data
    obj.modifiers.clear()
    obj.data = mesh
    bpy.data.meshes.remove(old)
    for p in obj.data.polygons:
        p.use_smooth = True


def _vertex_regions(mesh):
    bm = bmesh.new()
    bm.from_mesh(mesh)
    layer = bm.faces.layers.int.get("cr_region")
    n = len(bm.verts)
    reg = np.zeros(n, dtype=np.int32)
    if layer is not None:
        prio = {r: 10 for r in ORAL_REGIONS}
        prio.update({r: 9 for r in EYELID_NOSTRIL_REGIONS})
        prio.update({REGION_HORN: 8, REGION_HORN_BASE: 8, REGION_BEAK_UPPER: 7, REGION_BEAK_LOWER: 7})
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


def evaluate_osteoderm_field(pts, nrm, lm):
    """Evaluate exact 3D carapace osteoderm boss height (`[0..1]`) & recessed dermal moat (`[0..1]`).

    Shared by BOTH `sculpt_highpoly` AND `shading.tag_highpoly_zones` so 3D sculpted armor
    plates and biological bone/keratin/moat PBR shading align to the exact millimeter!
    """
    sc = lm["scale"]
    xf = lm["xf"]
    x, y, z = pts[:, 0], pts[:, 1], pts[:, 2]
    ax = np.abs(x)
    dorsal_up = np.clip(nrm[:, 2] + 0.35, 0.0, 1.0)

    boss = np.zeros(len(pts), dtype=np.float64)
    keel = np.zeros(len(pts), dtype=np.float64)
    moat = np.zeros(len(pts), dtype=np.float64)

    for idx, (xa, ya, za, rx, ry, h_val, tilt_y, mirrored) in enumerate(CARAPACE_OSTEODERMS):
        cp = xf((xa, ya, za))
        rxs = rx * sc
        rys = ry * sc
        # Asymmetric organic variation per scute (natural bone growth, never sterile clones!)
        var = 1.0 + 0.10 * sin(idx * 2.1)
        dx = (ax - abs(cp.x)) / (rxs * var) if mirrored else x / (rxs * var)
        dy = (y - cp.y) / (rys * var)
        dz = (z - cp.z) / (0.14 * sc)
        # Keep only vertices actually on this dorsal dome neighborhood
        z_gate = np.exp(-(dz * dz))
        r2 = dx * dx + dy * dy
        # Swept teardrop/oval keeled scute profile: peak shifted slightly backward (`+tilt_y`)!
        dy_peak = (y - (cp.y + rys * tilt_y)) / (rys * 0.85 * var)
        ridge_x = np.exp(-((dx * 2.15) ** 2))
        plate = np.clip(1.0 - r2, 0.0, 1.0) ** 1.25
        keeled = plate * (0.68 + 0.56 * ridge_x * np.clip(1.0 - 0.55 * dy_peak * dy_peak, 0.0, 1.0)) * z_gate * dorsal_up
        # Subtle recessed dermal moat hugging the outer rim (`r in [0.85..1.35]`) so plate sits IN skin!
        r_dist = np.sqrt(np.maximum(r2, 1e-8))
        moat_ring = np.exp(-((r_dist - 1.08) / 0.24) ** 2) * z_gate * dorsal_up

        scale_h = h_val * sc * var
        boss = np.maximum(boss, keeled * scale_h)
        keel = np.maximum(keel, np.clip(keeled * 1.15, 0.0, 1.0))
        moat = np.maximum(moat, moat_ring)
    return boss, keel, moat


def sculpt_highpoly(cage_obj, lm, plate_relief=0.95, subsurf_levels=3, include_tertiary=True, name="Ankylosaurus_HP"):
    """Subdivide clean quad cage and run 3 levels of living-fortress ankylosaurid sculpting."""
    hp_mesh = cage_obj.data.copy()
    hp_mesh.name = name
    hp_obj = bpy.data.objects.new(name, hp_mesh)
    bpy.context.collection.objects.link(hp_obj)
    _apply_subsurf(hp_obj, levels=subsurf_levels)

    mesh = hp_obj.data
    n = len(mesh.vertices)
    pts = np.empty(n * 3, dtype=np.float64)
    nrm = np.empty(n * 3, dtype=np.float64)
    mesh.vertices.foreach_get("co", pts)
    mesh.vertices.foreach_get("normal", nrm)
    pts = pts.reshape((n, 3))
    nrm = nrm.reshape((n, 3))
    reg = _vertex_regions(mesh)

    x, y, z = pts[:, 0], pts[:, 1], pts[:, 2]
    ax = np.abs(x)
    sc = lm["scale"]
    xf = lm["xf"]
    bones = lm["bones"]
    sb = np.asarray(lm["skull_base"], dtype=np.float64)
    fwd = np.asarray(lm["head_fwd"], dtype=np.float64)
    up = np.asarray(lm["head_up"], dtype=np.float64)
    hl, hw, hd = lm["head_len"], lm["head_width"], lm["head_depth"]

    def hpt(al, uf, sx=0.0):
        return sb + fwd * (al * hl) + up * (uf * hd) + np.array((sx, 0.0, 0.0))

    is_oral = np.isin(reg, tuple(ORAL_REGIONS))
    is_eye = np.isin(reg, tuple(EYELID_NOSTRIL_REGIONS))
    is_horn = np.isin(reg, (REGION_HORN, REGION_HORN_BASE))
    is_beak = np.isin(reg, (REGION_BEAK_UPPER, REGION_BEAK_LOWER))
    outer = (~is_oral & ~is_eye & ~is_horn & ~is_beak).astype(np.float64)
    head_m = ((reg == REGION_HEAD) & ~is_oral & ~is_eye).astype(np.float64)
    jaw_m = ((reg == REGION_JAW) & ~is_oral).astype(np.float64)

    # Strictly protect `spine_01` saddle cradle (`y ~ -0.02` authoring) so `ankylosaurus_saddle` sits flush!
    seat_y = float(bones["spine_01"][0].lerp(bones["spine_01"][1], 0.96).y)
    saddle_guard = 1.0 - 0.94 * np.exp(-((y - seat_y) / (0.125 * sc)) ** 2) * np.clip((z - 0.42 * sc) / (0.10 * sc), 0.0, 1.0)
    relief_g = 0.85 + 0.25 * float(plate_relief)

    disp = np.zeros_like(pts)

    # =========================================================================
    # PASS 1 — CRANIAL CAPUTEGULAE ARMOR, OVERHANGING BROW HOODS & 4 FLUTED HORNS
    # =========================================================================
    for side in (1.0, -1.0):
        # Controlled supraorbital armor hood shielding eye without poking outside bake cage!
        w_brow, _ = _capsule(pts, hpt(0.62, 0.34, side * hw * 0.36), hpt(0.24, 0.48, side * hw * 0.50), 0.026 * sc)
        disp += nrm * (0.0055 * sc * w_brow * head_m)[:, None]
        # Protective lower cheek armor bar below orbit
        w_jug, _ = _capsule(pts, hpt(0.56, -0.06, side * hw * 0.40), hpt(0.18, -0.08, side * hw * 0.52), 0.022 * sc)
        disp += nrm * (0.0050 * sc * w_jug * head_m)[:, None]
        # Heavy armored mandibular osteoderm boss along lower jaw rim
        w_mand, _ = _capsule(pts, hpt(0.70, -0.44, side * hw * 0.26), hpt(0.22, -0.50, side * hw * 0.42), 0.022 * sc)
        disp += nrm * (0.0055 * sc * w_mand * jaw_m)[:, None]

    # Fused polygonal cranial armor tiles (*caputegulae*) across skull roof & nasal dome!
    roof_m = head_m * np.clip(nrm[:, 2] + 0.25, 0.0, 1.0)
    cap_tiles = (
        (0.22, 0.00, 0.52, 0.042, 0.036, 0.009),
        (0.42, 0.00, 0.46, 0.044, 0.040, 0.010),
        (0.64, 0.00, 0.38, 0.040, 0.042, 0.009),
        (0.32, 0.32, 0.48, 0.034, 0.034, 0.008),
        (0.54, 0.28, 0.40, 0.032, 0.034, 0.008),
    )
    for al, sxf, uf, rx_t, ry_t, amp in cap_tiles:
        sides_t = (1.0, -1.0) if sxf > 0.0 else (0.0,)
        for sgn in sides_t:
            g = _gauss3(pts, hpt(al, uf, sgn * hw * sxf), (rx_t * sc, ry_t * sc, 0.035 * sc)) * roof_m
            disp += nrm * (amp * sc * g)[:, None]

    # Crisp herbivore keratin beak tomium rim!
    beak_u = (reg == REGION_BEAK_UPPER).astype(np.float64)
    disp += nrm * (0.0035 * sc * beak_u * np.clip(nrm[:, 2] - 0.15, 0.0, 1.0))[:, None]

    # Longitudinal keratin flutes & basal rings on ALL 4 extruded corner skull horns!
    for h_st in lm["horn_stations"]:
        disp += _sculpt_horn_flutes(pts, nrm, h_st, is_horn, sc)

    # =========================================================================
    # PASS 2 — ORGANIC CARAPACE OSTEODERMS, CERVICAL HALF-RINGS & TWIN-LOBED CLUB
    # =========================================================================
    # 2a. Sculpted 3D keeled teardrop osteoderm plates seated inside recessed dermal moats!
    boss_h, _, moat_m = evaluate_osteoderm_field(pts, nrm, lm)
    disp += nrm * ((boss_h * relief_g - moat_m * 0.0055 * sc) * outer * saddle_guard)[:, None]

    # 2b. Raised continuous transverse dermal ridges anchoring the twin cervical half-rings!
    for y_ring, z_ring, amp_r in ((-0.405, 0.495, 0.014), (-0.474, 0.475, 0.011)):
        rc = xf((0.0, y_ring, z_ring))
        ring_m = np.exp(-((y - rc.y) / (0.026 * sc)) ** 2) * np.clip((z - rc.z + 0.06 * sc) / (0.08 * sc), 0.0, 1.0) * outer
        disp += nrm * (amp_r * sc * ring_m)[:, None]

    # 2c. MASSIVE ASYMMETRIC TWIN-LOBED VASCULAR BONY TAIL CLUB (`tail_03`)!
    club_c = np.asarray(lm["club_center"], dtype=np.float64)
    club_neck_y = float(lm["club_neck_y"])
    in_club = np.clip((y - (club_neck_y - 0.02 * sc)) / (0.06 * sc), 0.0, 1.0) * outer
    # Twin massive lateral osteoderm mace lobes + rear terminal knob!
    for side in (1.0, -1.0):
        # Subtle natural asymmetry (`1.03` left vs `0.97` right) like real fossil Ankylosaurus clubs!
        asym = 1.03 if side > 0 else 0.97
        lobe_c = club_c + np.array((side * 0.095 * sc, -0.006 * sc * side, 0.004 * sc))
        g_lobe = _gauss3(pts, lobe_c, (0.072 * sc * asym, 0.102 * sc, 0.068 * sc)) * in_club
        disp += nrm * (0.026 * sc * asym * g_lobe)[:, None]
        # Rear terminal paired bony boss
        rear_c = club_c + np.array((side * 0.048 * sc, 0.086 * sc, 0.0))
        g_rear = _gauss3(pts, rear_c, (0.046 * sc, 0.052 * sc, 0.048 * sc)) * in_club
        disp += nrm * (0.014 * sc * g_rear)[:, None]
    # Deep central dorsal-ventral bone suture valley dividing left & right osteoderm halves!
    suture = np.exp(-((x / (0.028 * sc)) ** 2)) * np.exp(-(((y - club_c[1]) / (0.115 * sc)) ** 2)) * in_club
    disp -= nrm * (0.015 * sc * suture)[:, None]
    # Thick fibrous dermal skin-to-bone collar ring wrapping the club handle neck!
    collar_ring = np.exp(-(((y - club_neck_y) / (0.024 * sc)) ** 2)) * outer
    disp += nrm * (0.0085 * sc * collar_ring)[:, None]

    # 2d. Heavy scapular, pelvic & columnar pillar-leg musculature
    for side in (1.0, -1.0):
        suf = "l" if side > 0 else "r"
        th_h, th_t = np.asarray(bones[f"thigh_{suf}"][0]), np.asarray(bones[f"thigh_{suf}"][1])
        sh_t = np.asarray(bones[f"shin_{suf}"][1])
        ua_h, ua_t = np.asarray(bones[f"upperarm_{suf}"][0]), np.asarray(bones[f"upperarm_{suf}"][1])
        fa_t = np.asarray(bones[f"forearm_{suf}"][1])

        w_th, _ = _capsule(pts, th_h + np.array((side * 0.03 * sc, 0.02 * sc, -0.02 * sc)), th_t, 0.068 * sc)
        disp += nrm * (0.011 * sc * w_th * outer)[:, None]
        w_tri, _ = _capsule(pts, ua_h + np.array((side * 0.03 * sc, 0.03 * sc, -0.02 * sc)), ua_t + np.array((0.0, 0.02 * sc, 0.0)), 0.062 * sc)
        disp += nrm * (0.010 * sc * w_tri * outer)[:, None]
        w_fa, _ = _capsule(pts, ua_t, fa_t, 0.048 * sc)
        disp += nrm * (0.006 * sc * w_fa * outer)[:, None]
        w_calf, _ = _capsule(pts, th_t + np.array((0.0, 0.03 * sc, -0.02 * sc)), sh_t + np.array((0.0, 0.02 * sc, 0.0)), 0.050 * sc)
        disp += nrm * (0.007 * sc * w_calf * outer)[:, None]

    # =========================================================================
    # PASS 3 — RAISED DERMAL COLLARS FOR LATERAL SPINES, CLUB VASCULARITY & FOLDS
    # =========================================================================
    if include_tertiary:
        # 3a. Subtle organic dermal hide collars wrapping every lateral osteoderm spine root (zero crater shadow!)
        for side in (1.0, -1.0):
            for b_raw, m_raw, _, r_raw, _, _ in LATERAL_SPINES:
                p0 = np.asarray(xf((side * b_raw[0], b_raw[1], b_raw[2])), dtype=np.float64)
                rs = r_raw * sc
                d2 = np.sum(((pts - p0) / np.array((rs * 1.05, rs * 1.25, rs * 1.00))) ** 2, axis=1)
                r_d = np.sqrt(np.maximum(d2, 1e-8))
                cuff = np.exp(-((r_d - 0.90) / 0.32) ** 2) * outer * saddle_guard
                disp += nrm * (0.0038 * sc * cuff)[:, None]

        # 3b. Longitudinal vascular bone striations & ancient impact pits on the bony tail club!
        club_tex = (
            np.sin(x * (75.0 / sc) + 0.8 * np.sin(y * (42.0 / sc))) * np.cos(z * (82.0 / sc))
            + 0.45 * np.sin((y * 1.1 + x * 0.7) * (120.0 / sc))
        ) * 0.5
        disp += nrm * (0.0042 * sc * club_tex * in_club)[:, None]

        # 3c. Secondary interstitial armor nodules across the shoulder/pelvic carapace!
        dorsal_shell = (
            outer
            * saddle_guard
            * np.clip(nrm[:, 2] - 0.05, 0.0, 1.0)
            * np.clip((z - 0.44 * sc) / (0.10 * sc), 0.0, 1.0)
            * np.clip((club_neck_y - y) / (0.08 * sc), 0.0, 1.0)
            * np.clip((y - sb[1]) / (0.08 * sc), 0.0, 1.0)
        )
        nodules = np.power(0.5 + 0.5 * np.sin(ax * (58.0 / sc)) * np.cos(y * (48.0 / sc)), 2.2)
        disp += nrm * (0.0046 * sc * nodules * dorsal_shell)[:, None]

        # 3d. Heavy rhino-like flexural hide pleats on throat, neck flanks, axilla & pillar legs!
        throat_z = (
            outer
            * np.clip(-nrm[:, 2] * 0.55 - nrm[:, 1] * 0.55 + 0.25, 0.0, 1.0)
            * np.exp(-((y - xf((0.0, -0.44, 0.34)).y) / (0.12 * sc)) ** 2)
            * np.exp(-((z - xf((0.0, -0.44, 0.34)).z) / (0.11 * sc)) ** 2)
        )
        disp += nrm * (0.0038 * sc * np.sin((y * 0.8 + z * 0.6) * (95.0 / sc)) * throat_z)[:, None]

        for side in (1.0, -1.0):
            suf = "l" if side > 0 else "r"
            for jname in (f"shin_{suf}", f"forearm_{suf}"):
                jp = np.asarray(bones[jname][0])
                f_leg = _gauss3(pts, jp, (0.095 * sc, 0.095 * sc, 0.11 * sc)) * outer
                disp += nrm * (0.0028 * sc * np.sin(z * (120.0 / sc)) * f_leg)[:, None]

        # 3e. Subtle ancient impact scars on left pelvic dome & right tail club lobe!
        w_s1, _ = _capsule(pts, xf((0.08, 0.22, 0.62)), xf((0.15, 0.28, 0.59)), 0.007 * sc)
        disp -= nrm * (0.0032 * sc * w_s1 * outer)[:, None]
        w_s2, _ = _capsule(pts, club_c + np.array((-0.07 * sc, -0.02 * sc, 0.05 * sc)),
                           club_c + np.array((-0.11 * sc, 0.04 * sc, 0.02 * sc)), 0.008 * sc)
        disp -= nrm * (0.0038 * sc * w_s2 * in_club)[:, None]

    pts_new = pts + disp
    min_z = float(pts_new[:, 2].min())
    pts_new[:, 2] -= min_z
    mesh.vertices.foreach_set("co", pts_new.ravel())
    mesh.update()
    return hp_obj, min_z
