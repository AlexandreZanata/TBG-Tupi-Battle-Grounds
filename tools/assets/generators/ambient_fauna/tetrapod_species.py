"""Anatomy tables for the small ground fauna (ENV12), in meters at the reference size.

Authoring space: +Z up, -Y forward (snout), +X the animal's left; the left
limbs are listed and mirrored. Landmarks describe the standing (frog:
sitting) rest pose. The reconstructions are artistic interpretations of
fossil proportions (see the fauna REPORT):

- Eomaia scansoria (Yixian Fm., ~125 Ma): mouse-sized early eutherian, about
  10 cm head and body with a tail as long, climbing feet, furred.
- Yabeinosaurus tenuis (Yixian Fm.): a basal squamate, long-bodied lizard
  with a long tail and sprawling limbs; total length about 30 cm.
- Callobatrachus sanyanensis (Yixian Fm.): an early crown frog with a
  snout-vent length near 95 mm, robust hind limbs, no tail.
- Gobekko cretacicus (Djadokhta Fm., Gobi, Late Cretaceous): one of the
  oldest known geckos, a small gekkotan with a broad, flat head, large eyes
  and a thick tail. Authored at a 0.30 m reference (the motion library of
  Yabeinosaurus is tuned there) and shipped smaller; the game size is
  slightly enlarged so the animal reads at play distance.
- Dicrostonyx torquatus (Pleistocene collared lemming, still living): a round,
  stocky arctic rodent with short legs, ears hidden in the fur, a stub tail
  and, in winter, enlarged forked claws on the third and fourth fingers.

Limb chains: `front` = shoulder joint, elbow, wrist, tip of the middle
finger; `hind` = hip joint, knee, ankle, (ball,) tip of the middle toe.
Masses are SDF primitives; `digits` are (spread degrees, length) fans
lofted from the middle of the hand or foot.
"""

EOMAIA = {
    "label": "Eomaia",
    "length_m": 0.20,
    "midline": {
        "hip": (0.0, 0.024, 0.026),
        "mid": (0.0, -0.002, 0.029),
        "shoulder": (0.0, -0.026, 0.026),
        "skull_base": (0.0, -0.040, 0.029),
        "snout_tip": (0.0, -0.067, 0.022),
    },
    "neck": True,
    "tail": [(0.0, 0.030, 0.025), (0.0, 0.055, 0.022), (0.0, 0.080, 0.018), (0.0, 0.105, 0.014),
             (0.0, 0.131, 0.010)],
    "front": [(0.008, -0.022, 0.021), (0.011, -0.013, 0.012), (0.010, -0.025, 0.0040), (0.011, -0.034, 0.0008)],
    "hind": [(0.009, 0.022, 0.022), (0.013, 0.008, 0.014), (0.011, 0.027, 0.0045), (0.012, 0.012, 0.0008)],
    "masses": {
        "torso": ((0.0, 0.0, 0.026), (0.0135, 0.030, 0.0125)),
        "chest": ((0.0, -0.020, 0.025), (0.0115, 0.014, 0.0115)),
        "hips": ((0.0, 0.020, 0.025), (0.0125, 0.014, 0.0120)),
        "neck": ((0.0, -0.028, 0.026), (0.0, -0.040, 0.029), 0.0095, 0.0085),
        "head": ((0.0, -0.045, 0.029), (0.0095, 0.0125, 0.0085)),
        "snout": ((0.0, -0.052, 0.026), 0.0062, 0.0016, (0.85, 1.0)),
        "ears": ((0.0065, -0.039, 0.0365), (0.0042, 0.0016, 0.0045)),
        "eyes": None,
        "tail_radius": (0.0040, 0.0030, 0.0024, 0.0018, 0.0011),
        "front": ((0.0042, 0.0030), (0.0026, 0.0017), (0.0019, 0.0016)),
        "hind": ((0.0060, 0.0040), (0.0032, 0.0018), (0.0020, 0.0017)),
    },
    "digits": {
        "front": {"spread": (-36.0, -16.0, 0.0, 16.0, 32.0), "length": (0.0042, 0.0055, 0.0060, 0.0055, 0.0045),
                  "radius": 0.0008},
        "hind": {"spread": (-34.0, -15.0, 0.0, 15.0, 30.0), "length": (0.0050, 0.0070, 0.0080, 0.0075, 0.0060),
                 "radius": 0.0008},
    },
    "voxel": 0.0006,
    "body_triangles": (1150, 470),
    "fps": 60,
}

YABEINOSAURUS = {
    "label": "Yabeinosaurus",
    "length_m": 0.30,
    "midline": {
        "hip": (0.0, 0.044, 0.020),
        "mid": (0.0, 0.002, 0.021),
        "shoulder": (0.0, -0.040, 0.021),
        "skull_base": (0.0, -0.058, 0.023),
        "snout_tip": (0.0, -0.090, 0.017),
    },
    "neck": True,
    "tail": [(0.0, 0.050, 0.019), (0.0, 0.077, 0.0175), (0.0, 0.105, 0.015), (0.0, 0.134, 0.012),
             (0.0, 0.163, 0.009), (0.0, 0.191, 0.0065), (0.0, 0.218, 0.004)],
    "front": [(0.009, -0.036, 0.017), (0.023, -0.031, 0.0145), (0.025, -0.041, 0.003), (0.029, -0.053, 0.0008)],
    "hind": [(0.010, 0.041, 0.017), (0.031, 0.035, 0.015), (0.033, 0.043, 0.003), (0.040, 0.024, 0.0008)],
    "masses": {
        "torso": ((0.0, 0.002, 0.0195), (0.0155, 0.046, 0.0105)),
        "chest": ((0.0, -0.030, 0.0195), (0.0125, 0.016, 0.0095)),
        "hips": ((0.0, 0.036, 0.019), (0.0115, 0.014, 0.0090)),
        "neck": ((0.0, -0.040, 0.020), (0.0, -0.058, 0.023), 0.0095, 0.0085),
        "head": ((0.0, -0.066, 0.0225), (0.0092, 0.0145, 0.0072)),
        "snout": ((0.0, -0.074, 0.0215), 0.0068, 0.0022, (0.62, 1.0)),
        "ears": None,
        "eyes": None,
        "tail_radius": (0.0078, 0.0064, 0.0052, 0.0041, 0.0030, 0.0020, 0.0010),
        "front": ((0.0036, 0.0028), (0.0026, 0.0018), (0.0020, 0.0018)),
        "hind": ((0.0048, 0.0032), (0.0030, 0.0021), (0.0022, 0.0019)),
    },
    "digits": {
        "front": {"spread": (-40.0, -20.0, 0.0, 18.0, 36.0), "length": (0.0055, 0.0070, 0.0080, 0.0075, 0.0050),
                  "radius": 0.0007},
        "hind": {"spread": (-42.0, -24.0, -6.0, 10.0, 34.0), "length": (0.0050, 0.0075, 0.0095, 0.0115, 0.0065),
                 "radius": 0.0007},
    },
    "voxel": 0.0007,
    "body_triangles": (1100, 450),
    "fps": 60,
}

CALLOBATRACHUS = {
    "label": "Callobatrachus",
    "length_m": 0.095,  # snout-vent length
    "midline": {
        "hip": (0.0, 0.034, 0.017),
        "mid": (0.0, 0.006, 0.026),
        "shoulder": (0.0, -0.018, 0.029),
        "skull_base": (0.0, -0.026, 0.031),
        "snout_tip": (0.0, -0.058, 0.0215),
    },
    "neck": False,
    "tail": [],
    "front": [(0.011, -0.017, 0.022), (0.016, -0.012, 0.010), (0.015, -0.026, 0.0025), (0.019, -0.037, 0.0006)],
    "hind": [(0.010, 0.032, 0.016), (0.0276, 0.0064, 0.0096), (0.0191, 0.0390, 0.0056), (0.0245, 0.0219, 0.0020),
             (0.0325, -0.0090, 0.0006)],
    "masses": {
        "torso": ((0.0, 0.006, 0.0215), (0.0235, 0.029, 0.0120)),
        "chest": ((0.0, -0.014, 0.025), (0.0205, 0.014, 0.0108)),
        "hips": ((0.0, 0.029, 0.019), (0.0140, 0.012, 0.0092)),
        "neck": None,
        "head": ((0.0, -0.032, 0.0265), (0.0210, 0.017, 0.0095)),
        "snout": ((0.0, -0.040, 0.0250), 0.0120, 0.0060, (0.55, 1.40)),
        "ears": None,
        "eyes": ((0.0115, -0.035, 0.0335), (0.0045, 0.0048, 0.0042)),
        "tail_radius": (),
        "front": ((0.0030, 0.0026), (0.0029, 0.0020), (0.0018, 0.0016)),
        "hind": ((0.0078, 0.0052), (0.0054, 0.0030), (0.0026, 0.0022), (0.0020, 0.0017)),
    },
    "digits": {
        "front": {"spread": (-30.0, -8.0, 12.0, 34.0), "length": (0.0060, 0.0080, 0.0075, 0.0055), "radius": 0.0007},
        "hind": {"spread": (-22.0, -10.0, 0.0, 10.0, 24.0), "length": (0.010, 0.014, 0.019, 0.015, 0.010),
                 "radius": 0.0008},
    },
    "voxel": 0.00045,
    "body_triangles": (1100, 450),
    "fps": 60,
}

GOBEKKO = {
    "label": "Gobekko",
    "length_m": 0.30,
    "midline": {
        "hip": (0.0, 0.034, 0.020),
        "mid": (0.0, -0.002, 0.0215),
        "shoulder": (0.0, -0.040, 0.0215),
        "skull_base": (0.0, -0.054, 0.024),
        "snout_tip": (0.0, -0.096, 0.0165),
    },
    "neck": True,
    "tail": [(0.0, 0.040, 0.019), (0.0, 0.066, 0.0172), (0.0, 0.093, 0.015), (0.0, 0.120, 0.0124),
             (0.0, 0.146, 0.0096), (0.0, 0.171, 0.0068), (0.0, 0.195, 0.0042)],
    "front": [(0.010, -0.036, 0.0175), (0.024, -0.031, 0.015), (0.026, -0.041, 0.003), (0.030, -0.052, 0.0008)],
    "hind": [(0.011, 0.030, 0.017), (0.032, 0.025, 0.0155), (0.034, 0.034, 0.003), (0.041, 0.016, 0.0008)],
    "masses": {
        "torso": ((0.0, -0.003, 0.0195), (0.0170, 0.040, 0.0100)),
        "chest": ((0.0, -0.028, 0.0195), (0.0138, 0.016, 0.0095)),
        "hips": ((0.0, 0.028, 0.019), (0.0128, 0.013, 0.0090)),
        "neck": ((0.0, -0.040, 0.021), (0.0, -0.054, 0.0235), 0.0110, 0.0105),
        "head": ((0.0, -0.066, 0.0235), (0.0140, 0.0180, 0.0088)),
        "snout": ((0.0, -0.078, 0.0215), 0.0100, 0.0030, (0.55, 1.05)),
        "ears": None,
        "eyes": ((0.0108, -0.0705, 0.0282), (0.0050, 0.0058, 0.0046)),
        "tail_radius": (0.0092, 0.0084, 0.0070, 0.0055, 0.0040, 0.0026, 0.0012),
        "front": ((0.0040, 0.0031), (0.0030, 0.0021), (0.0023, 0.0021)),
        "hind": ((0.0054, 0.0037), (0.0035, 0.0024), (0.0025, 0.0022)),
    },
    "digits": {
        "front": {"spread": (-52.0, -26.0, 0.0, 24.0, 48.0), "length": (0.0050, 0.0068, 0.0076, 0.0072, 0.0056),
                  "radius": 0.0009},
        "hind": {"spread": (-50.0, -26.0, -6.0, 16.0, 40.0), "length": (0.0052, 0.0074, 0.0090, 0.0098, 0.0068),
                 "radius": 0.0009},
    },
    "voxel": 0.0007,
    "body_triangles": (1150, 460),
    "fps": 60,
}

DICROSTONYX = {
    "label": "Dicrostonyx",
    "length_m": 0.20,
    "midline": {
        "hip": (0.0, 0.030, 0.033),
        "mid": (0.0, -0.002, 0.040),
        "shoulder": (0.0, -0.034, 0.036),
        "skull_base": (0.0, -0.048, 0.038),
        "snout_tip": (0.0, -0.082, 0.029),
    },
    "neck": True,
    "tail": [(0.0, 0.050, 0.032), (0.0, 0.072, 0.028)],
    "front": [(0.014, -0.030, 0.026), (0.018, -0.024, 0.014), (0.017, -0.034, 0.0050), (0.018, -0.045, 0.0008)],
    "hind": [(0.017, 0.024, 0.026), (0.021, 0.010, 0.016), (0.019, 0.032, 0.0058), (0.020, 0.014, 0.0008)],
    "masses": {
        "torso": ((0.0, -0.002, 0.036), (0.0275, 0.050, 0.0255)),
        "chest": ((0.0, -0.028, 0.034), (0.0230, 0.020, 0.0215)),
        "hips": ((0.0, 0.026, 0.034), (0.0260, 0.022, 0.0240)),
        "neck": ((0.0, -0.034, 0.036), (0.0, -0.048, 0.038), 0.0200, 0.0180),
        "head": ((0.0, -0.057, 0.037), (0.0180, 0.0200, 0.0160)),
        "snout": ((0.0, -0.068, 0.032), 0.0110, 0.0042, (0.85, 1.0)),
        "ears": ((0.0120, -0.048, 0.0505), (0.0042, 0.0018, 0.0036)),
        "eyes": None,
        "tail_radius": (0.0055, 0.0035),
        "front": ((0.0062, 0.0046), (0.0040, 0.0028), (0.0028, 0.0024)),
        "hind": ((0.0088, 0.0062), (0.0048, 0.0032), (0.0032, 0.0026)),
    },
    "digits": {
        # Winter coat: the third and fourth front claws grow long and forked for digging in snow.
        "front": {"spread": (-30.0, -10.0, 8.0, 26.0), "length": (0.0045, 0.0062, 0.0066, 0.0052), "radius": 0.0010},
        "hind": {"spread": (-28.0, -12.0, 0.0, 12.0, 26.0), "length": (0.0045, 0.0066, 0.0076, 0.0070, 0.0052),
                 "radius": 0.0010},
    },
    "voxel": 0.0006,
    "body_triangles": (1300, 520),
    "fps": 60,
}

SPECIES = {"eomaia": EOMAIA, "yabeinosaurus": YABEINOSAURUS, "callobatrachus": CALLOBATRACHUS,
           "gobekko": GOBEKKO, "dicrostonyx": DICROSTONYX}
