"""Anatomical blueprint & exact `ankylosaurus_tank_v1` rig alignment for Creature Realism Ankylosaurus (CR05).

Anchored strictly to `generators.ankylosaurus.skeleton` scaled to exact `length_m = 3.70 m`
so 100% of existing locomotion (`ankylosaurus/motion.py`), AoE tail-club sweep (`Attack`),
frontal horn shove (`AttackLow`), rider seating (`MountProfile::ANKYLOSAURUS`), and
`ankylosaurus_saddle` (`SADDLE_BARREL_HALF_WIDTH_M = 0.275 m`) remain exact.

Proportions follow authentic *Ankylosaurus magniventris* armored tank anatomy:
  - Broad, low triangular armored skull with fused caputegulae tiles, 4 swept corner horns,
    overhanging protective orbital hoods & broad curved keratin herbivore beak
  - Muscular short armored neck bearing twin raised cervical osteoderm half-rings
  - Wide domed living-fortress shoulder & pelvic carapaces framing a sleek contoured
    dorsal saddle cradle waist at `spine_01` (`half_width <= 0.268 m` so saddle fits flush!)
  - Four sturdy columnar pillar legs with broad 4-toed weight-bearing elephantine feet
  - Stiffened muscular handle tail terminating in a massive twin-lobed vascular bony tail club
"""

from mathutils import Vector

from generators.ankylosaurus.skeleton import LIMBS, MIDLINE, bones as raw_bones, landmarks as raw_landmarks

# Reference scale mapping `ankylosaurus/skeleton.py` half-size authoring space to exact 3.70 m length!
REF_SCALE = 1.90
DEFAULT_ANATOMY = {"length_m": 3.70}


def reference_frame(anatomy=None):
    """Build exact `ankylosaurus_tank_v1` bones and anatomical landmarks scaled to `length_m`."""
    anat = dict(DEFAULT_ANATOMY)
    if anatomy:
        anat.update(anatomy)
    target_len = float(anat.get("length_m", 3.70))
    scale = REF_SCALE * (target_len / 3.70)
    rb = raw_bones()
    rl = raw_landmarks()

    def xf(pt):
        v = Vector(pt)
        return Vector((v.x * scale, v.y * scale, v.z * scale))

    bones = {}
    for name, (h, t) in rb.items():
        if name == "root":
            bones[name] = (Vector((0.0, 0.0, 0.0)), Vector((0.0, 0.10, 0.0)))
        else:
            bones[name] = (xf(h), xf(t))

    # Rough baseline ground shift before exact sculpted floor alignment
    rough_floor = min(xf(rl["hind_toe_tip_l"]).z - 0.012 * scale, xf(rl["fore_toe_tip_l"]).z - 0.012 * scale)
    dz = Vector((0.0, 0.0, -rough_floor))

    def xfg(pt):
        return xf(pt) + dz

    bones = {
        k: (v[0] if k == "root" else v[0] + dz, v[1] if k == "root" else v[1] + dz)
        for k, v in bones.items()
    }
    pts = {k: xfg(v) for k, v in rl.items()}

    skull_base = pts["skull_base"]
    snout = pts["snout"]
    head_fwd = (snout - skull_base).normalized()
    head_up = Vector((0.0, 0.0, 1.0))
    head_up = (head_up - head_fwd * head_up.dot(head_fwd)).normalized()
    head_len = (snout - skull_base).length

    # Protective laterally recessed herbivore eyes set cleanly beneath overhanging bony brow hoods!
    eye_r = 0.0175 * scale
    eye_l = xfg((0.095, -0.635, 0.410))
    eye_r_pt = Vector((-eye_l.x, eye_l.y, eye_l.z))
    gaze_l = Vector((0.88, -0.46, 0.06)).normalized()
    gaze_r = Vector((-0.88, -0.46, 0.06)).normalized()

    # Four iconic Ankylosaurus corner skull horns (integrated directly into skull cage!)
    def _build_horn_stations(raw_pts, r0, r_fracs):
        wpts = [xfg(p) for p in raw_pts]
        out = []
        n = len(wpts)
        for i, (cp, rf) in enumerate(zip(wpts, r_fracs)):
            if i == 0:
                tang = (wpts[1] - wpts[0]).normalized()
            elif i == n - 1:
                tang = (wpts[-1] - wpts[-2]).normalized()
            else:
                tang = (wpts[i + 1] - wpts[i - 1]).normalized()
            out.append((cp, tang, r0 * rf * scale, i / max(n - 1, 1)))
        return out

    # Swept-back upper squamosal horns + flared lower quadratojugal cheek horns!
    squam_l = _build_horn_stations(
        ((0.094, -0.560, 0.448), (0.132, -0.520, 0.474), (0.168, -0.475, 0.494), (0.194, -0.435, 0.506)),
        r0=0.032, r_fracs=(1.0, 0.74, 0.46, 0.16),
    )
    squam_r = _build_horn_stations(
        ((-0.094, -0.560, 0.448), (-0.132, -0.520, 0.474), (-0.168, -0.475, 0.494), (-0.194, -0.435, 0.506)),
        r0=0.032, r_fracs=(1.0, 0.74, 0.46, 0.16),
    )
    jugal_l = _build_horn_stations(
        ((0.096, -0.562, 0.368), (0.132, -0.538, 0.354), (0.162, -0.506, 0.342), (0.180, -0.482, 0.334)),
        r0=0.025, r_fracs=(1.0, 0.72, 0.44, 0.16),
    )
    jugal_r = _build_horn_stations(
        ((-0.096, -0.562, 0.368), (-0.132, -0.538, 0.354), (-0.162, -0.506, 0.342), (-0.180, -0.482, 0.334)),
        r0=0.025, r_fracs=(1.0, 0.72, 0.44, 0.16),
    )

    mouth_corner = xfg((0.0, -0.560, 0.342))
    mouth_tip = xfg((0.0, -0.785, 0.334))

    return {
        "scale": scale,
        "target_len": target_len,
        "bones": bones,
        "pts": pts,
        "xf": xfg,
        "skull_base": skull_base,
        "snout": snout,
        "head_fwd": head_fwd,
        "head_up": head_up,
        "head_len": head_len,
        "head_width": 0.242 * scale,
        "head_depth": 0.168 * scale,
        "eye_center_l": eye_l,
        "eye_center_r": eye_r_pt,
        "eye_radius": eye_r,
        "gaze_l": gaze_l,
        "gaze_r": gaze_r,
        "horn_stations": (squam_l, squam_r, jugal_l, jugal_r),
        "squam_l": squam_l,
        "squam_r": squam_r,
        "jugal_l": jugal_l,
        "jugal_r": jugal_r,
        "mouth_corner": mouth_corner,
        "mouth_tip": mouth_tip,
        "club_neck_y": xfg((0.0, 0.885, 0.340)).y,
        "club_center": xfg((0.0, 1.005, 0.342)),
    }


def axial_stations(lm):
    """30 axial cross-sections from twin-lobed bony tail club (`+Y`) to armored occiput (`-Y`).

    Returns `(cy, cz, rx, rz_top, rz_bot, pitch_deg, shape_dict, region_tag)` where
    `region_tag` is `"club"`, `"tail"`, or `"body"`.
    Strictly preserves contoured saddle cradle waist at `y ~ -0.02` (`rx = 0.136 -> 0.258 m <= 0.275 m`)
    so `ankylosaurus_saddle` nests snugly between shoulder and pelvic shields with zero clipping!
    """
    sc = lm["scale"]

    def st(y, z, rx, rzt, rzb, pitch, tag="body", **shape):
        p = lm["xf"]((0.0, y, z))
        return (p.y, p.z, rx * sc, rzt * sc, rzb * sc, pitch, shape, tag)

    # Indices 0..5: MASSIVE TWIN-LOBED BONY TAIL CLUB (organically integrated into tail shaft!)
    stations = [
        st(1.125, 0.340, 0.056, 0.044, 0.040,  0.0, "club", dorsal_groove=0.14, flank_bulge=0.20, belly_flat=0.15),
        st(1.075, 0.342, 0.106, 0.072, 0.064,  0.0, "club", dorsal_groove=0.18, flank_bulge=0.28, upper_shelf=0.12, belly_flat=0.18),
        st(1.010, 0.344, 0.142, 0.086, 0.074,  0.0, "club", dorsal_groove=0.22, flank_bulge=0.32, upper_shelf=0.15, belly_flat=0.20),
        st(0.945, 0.342, 0.118, 0.074, 0.064,  0.0, "club", dorsal_groove=0.16, flank_bulge=0.22, belly_flat=0.16),
        st(0.892, 0.340, 0.062, 0.052, 0.048,  0.0, "tail", dorsal_groove=0.06, belly_flat=0.12),
        # Indices 5..9: Stiffened armored tail handle thickening into muscular tail root
        st(0.790, 0.352, 0.066, 0.060, 0.056, -2.0, "tail", dorsal_groove=0.08, upper_shelf=0.06, belly_flat=0.14),
        st(0.680, 0.370, 0.082, 0.074, 0.068, -4.0, "tail", dorsal_groove=0.10, upper_shelf=0.08, belly_flat=0.16),
        st(0.560, 0.398, 0.106, 0.094, 0.084, -6.0, "tail", dorsal_groove=0.10, upper_shelf=0.10, belly_flat=0.16),
        st(0.440, 0.432, 0.146, 0.120, 0.102, -6.0, "tail", dorsal_groove=0.10, upper_shelf=0.14, flank_bulge=0.10, belly_flat=0.18),
        # Indices 9..14: Broad flared domed armored pelvic carapace (`hind` leg patch spans r=9..13!)
        st(0.350, 0.456, 0.194, 0.152, 0.120, -4.0, "body", dorsal_groove=0.08, upper_shelf=0.20, flank_bulge=0.16, belly_flat=0.22),
        st(0.275, 0.468, 0.222, 0.174, 0.132, -2.0, "body", dorsal_groove=0.06, upper_shelf=0.24, flank_bulge=0.18, belly_flat=0.24),
        st(0.200, 0.474, 0.218, 0.172, 0.134,  0.0, "body", dorsal_groove=0.06, upper_shelf=0.22, flank_bulge=0.16, belly_flat=0.24),
        st(0.125, 0.476, 0.186, 0.162, 0.154,  0.0, "body", dorsal_groove=0.04, upper_shelf=0.14, flank_bulge=0.08, belly_flat=0.18),
        # Indices 13..16: SLEEK CONTOURED SADDLE CRADLE WAIST (`y ~ -0.02`, hugs girth strap flush!)
        st(0.055, 0.476, 0.148, 0.152, 0.162,  0.0, "body", dorsal_groove=0.03, upper_shelf=0.06, belly_flat=0.14),
        st(-0.015, 0.476, 0.136, 0.148, 0.164, 0.0, "body", dorsal_groove=0.02, upper_shelf=0.04, belly_flat=0.14),
        st(-0.085, 0.474, 0.146, 0.152, 0.160, 0.0, "body", dorsal_groove=0.03, upper_shelf=0.06, belly_flat=0.14),
        # Indices 16..20: Broad armored pectoral / shoulder carapace (`fore` leg patch spans r=16..20!)
        st(-0.155, 0.468, 0.184, 0.162, 0.150, 2.0, "body", dorsal_groove=0.06, upper_shelf=0.16, flank_bulge=0.10, belly_flat=0.18),
        st(-0.225, 0.462, 0.210, 0.170, 0.132, 3.0, "body", dorsal_groove=0.06, upper_shelf=0.22, flank_bulge=0.16, belly_flat=0.24),
        st(-0.295, 0.454, 0.208, 0.166, 0.128, 4.0, "body", dorsal_groove=0.06, upper_shelf=0.22, flank_bulge=0.16, belly_flat=0.22),
        st(-0.355, 0.442, 0.182, 0.148, 0.118, 5.0, "body", dorsal_groove=0.06, upper_shelf=0.16, flank_bulge=0.10, belly_flat=0.20),
        # Indices 20..23: Thick armored cervical neck with twin bony cervical half-ring collars!
        st(-0.402, 0.432, 0.152, 0.126, 0.104, 6.0, "body", dorsal_groove=0.04, upper_shelf=0.16, flank_bulge=0.10, belly_flat=0.18),
        st(-0.440, 0.425, 0.134, 0.112, 0.094, 6.0, "body", dorsal_groove=0.04, upper_shelf=0.12, belly_flat=0.16),
        st(-0.472, 0.420, 0.138, 0.114, 0.092, 5.0, "body", dorsal_groove=0.04, upper_shelf=0.16, flank_bulge=0.08, belly_flat=0.16),
        # Occiput base ring aligned strictly at `skull_base` (`y = -0.500`) for seamless skull/jaw split!
        st(-0.500, 0.412, 0.128, 0.098, 0.088, 3.0, "body", dorsal_groove=0.04, upper_shelf=0.14, flank_bulge=0.08, belly_flat=0.14),
    ]
    return stations


def leg_stations(lm, limb, side):
    """11 heavy columnar reptilian tank pillar-leg stations (`hind` or `fore`)."""
    suf = "l" if side > 0 else "r"
    sc = lm["scale"]
    bones = lm["bones"]
    if limb == "hind":
        j0, j1 = bones[f"thigh_{suf}"]
        _, j2 = bones[f"shin_{suf}"]
        _, j3 = bones[f"foot_{suf}"]
        r_hi, r_kn, r_an = (0.104, 0.116), (0.072, 0.078), (0.056, 0.060)
    else:
        j0, j1 = bones[f"upperarm_{suf}"]
        _, j2 = bones[f"forearm_{suf}"]
        _, j3 = bones[f"hand_{suf}"]
        r_hi, r_kn, r_an = (0.098, 0.108), (0.068, 0.074), (0.054, 0.058)

    def _s(p0, p1, t, rx, ry, fr=0.0, rb=0.0, lat_off=0.0):
        c = p0.lerp(p1, t) + Vector((side * lat_off * sc, 0.0, 0.0))
        d = (p1 - p0).normalized()
        return (c, d, rx * sc, ry * sc, fr, rb)

    return [
        _s(j0, j1, 0.22, r_hi[0], r_hi[1], fr=0.08, rb=0.14, lat_off=0.018),
        _s(j0, j1, 0.54, r_hi[0] * 0.86, r_hi[1] * 0.88, fr=0.10, rb=0.14, lat_off=0.014),
        # 3 dedicated knee/elbow crease loops for crisp weighty bending
        _s(j0, j1, 0.84, r_kn[0] * 1.06, r_kn[1] * 1.06, fr=0.12, rb=0.10, lat_off=0.008),
        (j1 + Vector((side * 0.006 * sc, 0.0, 0.0)), (j2 - j0).normalized(), r_kn[0] * sc, r_kn[1] * sc, 0.14, 0.12),
        _s(j1, j2, 0.22, r_kn[0] * 0.96, r_kn[1] * 0.98, fr=0.10, rb=0.16, lat_off=0.004),
        _s(j1, j2, 0.56, (r_kn[0] + r_an[0]) * 0.50, (r_kn[1] + r_an[1]) * 0.52, fr=0.08, rb=0.14),
        # 3 dedicated ankle/wrist crease loops widening into heavy elephantine tank foot!
        _s(j1, j2, 0.86, r_an[0] * 1.04, r_an[1] * 1.06, fr=0.08, rb=0.10),
        (j2, (j3 - j1).normalized(), r_an[0] * sc, r_an[1] * sc, 0.08, 0.10),
        _s(j2, j3, 0.34, r_an[0] * 1.06, r_an[1] * 1.08, fr=0.08, rb=0.08),
        _s(j2, j3, 0.72, r_an[0] * 1.14, r_an[1] * 1.16, fr=0.08, rb=0.06),
    ]
