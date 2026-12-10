"""Creature Lab non-dinosaur reptile specs: a giant caiman, a giant side-necked turtle and a pterosaur."""

from ..hide import Hide
from .base import animal, leg

SPECIES = {
    # Purussaurus: giant caimanine. A short, very broad, blunt snout on a huge skull, a low
    # heavy body carried on short limbs and a deep swimming tail. Length is contested (see docs).
    "purussaurus": animal(
        "quadruped", trunk={"length": 2.50, "hip_dorsal": 0.26, "shoulder_dorsal": 0.24, "glenoid_back": 0.20},
        hind=leg(0.56, [(0.55, 38), (0.48, -48), (0.20, 44)], toe=0.30, ball_z=0.07, toe_z=0.035, splay=0.02),
        fore=leg(0.52, [(0.42, -36), (0.36, 16), (0.14, 36)], toe=0.24, ball_z=0.07, toe_z=0.035, splay=0.02),
        neck=[(0.50, 6), (0.45, 2)],
        head={"length": 1.40, "pitch": -4, "depth": 0.46, "width": 0.78, "eye_radius": 0.050,
              "hinge_forward": 0.06, "jaw_short": 0.02, "chin": 0.30, "eye_forward": 0.22, "eye_up": 0.36,
              "snout_tip": 0.78},
        tail=[(0.85, 10), (0.85, 14), (0.82, 14), (0.78, 10), (0.70, 5), (0.62, 2)],
        girth={"hip": (0.52, 0.75, 0.48), "belly": (0.66, 0.55, 0.10), "chest": (0.54, 0.62, 0.48),
               "back": 0.36, "neck": (0.42, 0.38, 0.34), "tail": (0.42, 0.030), "tail_aspect": (1.45, 0.70),
               "thigh": (0.26, 0.17), "shin": (0.16, 0.12), "meta": (0.11, 0.09), "toe": 0.050,
               "arm": (0.22, 0.15, 0.11, 0.09)},
        features=["osteoderms", "teeth"], pattern="broken_bands", pupil="slit", toes=4, fingers=4,
        osteoderms={"rows": [(0.22, 0.085, 0.035), (0.55, 0.075, 0.030), (0.85, 0.060, 0.022)],
                    "spacing": 0.24, "tail_share": 0.9},
        feet={"splay": 1.2, "claws": 0.8},
        hide=Hide()),
    # Stupendemys: the largest side-necked turtle. A low-arched carapace longer than wide whose
    # deep front notch is flanked by forward-facing horns on the shell itself, a broad
    # triangular head and paddle limbs sprawled out of the shell.
    "stupendemys": animal(
        "chelonian", trunk={"length": 1.70, "hip_dorsal": 0.28, "shoulder_dorsal": 0.28, "glenoid_back": 0.14},
        hind=leg(0.52, [(0.34, 15), (0.20, -5), (0.125, 40)], toe=0.17, ball_z=0.055, toe_z=0.04, splay=0.0,
                 abduct=(68, 8, 0), toe_splay=0.06),
        fore=leg(0.52, [(0.34, -20), (0.20, 10), (0.125, 40)], toe=0.17, ball_z=0.055, toe_z=0.04, splay=0.0,
                 abduct=(68, 8, 0), toe_splay=0.06),
        neck=[(0.40, 10), (0.36, 2)],
        head={"length": 0.46, "pitch": -6, "depth": 0.22, "width": 0.34, "eye_radius": 0.030,
              "hinge_forward": 0.24, "jaw_short": 0.08, "chin": 0.34, "eye_forward": 0.40, "eye_up": 0.20,
              "snout_tip": 0.30},
        tail=[(0.30, 8), (0.26, 14)],
        girth={"hip": (0.58, 0.48, 0.29), "belly": (0.67, 0.29, 0.0), "chest": (0.58, 0.48, 0.29),
               "back": 0.24, "neck": (0.19, 0.165, 0.145), "tail": (0.14, 0.030), "tail_aspect": (1.0, 1.0),
               "thigh": (0.165, 0.125), "shin": (0.125, 0.105), "meta": (0.105, 0.095), "toe": 0.048,
               "arm": (0.155, 0.125, 0.105, 0.095)},
        features=["shell", "masses", "shell_horns"], cover="scale", pattern="plain", toes=4, fingers=4,
        shell={"length": 2.40, "width": 1.90, "height": 0.62, "plastron": 0.14},
        shell_horns={"length": 0.52, "spread": 0.21},
        # Two forward lobes on the front rim leave a notch between them where the neck leaves the shell.
        masses=[{"at": "mid", "offset": (0.40, 1.12, -0.03), "radii": (0.26, 0.30, 0.10),
                 "bones": ("spine_01", "spine_02"), "mirror": True, "cover": "shell", "k": 0.03}],
        hide=Hide()),
    # Tupandactylus imperator: tapejarid pterosaur standing on all fours. The skull carries a
    # soft-tissue sail between a front spine and a rear prong; forelimbs outreach the hindlimbs,
    # the wing finger folds up past the elbow and the tail is a stub.
    "tupandactylus": animal(
        "quadruped", trunk={"length": 0.30, "hip_dorsal": 0.05, "shoulder_dorsal": 0.07, "glenoid_back": 0.03},
        hind=leg(0.070, [(0.18, 22), (0.27, -30), (0.07, 20)], toe=0.07, ball_z=0.02, toe_z=0.012, splay=0.003),
        fore=leg(0.085, [(0.17, -30), (0.27, 12), (0.22, 4)], toe=0.05, ball_z=0.02, toe_z=0.012, splay=0.003),
        neck=[(0.17, 66), (0.16, 46)],
        head={"length": 0.46, "pitch": -32, "depth": 0.125, "width": 0.115, "eye_radius": 0.021,
              "hinge_forward": 0.10, "jaw_short": 0.06, "chin": 0.30, "eye_forward": 0.24, "eye_up": 0.04,
              "snout_tip": 0.20},
        tail=[(0.04, -10), (0.04, -20)],
        girth={"hip": (0.070, 0.10, 0.080), "belly": (0.075, 0.095, 0.010), "chest": (0.090, 0.11, 0.115),
               "back": 0.058, "neck": (0.044, 0.030, 0.027), "tail": (0.028, 0.008), "tail_aspect": (1.0, 1.0),
               "thigh": (0.048, 0.026), "shin": (0.026, 0.014), "meta": (0.013, 0.011), "toe": 0.008,
               "arm": (0.034, 0.026, 0.019, 0.015)},
        features=["beak", "sail_crest", "beak_keel", "wing_fingers"], pattern="plain", toes=4, fingers=3,
        # The lower collapse target keeps the pinching hip edge out of the Death pose.
        lod2_triangles=1020,
        wings={"finger": 0.80, "rise": 56.0, "spar": 0.015, "chord": 0.060, "out": 0.05},
        # Cranial spars bound the reconstructed soft-tissue profile.
        crest={"height": 0.60, "front": 0.62, "rear": 0.02, "thick": 0.044,
               "root_inset": 0.013, "root_blend": 0.019,
               "outline": ((80.0, 0.92), (69.0, 0.968), (55.0, 0.993),
                           (40.0, 1.0), (28.0, 0.984), (14.0, 0.95))},
        keel={"size": 0.50},
        feet={"splay": 0.8, "claws": 0.8},
        hide=Hide(coat="fur", strand_mm=5.0, fur_contrast=0.8,
                  crest=((0.90, 0.84, 0.66), (0.78, 0.26, 0.12), (0.40, 0.25, 0.15)),
                  membrane=(0.30, 0.22, 0.17))),
}
