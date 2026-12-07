"""3-pass anatomical high-poly sculpting for Brontosaurus excelsus.

Runs Catmull-Clark Level 3 subdivision (~200k quads) preserving `cr_region` tags,
then applies skeletal osteology (bifid cervical channel, scapulae, iliac crests,
rib arcs), diplodocid myology (muscular neck keel, pectoral sling, caudofemoralis,
gluteals), and tertiary hide wrinkles, joint folds and osteoderm pebbles.
"""

import numpy as np

from .. import common
from . import anatomy


def sculpt_highpoly(
    cage_obj,
    landmarks,
    recipe,
    subsurf_levels=3,
    include_tertiary=True,
    name="Brontosaurus_HP",
):
    """Subdivide cage cleanly and apply anatomical 3-pass vectorized sculpt. Returns `(obj, min_z)`."""
    hp = common.apply_subsurf(cage_obj, subsurf_levels, name)
    pts, nrm, reg = common.vertex_regions(hp.data)
    p = landmarks["params"]
    L, W, H, N = p["L"], p["W"], p["H"], p["N"]
    app = (recipe or {}).get("sections", {}).get("appearance", {})
    scar_strength = float(app.get("scar_strength", 0.35))
    age_wear = float(app.get("age_wear", 0.50))

    disp = np.zeros(len(pts), dtype=np.float64)

    neck_mask = reg == anatomy.REGION_NECK
    torso_mask = np.isin(
        reg, (anatomy.REGION_BODY, anatomy.REGION_BACK, anatomy.REGION_BELLY)
    )
    head_mask = reg == anatomy.REGION_HEAD
    tail_mask = reg == anatomy.REGION_TAIL
    fore_mask = np.isin(reg, (anatomy.REGION_FORE_L, anatomy.REGION_FORE_R))
    hind_mask = np.isin(reg, (anatomy.REGION_HIND_L, anatomy.REGION_HIND_R))
    foot_mask = np.isin(reg, (anatomy.REGION_FOOT_FORE, anatomy.REGION_FOOT_HIND))

    # --- PASS 1: CRANIAL & AXIAL OSTEOLOGY ---
    # 1a. Head: orbital cup recesses, supraorbital brow bosses, dorsal retracted nares
    if head_mask.any():
        for sx in (-1.0, 1.0):
            eye_p = landmarks["eye_l"] if sx > 0 else landmarks["eye_r"]
            cup = common.gauss3(
                pts,
                (eye_p.x, eye_p.y, eye_p.z),
                (0.09 * L * H, 0.11 * L * H, 0.08 * L * H),
            )
            brow = common.gauss3(
                pts,
                (
                    eye_p.x + sx * 0.02 * L * H,
                    eye_p.y - 0.02 * L * H,
                    eye_p.z + 0.085 * L * H,
                ),
                (0.08 * L * H, 0.14 * L * H, 0.055 * L * H),
            )
            nostril = common.gauss3(
                pts,
                (
                    sx * 0.065 * L * H,
                    landmarks["head_origin"].y - 0.56 * L * H,
                    landmarks["head_origin"].z - 0.06 * L * H,
                ),
                (0.045 * L * H, 0.10 * L * H, 0.04 * L * H),
            )
            disp += np.where(
                head_mask,
                -0.042 * L * H * cup + 0.036 * L * H * brow - 0.028 * L * H * nostril,
                0.0,
            )

    # 1b. Bifid cervical neural-spine double ridge + central nuchal ligament channel along neck top
    if neck_mask.any():
        y_n = (pts[:, 1] / L + 3.4) / max(N, 1e-4) - 3.4
        top_n = np.clip((nrm[:, 2] - 0.35) / 0.65, 0.0, 1.0)
        x_abs = np.abs(pts[:, 0]) / (0.45 * L * W)
        # Double parallel epaxial swellings flanking slight dorsal midline valley
        bifid = np.exp(-((x_abs - 0.34) ** 2) / 0.045) - 0.65 * np.exp(
            -(x_abs**2) / 0.025
        )
        cerv_len_fade = common.smoothstep(-10.6, -9.2, y_n) * (
            1.0 - common.smoothstep(-4.2, -3.2, y_n)
        )
        disp += np.where(neck_mask, 0.045 * L * top_n * bifid * cerv_len_fade, 0.0)

    # 1c. Torso osteology: scapular blades, pelvic iliac crests & subtle ribcage relief
    if torso_mask.any():
        for sx in (-1.0, 1.0):
            scap = common.capsule_falloff(
                pts,
                (sx * 1.18 * L * W, -2.35 * L, 3.65 * L),
                (sx * 0.92 * L * W, -1.15 * L, 4.95 * L),
                radius=0.55 * L,
            )
            ilium = common.capsule_falloff(
                pts,
                (sx * 1.12 * L * W, 1.75 * L, 4.82 * L),
                (sx * 0.95 * L * W, 3.05 * L, 4.95 * L),
                radius=0.52 * L,
            )
            disp += np.where(
                torso_mask, 0.095 * L * (scap**1.4) + 0.115 * L * (ilium**1.3), 0.0
            )

        # Gentle curved dorsal rib impressions along mid-flank (`y in [-1.5, 0.9]`, lateral normals)
        rib_zone = (
            common.smoothstep(-1.7 * L, -1.1 * L, pts[:, 1])
            * (1.0 - common.smoothstep(0.6 * L, 1.2 * L, pts[:, 1]))
            * np.clip((np.abs(nrm[:, 0]) - 0.45) / 0.55, 0.0, 1.0)
            * np.clip((pts[:, 2] - 2.9 * L) / (1.5 * L), 0.0, 1.0)
        )
        rib_wave = 0.5 + 0.5 * np.sin(
            (pts[:, 1] / L) * (2.0 * np.pi / 0.44) + (pts[:, 2] / L) * 0.7
        )
        disp += np.where(torso_mask, 0.032 * L * rib_zone * (rib_wave - 0.45), 0.0)

    # --- PASS 2: DIPLODOCID MYOLOGY ---
    # 2a. Ventral cervical muscle column (sternomastoid + longus colli keel) so neck feels massive, never hose-like
    if neck_mask.any():
        bot_n = np.clip((-nrm[:, 2] - 0.15) / 0.85, 0.0, 1.0)
        lat_n = np.clip(1.0 - np.abs(pts[:, 0]) / (0.38 * L * W), 0.0, 1.0)
        y_n = (pts[:, 1] / L + 3.4) / max(N, 1e-4) - 3.4
        base_mass = 1.0 - common.smoothstep(-8.8, -3.5, y_n)
        # Sculpt paired ventrolateral flexor ridges along underside + chest base bulge
        pect_sling = common.gauss3(
            pts, (0.0, -3.15 * L, 3.35 * L), (0.95 * L * W, 0.85 * L, 0.72 * L)
        )
        disp += np.where(
            neck_mask, 0.065 * L * bot_n * lat_n * (0.4 + 0.6 * (1.0 - base_mass)), 0.0
        )
        disp += np.where(torso_mask | neck_mask, 0.11 * L * pect_sling, 0.0)

    # 2b. Tail `caudofemoralis longus` muscular base bridging sacrum into proximal tail
    if tail_mask.any() or torso_mask.any():
        for sx in (-1.0, 1.0):
            caudo = common.capsule_falloff(
                pts,
                (sx * 0.55 * L * W, 2.55 * L, 3.85 * L),
                (sx * 0.28 * L * W, 6.45 * L, 3.60 * L),
                radius=0.72 * L,
            )
            disp += np.where(tail_mask | torso_mask, 0.095 * L * (caudo**1.4), 0.0)

    # 2c. Forelimb & Hindlimb major functional muscle groups
    for sx, f_reg, h_reg in (
        (1.0, anatomy.REGION_FORE_L, anatomy.REGION_HIND_L),
        (-1.0, anatomy.REGION_FORE_R, anatomy.REGION_HIND_R),
    ):
        fm = reg == f_reg
        if fm.any():
            fx = landmarks["fore_x"] * sx
            deltoid = common.gauss3(
                pts,
                (fx + sx * 0.14 * L * W, -2.20 * L, 3.10 * L),
                (0.32 * L, 0.36 * L, 0.48 * L),
            )
            triceps = common.gauss3(
                pts,
                (fx + sx * 0.06 * L * W, -1.82 * L, 2.55 * L),
                (0.28 * L, 0.30 * L, 0.45 * L),
            )
            disp += np.where(fm, 0.068 * L * deltoid + 0.055 * L * triceps, 0.0)

        hm = reg == h_reg
        if hm.any():
            hx = landmarks["hind_x"] * sx
            glute = common.gauss3(
                pts,
                (hx + sx * 0.16 * L * W, 2.60 * L, 3.75 * L),
                (0.38 * L, 0.50 * L, 0.55 * L),
            )
            quad = common.gauss3(
                pts, (hx, 1.90 * L, 2.95 * L), (0.34 * L, 0.34 * L, 0.52 * L)
            )
            calf = common.gauss3(
                pts, (hx, 2.48 * L, 1.85 * L), (0.30 * L, 0.32 * L, 0.45 * L)
            )
            disp += np.where(
                hm, 0.088 * L * glute + 0.070 * L * quad + 0.062 * L * calf, 0.0
            )

    # --- PASS 3: TERTIARY FOLDS, ARTICULATION WRINKLES, PEBBLE OSTEODERMS & AGE MARKS ---
    if include_tertiary:
        # 3a. Rhythmic neck flexion pleats along underside & lateral throat (deep elephantine folds!)
        if neck_mask.any():
            phase = pts[:, 1] * (2.0 * np.pi / (0.34 * L)) + pts[:, 2] * (1.35 / L)
            pleat = np.sin(phase) + 0.35 * np.sin(phase * 2.1 + 0.8)
            underside = np.clip((0.45 - nrm[:, 2]) / 0.90, 0.0, 1.0)
            disp += np.where(
                neck_mask,
                (0.016 + 0.012 * age_wear) * L * underside * np.tanh(1.9 * pleat),
                0.0,
            )

        # 3b. Heavy columnar elbow / wrist / knee / ankle skin cuffs & joint folds
        for sx in (-1.0, 1.0):
            fx = landmarks["fore_x"] * sx
            hx = landmarks["hind_x"] * sx
            elbow_w = common.gauss3(
                pts, (fx, -2.02 * L, 2.04 * L), (0.42 * L, 0.42 * L, 0.30 * L)
            )
            wrist_w = common.gauss3(
                pts, (fx, -2.18 * L, 0.62 * L), (0.42 * L, 0.42 * L, 0.24 * L)
            )
            knee_w = common.gauss3(
                pts, (hx, 2.10 * L, 2.35 * L), (0.46 * L, 0.46 * L, 0.32 * L)
            )
            ankle_w = common.gauss3(
                pts, (hx, 2.38 * L, 0.78 * L), (0.44 * L, 0.44 * L, 0.25 * L)
            )
            joint_env = np.clip(elbow_w + wrist_w + knee_w + ankle_w, 0.0, 1.3)
            j_fold = np.sin(pts[:, 2] * (2.0 * np.pi / (0.14 * L)))
            disp += np.where(
                fore_mask | hind_mask | foot_mask, 0.026 * L * joint_env * j_fold, 0.0
            )

        # 3c. Sagging belly gravity pleats + bold sculpted dorsal osteoderm bosses (clear of spine_02 saddle seat!)
        belly_mask = reg == anatomy.REGION_BELLY
        if belly_mask.any():
            b_fold = np.sin((pts[:, 1] / L) * 9.5 + np.sin(pts[:, 0] / L * 4.0) * 1.4)
            low_env = np.clip((3.2 * L - pts[:, 2]) / (1.05 * L), 0.0, 1.0)
            disp += np.where(belly_mask, 0.036 * L * low_env * b_fold, 0.0)

        dors_mask = (
            (reg == anatomy.REGION_BACK)
            | (neck_mask & (nrm[:, 2] > 0.52))
            | (tail_mask & (nrm[:, 2] > 0.52))
        )
        if dors_mask.any():
            # Keep saddle cradle around y=-0.35*L gently contoured while sculpting bold osteoderm rows fore & aft!
            saddle_clear = 1.0 - 0.72 * np.exp(-(((pts[:, 1] + 0.35 * L) / (0.85 * L)) ** 2))
            c1 = np.sin(pts[:, 0] * 14.0 / L) * np.cos(pts[:, 1] * 11.0 / L)
            c2 = np.cos((pts[:, 0] + pts[:, 1]) * 24.0 / L + pts[:, 2] * 14.0 / L)
            osteoderm = np.maximum(0.0, c1 * 0.65 + c2 * 0.35) ** 1.5
            disp += np.where(dors_mask, 0.034 * L * saddle_clear * osteoderm, 0.0)

        # 3d. Natural weathered hide scars on ancient colossal flank/shoulder
        if scar_strength > 0.02 and torso_mask.any():
            for sy, sz, rot, length in (
                (-1.1 * L, 3.9 * L, 0.35, 1.1 * L),
                (0.4 * L, 3.6 * L, -0.45, 0.9 * L),
            ):
                dx = pts[:, 1] - sy
                dz = pts[:, 2] - sz
                u = dx * np.cos(rot) + dz * np.sin(rot)
                v = -dx * np.sin(rot) + dz * np.cos(rot)
                scar_mask = np.exp(-(v**2) / (2.0 * (0.045 * L) ** 2)) * (
                    np.abs(u) < length
                )
                side_mask = pts[:, 0] > 0.7 * L
                disp += np.where(
                    torso_mask & side_mask, -0.028 * L * scar_strength * scar_mask, 0.0
                )

    pts = pts + nrm * disp[:, None]
    min_z = float(pts[:, 2].min())
    pts[:, 2] -= min_z
    common.commit_vertex_positions(hp.data, pts)
    return hp, min_z
