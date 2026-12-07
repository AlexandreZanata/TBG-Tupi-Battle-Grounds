"""Anatomical blueprint, 34-bone landmarks, and quad-flow cross-sections for Tyrannosaurus rex.

Coordinates follow TBG/Blender conventions (`+Z` up, `-Y` forward, `+X` left, metric).
Supports both the 13.13 m colossal wild boss (`theropod_colossal_v1`) and the 7.40 m
heroic playable apex mount (`tyrannosaurus_mount_v1`) via uniform anatomical scaling
anchored to `length_m / 13.13`.
"""

from mathutils import Vector
from generators.sculpt.sdf import Prim


def cone(head, tail, ra, rb, bones, aspect=(1.0, 1.0), blend=0.10):
    return Prim("cone", head, tail, ra, rb, aspect, k=blend, bones=tuple(bones))


def mass(center, radii, bones, axis=(0, -1, 0), blend=0.12, carve=False):
    return Prim(
        "ellipsoid",
        center,
        radii=radii,
        axis=axis,
        k=blend,
        bones=tuple(bones),
        subtract=carve,
    )


def make():
    """Canonical 13.13 m Tyrannosaurus bone coordinates (preserved for compatibility)."""
    skull = (0, -3.52, 3.85)
    snout = (0, -5.06, 3.74)
    tail = [
        (0, 0.90, 3.28),
        (0, 1.90, 3.15),
        (0, 3.05, 2.95),
        (0, 4.36, 2.79),
        (0, 5.68, 2.83),
        (0, 6.92, 2.94),
        (0, 8.04, 3.01),
    ]
    spine = [(0, 0.68, 3.31), (0, -0.28, 3.39), (0, -1.35, 3.37), (0, -2.12, 3.39)]
    neck = [spine[-1], (0, -2.61, 3.53), (0, -3.05, 3.79), skull]
    bones = {
        "root": ((0, 0, 0), (0, -0.5, 0)),
        "pelvis": (spine[0], (0, 0.12, 3.36)),
        "head": (skull, snout),
        "jaw": ((0, -3.59, 3.54), (0, -4.98, 3.45)),
    }
    for prefix, points in (("spine", spine), ("neck", neck), ("tail", tail)):
        for i, (a, b) in enumerate(zip(points, points[1:]), 1):
            bones[f"{prefix}_{i:02}"] = (a, b)

    for side, sg in (("l", 1), ("r", -1)):
        def pt(x, y, z):
            return (x * sg, y, z)

        eye = pt(0.415, -3.94, 4.02)
        bones[f"eye_{side}"] = (eye, pt(0.48, -4.08, 4.025))
        bones[f"lid_{side}"] = (
            (eye[0], eye[1], eye[2] + 0.045),
            (0.48 * sg, -4.08, 4.070),
        )
        shoulder, elbow, wrist, hand = (
            pt(0.56, -1.74, 3.05),
            pt(0.64, -1.53, 2.63),
            pt(0.62, -1.92, 2.60),
            pt(0.65, -2.10, 2.53),
        )
        hip, knee, ankle, foot = (
            pt(0.59, 0.57, 3.29),
            pt(0.68, -0.21, 2.11),
            pt(0.71, 0.59, 0.99),
            pt(0.71, 0.32, 0.20),
        )
        finger, toe = pt(0.70, -2.18, 2.44), pt(0.71, -0.44, 0.11)
        for chain, points in (
            (("arm", "forearm", "hand", "finger"), (shoulder, elbow, wrist, hand, finger)),
            (("thigh", "shin", "foot", "toe"), (hip, knee, ankle, foot, toe)),
        ):
            for joint, a, b in zip(chain, points, points[1:]):
                bones[f"{joint}_{side}"] = (a, b)
    return {k: (Vector(a), Vector(b)) for k, (a, b) in bones.items()}, [], []


def reference_frame(recipe):
    """Build scaled anatomical landmarks and skull/limb metrics for `Tyrannosaurus rex`."""
    anat = (recipe or {}).get("sections", recipe or {}).get("anatomy", {})
    length_m = float(anat.get("length_m", 13.13))
    w_scale = float(anat.get("body_width_scale", 1.0))
    h_scale = float(anat.get("head_scale", 1.0))
    sc = length_m / 13.13

    raw_bones, _, _ = make()
    bones = {}
    for name, (a, b) in raw_bones.items():
        if name == "root":
            bones[name] = (Vector((0.0, 0.0, 0.0)), Vector((0.0, -0.5 * sc, 0.0)))
        else:
            bones[name] = (
                Vector((a.x * sc * w_scale, a.y * sc, a.z * sc)),
                Vector((b.x * sc * w_scale, b.y * sc, b.z * sc)),
            )

    skull_base = bones["head"][0].copy()
    snout = bones["head"][1].copy()
    head_vec = snout - skull_base
    head_len = head_vec.length * h_scale
    head_fwd = head_vec.normalized()
    # `head_fwd` points toward `-Y` (`head_fwd.y < 0`), so `+Z` dorsal up is `(0, head_fwd.z, -head_fwd.y)`!
    head_up = Vector((0.0, head_fwd.z, -head_fwd.y)).normalized()

    # Iconic *Tyrannosaurus rex* proportions: broad crushing rear cranium, deep heavy boxy snout!
    head_width = 1.04 * sc * w_scale * h_scale
    head_depth = 0.94 * sc * h_scale

    # Binocular forward-angled tyrannosaur eyes nested snugly under thick lacrimal/postorbital brows
    eye_c_l = skull_base + head_fwd * (0.29 * head_len) + head_up * (0.17 * head_depth) + Vector((0.405 * head_width, 0.0, 0.0))
    eye_c_r = Vector((-eye_c_l.x, eye_c_l.y, eye_c_l.z))
    # Stereoscopic ~32 deg forward gaze (true T-Rex binocular overlap!)
    gaze_l = Vector((0.83, -0.55, 0.03)).normalized()
    gaze_r = Vector((-0.83, -0.55, 0.03)).normalized()
    eye_r = 0.074 * sc * h_scale

    # Sync eye & lid bones directly to the sculpted binocular orbital center
    bones["eye_l"] = (eye_c_l.copy(), eye_c_l + gaze_l * (0.14 * sc))
    bones["eye_r"] = (eye_c_r.copy(), eye_c_r + gaze_r * (0.14 * sc))
    bones["lid_l"] = (eye_c_l + Vector((0.0, 0.0, 0.045 * sc)), eye_c_l + gaze_l * (0.14 * sc) + Vector((0.0, 0.0, 0.045 * sc)))
    bones["lid_r"] = (eye_c_r + Vector((0.0, 0.0, 0.045 * sc)), eye_c_r + gaze_r * (0.14 * sc) + Vector((0.0, 0.0, 0.045 * sc)))

    # Sculpted twin rugose lacrimal brow bosses (broad low Tyrannosaurus supraorbital ridges, zero back-fold!)
    def _crest_stations(side):
        p0 = skull_base + head_fwd * (0.29 * head_len) + head_up * (0.37 * head_depth) + Vector((side * 0.30 * head_width, 0.0, 0.0))
        p1 = p0 + head_fwd * (0.035 * head_len) + head_up * (0.068 * head_depth) + Vector((side * 0.055 * head_width, 0.0, 0.0))
        p2 = p1 + head_fwd * (0.025 * head_len) + head_up * (0.035 * head_depth) + Vector((side * 0.025 * head_width, 0.0, 0.0))
        t0 = (p1 - p0).normalized()
        t1 = (p2 - p1).normalized()
        return [
            (p0, t0, 0.115 * sc * h_scale, 0.0),
            (p1, t1, 0.082 * sc * h_scale, 0.60),
            (p2, t1, 0.042 * sc * h_scale, 1.0),
        ]

    return {
        "bones": bones,
        "scale": sc,
        "w_scale": w_scale,
        "h_scale": h_scale,
        "length_m": length_m,
        "skull_base": skull_base,
        "snout": snout,
        "head_fwd": head_fwd,
        "head_up": head_up,
        "head_len": head_len,
        "head_width": head_width,
        "head_depth": head_depth,
        "eye_center_l": eye_c_l,
        "eye_center_r": eye_c_r,
        "gaze_l": gaze_l,
        "gaze_r": gaze_r,
        "eye_radius": eye_r,
        "mouth_corner": skull_base + head_fwd * (0.16 * head_len) + head_up * (-0.20 * head_depth),
        "mouth_tip": skull_base + head_fwd * (0.98 * head_len) + head_up * (-0.18 * head_depth),
        "brow_l_stations": _crest_stations(1.0),
        "brow_r_stations": _crest_stations(-1.0),
    }


def axial_stations(lm):
    """28 axial rings `(cy, cz, rx, rzt, rzb, pitch_deg, shape, is_tail)` from tail tip -> occiput.

    Indices:
      0..8  : counterbalancing muscular tyrannosaur tail (tapering whip-free tip -> giant caudofemoralis!)
      9..13 : pelvic hip socket span (`r=9..13`, 4 axial quads bridging cleanly to pillar hindlimbs)
      14..16: deep barrel thorax & gastralia belly (`spine_01` saddle cradle around `r=13..15`!)
      17..19: anterior pectoral shoulder span (`r=17..19`, 2 axial quads bridging tiny 2-fingered arms)
      20..27: massive muscular S-arched tyrannosaur neck climbing to heavy occipital cranium
    """
    sc = lm["scale"]
    ws = lm["w_scale"]

    _SHAPES = {
        "tail": {"top_keel": 0.08, "bot_keel": 0.07, "flank_bulge": 0.04, "lower_tuck": 0.06},
        "pelvis": {"dorsal_groove": 0.06, "upper_shelf": 0.09, "flank_bulge": 0.06, "lower_tuck": 0.08},
        "torso": {"dorsal_groove": 0.05, "upper_shelf": 0.06, "flank_bulge": 0.12, "bot_keel": 0.06, "lower_tuck": 0.10},
        "neck": {"top_keel": 0.06, "bot_keel": 0.09, "flank_bulge": 0.05, "lower_tuck": 0.05},
    }

    def s(y, z, rx, rzt, rzb, pitch, shape, is_tail=False):
        return (y * sc, z * sc, rx * sc * ws, rzt * sc, rzb * sc, pitch, _SHAPES[shape], is_tail)

    return [
        # Tail (r=0..8)
        s(7.92, 3.01, 0.055, 0.068, 0.060, 2.0, "tail", True),
        s(7.15, 2.95, 0.100, 0.125, 0.105, 1.5, "tail", True),
        s(6.20, 2.86, 0.165, 0.210, 0.175, 0.0, "tail", True),
        s(5.15, 2.81, 0.245, 0.305, 0.265, -2.0, "tail", True),
        s(4.10, 2.82, 0.340, 0.415, 0.365, -4.5, "tail", True),
        s(3.10, 2.94, 0.445, 0.515, 0.480, -6.5, "tail", True),
        s(2.25, 3.10, 0.545, 0.605, 0.585, -6.5, "tail", True),
        s(1.60, 3.22, 0.630, 0.680, 0.665, -5.0, "tail", True),
        s(1.15, 3.30, 0.690, 0.725, 0.720, -3.0, "tail", True),
        # Pelvis / Hindlimb socket span (r=9..13, 4 quads across y = 0.85 .. -0.15)
        s(0.85, 3.34, 0.725, 0.765, 0.760, -1.5, "pelvis"),
        s(0.58, 3.36, 0.745, 0.785, 0.790, 0.0, "pelvis"),
        s(0.30, 3.37, 0.750, 0.795, 0.835, 1.0, "pelvis"),
        s(0.02, 3.36, 0.742, 0.790, 0.895, 1.5, "torso"),
        s(-0.24, 3.34, 0.735, 0.780, 0.940, 1.0, "torso"),  # spine_01 saddle center (`half_width ~ 0.414 m` at mount scale!)
        # Deep barrel thorax & gastralia belly (r=14..16)
        s(-0.62, 3.30, 0.755, 0.795, 0.985, 0.0, "torso"),
        s(-1.02, 3.28, 0.750, 0.790, 0.960, -2.0, "torso"),
        s(-1.38, 3.29, 0.720, 0.770, 0.895, -4.5, "torso"),
        # Pectoral shoulder span (r=17..19, 2 quads bridging tiny forelimbs around y = -1.74)
        s(-1.60, 3.32, 0.680, 0.745, 0.820, -7.5, "torso"),
        s(-1.82, 3.36, 0.640, 0.715, 0.740, -10.5, "torso"),
        s(-2.06, 3.42, 0.595, 0.675, 0.665, -14.0, "neck"),
        # Massive muscular S-arched tyrannosaur neck (r=20..27 -> occiput at y=-3.46)
        s(-2.32, 3.49, 0.555, 0.625, 0.605, -17.5, "neck"),
        s(-2.58, 3.57, 0.525, 0.585, 0.560, -20.0, "neck"),
        s(-2.82, 3.66, 0.505, 0.555, 0.525, -19.5, "neck"),
        s(-3.04, 3.74, 0.495, 0.535, 0.500, -16.0, "neck"),
        s(-3.24, 3.80, 0.495, 0.520, 0.485, -10.0, "neck"),
        s(-3.40, 3.84, 0.505, 0.510, 0.480, -4.5, "neck"),
        s(-3.50, 3.85, 0.515, 0.505, 0.475, -1.5, "neck"),
    ]


def leg_stations(lm, side):
    """12 stations `(center, dir, rx, ry, front_bulge, rear_bulge)` from hip to ankle/foot."""
    suf = "l" if side > 0 else "r"
    bones = lm["bones"]
    sc = lm["scale"]
    ws = lm["w_scale"]

    hip = bones[f"thigh_{suf}"][0]
    knee = bones[f"shin_{suf}"][0]
    ankle = bones[f"foot_{suf}"][0]
    ball = bones[f"toe_{suf}"][0]

    d_th = (knee - hip).normalized()
    d_sh = (ankle - knee).normalized()
    d_mt = (ball - ankle).normalized()

    def lerp(a, b, t):
        return a.lerp(b, t)

    return [
        # Massive teardrop T-Rex thigh (massive quadriceps front + caudofemoralis rear!)
        (lerp(hip, knee, 0.10), d_th, 0.36 * sc * ws, 0.56 * sc, 0.16, 0.24),
        (lerp(hip, knee, 0.35), d_th, 0.34 * sc * ws, 0.50 * sc, 0.14, 0.22),
        (lerp(hip, knee, 0.65), d_th, 0.30 * sc * ws, 0.40 * sc, 0.10, 0.14),
        (lerp(hip, knee, 0.88), d_th, 0.26 * sc * ws, 0.31 * sc, 0.12, 0.06),
        # Sculpted knee joint
        (knee, (d_th + d_sh).normalized(), 0.24 * sc * ws, 0.28 * sc, 0.10, 0.05),
        # Bulging muscular gastrocnemius drumstick calf + crisp Achilles taper!
        (lerp(knee, ankle, 0.22), d_sh, 0.23 * sc * ws, 0.30 * sc, 0.06, 0.22),
        (lerp(knee, ankle, 0.48), d_sh, 0.19 * sc * ws, 0.24 * sc, 0.04, 0.16),
        (lerp(knee, ankle, 0.74), d_sh, 0.15 * sc * ws, 0.17 * sc, 0.02, 0.08),
        # Avian ankle / intertarsal joint
        (ankle, (d_sh + d_mt).normalized(), 0.14 * sc * ws, 0.16 * sc, 0.02, 0.10),
        # Stout avian tarsometatarsus
        (lerp(ankle, ball, 0.35), d_mt, 0.135 * sc * ws, 0.155 * sc, 0.02, 0.06),
        (lerp(ankle, ball, 0.72), d_mt, 0.145 * sc * ws, 0.165 * sc, 0.03, 0.05),
        (ball + Vector((0.0, 0.0, 0.06 * sc)), Vector((0.0, 0.0, -1.0)), 0.165 * sc * ws, 0.185 * sc, 0.04, 0.04),
    ]


def arm_stations(lm, side):
    """6 stations `(center, dir, rx, ry)` for iconic muscular tiny 2-fingered T-Rex forelimb."""
    suf = "l" if side > 0 else "r"
    bones = lm["bones"]
    sc = lm["scale"]
    ws = lm["w_scale"]

    sh = bones[f"arm_{suf}"][0]
    el = bones[f"forearm_{suf}"][0]
    wr = bones[f"hand_{suf}"][0]
    hd = bones[f"finger_{suf}"][0]

    d1 = (el - sh).normalized()
    d2 = (wr - el).normalized()
    d3 = (hd - wr).normalized()

    return [
        (sh.lerp(el, 0.20), d1, 0.135 * sc * ws, 0.145 * sc),
        (sh.lerp(el, 0.65), d1, 0.105 * sc * ws, 0.112 * sc),
        (el, (d1 + d2).normalized(), 0.092 * sc * ws, 0.098 * sc),
        (el.lerp(wr, 0.55), d2, 0.076 * sc * ws, 0.082 * sc),
        (wr, (d2 + d3).normalized(), 0.065 * sc * ws, 0.070 * sc),
        (hd, d3, 0.058 * sc * ws, 0.064 * sc),
    ]
