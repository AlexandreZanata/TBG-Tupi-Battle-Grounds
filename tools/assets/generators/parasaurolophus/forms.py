"""Anatomy of the three Parasaurolophus forms in the ADR-0042 spec format (meters, final size).

Proportions follow Parasaurolophus walkeri scaled to the mount sizes: robust hind
limbs, forelimbs about 60 % as long that end in hoofed mittens, a long S-curved neck,
a deep tail flattened side to side, a broad duck bill and the hollow crest that grows
from the nasal bones back over the neck. Tall dorsal neural spines (`ridge`) keep the
back level from the hips over the saddle. The young is slimmer with a larger head and
eyes and a short rounded crest; the alpha has the heaviest shoulders and neck and the
longest, thickest crest. Scale, soft tissue and color are artistic choices.

`crest.path` holds control points in the skull frame, (forward, up) in head lengths and
head depths from the skull base; `crest.radii` are tube radii in head depths along it.
"""

COMMON = {
    "plan": "quadruped",
    "toes": 3,
    "fingers": 3,
    "pupil": "round",
    "cover": "scale",
    "pattern": "mottle",
    "features": [],
}

ADULT = {
    **COMMON,
    "trunk": {"length": 1.40, "hip_dorsal": 0.14, "shoulder_dorsal": 0.30, "glenoid_back": 0.10},
    "hind": {"x": 0.20, "segments": [(0.55, 14), (0.51, -24), (0.27, 18)], "ball_z": 0.055, "toe": 0.15,
             "toe_z": 0.03, "splay": 0.006},
    "fore": {"x": 0.17, "segments": [(0.35, -12), (0.33, 6), (0.17, 8)], "ball_z": 0.035, "toe": 0.08,
             "toe_z": 0.018, "splay": 0.004},
    "neck": [(0.36, 36), (0.30, 6)],
    "head": {"length": 0.66, "pitch": -24, "depth": 0.235, "width": 0.20, "hinge_forward": 0.22,
             "jaw_short": 0.14, "chin": 0.30, "eye_forward": 0.30, "eye_up": 0.26, "eye_radius": 0.026,
             "snout_tip": 0.36},
    "tail": [(0.50, 4), (0.48, -2), (0.45, -6), (0.42, -8), (0.38, -6), (0.34, -4)],
    "girth": {"hip": (0.20, 0.40, 0.28), "belly": (0.29, 0.34, 0.10), "chest": (0.24, 0.30, 0.33),
              "back": 0.17, "neck": (0.18, 0.15, 0.125), "tail": (0.20, 0.035), "tail_aspect": (1.45, 0.62),
              "thigh": (0.19, 0.095), "shin": (0.115, 0.072), "meta": (0.066, 0.054), "toe": 0.034,
              "arm": (0.10, 0.07, 0.052, 0.046)},
    "ridge": {"center": 0.40, "length": 0.45, "width": 0.18, "height": 0.16, "lift": 0.12},
    "crest": {"path": [(0.55, 0.30), (0.30, 0.66), (0.0, 0.80), (-0.40, 0.70), (-0.80, 0.52), (-1.15, 0.34)],
              "samples": 8, "radii": [0.30, 0.33, 0.32, 0.31, 0.31, 0.32, 0.33, 0.31], "aspect": (1.0, 0.62),
              "rim": 0.32},
    "bill": {"width": 0.85, "length": 0.22, "depth": 0.22, "flare": 1.0},
}

YOUNG = {
    **COMMON,
    "trunk": {"length": 1.24, "hip_dorsal": 0.12, "shoulder_dorsal": 0.26, "glenoid_back": 0.09},
    "hind": {"x": 0.175, "segments": [(0.50, 14), (0.47, -24), (0.25, 18)], "ball_z": 0.05, "toe": 0.135,
             "toe_z": 0.027, "splay": 0.005},
    "fore": {"x": 0.15, "segments": [(0.31, -12), (0.30, 6), (0.15, 8)], "ball_z": 0.03, "toe": 0.07,
             "toe_z": 0.016, "splay": 0.004},
    "neck": [(0.32, 36), (0.27, 8)],
    "head": {"length": 0.64, "pitch": -24, "depth": 0.235, "width": 0.20, "hinge_forward": 0.22,
             "jaw_short": 0.14, "chin": 0.30, "eye_forward": 0.32, "eye_up": 0.28, "eye_radius": 0.032,
             "snout_tip": 0.36},
    "tail": [(0.44, 4), (0.42, -2), (0.39, -6), (0.36, -8), (0.32, -6), (0.28, -4)],
    "girth": {"hip": (0.18, 0.36, 0.25), "belly": (0.25, 0.29, 0.08), "chest": (0.205, 0.26, 0.28),
              "back": 0.145, "neck": (0.155, 0.13, 0.115), "tail": (0.175, 0.03), "tail_aspect": (1.40, 0.64),
              "thigh": (0.17, 0.085), "shin": (0.10, 0.064), "meta": (0.058, 0.047), "toe": 0.030,
              "arm": (0.088, 0.063, 0.047, 0.041)},
    "ridge": {"center": 0.40, "length": 0.45, "width": 0.155, "height": 0.14, "lift": 0.10},
    "crest": {"path": [(0.55, 0.30), (0.36, 0.62), (0.12, 0.78), (-0.10, 0.74)],
              "samples": 5, "radii": [0.28, 0.31, 0.32, 0.31, 0.29], "aspect": (1.0, 0.66), "rim": 0.0},
    "bill": {"width": 0.80, "length": 0.20, "depth": 0.21, "flare": 0.9},
}

ALPHA = {
    **COMMON,
    "trunk": {"length": 1.48, "hip_dorsal": 0.16, "shoulder_dorsal": 0.34, "glenoid_back": 0.11},
    "hind": {"x": 0.22, "segments": [(0.58, 14), (0.53, -24), (0.28, 18)], "ball_z": 0.06, "toe": 0.16,
             "toe_z": 0.033, "splay": 0.007},
    "fore": {"x": 0.19, "segments": [(0.37, -12), (0.35, 6), (0.18, 8)], "ball_z": 0.038, "toe": 0.088,
             "toe_z": 0.02, "splay": 0.005},
    "neck": [(0.40, 34), (0.32, 6)],
    "head": {"length": 0.68, "pitch": -24, "depth": 0.245, "width": 0.215, "hinge_forward": 0.22,
             "jaw_short": 0.14, "chin": 0.30, "eye_forward": 0.30, "eye_up": 0.26, "eye_radius": 0.025,
             "snout_tip": 0.35},
    "tail": [(0.53, 4), (0.51, -2), (0.48, -6), (0.45, -8), (0.41, -6), (0.36, -4)],
    "girth": {"hip": (0.235, 0.44, 0.32), "belly": (0.33, 0.38, 0.12), "chest": (0.29, 0.34, 0.39),
              "back": 0.195, "neck": (0.215, 0.17, 0.14), "tail": (0.23, 0.04), "tail_aspect": (1.45, 0.62),
              "thigh": (0.225, 0.11), "shin": (0.13, 0.08), "meta": (0.074, 0.06), "toe": 0.038,
              "arm": (0.12, 0.085, 0.062, 0.054)},
    "ridge": {"center": 0.40, "length": 0.46, "width": 0.21, "height": 0.18, "lift": 0.13},
    "crest": {"path": [(0.55, 0.30), (0.28, 0.70), (-0.05, 0.86), (-0.48, 0.76), (-0.90, 0.56), (-1.30, 0.36)],
              "samples": 9, "radii": [0.31, 0.35, 0.35, 0.34, 0.34, 0.35, 0.36, 0.37, 0.34], "aspect": (1.0, 0.60),
              "rim": 0.38},
    "bill": {"width": 0.88, "length": 0.22, "depth": 0.22, "flare": 1.05},
    "scars": True,
}

FORMS = (YOUNG, ADULT, ALPHA)
