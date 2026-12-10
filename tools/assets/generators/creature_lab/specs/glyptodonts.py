"""Creature Lab glyptodont specs: a rigid dome over a short-legged body, armored head and tail.

The carapace is one clipped dome (`carapace`), never a turtle shell with a
plastron: the belly, neck and limbs hang below its rim in fur.
"""

from ..hide import Hide
from .base import animal, leg

_FEET = {"splay": 0.6, "claws": 0.7, "toe_taper": 0.95}

SPECIES = {
    # Glyptodon: dome about 60% as tall as long with its apex just behind the middle, a cephalic
    # shield, a deep blunt skull and a tail of mobile rings of conical osteoderms, no club.
    "glyptodon": animal(
        "quadruped", trunk={"length": 1.05, "hip_dorsal": 0.22, "shoulder_dorsal": 0.22, "glenoid_back": 0.06},
        hind=leg(0.26, [(0.34, 10), (0.26, -16), (0.10, 10)], toe=0.12, ball_z=0.05, toe_z=0.03, splay=0.006),
        fore=leg(0.24, [(0.26, -10), (0.24, 6), (0.09, 10)], toe=0.10, ball_z=0.05, toe_z=0.03, splay=0.006),
        neck=[(0.15, 4), (0.13, -6)],
        head={"length": 0.34, "pitch": -14, "depth": 0.26, "width": 0.24, "eye_radius": 0.015,
              "hinge_forward": 0.22, "jaw_short": 0.08, "chin": 0.42, "eye_forward": 0.40, "eye_up": 0.16,
              "snout_tip": 0.72},
        tail=[(0.24, 6), (0.23, 10), (0.22, 12), (0.21, 12), (0.20, 10), (0.18, 8)],
        girth={"hip": (0.36, 0.34, 0.30), "belly": (0.40, 0.30, 0.06), "chest": (0.36, 0.30, 0.30),
               "back": 0.26, "neck": (0.16, 0.14, 0.13), "tail": (0.15, 0.055), "tail_aspect": (1.0, 1.0),
               "thigh": (0.15, 0.10), "shin": (0.10, 0.075), "meta": (0.070, 0.065), "toe": 0.035,
               "arm": (0.12, 0.095, 0.075, 0.065)},
        features=["carapace", "head_shield", "tail_rings", "muzzle", "ears"], toes=4, fingers=4,
        carapace={"length": 1.78, "width": 1.32, "height": 0.92, "rim_drop": 0.42, "along": 0.44},
        head_shield={},
        tail_rings={"count": 9, "studs": 5, "stud_size": 0.34, "start": 0.22, "stop": 0.90},
        muzzle={"nose": 0.24, "cheek": 0.40, "chin": 0.10},
        ears={"size": 0.20, "shape": "round", "up": 0.02, "out": 0.50, "forward": 0.04, "splay": 1.1},
        feet=_FEET,
        hide=Hide(coat="fur", armor="rosette", rosette_mm=48.0, strand_mm=8.0)),
    # Doedicurus: the largest glyptodont. A huge dome with a forward hump, and a long tail whose
    # flexible ringed base carries a rigid tube ending in a flattened mace; the horn spikes on
    # the mace are inferred from its attachment pits.
    "doedicurus": animal(
        "quadruped", trunk={"length": 1.15, "hip_dorsal": 0.24, "shoulder_dorsal": 0.24, "glenoid_back": 0.06},
        hind=leg(0.28, [(0.37, 10), (0.28, -16), (0.11, 10)], toe=0.13, ball_z=0.055, toe_z=0.03, splay=0.006),
        fore=leg(0.26, [(0.28, -10), (0.26, 6), (0.10, 10)], toe=0.11, ball_z=0.055, toe_z=0.03, splay=0.006),
        neck=[(0.16, 4), (0.14, -6)],
        head={"length": 0.36, "pitch": -14, "depth": 0.27, "width": 0.25, "eye_radius": 0.016,
              "hinge_forward": 0.22, "jaw_short": 0.08, "chin": 0.42, "eye_forward": 0.40, "eye_up": 0.16,
              "snout_tip": 0.70},
        tail=[(0.22, 2), (0.22, 5), (0.21, 6), (0.21, 5), (0.20, 3), (0.20, 1)],
        girth={"hip": (0.39, 0.37, 0.32), "belly": (0.43, 0.32, 0.06), "chest": (0.39, 0.32, 0.32),
               "back": 0.28, "neck": (0.17, 0.15, 0.14), "tail": (0.20, 0.12), "tail_aspect": (1.0, 1.0),
               "thigh": (0.16, 0.11), "shin": (0.11, 0.080), "meta": (0.075, 0.070), "toe": 0.038,
               "arm": (0.13, 0.10, 0.080, 0.070)},
        features=["carapace", "head_shield", "tail_rings", "tail_club", "muzzle", "ears"], toes=4, fingers=4,
        carapace={"length": 1.96, "width": 1.46, "height": 0.98, "rim_drop": 0.46, "along": 0.44,
                  "peak": {"forward": 0.40, "width": 0.78, "length": 0.52, "height": 1.12}},
        head_shield={},
        tail_rings={"count": 5, "start": 0.10, "stop": 0.46, "swell": 1.16},
        club={"radius": 0.20, "length": 3.0, "spike": 0.80},
        muzzle={"nose": 0.24, "cheek": 0.40, "chin": 0.10},
        ears={"size": 0.20, "shape": "round", "up": 0.02, "out": 0.50, "forward": 0.04, "splay": 1.1},
        feet=_FEET,
        hide=Hide(coat="fur", armor="rosette", rosette_mm=62.0, strand_mm=8.0)),
}
