"""Parametric stage-aware anatomical blueprint for Creature Realism Parasaurolophus (v2).

Guarantees strictly monotonic axial Y progression (zero pelvis-to-tail step),
rounded organic dorsal arch from pelvis across the fitted saddle into the S-curve
neck, sturdy muscular forelimbs & hindlimbs, and graceful crest evolution across
`young`, `adult`, and `alpha`.
"""

from math import pi, sin

from mathutils import Vector

from generators import parasaurolophus_family as p_family
from generators.creature_realism.herbivores import cage_ops


def _catmull(pts, t):
    n = len(pts)
    if n == 1:
        return pts[0].copy()
    u = max(0.0, min(1.0, t)) * (n - 1)
    i = min(int(u), n - 2)
    f = u - i
    p0 = pts[max(0, i - 1)]
    p1 = pts[i]
    p2 = pts[i + 1]
    p3 = pts[min(n - 1, i + 2)]
    f2, f3 = f * f, f * f * f
    return 0.5 * (
        (2.0 * p1)
        + (-p0 + p2) * f
        + (2.0 * p0 - 5.0 * p1 + 4.0 * p2 - p3) * f2
        + (-p0 + 3.0 * p1 - 3.0 * p2 + p3) * f3
    )


def _bezier(ctrl, n_samples):
    pts = [Vector(p) for p in ctrl]
    out = []
    for i in range(n_samples):
        t = i / max(n_samples - 1, 1)
        lvl = pts
        while len(lvl) > 1:
            lvl = [a.lerp(b, t) for a, b in zip(lvl, lvl[1:])]
        out.append(lvl[0])
    return out


def head_basis(bones):
    sb, sn = bones["head"]
    hv = sn - sb
    hlen = hv.length
    fwd = hv.normalized()
    right = Vector((-1.0, 0.0, 0.0))
    up = right.cross(fwd).normalized()
    if up.z < 0.0:
        up = -up
    return sb, sn, fwd, up, hlen


def axial_stations(frame, stage):
    """Generate 32 strictly-monotonic axial stations from tail tip -> pelvis -> saddle -> chest -> S-neck -> occiput.

    Indices:
      0..11  : Tail (12 rings ending strictly BEHIND `pelv_post`, seamlessly matching its height & depth!)
      12..16 : Pelvis / Hip patch (5 rings -> 4x4 hindlimb patch centered tightly on `hip.y`)
      17..20 : Saddle / Ribcage (4 rings -> smooth arch matching `parasaurolophus_family.SADDLE[stage]`)
      21..25 : Chest / Shoulder patch (5 rings -> 4x4 forelimb patch centered tightly on `glen_j.y`)
      26..31 : Graceful S-curve Hadrosaur Neck -> Occiput (6 rings ending cleanly at `skull_base`)
    """
    bones = frame["bones"]
    spec = frame["spec"]
    sc = frame["scale"]
    g = spec["girth"]
    saddle = p_family.SADDLE[stage]

    saddle_top_target = (1.297, 1.453, 1.641)[stage]
    saddle_hw = saddle["half_width"]
    bulk = (0.94, 1.00, 1.08)[stage]
    neck_bulk = (0.95, 1.00, 1.11)[stage]

    hip = bones["pelvis"][0]
    sh = bones["spine_02"][1]
    hip_j = bones["thigh_l"][0]
    glen_j = bones["upperarm_l"][0]

    hip_rx = max(saddle_hw * 0.98, g["hip"][0] * sc * 1.14 * bulk)
    belly_rx = max(saddle_hw * 1.01, g["belly"][0] * sc * 0.99 * bulk)
    chest_rx = max(saddle_hw * 0.92, g["chest"][0] * sc * 1.00 * bulk)

    # Target dorsal top & ventral depth at `pelv_post` (`y = hip.y + 0.24*sc`) so tail blends seamlessly!
    pelv_top = hip.z + 0.140 * sc
    pelv_bot = hip_j.z - 0.30 * sc

    tail_pts = [bones["tail_06"][1]]
    for k in range(6, 0, -1):
        tail_pts.append(bones[f"tail_{k:02d}"][0])

    # Sample tail strictly from tip (`t=0.03`) up to `y_stop = hip.y + 0.34*sc` (ALWAYS behind `pelv_post`!)
    tail_end_y = tail_pts[0].y
    y_tail_join = hip.y + 0.34 * sc
    t_root_rx = hip_rx * 0.68
    t_tip_rx = g["tail"][1] * sc * 0.38
    t_tip_rz = g["tail"][1] * sc * 0.72

    # 12 tail rings spaced smoothly in Y from `tail_end_y` down to `y_tail_join`
    stations = []
    for i in range(12):
        u = i / 11.0  # 0=tip, 1=tail-root joining pelvis!
        # Ease spacing denser near the muscular tail root for silky caudofemoralis transition!
        u_y = u ** 0.92
        cy = tail_end_y * (1.0 - u_y) + y_tail_join * u_y
        # Approximate bone centerline Z at `cy`
        t_bone = max(0.0, min(1.0, (tail_end_y - cy) / max(tail_end_y - hip.y, 1e-4)))
        p_bone = _catmull(tail_pts, t_bone)

        # Blend dorsal top & ventral bottom cleanly into `pelv_post` as `u -> 1`!
        root_top = pelv_top - 0.018 * sc
        root_bot = pelv_bot + 0.055 * sc
        tip_top = p_bone.z + t_tip_rz * 0.65
        tip_bot = p_bone.z - t_tip_rz * 1.05

        zt = tip_top + (root_top - tip_top) * (u ** 0.82)
        zb = tip_bot + (root_bot - tip_bot) * (u ** 0.76)
        cz = 0.5 * (zt + zb)
        rx = (t_tip_rx + (t_root_rx - t_tip_rx) * (u ** 0.95)) * bulk
        shp = {
            "top_keel": 0.14 * (1.0 - 0.3 * u),
            "bot_keel": 0.16 * (1.0 - 0.4 * u),
            "dorsal_groove": 0.07 * max(0.0, (u - 0.55) / 0.45),
            "upper_shelf": 0.08 * max(0.0, (u - 0.60) / 0.40),
            "flank_bulge": 0.05,
            "lower_tuck": 0.10,
        }
        stations.append((f"tail_{i:02d}", cy, cz, rx, max(0.03, zt - cz), max(0.03, cz - zb), 2.0, shp, cage_ops.REGION_TAIL))

    # Pelvis & Hip patch span (5 rings: indices 12..16; hip joint sits right in the middle at `hip.y`!)
    # Strictly decreasing Y: `+0.22 -> +0.11 -> 0.00 -> -0.11 -> -0.22` * sc from `hip.y`!
    pelvis_specs = [
        ("pelv_post",  +0.22 * sc, hip.z + 0.145 * sc, hip_j.z - 0.30 * sc, hip_rx * 0.84, 3.0,
         {"top_keel": 0.10, "dorsal_groove": 0.08, "upper_shelf": 0.10, "flank_bulge": 0.04, "lower_tuck": 0.12}),
        ("pelv_hip_b", +0.11 * sc, hip.z + 0.162 * sc, hip_j.z - 0.36 * sc, hip_rx * 0.96, 1.5,
         {"top_keel": 0.08, "dorsal_groove": 0.10, "upper_shelf": 0.12, "flank_bulge": 0.06, "lower_tuck": 0.10}),
        ("pelv_hip_m",  0.00 * sc, hip.z + 0.166 * sc, hip_j.z - 0.41 * sc, hip_rx * 1.02, 0.0,
         {"top_keel": 0.07, "dorsal_groove": 0.10, "upper_shelf": 0.12, "flank_bulge": 0.08, "lower_tuck": 0.08}),
        ("pelv_hip_f", -0.11 * sc, hip.z + 0.156 * sc, hip_j.z - 0.44 * sc, hip_rx * 0.99, -1.0,
         {"top_keel": 0.06, "dorsal_groove": 0.08, "upper_shelf": 0.09, "flank_bulge": 0.08, "lower_tuck": 0.10}),
        ("pelv_flank", -0.22 * sc, saddle_top_target + 0.014 * sc, hip_j.z - 0.46 * sc, belly_rx * 0.97, -2.0,
         {"top_keel": 0.05, "dorsal_groove": 0.07, "upper_shelf": 0.06, "flank_bulge": 0.08, "lower_tuck": 0.11}),
    ]
    for tag, dy, zt, zb, rx, pitch, shp in pelvis_specs:
        cz = 0.5 * (zt + zb)
        stations.append((tag, hip.y + dy, cz, rx, max(0.08, zt - cz), max(0.08, cz - zb), pitch, shp, cage_ops.REGION_BODY))

    # Saddle & Ribcage span (4 rings: indices 17..20)
    y_pelv_end = hip.y - 0.22 * sc
    y_sh_start = glen_j.y + 0.17 * sc
    saddle_ys = [
        y_pelv_end + (0.0 - y_pelv_end) * 0.48,
        0.00,  # EXACT `socket_saddle` station!
        y_sh_start * 0.48,
        y_sh_start,
    ]
    belly_bot = hip_j.z - 0.49 * sc
    chest_bot = glen_j.z - 0.16 * sc
    # Smooth, arched dorsal contour rolling gracefully down over the shoulders (ZERO boxy corner!)
    torso_profiles = [
        ("rib_rear", saddle_top_target + 0.005, belly_bot,                           saddle_hw * 0.99, -2.0,
         {"top_keel": 0.04, "dorsal_groove": 0.06, "upper_shelf": 0.06, "flank_bulge": 0.06, "lower_tuck": 0.10, "belly_flat": 0.05}),
        ("saddle_0", saddle_top_target,         belly_bot * 0.64 + chest_bot * 0.36, saddle_hw * 0.97, -3.0,
         {"top_keel": 0.03, "dorsal_groove": 0.05, "upper_shelf": 0.05, "flank_bulge": 0.05, "lower_tuck": 0.08, "belly_flat": 0.06}),
        ("rib_mid",  saddle_top_target - 0.016, belly_bot * 0.30 + chest_bot * 0.70, saddle_hw * 0.96, -5.0,
         {"top_keel": 0.04, "dorsal_groove": 0.05, "upper_shelf": 0.07, "flank_bulge": 0.07, "lower_tuck": 0.08}),
        ("sh_rear",  saddle_top_target - 0.044, chest_bot - 0.015 * sc,              chest_rx * 0.96,  -8.0,
         {"top_keel": 0.06, "dorsal_groove": 0.05, "upper_shelf": 0.08, "flank_bulge": 0.07, "bot_keel": 0.04}),
    ]
    for yv, (tag, zt, zb, rx, pitch, shp) in zip(saddle_ys, torso_profiles):
        cz = 0.5 * (zt + zb)
        stations.append((tag, yv, cz, rx, max(0.08, zt - cz), max(0.08, cz - zb), pitch, shp, cage_ops.REGION_BODY))

    # Shoulder & Forelimb patch span (5 rings: indices 21..25; forelimb patch sits tightly on rings 21..24 around `glen_j.y`!)
    sh_y = glen_j.y
    sh_specs = [
        ("sh_1",      sh_y + 0.09 * sc, sh.z + 0.27 * sc, chest_bot - 0.01 * sc, chest_rx * 0.95, -12.0,
         {"top_keel": 0.07, "dorsal_groove": 0.05, "upper_shelf": 0.08, "flank_bulge": 0.06, "bot_keel": 0.05}),
        ("sh_2",      sh_y + 0.01 * sc, sh.z + 0.24 * sc, chest_bot + 0.01 * sc, chest_rx * 0.90, -16.0,
         {"top_keel": 0.08, "dorsal_groove": 0.04, "upper_shelf": 0.07, "flank_bulge": 0.05, "bot_keel": 0.05}),
        ("sh_3",      sh_y - 0.07 * sc, sh.z + 0.20 * sc, chest_bot + 0.05 * sc, chest_rx * 0.82, -20.0,
         {"top_keel": 0.09, "upper_shelf": 0.06, "flank_bulge": 0.04, "bot_keel": 0.05, "lower_tuck": 0.05}),
        ("sh_4",      sh_y - 0.15 * sc, sh.z + 0.18 * sc, chest_bot + 0.11 * sc, chest_rx * 0.72, -25.0,
         {"top_keel": 0.10, "upper_shelf": 0.04, "bot_keel": 0.05, "lower_tuck": 0.07}),
        ("neck_base", sh_y - 0.23 * sc, sh.z + 0.18 * sc, chest_bot + 0.19 * sc, g["neck"][0] * sc * 0.92 * neck_bulk, -30.0,
         {"top_keel": 0.11, "bot_keel": 0.06, "dorsal_groove": 0.04, "lower_tuck": 0.08}),
    ]
    for tag, yv, zt, zb, rx, pitch, shp in sh_specs:
        cz = 0.5 * (zt + zb)
        stations.append((tag, yv, cz, rx, max(0.06, zt - cz), max(0.06, cz - zb), pitch, shp, cage_ops.REGION_BODY))

    # Graceful S-curve Hadrosaur Neck -> Occiput (6 rings: indices 26..31)
    n0 = bones["neck_01"][0]
    n1 = bones["neck_01"][1]
    n2 = bones["neck_02"][1]
    neck_r0, _, neck_r2 = [v * sc * neck_bulk for v in g["neck"]]
    h_depth = spec["head"]["depth"] * sc
    h_width = spec["head"]["width"] * sc

    neck_ctrl = [
        Vector((0.0, sh_y - 0.23 * sc, 0.5 * ((sh.z + 0.16 * sc) + (chest_bot + 0.19 * sc)))),
        Vector((0.0, n0.y * 0.40 + n1.y * 0.60, n0.z * 0.50 + n1.z * 0.50 - 0.03 * sc)),
        Vector((0.0, n1.y, n1.z - 0.005 * sc)),
        Vector((0.0, n2.y + 0.045 * sc, n2.z - 0.025 * sc)),
    ]
    neck_curve = _bezier(neck_ctrl, 7)[1:]  # 6 rings leading cleanly into occiput!
    neck_pitches = (-34.0, -30.0, -20.0, -8.0, 6.0, 18.0)
    for idx, (pt, pitch) in enumerate(zip(neck_curve, neck_pitches)):
        nf = (idx + 1) / 6.0
        if idx < 5:
            rx = neck_r0 * 0.88 * (1.0 - nf) + h_width * 0.50 * nf
            rz_top = neck_r0 * 0.94 * (1.0 - nf) + h_depth * 0.54 * nf
            rz_bot = neck_r0 * 1.02 * (1.0 - nf) + h_depth * 0.66 * nf
            shp = {"top_keel": 0.13, "bot_keel": 0.10, "dorsal_groove": 0.05, "lower_tuck": 0.08}
        else:
            # Deeper, fuller hadrosaur occiput ready for skull + jaw split!
            rx = h_width * 0.52
            rz_top = h_depth * 0.54
            rz_bot = h_depth * 0.68
            shp = {"top_keel": 0.08, "bot_keel": 0.06, "upper_shelf": 0.07}
        stations.append((f"neck_{idx:02d}", pt.y, pt.z, rx, rz_top, rz_bot, pitch, shp, cage_ops.REGION_BODY))

    return stations


def hind_stations(frame, side, stage):
    """12 sturdy muscular hadrosaur hindlimb stations."""
    s = float(side)
    bones = frame["bones"]
    g = frame["spec"]["girth"]
    sc = frame["scale"]
    bulk = (0.95, 1.02, 1.09)[stage]
    suffix = "l" if side > 0 else "r"

    hip = bones[f"thigh_{suffix}"][0]
    knee = bones[f"shin_{suffix}"][0]
    ankle = bones[f"foot_{suffix}"][0]
    ball = bones[f"toe_{suffix}"][0]

    th0, th1 = g["thigh"][0] * sc * bulk, g["thigh"][1] * sc * bulk
    sh0, sh1 = g["shin"][0] * sc * bulk, g["shin"][1] * sc * bulk
    m0, m1 = g["meta"][0] * sc * bulk, g["meta"][1] * sc * bulk

    return [
        ("hip_top",   hip.lerp(knee, 0.16) + Vector((s * 0.028 * sc, 0.012 * sc, 0.0)), th0 * 0.80, th0 * 1.18, 0.14, 0.24),
        ("thigh_mid", hip.lerp(knee, 0.48) + Vector((s * 0.018 * sc, 0.005 * sc, 0.0)), th0 * 0.68, th0 * 0.98, 0.18, 0.20),
        ("thigh_lo",  hip.lerp(knee, 0.78) + Vector((s * 0.008 * sc, -0.01 * sc, 0.0)), th1 * 0.94, th1 * 1.16, 0.16, 0.12),
        ("knee_up",   hip.lerp(knee, 0.90),                                              th1 * 0.84, th1 * 1.04, 0.20, 0.08),
        ("knee_mid",  knee + Vector((0.0, -0.008 * sc, 0.0)),                            sh0 * 0.80, sh0 * 1.00, 0.24, 0.10),
        ("knee_lo",   knee.lerp(ankle, 0.16),                                            sh0 * 0.82, sh0 * 1.08, 0.10, 0.24),
        ("calf_mid",  knee.lerp(ankle, 0.42),                                            sh0 * 0.70, sh0 * 0.92, 0.08, 0.22),
        ("shin_lo",   knee.lerp(ankle, 0.74),                                            sh1 * 0.82, sh1 * 0.96, 0.06, 0.16),
        ("ankle_up",  knee.lerp(ankle, 0.92),                                            sh1 * 0.80, sh1 * 0.98, 0.08, 0.18),
        ("ankle_mid", ankle,                                                             m0 * 0.94,  m0 * 1.10,  0.10, 0.20),
        ("meta_mid",  ankle.lerp(ball, 0.48),                                            m0 * 0.90,  m0 * 0.96,  0.08, 0.12),
        ("ball_top",  ankle.lerp(ball, 0.84),                                            m1 * 1.08,  m1 * 1.10,  0.08, 0.10),
    ]


def fore_stations(frame, side, stage):
    """10 athletic sculpted hadrosaur forelimb stations (stronger humerus/forearm, zero broomstick look!)."""
    s = float(side)
    bones = frame["bones"]
    g = frame["spec"]["girth"]
    sc = frame["scale"]
    bulk = (1.06, 1.14, 1.22)[stage]
    suffix = "l" if side > 0 else "r"

    sh = bones[f"upperarm_{suffix}"][0]
    elbow = bones[f"forearm_{suffix}"][0]
    wrist = bones[f"hand_{suffix}"][0]
    palm = bones[f"finger_{suffix}"][0]

    a0, a1, a2, a3 = [v * sc * bulk for v in g["arm"]]
    return [
        ("sh_cap",    sh.lerp(elbow, 0.16) + Vector((s * 0.024 * sc, 0.01 * sc, 0.0)), a0 * 1.00, a0 * 1.22, 0.12, 0.24),
        ("hum_mid",   sh.lerp(elbow, 0.52) + Vector((s * 0.012 * sc, 0.01 * sc, 0.0)), a0 * 0.84, a0 * 1.02, 0.10, 0.20),
        ("elb_up",    sh.lerp(elbow, 0.84),                                             a1 * 0.90, a1 * 1.08, 0.08, 0.22),
        ("elb_mid",   elbow + Vector((0.0, 0.008 * sc, 0.0)),                           a1 * 0.86, a1 * 1.06, 0.08, 0.24),
        ("elb_lo",    elbow.lerp(wrist, 0.20),                                          a1 * 0.84, a1 * 0.98, 0.12, 0.16),
        ("rad_mid",   elbow.lerp(wrist, 0.52),                                          a2 * 0.96, a2 * 1.04, 0.12, 0.12),
        ("rad_lo",    elbow.lerp(wrist, 0.82),                                          a2 * 0.88, a2 * 0.94, 0.10, 0.10),
        ("wrist_mid", wrist,                                                            a3 * 0.96, a3 * 1.02, 0.08, 0.10),
        ("meta_f",    wrist.lerp(palm, 0.50),                                           a3 * 1.00, a3 * 1.06, 0.10, 0.10),
        ("palm_top",  wrist.lerp(palm, 0.84),                                           a3 * 1.08, a3 * 1.12, 0.10, 0.10),
    ]


def crest_curve(frame, stage):
    """Graceful arched nasal crest growing smoothly BACKWARD from the raised skull roof (`along ~ 0.36`)."""
    bones = frame["bones"]
    spec = frame["spec"]
    sc = frame["scale"]
    sb, _, fwd, up, hlen = head_basis(bones)
    hdepth = spec["head"]["depth"] * sc
    hwidth = spec["head"]["width"] * sc

    # Start cleanly above the raised frontal roof (`along = 0.28`), arching smoothly back over the neck!
    if stage == 0:
        ctrl_2d = [(0.26, 0.76), (0.08, 0.84), (-0.12, 0.84), (-0.30, 0.75)]
        n_pts = 7
        rx_prof = (0.31, 0.29, 0.27, 0.25, 0.23, 0.21, 0.16)
        rz_prof = (0.35, 0.35, 0.34, 0.33, 0.31, 0.28, 0.21)
        keel_s = 0.08
    elif stage == 1:
        ctrl_2d = [(0.26, 0.77), (-0.06, 0.90), (-0.46, 0.86), (-0.88, 0.69), (-1.24, 0.46)]
        n_pts = 10
        rx_prof = (0.32, 0.30, 0.28, 0.26, 0.24, 0.23, 0.23, 0.22, 0.20, 0.15)
        rz_prof = (0.36, 0.38, 0.39, 0.38, 0.37, 0.37, 0.36, 0.35, 0.32, 0.23)
        keel_s = 0.20
    else:
        ctrl_2d = [(0.26, 0.78), (-0.10, 0.98), (-0.54, 0.94), (-1.00, 0.75), (-1.42, 0.50)]
        n_pts = 11
        rx_prof = (0.35, 0.32, 0.30, 0.28, 0.26, 0.26, 0.26, 0.26, 0.25, 0.23, 0.17)
        rz_prof = (0.38, 0.41, 0.42, 0.42, 0.42, 0.42, 0.42, 0.41, 0.40, 0.36, 0.26)
        keel_s = 0.28

    ctrl_3d = [sb + fwd * (a * hlen) + up * (u * hdepth) for a, u in ctrl_2d]
    pts = _bezier(ctrl_3d, n_pts)
    stations = []
    for i, pt in enumerate(pts):
        if i == 0:
            tang = (pts[1] - pts[0]).normalized()
        elif i == n_pts - 1:
            tang = (pts[-1] - pts[-2]).normalized()
        else:
            tang = (pts[i + 1] - pts[i - 1]).normalized()
        n_up = Vector((1.0, 0.0, 0.0)).cross(tang).normalized()
        if n_up.dot(up) < 0.0:
            n_up = -n_up
        t_frac = i / max(n_pts - 1, 1)
        keel = keel_s * hdepth * (0.25 + 0.75 * sin(min(1.0, t_frac * 1.15) * pi * 0.85))
        stations.append((
            pt,
            tang,
            n_up,
            hwidth * rx_prof[i],
            hdepth * rz_prof[i] * 0.56,
            hdepth * rz_prof[i] * 0.46,
            keel,
            i < 2,
        ))
    return stations
