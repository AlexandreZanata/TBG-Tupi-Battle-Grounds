"""Creature Lab Permian and Triassic specs from Brazil: a rauisuchian, a dicynodont, a giant
temnospondyl and a dinocephalian.

None of these had scales like a lizard's as far as is known; their hides are
drawn bare and leathery (`coat="leather"`) except the osteoderm-backed archosaur.
"""

from ..hide import Hide
from .base import animal, leg

SPECIES = {
    # Prestosuchus: a large loricatan walking on erect pillar-like limbs, with a deep narrow
    # skull, a paired row of small osteoderms down the back and hindlimbs longer than forelimbs.
    "prestosuchus": animal(
        "quadruped", trunk={"length": 1.85, "hip_dorsal": 0.22, "shoulder_dorsal": 0.25, "glenoid_back": 0.12},
        hind=leg(0.22, [(0.54, 16), (0.46, -26), (0.20, 24)], toe=0.20, ball_z=0.05, toe_z=0.03),
        fore=leg(0.21, [(0.42, -14), (0.36, 6), (0.14, 22)], toe=0.15, ball_z=0.05, toe_z=0.03),
        neck=[(0.34, 24), (0.30, 12)],
        head={"length": 0.90, "pitch": -2, "depth": 0.44, "width": 0.27, "eye_radius": 0.040,
              "hinge_forward": 0.08, "jaw_short": 0.03, "chin": 0.30, "eye_forward": 0.28, "eye_up": 0.28,
              "snout_tip": 0.30},
        tail=[(0.50, 2), (0.50, 4), (0.48, 5), (0.44, 4), (0.38, 2), (0.32, 0)],
        girth={"hip": (0.29, 0.48, 0.38), "belly": (0.31, 0.40, 0.06), "chest": (0.28, 0.42, 0.42),
               "back": 0.22, "neck": (0.21, 0.185, 0.165), "tail": (0.26, 0.022), "tail_aspect": (1.25, 0.80),
               "thigh": (0.24, 0.12), "shin": (0.12, 0.075), "meta": (0.065, 0.055), "toe": 0.030,
               "arm": (0.14, 0.095, 0.065, 0.050)},
        features=["osteoderms", "teeth"], pattern="broken_bands", pupil="slit", toes=4, fingers=4,
        osteoderms={"rows": [(0.10, 0.034, 0.018)], "spacing": 0.115, "tail_share": 0.8},
        feet={"splay": 0.9, "claws": 0.8},
        hide=Hide()),
    # Dinodontosaurus: a cow-sized dicynodont. A turtle-like horny beak, two tusks pointing
    # down and forward, a barrel body, sprawled forelimbs, more upright hindlimbs, short tail.
    "dinodontosaurus": animal(
        "quadruped", trunk={"length": 0.92, "hip_dorsal": 0.20, "shoulder_dorsal": 0.25, "glenoid_back": 0.08},
        hind=leg(0.20, [(0.34, 14), (0.30, -22), (0.11, 16)], toe=0.12, ball_z=0.04, toe_z=0.025),
        fore=leg(0.21, [(0.31, -20), (0.29, 10), (0.10, 20)], toe=0.11, ball_z=0.04, toe_z=0.025,
                 abduct=(22, 4, 0)),
        neck=[(0.20, 12), (0.18, 2)],
        head={"length": 0.52, "pitch": -12, "depth": 0.34, "width": 0.34, "eye_radius": 0.022,
              "hinge_forward": 0.24, "jaw_short": 0.10, "chin": 0.34, "eye_forward": 0.40, "eye_up": 0.22,
              "snout_tip": 0.42},
        tail=[(0.19, 22), (0.17, 34), (0.14, 42)],
        girth={"hip": (0.26, 0.36, 0.27), "belly": (0.29, 0.30, 0.06), "chest": (0.25, 0.32, 0.26),
               "back": 0.20, "neck": (0.16, 0.145, 0.135), "tail": (0.14, 0.050), "tail_aspect": (1.0, 1.0),
               "thigh": (0.15, 0.095), "shin": (0.095, 0.065), "meta": (0.060, 0.054), "toe": 0.028,
               "arm": (0.14, 0.095, 0.065, 0.056)},
        features=["beak", "saber_teeth"], pattern="soft_dapple", toes=5, fingers=5,
        sabers={"length": 0.62, "width": 0.065, "flat": 0.80, "back": 0.30, "out": 0.30, "drop": 0.28,
                "rake": -0.25},
        feet={"splay": 0.9, "claws": 0.6, "toe_taper": 0.95, "outer_short": 0.12},
        hide=Hide(coat="leather", strand_mm=7.0, fur_contrast=0.8)),
    # Prionosuchus: a gharial-snouted archegosaurid amphibian. A very long narrow snout on a low
    # flat skull with eyes set far back, a long body on short weak limbs and a deep swimming tail.
    "prionosuchus": animal(
        "quadruped", trunk={"length": 1.55, "hip_dorsal": 0.13, "shoulder_dorsal": 0.13, "glenoid_back": 0.10},
        hind=leg(0.30, [(0.18, 30), (0.15, -30), (0.08, 40)], toe=0.11, ball_z=0.03, toe_z=0.015, splay=0.012),
        fore=leg(0.29, [(0.17, -28), (0.14, 14), (0.07, 36)], toe=0.10, ball_z=0.03, toe_z=0.015, splay=0.012,
                 abduct=(20, 0, 0)),
        neck=[(0.18, 4), (0.16, 0)],
        head={"length": 1.10, "pitch": -3, "depth": 0.21, "width": 0.36, "eye_radius": 0.032,
              "hinge_forward": 0.05, "jaw_short": 0.02, "chin": 0.26, "eye_forward": 0.13, "eye_up": 0.42,
              "snout_tip": 0.15},
        tail=[(0.50, 2), (0.50, 3), (0.48, 3), (0.45, 2), (0.40, 1), (0.36, 0)],
        girth={"hip": (0.26, 0.40, 0.19), "belly": (0.33, 0.25, 0.02), "chest": (0.29, 0.36, 0.22),
               "back": 0.17, "neck": (0.22, 0.20, 0.18), "tail": (0.17, 0.020), "tail_aspect": (1.50, 0.62),
               "thigh": (0.085, 0.060), "shin": (0.055, 0.045), "meta": (0.042, 0.038), "toe": 0.022,
               "arm": (0.075, 0.055, 0.042, 0.036)},
        features=["masses", "teeth"], pattern="soft_dapple", toes=5, fingers=4,
        # The expanded, spatulate tip of the snout.
        masses=[{"at": "snout", "offset": (0.0, -0.07, -0.01), "radii": (0.085, 0.11, 0.045),
                 "bones": ("head",)}],
        feet={"splay": 1.2, "claws": 0.0, "toe_taper": 0.85},
        hide=Hide(coat="leather", strand_mm=5.0, fur_contrast=0.5)),
    # Pampaphoneus: an anteosaurid dinocephalian known from skulls. A robust snout, a boss over
    # each eye and strongly recurved canines; the body follows better-known anteosaurs: fairly
    # long semi-erect limbs and a long tail.
    "pampaphoneus": animal(
        "quadruped", trunk={"length": 1.05, "hip_dorsal": 0.16, "shoulder_dorsal": 0.22, "glenoid_back": 0.08},
        hind=leg(0.20, [(0.36, 16), (0.32, -24), (0.13, 22)], toe=0.13, ball_z=0.04, toe_z=0.025),
        fore=leg(0.21, [(0.34, -18), (0.30, 8), (0.11, 22)], toe=0.12, ball_z=0.04, toe_z=0.025,
                 abduct=(20, 0, 0)),
        neck=[(0.22, 14), (0.20, 6)],
        head={"length": 0.56, "pitch": -4, "depth": 0.30, "width": 0.27, "eye_radius": 0.020,
              "hinge_forward": 0.12, "jaw_short": 0.04, "chin": 0.36, "eye_forward": 0.36, "eye_up": 0.26,
              "snout_tip": 0.50},
        tail=[(0.26, 4), (0.25, 8), (0.24, 10), (0.22, 8), (0.20, 5), (0.17, 2)],
        girth={"hip": (0.24, 0.34, 0.26), "belly": (0.28, 0.28, 0.05), "chest": (0.27, 0.32, 0.30),
               "back": 0.18, "neck": (0.145, 0.130, 0.120), "tail": (0.15, 0.015), "tail_aspect": (1.10, 0.90),
               "thigh": (0.15, 0.085), "shin": (0.085, 0.058), "meta": (0.055, 0.048), "toe": 0.026,
               "arm": (0.13, 0.085, 0.060, 0.050)},
        features=["masses", "saber_teeth", "teeth"], pattern="broken_bands", toes=5, fingers=5,
        # The thickened bone over and behind each orbit.
        masses=[{"at": "eye", "offset": (0.066, -0.02, 0.030), "radii": (0.045, 0.080, 0.032),
                 "bones": ("head",), "mirror": True}],
        sabers={"length": 0.46, "width": 0.062, "flat": 0.80, "back": 0.30, "out": 0.30, "drop": 0.24,
                "rake": 0.30},
        feet={"splay": 0.9, "claws": 0.7},
        hide=Hide(coat="leather", strand_mm=6.0, fur_contrast=0.8)),
}
