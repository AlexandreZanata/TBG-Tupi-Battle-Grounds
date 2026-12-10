"""Creature Lab herbivorous dinosaur specs: sauropods, an ornithopod and Chilesaurus.

Sauropods stand on columnar limbs with clawless hands and carry small boxy
heads; their tails thin out into a whip (`tail_power`). Documented traits
versus inference are separated in `docs/creature_lab/SPECIES.md`.
"""

from ..hide import Hide
from .base import animal, arm, leg

# Columnar sauropod feet: a tight ring of short toes, claws only behind.
_PILLAR = {"splay": 0.55, "fore_claws": 0.0, "hind_claws": 0.8, "toe_taper": 1.0, "outer_short": 0.10}

SPECIES = {
    # Chilesaurus: a plant-eating theropod-line oddity. Small head on a long neck, a deep gut
    # under the backward pubis, robust two-fingered arms and broad four-toed feet. No beak is
    # documented, so the muzzle stays a plain blunt snout.
    "chilesaurus": animal(
        "biped", trunk={"length": 0.82, "hip_dorsal": 0.14, "rise": 0.03, "glenoid_back": 0.08},
        hind=leg(0.17, [(0.40, 22), (0.40, -30), (0.20, 14)], toe=0.17, ball_z=0.045, splay=0.0),
        fore=arm(0.14, 0.20, [(0.21, -46), (0.17, 58), (0.10, 74)]),
        neck=[(0.31, 48), (0.27, 30)],
        head={"length": 0.21, "pitch": -16, "depth": 0.11, "width": 0.095, "eye_radius": 0.017,
              "hinge_forward": 0.18, "jaw_short": 0.08, "chin": 0.32, "eye_forward": 0.32, "eye_up": 0.20,
              "snout_tip": 0.46},
        tail=[(0.34, -2), (0.34, 1), (0.33, 3), (0.31, 4), (0.28, 3), (0.25, 1)],
        girth={"hip": (0.19, 0.30, 0.23), "belly": (0.22, 0.25, 0.08), "chest": (0.17, 0.21, 0.21),
               "back": 0.12, "neck": (0.090, 0.062, 0.052), "tail": (0.16, 0.013), "tail_aspect": (1.20, 0.84),
               "thigh": (0.17, 0.080), "shin": (0.085, 0.050), "meta": (0.050, 0.042), "toe": 0.022,
               "arm": (0.062, 0.046, 0.034, 0.026)},
        features=["hand_claws"], pattern="speckle", toes=4, fingers=2,
        hand_claws={"sizes": (2.2, 2.0)},
        feet={"splay": 1.15, "claws": 0.8},
        hide=Hide()),
    # Talenkauen: a biped, Dryosaurus-like elasmarian with a proportionally longer neck and a
    # small beaked head; the thin plates on its ribs lie under the skin and are not armor.
    "talenkauen": animal(
        "biped", trunk={"length": 0.88, "hip_dorsal": 0.15, "rise": 0.03, "glenoid_back": 0.08},
        hind=leg(0.17, [(0.50, 26), (0.56, -34), (0.31, 14)], toe=0.18, ball_z=0.05, splay=0.0),
        fore=arm(0.13, 0.20, [(0.24, -50), (0.22, 60), (0.12, 76)]),
        neck=[(0.38, 46), (0.33, 30)],
        head={"length": 0.29, "pitch": -16, "depth": 0.145, "width": 0.115, "eye_radius": 0.022,
              "hinge_forward": 0.18, "jaw_short": 0.10, "chin": 0.32, "eye_forward": 0.32, "eye_up": 0.20,
              "snout_tip": 0.32},
        tail=[(0.40, -3), (0.42, 0), (0.42, 3), (0.40, 4), (0.38, 3), (0.34, 1)],
        girth={"hip": (0.18, 0.29, 0.22), "belly": (0.20, 0.22, 0.07), "chest": (0.165, 0.20, 0.19),
               "back": 0.12, "neck": (0.10, 0.068, 0.058), "tail": (0.17, 0.014), "tail_aspect": (1.25, 0.80),
               "thigh": (0.18, 0.082), "shin": (0.090, 0.048), "meta": (0.043, 0.034), "toe": 0.022,
               "arm": (0.050, 0.034, 0.026, 0.021)},
        features=["beak"], pattern="saddle", toes=4, fingers=4,
        feet={"splay": 0.9, "claws": 0.7},
        hide=Hide()),
    # Amargasaurus: dicraeosaurid. Neck short for a sauropod and crossed by paired neural
    # spines bowed backward, tallest mid-neck; forelimbs shorter than hindlimbs, head held down.
    "amargasaurus": animal(
        "quadruped", trunk={"length": 2.05, "hip_dorsal": 0.30, "shoulder_dorsal": 0.44, "glenoid_back": 0.16},
        hind=leg(0.42, [(1.00, 8), (0.68, -12), (0.20, 8)], toe=0.20, ball_z=0.10, toe_z=0.05),
        fore=leg(0.36, [(0.72, -8), (0.60, 4), (0.22, 4)], toe=0.11, ball_z=0.10, toe_z=0.05),
        neck=[(1.20, 30), (1.10, 12)],
        head={"length": 0.56, "pitch": -34, "depth": 0.25, "width": 0.22, "eye_radius": 0.026,
              "hinge_forward": 0.18, "jaw_short": 0.06, "chin": 0.30, "eye_forward": 0.34, "eye_up": 0.24,
              "snout_tip": 0.62},
        tail=[(0.95, 2), (0.95, 6), (0.92, 8), (0.88, 8), (0.80, 5), (0.72, 2)],
        girth={"hip": (0.48, 0.76, 0.54), "belly": (0.56, 0.56, 0.08), "chest": (0.46, 0.58, 0.58),
               "back": 0.36, "neck": (0.30, 0.21, 0.15), "tail": (0.34, 0.022), "tail_aspect": (1.20, 0.86),
               "tail_power": 1.7, "thigh": (0.34, 0.22), "shin": (0.20, 0.17), "meta": (0.16, 0.15),
               "toe": 0.070, "arm": (0.25, 0.18, 0.15, 0.14)},
        features=["dorsal_spines"], pattern="saddle", toes=3, fingers=3,
        spines={"height": 0.60, "spacing": 0.25, "pairs": True, "gap": 0.20, "sweep": 30.0, "base": 0.10,
                "back_height": 0.26, "tail_share": 0.12},
        feet=_PILLAR,
        hide=Hide()),
    # Saltasaurus: small titanosaur with a hippo-like barrel, wide-gauge stubby limbs, a short
    # neck and large oval osteoderms set irregularly in the hide.
    "saltasaurus": animal(
        "quadruped", trunk={"length": 1.90, "hip_dorsal": 0.30, "shoulder_dorsal": 0.36, "glenoid_back": 0.15},
        hind=leg(0.52, [(0.86, 8), (0.60, -12), (0.17, 8)], toe=0.19, ball_z=0.09, toe_z=0.045),
        fore=leg(0.46, [(0.70, -8), (0.54, 4), (0.21, 4)], toe=0.10, ball_z=0.09, toe_z=0.045),
        neck=[(0.95, 36), (0.88, 22)],
        head={"length": 0.44, "pitch": -22, "depth": 0.21, "width": 0.19, "eye_radius": 0.022,
              "hinge_forward": 0.18, "jaw_short": 0.06, "chin": 0.30, "eye_forward": 0.34, "eye_up": 0.24,
              "snout_tip": 0.60},
        tail=[(0.72, 2), (0.72, 5), (0.68, 7), (0.62, 7), (0.56, 4), (0.50, 2)],
        girth={"hip": (0.56, 0.72, 0.52), "belly": (0.70, 0.58, 0.10), "chest": (0.54, 0.58, 0.56),
               "back": 0.38, "neck": (0.30, 0.20, 0.14), "tail": (0.31, 0.022), "tail_aspect": (1.15, 0.90),
               "tail_power": 1.5, "thigh": (0.33, 0.21), "shin": (0.19, 0.16), "meta": (0.15, 0.14),
               "toe": 0.065, "arm": (0.24, 0.17, 0.14, 0.13)},
        features=["scatter_osteoderms"], pattern="speckle", toes=3, fingers=3,
        scatter={"rows": [(0.20, 0.062), (0.50, 0.058), (0.80, 0.050)], "count": 10, "seed": 11,
                 "tail_reach": 0.30},
        feet=_PILLAR,
        hide=Hide()),
    # Brachytrachelopan: the short-necked dicraeosaurid. Neck about three quarters of the back's
    # length with low forward-leaning spines, a high back and a long whip tail.
    "brachytrachelopan": animal(
        "quadruped", trunk={"length": 2.15, "hip_dorsal": 0.32, "shoulder_dorsal": 0.46, "glenoid_back": 0.16},
        hind=leg(0.42, [(0.98, 8), (0.66, -12), (0.20, 8)], toe=0.20, ball_z=0.10, toe_z=0.05),
        fore=leg(0.36, [(0.72, -8), (0.60, 4), (0.22, 4)], toe=0.11, ball_z=0.10, toe_z=0.05),
        neck=[(0.80, 36), (0.72, 16)],
        head={"length": 0.54, "pitch": -24, "depth": 0.25, "width": 0.22, "eye_radius": 0.026,
              "hinge_forward": 0.18, "jaw_short": 0.06, "chin": 0.30, "eye_forward": 0.34, "eye_up": 0.24,
              "snout_tip": 0.62},
        tail=[(1.05, 2), (1.05, 6), (1.02, 8), (0.98, 8), (0.90, 5), (0.82, 2)],
        girth={"hip": (0.50, 0.78, 0.56), "belly": (0.58, 0.58, 0.08), "chest": (0.48, 0.60, 0.60),
               "back": 0.40, "neck": (0.31, 0.22, 0.16), "tail": (0.35, 0.020), "tail_aspect": (1.20, 0.86),
               "tail_power": 1.8, "thigh": (0.34, 0.22), "shin": (0.20, 0.17), "meta": (0.16, 0.15),
               "toe": 0.070, "arm": (0.25, 0.18, 0.15, 0.14)},
        features=["dorsal_spines"], pattern="soft_dapple", toes=3, fingers=3,
        spines={"height": 0.20, "spacing": 0.24, "pairs": True, "gap": 0.40, "sweep": -14.0, "base": 0.22,
                "back_height": 0.16, "tail_share": 0.10},
        feet=_PILLAR,
        hide=Hide()),
}
