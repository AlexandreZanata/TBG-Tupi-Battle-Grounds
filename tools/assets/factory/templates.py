"""Declared templates: what each generator accepts and what its export must contain (ART-013).

A recipe can only select a template named here. Parameters are plain numbers
checked against the listed range, so a recipe never carries code or paths.
"""

from generators.theropod_family import CLIPS, FAMILY, LOOPS, PARENTS, PILOT_TEMPLATE, WALK_SPEED_MM_PER_S

# Parameter specs are (minimum, maximum, default) in the unit named by the key.
TEMPLATES = {
    "probe_orientation_v1": {
        "type": "fixture",
        "rig": None,
        "sections": {},
        "bones": [],
        "animations": {},
        "loops": [],
        "sockets": {},
        # glTF-space positions in meters: distinct lengths expose axis swaps,
        # signs expose mirroring (ART-011-I05).
        "markers": {
            "probe_origin": [0.0, 0.0, 0.0],
            "probe_front": [0.0, 0.0, 1.0],
            "probe_up": [0.0, 2.0, 0.0],
            "probe_left": [0.5, 0.0, 0.0],
        },
        "aabb": [[-0.1, -0.1, -0.1], [0.5, 2.0, 1.0]],
    },
    "probe_rig_v1": {
        "type": "fixture",
        "rig": "probe_rig_v1",
        "sections": {"dimensions": {"segment_length_m": (0.2, 1.0, 0.5)}},
        "bones": ["root", "seg_01", "seg_02", "seg_03"],
        "animations": {"idle": "Idle", "wave": "Wave"},
        "loops": ["Idle", "Wave"],
        "sockets": {"tip": "seg_03"},
        "markers": {},
        "aabb": None,
    },
    "theropod_light_v1": {
        "type": "creature",
        "rig": None,
        "topology_sha256": "ac68777bc5925b7d1528a11e421fac750a6d43bb3ab5e242e6bd77bc32630367",
        "sections": {
            "anatomy": {
                "height_m": (0.8, 2.6, 1.8),
                "body_width_scale": (0.75, 1.35, 1.0),
                "head_scale": (0.75, 1.35, 1.0),
                "neck_length_scale": (0.75, 1.35, 1.0),
                "tail_length_scale": (0.75, 1.35, 1.0),
                "leg_length_scale": (0.75, 1.35, 1.0),
            },
            "appearance": {"red": (0.0, 1.0, 0.45), "green": (0.0, 1.0, 0.50), "blue": (0.0, 1.0, 0.28)},
        },
        "bones": [],
        "animations": {},
        "loops": [],
        "sockets": {},
        "markers": {},
        "aabb": None,
    },
    # Stand-in art for gameplay definitions until their families exist (ART-012).
    "blockout_biped_v1": {
        "type": "creature",
        "rig": None,
        "sections": {
            "shape": {"scale": (0.4, 2.0, 1.0), "rider": (0.0, 1.0, 0.0)},
            "color": {"red": (0.0, 1.0, 0.5), "green": (0.0, 1.0, 0.5), "blue": (0.0, 1.0, 0.5)},
        },
        "bones": [],
        "animations": {},
        "loops": [],
        "sockets": {},
        "markers": {},
        "aabb": None,
    },
}


TEMPLATES[PILOT_TEMPLATE] = {
    **TEMPLATES[FAMILY],
    "rig": FAMILY,
    "bones": list(PARENTS),
    "animations": CLIPS,
    "loops": LOOPS,
    "locomotion_mm_per_s": {"walk": WALK_SPEED_MM_PER_S},
}


def expectation(template_name):
    """The structural contract the validator enforces on this template's export."""
    template = TEMPLATES[template_name]
    return {
        "bones": list(template["bones"]),
        "clips": sorted(template["animations"].values()),
        "loops": list(template["loops"]),
        "sockets": {f"socket_{key}": bone for key, bone in template["sockets"].items()},
        "markers": dict(template["markers"]),
        "aabb": template["aabb"],
    }
