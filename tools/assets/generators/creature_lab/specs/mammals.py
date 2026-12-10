"""Creature Lab mammal specs: sabertooths, a sparassodont, a litoptern and a notoungulate.

Mammals reuse the quadruped plan with their own heads (`muzzle`, `ears`),
paws or hooves (`feet`) and a fur coat (`hide`). Coat colors and markings are
artistic everywhere; `docs/creature_lab/SPECIES.md` lists what is documented.
"""

from ..hide import Hide
from .base import animal, leg

_PAW = {"splay": 0.55, "claws": 0.5, "toe_taper": 0.95, "outer_short": 0.15}

SPECIES = {
    # Smilodon populator: high shoulders over a short sloping back, forelimbs longer and far
    # heavier than the hindlimbs, bobtail, narrow straight-profiled skull, canines visible with
    # the mouth closed.
    "smilodon_populator": animal(
        "quadruped", trunk={"length": 1.02, "hip_dorsal": 0.13, "shoulder_dorsal": 0.27, "glenoid_back": 0.06},
        hind=leg(0.17, [(0.38, 22), (0.34, -38), (0.20, 12)], toe=0.10, ball_z=0.045, toe_z=0.028),
        fore=leg(0.17, [(0.36, -22), (0.36, 6), (0.12, 14)], toe=0.11, ball_z=0.045, toe_z=0.030),
        neck=[(0.22, 20), (0.18, 6)],
        head={"length": 0.36, "pitch": -12, "depth": 0.22, "width": 0.21, "eye_radius": 0.019,
              "hinge_forward": 0.14, "jaw_short": 0.06, "chin": 0.34, "eye_forward": 0.42, "eye_up": 0.20,
              "snout_tip": 0.70},
        tail=[(0.11, 30), (0.10, 46), (0.09, 54)],
        girth={"hip": (0.19, 0.26, 0.20), "belly": (0.185, 0.17, 0.02), "chest": (0.21, 0.28, 0.28),
               "back": 0.14, "neck": (0.17, 0.15, 0.135), "tail": (0.045, 0.028), "tail_aspect": (1.0, 1.0),
               "thigh": (0.13, 0.080), "shin": (0.078, 0.052), "meta": (0.048, 0.043), "toe": 0.032,
               "arm": (0.15, 0.115, 0.078, 0.064)},
        features=["muzzle", "ears", "saber_teeth"], pattern="soft_dapple", toes=4, fingers=4,
        sabers={"length": 1.02, "width": 0.165, "flat": 0.50, "back": 0.44, "out": 0.25, "drop": 0.22, "rake": 0.22},
        muzzle={"pad": 0.30, "nose": 0.17, "nose_up": 0.14, "cheek": 0.42, "brow": 0.16, "chin": 0.16},
        ears={"size": 0.44, "shape": "round"},
        feet=_PAW,
        hide=Hide(coat="fur", strand_mm=7.0)),
    # Thylacosmilus: a sparassodont, not a cat. Long slender parallel sabers sheathed by deep
    # chin flanges, small eyes, strong neck and forelimbs, short shins and flat-footed hindlimbs.
    # The tail was not preserved (kept moderate).
    "thylacosmilus": animal(
        "quadruped", trunk={"length": 0.58, "hip_dorsal": 0.07, "shoulder_dorsal": 0.12, "glenoid_back": 0.04},
        hind=leg(0.085, [(0.20, 24), (0.17, -40), (0.07, 50)], toe=0.075, ball_z=0.03, toe_z=0.016),
        fore=leg(0.090, [(0.19, -24), (0.19, 8), (0.06, 30)], toe=0.070, ball_z=0.03, toe_z=0.018),
        neck=[(0.15, 24), (0.13, 8)],
        head={"length": 0.25, "pitch": -10, "depth": 0.155, "width": 0.125, "eye_radius": 0.010,
              "hinge_forward": 0.14, "jaw_short": 0.04, "chin": 0.36, "eye_forward": 0.46, "eye_up": 0.22,
              "snout_tip": 0.62},
        tail=[(0.09, 16), (0.09, 28), (0.09, 34), (0.085, 30), (0.08, 22), (0.07, 14)],
        girth={"hip": (0.098, 0.14, 0.105), "belly": (0.10, 0.10, 0.014), "chest": (0.108, 0.14, 0.145),
               "back": 0.074, "neck": (0.092, 0.082, 0.074), "tail": (0.036, 0.010), "tail_aspect": (1.0, 1.0),
               "thigh": (0.064, 0.040), "shin": (0.038, 0.028), "meta": (0.026, 0.024), "toe": 0.017,
               "arm": (0.070, 0.054, 0.038, 0.032)},
        features=["muzzle", "ears", "saber_teeth", "jaw_flange"], pattern="brindle", toes=4, fingers=4,
        sabers={"length": 1.30, "width": 0.105, "flat": 0.55, "back": 0.42, "out": 0.24, "drop": 0.20, "rake": 0.10},
        flange={"length": 1.05, "back": 0.80, "out": 0.16, "width": 0.22},
        muzzle={"pad": 0.22, "nose": 0.16, "nose_up": 0.14, "cheek": 0.34, "brow": 0.10},
        ears={"size": 0.40, "shape": "round", "up": 0.26},
        feet=_PAW,
        hide=Hide(coat="fur", strand_mm=6.0, rump_only=True)),
    # Macrauchenia: camel-sized litoptern. Long erect llama-like neck, long limbs ending in three
    # hoofed toes, nostrils high on the skull. The nose is kept short and fleshy (moose or saiga
    # like), not an elephant trunk.
    "macrauchenia": animal(
        "quadruped", trunk={"length": 1.30, "hip_dorsal": 0.16, "shoulder_dorsal": 0.24, "glenoid_back": 0.08},
        hind=leg(0.20, [(0.52, 18), (0.56, -30), (0.38, 14)], toe=0.12, ball_z=0.06, toe_z=0.03),
        fore=leg(0.19, [(0.48, -14), (0.56, 4), (0.36, 6)], toe=0.12, ball_z=0.06, toe_z=0.03),
        neck=[(0.52, 62), (0.46, 52)],
        head={"length": 0.50, "pitch": -18, "depth": 0.20, "width": 0.16, "eye_radius": 0.022,
              "hinge_forward": 0.16, "jaw_short": 0.07, "chin": 0.30, "eye_forward": 0.36, "eye_up": 0.22,
              "snout_tip": 0.50},
        tail=[(0.11, 40), (0.11, 62), (0.10, 72), (0.10, 76)],
        girth={"hip": (0.26, 0.36, 0.28), "belly": (0.27, 0.30, 0.06), "chest": (0.25, 0.32, 0.36),
               "back": 0.17, "neck": (0.16, 0.115, 0.095), "tail": (0.040, 0.020), "tail_aspect": (1.0, 1.0),
               "thigh": (0.21, 0.11), "shin": (0.095, 0.058), "meta": (0.050, 0.044), "toe": 0.038,
               "arm": (0.16, 0.095, 0.056, 0.046)},
        features=["muzzle", "ears", "proboscis", "tail_tuft"], pattern="plain", toes=3, fingers=3,
        proboscis={"length": 0.62, "width": 0.30, "up": 0.10},
        muzzle={"cheek": 0.34, "brow": 0.10},
        ears={"size": 0.52, "shape": "point", "up": 0.34, "splay": 0.55, "back": 0.35},
        tuft={"size": 0.13},
        feet={"hoof": True, "splay": 0.55, "toe_taper": 1.0, "outer_short": 0.12},
        hide=Hide(coat="fur", strand_mm=9.0)),
    # Protypotherium: a small interatheriid notoungulate built like a big rodent, not a rabbit.
    # Rat-like skull on a short neck, long body, slender clawed limbs and a long tail.
    "protypotherium": animal(
        "quadruped", trunk={"length": 0.27, "hip_dorsal": 0.036, "shoulder_dorsal": 0.040, "glenoid_back": 0.02},
        hind=leg(0.046, [(0.085, 28), (0.095, -44), (0.045, 36)], toe=0.036, ball_z=0.012, toe_z=0.007),
        fore=leg(0.042, [(0.065, -20), (0.065, 10), (0.030, 28)], toe=0.028, ball_z=0.012, toe_z=0.007),
        neck=[(0.050, 26), (0.044, 10)],
        head={"length": 0.118, "pitch": -10, "depth": 0.064, "width": 0.058, "eye_radius": 0.0088,
              "hinge_forward": 0.16, "jaw_short": 0.06, "chin": 0.32, "eye_forward": 0.40, "eye_up": 0.28,
              "snout_tip": 0.50},
        tail=[(0.062, 14), (0.062, 24), (0.060, 24), (0.056, 16), (0.052, 8), (0.048, 2)],
        girth={"hip": (0.052, 0.078, 0.056), "belly": (0.056, 0.066, 0.012), "chest": (0.048, 0.062, 0.058),
               "back": 0.037, "neck": (0.038, 0.034, 0.031), "tail": (0.016, 0.005), "tail_aspect": (1.0, 1.0),
               "thigh": (0.034, 0.017), "shin": (0.016, 0.010), "meta": (0.009, 0.008), "toe": 0.006,
               "arm": (0.022, 0.014, 0.010, 0.008)},
        features=["muzzle", "ears"], pattern="speckle", toes=4, fingers=4,
        muzzle={"pad": 0.20, "nose": 0.11, "nose_up": 0.12, "cheek": 0.22},
        ears={"size": 0.50, "shape": "round", "up": 0.30},
        feet={"splay": 0.7, "claws": 0.8, "toe_taper": 0.9},
        hide=Hide(coat="fur", strand_mm=4.0)),
    # Borhyaena: dog-sized sparassodont with a big deep head on a long powerful neck and legs
    # shorter and heavier than a pursuit predator's.
    "borhyaena": animal(
        "quadruped", trunk={"length": 0.60, "hip_dorsal": 0.07, "shoulder_dorsal": 0.11, "glenoid_back": 0.04},
        hind=leg(0.090, [(0.19, 22), (0.18, -36), (0.075, 40)], toe=0.072, ball_z=0.03, toe_z=0.016),
        fore=leg(0.092, [(0.17, -20), (0.17, 8), (0.055, 26)], toe=0.066, ball_z=0.03, toe_z=0.018),
        neck=[(0.17, 24), (0.15, 8)],
        head={"length": 0.28, "pitch": -10, "depth": 0.165, "width": 0.142, "eye_radius": 0.0145,
              "hinge_forward": 0.14, "jaw_short": 0.04, "chin": 0.36, "eye_forward": 0.44, "eye_up": 0.27,
              "snout_tip": 0.58},
        tail=[(0.090, 22), (0.090, 34), (0.088, 34), (0.085, 28), (0.080, 20), (0.070, 12)],
        girth={"hip": (0.10, 0.15, 0.11), "belly": (0.11, 0.11, 0.02), "chest": (0.11, 0.15, 0.15),
               "back": 0.078, "neck": (0.098, 0.088, 0.080), "tail": (0.042, 0.012), "tail_aspect": (1.0, 1.0),
               "thigh": (0.068, 0.040), "shin": (0.038, 0.027), "meta": (0.025, 0.022), "toe": 0.017,
               "arm": (0.064, 0.048, 0.034, 0.028)},
        features=["muzzle", "ears", "teeth"], pattern="saddle", toes=4, fingers=4,
        # The deep skull's blended skin covers the eyeball: paint the eye on that skin.
        eye_surface=True,
        muzzle={"pad": 0.18, "nose": 0.11, "nose_up": 0.12, "cheek": 0.36, "brow": 0.08},
        ears={"size": 0.34, "shape": "round", "up": 0.26},
        feet=_PAW,
        hide=Hide(coat="fur", strand_mm=6.0)),
}
