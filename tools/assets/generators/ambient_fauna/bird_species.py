"""Anatomy and plumage tables for the three ambient birds (ENV11), in meters at the reference size.

Authoring space: +Z up, -Y forward (beak), +X the animal's left; the left
side is listed and mirrored. Landmarks describe a standing bird with wings
held fully spread (the rest pose); clips fold them. The reconstructions are
artistic interpretations of fossil proportions (see the fauna REPORT):

- Confuciusornis sanctus (Yixian Fm., ~125 Ma): toothless pointed beak, large
  claw on wing digit I and a small one on digit III, long primaries, short
  pygostyle tail with a pair of long ribbon rectrices, perching feet.
- Ichthyornis dispar (Niobrara Fm., ~87 Ma): tern-like seabird, large head
  with long toothed jaws and a small beak tip, long narrow pointed wings,
  short legs, fan tail.
- Eoenantiornis buhleri (Yixian Fm., ~125 Ma): starling-sized enantiornithine,
  short toothed snout, rounded wings with two small wing claws, short tail.
"""

CONFUCIUSORNIS = {
    "label": "Confuciusornis",
    "wingspan_m": 0.70,
    "midline": {
        "hip": (0.0, 0.026, 0.092),
        "chest": (0.0, -0.028, 0.104),
        "shoulder": (0.0, -0.060, 0.118),
        "neck_mid": (0.0, -0.074, 0.140),
        "skull_base": (0.0, -0.082, 0.161),
        "beak_tip": (0.0, -0.142, 0.151),
        "tail_mid": (0.0, 0.062, 0.096),
        "tail_tip": (0.0, 0.088, 0.098),
    },
    "leg": {
        "hip_joint": (0.016, 0.022, 0.086),
        "knee": (0.022, -0.016, 0.064),
        "ankle": (0.019, 0.022, 0.032),
        "ball": (0.016, 0.004, 0.006),
        "toe_tip": (0.017, -0.034, 0.003),
        "hallux_tip": (0.014, 0.026, 0.003),
    },
    "wing": {
        "shoulder_joint": (0.017, -0.052, 0.118),
        "elbow": (0.082, -0.046, 0.120),
        "wrist": (0.145, -0.056, 0.122),
        "hand_tip": (0.203, -0.048, 0.122),
    },
    "masses": {
        "torso": ((0.0, -0.004, 0.100), (0.031, 0.056, 0.030)),
        "breast": ((0.0, -0.036, 0.098), (0.028, 0.032, 0.030)),
        "rump": ((0.0, 0.044, 0.094), (0.020, 0.026, 0.019)),
        "neck": (0.016, 0.011),
        "head": ((0.0, -0.092, 0.164), (0.0158, 0.0195, 0.0160)),
        "beak": (0.0088, 0.0012, 0.95, 0.68),  # base radius, tip radius, up and across aspect
        "beak_base": (0.0, -0.106, 0.158),
        "crest": ((0.0, -0.088, 0.175), (0.0, -0.068, 0.181), 0.0050, 0.0018),
        "thigh": ((0.020, -0.004, 0.072), (0.012, 0.020, 0.019)),
        "drumstick": (0.0070, 0.0042),
        "shoulder_mass": ((0.019, -0.050, 0.116), (0.012, 0.014, 0.010)),
    },
    "arm_radius": (0.0060, 0.0042, 0.0030, 0.0018),
    "leg_radius": {"tarsus": (0.0030, 0.0022), "toe": 0.0016, "shin": (0.0042, 0.0030)},
    "primaries": {
        "count": 9,
        "angle_deg": (68.0, 11.0),
        "length": (0.100, 0.118, 0.132, 0.146, 0.156, 0.162, 0.164, 0.158, 0.146),
        "width": (0.020, 0.0165),
    },
    "secondaries": {"count": 10, "angle_deg": (104.0, 86.0), "length": (0.080, 0.094), "width": 0.0175},
    "coverts": {"depth": (0.052, 0.042, 0.036), "lead": 0.006},
    "tail": {"count": 6, "length": 0.058, "width": 0.0125, "spread_deg": 34.0},
    "streamers": {"length": 0.225, "width": (0.0085, 0.0105, 0.0130), "droop": 0.035},
    "wing_claws": [  # (bone fraction along the hand, length, base radius, outward angle)
        {"at": 0.06, "length": 0.0115, "radius": 0.0022, "curl": 0.55},
        {"at": 0.52, "length": 0.0060, "radius": 0.0011, "curl": 0.45},
    ],
    "teeth": False,
    "flap_hz": 4.0,
    "flap_amplitude_deg": (58.0, -40.0),
    "glide_dihedral_deg": 4.0,
    "cruise_speed_m_s": 7.0,
    "fps": 60,
    "lift_step": 0.00045,
    "slab_thickness": 0.0007,
    "body_voxel": 0.0014,
    "body_triangles": (1000, 290),
}

ICHTHYORNIS = {
    "label": "Ichthyornis",
    "wingspan_m": 0.60,
    "midline": {
        "hip": (0.0, 0.022, 0.066),
        "chest": (0.0, -0.026, 0.074),
        "shoulder": (0.0, -0.056, 0.086),
        "neck_mid": (0.0, -0.072, 0.108),
        "skull_base": (0.0, -0.078, 0.128),
        "beak_tip": (0.0, -0.152, 0.116),
        "tail_mid": (0.0, 0.054, 0.070),
        "tail_tip": (0.0, 0.078, 0.072),
    },
    "leg": {
        "hip_joint": (0.015, 0.018, 0.060),
        "knee": (0.020, -0.012, 0.045),
        "ankle": (0.018, 0.016, 0.022),
        "ball": (0.016, 0.002, 0.005),
        "toe_tip": (0.018, -0.030, 0.003),
        "hallux_tip": (0.013, 0.014, 0.004),
    },
    "wing": {
        "shoulder_joint": (0.016, -0.050, 0.086),
        "elbow": (0.078, -0.044, 0.088),
        "wrist": (0.142, -0.054, 0.090),
        "hand_tip": (0.192, -0.046, 0.090),
    },
    "masses": {
        "torso": ((0.0, -0.004, 0.072), (0.028, 0.052, 0.027)),
        "breast": ((0.0, -0.034, 0.070), (0.027, 0.032, 0.029)),
        "rump": ((0.0, 0.040, 0.068), (0.018, 0.024, 0.017)),
        "neck": (0.015, 0.0115),
        "head": ((0.0, -0.088, 0.131), (0.0150, 0.0210, 0.0150)),
        "beak": (0.0072, 0.0012, 1.05, 0.62),
        "beak_base": (0.0, -0.104, 0.125),
        "crest": None,
        "thigh": ((0.019, -0.002, 0.050), (0.011, 0.018, 0.016)),
        "drumstick": (0.0060, 0.0036),
        "shoulder_mass": ((0.018, -0.048, 0.084), (0.011, 0.013, 0.009)),
    },
    "arm_radius": (0.0056, 0.0040, 0.0028, 0.0016),
    "leg_radius": {"tarsus": (0.0026, 0.0020), "toe": 0.0014, "shin": (0.0036, 0.0026)},
    "primaries": {
        "count": 10,
        "angle_deg": (58.0, 6.0),
        "length": (0.072, 0.082, 0.092, 0.102, 0.112, 0.120, 0.127, 0.132, 0.134, 0.130),
        "width": (0.0150, 0.0118),
    },
    "secondaries": {"count": 11, "angle_deg": (100.0, 84.0), "length": (0.050, 0.058), "width": 0.0135},
    "coverts": {"depth": (0.040, 0.030, 0.026), "lead": 0.005},
    "tail": {"count": 10, "length": 0.064, "width": 0.0120, "spread_deg": 58.0},
    "streamers": None,
    "wing_claws": [],
    "teeth": True,
    "flap_hz": 5.0,
    "flap_amplitude_deg": (50.0, -34.0),
    "glide_dihedral_deg": 2.0,
    "cruise_speed_m_s": 8.5,
    "fps": 60,
    "lift_step": 0.00040,
    "slab_thickness": 0.0006,
    "body_voxel": 0.0012,
    "body_triangles": (1000, 290),
}

EOENANTIORNIS = {
    "label": "Eoenantiornis",
    "wingspan_m": 0.28,
    "midline": {
        "hip": (0.0, 0.010, 0.040),
        "chest": (0.0, -0.012, 0.045),
        "shoulder": (0.0, -0.026, 0.052),
        "neck_mid": (0.0, -0.033, 0.062),
        "skull_base": (0.0, -0.036, 0.071),
        "beak_tip": (0.0, -0.064, 0.067),
        "tail_mid": (0.0, 0.026, 0.042),
        "tail_tip": (0.0, 0.038, 0.043),
    },
    "leg": {
        "hip_joint": (0.0075, 0.009, 0.037),
        "knee": (0.0100, -0.007, 0.027),
        "ankle": (0.0090, 0.008, 0.014),
        "ball": (0.0080, 0.000, 0.0028),
        "toe_tip": (0.0085, -0.015, 0.0016),
        "hallux_tip": (0.0070, 0.010, 0.0018),
    },
    "wing": {
        "shoulder_joint": (0.0080, -0.022, 0.052),
        "elbow": (0.0350, -0.020, 0.053),
        "wrist": (0.0620, -0.025, 0.054),
        "hand_tip": (0.0830, -0.021, 0.054),
    },
    "masses": {
        "torso": ((0.0, -0.002, 0.045), (0.0140, 0.0245, 0.0140)),
        "breast": ((0.0, -0.016, 0.044), (0.0135, 0.0150, 0.0145)),
        "rump": ((0.0, 0.018, 0.042), (0.0095, 0.0115, 0.0090)),
        "neck": (0.0078, 0.0062),
        "head": ((0.0, -0.040, 0.073), (0.0082, 0.0098, 0.0082)),
        "beak": (0.0042, 0.0007, 1.0, 0.72),
        "beak_base": (0.0, -0.048, 0.070),
        "crest": None,
        "thigh": ((0.0095, -0.001, 0.031), (0.0058, 0.0090, 0.0085)),
        "drumstick": (0.0030, 0.0019),
        "shoulder_mass": ((0.0088, -0.022, 0.051), (0.0060, 0.0070, 0.0050)),
    },
    "arm_radius": (0.0030, 0.0021, 0.0015, 0.0009),
    "leg_radius": {"tarsus": (0.0013, 0.0010), "toe": 0.00075, "shin": (0.0019, 0.0014)},
    "primaries": {
        "count": 9,
        "angle_deg": (72.0, 16.0),
        "length": (0.046, 0.050, 0.054, 0.058, 0.061, 0.062, 0.061, 0.057, 0.050),
        "width": (0.0098, 0.0082),
    },
    "secondaries": {"count": 9, "angle_deg": (104.0, 88.0), "length": (0.038, 0.044), "width": 0.0088},
    "coverts": {"depth": (0.026, 0.020, 0.016), "lead": 0.0028},
    "tail": {"count": 6, "length": 0.036, "width": 0.0075, "spread_deg": 30.0},
    "streamers": None,
    "wing_claws": [
        {"at": 0.05, "length": 0.0030, "radius": 0.0007, "curl": 0.5},
        {"at": 0.38, "length": 0.0024, "radius": 0.0006, "curl": 0.45},
    ],
    "teeth": True,
    "flap_hz": 12.0,
    "flap_amplitude_deg": (62.0, -44.0),
    "glide_dihedral_deg": 6.0,
    "cruise_speed_m_s": 5.0,
    "fps": 120,
    "lift_step": 0.00022,
    "slab_thickness": 0.00032,
    "body_voxel": 0.00062,
    "body_triangles": (900, 270),
}

SPECIES = {"confuciusornis": CONFUCIUSORNIS, "ichthyornis": ICHTHYORNIS, "eoenantiornis": EOENANTIORNIS}
