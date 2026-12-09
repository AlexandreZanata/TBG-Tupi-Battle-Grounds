"""Authored anatomy of the Frontier Fauna Library species (ADR-0069, docs/fauna/SEAMLESS-FAUNA.md).

Meters at an authored, near-life size; the build rescales the skeleton to the recipe's
snout-to-tail `length_m`. `skeleton` uses the Prehistoric Wildlife conventions
(`paleo.body.Skeleton`): limb segments are (length, pitch from vertical, + = distal end
forward), neck/head/tail segments are (length, elevation). `body` gives (half-width,
height above the spine, depth below the spine) at the hip, belly and chest; `head.upper`
stations are `(along, top, lip, top width, lip width, brow, cheek, palate vault, kind)` in
head length / depth / width units and `head.lower` stations are `(along, lip, bottom, lip
width, bottom width, oral floor depth, kind)`. Proportions follow published skeletons;
soft tissue, scale and colour are artistic choices.
"""

from copy import deepcopy


def _foot(pad, count=0, radius=0.0, length=0.0, splay=1.0, droop=0.06, lengths=None, nails=None, claw=None):
    out = {"pad": pad, "digits": {"count": count, "radius": radius, "length": length, "splay": splay,
                                  "droop": droop}}
    if lengths:
        out["digits"]["lengths"] = lengths
    if nails:
        out["nails"] = nails
    if claw:
        out["claw"] = claw
    return out


PROTOCERATOPS = {
    "cover": "scale",
    "pupil": "round",
    "eye": {"pupil_rx": 0.30, "pupil_ry": 0.30, "iris_r": 0.44, "warm_tint": 0.55},
    "skeleton": {
        "plan": "quadruped",
        "trunk": {"length": 0.56, "hip_dorsal": 0.10, "shoulder_dorsal": 0.08, "glenoid_back": 0.05},
        "hind": {"x": 0.115, "segments": [(0.25, 16), (0.24, -22), (0.10, 18)], "ball_z": 0.03, "toe": 0.08,
                 "toe_z": 0.012, "splay": 0.004},
        "fore": {"x": 0.105, "segments": [(0.17, -16), (0.15, 6), (0.06, 18)], "ball_z": 0.025, "toe": 0.05,
                 "toe_z": 0.010, "splay": 0.004},
        "neck": [(0.10, 16), (0.08, 2)],
        "head": {"length": 0.40, "pitch": -26, "depth": 0.20, "width": 0.17, "hinge_forward": 0.20,
                 "jaw_short": 0.07, "chin": 0.42, "eye_forward": 0.38, "eye_up": 0.24, "eye_radius": 0.022,
                 "snout_tip": 0.40},
        "tail": [(0.18, 2), (0.17, -8), (0.16, -12), (0.14, -12), (0.12, -10), (0.10, -8)],
    },
    "body": {
        "hip": (0.165, 0.055, 0.290), "belly": (0.225, 0.060, 0.400), "chest": (0.180, 0.065, 0.350),
        "neck": (0.115, 0.95, 1.05), "neck_lift": 0.02,
        "tail": (0.088, 0.013, 1.45, 0.95),
        "patch": {"hind": 0.058, "fore": 0.046},
        "shape": {"tail": {"top_keel": 0.30, "bot_keel": 0.12}},
    },
    "limbs": {
        "hind": {"thigh": (0.118, 0.076), "shin": (0.066, 0.040), "meta": (0.034, 0.028), "hip_out": 0.0,
                 "foot": _foot((0.046, 0.050, 0.030), count=4, radius=0.0135, length=0.058,
                               lengths=(0.86, 1.0, 1.0, 0.86), claw={"length": 0.034, "kind": "hoof"})},
        "fore": {"arm": (0.074, 0.050, 0.035, 0.027), "shoulder_out": 0.0,
                 "foot": _foot((0.036, 0.040, 0.024), count=5, radius=0.0105, length=0.040,
                               lengths=(0.70, 0.92, 1.0, 0.92, 0.72), claw={"length": 0.024, "kind": "hoof"})},
    },
    "head": {
        "occiput": (0.06, 0.42, 0.56, 0.50),
        "occiput_pitch": 0.75,
        "upper": [
            (0.06, 0.60, -0.14, 0.40, 0.50, 0.00, 0.12, 0.20, "skin"),
            (0.20, 0.66, -0.17, 0.36, 0.52, 0.05, 0.16, 0.24, "skin"),
            (0.36, 0.66, -0.20, 0.28, 0.42, 0.09, 0.10, 0.26, "skin"),
            (0.52, 0.66, -0.24, 0.20, 0.30, 0.03, 0.03, 0.26, "skin"),
            (0.68, 0.68, -0.29, 0.14, 0.20, 0.00, 0.00, 0.24, "skin"),
            (0.82, 0.66, -0.36, 0.11, 0.15, 0.00, 0.00, 0.20, "beak"),
            (0.93, 0.54, -0.46, 0.08, 0.10, 0.00, 0.00, 0.14, "beak"),
            (1.00, 0.30, -0.62, 0.04, 0.045, 0.00, 0.00, 0.06, "beak"),
        ],
        "lower": [
            (0.14, -0.13, -0.56, 0.42, 0.32, 0.17, "skin"),
            (0.30, -0.15, -0.64, 0.40, 0.30, 0.19, "skin"),
            (0.46, -0.19, -0.66, 0.31, 0.23, 0.18, "skin"),
            (0.62, -0.25, -0.66, 0.19, 0.15, 0.15, "skin"),
            (0.76, -0.32, -0.66, 0.14, 0.12, 0.11, "beak"),
            (0.86, -0.40, -0.66, 0.09, 0.08, 0.07, "beak"),
            (0.92, -0.47, -0.66, 0.055, 0.05, 0.04, "beak"),
        ],
        "features": [
            {"kind": "frill", "paired": False, "faces": [(0, 22), (0, 23), (0, 0), (0, 1)], "axes": "x",
             "space": "world",
             "path": [(-0.08, 0.20, 0.0, 0.80, 0.12), (-0.22, 0.44, 0.0, 1.18, 0.09),
                      (-0.34, 0.66, 0.0, 1.34, 0.07), (-0.41, 0.80, 0.0, 1.12, 0.05)]},
        ],
        "eye": {"rows": (2, 3), "cols": (3, 4), "lateral": 0.94, "forward": 0.22, "up": 0.06, "bulge": 0.16,
                "brow": 0.22, "open_v": 0.78, "open_h": 1.10, "scowl": 0.02},
        "nostril": {"rows": (5, 6), "col": 3, "long": 0.075, "short": 0.040, "tilt": 0.30},
        "tongue": {"length": 0.62, "width": 0.24},
    },
    "sculpt": {"muscle": 1.0, "tubercles": 24},
    "keratin": ((0.13, 0.11, 0.09), (0.36, 0.31, 0.23)),
    "tongue": ((0.42, 0.17, 0.14), (0.27, 0.10, 0.09)),
    "accessories": {"teeth": None, "tusks": None, "horns": [], "feathers": None},
}

DIRE_WOLF = {
    "cover": "fur",
    "pupil": "round",
    "eye": {"pupil_rx": 0.26, "pupil_ry": 0.26, "iris_r": 0.46, "warm_tint": 0.95},
    "skeleton": {
        "plan": "quadruped",
        "trunk": {"length": 0.60, "hip_dorsal": 0.07, "shoulder_dorsal": 0.12, "glenoid_back": 0.04},
        "hind": {"x": 0.075, "segments": [(0.26, 20), (0.26, -28), (0.12, 12)], "ball_z": 0.025, "toe": 0.06,
                 "toe_z": 0.010, "splay": 0.002},
        "fore": {"x": 0.07, "segments": [(0.21, -24), (0.25, 2), (0.08, 14)], "ball_z": 0.025, "toe": 0.05,
                 "toe_z": 0.010, "splay": 0.002},
        "neck": [(0.14, 36), (0.12, 20)],
        "head": {"length": 0.28, "pitch": -10, "depth": 0.13, "width": 0.14, "hinge_forward": 0.20,
                 "jaw_short": 0.03, "chin": 0.36, "eye_forward": 0.40, "eye_up": 0.30, "eye_radius": 0.012,
                 "snout_tip": 0.30},
        "tail": [(0.09, -38), (0.08, -52), (0.08, -60), (0.07, -64), (0.06, -66), (0.05, -68)],
    },
    "body": {
        "hip": (0.100, 0.035, 0.150), "belly": (0.115, 0.040, 0.190), "chest": (0.125, 0.060, 0.300),
        "neck": (0.080, 1.00, 1.25), "neck_lift": 0.02,
        "tail": (0.058, 0.032, 1.0, 1.0),
        "patch": {"hind": 0.042, "fore": 0.038},
    },
    "limbs": {
        "hind": {"thigh": (0.085, 0.050), "shin": (0.044, 0.027), "meta": (0.022, 0.020),
                 "foot": _foot((0.030, 0.034, 0.022), count=4, radius=0.0105, length=0.032,
                               lengths=(0.82, 1.0, 1.0, 0.84), claw={"length": 0.022, "kind": "claw", "curl": 30.0})},
        "fore": {"arm": (0.058, 0.036, 0.025, 0.021),
                 "foot": _foot((0.031, 0.034, 0.022), count=4, radius=0.0108, length=0.030,
                               lengths=(0.82, 1.0, 1.0, 0.84), claw={"length": 0.022, "kind": "claw", "curl": 30.0})},
    },
    "head": {
        "occiput": (0.10, 0.40, 0.52, 0.50),
        "upper": [
            (0.06, 0.62, -0.12, 0.36, 0.46, 0.00, 0.12, 0.20, "skin"),
            (0.20, 0.66, -0.14, 0.36, 0.48, 0.04, 0.20, 0.24, "skin"),
            (0.36, 0.60, -0.16, 0.30, 0.42, 0.09, 0.10, 0.24, "skin"),
            (0.50, 0.46, -0.18, 0.21, 0.31, 0.02, 0.02, 0.22, "skin"),
            (0.64, 0.40, -0.20, 0.17, 0.26, 0.00, 0.00, 0.20, "skin"),
            (0.78, 0.36, -0.22, 0.15, 0.23, 0.00, 0.00, 0.18, "skin"),
            (0.90, 0.32, -0.24, 0.13, 0.20, 0.00, 0.00, 0.16, "skin"),
            (1.00, 0.22, -0.26, 0.10, 0.14, 0.00, 0.00, 0.12, "skin"),
        ],
        "lower": [
            (0.14, -0.13, -0.56, 0.40, 0.28, 0.20, "skin"),
            (0.30, -0.15, -0.56, 0.36, 0.24, 0.20, "skin"),
            (0.46, -0.17, -0.52, 0.27, 0.20, 0.18, "skin"),
            (0.62, -0.19, -0.48, 0.22, 0.17, 0.15, "skin"),
            (0.76, -0.21, -0.46, 0.19, 0.15, 0.13, "skin"),
            (0.88, -0.23, -0.45, 0.16, 0.13, 0.10, "skin"),
            (0.96, -0.25, -0.44, 0.11, 0.09, 0.06, "skin"),
        ],
        "features": [
            {"kind": "ear", "paired": True, "faces": [(1, 1), (1, 2)], "axes": "fwd", "space": "world",
             "path": [(-0.02, 0.30, 0.10, 0.62, 0.14), (-0.05, 0.70, 0.18, 0.44, 0.09),
                      (-0.06, 1.00, 0.22, 0.10, 0.04)]},
        ],
        "eye": {"rows": (2, 3), "cols": (3, 4), "lateral": 0.78, "forward": 0.55, "up": 0.08, "bulge": 0.12,
                "brow": 0.24, "open_v": 0.72, "open_h": 1.14, "scowl": 0.05},
        "nostril": {"rows": (6, 7), "col": 2, "long": 0.07, "short": 0.045, "tilt": 0.10},
        "tongue": {"length": 0.72, "width": 0.26},
    },
    "fur": {"length": 0.010, "clump": 0.028, "stretch": 3.0, "face": 0.30, "legs": 0.45, "mane": 0.006,
            "strand_mm": 2.2, "grizzle": 0.45, "saddle": 0.55, "mask": 0.7, "trunk": 0.0},
    "nose_pad": (1.0, 0.42),
    "bare_skin": ((0.06, 0.055, 0.05), (0.16, 0.14, 0.12)),
    "sculpt": {"muscle": 1.0},
    "keratin": ((0.09, 0.08, 0.07), (0.30, 0.27, 0.23)),
    "tongue": ((0.56, 0.24, 0.24), (0.38, 0.13, 0.13)),
    "accessories": {
        "teeth": {"upper": [(0.98, 0.10, 0.030, 0.0), (0.90, 0.30, 0.060, 0.6), (0.78, 0.10, 0.040, 0.2),
                            (0.66, 0.12, 0.045, 0.2), (0.52, 0.15, 0.060, 0.1)],
                  "lower": [(0.95, 0.09, 0.030, 0.0), (0.86, 0.26, 0.055, 0.6), (0.72, 0.10, 0.040, 0.2),
                            (0.58, 0.12, 0.045, 0.2)]},
        "tusks": None, "horns": [], "feathers": None},
}

WOOLLY_RHINO = {
    "cover": "fur",
    "pupil": "round",
    "eye": {"pupil_rx": 0.30, "pupil_ry": 0.22, "iris_r": 0.44, "warm_tint": 0.5},
    "skeleton": {
        "plan": "quadruped",
        "trunk": {"length": 1.40, "hip_dorsal": 0.16, "shoulder_dorsal": 0.30, "glenoid_back": 0.10},
        "hind": {"x": 0.24, "segments": [(0.48, 12), (0.38, -18), (0.16, 8)], "ball_z": 0.05, "toe": 0.10,
                 "toe_z": 0.03, "splay": 0.004},
        "fore": {"x": 0.22, "segments": [(0.40, -18), (0.36, 4), (0.14, 6)], "ball_z": 0.05, "toe": 0.08,
                 "toe_z": 0.03, "splay": 0.004},
        "neck": [(0.22, 2), (0.22, -20)],
        "head": {"length": 0.75, "pitch": -30, "depth": 0.36, "width": 0.30, "hinge_forward": 0.18,
                 "jaw_short": 0.10, "chin": 0.40, "eye_forward": 0.44, "eye_up": 0.22, "eye_radius": 0.020,
                 "snout_tip": 0.30},
        "tail": [(0.10, -50), (0.09, -64), (0.08, -72), (0.07, -76), (0.06, -78), (0.05, -80)],
    },
    "body": {
        "hip": (0.40, 0.06, 0.50), "belly": (0.50, 0.08, 0.66), "chest": (0.42, 0.10, 0.62),
        "hump": (0.14, 0.10, 0.22),
        "neck": (0.30, 1.10, 1.25), "neck_lift": 0.0,
        "tail": (0.075, 0.032, 1.0, 1.0),
        "patch": {"hind": 0.110, "fore": 0.095},
    },
    "limbs": {
        "hind": {"thigh": (0.22, 0.15), "shin": (0.12, 0.085), "meta": (0.08, 0.075),
                 "foot": _foot((0.090, 0.100, 0.060), count=3, radius=0.034, length=0.060,
                               lengths=(1.0, 0.85, 0.85), claw={"length": 0.060, "kind": "hoof"})},
        "fore": {"arm": (0.17, 0.12, 0.085, 0.075),
                 "foot": _foot((0.090, 0.100, 0.060), count=3, radius=0.034, length=0.060,
                               lengths=(1.0, 0.85, 0.85), claw={"length": 0.060, "kind": "hoof"})},
    },
    "head": {
        "occiput": (0.12, 0.42, 0.56, 0.52),
        "upper": [
            (0.06, 0.62, -0.12, 0.38, 0.48, 0.00, 0.12, 0.20, "skin"),
            (0.20, 0.66, -0.14, 0.34, 0.48, 0.04, 0.14, 0.24, "skin"),
            (0.36, 0.64, -0.17, 0.30, 0.44, 0.08, 0.10, 0.24, "skin"),
            (0.52, 0.60, -0.20, 0.26, 0.38, 0.02, 0.04, 0.24, "skin"),
            (0.68, 0.58, -0.23, 0.24, 0.34, 0.00, 0.00, 0.22, "skin"),
            (0.82, 0.56, -0.26, 0.24, 0.33, 0.00, 0.00, 0.20, "skin"),
            (0.93, 0.46, -0.30, 0.23, 0.32, 0.00, 0.00, 0.16, "skin"),
            (1.00, 0.24, -0.34, 0.20, 0.27, 0.00, 0.00, 0.10, "skin"),
        ],
        "lower": [
            (0.14, -0.13, -0.56, 0.42, 0.30, 0.18, "skin"),
            (0.30, -0.15, -0.60, 0.38, 0.28, 0.19, "skin"),
            (0.46, -0.18, -0.60, 0.33, 0.25, 0.18, "skin"),
            (0.62, -0.21, -0.56, 0.30, 0.23, 0.16, "skin"),
            (0.76, -0.24, -0.52, 0.29, 0.22, 0.13, "skin"),
            (0.86, -0.27, -0.50, 0.27, 0.21, 0.10, "skin"),
            (0.92, -0.31, -0.48, 0.23, 0.18, 0.06, "skin"),
        ],
        "features": [
            {"kind": "ear", "paired": True, "faces": [(0, 1), (0, 2)], "axes": "fwd", "space": "world",
             "path": [(0.02, 0.22, 0.12, 0.40, 0.12), (0.02, 0.48, 0.22, 0.30, 0.08),
                      (0.0, 0.66, 0.28, 0.08, 0.03)]},
        ],
        "eye": {"rows": (2, 3), "cols": (4, 5), "lateral": 0.96, "forward": 0.20, "up": 0.02, "bulge": 0.10,
                "brow": 0.16, "open_v": 0.70, "open_h": 1.10, "scowl": 0.02},
        "nostril": {"rows": (6, 7), "col": 4, "long": 0.07, "short": 0.040, "tilt": 0.20},
        "tongue": {"length": 0.62, "width": 0.26},
    },
    "fur": {"length": 0.016, "clump": 0.022, "stretch": 3.2, "face": 0.45, "legs": 0.80, "mane": 0.010,
            "skirt": 0.018, "strand_mm": 3.0, "grizzle": 0.35, "saddle": 0.0, "mask": 0.0, "trunk": 0.0},
    "bare_skin": ((0.10, 0.085, 0.07), (0.22, 0.18, 0.15)),
    "sculpt": {"muscle": 1.0},
    "keratin": ((0.12, 0.10, 0.08), (0.30, 0.26, 0.20)),
    "tongue": ((0.40, 0.18, 0.17), (0.26, 0.10, 0.10)),
    "accessories": {
        "teeth": None, "tusks": None, "feathers": None,
        "horns": [{"along": 0.90, "up": 0.40, "length": 0.95, "radius": 0.12, "tilt": 38, "curl": -26.0,
                   "width": 0.50},
                  {"along": 0.55, "up": 0.60, "length": 0.36, "radius": 0.085, "tilt": 12, "curl": -12.0,
                   "width": 0.60}],
    },
}

WOOLLY_MAMMOTH = {
    "cover": "fur",
    "pupil": "round",
    "eye": {"pupil_rx": 0.28, "pupil_ry": 0.28, "iris_r": 0.44, "warm_tint": 0.45},
    "skeleton": {
        "plan": "quadruped",
        "trunk": {"length": 1.90, "hip_dorsal": 0.20, "shoulder_dorsal": 0.44, "glenoid_back": 0.12},
        "hind": {"x": 0.34, "segments": [(0.95, 6), (0.70, -6), (0.18, 4)], "ball_z": 0.06, "toe": 0.10,
                 "toe_z": 0.04, "splay": 0.004},
        "fore": {"x": 0.36, "segments": [(0.86, -6), (0.82, 2), (0.20, 2)], "ball_z": 0.06, "toe": 0.10,
                 "toe_z": 0.04, "splay": 0.004},
        "neck": [(0.22, 12), (0.20, -6)],
        "head": {"length": 1.00, "pitch": -56, "depth": 0.92, "width": 0.70, "hinge_forward": 0.14,
                 "jaw_short": 0.42, "chin": 0.45, "eye_forward": 0.52, "eye_up": 0.12, "eye_radius": 0.026,
                 "snout_tip": 0.30},
        "tail": [(0.10, -60), (0.10, -70), (0.09, -75), (0.08, -78), (0.07, -80), (0.06, -82)],
    },
    "body": {
        "hip": (0.62, 0.08, 0.82), "belly": (0.80, 0.12, 1.10), "chest": (0.70, 0.22, 1.06),
        "hump": (0.30, 0.05, 0.40),
        "neck": (0.56, 1.15, 1.25), "neck_lift": 0.0,
        "tail": (0.085, 0.04, 1.0, 1.0),
        "patch": {"hind": 0.170, "fore": 0.160},
    },
    "limbs": {
        "hind": {"thigh": (0.34, 0.25), "shin": (0.21, 0.175), "meta": (0.165, 0.165),
                 "foot": _foot((0.17, 0.19, 0.10), nails={"count": 4, "spread": 64.0, "width": 0.035,
                                                          "height": 0.060}, claw={"length": 0.05, "kind": "nail"})},
        "fore": {"arm": (0.31, 0.22, 0.175, 0.17),
                 "foot": _foot((0.18, 0.20, 0.10), nails={"count": 5, "spread": 72.0, "width": 0.035,
                                                          "height": 0.060}, claw={"length": 0.05, "kind": "nail"})},
    },
    "head": {
        "occiput": (0.10, 0.44, 0.62, 0.50),
        "occiput_pitch": 0.55,
        "upper": [
            (0.06, 0.70, -0.10, 0.42, 0.44, 0.00, 0.06, 0.20, "skin"),
            (0.20, 0.86, -0.12, 0.42, 0.46, 0.02, 0.08, 0.24, "skin"),
            (0.36, 0.86, -0.15, 0.40, 0.44, 0.04, 0.06, 0.24, "skin"),
            (0.52, 0.78, -0.18, 0.36, 0.40, 0.03, 0.03, 0.24, "skin"),
            (0.68, 0.66, -0.21, 0.32, 0.36, 0.00, 0.00, 0.22, "skin"),
            (0.82, 0.54, -0.24, 0.30, 0.32, 0.00, 0.00, 0.20, "skin"),
            (0.93, 0.42, -0.26, 0.26, 0.28, 0.00, 0.00, 0.18, "skin"),
            (1.02, 0.28, -0.28, 0.22, 0.22, 0.00, 0.00, 0.12, "trunk"),
        ],
        "lower": [
            (0.14, -0.12, -0.52, 0.40, 0.30, 0.18, "skin"),
            (0.26, -0.14, -0.56, 0.36, 0.28, 0.18, "skin"),
            (0.36, -0.16, -0.56, 0.32, 0.25, 0.17, "skin"),
            (0.45, -0.18, -0.52, 0.27, 0.22, 0.15, "skin"),
            (0.52, -0.20, -0.46, 0.22, 0.18, 0.12, "skin"),
            (0.57, -0.22, -0.40, 0.16, 0.13, 0.08, "skin"),
            (0.60, -0.24, -0.34, 0.10, 0.08, 0.05, "skin"),
        ],
        "trunk_space": "world",
        "trunk": [(0.06, 0.22, 0.165), (0.10, 0.50, 0.150), (0.12, 0.82, 0.132), (0.11, 1.14, 0.115),
                  (0.08, 1.42, 0.100), (0.08, 1.66, 0.088), (0.14, 1.84, 0.078), (0.24, 1.94, 0.070)],
        "features": [
            {"kind": "ear", "paired": True, "faces": [(1, 4), (1, 5)], "axes": "fwd", "space": "world",
             "path": [(0.04, 0.04, 0.16, 0.42, 0.12), (0.10, 0.02, 0.30, 0.34, 0.07),
                      (0.12, -0.04, 0.38, 0.12, 0.03)]},
        ],
        "eye": {"rows": (3, 4), "cols": (4, 5), "lateral": 0.96, "forward": 0.20, "up": 0.0, "bulge": 0.10,
                "brow": 0.14, "open_v": 0.66, "open_h": 1.06, "scowl": 0.04},
        "nostril": None,
        "tongue": {"length": 0.36, "width": 0.24},
    },
    "fur": {"length": 0.012, "clump": 0.018, "stretch": 3.4, "face": 0.45, "legs": 0.95, "mane": 0.012,
            "skirt": 0.030, "strand_mm": 4.0, "grizzle": 0.30, "saddle": 0.0, "mask": 0.0, "trunk": 0.12},
    "bare_skin": ((0.10, 0.08, 0.065), (0.20, 0.16, 0.13)),
    "sculpt": {"muscle": 0.8},
    "keratin": ((0.14, 0.12, 0.10), (0.32, 0.28, 0.22)),
    "tongue": ((0.42, 0.20, 0.19), (0.28, 0.12, 0.11)),
    "head_boost": 1.3,
    "accessories": {
        "teeth": None, "horns": [], "feathers": None,
        "tusks": {"along": 0.90, "up": -0.16, "x": 0.22, "out": 0.30, "down": 1.20, "length": 2.6,
                  "radius": 0.095, "curl": -120.0, "twist": 50.0},
    },
}

MEGALANIA = {
    "cover": "scale",
    "pupil": "round",
    "eye": {"pupil_rx": 0.26, "pupil_ry": 0.26, "iris_r": 0.45, "warm_tint": 0.85},
    "skeleton": {
        "plan": "quadruped",
        "trunk": {"length": 1.25, "hip_dorsal": 0.10, "shoulder_dorsal": 0.09, "glenoid_back": 0.06},
        "hind": {"x": 0.20, "segments": [(0.32, 10), (0.30, -16), (0.14, 30)], "ball_z": 0.03, "toe": 0.16,
                 "toe_z": 0.01, "splay": 0.010, "abduct": (52, 8, 0)},
        "fore": {"x": 0.18, "segments": [(0.26, -10), (0.24, 6), (0.10, 30)], "ball_z": 0.03, "toe": 0.10,
                 "toe_z": 0.01, "splay": 0.010, "abduct": (48, 6, 0)},
        "neck": [(0.30, 8), (0.28, -2)],
        "head": {"length": 0.55, "pitch": -6, "depth": 0.18, "width": 0.20, "hinge_forward": 0.06,
                 "jaw_short": 0.02, "chin": 0.30, "eye_forward": 0.36, "eye_up": 0.30, "eye_radius": 0.018,
                 "snout_tip": 0.30},
        "tail": [(0.55, -4), (0.52, -5), (0.48, -4), (0.44, -3), (0.40, -2), (0.36, -1)],
    },
    "body": {
        "hip": (0.27, 0.06, 0.20), "belly": (0.40, 0.08, 0.27), "chest": (0.32, 0.08, 0.23),
        "neck": (0.17, 0.95, 1.0), "neck_lift": 0.0,
        "tail": (0.19, 0.022, 1.05, 0.95),
        "patch": {"hind": 0.075, "fore": 0.065},
        "shape": {"trunk": {"flank_bulge": 0.16, "belly_flat": 0.18}},
    },
    "limbs": {
        "hind": {"thigh": (0.15, 0.09), "shin": (0.08, 0.055), "meta": (0.050, 0.042),
                 "foot": _foot((0.07, 0.08, 0.035), count=5, radius=0.018, length=0.12, splay=1.1,
                               lengths=(0.55, 0.82, 1.0, 1.0, 0.72), claw={"length": 0.06, "kind": "claw",
                                                                          "curl": 55.0})},
        "fore": {"arm": (0.12, 0.08, 0.055, 0.045),
                 "foot": _foot((0.06, 0.07, 0.030), count=5, radius=0.016, length=0.09, splay=1.1,
                               lengths=(0.6, 0.86, 1.0, 0.95, 0.70), claw={"length": 0.05, "kind": "claw",
                                                                          "curl": 55.0})},
    },
    "head": {
        "occiput": (0.10, 0.44, 0.48, 0.50),
        "upper": [
            (0.06, 0.52, -0.08, 0.42, 0.50, 0.00, 0.10, 0.18, "skin"),
            (0.20, 0.54, -0.10, 0.38, 0.50, 0.06, 0.10, 0.20, "skin"),
            (0.36, 0.48, -0.12, 0.30, 0.42, 0.10, 0.04, 0.20, "skin"),
            (0.52, 0.38, -0.13, 0.24, 0.34, 0.02, 0.00, 0.18, "skin"),
            (0.68, 0.32, -0.14, 0.20, 0.28, 0.00, 0.00, 0.16, "skin"),
            (0.82, 0.28, -0.15, 0.17, 0.24, 0.00, 0.00, 0.14, "skin"),
            (0.93, 0.22, -0.16, 0.14, 0.19, 0.00, 0.00, 0.12, "skin"),
            (1.00, 0.12, -0.17, 0.09, 0.12, 0.00, 0.00, 0.08, "skin"),
        ],
        "lower": [
            (0.14, -0.10, -0.46, 0.46, 0.32, 0.16, "skin"),
            (0.30, -0.12, -0.44, 0.40, 0.28, 0.16, "skin"),
            (0.46, -0.13, -0.40, 0.32, 0.23, 0.15, "skin"),
            (0.62, -0.14, -0.36, 0.26, 0.19, 0.13, "skin"),
            (0.76, -0.15, -0.33, 0.22, 0.16, 0.11, "skin"),
            (0.88, -0.16, -0.31, 0.17, 0.13, 0.08, "skin"),
            (0.97, -0.17, -0.29, 0.11, 0.09, 0.05, "skin"),
        ],
        "features": [],
        "eye": {"rows": (2, 3), "cols": (3, 4), "lateral": 0.96, "forward": 0.22, "up": 0.10, "bulge": 0.12,
                "brow": 0.30, "open_v": 0.74, "open_h": 1.12, "scowl": 0.08},
        "nostril": {"rows": (4, 5), "col": 2, "long": 0.10, "short": 0.045, "tilt": 0.10},
        "tongue": {"length": 0.66, "width": 0.18, "fork": 0.16},
    },
    "sculpt": {"muscle": 1.0, "tubercles": 34, "osteoderms": 1.0},
    "spots": 0.65,
    "keratin": ((0.10, 0.09, 0.08), (0.32, 0.29, 0.24)),
    "tongue": ((0.34, 0.20, 0.26), (0.20, 0.10, 0.16)),
    "accessories": {
        "teeth": {"upper": [(a, 0.16, 0.040, 1.0) for a in (0.40, 0.50, 0.60, 0.70, 0.80, 0.88, 0.95)],
                  "lower": [(a, 0.14, 0.038, 1.0) for a in (0.42, 0.54, 0.66, 0.78, 0.88, 0.95)]},
        "tusks": None, "horns": [], "feathers": None},
}

OVIRAPTOR = {
    "cover": "feather",
    "pupil": "round",
    "eye": {"pupil_rx": 0.30, "pupil_ry": 0.30, "iris_r": 0.46, "warm_tint": 0.9},
    "skeleton": {
        "plan": "biped",
        "trunk": {"length": 0.42, "hip_dorsal": 0.08, "rise": 0.02, "glenoid_back": 0.04},
        "hind": {"x": 0.09, "segments": [(0.30, 24), (0.36, -32), (0.20, 14)], "ball_z": 0.03, "toe": 0.10,
                 "toe_z": 0.015, "splay": 0.0},
        "fore": {"x": 0.07, "drop": 0.08, "segments": [(0.17, -50), (0.15, 70), (0.12, 85)]},
        "neck": [(0.20, 50), (0.18, 24)],
        "head": {"length": 0.17, "pitch": -16, "depth": 0.12, "width": 0.08, "hinge_forward": 0.22,
                 "jaw_short": 0.06, "chin": 0.34, "eye_forward": 0.36, "eye_up": 0.24, "eye_radius": 0.016,
                 "snout_tip": 0.30},
        "tail": [(0.14, 4), (0.13, 0), (0.12, -2), (0.11, -2), (0.10, -1), (0.09, 0)],
    },
    "body": {
        "hip": (0.100, 0.040, 0.150), "belly": (0.130, 0.050, 0.190), "chest": (0.110, 0.050, 0.180),
        "neck": (0.050, 1.0, 1.15), "neck_lift": 0.0,
        "tail": (0.070, 0.014, 1.15, 0.9),
        "patch": {"hind": 0.040, "fore": 0.024},
    },
    "limbs": {
        "hind": {"thigh": (0.085, 0.050), "shin": (0.042, 0.025), "meta": (0.020, 0.017),
                 "foot": _foot((0.024, 0.030, 0.018), count=3, radius=0.0095, length=0.060,
                               lengths=(1.0, 0.80, 0.80), claw={"length": 0.026, "kind": "claw", "curl": 40.0})},
        "fore": {"arm": (0.036, 0.026, 0.019, 0.015),
                 "hand_claws": {"count": 3, "length": 0.05, "radius": 0.008}},
    },
    "head": {
        "occiput": (0.10, 0.42, 0.52, 0.50),
        "upper": [
            (0.08, 0.62, -0.10, 0.40, 0.48, 0.00, 0.06, 0.20, "skin"),
            (0.22, 0.66, -0.12, 0.40, 0.48, 0.06, 0.06, 0.22, "skin"),
            (0.38, 0.66, -0.14, 0.34, 0.44, 0.10, 0.04, 0.24, "skin"),
            (0.54, 0.64, -0.18, 0.28, 0.38, 0.02, 0.00, 0.24, "beak"),
            (0.68, 0.60, -0.24, 0.24, 0.32, 0.00, 0.00, 0.22, "beak"),
            (0.82, 0.50, -0.32, 0.18, 0.24, 0.00, 0.00, 0.18, "beak"),
            (0.93, 0.34, -0.42, 0.12, 0.15, 0.00, 0.00, 0.12, "beak"),
            (1.00, 0.10, -0.52, 0.06, 0.07, 0.00, 0.00, 0.05, "beak"),
        ],
        "lower": [
            (0.14, -0.12, -0.56, 0.44, 0.30, 0.18, "skin"),
            (0.30, -0.14, -0.62, 0.40, 0.28, 0.20, "skin"),
            (0.46, -0.18, -0.66, 0.34, 0.24, 0.18, "beak"),
            (0.62, -0.24, -0.66, 0.28, 0.20, 0.15, "beak"),
            (0.76, -0.32, -0.64, 0.20, 0.15, 0.11, "beak"),
            (0.86, -0.40, -0.62, 0.13, 0.10, 0.07, "beak"),
            (0.92, -0.46, -0.60, 0.08, 0.06, 0.04, "beak"),
        ],
        "features": [
            {"kind": "crest", "paired": False, "faces": [(3, 23), (3, 0), (4, 23), (4, 0)], "axes": "x",
             "space": "world",
             "path": [(0.04, 0.30, 0.0, 0.16, 1.30), (0.02, 0.62, 0.0, 0.12, 1.20),
                      (-0.04, 0.86, 0.0, 0.08, 0.80)]},
        ],
        "eye": {"rows": (1, 2), "cols": (3, 4), "lateral": 0.92, "forward": 0.30, "up": 0.08, "bulge": 0.16,
                "brow": 0.20, "open_v": 0.80, "open_h": 1.10, "scowl": 0.02},
        "nostril": {"rows": (4,), "col": 2, "long": 0.09, "short": 0.05, "tilt": 0.30},
        "tongue": {"length": 0.60, "width": 0.22},
    },
    "feather": {"row": 0.012, "relief": 0.0022},
    "sculpt": {"muscle": 0.8},
    "keratin": ((0.10, 0.09, 0.08), (0.34, 0.30, 0.24)),
    "tongue": ((0.52, 0.24, 0.22), (0.34, 0.13, 0.12)),
    "accessories": {
        "teeth": None, "tusks": None, "horns": [],
        "feathers": {"wing": {"forearm": 5, "hand": 5}, "wing_length": 0.22, "width": 0.030, "tail": 8,
                     "tail_length": 0.26},
    },
}

_ALPHA = deepcopy(WOOLLY_MAMMOTH)
_ALPHA["accessories"]["tusks"].update(length=3.1, radius=0.105, curl=-135.0, twist=60.0)
_ALPHA["body"]["hump"] = (0.36, 0.05, 0.40)
_ALPHA["fur"].update(length=0.013, skirt=0.034, mane=0.016, grizzle=0.45)
_ALPHA["scars"] = [((0.12, -0.10, 0.42), (0.13, 0.05, 0.36)), ((-0.12, 0.10, 0.38), (-0.13, 0.20, 0.30))]

SPECIES = {
    "protoceratops": PROTOCERATOPS,
    "oviraptor": OVIRAPTOR,
    "woolly_mammoth": WOOLLY_MAMMOTH,
    "woolly_mammoth_alpha": _ALPHA,
    "woolly_rhino": WOOLLY_RHINO,
    "dire_wolf": DIRE_WOLF,
    "megalania": MEGALANIA,
}


def get(key):
    """Deep copy of a species spec with the motion-library keys the paleo clips read."""
    spec = deepcopy(SPECIES[key])
    sk = spec["skeleton"]
    sk["pupil"] = spec["pupil"]
    belly = spec["body"]["belly"]
    sk["girth"] = {"belly": (belly[0], belly[1], belly[2])}
    return spec
