"""Three-level digital sculpting engine for Creature Realism Parasaurolophus.

Applies Catmull-Clark Subdivision (`levels=3` -> ~170k smooth quads) preserving
`cr_region` face tags, then runs 3 anatomical sculpting passes:
  - Pass 1 (Cranial Osteology): crest lateral flutes & dorsal keel ridge,
    supraorbital/prefrontal brow arch, recessed temporal fossa, cheek buccinator
    muscle swell, zygomatic bar, crisp flared duck-bill lip rim, sculpted chin
  - Pass 2 (Functional Myology): cervical splenius & sternomastoid straps,
    ventral throat/trachea hollow, scapula spine & deltoid cap, thoracic rib arcs,
    flank tuck ahead of the ilium (protecting the saddle seat!), massive
    caudofemoralis uniting tail root into thigh, quadriceps/hamstring septum,
    patella, gastrocnemius calf, taut Achilles tendon hollows, tail myoseptum
  - Pass 3 (Tertiary Micro-Sculpt): hadrosaur dorsal midline feature-scale
    tubercles (skipping the saddle seat!), neck/throat/groin/armpit flexion folds,
    crest vascular grooves, toe/wrist creases, and maturity scars on `alpha`
"""

from math import sin

import bmesh
import bpy
import numpy as np

from generators.creature_realism.herbivores.cage_ops import (
    EYELID_NOSTRIL_REGIONS,
    ORAL_REGIONS,
    REGION_BEAK_LOWER,
    REGION_BEAK_UPPER,
    REGION_CREST,
    REGION_CREST_RIM,
    REGION_FORE_FOOT_L,
    REGION_FORE_FOOT_R,
    REGION_HEAD,
    REGION_HIND_FOOT_L,
    REGION_HIND_FOOT_R,
    REGION_JAW,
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
        prio.update({REGION_CREST_RIM: 7, REGION_CREST: 6, REGION_BEAK_UPPER: 7, REGION_BEAK_LOWER: 7})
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


def sculpt_highpoly(cage_obj, landmarks, stage, subsurf_levels=3, include_tertiary=True, name="Parasaurolophus_HP"):
    """Subdivide quad cage and run 3 anatomical sculpting passes."""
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
    sc = landmarks["scale"]
    bones = landmarks["bones"]
    sb = np.asarray(landmarks["skull_base"], dtype=np.float64)
    fwd = np.asarray(landmarks["head_fwd"], dtype=np.float64)
    up = np.asarray(landmarks["head_up"], dtype=np.float64)
    hlen = landmarks["head_len"]
    hdepth = landmarks["head_depth"]
    hwidth = landmarks["head_width"]

    def hpt(al, u_f, side_x=0.0):
        return sb + fwd * (al * hlen) + up * (u_f * hdepth) + np.array((side_x, 0.0, 0.0))

    is_oral = np.isin(reg, tuple(ORAL_REGIONS))
    is_eye = np.isin(reg, tuple(EYELID_NOSTRIL_REGIONS))
    outer = (~is_oral & ~is_eye).astype(np.float64)
    head_m = (np.isin(reg, (REGION_HEAD, REGION_BEAK_UPPER, REGION_CREST, REGION_CREST_RIM)) & ~is_oral & ~is_eye).astype(np.float64)
    jaw_m = (np.isin(reg, (REGION_JAW, REGION_BEAK_LOWER)) & ~is_oral).astype(np.float64)
    crest_m = np.isin(reg, (REGION_CREST, REGION_CREST_RIM)).astype(np.float64)

    # Protect saddle contact seat around `y = 0` so saddle blanket stays flush!
    saddle_guard = 1.0 - 0.88 * np.exp(-((y - 0.0) / (0.26 * sc)) ** 2) * np.clip((z - bones["spine_01"][0].z) / (0.18 * sc), 0.0, 1.0)
    # Muscle definition scales subtly with maturity
    m_gain = (0.85, 1.00, 1.15)[stage]

    disp = np.zeros_like(pts)

    # =========================================================================
    # PASS 1 — CRANIAL OSTEOLOGY (Crest Flutes, Brow Arch, Cheek, Duck-Bill)
    # =========================================================================
    for side in (1.0, -1.0):
        # Prominent supraorbital / prefrontal brow crest arching seamlessly into nasal crest!
        w_brow, _ = _capsule(pts, hpt(0.56, 0.38, side * hwidth * 0.30), hpt(0.24, 0.56, side * hwidth * 0.44), 0.038 * sc)
        disp += nrm * (0.011 * sc * m_gain * w_brow * head_m)[:, None]

        # Recessed postorbital / lateral temporal fossa behind eye
        f_temp = _gauss3(pts, hpt(0.14, 0.24, side * hwidth * 0.46), (0.045 * sc, 0.065 * sc, 0.055 * sc)) * head_m
        disp[:, 0] -= side * 0.010 * sc * f_temp

        # Sculpted zygomatic / jugal cheek arch & heavy herbivore buccinator chewing muscle!
        w_jugal, _ = _capsule(pts, hpt(0.16, 0.06, side * hwidth * 0.54), hpt(0.46, -0.04, side * hwidth * 0.46), 0.036 * sc)
        disp += nrm * (0.011 * sc * m_gain * w_jugal * head_m)[:, None]
        f_bucc = _gauss3(pts, hpt(0.32, -0.26, side * hwidth * 0.50), (0.052 * sc, 0.095 * sc, 0.065 * sc)) * (head_m + 0.7 * jaw_m)
        disp[:, 0] += side * 0.014 * sc * m_gain * f_bucc

        # Subtle snout hollow between narial ridge and cheek ridge
        f_sn = _gauss3(pts, hpt(0.62, 0.04, side * hwidth * 0.36), (0.040 * sc, 0.090 * sc, 0.045 * sc)) * head_m
        disp[:, 0] -= side * 0.0065 * sc * f_sn

        # Crisp keratinous duck-bill flare ridge along anterior tomial rim
        w_bill, _ = _capsule(pts, hpt(0.84, -0.14, side * hwidth * 0.48), hpt(1.01, -0.15, side * hwidth * 0.44), 0.024 * sc)
        disp += nrm * (0.0065 * sc * w_bill * head_m)[:, None]

        # Lower mandible angular/dentary bony contour
        w_jaw, _ = _capsule(pts, hpt(0.22, -0.62, side * hwidth * 0.38), hpt(0.82, -0.36, side * hwidth * 0.32), 0.032 * sc)
        disp += nrm * (0.0075 * sc * m_gain * w_jaw * jaw_m)[:, None]

    # Longitudinal hollow-tube lateral flute grooves along the sweeping cranial crest!
    c_st = landmarks["crest_stations"]
    if len(c_st) >= 4:
        for side in (1.0, -1.0):
            for i in range(1, len(c_st) - 2):
                pa = np.asarray(c_st[i][0]) + np.array((side * c_st[i][3] * 0.85, 0.0, 0.0))
                pb = np.asarray(c_st[i + 1][0]) + np.array((side * c_st[i + 1][3] * 0.85, 0.0, 0.0))
                w_fl, _ = _capsule(pts, pa, pb, 0.032 * sc)
                disp -= nrm * (0.0052 * sc * w_fl * crest_m)[:, None]

    # =========================================================================
    # PASS 2 — AXIAL, NECK, SHOULDER, PELVIS, LIMB & TAIL MYOLOGY
    # =========================================================================
    hip = np.asarray(bones["pelvis"][0])
    sh = np.asarray(bones["spine_02"][1])
    n1 = np.asarray(bones["neck_01"][1])
    n2 = np.asarray(bones["neck_02"][1])
    tail2 = np.asarray(bones["tail_02"][0])
    tail5 = np.asarray(bones["tail_05"][1])

    # Ventral throat trachea cord & soft dewlap keel
    w_trach, _ = _capsule(pts, n2 - np.array((0.0, -0.05 * sc, 0.14 * sc)), sh - np.array((0.0, 0.12 * sc, 0.24 * sc)), 0.045 * sc)
    disp += nrm * (0.010 * sc * w_trach * outer)[:, None]

    for side in (1.0, -1.0):
        suf = "l" if side > 0 else "r"
        thigh_h, thigh_t = np.asarray(bones[f"thigh_{suf}"][0]), np.asarray(bones[f"thigh_{suf}"][1])
        shin_t = np.asarray(bones[f"shin_{suf}"][1])
        foot_t = np.asarray(bones[f"foot_{suf}"][1])
        uarm_h, uarm_t = np.asarray(bones[f"upperarm_{suf}"][0]), np.asarray(bones[f"upperarm_{suf}"][1])
        farm_t = np.asarray(bones[f"forearm_{suf}"][1])

        # Neck: powerful nuchal ligament ridge + sternomastoid + lateral cervical hollow!
        w_nape, _ = _capsule(pts, n2 + np.array((side * 0.045 * sc, 0.04 * sc, 0.04 * sc)),
                             sh + np.array((side * 0.08 * sc, -0.04 * sc, 0.18 * sc)), 0.075 * sc)
        disp += nrm * (0.015 * sc * m_gain * w_nape * outer)[:, None]
        w_sterno, _ = _capsule(pts, n2 + np.array((side * 0.075 * sc, 0.02 * sc, -0.06 * sc)),
                               uarm_h + np.array((side * 0.02 * sc, -0.08 * sc, 0.06 * sc)), 0.068 * sc)
        disp += nrm * (0.013 * sc * m_gain * w_sterno * outer)[:, None]
        w_nhol, _ = _capsule(pts, n1 + np.array((side * 0.10 * sc, 0.04 * sc, -0.02 * sc)),
                             sh + np.array((side * 0.14 * sc, -0.10 * sc, -0.02 * sc)), 0.052 * sc)
        disp -= nrm * (0.010 * sc * w_nhol * outer)[:, None]

        # Scapula blade ridge + strong deltoid cap + pectoralis chest bulge
        w_scap, _ = _capsule(pts, sh + np.array((side * 0.17 * sc, 0.24 * sc, 0.18 * sc)),
                             uarm_h + np.array((side * 0.06 * sc, 0.02 * sc, 0.08 * sc)), 0.095 * sc)
        disp += nrm * (0.018 * sc * m_gain * w_scap * outer * saddle_guard)[:, None]
        f_delt = _gauss3(pts, uarm_h + np.array((side * 0.055 * sc, -0.02 * sc, 0.02 * sc)), (0.075 * sc, 0.095 * sc, 0.095 * sc)) * outer
        disp += nrm * (0.014 * sc * m_gain * f_delt)[:, None]
        w_tri, _ = _capsule(pts, uarm_h + np.array((side * 0.04 * sc, 0.06 * sc, -0.03 * sc)),
                            uarm_t + np.array((side * 0.02 * sc, 0.04 * sc, 0.03 * sc)), 0.052 * sc)
        disp += nrm * (0.011 * sc * m_gain * w_tri * outer)[:, None]
        # Forearm extensor muscle belly tapering cleanly to wrist
        w_fext, _ = _capsule(pts, uarm_t + np.array((side * 0.018 * sc, -0.02 * sc, -0.02 * sc)),
                             uarm_t * 0.45 + farm_t * 0.55 + np.array((side * 0.01 * sc, -0.015 * sc, 0.0)), 0.042 * sc)
        disp += nrm * (0.0075 * sc * m_gain * w_fext * outer)[:, None]

        # Subtle thoracic ribcage arcs on lower flank (never over saddle!)
        for k in range(5):
            ry = sh[1] + (hip[1] - sh[1]) * (0.28 + 0.10 * k)
            w_rib, _ = _capsule(pts, (side * 0.24 * sc, ry + 0.03 * sc, sh[2] + 0.08 * sc),
                                (side * 0.23 * sc, ry - 0.04 * sc, sh[2] - 0.28 * sc), 0.040 * sc)
            disp += nrm * (0.0065 * sc * m_gain * w_rib * outer * saddle_guard)[:, None]

        # Athletic oblique flank hollow just ahead of the pelvis & thigh!
        f_flank = _gauss3(pts, (side * 0.25 * sc, hip[1] - 0.24 * sc, hip[2] - 0.18 * sc),
                          (0.095 * sc, 0.14 * sc, 0.14 * sc)) * outer * saddle_guard
        disp[:, 0] -= side * 0.016 * sc * f_flank

        # Prominent iliac crest crowning the hip
        w_ilium, _ = _capsule(pts, hip + np.array((side * 0.16 * sc, -0.16 * sc, 0.11 * sc)),
                              hip + np.array((side * 0.18 * sc, 0.22 * sc, 0.08 * sc)), 0.085 * sc)
        disp += nrm * (0.016 * sc * m_gain * w_ilium * outer * saddle_guard)[:, None]

        # MASSIVE CAUDOFEMORALIS LONGUS uniting deep tail root seamlessly into rear thigh!
        w_caudo, _ = _capsule(pts, tail2 + np.array((side * 0.12 * sc, 0.20 * sc, -0.14 * sc)),
                              thigh_h + np.array((side * 0.06 * sc, 0.12 * sc, -0.16 * sc)), 0.16 * sc)
        disp += nrm * (0.026 * sc * m_gain * w_caudo * outer)[:, None]

        # Hindlimb myology: quadriceps ridge, lateral septum groove, patella, calf, taut Achilles tendon!
        w_quad, _ = _capsule(pts, thigh_h + np.array((side * 0.03 * sc, -0.06 * sc, -0.04 * sc)),
                             thigh_t + np.array((side * 0.02 * sc, -0.06 * sc, 0.04 * sc)), 0.11 * sc)
        disp += nrm * (0.022 * sc * m_gain * w_quad * outer)[:, None]
        w_sept, _ = _capsule(pts, thigh_h + np.array((side * 0.12 * sc, 0.04 * sc, -0.08 * sc)),
                             thigh_t + np.array((side * 0.09 * sc, 0.02 * sc, 0.06 * sc)), 0.046 * sc)
        disp -= nrm * (0.014 * sc * m_gain * w_sept * outer)[:, None]
        f_pat = _gauss3(pts, thigh_t + np.array((side * 0.01 * sc, -0.065 * sc, 0.01 * sc)),
                        (0.052 * sc, 0.048 * sc, 0.056 * sc)) * outer
        disp += nrm * (0.011 * sc * f_pat)[:, None]
        w_calf, _ = _capsule(pts, thigh_t + np.array((side * 0.01 * sc, 0.07 * sc, -0.06 * sc)),
                             thigh_t * 0.45 + shin_t * 0.55 + np.array((side * 0.005 * sc, 0.05 * sc, 0.0)), 0.075 * sc)
        disp += nrm * (0.019 * sc * m_gain * w_calf * outer)[:, None]
        # Sharp taut Achilles tendon + flanking concave hollows!
        ach_a = thigh_t * 0.45 + shin_t * 0.55 + np.array((0.0, 0.045 * sc, 0.0))
        ach_b = shin_t + np.array((0.0, 0.032 * sc, 0.01 * sc))
        w_ach, _ = _capsule(pts, ach_a, ach_b, 0.026 * sc)
        disp += nrm * (0.010 * sc * w_ach * outer)[:, None]
        for lat_off in (-0.035 * sc, 0.035 * sc):
            w_ah, _ = _capsule(pts, ach_a + np.array((lat_off, -0.01 * sc, 0.0)), ach_b + np.array((lat_off, -0.015 * sc, 0.0)), 0.026 * sc)
            disp -= nrm * (0.008 * sc * w_ah * outer)[:, None]

        # Lateral tail myoseptum groove separating epaxial & deep chevron hypaxial tail musculature
        w_tmyo, _ = _capsule(pts, tail2 + np.array((side * 0.14 * sc, 0.05 * sc, -0.08 * sc)),
                             tail5 + np.array((side * 0.04 * sc, 0.0, -0.03 * sc)), 0.048 * sc)
        disp -= nrm * (0.009 * sc * w_tmyo * outer)[:, None]

    # =========================================================================
    # PASS 3 — TERTIARY MICRO-SCULPT (Dorsal Feature Scales, Skin Folds, Scars)
    # =========================================================================
    if include_tertiary:
        # 3a. Authentic hadrosaur dorsal midline feature-scale crest + overlapping nape/back shingle ranks!
        dorsal_up = np.clip(nrm[:, 2], 0.0, 1.0) ** 1.4
        # Run from nape down to chest, skip saddle (-0.28..+0.26), resume over pelvis & tail!
        y_nape_start = n2[1] + 0.08 * sc
        y_tail_end = tail5[1]
        n_scutes = 28
        for idx in range(n_scutes):
            tf = idx / max(n_scutes - 1, 1)
            sy = y_nape_start + (y_tail_end - y_nape_start) * tf
            if -0.28 * sc < sy < 0.24 * sc:
                continue  # keep saddle seat flush!
            var = 1.0 + 0.16 * sin(idx * 2.1)
            sw = (0.022 + 0.008 * (1.0 - abs(tf - 0.5) * 1.6)) * sc * var
            sl = 0.042 * sc * var
            sh_h = (0.0095 if stage == 0 else (0.0128 if stage == 1 else 0.0165)) * sc * var
            if tf > 0.72:
                sh_h *= max(0.30, 1.0 - (tf - 0.72) / 0.35)
            f_sc = np.exp(-((ax / sw) ** 2 + ((y - sy) / sl) ** 2)) * np.clip((z - (hip[2] - 0.25 * sc)) / (0.20 * sc), 0.0, 1.0)
            disp += nrm * (sh_h * f_sc * dorsal_up * outer * saddle_guard)[:, None]

        # Raptor-inspired overlapping paravertebral shingle scale ranks along nape, upper shoulders & proximal tail!
        nape_band = (
            outer
            * saddle_guard
            * np.clip((y - (n2[1] + 0.04 * sc)) / (0.10 * sc), 0.0, 1.0)
            * np.clip((tail5[1] - y) / (0.25 * sc), 0.0, 1.0)
            * np.clip(nrm[:, 2] + 0.35, 0.0, 1.0)
            * np.clip((z - (hip[2] - 0.08 * sc)) / (0.16 * sc), 0.0, 1.0)
        )
        shingle_rel = np.zeros(n, dtype=np.float64)
        for rank in range(4):
            sx_r = (0.030 + rank * 0.036) * sc
            ph = ((11.5 / sc) * (y - 0.30 * (z - hip[2])) + rank * 0.48 + 0.12 * np.sin(y * (20.0 / sc))) % 1.0
            rw = 0.026 * sc * (1.12 - 0.72 * ph)
            stripe = np.clip(1.0 - ((ax - sx_r) / rw) ** 2, 0.0, 1.0)
            plate = (ph ** 0.82) * np.clip((1.0 - ph) / 0.20, 0.0, 1.0)
            shingle_rel = np.maximum(shingle_rel, (0.0085 - rank * 0.0014) * sc * stripe * plate * nape_band)
        disp += nrm * shingle_rel[:, None]

        # 3b. Natural cervical/throat flexion folds (crisp horizontal dermal pleats along the S-neck!)
        neck_mid = 0.5 * (n1 + sh)
        throat_z = (outer * np.exp(-((y - neck_mid[1]) / (0.30 * sc)) ** 2)
                    * np.exp(-((z - (neck_mid[2] - 0.05 * sc)) / (0.26 * sc)) ** 2)
                    * np.clip(-nrm[:, 2] * 0.65 - nrm[:, 1] * 0.55 + 0.42, 0.0, 1.0))
        folds = np.sin((y * 0.78 + z * 0.62) * (112.0 / sc)) * 0.5
        disp += nrm * (0.0068 * sc * folds * throat_z)[:, None]

        # 3c. Axillary (shoulder/elbow) & groin/knee flexion folds + wrist/ankle dermal creases!
        for side in (1.0, -1.0):
            suf = "l" if side > 0 else "r"
            th_h = np.asarray(bones[f"thigh_{suf}"][0])
            ua_h = np.asarray(bones[f"upperarm_{suf}"][0])
            el_h = np.asarray(bones[f"forearm_{suf}"][0])
            f_groin = _gauss3(pts, th_h + np.array((0.0, -0.14 * sc, -0.16 * sc)), (0.12 * sc, 0.14 * sc, 0.13 * sc)) * outer
            disp += nrm * (0.0058 * sc * np.sin((y - z * 0.85) * (118.0 / sc)) * f_groin)[:, None]
            f_ax = _gauss3(pts, ua_h + np.array((0.0, 0.10 * sc, -0.06 * sc)), (0.11 * sc, 0.13 * sc, 0.12 * sc)) * outer
            disp += nrm * (0.0052 * sc * np.sin((y + z * 0.75) * (124.0 / sc)) * f_ax)[:, None]
            f_elb = _gauss3(pts, el_h, (0.075 * sc, 0.075 * sc, 0.075 * sc)) * outer
            disp += nrm * (0.0036 * sc * np.sin(z * (160.0 / sc)) * f_elb)[:, None]

        # 3d. Transverse foot/toe scute bands & cushioned plantar pads
        is_foot = np.isin(reg, (REGION_HIND_FOOT_L, REGION_HIND_FOOT_R, REGION_FORE_FOOT_L, REGION_FORE_FOOT_R)).astype(np.float64)
        f_top = is_foot * np.clip(nrm[:, 2], 0.0, 1.0)
        disp += nrm * (0.0032 * sc * (np.power(0.5 + 0.5 * np.sin(y * (220.0 / sc)), 1.5)) * f_top)[:, None]

        # 3e. Longitudinal vascular grooves along the crest + maturity battle scars on `alpha`!
        crest_v = np.sin(ax * (220.0 / sc) + z * (90.0 / sc)) * 0.5
        disp += nrm * (0.0018 * sc * crest_v * crest_m)[:, None]
        if stage == 2:
            # Subtle asymmetric healed predator claw scars on left flank & right thigh (maturity story!)
            for offset_y in (-0.025, 0.0, 0.025):
                w_sc1, _ = _capsule(pts, (0.31 * sc, 0.22 * sc + offset_y * sc, hip[2] - 0.12 * sc),
                                    (0.32 * sc, 0.34 * sc + offset_y * sc, hip[2] - 0.28 * sc), 0.011 * sc)
                disp -= nrm * (0.0038 * sc * w_sc1 * outer)[:, None]
            w_sc2, _ = _capsule(pts, (-0.11 * sc, sb[1] - 0.10 * sc, sb[2] + 0.08 * sc),
                                (-0.10 * sc, sb[1] - 0.24 * sc, sb[2] + 0.02 * sc), 0.008 * sc)
            disp -= nrm * (0.0028 * sc * w_sc2 * head_m)[:, None]

    pts_new = pts + disp
    min_z = float(pts_new[:, 2].min())
    pts_new[:, 2] -= min_z
    mesh.vertices.foreach_set("co", pts_new.ravel())
    mesh.update()
    return hp_obj, min_z
