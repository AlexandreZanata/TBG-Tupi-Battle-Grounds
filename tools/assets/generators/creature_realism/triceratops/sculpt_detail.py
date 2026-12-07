"""Three-level digital sculpting engine for Creature Realism Triceratops.

Applies Catmull-Clark Subdivision (`levels=3` -> ~175k smooth quads) preserving
`cr_region` face tags, then runs 3 anatomical sculpting passes:
  - Pass 1 (Cranial Osteology): thick supraorbital brow bosses, recessed lateral
    nasal & maxillary hollows, sharp hooked rostral beak ridge, heavy jugal/epijugal
    cheek bar, frill radiating vascular channels + midline parietal crest + crisp
    beveled rim, longitudinal keratin growth flutes & annular base growth rings on
    all 3 horns (+ subtle healed combat nick on `alpha`)
  - Pass 2 (Functional Myology): thick cervical nuchal muscles bracing the massive
    frill, prominent scapula spine + massive deltoid/triceps shoulder armor, deep
    barrel ribcage, broad pelvic iliac crest + heavy gluteal/caudofemoralis tail
    transition, powerful quadriceps/hamstring/calf separation, sturdy olecranon elbow
  - Pass 3 (Tertiary Micro-Sculpt): authentic ceratopsian large polygonal rosette
    dermal tubercles along back, flanks & thighs (skipping the saddle seat!), deep
    cervical/axillary/groin dermal skin folds, rugose bony pitting on horn collars
    & epoccipitals, and battle-hardened scars on `alpha`
"""

from math import pi, sin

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
    REGION_FRILL,
    REGION_FRILL_RIM,
    REGION_HEAD,
    REGION_HIND_FOOT_L,
    REGION_HIND_FOOT_R,
    REGION_HORN,
    REGION_HORN_BASE,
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
        prio.update({
            REGION_HORN: 8,
            REGION_HORN_BASE: 8,
            REGION_FRILL_RIM: 7,
            REGION_FRILL: 6,
            REGION_BEAK_UPPER: 7,
            REGION_BEAK_LOWER: 7,
        })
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


def _sculpt_horn_flutes(pts, nrm, horn_stations, horn_mask, sc, worn=0.0):
    """Add authentic longitudinal keratin growth flutes & basal annular growth rings along a horn."""
    disp = np.zeros_like(pts)
    if not horn_mask.any() or len(horn_stations) < 3:
        return disp
    idx = np.nonzero(horn_mask)[0]
    p = pts[idx]
    nm = nrm[idx]

    # Project each horn vertex onto nearest centerline segment to obtain `(t_along, azimuth_angle)`
    best_d2 = np.full(len(p), 1e18, dtype=np.float64)
    best_t = np.zeros(len(p), dtype=np.float64)
    best_ang = np.zeros(len(p), dtype=np.float64)
    best_r = np.ones(len(p), dtype=np.float64) * 0.05

    n_seg = len(horn_stations) - 1
    for i in range(n_seg):
        a = np.asarray(horn_stations[i][0], dtype=np.float64)
        b = np.asarray(horn_stations[i + 1][0], dtype=np.float64)
        ra, rb = horn_stations[i][2], horn_stations[i + 1][2]
        ta, tb = horn_stations[i][3], horn_stations[i + 1][3]
        ab = b - a
        len2 = max(float(ab @ ab), 1e-12)
        u = np.clip(((p - a) @ ab) / len2, 0.0, 1.0)
        proj = a + u[:, None] * ab
        diff = p - proj
        d2 = np.sum(diff * diff, axis=1)
        closer = d2 < best_d2
        if closer.any():
            tang = ab / np.sqrt(len2)
            up_h = np.array((0.0, 0.0, 1.0)) if abs(tang[2]) < 0.90 else np.array((0.0, -1.0, 0.0))
            sv = np.cross(tang, up_h)
            sv /= max(np.linalg.norm(sv), 1e-8)
            uv = np.cross(sv, tang)
            ang = np.arctan2(diff[closer] @ sv, diff[closer] @ uv)
            best_d2[closer] = d2[closer]
            best_t[closer] = ta + (tb - ta) * u[closer]
            best_ang[closer] = ang
            best_r[closer] = ra + (rb - ra) * u[closer]

    # Gate tightly to vertices near this specific horn!
    near = best_d2 < (best_r * 2.2) ** 2
    if not near.any():
        return disp

    t = best_t[near]
    ang = best_ang[near]
    # Longitudinal vascular & keratin growth ridges (strongest from base through mid-shaft, polished smooth near tips!)
    tip_polish = np.clip((0.88 - t) / 0.35, 0.12, 1.0)
    flutes = (0.55 * np.sin(ang * 9.0 + 0.5 * np.sin(t * 14.0)) + 0.35 * np.cos(ang * 17.0 - t * 4.0)) * tip_polish
    # Concentric basal keratin growth rings near horn base (`t < 0.45`)!
    basal = np.clip((0.48 - t) / 0.36, 0.0, 1.0)
    rings = np.sin(t * 48.0 + 0.4 * np.sin(ang * 3.0)) * basal
    # Subtle organic bony boss rugosity right at collar (`t < 0.16`)
    collar = np.clip((0.18 - t) / 0.14, 0.0, 1.0)
    rug = np.sin(ang * 13.0) * np.cos(t * 75.0) * collar

    amp = (0.0042 * flutes + 0.0032 * rings + 0.0036 * rug) * sc
    disp[idx[near]] = nm[near] * amp[:, None]
    return disp


def sculpt_highpoly(cage_obj, landmarks, stage, subsurf_levels=3, include_tertiary=True, name="Triceratops_HP"):
    """Subdivide quad cage and sculpt 3 levels of heavy ceratopsian anatomy."""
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
    is_horn = np.isin(reg, (REGION_HORN, REGION_HORN_BASE))
    is_frill = np.isin(reg, (REGION_FRILL, REGION_FRILL_RIM))
    outer = (~is_oral & ~is_eye).astype(np.float64)
    body_only = (~is_oral & ~is_eye & ~is_horn & ~is_frill).astype(np.float64)
    head_m = (np.isin(reg, (REGION_HEAD, REGION_BEAK_UPPER)) & ~is_oral & ~is_eye).astype(np.float64)
    jaw_m = (np.isin(reg, (REGION_JAW, REGION_BEAK_LOWER)) & ~is_oral).astype(np.float64)
    frill_m = is_frill.astype(np.float64)

    # Protect saddle contact seat around `y = 0` so saddle sits cleanly!
    saddle_guard = 1.0 - 0.88 * np.exp(-((y - 0.0) / (0.28 * sc)) ** 2) * np.clip((z - bones["spine_01"][1].z) / (0.16 * sc), 0.0, 1.0)
    m_gain = (0.86, 1.00, 1.16)[stage]

    disp = np.zeros_like(pts)

    # =========================================================================
    # PASS 1 — CRANIAL OSTEOLOGY (Brow Bosses, Frill Vascularity, Horn Flutes!)
    # =========================================================================
    for side in (1.0, -1.0):
        # Massive supraorbital bony brow boss crowning the orbit & horn base!
        f_brow = _gauss3(pts, hpt(0.36, 0.36, side * hwidth * 0.44), (0.065 * sc, 0.11 * sc, 0.065 * sc)) * head_m
        disp += nrm * (0.016 * sc * m_gain * f_brow)[:, None]

        # Heavy jugal/zygomatic cheek ridge connecting brow to epijugal horn
        w_jug, _ = _capsule(pts, hpt(0.36, -0.02, side * hwidth * 0.56), hpt(0.20, -0.22, side * hwidth * 0.64), 0.055 * sc)
        disp += nrm * (0.018 * sc * m_gain * w_jug * head_m)[:, None]

        # Recessed lateral snout hollow ahead of cheek & behind nasal ridge
        f_sn = _gauss3(pts, hpt(0.56, -0.02, side * hwidth * 0.42), (0.055 * sc, 0.11 * sc, 0.065 * sc)) * head_m
        disp[:, 0] -= side * 0.011 * sc * f_sn

        # Strong herbivore jaw chewing muscle (adductor/buccinator) & crisp lower jaw rim
        f_ch = _gauss3(pts, hpt(0.30, -0.32, side * hwidth * 0.52), (0.068 * sc, 0.12 * sc, 0.085 * sc)) * (head_m + 0.8 * jaw_m)
        disp[:, 0] += side * 0.016 * sc * m_gain * f_ch
        w_j, _ = _capsule(pts, hpt(0.24, -0.62, side * hwidth * 0.42), hpt(0.84, -0.44, side * hwidth * 0.24), 0.042 * sc)
        disp += nrm * (0.0095 * sc * m_gain * w_j * jaw_m)[:, None]

    # Sharp hooked parrot-beak dorsal rostral keel
    w_rostr, _ = _capsule(pts, hpt(0.86, 0.28, 0.0), hpt(1.06, -0.10, 0.0), 0.036 * sc)
    disp += nrm * (0.009 * sc * w_rostr * head_m)[:, None]

    # Sculpted 3D frill parietal crest, shallow bilateral fenestra depressions & radiating vascular grooves!
    fc = np.asarray(landmarks["frill_center"], dtype=np.float64)
    fa = np.asarray(landmarks["frill_axis"], dtype=np.float64)
    fn = np.asarray(landmarks["frill_normal"], dtype=np.float64)
    flen = landmarks["frill_len"]
    fhw = landmarks["frill_hw"]
    if frill_m.any():
        rel_f = pts - (fc - fa * (flen * 0.48))
        u_al = rel_f @ fa
        u_lat = pts[:, 0]
        u_nrm = rel_f @ fn
        f_ang = np.arctan2(u_lat, np.maximum(u_al, 0.05 * sc))
        f_rad = np.hypot(u_lat / max(fhw, 0.2), u_al / max(flen, 0.2))
        front_face = np.clip(nrm @ fn, 0.0, 1.0)
        # Subtle bilateral parietal depressions (museum-accurate Triceratops skull relief!)
        for side in (1.0, -1.0):
            f_dep = np.exp(-(((u_lat - side * fhw * 0.42) / (fhw * 0.28)) ** 2 + ((u_al - flen * 0.56) / (flen * 0.28)) ** 2))
            disp -= fn[None, :] * (0.015 * sc * f_dep * front_face * frill_m)[:, None]
        # Radiating vascular blood-vessel grooves fanning across the anterior frill bone!
        vasc = np.sin(f_ang * 14.0 + 0.6 * np.sin(f_rad * 12.0)) * np.clip(f_rad, 0.0, 1.0) * np.clip((1.05 - f_rad) * 4.0, 0.0, 1.0)
        disp += nrm * (0.0042 * sc * vasc * front_face * frill_m)[:, None]

    # Longitudinal keratin flutes & basal growth rings on all 3 horns!
    worn = landmarks["spec"].get("worn", 0.0)
    disp += _sculpt_horn_flutes(pts, nrm, landmarks["brow_l_stations"], is_horn, sc, worn=worn)
    disp += _sculpt_horn_flutes(pts, nrm, landmarks["brow_r_stations"], is_horn, sc, worn=worn)
    disp += _sculpt_horn_flutes(pts, nrm, landmarks["nasal_stations"], is_horn, sc, worn=worn)

    # Battle-worn healed nick near tip of left brow horn on `alpha`!
    if stage == 2 and len(landmarks["brow_l_stations"]) >= 6:
        nick_pt = np.asarray(landmarks["brow_l_stations"][-2][0]) + up * (0.015 * sc)
        f_nick = _gauss3(pts, nick_pt, (0.022 * sc, 0.028 * sc, 0.022 * sc)) * is_horn
        disp -= nrm * (0.011 * sc * f_nick)[:, None]

    # =========================================================================
    # PASS 2 — HEAVY CERATOPSIAN MYOLOGY (Shoulders, Ribcage, Pelvis, Limbs!)
    # =========================================================================
    hip = np.asarray(bones["pelvis"][0])
    sh = np.asarray(bones["spine_02"][1])
    n1 = np.asarray(bones["neck_01"][1])
    tail2 = np.asarray(bones["tail_02"][0])
    tail5 = np.asarray(bones["tail_05"][1])

    for side in (1.0, -1.0):
        suf = "l" if side > 0 else "r"
        thigh_h, thigh_t = np.asarray(bones[f"thigh_{suf}"][0]), np.asarray(bones[f"thigh_{suf}"][1])
        shin_t = np.asarray(bones[f"shin_{suf}"][1])
        uarm_h, uarm_t = np.asarray(bones[f"upperarm_{suf}"][0]), np.asarray(bones[f"upperarm_{suf}"][1])
        farm_t = np.asarray(bones[f"forearm_{suf}"][1])

        # Massive cervical/nuchal muscles bracing the skull & frill
        w_nuch, _ = _capsule(pts, n1 + np.array((side * 0.14 * sc, -0.05 * sc, 0.06 * sc)),
                             sh + np.array((side * 0.22 * sc, 0.12 * sc, 0.14 * sc)), 0.13 * sc)
        disp += nrm * (0.024 * sc * m_gain * w_nuch * body_only * saddle_guard)[:, None]

        # Huge ceratopsian scapula blade ridge + bulging deltoid & massive triceps!
        w_scap, _ = _capsule(pts, sh + np.array((side * 0.26 * sc, 0.22 * sc, 0.16 * sc)),
                             uarm_h + np.array((side * 0.08 * sc, 0.0, 0.10 * sc)), 0.14 * sc)
        disp += nrm * (0.028 * sc * m_gain * w_scap * body_only * saddle_guard)[:, None]
        f_delt = _gauss3(pts, uarm_h + np.array((side * 0.08 * sc, -0.04 * sc, 0.02 * sc)), (0.11 * sc, 0.14 * sc, 0.13 * sc)) * body_only
        disp += nrm * (0.024 * sc * m_gain * f_delt)[:, None]
        w_tri, _ = _capsule(pts, uarm_h + np.array((side * 0.06 * sc, 0.08 * sc, -0.04 * sc)),
                            uarm_t + np.array((side * 0.04 * sc, 0.06 * sc, 0.03 * sc)), 0.085 * sc)
        disp += nrm * (0.020 * sc * m_gain * w_tri * body_only)[:, None]
        # Prominent olecranon elbow knob + powerful forearm extensors
        f_elb = _gauss3(pts, uarm_t + np.array((side * 0.02 * sc, 0.08 * sc, 0.02 * sc)), (0.065 * sc, 0.065 * sc, 0.065 * sc)) * body_only
        disp += nrm * (0.014 * sc * f_elb)[:, None]
        w_fext, _ = _capsule(pts, uarm_t + np.array((side * 0.03 * sc, -0.04 * sc, -0.04 * sc)),
                             uarm_t * 0.4 + farm_t * 0.6 + np.array((side * 0.02 * sc, -0.02 * sc, 0.0)), 0.065 * sc)
        disp += nrm * (0.012 * sc * m_gain * w_fext * body_only)[:, None]

        # Heavy deep thoracic ribcage arcs (subtle under thick hide, never over saddle!)
        for k in range(5):
            ry = sh[1] + (hip[1] - sh[1]) * (0.30 + 0.10 * k)
            w_rib, _ = _capsule(pts, (side * 0.36 * sc, ry + 0.03 * sc, sh[2] + 0.04 * sc),
                                (side * 0.35 * sc, ry - 0.04 * sc, sh[2] - 0.34 * sc), 0.055 * sc)
            disp += nrm * (0.0085 * sc * m_gain * w_rib * body_only * saddle_guard)[:, None]

        # Broad muscular iliac crest & heavy gluteal/caudofemoralis hip-to-tail mass!
        w_ilium, _ = _capsule(pts, hip + np.array((side * 0.24 * sc, -0.18 * sc, 0.14 * sc)),
                              hip + np.array((side * 0.25 * sc, 0.22 * sc, 0.10 * sc)), 0.12 * sc)
        disp += nrm * (0.022 * sc * m_gain * w_ilium * body_only * saddle_guard)[:, None]
        w_caudo, _ = _capsule(pts, tail2 + np.array((side * 0.15 * sc, 0.16 * sc, -0.10 * sc)),
                              thigh_h + np.array((side * 0.08 * sc, 0.12 * sc, -0.14 * sc)), 0.18 * sc)
        disp += nrm * (0.028 * sc * m_gain * w_caudo * body_only)[:, None]

        # Heavy hindlimb myology: quadriceps, hamstring groove, patella, gastrocnemius, Achilles!
        w_quad, _ = _capsule(pts, thigh_h + np.array((side * 0.04 * sc, -0.08 * sc, -0.04 * sc)),
                             thigh_t + np.array((side * 0.03 * sc, -0.07 * sc, 0.04 * sc)), 0.13 * sc)
        disp += nrm * (0.026 * sc * m_gain * w_quad * body_only)[:, None]
        w_sept, _ = _capsule(pts, thigh_h + np.array((side * 0.15 * sc, 0.04 * sc, -0.08 * sc)),
                             thigh_t + np.array((side * 0.11 * sc, 0.02 * sc, 0.06 * sc)), 0.055 * sc)
        disp -= nrm * (0.015 * sc * m_gain * w_sept * body_only)[:, None]
        f_pat = _gauss3(pts, thigh_t + np.array((side * 0.01 * sc, -0.075 * sc, 0.01 * sc)), (0.060 * sc, 0.056 * sc, 0.064 * sc)) * body_only
        disp += nrm * (0.012 * sc * f_pat)[:, None]
        w_calf, _ = _capsule(pts, thigh_t + np.array((side * 0.01 * sc, 0.08 * sc, -0.06 * sc)),
                             thigh_t * 0.45 + shin_t * 0.55 + np.array((0.0, 0.06 * sc, 0.0)), 0.090 * sc)
        disp += nrm * (0.020 * sc * m_gain * w_calf * body_only)[:, None]
        # Lateral tail myoseptum groove
        w_tmyo, _ = _capsule(pts, tail2 + np.array((side * 0.18 * sc, 0.05 * sc, -0.05 * sc)),
                             tail5 + np.array((side * 0.05 * sc, 0.0, -0.02 * sc)), 0.055 * sc)
        disp -= nrm * (0.009 * sc * w_tmyo * body_only)[:, None]

    # =========================================================================
    # PASS 3 — TERTIARY MICRO-SCULPT (Ceratopsian Rosette Bosses & Heavy Folds!)
    # =========================================================================
    if include_tertiary:
        # 3a. Iconic *Triceratops* fossil-accurate polygonal rosette tubercle bosses + nape/shoulder shingle armor!
        boss_zone = (
            body_only
            * saddle_guard
            * np.clip((z - (bones["thigh_l"][1].z + 0.04 * sc)) / (0.22 * sc), 0.0, 1.0)
            * np.clip((y - (sb[1] + 0.16 * sc)) / (0.20 * sc), 0.0, 1.0)
            * np.clip((tail5[1] - y) / (0.30 * sc), 0.0, 1.0)
            * np.clip(nrm[:, 2] + 0.62, 0.0, 1.0)
        )
        # Sculpted polygonal ceratopsian feature bosses (~10-13 cm spacing) with crisp basal dermal collar!
        gx = ax * (9.2 / sc) + 0.36 * np.sin(y * (6.2 / sc))
        gy = y * (8.4 / sc) + 0.42 * np.cos(z * (7.1 / sc))
        gz = z * (8.8 / sc) + 0.30 * np.sin(ax * (8.0 / sc))
        cell_raw = np.sin(gx * pi) * np.sin(gy * pi) * np.cos(gz * pi)
        boss_peak = np.maximum(0.0, cell_raw) ** 2.1
        boss_collar = np.exp(-((cell_raw - 0.12) / 0.14) ** 2) * 0.25
        boss_h = (0.0085 if stage == 0 else (0.0118 if stage == 1 else 0.0148)) * sc
        disp += nrm * (boss_h * (boss_peak - boss_collar) * boss_zone)[:, None]

        # Raptor-inspired overlapping paravertebral armor shingle rows flanking the spine & proximal tail!
        dors_band = (
            body_only
            * saddle_guard
            * np.clip((y - (n1[1] + 0.05 * sc)) / (0.14 * sc), 0.0, 1.0)
            * np.clip((tail5[1] - y) / (0.24 * sc), 0.0, 1.0)
            * np.clip(nrm[:, 2] + 0.25, 0.0, 1.0)
            * np.clip((z - (hip[2] - 0.08 * sc)) / (0.18 * sc), 0.0, 1.0)
        )
        sh_rel = np.zeros(n, dtype=np.float64)
        for rank in range(4):
            sx_r = (0.045 + rank * 0.055) * sc
            ph = ((8.5 / sc) * (y - 0.24 * (z - hip[2])) + rank * 0.47 + 0.14 * np.sin(y * (15.0 / sc))) % 1.0
            rw = 0.040 * sc * (1.12 - 0.70 * ph)
            stripe = np.clip(1.0 - ((ax - sx_r) / rw) ** 2, 0.0, 1.0)
            plate = (ph ** 0.80) * np.clip((1.0 - ph) / 0.20, 0.0, 1.0)
            sh_rel = np.maximum(sh_rel, (0.0095 - rank * 0.0014) * sc * stripe * plate * dors_band)
        disp += nrm * sh_rel[:, None]

        # 3b. Heavy rhinoceros-like ceratopsian dermal folds behind frill/neck, shoulders, elbows, groin & knees!
        neck_mid = 0.5 * (n1 + sh)
        neck_f = body_only * np.exp(-((y - neck_mid[1]) / (0.26 * sc)) ** 2) * np.exp(-((z - neck_mid[2]) / (0.36 * sc)) ** 2)
        disp += nrm * (0.0110 * sc * np.sin((y * 0.90 + z * 0.35) * (62.0 / sc)) * neck_f)[:, None]

        for side in (1.0, -1.0):
            suf = "l" if side > 0 else "r"
            th_h = np.asarray(bones[f"thigh_{suf}"][0])
            ua_h = np.asarray(bones[f"upperarm_{suf}"][0])
            el_h = np.asarray(bones[f"forearm_{suf}"][0])
            f_sh = _gauss3(pts, ua_h + np.array((side * 0.02 * sc, 0.12 * sc, -0.04 * sc)), (0.15 * sc, 0.17 * sc, 0.19 * sc)) * body_only
            disp += nrm * (0.0095 * sc * np.sin((y + z * 0.55) * (72.0 / sc)) * f_sh)[:, None]
            f_gr = _gauss3(pts, th_h + np.array((0.0, -0.16 * sc, -0.18 * sc)), (0.16 * sc, 0.17 * sc, 0.17 * sc)) * body_only
            disp += nrm * (0.0088 * sc * np.sin((y - z * 0.70) * (76.0 / sc)) * f_gr)[:, None]
            f_el = _gauss3(pts, el_h, (0.11 * sc, 0.11 * sc, 0.11 * sc)) * body_only
            disp += nrm * (0.0056 * sc * np.sin(z * (115.0 / sc)) * f_el)[:, None]

        # 3c. Subtle elephantine ankle/wrist folds on lower feet (avoiding banded stripes!)
        is_foot = np.isin(reg, (REGION_HIND_FOOT_L, REGION_HIND_FOOT_R, REGION_FORE_FOOT_L, REGION_FORE_FOOT_R)).astype(np.float64)
        disp += nrm * (0.0014 * sc * np.sin((z * 95.0 + ax * 40.0) / sc) * is_foot)[:, None]

        # 3d. Battle-hardened scars on `alpha` frill & flank (maturity story!)
        if stage == 2:
            w_fsc, _ = _capsule(pts, fc + np.array((fhw * 0.30, 0.0, 0.06 * sc)), fc + np.array((fhw * 0.56, 0.0, -0.08 * sc)), 0.014 * sc)
            disp -= nrm * (0.0055 * sc * w_fsc * frill_m)[:, None]
            for dy_s in (-0.03, 0.0, 0.03):
                w_bsc, _ = _capsule(pts, (0.44 * sc, 0.18 * sc + dy_s * sc, hip[2] - 0.10 * sc),
                                    (0.45 * sc, 0.34 * sc + dy_s * sc, hip[2] - 0.28 * sc), 0.013 * sc)
                disp -= nrm * (0.0052 * sc * w_bsc * body_only)[:, None]

    pts_new = pts + disp
    min_z = float(pts_new[:, 2].min())
    pts_new[:, 2] -= min_z
    mesh.vertices.foreach_set("co", pts_new.ravel())
    mesh.update()
    return hp_obj, min_z
