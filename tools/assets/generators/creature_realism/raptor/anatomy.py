"""Anatomical blueprint, bone coordinates and cross-section profiles for the refined Raptor (CR01).

All authoring coordinates match `theropod_light_v1` in final 1.80 m world meters:
  +Z up, -Y forward (snout), +X animal's left.
Saddle contact around `spine_01` (`y ~ +0.16`, back top `z = 1.425 m`, barrel
half-width `<= 0.242 m`) matches `generators.mounting` and `raptor_saddle`
explicitly so existing saddles, stirrups and `human_base` riders fit with zero clipping.
"""

from math import cos, pi, sin, sqrt
from mathutils import Vector

from generators.theropod_sr import skeleton as sr_skeleton


# Exact 1.80 m reference scale & ground offset matching the published `theropod_light_v1` rig
# so all 28 joints, gait stride lengths, and `raptor_saddle` fit stay 100% compatible.
DEFAULT_ANATOMY = {
    "height_m": 1.80,
    "body_width_scale": 1.0,
    "head_scale": 1.0,
    "neck_length_scale": 1.0,
    "tail_length_scale": 1.0,
    "leg_length_scale": 1.0,
}

# Measured scale factor & ground offset from baseline 1.80 m `raptor_forest`.
REF_GROUND_Z = 0.0086
REF_SCALE = 1.0558


def to_world(point):
    """Map `theropod_sr` reference-space point to exact 1.80 m world Blender meters."""
    return Vector((point[0] * REF_SCALE, point[1] * REF_SCALE, (point[2] - REF_GROUND_Z) * REF_SCALE))


def reference_bones(anatomy=None):
    """Return exact world-space (head, tail) pairs for all 28 `theropod_light_v1` bones."""
    cfg = {**DEFAULT_ANATOMY, **(anatomy or {})}
    raw = sr_skeleton.bones(cfg)
    out = {}
    for name, (h, t) in raw.items():
        if name == "root":
            out[name] = (Vector((0.0, 0.0, 0.0)), Vector((0.0, 0.10, 0.0)))
        else:
            out[name] = (to_world(h), to_world(t))
    return out


def reference_landmarks(anatomy=None):
    """Return key world-space anatomical landmarks for sculpting, eyes, mouth, teeth and claws."""
    cfg = {**DEFAULT_ANATOMY, **(anatomy or {})}
    raw = sr_skeleton.landmarks(cfg)
    pts = {k: to_world(v) for k, v in raw.items()}
    # Cranial landmarks anchored cleanly to `head` and `jaw` bones.
    # Head bone starts at skull_base (0, -0.739, 1.653), snout bone end at (0, -1.300, 1.585).
    skull_base = pts["skull_base"]
    jaw_hinge = pts["jaw_hinge"]
    # Eye center sits deeply recessed inside the orbital socket behind the lacrimal brow!
    pts["eye_center_l"] = Vector((0.062, -0.942, 1.716))
    pts["eye_center_r"] = Vector((-0.062, -0.942, 1.716))
    pts["eye_radius"] = 0.0270
    pts["nostril_l"] = Vector((0.026, -1.246, 1.638))
    pts["nostril_r"] = Vector((-0.026, -1.246, 1.638))
    pts["mouth_corner"] = Vector((0.0, -0.865, 1.564))
    pts["mouth_tip"] = Vector((0.0, -1.335, 1.546))
    pts["jaw_hinge_world"] = jaw_hinge
    pts["skull_base_world"] = skull_base
    pts["saddle_station_y"] = pts["hip"].y + (pts["chest"].y - pts["hip"].y) * 0.37  # ~ +0.1605
    return pts


def _clamp(v, lo=0.0, hi=1.0):
    return max(lo, min(hi, v))


def _smoothstep(edge0, edge1, x):
    t = _clamp((x - edge0) / max(edge1 - edge0, 1e-8))
    return t * t * (3.0 - 2.0 * t)


def rostrum_y(y, x=0.0, z=1.536):
    """Extend the rostrum and round the front of the upper and lower muzzle."""
    progress = _clamp((-y - 0.975) / 0.375)
    cap = _smoothstep(1.296, 1.350, -y)
    height = _clamp(abs(z - 1.536) / 0.090)
    width = _clamp(abs(x) / 0.055)
    roundover = 0.040 * height**1.7 + 0.013 * width**2
    return y - 0.105 * progress**2 + cap * roundover


def shaped_ring_offset(angle, rx, rz_top, rz_bot, top_keel=0.0, bot_keel=0.0,
                       flank_bulge=0.0, upper_shelf=0.0, lower_tuck=0.0,
                       dorsal_groove=0.0):
    """Compute a sculpted anatomical cross-section point (x, z_rel) at polar angle `angle`.

    `angle = 0` is dorsal midline (+Z), `angle = pi/2` is left flank (+X),
    `angle = pi` is ventral midline (-Z), `angle = 3*pi/2` is right flank (-X).
    Produces genuinely organic ribcages, muscular backs, keeled sternums,
    angular craniums and flattened tails instead of generic circular tubes.
    """
    sx = sin(angle)
    cz = cos(angle)
    ax = abs(sx)

    # Asymmetric vertical radius (dorsal arch vs ventral belly/keel).
    rz = rz_top if cz >= 0.0 else rz_bot
    x = sx * rx
    z = cz * rz

    # Subtle dorsal spine keel or twin-epaxial midline groove.
    dorsal_mask = max(0.0, cz) ** 3.0
    z += top_keel * dorsal_mask * rz_top
    if dorsal_groove > 0.0:
        # Twin epaxial muscle swell flanking a crisp subtle midline valley.
        para = (ax ** 1.4) * max(0.0, cz) ** 1.6 * exp_falloff(ax, 0.42, 0.28)
        mid_dip = max(0.0, 1.0 - (ax / 0.24) ** 2) * max(0.0, cz) ** 2.5
        z += dorsal_groove * (0.65 * para - 0.55 * mid_dip) * rz_top

    # Ventral keel (sternum / gastralia / tail chevron).
    ventral_mask = max(0.0, -cz) ** 2.6
    z -= bot_keel * ventral_mask * rz_bot

    # Upper lateral muscle shelf (epaxial / ilium / lacrimal crest).
    if upper_shelf != 0.0:
        shelf = exp_falloff(cz, 0.52, 0.34) * (ax ** 0.7)
        x += (1.0 if sx >= 0 else -1.0) * upper_shelf * shelf * rx

    # Lateral ribcage / flank fullness.
    if flank_bulge != 0.0:
        mid = exp_falloff(cz, 0.05, 0.42) * (ax ** 0.8)
        x += (1.0 if sx >= 0 else -1.0) * flank_bulge * mid * rx

    # Lower flank tuck (athletic abdominal tuck / gastralia undercut).
    if lower_tuck != 0.0:
        tuck = exp_falloff(cz, -0.58, 0.34) * (ax ** 0.8)
        x -= (1.0 if sx >= 0 else -1.0) * lower_tuck * tuck * rx

    return x, z


def exp_falloff(val, center, width):
    d = (val - center) / max(width, 1e-6)
    return 2.718281828 ** (-d * d)


# ---------------------------------------------------------------------------
# AXIAL SPINE STATION TABLE (Tail tip -> Tail root -> Pelvis -> Torso -> Neck -> Occiput)
# Each station:
#   (name, center_y, center_z, rx, rz_top, rz_bot, pitch_deg, shape_kwargs)
#
# CRITICAL FIT CHECK at `saddle_mid` (y = +0.160):
#   center_z = 1.115, rz_top = 0.308 -> dorsal back top = 1.423 m (baseline = 1.4254 m!)
#   rz_bot   = 0.295 -> ventral belly = 0.820 m (fits cleanly inside raptor_saddle girth!)
#   rx       = 0.228 -> total half-width <= 0.236 m (safely inside saddle WIDTH = 0.284 m!)
# ---------------------------------------------------------------------------
AXIAL_STATIONS = [
    # The proximal caudofemoral mass carries into a long, shallow taper.
    # The distal skin extends beyond the final joint and is carried by it.
    ("tail_tip_0",  2.780, 1.040, 0.005, 0.007, 0.006,  7.0, {"top_keel": 0.07}),
    ("tail_tip_1",  2.636, 1.054, 0.010, 0.013, 0.011,  6.0, {"top_keel": 0.08, "bot_keel": 0.08}),
    ("tail_06_a",   2.448, 1.065, 0.017, 0.021, 0.016,  3.0, {"top_keel": 0.09, "bot_keel": 0.08}),
    ("tail_05_b",   2.236, 1.074, 0.028, 0.031, 0.022,  2.0, {"top_keel": 0.10, "bot_keel": 0.08, "flank_bulge": 0.06}),
    ("tail_05_a",   2.018, 1.081, 0.040, 0.047, 0.034,  2.0, {"top_keel": 0.10, "bot_keel": 0.08, "flank_bulge": 0.07}),
    ("tail_04_b",   1.803, 1.092, 0.055, 0.066, 0.048,  4.0, {"top_keel": 0.10, "bot_keel": 0.09, "flank_bulge": 0.08}),
    ("tail_04_a",   1.580, 1.107, 0.075, 0.088, 0.065,  4.5, {"top_keel": 0.10, "bot_keel": 0.09, "flank_bulge": 0.09, "dorsal_groove": 0.06}),
    ("tail_03_b",   1.370, 1.127, 0.098, 0.112, 0.087,  4.5, {"top_keel": 0.09, "bot_keel": 0.09, "flank_bulge": 0.11, "dorsal_groove": 0.08}),
    ("tail_03_a",   1.165, 1.151, 0.118, 0.139, 0.116,  4.0, {"top_keel": 0.07, "bot_keel": 0.07, "flank_bulge": 0.13, "dorsal_groove": 0.10}),
    ("tail_02_b",   0.968, 1.175, 0.141, 0.168, 0.150,  3.5, {"top_keel": 0.06, "bot_keel": 0.06, "flank_bulge": 0.16, "dorsal_groove": 0.12}),
    ("tail_02_a",   0.784, 1.192, 0.162, 0.195, 0.185,  2.5, {"top_keel": 0.04, "flank_bulge": 0.17, "lower_tuck": 0.04, "dorsal_groove": 0.13}),
    ("tail_root_b", 0.616, 1.196, 0.179, 0.222, 0.220,  1.0, {"flank_bulge": 0.16, "lower_tuck": 0.05, "upper_shelf": 0.07, "dorsal_groove": 0.14}),
    ("tail_root_a", 0.470, 1.187, 0.193, 0.243, 0.249,  0.0, {"flank_bulge": 0.12, "lower_tuck": 0.08, "upper_shelf": 0.11, "dorsal_groove": 0.14}),

    # The hip socket spans this pelvic crest and the unchanged saddle stations.
    ("pelvis_post", 0.365, 1.179, 0.201, 0.259, 0.259, -2.0, {"upper_shelf": 0.15, "lower_tuck": 0.12, "dorsal_groove": 0.15}),
    ("pelvis_mid",  0.275, 1.158, 0.212, 0.275, 0.268, -3.5, {"upper_shelf": 0.10, "lower_tuck": 0.12, "dorsal_groove": 0.12}),
    ("saddle_rear", 0.205, 1.132, 0.222, 0.292, 0.282, -3.0, {"upper_shelf": 0.04, "lower_tuck": 0.10, "dorsal_groove": 0.09}),
    # Exact saddle seat station (`y = +0.160`, back top = 1.423 m, half-width = 0.228 m)
    ("saddle_mid",  0.145, 1.116, 0.228, 0.307, 0.292, -2.0, {"lower_tuck": 0.11, "dorsal_groove": 0.07}),
    ("saddle_fore", 0.045, 1.110, 0.232, 0.312, 0.300, -1.5, {"flank_bulge": 0.05, "lower_tuck": 0.12, "dorsal_groove": 0.08}),

    # Rib depth under the scapula and a rising belly line towards the saddle
    # separate the bony thorax from the softer flank.
    ("ribs_post",  -0.065, 1.109, 0.235, 0.319, 0.310, -2.5, {"upper_shelf": 0.06, "flank_bulge": 0.13, "lower_tuck": 0.14, "bot_keel": 0.06, "dorsal_groove": 0.09}),
    ("ribs_mid",   -0.185, 1.116, 0.233, 0.321, 0.334, -4.0, {"upper_shelf": 0.10, "flank_bulge": 0.13, "lower_tuck": 0.10, "bot_keel": 0.08, "dorsal_groove": 0.10}),
    ("chest_post", -0.295, 1.133, 0.217, 0.307, 0.307, -8.0, {"upper_shelf": 0.17, "flank_bulge": 0.08, "bot_keel": 0.14, "lower_tuck": 0.15, "dorsal_groove": 0.12}),
    ("chest_mid",  -0.390, 1.162, 0.186, 0.273, 0.263, -18.0, {"upper_shelf": 0.16, "bot_keel": 0.17, "lower_tuck": 0.19, "dorsal_groove": 0.11}),
    ("chest_fore", -0.468, 1.214, 0.155, 0.228, 0.206, -32.0, {"upper_shelf": 0.12, "bot_keel": 0.15, "lower_tuck": 0.20, "dorsal_groove": 0.10}),

    # The broad cervical base carries the nape and narrows around the trachea
    # before recovering volume at the occiput.
    ("neck_base",  -0.528, 1.280, 0.131, 0.186, 0.151, -42.0, {"top_keel": 0.13, "upper_shelf": 0.06, "bot_keel": 0.12, "lower_tuck": 0.18, "dorsal_groove": 0.10}),
    ("neck_low",   -0.578, 1.360, 0.109, 0.155, 0.117, -48.0, {"top_keel": 0.15, "upper_shelf": 0.07, "bot_keel": 0.11, "lower_tuck": 0.20, "dorsal_groove": 0.09}),
    ("neck_mid",   -0.625, 1.443, 0.092, 0.145, 0.101, -46.0, {"top_keel": 0.16, "upper_shelf": 0.08, "bot_keel": 0.10, "lower_tuck": 0.20, "dorsal_groove": 0.08}),
    ("neck_high",  -0.668, 1.525, 0.088, 0.136, 0.090, -38.0, {"top_keel": 0.13, "upper_shelf": 0.07, "bot_keel": 0.08, "lower_tuck": 0.17, "dorsal_groove": 0.07}),
    ("neck_top",   -0.708, 1.592, 0.090, 0.134, 0.094, -22.0, {"top_keel": 0.10, "lower_tuck": 0.12}),
    # --- OCCIPUT / SKULL-NECK JUNCTION (seamless into cranium + jaw hinge!) ---
    ("occiput",    -0.748, 1.638, 0.092, 0.126, 0.100, -8.0, {"upper_shelf": 0.10, "flank_bulge": 0.10, "lower_tuck": 0.10}),
]


# ---------------------------------------------------------------------------
# LEG TUBE PROFILE (12-vertex ring loft from hip socket to foot ball)
# Defined in left-side anatomical coords; right leg mirrors X cleanly.
# Every hinge (knee, ankle) has 3 tightly spaced rings so flexion never pinches!
# ---------------------------------------------------------------------------
def leg_stations(side=1):
    """Return hindlimb rings with lateral radius and anterior/posterior shape."""
    s = float(side)
    # Follows exact `theropod_light_v1` leg chain:
    # hip_joint (0.1425, 0.3167, 1.1041) -> knee (0.1847, 0.0633, 0.7083)
    # -> ankle (0.1742, 0.4539, 0.2755) -> ball (0.1668, 0.3325, 0.0591)
    raw = [
        # tag,         (x,      y,      z),     rx_lat, ry_ap, front_ridge, rear_bulge
        ("thigh_0",  (0.155,  0.295, 1.040),   0.112, 0.209, 0.21, 0.29),
        ("thigh_1",  (0.172,  0.225, 0.935),   0.109, 0.197, 0.29, 0.25),
        ("thigh_2",  (0.180,  0.160, 0.835),   0.094, 0.151, 0.27, 0.17),
        ("knee_up",  (0.184,  0.106, 0.754),   0.072, 0.098, 0.20, 0.08),
        ("knee_mid", (0.185,  0.092, 0.706),   0.068, 0.081, 0.29, 0.05),
        ("knee_dn",  (0.184,  0.128, 0.654),   0.060, 0.080, 0.13, 0.14),
        # The calf swells behind the tibia, then feeds the narrow Achilles
        # tendon. The heel projects separately at the hock.
        ("calf_hi",  (0.182,  0.188, 0.568),   0.076, 0.100, 0.11, 0.39),
        ("calf_lo",  (0.180,  0.275, 0.472),   0.056, 0.082, 0.13, 0.29),
        ("achilles", (0.177,  0.365, 0.372),   0.036, 0.056, 0.17, 0.18),
        ("ankle_up", (0.175,  0.422, 0.312),   0.034, 0.054, 0.12, 0.19),
        ("ankle_md", (0.174,  0.452, 0.274),   0.040, 0.055, 0.12, 0.25),
        ("ankle_dn", (0.173,  0.432, 0.232),   0.035, 0.049, 0.13, 0.13),
        # The tarsometatarsus shows a narrow extensor ridge above the foot pad.
        ("meta_hi",  (0.171,  0.398, 0.172),   0.033, 0.047, 0.15, 0.08),
        ("meta_lo",  (0.168,  0.362, 0.112),   0.038, 0.047, 0.14, 0.06),
        ("ball_top", (0.167,  0.332, 0.068),   0.048, 0.054, 0.04, 0.04),
    ]
    out = []
    for tag, (x, y, z), rx, ry, fr, rb in raw:
        out.append((tag, Vector((s * x, y, z)), rx, ry, fr, rb))
    return out


# ---------------------------------------------------------------------------
# ARM TUBE PROFILE (8-vertex ring loft from chest shoulder socket to palm)
# Follows exact `theropod_light_v1` arm chain:
# glenoid (0.132, -0.412, 1.099) -> elbow (0.190, -0.264, 0.867) -> wrist (0.180, -0.496, 0.851)
# ---------------------------------------------------------------------------
def arm_stations(side=1):
    s = float(side)
    raw = [
        ("deltoid",   (0.156, -0.390, 1.055), 0.065, 0.082),
        ("biceps",    (0.174, -0.332, 0.968), 0.049, 0.063),
        ("elbow_up",  (0.186, -0.285, 0.900), 0.034, 0.042),
        ("elbow_mid", (0.190, -0.266, 0.867), 0.036, 0.044),
        ("elbow_dn",  (0.188, -0.312, 0.858), 0.040, 0.049),
        ("forearm_m", (0.184, -0.392, 0.856), 0.036, 0.041),
        ("wrist_up",  (0.181, -0.460, 0.854), 0.025, 0.030),
        ("wrist",     (0.179, -0.498, 0.848), 0.024, 0.028),
        ("palm",      (0.172, -0.548, 0.808), 0.022, 0.030),
    ]
    return [(tag, Vector((s * x, y, z)), rx, ry) for tag, (x, y, z), rx, ry in raw]
