"""Parametric stage-aware anatomical blueprint for Creature Realism Triceratops (v2).

Guarantees strictly monotonic axial Y progression (zero pelvis-to-tail cliff),
heavy muscular ceratopsian shoulders & pelvis, exact saddle fit at `y = 0`,
and naturally emerging brow & nasal horn curves across `young`, `adult`, and `alpha`.
"""

from math import cos, pi, radians, sin

from mathutils import Vector

from generators import triceratops_family as t_family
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
    """Generate 32 strictly-monotonic axial stations from tail tip -> pelvis -> barrel -> saddle -> shoulders -> neck -> occiput."""
    bones = frame["bones"]
    spec = frame["spec"]
    sc = frame["scale"]
    g = spec["girth"]
    saddle = t_family.SADDLE[stage]

    saddle_top_target = (1.383, 1.532, 1.696)[stage]
    saddle_hw = saddle["half_width"]
    bulk = (0.94, 1.00, 1.08)[stage]

    hip = bones["pelvis"][0]
    sh = bones["spine_02"][1]
    hip_j = bones["thigh_l"][0]
    glen_j = bones["upperarm_l"][0]

    hip_rx = max(saddle_hw * 0.96, g["hip"][0] * sc * 1.18 * bulk)
    belly_rx = max(saddle_hw * 1.05, g["belly"][0] * sc * 1.08 * bulk)
    chest_rx = max(saddle_hw * 0.98, g["chest"][0] * sc * 1.08 * bulk)

    pelv_top = hip.z + 0.19 * sc
    pelv_bot = hip_j.z - 0.30 * sc

    tail_pts = [bones["tail_06"][1]]
    for k in range(6, 0, -1):
        tail_pts.append(bones[f"tail_{k:02d}"][0])

    # Strictly monotonic tail ending at `y_tail_join = hip.y + 0.34*sc` (BEHIND `pelv_post`!)
    tail_end_y = tail_pts[0].y
    y_tail_join = hip.y + 0.34 * sc
    t_root_rx = hip_rx * 0.72
    t_tip_rx = g["tail"][1] * sc * 0.44
    t_tip_rz = g["tail"][1] * sc * 0.56

    stations = []
    for i in range(12):
        u = i / 11.0
        u_y = u ** 0.92
        cy = tail_end_y * (1.0 - u_y) + y_tail_join * u_y
        t_bone = max(0.0, min(1.0, (tail_end_y - cy) / max(tail_end_y - hip.y, 1e-4)))
        p_bone = _catmull(tail_pts, t_bone)

        # Blend tail root height & depth seamlessly into `pelv_post` -> ZERO cliff step!
        root_top = pelv_top - 0.025 * sc
        root_bot = pelv_bot + 0.055 * sc
        tip_top = p_bone.z + t_tip_rz * 0.85
        tip_bot = p_bone.z - t_tip_rz * 0.95

        zt = tip_top + (root_top - tip_top) * (u ** 0.84)
        zb = tip_bot + (root_bot - tip_bot) * (u ** 0.80)
        cz = 0.5 * (zt + zb)
        rx = (t_tip_rx + (t_root_rx - t_tip_rx) * (u ** 0.96)) * bulk
        shp = {
            "top_keel": 0.10 * (1.0 - 0.3 * u),
            "bot_keel": 0.10 * (1.0 - 0.3 * u),
            "dorsal_groove": 0.06 * max(0.0, (u - 0.55) / 0.45),
            "upper_shelf": 0.10 * max(0.0, (u - 0.55) / 0.45),
            "flank_bulge": 0.06,
            "lower_tuck": 0.08,
        }
        stations.append((f"tail_{i:02d}", cy, cz, rx, max(0.03, zt - cz), max(0.03, cz - zb), 4.0, shp, cage_ops.REGION_TAIL))

    # Pelvis & Hip patch span (rings 12..16; strictly monotonic Y around `hip.y`!)
    pelvis_specs = [
        ("pelv_post",  +0.22 * sc, hip.z + 0.195 * sc, hip_j.z - 0.30 * sc, hip_rx * 0.86, 4.0,
         {"top_keel": 0.09, "dorsal_groove": 0.09, "upper_shelf": 0.13, "flank_bulge": 0.06, "lower_tuck": 0.09}),
        ("pelv_hip_b", +0.11 * sc, hip.z + 0.218 * sc, hip_j.z - 0.38 * sc, hip_rx * 0.98, 2.0,
         {"top_keel": 0.07, "dorsal_groove": 0.10, "upper_shelf": 0.15, "flank_bulge": 0.10, "lower_tuck": 0.06}),
        ("pelv_hip_m",  0.00 * sc, hip.z + 0.225 * sc, hip_j.z - 0.44 * sc, hip_rx * 1.04, 0.5,
         {"top_keel": 0.06, "dorsal_groove": 0.10, "upper_shelf": 0.14, "flank_bulge": 0.12, "lower_tuck": 0.05}),
        ("pelv_hip_f", -0.11 * sc, hip.z + 0.210 * sc, hip_j.z - 0.48 * sc, belly_rx * 1.01, -1.0,
         {"top_keel": 0.05, "dorsal_groove": 0.08, "upper_shelf": 0.10, "flank_bulge": 0.14, "belly_flat": 0.08}),
        ("belly_rear", -0.22 * sc, hip.z + 0.185 * sc, hip_j.z - 0.51 * sc, belly_rx * 1.04, -2.0,
         {"top_keel": 0.04, "dorsal_groove": 0.07, "upper_shelf": 0.08, "flank_bulge": 0.14, "belly_flat": 0.10}),
    ]
    for tag, dy, zt, zb, rx, pitch, shp in pelvis_specs:
        cz = 0.5 * (zt + zb)
        stations.append((tag, hip.y + dy, cz, rx, max(0.10, zt - cz), max(0.10, cz - zb), pitch, shp, cage_ops.REGION_BODY))

    # Broad barrel belly -> saddle seat at `y = 0` -> deep chest (rings 17..20)
    y_pelv_end = hip.y - 0.22 * sc
    y_sh_start = glen_j.y + 0.21 * sc
    saddle_ys = [
        y_pelv_end * 0.50,
        0.00,  # EXACT `socket_saddle` station!
        y_sh_start * 0.52,
        y_sh_start,
    ]
    belly_bot = hip_j.z - 0.52 * sc
    chest_bot = glen_j.z - 0.29 * sc
    torso_profiles = [
        ("barrel_m", saddle_top_target + 0.032 * sc, belly_bot,                           belly_rx * 1.03,  -1.0,
         {"top_keel": 0.04, "dorsal_groove": 0.07, "upper_shelf": 0.08, "flank_bulge": 0.12, "belly_flat": 0.10}),
        ("saddle_0", saddle_top_target,              belly_bot * 0.60 + chest_bot * 0.40, saddle_hw * 0.96, -2.0,
         {"top_keel": 0.03, "dorsal_groove": 0.06, "upper_shelf": 0.06, "flank_bulge": 0.08, "belly_flat": 0.08}),
        ("rib_fwd",  saddle_top_target + 0.008 * sc, belly_bot * 0.25 + chest_bot * 0.75, saddle_hw * 0.98, -4.0,
         {"top_keel": 0.05, "dorsal_groove": 0.07, "upper_shelf": 0.10, "flank_bulge": 0.08, "bot_keel": 0.06}),
        ("sh_rear",  saddle_top_target + 0.022 * sc, chest_bot,                           chest_rx * 1.00,  -6.0,
         {"top_keel": 0.07, "dorsal_groove": 0.08, "upper_shelf": 0.12, "flank_bulge": 0.10, "bot_keel": 0.08}),
    ]
    for yv, (tag, zt, zb, rx, pitch, shp) in zip(saddle_ys, torso_profiles):
        cz = 0.5 * (zt + zb)
        stations.append((tag, yv, cz, rx, max(0.10, zt - cz), max(0.10, cz - zb), pitch, shp, cage_ops.REGION_BODY))

    # Massive ceratopsian shoulder & forelimb patch (rings 21..25; forelimb patch sits tightly on 21..25!)
    sh_y = glen_j.y
    sh_specs = [
        ("sh_1",      sh_y + 0.11 * sc, sh.z + 0.23 * sc, chest_bot - 0.02 * sc, chest_rx * 1.02, -8.0,
         {"top_keel": 0.08, "dorsal_groove": 0.08, "upper_shelf": 0.14, "flank_bulge": 0.10, "bot_keel": 0.10}),
        ("sh_2",      sh_y + 0.01 * sc, sh.z + 0.22 * sc, chest_bot + 0.00 * sc, chest_rx * 0.97, -10.0,
         {"top_keel": 0.08, "dorsal_groove": 0.06, "upper_shelf": 0.12, "flank_bulge": 0.08, "bot_keel": 0.10}),
        ("sh_3",      sh_y - 0.09 * sc, sh.z + 0.21 * sc, chest_bot + 0.05 * sc, chest_rx * 0.90, -12.0,
         {"top_keel": 0.08, "upper_shelf": 0.09, "flank_bulge": 0.06, "bot_keel": 0.10}),
        ("sh_4",      sh_y - 0.18 * sc, sh.z + 0.20 * sc, chest_bot + 0.12 * sc, chest_rx * 0.80, -12.0,
         {"top_keel": 0.08, "upper_shelf": 0.07, "bot_keel": 0.09}),
        ("neck_base", sh_y - 0.26 * sc, sh.z + 0.20 * sc, chest_bot + 0.18 * sc, g["neck"][0] * sc * 1.04 * bulk, -11.0,
         {"top_keel": 0.08, "bot_keel": 0.08, "dorsal_groove": 0.05, "flank_bulge": 0.06}),
    ]
    for tag, yv, zt, zb, rx, pitch, shp in sh_specs:
        cz = 0.5 * (zt + zb)
        stations.append((tag, yv, cz, rx, max(0.08, zt - cz), max(0.08, cz - zb), pitch, shp, cage_ops.REGION_BODY))

    # Short, heavy muscular ceratopsian neck -> occiput (6 rings: indices 26..31)
    n1 = bones["neck_01"][1]
    n2 = bones["neck_02"][1]
    nr0, _, nr2 = [v * sc * bulk for v in g["neck"]]
    h_depth = spec["head"]["depth"] * sc
    h_width = spec["head"]["width"] * sc

    neck_ctrl = [
        Vector((0.0, sh_y - 0.26 * sc, 0.5 * ((sh.z + 0.20 * sc) + (chest_bot + 0.18 * sc)))),
        Vector((0.0, n1.y + 0.04 * sc, n1.z - 0.03 * sc)),
        Vector((0.0, n2.y + 0.05 * sc, n2.z - 0.025 * sc)),
    ]
    neck_pts = _bezier(neck_ctrl, 7)[1:]
    neck_pitches = (-10.0, -7.0, -3.0, 3.0, 10.0, 18.0)
    for idx, (pt, pitch) in enumerate(zip(neck_pts, neck_pitches)):
        t = (idx + 1) / 6.0
        if idx < 5:
            rx = nr0 * 1.00 * (1.0 - t) + nr2 * 0.90 * t
            rz_top = nr0 * 0.96 * (1.0 - t) + h_depth * 0.48 * t
            rz_bot = nr0 * 1.02 * (1.0 - t) + h_depth * 0.56 * t
            shp = {"top_keel": 0.07, "bot_keel": 0.08, "flank_bulge": 0.06}
        else:
            rx = h_width * 0.55
            rz_top = h_depth * 0.48
            rz_bot = h_depth * 0.58
            shp = {"top_keel": 0.06, "upper_shelf": 0.08, "bot_keel": 0.06}
        stations.append((f"neck_{idx:02d}", pt.y, pt.z, rx, rz_top, rz_bot, pitch, shp, cage_ops.REGION_BODY))

    return stations


def hind_stations(frame, side, stage):
    s = float(side)
    bones = frame["bones"]
    g = frame["spec"]["girth"]
    sc = frame["scale"]
    bulk = (0.95, 1.02, 1.10)[stage]
    suf = "l" if side > 0 else "r"

    hip = bones[f"thigh_{suf}"][0]
    knee = bones[f"shin_{suf}"][0]
    ankle = bones[f"foot_{suf}"][0]
    ball = bones[f"toe_{suf}"][0]

    th0, th1 = g["thigh"][0] * sc * bulk, g["thigh"][1] * sc * bulk
    sh0, sh1 = g["shin"][0] * sc * bulk, g["shin"][1] * sc * bulk
    m0, m1 = g["meta"][0] * sc * bulk, g["meta"][1] * sc * bulk

    return [
        ("hip_top",   hip.lerp(knee, 0.16) + Vector((s * 0.032 * sc, 0.012 * sc, 0.0)), th0 * 0.84, th0 * 1.18, 0.14, 0.22),
        ("thigh_mid", hip.lerp(knee, 0.48) + Vector((s * 0.020 * sc, 0.005 * sc, 0.0)), th0 * 0.74, th0 * 0.98, 0.16, 0.18),
        ("thigh_lo",  hip.lerp(knee, 0.78) + Vector((s * 0.008 * sc, -0.01 * sc, 0.0)), th1 * 0.96, th1 * 1.14, 0.16, 0.10),
        ("knee_up",   hip.lerp(knee, 0.90),                                              th1 * 0.88, th1 * 1.02, 0.18, 0.08),
        ("knee_mid",  knee + Vector((0.0, -0.01 * sc, 0.0)),                             sh0 * 0.88, sh0 * 1.04, 0.20, 0.10),
        ("knee_lo",   knee.lerp(ankle, 0.18),                                            sh0 * 0.88, sh0 * 1.08, 0.10, 0.20),
        ("calf_mid",  knee.lerp(ankle, 0.46),                                            sh0 * 0.78, sh0 * 0.94, 0.08, 0.18),
        ("shin_lo",   knee.lerp(ankle, 0.76),                                            sh1 * 0.86, sh1 * 0.96, 0.06, 0.14),
        ("ankle_up",  knee.lerp(ankle, 0.92),                                            sh1 * 0.86, sh1 * 0.98, 0.08, 0.16),
        ("ankle_mid", ankle,                                                             m0 * 0.98,  m0 * 1.08,  0.10, 0.16),
        ("meta_mid",  ankle.lerp(ball, 0.48),                                            m0 * 0.96,  m0 * 1.02,  0.08, 0.10),
        ("ball_top",  ankle.lerp(ball, 0.84),                                            m1 * 1.10,  m1 * 1.12,  0.08, 0.10),
    ]


def fore_stations(frame, side, stage):
    s = float(side)
    bones = frame["bones"]
    g = frame["spec"]["girth"]
    sc = frame["scale"]
    bulk = (0.95, 1.02, 1.10)[stage]
    suf = "l" if side > 0 else "r"

    sh = bones[f"upperarm_{suf}"][0]
    elbow = bones[f"forearm_{suf}"][0]
    wrist = bones[f"hand_{suf}"][0]
    palm = bones[f"finger_{suf}"][0]

    a0, a1, a2, a3 = [v * sc * bulk for v in g["arm"]]
    return [
        ("sh_cap",    sh.lerp(elbow, 0.16) + Vector((s * 0.030 * sc, 0.012 * sc, 0.0)), a0 * 1.02, a0 * 1.18, 0.12, 0.22),
        ("hum_mid",   sh.lerp(elbow, 0.52) + Vector((s * 0.014 * sc, 0.012 * sc, 0.0)), a0 * 0.88, a0 * 1.02, 0.10, 0.20),
        ("elb_up",    sh.lerp(elbow, 0.84),                                             a1 * 0.94, a1 * 1.10, 0.08, 0.22),
        ("elb_mid",   elbow + Vector((s * 0.006 * sc, 0.012 * sc, 0.0)),                a1 * 0.92, a1 * 1.12, 0.08, 0.24),
        ("elb_lo",    elbow.lerp(wrist, 0.22),                                          a1 * 0.90, a1 * 1.02, 0.10, 0.16),
        ("rad_mid",   elbow.lerp(wrist, 0.54),                                          a2 * 0.98, a2 * 1.04, 0.10, 0.12),
        ("rad_lo",    elbow.lerp(wrist, 0.82),                                          a2 * 0.94, a2 * 0.98, 0.08, 0.10),
        ("wrist_mid", wrist,                                                            a3 * 1.02, a3 * 1.06, 0.08, 0.10),
        ("meta_f",    wrist.lerp(palm, 0.50),                                           a3 * 1.06, a3 * 1.10, 0.10, 0.10),
        ("palm_top",  wrist.lerp(palm, 0.84),                                           a3 * 1.14, a3 * 1.16, 0.10, 0.10),
    ]


def horn_curve(frame, horn_cfg, side_sign, stage, n_samples=8):
    """Build curved 3D horn centerline emerging PROUDLY outward from the skull surface (zero inward fold!)."""
    bones = frame["bones"]
    spec = frame["spec"]
    sc = frame["scale"]
    sb, _, fwd, up, hlen = head_basis(bones)
    hdepth = spec["head"]["depth"] * sc
    hwidth = spec["head"]["width"] * sc

    def aim(v):
        ah, rise, out = v
        return (fwd * ah + up * rise + Vector((side_sign * out, 0.0, 0.0))).normalized()

    b_al, b_up, b_ac = horn_cfg["base"]
    # Frame the majestic ceratopsian brow horns cleanly apart above the orbits (no crowding at midline!)
    is_brow = b_ac > 0.1
    b_ac_eff = b_ac * 1.18 if is_brow else b_ac
    base = sb + fwd * (b_al * hlen) + up * (b_up * hdepth) + Vector((side_sign * b_ac_eff * hwidth, 0.0, 0.0))
    length = horn_cfg["length"] * hdepth
    base_r = horn_cfg["radius"] * hdepth
    aim_v = list(horn_cfg["aim"])
    tip_v = list(horn_cfg["tip_aim"])
    if is_brow:
        aim_v[2] += 0.11
        tip_v[2] += 0.04
        tip_v[1] += 0.08  # subtle classic ceratopsian forward-then-upward S-curve!
    start_d = aim(aim_v)
    tip_d = aim(tip_v)
    # Start cleanly AT/OUTSIDE the cranial boss surface (NEVER behind the extracted skull patch!)
    start_pt = base + start_d * (base_r * 0.36)
    mid = base + start_d * (length * 0.56)
    tip = mid + tip_d * (length * 0.48)
    if abs(side_sign) > 0.5 and stage >= 1 and b_ac > 0.1:
        asym = 0.020 * hdepth * (1.0 if side_sign > 0 else -0.55) * (1.0 if stage == 1 else 1.4)
        tip = tip + up * asym

    pts = _bezier([start_pt, mid, tip], n_samples)
    worn = spec.get("worn", 0.0)
    stations = []
    for i, pt in enumerate(pts):
        t = i / max(n_samples - 1, 1)
        if i == 0:
            tang = (pts[1] - pts[0]).normalized()
        elif i == n_samples - 1:
            tang = (pts[-1] - pts[-2]).normalized()
        else:
            tang = (pts[i + 1] - pts[i - 1]).normalized()
        collar = 1.18 if i == 0 else (1.05 if i == 1 else 1.0)
        taper = (1.0 - 0.89 * (t ** 1.15)) + 0.08 * worn * (t ** 2)
        r = base_r * collar * max(0.08, taper)
        stations.append((pt, tang, r, t))
    return stations
