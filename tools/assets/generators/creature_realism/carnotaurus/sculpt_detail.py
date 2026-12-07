"""Three-level digital sculpting engine for Creature Realism Carnotaurus (CR04).

Applies Catmull-Clark Subdivision (`levels=3` -> ~175k smooth quads) preserving
`cr_region` face tags, then runs 3 anatomical sculpting passes:
  - Pass 1 (Abelisaurid Cranial Osteology & Fluted Bull Horns):
      * Steep boxy bulldog snout with sculpted nasal & maxillary rugosity
      * Overhanging supraorbital brow shelf flowing organically into longitudinally
        fluted & basally ringed twin keratin bull horns
      * Antorbital hollow, temporal fossa, massive pterygoideus jaw-adductor cheek,
        deep squared mandibular angular ridge & chin symphysis
  - Pass 2 (Heavy Bruiser Myology):
      * Massive curved bull-neck nuchal crest, sternomastoid & ventral trachea cord
      * Pectoral chest cleavage, scapula ridge, subtle lower thoracic rib arcs
      * Sunken flank hollow ahead of the iliac crest (strictly guarding `carnotaurus_saddle`!)
      * Huge caudofemoralis longus merging deep tail root seamlessly into cursorial thighs
      * Quadriceps ridge, intermuscular septum, patella, gastrocnemius calf & taut Achilles
  - Pass 3 (Authentic *Carnotaurus* Fossil Skin Micro-Sculpt):
      * Iconic longitudinal rows of conical dermal osteoderm feature scales along neck,
        upper flanks, dorsum (skipping saddle seat!), and tail
      * Overlapping crown/nape shingle armor rows + transverse metatarsus/toe scutes
      * Deep cervical/throat/groin dermal pleats & subtle battle scars
"""

from math import pi, sin

import bmesh
import bpy
import numpy as np

from generators.creature_realism.herbivores.cage_ops import (
    EYELID_NOSTRIL_REGIONS,
    ORAL_REGIONS,
    REGION_HEAD,
    REGION_HIND_FOOT_L,
    REGION_HIND_FOOT_R,
    REGION_HORN,
    REGION_HORN_BASE,
    REGION_JAW,
)
from generators.creature_realism.triceratops.sculpt_detail import _sculpt_horn_flutes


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
        prio.update({REGION_HORN: 8, REGION_HORN_BASE: 8})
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


def sculpt_highpoly(cage_obj, lm, muscle_def=0.90, subsurf_levels=3, include_tertiary=True, name="Carnotaurus_HP"):
    """Subdivide clean quad cage and run 3 levels of heavy abelisaurid sculpting."""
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
    bones = lm["bones"]
    sb = np.asarray(lm["skull_base"], dtype=np.float64)
    fwd = np.asarray(lm["head_fwd"], dtype=np.float64)
    up = np.asarray(lm["head_up"], dtype=np.float64)
    hl = lm["head_len"]
    hw = lm["head_width"]
    hd = lm["head_depth"]

    def hpt(al, uf, sx=0.0):
        return sb + fwd * (al * hl) + up * (uf * hd) + np.array((sx, 0.0, 0.0))

    is_oral = np.isin(reg, tuple(ORAL_REGIONS))
    is_eye = np.isin(reg, tuple(EYELID_NOSTRIL_REGIONS))
    is_horn = np.isin(reg, (REGION_HORN, REGION_HORN_BASE))
    outer = (~is_oral & ~is_eye & ~is_horn).astype(np.float64)
    head_m = ((reg == REGION_HEAD) & ~is_oral & ~is_eye).astype(np.float64)
    jaw_m = ((reg == REGION_JAW) & ~is_oral).astype(np.float64)

    # Strictly guard `carnotaurus_saddle` seat station along `spine_01` (`y in [-0.05..0.32], z > 1.38`)!
    seat_y = float(bones["spine_01"][0].lerp(bones["spine_01"][1], 0.40).y)
    saddle_guard = 1.0 - 0.90 * np.exp(-((y - seat_y) / (0.20 * sc)) ** 2) * np.clip((z - 1.34 * sc) / (0.18 * sc), 0.0, 1.0)
    m_gain = 0.88 + 0.24 * float(muscle_def)

    disp = np.zeros_like(pts)

    # =========================================================================
    # PASS 1 — ABELISAURID CRANIAL OSTEOLOGY & FLUTED SUPRAORBITAL BULL HORNS
    # =========================================================================
    for side in (1.0, -1.0):
        # Heavy overhanging supraorbital/lacrimal brow ridge anchoring the twin bull horns!
        w_brow, _ = _capsule(pts, hpt(0.68, 0.26, side * hw * 0.30), hpt(0.20, 0.42, side * hw * 0.48), 0.044 * sc)
        disp += nrm * (0.015 * sc * m_gain * w_brow * head_m)[:, None]

        # Recessed antorbital depression & lateral temporal fossa (gives sculpted skull planes!)
        f_ant = _gauss3(pts, hpt(0.62, 0.06, side * hw * 0.38), (0.046 * sc, 0.075 * sc, 0.052 * sc)) * head_m
        disp[:, 0] -= side * 0.011 * sc * f_ant
        f_temp = _gauss3(pts, hpt(0.14, 0.16, side * hw * 0.46), (0.042 * sc, 0.052 * sc, 0.052 * sc)) * head_m
        disp[:, 0] -= side * 0.012 * sc * f_temp

        # Prominent postorbital bar behind eye + massive bulging jaw-adductor cheek!
        w_post, _ = _capsule(pts, hpt(0.24, 0.32, side * hw * 0.46), hpt(0.22, -0.02, side * hw * 0.50), 0.026 * sc)
        disp += nrm * (0.010 * sc * w_post * head_m)[:, None]
        f_cheek = _gauss3(pts, hpt(0.20, -0.22, side * hw * 0.50), (0.055 * sc, 0.095 * sc, 0.085 * sc)) * (head_m + 0.85 * jaw_m)
        disp[:, 0] += side * 0.022 * sc * m_gain * f_cheek

        # Crisp maxillary labial ridge above upper teeth & strong mandibular angular ridge
        w_lip, _ = _capsule(pts, hpt(0.92, -0.18, side * hw * 0.30), hpt(0.24, -0.17, side * hw * 0.48), 0.022 * sc)
        disp[:, 0] += side * 0.006 * sc * w_lip * head_m
        w_jaw, _ = _capsule(pts, hpt(0.94, -0.36, side * hw * 0.24), hpt(0.24, -0.46, side * hw * 0.44), 0.036 * sc)
        disp += nrm * (0.010 * sc * m_gain * w_jaw * jaw_m)[:, None]

    # Rugged central nasal crest ridge with subtle sagittal valley between brows!
    f_nmid = _gauss3(pts, hpt(0.56, 0.34, 0.0), (0.030 * sc, 0.14 * sc, 0.045 * sc)) * head_m
    disp[:, 2] += 0.007 * sc * f_nmid

    # Longitudinal keratin flutes & basal growth rings on BOTH twin bull horns!
    disp += _sculpt_horn_flutes(pts, nrm, lm["horn_l_stations"], is_horn, sc)
    disp += _sculpt_horn_flutes(pts, nrm, lm["horn_r_stations"], is_horn, sc)

    # =========================================================================
    # PASS 2 — HEAVY BULL-NECK, DEEP CHEST & CURSORIAL HINDLIMB MYOLOGY
    # =========================================================================
    hip = np.asarray(bones["pelvis"][0])
    sh = np.asarray(bones["spine_02"][1])
    n1 = np.asarray(bones["neck_01"][1])
    n2 = np.asarray(bones["neck_02"][1])
    tail2 = np.asarray(bones["tail_02"][0])
    tail5 = np.asarray(bones["tail_05"][1])

    # Pectoral chest cleavage & ventral bull-throat trachea ridge
    f_cleav = _gauss3(pts, sh + np.array((0.0, -0.10 * sc, -0.24 * sc)), (0.042 * sc, 0.10 * sc, 0.16 * sc)) * outer
    disp[:, 1] += 0.014 * sc * f_cleav
    w_trach, _ = _capsule(pts, n2 - np.array((0.0, 0.0, 0.14 * sc)), sh - np.array((0.0, 0.06 * sc, 0.22 * sc)), 0.040 * sc)
    disp += nrm * (0.010 * sc * w_trach * outer)[:, None]

    for side in (1.0, -1.0):
        suf = "l" if side > 0 else "r"
        th_h, th_t = np.asarray(bones[f"thigh_{suf}"][0]), np.asarray(bones[f"thigh_{suf}"][1])
        sh_t = np.asarray(bones[f"shin_{suf}"][1])
        ft_t = np.asarray(bones[f"foot_{suf}"][1])
        ar_h = np.asarray(bones[f"arm_{suf}"][0])

        # Powerful bull-neck nuchal crest & oblique sternomastoid ramming musculature!
        w_nape, _ = _capsule(pts, n2 + np.array((side * 0.055 * sc, 0.04 * sc, 0.06 * sc)),
                             sh + np.array((side * 0.095 * sc, 0.08 * sc, 0.14 * sc)), 0.075 * sc)
        disp += nrm * (0.018 * sc * m_gain * w_nape * outer)[:, None]
        w_sterno, _ = _capsule(pts, n2 + np.array((side * 0.090 * sc, 0.02 * sc, -0.04 * sc)),
                               ar_h + np.array((side * 0.02 * sc, -0.05 * sc, 0.12 * sc)), 0.068 * sc)
        disp += nrm * (0.015 * sc * m_gain * w_sterno * outer)[:, None]
        w_nhol, _ = _capsule(pts, n1 + np.array((side * 0.12 * sc, 0.02 * sc, 0.0)),
                             sh + np.array((side * 0.16 * sc, -0.08 * sc, -0.02 * sc)), 0.050 * sc)
        disp -= nrm * (0.011 * sc * w_nhol * outer)[:, None]

        # Scapula blade ridge, pectoralis power & subtle lower thoracic ribcage arcs!
        w_scap, _ = _capsule(pts, sh + np.array((side * 0.17 * sc, 0.22 * sc, 0.12 * sc)),
                             ar_h + np.array((side * 0.04 * sc, 0.0, 0.08 * sc)), 0.082 * sc)
        disp += nrm * (0.016 * sc * m_gain * w_scap * outer * saddle_guard)[:, None]
        f_pec = _gauss3(pts, sh + np.array((side * 0.12 * sc, 0.06 * sc, -0.24 * sc)), (0.10 * sc, 0.18 * sc, 0.12 * sc)) * outer
        disp += nrm * (0.015 * sc * m_gain * f_pec)[:, None]

        for k in range(5):
            ry = sh[1] + (hip[1] - sh[1]) * (0.28 + 0.10 * k)
            w_rib, _ = _capsule(pts, (side * 0.24 * sc, ry + 0.02 * sc, sh[2] + 0.04 * sc),
                                (side * 0.23 * sc, ry - 0.04 * sc, sh[2] - 0.34 * sc), 0.036 * sc)
            disp += nrm * (0.0068 * sc * m_gain * w_rib * outer * saddle_guard)[:, None]

        # Predator oblique flank hollow + prominent iliac crest
        f_flank = _gauss3(pts, (side * 0.25 * sc, hip[1] - 0.24 * sc, hip[2] - 0.22 * sc),
                          (0.09 * sc, 0.14 * sc, 0.14 * sc)) * outer * saddle_guard
        disp[:, 0] -= side * 0.018 * sc * f_flank
        w_ilium, _ = _capsule(pts, hip + np.array((side * 0.15 * sc, -0.18 * sc, 0.12 * sc)),
                              hip + np.array((side * 0.18 * sc, 0.22 * sc, 0.10 * sc)), 0.070 * sc)
        disp += nrm * (0.016 * sc * m_gain * w_ilium * outer * saddle_guard)[:, None]

        # MASSIVE CAUDOFEMORALIS LONGUS uniting deep tail root seamlessly into rear thigh!
        w_caudo, _ = _capsule(pts, tail2 + np.array((side * 0.14 * sc, 0.22 * sc, -0.06 * sc)),
                              th_h + np.array((side * 0.06 * sc, 0.08 * sc, -0.18 * sc)), 0.145 * sc)
        disp += nrm * (0.026 * sc * m_gain * w_caudo * outer)[:, None]

        # Cursorial hindlimb myology (quadriceps, septum groove, patella, calf, taut Achilles!)
        w_quad, _ = _capsule(pts, th_h + np.array((side * 0.02 * sc, -0.08 * sc, -0.06 * sc)),
                             th_t + np.array((side * 0.02 * sc, -0.06 * sc, 0.05 * sc)), 0.095 * sc)
        disp += nrm * (0.022 * sc * m_gain * w_quad * outer)[:, None]
        w_sept, _ = _capsule(pts, th_h + np.array((side * 0.10 * sc, 0.03 * sc, -0.10 * sc)),
                             th_t + np.array((side * 0.08 * sc, 0.02 * sc, 0.06 * sc)), 0.040 * sc)
        disp -= nrm * (0.014 * sc * m_gain * w_sept * outer)[:, None]
        f_pat = _gauss3(pts, th_t + np.array((side * 0.01 * sc, -0.06 * sc, 0.01 * sc)), (0.052 * sc, 0.048 * sc, 0.056 * sc)) * outer
        disp += nrm * (0.010 * sc * f_pat)[:, None]
        w_calf, _ = _capsule(pts, th_t + np.array((side * 0.01 * sc, 0.07 * sc, -0.08 * sc)),
                             th_t * 0.45 + sh_t * 0.55 + np.array((0.0, 0.055 * sc, 0.0)), 0.068 * sc)
        disp += nrm * (0.018 * sc * m_gain * w_calf * outer)[:, None]
        ach_a = th_t * 0.45 + sh_t * 0.55 + np.array((0.0, 0.050 * sc, 0.0))
        ach_b = sh_t + np.array((0.0, 0.035 * sc, 0.01 * sc))
        w_ach, _ = _capsule(pts, ach_a, ach_b, 0.022 * sc)
        disp += nrm * (0.010 * sc * w_ach * outer)[:, None]
        for lat_off in (-0.032 * sc, 0.032 * sc):
            w_ah, _ = _capsule(pts, ach_a + np.array((lat_off, -0.01 * sc, 0.0)), ach_b + np.array((lat_off, -0.015 * sc, 0.0)), 0.024 * sc)
            disp -= nrm * (0.008 * sc * w_ah * outer)[:, None]

        # Lateral tail myoseptum groove & dorsal epaxial tail ridge
        w_tmyo, _ = _capsule(pts, tail2 + np.array((side * 0.16 * sc, 0.05 * sc, -0.04 * sc)),
                             tail5 + np.array((side * 0.04 * sc, 0.0, -0.02 * sc)), 0.042 * sc)
        disp -= nrm * (0.0085 * sc * w_tmyo * outer)[:, None]

    # =========================================================================
    # PASS 3 — AUTHENTIC *CARNOTAURUS* CONICAL OSTEODERM ROWS & MICRO-SCULPT
    # =========================================================================
    if include_tertiary:
        # 3a. Iconic *Carnotaurus sastrei* fossil-accurate rows of conical dermal osteoderms!
        # Two paravertebral dorsal rows + two mid-flank longitudinal rows along neck, torso & tail
        # (strictly guarding the `carnotaurus_saddle` seat so nothing pokes into the blanket!).
        dorsal_up = np.clip(nrm[:, 2] + 0.45, 0.0, 1.0)
        y_start = n2[1] + 0.04 * sc
        y_end = tail5[1]
        for row_idx, (x_lat, z_off, h_amp, count) in enumerate((
            (0.052,  0.14, 0.0135, 24),  # bold paravertebral osteoderm row
            (0.145,  0.02, 0.0110, 20),  # upper-flank conical feature-scale row
            (0.215, -0.10, 0.0085, 16),  # mid-flank lateral osteoderm row
        )):
            for i in range(count):
                tf = i / max(count - 1, 1)
                sy = y_start + (y_end - y_start) * tf
                # Keep saddle blanket zone (`y in [-0.08..0.30]` on dorsal rows) sleek & flush!
                if row_idx == 0 and -0.10 * sc < sy < 0.30 * sc:
                    continue
                # Interpolate rough spine centerline z along neck/torso/tail
                if sy < sh[1]:
                    u_n = np.clip((sh[1] - sy) / max(sh[1] - n2[1], 0.1), 0.0, 1.0)
                    sz = sh[2] + (n2[2] - sh[2]) * u_n + z_off * (1.0 - 0.35 * u_n) * sc
                    lat_scale = 1.0 - 0.38 * u_n
                elif sy < hip[1]:
                    sz = hip[2] + z_off * sc
                    lat_scale = 1.0
                else:
                    u_t = np.clip((sy - hip[1]) / max(y_end - hip[1], 0.1), 0.0, 1.0)
                    sz = hip[2] + (tail5[2] - hip[2]) * u_t + z_off * (1.0 - 0.65 * u_t) * sc
                    lat_scale = 1.0 - 0.68 * u_t
                if row_idx == 2 and sy > hip[1] + 0.55 * sc:
                    continue
                var = 1.0 + 0.18 * sin(i * 2.3 + row_idx * 1.7)
                rx_o = 0.024 * sc * var
                ry_o = 0.036 * sc * var
                sx_pos = x_lat * lat_scale * sc
                # Conical keeled osteoderm sitting cleanly on surface (both sides mirrored!)
                d2 = ((ax - sx_pos) / rx_o) ** 2 + ((y - sy) / ry_o) ** 2 + ((z - sz) / (0.14 * sc)) ** 2
                cone_bump = np.clip(1.0 - np.sqrt(np.maximum(d2, 1e-8)), 0.0, 1.0) ** 1.35
                disp += nrm * (h_amp * sc * var * cone_bump * dorsal_up * outer * saddle_guard)[:, None]

        # 3b. Raptor-style overlapping crown & nape shingle plates behind the horns!
        nape_mask = (
            outer
            * np.clip((y - (sb[1] - 0.06 * sc)) / (0.08 * sc), 0.0, 1.0)
            * np.clip((sh[1] + 0.10 * sc - y) / (0.16 * sc), 0.0, 1.0)
            * np.clip(nrm[:, 2] + 0.35, 0.0, 1.0)
        )
        sh_rel = np.zeros(n, dtype=np.float64)
        for rank in range(4):
            sx_r = (0.024 + rank * 0.032) * sc
            ph = ((13.0 / sc) * (y - 0.34 * (z - sb[2])) + rank * 0.46 + 0.12 * np.sin(y * (24.0 / sc))) % 1.0
            rw = 0.025 * sc * (1.12 - 0.74 * ph)
            stripe = np.clip(1.0 - ((ax - sx_r) / rw) ** 2, 0.0, 1.0)
            plate = (ph ** 0.82) * np.clip((1.0 - ph) / 0.18, 0.0, 1.0)
            sh_rel = np.maximum(sh_rel, (0.0115 - rank * 0.0018) * sc * stripe * plate * nape_mask)
        disp += nrm * sh_rel[:, None]

        # 3c. Transverse avian/reptilian metatarsus & dorsal toe scute plates!
        is_foot = np.isin(reg, (REGION_HIND_FOOT_L, REGION_HIND_FOOT_R)).astype(np.float64)
        toe_z = is_foot * np.clip((0.14 * sc - z) / (0.05 * sc), 0.0, 1.0) * np.clip(nrm[:, 2], 0.0, 1.0)
        disp += nrm * (0.0030 * sc * (np.power(0.5 + 0.5 * np.sin(y * (260.0 / sc)), 1.5)) * toe_z)[:, None]
        meta_z = is_foot * np.clip((z - 0.09 * sc) / (0.05 * sc), 0.0, 1.0) * np.clip((0.36 * sc - z) / (0.06 * sc), 0.0, 1.0) * np.clip(-nrm[:, 1], 0.0, 1.0)
        disp += nrm * (0.0028 * sc * (np.power(0.5 + 0.5 * np.sin(z * (220.0 / sc)), 1.5)) * meta_z)[:, None]

        # 3d. Deep bull-neck throat & groin flexion folds + cranial snout rugosity!
        throat_z = (
            outer
            * np.clip(-nrm[:, 2] * 0.55 - nrm[:, 1] * 0.65 + 0.30, 0.0, 1.0)
            * np.exp(-((y - n1[1]) / (0.24 * sc)) ** 2)
            * np.exp(-((z - (n1[2] - 0.06 * sc)) / (0.26 * sc)) ** 2)
        )
        disp += nrm * (0.0052 * sc * np.sin((y * 0.72 + z * 0.68) * (130.0 / sc)) * throat_z)[:, None]

        for side in (1.0, -1.0):
            suf = "l" if side > 0 else "r"
            th_h = np.asarray(bones[f"thigh_{suf}"][0])
            f_gr = _gauss3(pts, th_h + np.array((0.0, -0.14 * sc, -0.18 * sc)), (0.10 * sc, 0.13 * sc, 0.12 * sc)) * outer
            disp += nrm * (0.0046 * sc * np.sin((y - z * 0.8) * (125.0 / sc)) * f_gr)[:, None]

        # Cranial abelisaurid rugosity across nasal bridge & snout!
        rug_z = head_m * np.clip((z - (sb[2] - 0.04 * sc)) / (0.08 * sc), 0.0, 1.0)
        rugose = (np.sin(y * (190.0 / sc)) * np.cos(ax * (220.0 / sc)) + 0.5 * np.sin((y + ax) * (360.0 / sc))) * 0.5
        disp += nrm * (0.0028 * sc * rugose * rug_z)[:, None]

        # Subtle asymmetric predator battle scars (left snout & right thigh!)
        w_s1, _ = _capsule(pts, hpt(0.62, 0.08, hw * 0.42), hpt(0.76, -0.06, hw * 0.36), 0.008 * sc)
        disp -= nrm * (0.0032 * sc * w_s1 * head_m)[:, None]
        w_s2, _ = _capsule(pts, (-0.28 * sc, hip[1] - 0.04 * sc, hip[2] - 0.24 * sc),
                           (-0.26 * sc, hip[1] - 0.16 * sc, hip[2] - 0.36 * sc), 0.011 * sc)
        disp -= nrm * (0.0038 * sc * w_s2 * outer)[:, None]

    pts_new = pts + disp
    min_z = float(pts_new[:, 2].min())
    pts_new[:, 2] -= min_z
    mesh.vertices.foreach_set("co", pts_new.ravel())
    mesh.update()
    return hp_obj, min_z
