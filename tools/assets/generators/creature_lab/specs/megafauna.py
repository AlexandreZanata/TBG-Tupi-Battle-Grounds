"""Creature Lab Pleistocene megafauna specs: a gomphothere, a giant bear, a horse and a canid.

These reuse the mammal layers (`muzzle`, `ears`, `feet`, `hide`) and add a
hanging trunk and tusks for the proboscidean. Coat colors are artistic.
"""

from ..hide import Hide
from .base import animal, leg

SPECIES = {
    # Notiomastodon: the lowland South American gomphothere. A short, high, domed skull, upper
    # tusks only (nearly straight, sweeping gently up), columnar limbs and a sloping back.
    "notiomastodon": animal(
        "quadruped", trunk={"length": 1.95, "hip_dorsal": 0.42, "shoulder_dorsal": 0.45, "glenoid_back": 0.10},
        hind=leg(0.42, [(0.95, 6), (0.72, -8), (0.20, 6)], toe=0.16, ball_z=0.10, toe_z=0.05),
        fore=leg(0.40, [(0.95, -6), (0.80, 3), (0.22, 3)], toe=0.16, ball_z=0.10, toe_z=0.05),
        neck=[(0.34, 34), (0.30, 20)],
        head={"length": 0.86, "pitch": -44, "depth": 0.64, "width": 0.52, "eye_radius": 0.034,
              "hinge_forward": 0.24, "jaw_short": 0.30, "chin": 0.38, "eye_forward": 0.60, "eye_up": 0.16,
              "snout_tip": 0.50},
        tail=[(0.30, 55), (0.30, 75), (0.28, 82)],
        girth={"hip": (0.58, 0.78, 0.66), "belly": (0.66, 0.70, 0.08), "chest": (0.56, 0.68, 0.70),
               "back": 0.40, "neck": (0.40, 0.34, 0.30), "tail": (0.070, 0.030), "tail_aspect": (1.0, 1.0),
               "thigh": (0.34, 0.22), "shin": (0.20, 0.17), "meta": (0.17, 0.16), "toe": 0.070,
               "arm": (0.30, 0.20, 0.165, 0.155)},
        features=["ears", "tusks", "long_trunk", "tail_tuft"], pattern="plain", toes=4, fingers=4,
        ears={"size": 0.80, "shape": "round", "up": 0.12, "out": 0.52, "forward": 0.02, "splay": 0.35,
              "back": 0.55, "rise": -1.0, "width": 0.56},
        tusks={"length": 1.20, "radius": 0.075, "back": 0.06, "out": 0.30, "drop": 0.10, "dip": 0.20,
               "curve": 0.34, "splay": 0.18},
        long_trunk={"length": 1.75, "radius": 0.17, "back": 0.04, "up": 0.10},
        tuft={"size": 0.14},
        feet={"hoof": True, "splay": 0.6, "toe_taper": 1.0, "outer_short": 0.08},
        hide=Hide(coat="leather", strand_mm=9.0)),
    # Arctotherium angustidens: the giant short-faced bear. A short broad muzzle on a huge skull,
    # shoulders above the hips, long heavy limbs and flat-footed hindfeet.
    "arctotherium": animal(
        "quadruped", trunk={"length": 1.45, "hip_dorsal": 0.22, "shoulder_dorsal": 0.30, "glenoid_back": 0.08},
        hind=leg(0.25, [(0.60, 20), (0.52, -34), (0.20, 46)], toe=0.17, ball_z=0.06, toe_z=0.035),
        fore=leg(0.26, [(0.62, -16), (0.60, 6), (0.16, 30)], toe=0.17, ball_z=0.06, toe_z=0.035),
        neck=[(0.30, 24), (0.26, 8)],
        head={"length": 0.52, "pitch": -12, "depth": 0.36, "width": 0.36, "eye_radius": 0.018,
              "hinge_forward": 0.14, "jaw_short": 0.05, "chin": 0.34, "eye_forward": 0.44, "eye_up": 0.20,
              "snout_tip": 0.66},
        tail=[(0.07, 30), (0.06, 50), (0.05, 60)],
        girth={"hip": (0.34, 0.46, 0.36), "belly": (0.36, 0.36, 0.05), "chest": (0.36, 0.46, 0.46),
               "back": 0.26, "neck": (0.28, 0.25, 0.22), "tail": (0.050, 0.030), "tail_aspect": (1.0, 1.0),
               "thigh": (0.24, 0.14), "shin": (0.14, 0.10), "meta": (0.095, 0.085), "toe": 0.050,
               "arm": (0.24, 0.17, 0.125, 0.11)},
        features=["muzzle", "ears"], pattern="plain", toes=5, fingers=5,
        muzzle={"pad": 0.30, "nose": 0.20, "nose_up": 0.16, "cheek": 0.40, "brow": 0.16},
        ears={"size": 0.32, "shape": "round", "up": 0.28},
        feet={"splay": 0.75, "claws": 0.9, "toe_taper": 0.95, "outer_short": 0.12},
        hide=Hide(coat="fur", strand_mm=9.0)),
    # Hippidion: a stocky South American horse with short robust limbs on single hooves and a long
    # skull whose nasal notch reaches far back (drawn as a slightly domed, fleshy muzzle).
    "hippidion": animal(
        "quadruped", trunk={"length": 1.15, "hip_dorsal": 0.20, "shoulder_dorsal": 0.26, "glenoid_back": 0.07},
        hind=leg(0.16, [(0.42, 18), (0.44, -28), (0.27, 12)], toe=0.10, ball_z=0.05, toe_z=0.03),
        fore=leg(0.15, [(0.40, -12), (0.42, 4), (0.23, 4)], toe=0.10, ball_z=0.05, toe_z=0.03),
        neck=[(0.36, 50), (0.32, 36)],
        head={"length": 0.58, "pitch": -44, "depth": 0.24, "width": 0.20, "eye_radius": 0.022,
              "hinge_forward": 0.16, "jaw_short": 0.06, "chin": 0.30, "eye_forward": 0.30, "eye_up": 0.18,
              "snout_tip": 0.54},
        tail=[(0.20, 50), (0.22, 72), (0.22, 80), (0.20, 84)],
        girth={"hip": (0.28, 0.38, 0.30), "belly": (0.29, 0.30, 0.05), "chest": (0.26, 0.34, 0.36),
               "back": 0.19, "neck": (0.18, 0.14, 0.115), "tail": (0.085, 0.060), "tail_aspect": (1.0, 1.0),
               "thigh": (0.21, 0.11), "shin": (0.092, 0.056), "meta": (0.050, 0.045), "toe": 0.055,
               "arm": (0.15, 0.092, 0.054, 0.047)},
        features=["masses", "muzzle", "ears"], pattern="plain", toes=1, fingers=1,
        # An upright mane along the crest of the neck and the swollen nasal region.
        masses=[{"at": "neck_mid", "offset": (0.0, 0.02, 0.14), "radii": (0.030, 0.36, 0.075),
                 "bones": ("neck_01", "neck_02"), "axis": (0.0, -0.72, 0.69)},
                {"at": "snout", "offset": (0.0, -0.14, 0.11), "radii": (0.075, 0.15, 0.055),
                 "bones": ("head",), "axis": (0.0, -0.69, -0.72)}],
        muzzle={"cheek": 0.38, "brow": 0.10},
        ears={"size": 0.44, "shape": "point", "up": 0.36, "splay": 0.35, "back": 0.30},
        feet={"hoof": True, "splay": 0.0, "toe_taper": 1.0},
        hide=Hide(coat="fur", strand_mm=5.0, fur_contrast=0.8)),
    # Protocyon: a hypercarnivorous Pleistocene canid, built like a large dhole with a short
    # strong muzzle, upright ears, long running legs and a brush tail.
    "protocyon": animal(
        "quadruped", trunk={"length": 0.56, "hip_dorsal": 0.07, "shoulder_dorsal": 0.09, "glenoid_back": 0.035},
        hind=leg(0.075, [(0.21, 24), (0.22, -40), (0.13, 24)], toe=0.060, ball_z=0.03, toe_z=0.016),
        fore=leg(0.075, [(0.19, -18), (0.21, 6), (0.09, 12)], toe=0.058, ball_z=0.03, toe_z=0.018),
        neck=[(0.16, 34), (0.14, 18)],
        head={"length": 0.225, "pitch": -14, "depth": 0.125, "width": 0.125, "eye_radius": 0.010,
              "hinge_forward": 0.14, "jaw_short": 0.04, "chin": 0.36, "eye_forward": 0.46, "eye_up": 0.22,
              "snout_tip": 0.58},
        tail=[(0.08, 30), (0.08, 50), (0.08, 60), (0.075, 60), (0.07, 55)],
        girth={"hip": (0.085, 0.13, 0.10), "belly": (0.085, 0.095, 0.010), "chest": (0.090, 0.13, 0.14),
               "back": 0.065, "neck": (0.075, 0.062, 0.055), "tail": (0.045, 0.030), "tail_aspect": (1.0, 1.0),
               "thigh": (0.060, 0.032), "shin": (0.028, 0.019), "meta": (0.017, 0.015), "toe": 0.014,
               "arm": (0.050, 0.034, 0.022, 0.018)},
        features=["muzzle", "ears", "teeth"], pattern="saddle", toes=4, fingers=4,
        muzzle={"pad": 0.24, "nose": 0.17, "nose_up": 0.14, "cheek": 0.30, "brow": 0.10},
        ears={"size": 0.62, "shape": "point", "up": 0.34, "splay": 0.40, "back": 0.15},
        feet={"splay": 0.55, "claws": 0.5, "toe_taper": 0.95, "outer_short": 0.15},
        hide=Hide(coat="fur", strand_mm=6.0)),
}
