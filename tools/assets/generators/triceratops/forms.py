"""Anatomy of the three Triceratops forms in the ADR-0042 spec format (meters, final size).

Proportions follow Triceratops horridus scaled to the mount sizes: a skull about a
quarter of the body length with its solid frill, a short thick neck under the frill,
semi-erect forelimbs set wide, columnar hind limbs, a broad gut behind a narrower
withers that carries the saddle, and a short, deep tail. The young has short brow
horns curving back, a small frill and a larger head and eyes; the adult upright
horns and a full frill; the alpha long forward-curving worn horns, the largest frill,
scars and a bolder pattern. Scale, soft tissue and color are artistic choices.

`horns.brow` and `horns.nasal`: base (forward, up, across) in head lengths, depths and
widths from the skull base; `aim` and `tip_aim` are (forward, up, outward) directions
at the base and the tip in the skull frame; `length` and `radius` in head depths.
`frill`: `length` and `half_width` in head lengths, `tilt` degrees above the skull axis,
`thickness` in head depths, and the count and size of the marginal epoccipitals.
"""

COMMON = {
    "plan": "quadruped",
    "toes": 4,
    "fingers": 4,
    "pupil": "round",
    "cover": "scale",
    "pattern": "mottle",
    "features": [],
}

ADULT = {
    **COMMON,
    "trunk": {"length": 1.42, "hip_dorsal": 0.15, "shoulder_dorsal": 0.30, "glenoid_back": 0.12},
    "hind": {"x": 0.25, "segments": [(0.50, 10), (0.42, -18), (0.18, 14)], "ball_z": 0.05, "toe": 0.12,
             "toe_z": 0.03, "splay": 0.012},
    "fore": {"x": 0.27, "segments": [(0.40, -14), (0.34, 10), (0.14, 10)], "abduct": (16, -8, 0),
             "ball_z": 0.04, "toe": 0.09, "toe_z": 0.02, "splay": 0.012},
    "neck": [(0.24, 24), (0.20, 0)],
    "head": {"length": 0.84, "pitch": -26, "depth": 0.40, "width": 0.31, "hinge_forward": 0.20,
             "jaw_short": 0.08, "chin": 0.34, "eye_forward": 0.40, "eye_up": 0.24, "eye_radius": 0.026,
             "snout_tip": 0.30},
    "tail": [(0.34, 4), (0.31, 8), (0.28, 10), (0.25, 10), (0.22, 8), (0.19, 5)],
    "girth": {"hip": (0.32, 0.42, 0.30), "belly": (0.42, 0.40, 0.10), "belly_center": 0.40, "chest": (0.34, 0.32, 0.38),
              "back": 0.20, "neck": (0.27, 0.25, 0.23), "tail": (0.26, 0.04), "tail_aspect": (1.18, 0.82),
              "thigh": (0.25, 0.125), "shin": (0.13, 0.088), "meta": (0.08, 0.07), "toe": 0.040,
              "arm": (0.15, 0.105, 0.082, 0.072)},
    "ridge": {"center": 0.44, "length": 0.40, "width": 0.17, "height": 0.16, "lift": 0.0},
    "horns": {"brow": {"base": (0.30, 0.46, 0.28), "aim": (0.62, 0.78, 0.10), "tip_aim": (0.90, 0.42, 0.06),
                       "length": 1.45, "radius": 0.21},
              "nasal": {"base": (0.80, 0.30, 0.0), "aim": (0.45, 0.89, 0.0), "tip_aim": (0.70, 0.71, 0.0),
                        "length": 0.38, "radius": 0.13}},
    "frill": {"length": 0.64, "half_width": 0.54, "tilt": 8, "thickness": 0.13, "epoccipitals": 17,
              "epoccipital_size": 0.075, "cup": 0.10},
    "worn": 0.0,
}

YOUNG = {
    **COMMON,
    "trunk": {"length": 1.24, "hip_dorsal": 0.13, "shoulder_dorsal": 0.26, "glenoid_back": 0.10},
    "hind": {"x": 0.215, "segments": [(0.46, 10), (0.40, -18), (0.17, 14)], "ball_z": 0.045, "toe": 0.10,
             "toe_z": 0.026, "splay": 0.010},
    "fore": {"x": 0.23, "segments": [(0.37, -14), (0.32, 10), (0.13, 10)], "abduct": (14, -7, 0),
             "ball_z": 0.036, "toe": 0.08, "toe_z": 0.018, "splay": 0.010},
    "neck": [(0.21, 24), (0.18, 2)],
    "head": {"length": 0.80, "pitch": -24, "depth": 0.39, "width": 0.30, "hinge_forward": 0.20,
             "jaw_short": 0.08, "chin": 0.34, "eye_forward": 0.42, "eye_up": 0.26, "eye_radius": 0.032,
             "snout_tip": 0.32},
    "tail": [(0.30, 4), (0.28, 8), (0.25, 10), (0.22, 10), (0.19, 8), (0.16, 5)],
    "girth": {"hip": (0.27, 0.36, 0.26), "belly": (0.355, 0.34, 0.08), "belly_center": 0.40, "chest": (0.29, 0.28, 0.32),
              "back": 0.17, "neck": (0.23, 0.21, 0.19), "tail": (0.22, 0.035), "tail_aspect": (1.18, 0.82),
              "thigh": (0.21, 0.105), "shin": (0.11, 0.074), "meta": (0.068, 0.06), "toe": 0.034,
              "arm": (0.125, 0.088, 0.068, 0.06)},
    "ridge": {"center": 0.44, "length": 0.40, "width": 0.145, "height": 0.13, "lift": 0.0},
    "horns": {"brow": {"base": (0.30, 0.44, 0.27), "aim": (0.30, 0.95, 0.10), "tip_aim": (-0.45, 0.89, 0.04),
                       "length": 0.62, "radius": 0.16},
              "nasal": {"base": (0.80, 0.28, 0.0), "aim": (0.40, 0.92, 0.0), "tip_aim": (0.55, 0.83, 0.0),
                        "length": 0.22, "radius": 0.11}},
    "frill": {"length": 0.46, "half_width": 0.42, "tilt": 12, "thickness": 0.12, "epoccipitals": 15,
              "epoccipital_size": 0.050, "cup": 0.06},
    "worn": 0.0,
}

ALPHA = {
    **COMMON,
    "trunk": {"length": 1.56, "hip_dorsal": 0.17, "shoulder_dorsal": 0.34, "glenoid_back": 0.13},
    "hind": {"x": 0.28, "segments": [(0.54, 10), (0.45, -18), (0.19, 14)], "ball_z": 0.055, "toe": 0.13,
             "toe_z": 0.033, "splay": 0.014},
    "fore": {"x": 0.31, "segments": [(0.44, -14), (0.36, 10), (0.15, 10)], "abduct": (17, -8, 0),
             "ball_z": 0.044, "toe": 0.10, "toe_z": 0.022, "splay": 0.014},
    "neck": [(0.26, 22), (0.22, 0)],
    "head": {"length": 0.92, "pitch": -26, "depth": 0.43, "width": 0.34, "hinge_forward": 0.20,
             "jaw_short": 0.08, "chin": 0.34, "eye_forward": 0.40, "eye_up": 0.24, "eye_radius": 0.026,
             "snout_tip": 0.30},
    "tail": [(0.37, 4), (0.34, 8), (0.31, 10), (0.27, 10), (0.24, 8), (0.21, 5)],
    "girth": {"hip": (0.36, 0.46, 0.34), "belly": (0.48, 0.44, 0.12), "belly_center": 0.40, "chest": (0.40, 0.36, 0.44),
              "back": 0.225, "neck": (0.32, 0.29, 0.26), "tail": (0.29, 0.045), "tail_aspect": (1.18, 0.82),
              "thigh": (0.28, 0.14), "shin": (0.145, 0.098), "meta": (0.088, 0.077), "toe": 0.044,
              "arm": (0.175, 0.12, 0.092, 0.08)},
    "ridge": {"center": 0.44, "length": 0.42, "width": 0.19, "height": 0.18, "lift": 0.0},
    "horns": {"brow": {"base": (0.30, 0.46, 0.28), "aim": (0.55, 0.82, 0.12), "tip_aim": (0.96, -0.06, 0.02),
                       "length": 1.95, "radius": 0.23},
              "nasal": {"base": (0.80, 0.30, 0.0), "aim": (0.45, 0.89, 0.0), "tip_aim": (0.78, 0.62, 0.0),
                        "length": 0.40, "radius": 0.13}},
    "frill": {"length": 0.70, "half_width": 0.60, "tilt": 6, "thickness": 0.13, "epoccipitals": 19,
              "epoccipital_size": 0.085, "cup": 0.12},
    "worn": 1.0,
    "scars": True,
}

FORMS = (YOUNG, ADULT, ALPHA)
