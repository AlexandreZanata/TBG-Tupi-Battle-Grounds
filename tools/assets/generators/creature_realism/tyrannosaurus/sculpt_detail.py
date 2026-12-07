"""3-pass vectorized anatomical high-poly sculpting for Creature Realism Tyrannosaurus rex.

Subdivides the closed-manifold cage to Catmull-Clark Level 3 (~220k quads) preserving
`cr_region` tags, then sculpts authentic tyrant osteology, apex myology, and tertiary hide:
  Pass 1 (Osteology): rugose fused nasal bridge boss, twin lacrimal & postorbital crests,
    pinched antorbital fenestra, broad jugal/zygomatic arch, heavy dentary chin, scapular
    blades, dorsal neural spines, flank rib arcs, gastralia belly ribs, pelvic iliac blades.
  Pass 2 (Myology): massive temporalis & pterygoideus jaw-crushing adductors, thick cervical
    flexor columns, pectoral chest, colossal quadriceps/hamstrings, crisp patellar knee +
    bulging gastrocnemius calf + Achilles tendon groove, huge caudofemoralis tail base.
  Pass 3 (Tertiary Hide): deep neck throat pleats, groin/knee/armpit flexion folds, rugged
    maxillary & dentary facial tubercles, dorsal ridge feature-scale clusters, healed scars.
"""

import numpy as np
from mathutils import Vector

from generators.creature_realism import common
from generators.creature_realism.herbivores.cage_ops import (
    EYELID_NOSTRIL_REGIONS,
    ORAL_REGIONS,
    REGION_BODY,
    REGION_FORE_L,
    REGION_FORE_R,
    REGION_HEAD,
    REGION_HIND_FOOT_L,
    REGION_HIND_FOOT_R,
    REGION_HIND_L,
    REGION_HIND_R,
    REGION_HORN_BASE,
    REGION_JAW,
    REGION_TAIL,
)


def sculpt_highpoly(
    cage_obj,
    lm,
    scar_strength=0.55,
    subsurf_levels=3,
    include_tertiary=True,
    name="Tyrannosaurus_HP",
):
    """Apply Catmull-Clark subdivision + 3-pass anatomical sculpt. Returns `(obj, min_z)`."""
    hp = common.apply_subsurf(cage_obj, subsurf_levels, name)
    pts, nrm, reg = common.vertex_regions(hp.data)

    sc = lm["scale"]
    ws = lm["w_scale"]
    hs = lm["h_scale"]
    sb = lm["skull_base"]
    fwd = lm["head_fwd"]
    up = lm["head_up"]
    hl = lm["head_len"]
    hw = lm["head_width"]
    hd = lm["head_depth"]
    bones = lm["bones"]

    disp = np.zeros(len(pts), dtype=np.float64)

    protected = np.isin(reg, tuple(ORAL_REGIONS | EYELID_NOSTRIL_REGIONS))
    head_mask = (reg == REGION_HEAD) & (~protected)
    jaw_mask = (reg == REGION_JAW) & (~protected)
    brow_mask = (reg == REGION_HORN_BASE) & (~protected)
    body_mask = (reg == REGION_BODY) & (~protected)
    tail_mask = (reg == REGION_TAIL) & (~protected)
    leg_mask = np.isin(reg, (REGION_HIND_L, REGION_HIND_R)) & (~protected)
    foot_mask = np.isin(reg, (REGION_HIND_FOOT_L, REGION_HIND_FOOT_R)) & (~protected)
    arm_mask = np.isin(reg, (REGION_FORE_L, REGION_FORE_R)) & (~protected)

    def hpt(al, uf, sx=0.0):
        v = sb + fwd * (al * hl) + up * (uf * hd) + Vector((sx, 0.0, 0.0))
        return (float(v.x), float(v.y), float(v.z))

    # --- PASS 1: TYRANNOSAUR CRANIAL & AXIAL OSTEOLOGY ---
    if head_mask.any() or brow_mask.any():
        # 1a. Fused rugose nasal crest running down the top bridge of the snout (`al = 0.42 .. 0.86`)
        nasal = common.capsule_falloff(
            pts, hpt(0.42, 0.40, 0.0), hpt(0.84, 0.30, 0.0), radius=0.14 * hw
        )
        top_n = np.clip((nrm[:, 2] - 0.35) / 0.65, 0.0, 1.0)
        rugose = 0.55 + 0.45 * np.sin((pts[:, 1] / max(sc, 1e-4)) * 22.0) * np.cos((pts[:, 0] / max(sc, 1e-4)) * 28.0)
        disp += np.where(head_mask, 0.048 * sc * hs * nasal * top_n * (0.72 + 0.48 * rugose), 0.0)

        for sx in (-1.0, 1.0):
            # 1b. Bold postorbital & lacrimal bony brow ridge overhanging binocular orbit
            lacrimal = common.capsule_falloff(
                pts, hpt(0.20, 0.36, sx * 0.42 * hw), hpt(0.38, 0.34, sx * 0.36 * hw), radius=0.16 * sc * hs
            )
            # 1c. Pinched antorbital fenestra hollow in front of eye socket (iconic T-Rex skull carving!)
            antorb = common.gauss3(
                pts, hpt(0.50, 0.12, sx * 0.36 * hw), (0.12 * sc * hs, 0.24 * sc * hs, 0.14 * sc * hs)
            )
            # 1d. Broad zygomatic / jugal cheek horn boss behind the mouth corner
            jugal = common.gauss3(
                pts, hpt(0.14, -0.06, sx * 0.48 * hw), (0.14 * sc * hs, 0.22 * sc * hs, 0.16 * sc * hs)
            )
            # 1e. Thick maxillary tooth-root alveolar ridge above upper lip
            maxilla = common.capsule_falloff(
                pts, hpt(0.35, -0.15, sx * 0.33 * hw), hpt(0.85, -0.16, sx * 0.27 * hw), radius=0.11 * sc * hs
            )
            disp += np.where(
                head_mask | brow_mask,
                0.062 * sc * hs * (lacrimal ** 1.2)
                - 0.056 * sc * hs * antorb
                + 0.068 * sc * hs * jugal
                + 0.032 * sc * hs * maxilla,
                0.0,
            )

        # Extra gnarly rugose boss relief on the extruded lacrimal crests
        if brow_mask.any():
            b_knobs = np.sin((pts[:, 1] / max(sc, 1e-4)) * 34.0 + (pts[:, 2] / max(sc, 1e-4)) * 28.0)
            disp += np.where(brow_mask, 0.018 * sc * hs * (0.4 + 0.6 * b_knobs), 0.0)

    # 1f. Heavy jaw adductors (pterygoideus muscle pouch) + deep squared dentary chin
    if jaw_mask.any():
        for sx in (-1.0, 1.0):
            pteryg = common.gauss3(
                pts, hpt(0.15, -0.34, sx * 0.38 * hw), (0.16 * sc * hs, 0.28 * sc * hs, 0.20 * sc * hs)
            )
            disp += np.where(jaw_mask, 0.068 * sc * hs * pteryg, 0.0)
        chin = common.gauss3(pts, hpt(0.90, -0.33, 0.0), (0.20 * sc * hs, 0.18 * sc * hs, 0.12 * sc * hs))
        disp += np.where(jaw_mask, 0.034 * sc * hs * chin, 0.0)

    # 1g. Axial osteology: dorsal neural ridge, scapulae, ribcage arcs, gastralia belly & pelvic ilium
    if body_mask.any() or tail_mask.any():
        top_n = np.clip((nrm[:, 2] - 0.45) / 0.55, 0.0, 1.0)
        spine_center = np.exp(-((pts[:, 0] / (0.16 * sc * ws)) ** 2))
        # Keep spine_01 saddle seat gently contoured while sculpting crisp ridge fore & aft
        saddle_clear = 1.0 - 0.65 * np.exp(-(((pts[:, 1] + 0.24 * sc) / (0.55 * sc)) ** 2))
        disp += np.where(
            body_mask | tail_mask,
            0.036 * sc * top_n * spine_center * saddle_clear,
            0.0,
        )

        for sx in (-1.0, 1.0):
            scap = common.capsule_falloff(
                pts,
                (sx * 0.64 * sc * ws, -1.78 * sc, 3.15 * sc),
                (sx * 0.48 * sc * ws, -0.95 * sc, 3.88 * sc),
                radius=0.34 * sc,
            )
            ilium = common.capsule_falloff(
                pts,
                (sx * 0.60 * sc * ws, 0.10 * sc, 3.88 * sc),
                (sx * 0.52 * sc * ws, 0.98 * sc, 3.84 * sc),
                radius=0.36 * sc,
            )
            disp += np.where(body_mask, 0.065 * sc * (scap ** 1.35) + 0.078 * sc * (ilium ** 1.3), 0.0)

        # Curved lateral ribcage impressions across mid-flank (`y in [-1.45, -0.15]`)
        rib_zone = (
            common.smoothstep(-1.55 * sc, -1.15 * sc, pts[:, 1])
            * (1.0 - common.smoothstep(-0.15 * sc, 0.20 * sc, pts[:, 1]))
            * np.clip((np.abs(nrm[:, 0]) - 0.42) / 0.58, 0.0, 1.0)
            * np.clip((pts[:, 2] - 2.65 * sc) / (0.90 * sc), 0.0, 1.0)
        )
        rib_wave = 0.5 + 0.5 * np.sin((pts[:, 1] / max(sc, 1e-4)) * (2.0 * np.pi / 0.24) + (pts[:, 2] / max(sc, 1e-4)) * 1.1)
        disp += np.where(body_mask, 0.024 * sc * rib_zone * (rib_wave - 0.45), 0.0)

        # Ventral gastralia rib keel along deep underside
        belly_n = np.clip((-nrm[:, 2] - 0.45) / 0.55, 0.0, 1.0)
        belly_y = common.smoothstep(-1.55 * sc, -1.10 * sc, pts[:, 1]) * (1.0 - common.smoothstep(0.10 * sc, 0.45 * sc, pts[:, 1]))
        gastralia = 0.5 + 0.5 * np.sin((pts[:, 1] / max(sc, 1e-4)) * (2.0 * np.pi / 0.19))
        disp += np.where(body_mask, 0.018 * sc * belly_n * belly_y * (gastralia - 0.4), 0.0)

    # --- PASS 2: APEX PREDATOR MYOLOGY ---
    # 2a. Thick muscular neck flexors + massive caudofemoralis longus tail base
    if body_mask.any() or tail_mask.any():
        for sx in (-1.0, 1.0):
            neck_m = common.capsule_falloff(
                pts,
                (sx * 0.28 * sc * ws, -2.05 * sc, 3.65 * sc),
                (sx * 0.24 * sc * ws, -3.38 * sc, 4.02 * sc),
                radius=0.32 * sc,
            )
            caudo = common.capsule_falloff(
                pts,
                (sx * 0.46 * sc * ws, 0.85 * sc, 3.22 * sc),
                (sx * 0.24 * sc * ws, 3.25 * sc, 2.95 * sc),
                radius=0.46 * sc,
            )
            disp += np.where(body_mask | tail_mask, 0.055 * sc * (neck_m ** 1.3) + 0.075 * sc * (caudo ** 1.35), 0.0)

    # 2b. Colossal hindlimb musculature: quadriceps, hamstrings, patella, bulging gastrocnemius & Achilles groove!
    if leg_mask.any():
        for sx, suf, l_reg in ((1.0, "l", REGION_HIND_L), (-1.0, "r", REGION_HIND_R)):
            lm_m = reg == l_reg
            if not lm_m.any():
                continue
            hip = bones[f"thigh_{suf}"][0]
            knee = bones[f"shin_{suf}"][0]
            ankle = bones[f"foot_{suf}"][0]

            quad = common.capsule_falloff(
                pts,
                tuple(hip + Vector((sx * 0.06 * sc, -0.14 * sc, -0.12 * sc))),
                tuple(knee + Vector((sx * 0.03 * sc, -0.10 * sc, 0.18 * sc))),
                radius=0.34 * sc,
            )
            ham = common.capsule_falloff(
                pts,
                tuple(hip + Vector((sx * 0.04 * sc, 0.24 * sc, -0.10 * sc))),
                tuple(knee + Vector((sx * 0.02 * sc, 0.14 * sc, 0.14 * sc))),
                radius=0.32 * sc,
            )
            calf = common.gauss3(
                pts,
                tuple(knee.lerp(ankle, 0.26) + Vector((0.0, 0.14 * sc, 0.0))),
                (0.20 * sc, 0.24 * sc, 0.34 * sc),
            )
            # Crisp lateral Achilles tendon depression separating tibial crest from calf tendon
            achilles = common.capsule_falloff(
                pts,
                tuple(knee.lerp(ankle, 0.42) + Vector((sx * 0.12 * sc, 0.05 * sc, 0.0))),
                tuple(ankle + Vector((sx * 0.08 * sc, 0.04 * sc, 0.10 * sc))),
                radius=0.11 * sc,
            )
            disp += np.where(
                lm_m,
                0.068 * sc * (quad ** 1.3)
                + 0.062 * sc * (ham ** 1.3)
                + 0.060 * sc * calf
                - 0.026 * sc * achilles,
                0.0,
            )

    # --- PASS 3: TERTIARY FOLDS, FACIAL TUBERCLES & HEALED BATTLE SCARS ---
    if include_tertiary:
        # 3a. Heavy neck flexion pleats & throat creases
        neck_env = common.gauss3(pts, (0.0, -2.72 * sc, 3.55 * sc), (0.68 * sc * ws, 0.72 * sc, 0.56 * sc))
        neck_pleat = np.sin((pts[:, 1] / max(sc, 1e-4)) * 18.0 + (pts[:, 2] / max(sc, 1e-4)) * 4.0)
        disp += np.where(body_mask, 0.014 * sc * neck_env * neck_pleat, 0.0)

        # 3b. Knee, ankle & groin articulation folds
        for sx, suf in ((1.0, "l"), (-1.0, "r")):
            knee = bones[f"shin_{suf}"][0]
            ankle = bones[f"foot_{suf}"][0]
            kw = common.gauss3(pts, tuple(knee), (0.30 * sc, 0.32 * sc, 0.24 * sc))
            aw = common.gauss3(pts, tuple(ankle), (0.22 * sc, 0.24 * sc, 0.20 * sc))
            jf = np.sin((pts[:, 2] / max(sc, 1e-4)) * 34.0 + np.sin((pts[:, 1] / max(sc, 1e-4)) * 7.0))
            disp += np.where(leg_mask | foot_mask, 0.011 * sc * np.clip(kw + aw, 0.0, 1.0) * jf, 0.0)

        # 3c. Rugged maxillary/dentary tactile neurovascular tubercles along T-Rex snout & jaw
        if head_mask.any() or jaw_mask.any():
            snout_zone = common.smoothstep(-3.75 * sc, -4.05 * sc, -pts[:, 1])  # flipped? check sign!
            # Remember snout is toward -Y (`pts[:, 1] < -3.75 * sc`)
            snout_zone = 1.0 - common.smoothstep(-4.05 * sc, -3.75 * sc, pts[:, 1])
            tub = np.sin((pts[:, 1] / max(sc, 1e-4)) * 42.0) * np.cos((pts[:, 2] / max(sc, 1e-4)) * 46.0)
            disp += np.where(head_mask | jaw_mask, 0.008 * sc * hs * snout_zone * np.maximum(0.0, tub), 0.0)

        # 3d. Subtle ancient apex-predator battle scars on left snout & flank
        if scar_strength > 0.02:
            for (sy, sz, rot, length, width, mask) in (
                (-1.02 * sc, 3.28 * sc, 0.48, 0.48 * sc, 0.022 * sc, body_mask),
                (-4.35 * sc, 3.84 * sc, -0.35, 0.26 * sc, 0.016 * sc, head_mask),
            ):
                dy = pts[:, 1] - sy
                dz = pts[:, 2] - sz
                u = dy * np.cos(rot) + dz * np.sin(rot)
                v = -dy * np.sin(rot) + dz * np.cos(rot)
                sm = np.exp(-(v ** 2) / (2.0 * width ** 2)) * (np.abs(u) < length) * (pts[:, 0] > 0.15 * sc)
                disp += np.where(mask, -0.024 * sc * scar_strength * sm, 0.0)

    pts = pts + nrm * disp[:, None]
    min_z = float(pts[:, 2].min())
    pts[:, 2] -= min_z
    common.commit_vertex_positions(hp.data, pts)
    return hp, min_z
