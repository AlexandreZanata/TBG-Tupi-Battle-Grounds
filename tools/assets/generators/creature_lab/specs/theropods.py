"""Creature Lab theropod specs: paravians, ceratosaurs, herrerasaurids and megaraptorans.

Documented traits versus inference are separated per species in
`docs/creature_lab/SPECIES.md`; the comments here only say what each block of
numbers is meant to build.
"""

from ..hide import Hide
from .base import animal, arm, leg

SPECIES = {
    # Unenlagia: bird-like unenlagiine. The skull is unknown, so the long shallow snout follows
    # Buitreraptor and Austroraptor; wings fold flat on the flank instead of hanging as pouches.
    "unenlagia": animal(
        "biped", trunk={"length": 0.50, "hip_dorsal": 0.08, "rise": 0.03, "glenoid_back": 0.04},
        hind=leg(0.095, [(0.31, 28), (0.37, -38), (0.22, 16)], toe=0.11, ball_z=0.03, splay=0.0),
        fore=arm(0.085, 0.10, [(0.18, -62), (0.165, 70), (0.12, -95)]),
        neck=[(0.22, 50), (0.19, 26)],
        head={"length": 0.33, "pitch": -12, "depth": 0.085, "width": 0.066, "eye_radius": 0.016,
              "hinge_forward": 0.12, "jaw_short": 0.04, "chin": 0.26, "eye_forward": 0.22, "eye_up": 0.26,
              "snout_tip": 0.26},
        tail=[(0.23, -4), (0.24, -1), (0.25, 1), (0.25, 2), (0.24, 2), (0.22, 1)],
        girth={"hip": (0.095, 0.17, 0.125), "belly": (0.10, 0.12, 0.03), "chest": (0.092, 0.118, 0.116),
               "back": 0.068, "neck": (0.056, 0.040, 0.037), "tail": (0.085, 0.008), "tail_aspect": (1.15, 0.82),
               "thigh": (0.115, 0.048), "shin": (0.050, 0.025), "meta": (0.021, 0.018), "toe": 0.011,
               "arm": (0.026, 0.018, 0.013, 0.010)},
        features=["plumage", "sickle", "teeth"], cover="feather", pattern="barred", pupil="slit",
        plumage={"wing": 0.42, "tail_fan": 0.20, "crest": 0.035, "depth": 0.21, "sag": 0.16},
        hide=Hide()),
    # Noasaurus: gracile noasaurid, not a small abelisaur. Long sigmoid neck and a small low head
    # (after Masiakasaurus), slender running legs and the enlarged claw on the hand.
    "noasaurus": animal(
        "biped", trunk={"length": 0.40, "hip_dorsal": 0.06, "rise": 0.02, "glenoid_back": 0.035},
        hind=leg(0.070, [(0.24, 28), (0.29, -38), (0.18, 16)], toe=0.085, ball_z=0.025, splay=0.0),
        fore=arm(0.066, 0.085, [(0.11, -48), (0.075, 66), (0.060, 80)]),
        neck=[(0.20, 54), (0.18, 34)],
        head={"length": 0.20, "pitch": -14, "depth": 0.074, "width": 0.058, "eye_radius": 0.012,
              "hinge_forward": 0.14, "jaw_short": 0.05, "chin": 0.28, "eye_forward": 0.28, "eye_up": 0.24,
              "snout_tip": 0.34},
        tail=[(0.18, -3), (0.18, 0), (0.17, 2), (0.17, 3), (0.16, 2), (0.14, 1)],
        girth={"hip": (0.072, 0.13, 0.095), "belly": (0.075, 0.090, 0.022), "chest": (0.068, 0.088, 0.088),
               "back": 0.050, "neck": (0.046, 0.033, 0.029), "tail": (0.062, 0.006), "tail_aspect": (1.15, 0.82),
               "thigh": (0.076, 0.032), "shin": (0.034, 0.018), "meta": (0.016, 0.013), "toe": 0.008,
               "arm": (0.024, 0.018, 0.014, 0.014)},
        features=["hand_claws", "teeth"], pattern="speckle", toes=3, fingers=4,
        # The enlarged manual ungual must read at game distance: on this small animal a thinner
        # claw falls under the runtime voxel and meshes as a blunt stump.
        hand_claws={"sizes": (6.0,)},
        hide=Hide()),
    # Herrerasaurus: long narrow rectangular skull on a level neck, forelimbs under half the
    # hindlimb but with big grasping claws, a long stiff tail.
    "herrerasaurus": animal(
        "biped", trunk={"length": 0.98, "hip_dorsal": 0.14, "rise": 0.04, "glenoid_back": 0.09},
        hind=leg(0.17, [(0.52, 26), (0.50, -34), (0.28, 16)], toe=0.20, ball_z=0.05, splay=0.0),
        fore=arm(0.16, 0.24, [(0.24, -46), (0.18, 58), (0.15, 74)]),
        neck=[(0.30, 34), (0.27, 12)],
        head={"length": 0.52, "pitch": -8, "depth": 0.20, "width": 0.14, "eye_radius": 0.024,
              "hinge_forward": 0.10, "jaw_short": 0.03, "chin": 0.30, "eye_forward": 0.26, "eye_up": 0.26,
              "snout_tip": 0.54},
        tail=[(0.46, -3), (0.46, 0), (0.44, 2), (0.42, 3), (0.38, 2), (0.34, 1)],
        girth={"hip": (0.19, 0.34, 0.25), "belly": (0.20, 0.24, 0.05), "chest": (0.18, 0.24, 0.24),
               "back": 0.13, "neck": (0.12, 0.095, 0.085), "tail": (0.17, 0.014), "tail_aspect": (1.18, 0.84),
               "thigh": (0.19, 0.085), "shin": (0.085, 0.046), "meta": (0.042, 0.036), "toe": 0.021,
               "arm": (0.062, 0.046, 0.034, 0.026)},
        features=["hand_claws", "teeth"], pattern="broken_bands", pupil="round", toes=3, fingers=3,
        hand_claws={"sizes": (2.7, 2.5, 2.1)},
        hide=Hide()),
    # Skorpiovenator: stout abelisaurid. Short, deep, blunt skull whose roof is a mass of
    # rugosities with an inflated brow, but no horns; vestigial arms, heavy hindlimbs.
    "skorpiovenator": animal(
        "biped", trunk={"length": 1.42, "hip_dorsal": 0.24, "rise": 0.09, "glenoid_back": 0.12},
        hind=leg(0.25, [(0.82, 24), (0.72, -32), (0.42, 16)], toe=0.33, ball_z=0.07, splay=0.0),
        fore=arm(0.25, 0.34, [(0.17, -40), (0.07, 85), (0.06, 95)]),
        neck=[(0.36, 34), (0.31, 14)],
        head={"length": 0.58, "pitch": -10, "depth": 0.45, "width": 0.31, "eye_radius": 0.028,
              "hinge_forward": 0.10, "jaw_short": 0.05, "chin": 0.30, "eye_forward": 0.26, "eye_up": 0.26,
              "snout_tip": 0.70},
        tail=[(0.62, -4), (0.62, 0), (0.60, 3), (0.55, 4), (0.48, 3), (0.43, 2)],
        girth={"hip": (0.33, 0.50, 0.41), "belly": (0.38, 0.40, 0.09), "chest": (0.34, 0.38, 0.43),
               "back": 0.24, "neck": (0.28, 0.24, 0.21), "tail": (0.32, 0.026), "tail_aspect": (1.22, 0.84),
               "thigh": (0.38, 0.16), "shin": (0.165, 0.088), "meta": (0.080, 0.068), "toe": 0.040,
               "arm": (0.050, 0.038, 0.028, 0.022)},
        features=["masses", "feature_scales", "teeth"], pattern="broken_bands", pupil="slit", toes=3, fingers=4,
        # The deep skull's blended skin covers the eyeball: paint the eye on that skin.
        eye_surface=True,
        # The inflated, ornamented brow over each orbit and the hummocky nasal roof.
        masses=[{"at": "eye", "offset": (0.075, 0.02, 0.085), "radii": (0.070, 0.13, 0.050),
                 "bones": ("head",), "mirror": True, "cover": "scute"},
                {"at": "snout", "offset": (0.0, -0.20, 0.13), "radii": (0.10, 0.17, 0.045),
                 "bones": ("head",), "cover": "scute"}],
        hide=Hide()),
    # Maip macrothorax: giant megaraptoran. Only the deep chest and parts of the column are
    # known; the long light snout, the big arms and the huge claws of fingers I-II follow its
    # relatives. Integument unknown: scaly here, no wing vanes.
    "maip": animal(
        "biped", trunk={"length": 1.90, "hip_dorsal": 0.34, "rise": 0.10, "glenoid_back": 0.18},
        hind=leg(0.34, [(0.98, 26), (1.02, -34), (0.58, 16)], toe=0.42, ball_z=0.10, splay=0.0),
        fore=arm(0.38, 0.50, [(0.52, -42), (0.46, 72), (0.34, 84)]),
        neck=[(0.66, 54), (0.58, 30)],
        head={"length": 1.00, "pitch": -12, "depth": 0.33, "width": 0.20, "eye_radius": 0.036,
              "hinge_forward": 0.10, "jaw_short": 0.03, "chin": 0.30, "eye_forward": 0.24, "eye_up": 0.24,
              "snout_tip": 0.40},
        tail=[(0.95, 2), (0.95, 0), (0.92, -2), (0.88, -3), (0.80, -2), (0.70, -1)],
        girth={"hip": (0.40, 0.70, 0.50), "belly": (0.40, 0.42, 0.06), "chest": (0.42, 0.55, 0.52),
               "back": 0.28, "neck": (0.23, 0.165, 0.15), "tail": (0.38, 0.03), "tail_aspect": (1.20, 0.84),
               "thigh": (0.40, 0.19), "shin": (0.19, 0.105), "meta": (0.090, 0.078), "toe": 0.050,
               "arm": (0.16, 0.12, 0.090, 0.070)},
        features=["masses", "hand_claws", "teeth"], pattern="broken_bands", pupil="slit", toes=3, fingers=3,
        hand_claws={"sizes": (6.4, 5.2)},
        # Low paired lacrimal ridges ahead of the eyes (inferred from megaraptoran relatives):
        # short and tilted down with the snout so no front end stands up as a blade.
        masses=[{"at": "eye", "offset": (0.058, 0.10, -0.004), "radii": (0.034, 0.11, 0.026),
                 "axis": (0.0, -0.95, -0.30), "bones": ("head",), "mirror": True, "cover": "scute"}],
        hide=Hide()),
    # Giganotosaurus: giant carcharodontosaurid. A long, low skull with rugose nasals and a ridge
    # over each eye, small three-fingered arms (inferred from relatives) and massive hindlimbs.
    "giganotosaurus": animal(
        "biped", trunk={"length": 2.50, "hip_dorsal": 0.42, "rise": 0.12, "glenoid_back": 0.22},
        hind=leg(0.44, [(1.40, 24), (1.22, -32), (0.72, 16)], toe=0.55, ball_z=0.12, splay=0.0),
        fore=arm(0.44, 0.66, [(0.38, -40), (0.30, 60), (0.20, 78)]),
        neck=[(0.75, 40), (0.65, 16)],
        head={"length": 1.60, "pitch": -10, "depth": 0.72, "width": 0.44, "eye_radius": 0.052,
              "hinge_forward": 0.10, "jaw_short": 0.04, "chin": 0.30, "eye_forward": 0.26, "eye_up": 0.26,
              "snout_tip": 0.54},
        tail=[(1.15, -3), (1.15, 0), (1.10, 2), (1.02, 3), (0.92, 2), (0.80, 1)],
        girth={"hip": (0.55, 0.90, 0.72), "belly": (0.60, 0.70, 0.14), "chest": (0.56, 0.68, 0.74),
               "back": 0.40, "neck": (0.42, 0.34, 0.30), "tail": (0.52, 0.040), "tail_aspect": (1.22, 0.84),
               "thigh": (0.62, 0.28), "shin": (0.30, 0.17), "meta": (0.15, 0.13), "toe": 0.075,
               "arm": (0.11, 0.085, 0.062, 0.050)},
        features=["masses", "hand_claws", "teeth"], pattern="broken_bands", pupil="slit", toes=3, fingers=3,
        hand_claws={"sizes": (2.2, 2.0, 1.8)},
        # The deep skull's blended skin covers the eyeball: paint the eye on that skin.
        eye_surface=True,
        # The lacrimal ridge over each eye and the rugose nasal roof.
        # The ridge sits clear of the eyeball: its underside stays above the orbit.
        # Shorter and tilted down with the skull so its front end does not stand up as a spur.
        masses=[{"at": "eye", "offset": (0.11, 0.06, 0.12), "radii": (0.055, 0.18, 0.050),
                 "axis": (0.0, -0.98, -0.18), "bones": ("head",), "mirror": True, "cover": "scute"},
                {"at": "snout", "offset": (0.0, -0.58, 0.15), "radii": (0.11, 0.42, 0.060),
                 "bones": ("head",), "cover": "scute"}],
        hide=Hide(recessed_teeth=True)),
    # Ubirajara: a chicken-sized compsognathid from the Crato Formation with a mane of long
    # filaments down its back and two pairs of stiff ribbon-like structures at the shoulders.
    "ubirajara": animal(
        "biped", trunk={"length": 0.21, "hip_dorsal": 0.035, "rise": 0.012, "glenoid_back": 0.02},
        hind=leg(0.038, [(0.125, 28), (0.15, -38), (0.09, 16)], toe=0.045, ball_z=0.013, splay=0.0),
        fore=arm(0.036, 0.046, [(0.060, -50), (0.050, 64), (0.045, 80)]),
        neck=[(0.10, 50), (0.09, 30)],
        head={"length": 0.115, "pitch": -12, "depth": 0.045, "width": 0.036, "eye_radius": 0.0080,
              "hinge_forward": 0.14, "jaw_short": 0.05, "chin": 0.28, "eye_forward": 0.30, "eye_up": 0.24,
              "snout_tip": 0.30},
        tail=[(0.10, -3), (0.10, 0), (0.10, 2), (0.10, 3), (0.095, 2), (0.085, 1)],
        girth={"hip": (0.040, 0.072, 0.052), "belly": (0.042, 0.050, 0.012), "chest": (0.038, 0.048, 0.048),
               "back": 0.028, "neck": (0.026, 0.019, 0.017), "tail": (0.034, 0.004), "tail_aspect": (1.15, 0.82),
               "thigh": (0.042, 0.018), "shin": (0.019, 0.010), "meta": (0.0090, 0.0075), "toe": 0.0045,
               "arm": (0.012, 0.0090, 0.0070, 0.0055)},
        features=["masses", "teeth"], cover="feather", pattern="speckle", toes=3, fingers=3,
        # The dorsal mane (neck and back) and the two shoulder ribbons per side.
        masses=[{"at": "neck_base", "offset": (0.0, 0.05, 0.055), "radii": (0.010, 0.085, 0.030),
                 "bones": ("neck_01", "spine_02"), "axis": (0.0, -0.80, 0.60), "cover": "feather"},
                {"at": "mid", "offset": (0.0, 0.0, 0.050), "radii": (0.010, 0.13, 0.034),
                 "bones": ("spine_01", "spine_02", "pelvis"), "cover": "feather"},
                {"at": "shoulder", "offset": (0.034, -0.045, -0.010), "radii": (0.0095, 0.080, 0.0095),
                 "bones": ("spine_02",), "axis": (0.42, 0.80, 0.42), "mirror": True, "cover": "feather"},
                {"at": "shoulder", "offset": (0.036, -0.060, -0.040), "radii": (0.0095, 0.070, 0.0095),
                 "bones": ("spine_02",), "axis": (0.50, 0.84, 0.18), "mirror": True, "cover": "feather"}],
        hide=Hide()),
}
