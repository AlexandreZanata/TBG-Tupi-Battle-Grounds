"""Declared templates: what each generator accepts and what its export must contain (ART-013).

A recipe can only select a template named here. Parameters are plain numbers
checked against the listed range, so a recipe never carries code or paths.
"""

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
