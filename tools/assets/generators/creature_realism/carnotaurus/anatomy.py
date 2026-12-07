"""Anatomical blueprint & exact `carnotaurus_heavy_v1` rig alignment for Creature Realism Carnotaurus.

Anchored strictly to `generators.carnotaurus.skeleton` so 100% of existing locomotion,
horn-ram (`Attack`), snapping bite (`AttackLow`), rider seating (`MountProfile::CARNOTAURUS`),
and `carnotaurus_saddle` geometry (`SADDLE_BARREL_HALF_WIDTH_M = 0.285 m`) stay exact.

Proportions capture authentic *Carnotaurus sastrei* abelisaurid anatomy:
  - Short, deep boxy bulldog skull with steep vertical snout drop and massive squared mandible
  - Twin thick curved supraorbital bull horns integrated seamlessly into the frontal skull roof
  - Massive curved bull neck built for headbutt ramming
  - Deep laterally compressed ribcage with clean saddle waist along `spine_01`
  - Authentic tiny backward-angled vestigial arms tucked against the pectoral chest
  - Powerful cursorial hindlimbs and heavy muscular caudofemoralis tail base
"""

from mathutils import Vector

from generators.carnotaurus.skeleton import Warp, bones as raw_bones, landmarks as raw_landmarks

# Reference scale aligning `carnotaurus/skeleton.py` authoring coords to exact 2.25 m published height!
REF_SCALE = 0.992
DEFAULT_ANATOMY = {
    "height_m": 2.25,
    "body_width_scale": 1.0,
    "head_scale": 1.0,
    "neck_length_scale": 1.0,
    "tail_length_scale": 1.0,
    "leg_length_scale": 1.0,
}


def reference_frame(anatomy=None):
    """Build exact `carnotaurus_heavy_v1` bones and anatomical landmarks scaled to `height_m`."""
    anat = dict(DEFAULT_ANATOMY)
    if anatomy:
        anat.update(anatomy)
    scale = REF_SCALE * (anat["height_m"] / 2.25)
    warp = Warp(anat)
    rb = raw_bones(anat)
    rl = raw_landmarks(anat)

    def xf(pt):
        v = Vector(pt)
        return Vector((v.x * scale, v.y * scale, v.z * scale))

    bones = {}
    for name, (h, t) in rb.items():
        if name == "root":
            bones[name] = (Vector((0.0, 0.0, 0.0)), Vector((0.0, 0.10, 0.0)))
        else:
            bones[name] = (xf(h), xf(t))

    # Ground rough baseline offset using toe tip radius before exact sculpted floor alignment
    rough_floor = min(xf(rl["toe_tip_l"]).z - 0.032 * scale, xf(rl["ball_l"]).z - 0.056 * scale)
    dz = Vector((0.0, 0.0, -rough_floor))

    def xfg(pt):
        return xf(pt) + dz

    bones = {
        k: (v[0] if k == "root" else v[0] + dz, v[1] if k == "root" else v[1] + dz)
        for k, v in bones.items()
    }
    pts = {k: xfg(v) for k, v in rl.items()}

    # Head local frame: skull_base -> snout
    skull_base = pts["skull_base"]
    snout_bone = pts["snout"]
    head_fwd = (snout_bone - skull_base).normalized()
    head_up = Vector((0.0, 0.0, 1.0))
    head_up = (head_up - head_fwd * head_up.dot(head_fwd)).normalized()
    head_len = (snout_bone - skull_base).length

    # Eye centers nestled cleanly beneath the supraorbital brow & horn base!
    eye_r = 0.035 * scale * warp.head
    eye_l = xfg(warp.point((0.106, -1.062, 1.874), "head"))
    eye_r_pt = Vector((-eye_l.x, eye_l.y, eye_l.z))
    gaze_l = Vector((0.86, -0.50, 0.02)).normalized()
    gaze_r = Vector((-0.86, -0.50, 0.02)).normalized()

    # Twin thick, stout, curved abelisaurid supraorbital bull horns (left & right):
    # Broad muscular base integrated seamlessly into frontal skull roof, sweeping OUTWARD
    # and gently upward/forward like genuine *Carnotaurus sastrei* ramming horns!
    def _horn_stations(side):
        p0 = xfg(warp.point((side * 0.076, -1.002, 1.982), "head"))
        p1 = xfg(warp.point((side * 0.142, -1.024, 2.036), "head"))
        p2 = xfg(warp.point((side * 0.202, -1.042, 2.080), "head"))
        p3 = xfg(warp.point((side * 0.244, -1.054, 2.118), "head"))
        p4 = xfg(warp.point((side * 0.266, -1.060, 2.142), "head"))
        r0 = 0.066 * scale * warp.head
        raw_pts = [p0, p1, p2, p3, p4]
        ts = [0.0, 0.28, 0.56, 0.82, 1.0]
        rads = [r0 * 1.00, r0 * 0.78, r0 * 0.55, r0 * 0.32, r0 * 0.13]
        out = []
        for i, (cp, rad, tv) in enumerate(zip(raw_pts, rads, ts)):
            if i == 0:
                tang = (raw_pts[1] - raw_pts[0]).normalized()
            elif i == len(raw_pts) - 1:
                tang = (raw_pts[-1] - raw_pts[-2]).normalized()
            else:
                tang = (raw_pts[i + 1] - raw_pts[i - 1]).normalized()
            out.append((cp, tang, rad, tv))
        return out

    mouth_corner = xfg(warp.point((0.0, -0.960, 1.770), "head"))
    mouth_tip = xfg(warp.point((0.0, -1.355, 1.762), "head"))

    landmarks = {
        "scale": scale,
        "warp": warp,
        "bones": bones,
        "pts": pts,
        "xf": xfg,
        "skull_base": skull_base,
        "snout": snout_bone,
        "head_fwd": head_fwd,
        "head_up": head_up,
        "head_len": head_len,
        "head_width": 0.265 * scale * warp.head,
        "head_depth": 0.315 * scale * warp.head,
        "eye_center_l": eye_l,
        "eye_center_r": eye_r_pt,
        "eye_radius": eye_r,
        "gaze_l": gaze_l,
        "gaze_r": gaze_r,
        "horn_l_stations": _horn_stations(1.0),
        "horn_r_stations": _horn_stations(-1.0),
        "mouth_corner": mouth_corner,
        "mouth_tip": mouth_tip,
    }
    return landmarks


def axial_stations(lm):
    """30 anatomical axial cross-section stations from tail tip (`+Y`) to occiput (`-Y`).

    Returns list of `(cy, cz, rx, rz_top, rz_bot, pitch_deg, shape_dict, is_tail)`.
    Strictly preserves `SADDLE_BARREL_HALF_WIDTH_M = 0.285 m` around `y in [0.02..0.28]`
    so `carnotaurus_saddle` hugs cleanly with zero flank clipping!
    """
    sc = lm["scale"]
    w = lm["warp"]

    def st(y, z, rx, rzt, rzb, pitch, region="body", tail=False, **shape):
        p = lm["xf"](w.point((0.0, y, z), region))
        sx = rx * sc * w.width
        st_z = rzt * sc
        sb_z = rzb * sc
        return (p.y, p.z, sx, st_z, sb_z, pitch, shape, tail)

    # Tail tip -> massive caudofemoralis tail base (indices 0..12)
    stations = [
        st(2.86, 1.09, 0.020, 0.024, 0.022,  2.0, "tail", True, top_keel=0.14),
        st(2.60, 1.13, 0.036, 0.044, 0.042,  2.0, "tail", True, top_keel=0.15, bot_keel=0.08),
        st(2.30, 1.17, 0.056, 0.070, 0.068,  2.0, "tail", True, top_keel=0.15, bot_keel=0.10),
        st(1.98, 1.21, 0.078, 0.098, 0.098,  2.0, "tail", True, top_keel=0.14, bot_keel=0.10, dorsal_groove=0.06),
        st(1.68, 1.25, 0.104, 0.132, 0.132,  2.0, "tail", True, top_keel=0.12, bot_keel=0.10, dorsal_groove=0.08),
        st(1.40, 1.29, 0.130, 0.162, 0.165,  1.5, "tail", True, top_keel=0.10, bot_keel=0.10, dorsal_groove=0.10),
        st(1.14, 1.32, 0.156, 0.188, 0.194,  1.0, "tail", True, top_keel=0.08, bot_keel=0.08, dorsal_groove=0.12, flank_bulge=0.06),
        st(0.90, 1.34, 0.182, 0.212, 0.220,  0.5, "tail", True, dorsal_groove=0.14, upper_shelf=0.08, flank_bulge=0.08),
        st(0.68, 1.35, 0.206, 0.226, 0.244,  0.0, "tail", True, dorsal_groove=0.16, upper_shelf=0.10, flank_bulge=0.10),
        # Pelvis & massive hindlimb hip cradle (indices 9..13 -> hip patch spans r=9..13!)
        st(0.50, 1.35, 0.228, 0.236, 0.268,  0.0, "body", False, dorsal_groove=0.16, upper_shelf=0.12, flank_bulge=0.08, lower_tuck=0.08),
        st(0.36, 1.34, 0.248, 0.244, 0.292,  0.0, "body", False, dorsal_groove=0.14, upper_shelf=0.12, flank_bulge=0.08, lower_tuck=0.10),
        st(0.24, 1.33, 0.256, 0.252, 0.312,  0.0, "body", False, dorsal_groove=0.10, upper_shelf=0.08, flank_bulge=0.06, lower_tuck=0.10),
        # Saddle seat station (`y ~ +0.16`: sleek flat-backed rider cradle, half-width ~0.262 m <= 0.285 m!)
        st(0.14, 1.32, 0.262, 0.262, 0.358,  0.0, "body", False, dorsal_groove=0.06, upper_shelf=0.06, flank_bulge=0.04, lower_tuck=0.06),
        st(0.02, 1.32, 0.266, 0.266, 0.376,  0.0, "body", False, dorsal_groove=0.08, upper_shelf=0.06, flank_bulge=0.06, lower_tuck=0.06),
        # Deep muscular laterally compressed predator ribcage (hugs saddle belly girth flush!)
        st(-0.10, 1.32, 0.272, 0.270, 0.388, -2.0, "body", False, dorsal_groove=0.10, upper_shelf=0.08, flank_bulge=0.08, lower_tuck=0.06),
        st(-0.22, 1.32, 0.274, 0.270, 0.390, -4.0, "body", False, dorsal_groove=0.12, upper_shelf=0.10, flank_bulge=0.08, lower_tuck=0.06),
        st(-0.34, 1.34, 0.262, 0.258, 0.365, -8.0, "body", False, dorsal_groove=0.12, upper_shelf=0.10, flank_bulge=0.06, lower_tuck=0.08),
        # Broad muscular shoulders & pectoral chest (vestigial arm patch spans r=17..19!)
        st(-0.46, 1.38, 0.244, 0.242, 0.325, -16.0, "body", False, dorsal_groove=0.10, upper_shelf=0.08, bot_keel=0.08, lower_tuck=0.08),
        st(-0.55, 1.44, 0.222, 0.222, 0.275, -26.0, "neck", False, dorsal_groove=0.10, bot_keel=0.10, lower_tuck=0.06),
        st(-0.62, 1.53, 0.202, 0.206, 0.236, -34.0, "neck", False, top_keel=0.12, bot_keel=0.10),
        # Massive curved bull neck rising perpendicularly to the deep bulldog skull (negative pitch!)
        st(-0.69, 1.63, 0.186, 0.194, 0.208, -40.0, "neck", False, top_keel=0.14, bot_keel=0.08),
        st(-0.76, 1.75, 0.174, 0.182, 0.188, -36.0, "neck", False, top_keel=0.14, bot_keel=0.08),
        st(-0.81, 1.83, 0.164, 0.170, 0.174, -24.0, "neck", False, top_keel=0.10, bot_keel=0.06),
        st(-0.85, 1.87, 0.158, 0.162, 0.166, -12.0, "neck", False, dorsal_groove=0.08, upper_shelf=0.10),
        # Occiput base ring aligned strictly at `skull_base` (`y = -0.88`) for seamless skull/jaw split!
        st(-0.88, 1.89, 0.154, 0.156, 0.164,  -3.0, "head", False, dorsal_groove=0.06, upper_shelf=0.12, flank_bulge=0.08),
    ]
    return stations


def leg_stations(lm, side):
    """13 hindlimb cross-sections from massive cursorial thigh -> knee -> calf -> ankle -> metatarsus."""
    suf = "l" if side > 0 else "r"
    sc = lm["scale"]
    bones = lm["bones"]
    hip = bones[f"thigh_{suf}"][0]
    knee = bones[f"shin_{suf}"][0]
    ankle = bones[f"foot_{suf}"][0]
    ball = bones[f"toe_{suf}"][0]

    def _lerp_dir(p0, p1, t, rx, ry, fr=0.0, rb=0.0, lat_off=0.0):
        c = p0.lerp(p1, t) + Vector((side * lat_off * sc, 0.0, 0.0))
        d = (p1 - p0).normalized()
        return (c, d, rx * sc, ry * sc, fr, rb)

    return [
        # Massive cursorial abelisaurid thigh (powerful quadriceps + caudofemoralis!)
        _lerp_dir(hip, knee, 0.16, 0.140, 0.242, fr=0.16, rb=0.26, lat_off=0.030),
        _lerp_dir(hip, knee, 0.42, 0.122, 0.204, fr=0.18, rb=0.24, lat_off=0.026),
        _lerp_dir(hip, knee, 0.68, 0.102, 0.158, fr=0.18, rb=0.16, lat_off=0.018),
        # 3 dedicated knee loops for crisp bending without pinching
        _lerp_dir(hip, knee, 0.88, 0.086, 0.120, fr=0.18, rb=0.10, lat_off=0.012),
        (knee + Vector((side * 0.010 * sc, 0.0, 0.0)), (ankle - hip).normalized(), 0.080 * sc, 0.108 * sc, 0.18, 0.12),
        _lerp_dir(knee, ankle, 0.14, 0.082, 0.116, fr=0.12, rb=0.26, lat_off=0.008),
        # Muscular gastrocnemius calf tapering into crisp taut Achilles tendon!
        _lerp_dir(knee, ankle, 0.36, 0.074, 0.106, fr=0.10, rb=0.28, lat_off=0.005),
        _lerp_dir(knee, ankle, 0.64, 0.058, 0.078, fr=0.08, rb=0.20, lat_off=0.002),
        # 3 dedicated ankle loops + calcaneus heel knob
        _lerp_dir(knee, ankle, 0.88, 0.048, 0.064, fr=0.08, rb=0.16, lat_off=0.0),
        (ankle, (ball - knee).normalized(), 0.047 * sc, 0.062 * sc, 0.06, 0.18),
        _lerp_dir(ankle, ball, 0.24, 0.046, 0.056, fr=0.08, rb=0.12, lat_off=0.0),
        # Sturdy cursorial metatarsus descending cleanly into 3-toed foot pad!
        _lerp_dir(ankle, ball, 0.56, 0.048, 0.054, fr=0.08, rb=0.08, lat_off=0.0),
        _lerp_dir(ankle, ball, 0.82, 0.054, 0.058, fr=0.08, rb=0.06, lat_off=0.0),
    ]


def arm_stations(lm, side):
    """6 cross-sections for authentic tiny backward-angled vestigial Carnotaurus arms."""
    suf = "l" if side > 0 else "r"
    sc = lm["scale"]
    bones = lm["bones"]
    sh = bones[f"arm_{suf}"][0]
    el = bones[f"forearm_{suf}"][0]
    wr = bones[f"hand_{suf}"][0]
    tip = bones[f"hand_{suf}"][1]

    d1 = (el - sh).normalized()
    d2 = (wr - el).normalized()
    d3 = (tip - wr).normalized()
    return [
        (sh.lerp(el, 0.35), d1, 0.036 * sc, 0.040 * sc),
        (sh.lerp(el, 0.78), d1, 0.030 * sc, 0.032 * sc),
        (el, (d1 + d2).normalized(), 0.026 * sc, 0.028 * sc),
        (el.lerp(wr, 0.55), d2, 0.022 * sc, 0.024 * sc),
        (wr, (d2 + d3).normalized(), 0.020 * sc, 0.022 * sc),
        (wr.lerp(tip, 0.75), d3, 0.016 * sc, 0.018 * sc),
    ]
