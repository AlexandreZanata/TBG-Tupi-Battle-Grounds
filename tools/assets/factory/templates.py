"""Declared templates: what each generator accepts and what its export must contain (ART-013).

A recipe can only select a template named here. Parameters are plain numbers
checked against the listed range, so a recipe never carries code or paths.
"""

from generators.theropod_family import (CLIPS, FAMILY, LOOPS, PARENTS, PILOT_TEMPLATE, REALISM_TEMPLATE, RUN_SPEED_MM_PER_S, SR_CLIPS,
                                        SR_LOOPS, SR_TEMPLATE, WALK_SPEED_MM_PER_S)
from generators import (ankylosaurus_family, capybara_family, carnotaurus_family, humanoid_family,
                        irritator_family, megatherium_family, sauropod_colossal_family,
                        terror_bird_family, theropod_colossal_family, toxodon_family)
from generators import ambient_fauna_family, frontier_fauna_family, identity_family, lightgear_spec, paleo_family
from generators.creature_lab import family as creature_lab_family
from generators import parasaurolophus_family, prehistoric_flora_family, triceratops_family
from generators import frontier_geology_family
from generators.identity.wear import catalog as wear_catalog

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


def _rgb(prefix, red, green, blue):
    return {f"{prefix}_r": (0.0, 1.0, red), f"{prefix}_g": (0.0, 1.0, green), f"{prefix}_b": (0.0, 1.0, blue)}


# Stylized Realism pilot: sculpted, baked and versioned beside v1 (ADR-0022).
# Anatomy ranges are narrower than v1 because the masses are tuned around 1.0.
TEMPLATES[SR_TEMPLATE] = {
    "type": "creature",
    "rig": FAMILY,
    "sections": {
        "anatomy": {
            "height_m": (1.2, 2.4, 1.8),
            "body_width_scale": (0.85, 1.15, 1.0),
            "head_scale": (0.85, 1.15, 1.0),
            "neck_length_scale": (0.85, 1.15, 1.0),
            "tail_length_scale": (0.85, 1.15, 1.0),
            "leg_length_scale": (0.9, 1.1, 1.0),
        },
        "appearance": {
            # Display (sRGB) colors.
            **_rgb("dorsal", 0.26, 0.33, 0.17),
            **_rgb("flank", 0.42, 0.48, 0.27),
            **_rgb("belly", 0.78, 0.74, 0.58),
            **_rgb("pattern", 0.15, 0.19, 0.10),
            **_rgb("accent", 0.62, 0.45, 0.22),
            **_rgb("eye", 0.86, 0.64, 0.16),
            **_rgb("claw", 0.42, 0.37, 0.30),
            "pattern_style": (0.0, 2.0, 0.0),
            "pattern_strength": (0.0, 1.0, 0.6),
            "accent_strength": (0.0, 1.0, 0.0),
            "scale_size_mm": (5.0, 16.0, 9.0),
            "scale_relief": (0.1, 1.5, 0.6),
            "muscle_definition": (0.0, 1.0, 0.5),
        },
    },
    "bones": list(PARENTS),
    "animations": SR_CLIPS,
    "loops": SR_LOOPS,
    "locomotion_mm_per_s": {"walk": WALK_SPEED_MM_PER_S, "run": RUN_SPEED_MM_PER_S},
    # AF07: the saddle and the rider's seat on the back (ART-007).
    "sockets": {"rider": "spine_01", "saddle": "spine_01"},
    "markers": {},
    "aabb": None,
}

# Canonical anatomical study at the original 1.8 m scale. Variants share its
# topology, articulation and saddle fit and supply their own baked palettes.
TEMPLATES[REALISM_TEMPLATE] = {
    **TEMPLATES[SR_TEMPLATE],
    "sections": {
        **TEMPLATES[SR_TEMPLATE]["sections"],
        "anatomy": {"height_m": (1.8, 1.8, 1.8)},
    },
}


# Ancestral Forest kit (SR05): static environment models, no rig or clips.
def _environment(shape):
    return {"type": "environment", "rig": None, "sections": {"shape": shape}, "bones": [], "animations": {},
            "loops": [], "sockets": {}, "markers": {}, "aabb": None}


TEMPLATES["env_cecropia_v1"] = _environment({})
TEMPLATES["env_parana_pine_v1"] = _environment({})
TEMPLATES["env_tree_fern_v1"] = _environment({})
TEMPLATES["env_roost_track_v1"] = _environment({})
TEMPLATES["env_camp_hearth_v1"] = _environment({})
TEMPLATES["env_strata_v1"] = _environment({})
TEMPLATES["env_fossil_ribs_v1"] = _environment({})
TEMPLATES["env_roost_nest_v1"] = _environment({})
TEMPLATES["env_tree_v1"] = _environment({
    "height_m": (6.0, 14.0, 10.0), "canopy_scale": (0.7, 1.3, 1.0), "lean_deg": (0.0, 12.0, 3.0),
    **_rgb("bark", 0.36, 0.28, 0.21), **_rgb("leaf", 0.20, 0.36, 0.14), **_rgb("leaf_alt", 0.34, 0.48, 0.18)})
TEMPLATES["env_rock_v1"] = _environment({
    "size_m": (0.6, 2.5, 1.5), "moss": (0.0, 1.0, 0.4),
    **_rgb("stone", 0.52, 0.50, 0.45), **_rgb("moss", 0.30, 0.42, 0.16)})
TEMPLATES["env_log_v1"] = _environment({
    "length_m": (1.5, 4.5, 3.2), "moss": (0.0, 1.0, 0.6),
    **_rgb("bark", 0.33, 0.26, 0.19), **_rgb("moss", 0.30, 0.42, 0.16)})
TEMPLATES["env_shrub_v1"] = _environment({
    "size_m": (0.6, 2.0, 1.2), **_rgb("leaf", 0.22, 0.38, 0.16), **_rgb("leaf_alt", 0.36, 0.50, 0.20)})
TEMPLATES["env_fern_v1"] = _environment({
    "size_m": (0.4, 1.4, 0.9), **_rgb("base", 0.14, 0.26, 0.09), **_rgb("tip", 0.38, 0.56, 0.20)})
TEMPLATES["env_grass_v1"] = _environment({
    "height_m": (0.2, 0.9, 0.45), **_rgb("base", 0.16, 0.28, 0.08), **_rgb("tip", 0.56, 0.66, 0.24)})
TEMPLATES["env_flower_v1"] = _environment({
    "height_m": (0.2, 0.6, 0.34), **_rgb("base", 0.16, 0.28, 0.08), **_rgb("tip", 0.44, 0.56, 0.20),
    **_rgb("petal_a", 0.94, 0.92, 0.84), **_rgb("petal_b", 0.96, 0.82, 0.28)})
TEMPLATES["env_reed_v1"] = _environment({
    "height_m": (0.5, 1.5, 1.05), **_rgb("base", 0.14, 0.24, 0.08), **_rgb("tip", 0.48, 0.56, 0.22),
    **_rgb("head", 0.30, 0.19, 0.10)})
TEMPLATES["env_lilypad_v1"] = _environment({
    "radius_m": (0.14, 0.45, 0.24), **_rgb("inner", 0.18, 0.34, 0.12), **_rgb("outer", 0.34, 0.52, 0.18)})


_SADDLE_SOCKETS = {
    "seat": "asset_root",
    "stirrup_left": "asset_root",
    "stirrup_right": "asset_root",
    "saddle_horn": "asset_root",
}
_WEAPON_SOCKETS = {"grip_left": "asset_root", "grip_right": "asset_root", "projectile_origin": "asset_root"}

# ART-015 articulated ranged weapons: palm frames, sight, reload contacts and joints per family.
_WEAPON_RIGS = ["humanoid_v1", "humanoid_v2"]
_HELD_SOCKETS = {**_WEAPON_SOCKETS, "hand_primary": "asset_root", "hand_support": "asset_root",
                 "sight": "asset_root"}
_BOW_SOCKETS = {**_HELD_SOCKETS, "hand_support": "bow_string", "arrow_rest": "asset_root"}
_BOW_BONES = ["weapon_root", "bow_limb_upper", "bow_limb_lower", "bow_string", "bow_arrow"]
_CROSSBOW_SOCKETS = {**_HELD_SOCKETS, "reload_string": "asset_root", "reload_latch": "asset_root",
                     "reload_groove": "asset_root"}
_CROSSBOW_BONES = ["weapon_root", "crossbow_string", "crossbow_bolt"]
_FLINTLOCK_SOCKETS = {**_HELD_SOCKETS, "reload_pan": "asset_root", "reload_hammer": "asset_root"}
_LONG_FLINTLOCK_SOCKETS = {**_FLINTLOCK_SOCKETS, "reload_muzzle": "asset_root", "reload_ramrod": "ramrod"}
_LONG_FLINTLOCK_BONES = ["weapon_root", "flint_hammer", "flint_frizzen", "ramrod"]
_TWIN_PISTOL_SOCKETS = {**_FLINTLOCK_SOCKETS, "reload_breech": "asset_root"}
_TWIN_PISTOL_BONES = ["weapon_root", "flint_hammer", "flint_frizzen", "pistol_barrels"]

# AF07: the raptor saddle, a rigid item attached at the mount's `socket_saddle`.
TEMPLATES["equipment_saddle_v1"] = {
    "type": "equipment",
    "rig": None,
    "sections": {"fit": {"tread_z": (-0.65, -0.35, -0.565)}, "appearance": {
        # Display (sRGB) colors.
        **_rgb("leather", 0.42, 0.26, 0.14),
        **_rgb("strap", 0.27, 0.16, 0.09),
        **_rgb("blanket", 0.80, 0.71, 0.54),
        **_rgb("pattern", 0.62, 0.22, 0.12),
        **_rgb("pattern_dark", 0.13, 0.10, 0.08),
        **_rgb("bone", 0.78, 0.72, 0.60),
    }},
    "bones": [],
    "animations": {},
    "loops": [],
    "sockets": dict(_SADDLE_SOCKETS),
    "markers": {},
    "aabb": None,
    "attach": {"mode": "socket", "rigs": ["theropod_light_v1"], "socket": "saddle"},
}

# Heavy Carnotaurus sastrei mount template (2nd playable mount family, Bruiser role).
TEMPLATES[carnotaurus_family.TEMPLATE] = {
    "type": "creature",
    "rig": carnotaurus_family.FAMILY,
    "sections": {
        "anatomy": {
            "height_m": (1.8, 2.7, 2.25),
            "body_width_scale": (0.88, 1.15, 1.0),
            "head_scale": (0.88, 1.15, 1.0),
            "neck_length_scale": (0.88, 1.15, 1.0),
            "tail_length_scale": (0.88, 1.15, 1.0),
            "leg_length_scale": (0.90, 1.12, 1.0),
        },
        "appearance": {
            **_rgb("dorsal", 0.42, 0.14, 0.09),
            **_rgb("flank", 0.62, 0.27, 0.15),
            **_rgb("belly", 0.80, 0.70, 0.56),
            **_rgb("pattern", 0.12, 0.08, 0.07),
            **_rgb("accent", 0.74, 0.36, 0.14),
            **_rgb("horn", 0.58, 0.50, 0.38),
            **_rgb("eye", 0.96, 0.66, 0.12),
            **_rgb("claw", 0.24, 0.20, 0.17),
            "pattern_style": (0.0, 2.0, 1.0),
            "pattern_strength": (0.0, 1.0, 0.72),
            "accent_strength": (0.0, 1.0, 0.45),
            "scale_size_mm": (6.0, 16.0, 8.5),
            "scale_relief": (0.1, 1.5, 0.90),
            "muscle_definition": (0.0, 1.0, 0.88),
        },
    },
    "bones": list(carnotaurus_family.PARENTS),
    "animations": carnotaurus_family.CLIPS,
    "loops": list(carnotaurus_family.LOOPS),
    "locomotion_mm_per_s": {
        "walk": carnotaurus_family.WALK_SPEED_MM_PER_S,
        "run": carnotaurus_family.RUN_SPEED_MM_PER_S,
    },
    "sockets": {"rider": "spine_01", "saddle": "spine_01"},
    "markers": {},
    "aabb": None,
}

# ECO05: the raptor bone barding, rigid body armor attached at the mount's `socket_saddle`.
TEMPLATES["equipment_raptor_barding_v1"] = {
    "type": "equipment",
    "rig": None,
    "sections": {"appearance": {
        # Display (sRGB) colors.
        **_rgb("leather", 0.50, 0.32, 0.18),
        **_rgb("tooling", 0.30, 0.18, 0.10),
        **_rgb("pigment", 0.60, 0.21, 0.11),
        **_rgb("pigment_dark", 0.11, 0.08, 0.07),
        **_rgb("bone", 0.84, 0.78, 0.65),
        **_rgb("bone_edge", 0.56, 0.47, 0.35),
        **_rgb("cord", 0.38, 0.28, 0.16),
    }},
    "bones": [],
    "animations": {},
    "loops": [],
    "sockets": {},
    "markers": {},
    "aabb": None,
    "attach": {"mode": "socket", "rigs": ["theropod_light_v1"], "socket": "saddle"},
}

# Heavy saddle fitted to Carnotaurus's deeper chest girth while matching human rider stirrups.
TEMPLATES["equipment_carnotaurus_saddle_v1"] = {
    "type": "equipment",
    "rig": None,
    "sections": {"appearance": {
        **_rgb("leather", 0.30, 0.18, 0.11),
        **_rgb("strap", 0.18, 0.11, 0.07),
        **_rgb("blanket", 0.76, 0.64, 0.46),
        **_rgb("pattern", 0.68, 0.20, 0.11),
        **_rgb("pattern_dark", 0.12, 0.09, 0.07),
        **_rgb("bone", 0.80, 0.74, 0.62),
    }},
    "bones": [],
    "animations": {},
    "loops": [],
    "sockets": dict(_SADDLE_SOCKETS),
    "markers": {},
    "aabb": None,
    "attach": {"mode": "socket", "rigs": [carnotaurus_family.FAMILY], "socket": "saddle"},
}

# Heavy Tank / Living Fortress Ankylosaurus mount (3rd playable mount family, AoE Tail-Club role).
TEMPLATES[ankylosaurus_family.TEMPLATE] = {
    "type": "creature",
    "rig": ankylosaurus_family.FAMILY,
    "sections": {
        "anatomy": {
            "length_m": (3.0, 4.4, 3.7),
        },
        "appearance": {
            **_rgb("plate", 0.34, 0.36, 0.39),
            **_rgb("flank", 0.44, 0.43, 0.40),
            **_rgb("belly", 0.66, 0.61, 0.52),
            **_rgb("pattern", 0.14, 0.15, 0.17),
            **_rgb("accent", 0.56, 0.58, 0.62),
            **_rgb("spike", 0.78, 0.74, 0.64),
            **_rgb("eye", 0.94, 0.66, 0.14),
            **_rgb("claw", 0.22, 0.20, 0.18),
            "pattern_strength": (0.0, 1.0, 0.75),
            "accent_strength": (0.0, 1.0, 0.55),
            "plate_relief": (0.1, 1.5, 0.92),
        },
    },
    "bones": list(ankylosaurus_family.PARENTS),
    "animations": ankylosaurus_family.CLIPS,
    "loops": list(ankylosaurus_family.LOOPS),
    "locomotion_mm_per_s": {
        "walk": ankylosaurus_family.WALK_SPEED_MM_PER_S,
        "run": ankylosaurus_family.RUN_SPEED_MM_PER_S,
    },
    "sockets": {"rider": "spine_01", "saddle": "spine_01"},
    "markers": {},
    "aabb": None,
}

# Armored Tupi war saddle fitted cleanly into the Ankylosaurus dorsal saddle cradle.
TEMPLATES["equipment_ankylosaurus_saddle_v1"] = {
    "type": "equipment",
    "rig": None,
    "sections": {"appearance": {
        **_rgb("leather", 0.28, 0.18, 0.12),
        **_rgb("strap", 0.17, 0.12, 0.08),
        **_rgb("blanket", 0.78, 0.68, 0.48),
        **_rgb("pattern", 0.72, 0.22, 0.12),
        **_rgb("pattern_dark", 0.11, 0.10, 0.09),
        **_rgb("bone", 0.84, 0.78, 0.64),
    }},
    "bones": [],
    "animations": {},
    "loops": [],
    "sockets": dict(_SADDLE_SOCKETS),
    "markers": {},
    "aabb": None,
    "attach": {"mode": "socket", "rigs": [ankylosaurus_family.FAMILY], "socket": "saddle"},
}

# Agile South American Terror Bird (Phorusrhacos / Kelenken) forest predator mob.
TEMPLATES[terror_bird_family.TEMPLATE] = {
    "type": "creature",
    "rig": terror_bird_family.FAMILY,
    "sections": {
        "anatomy": {
            "height_m": (1.6, 2.5, 2.0),
            "body_width_scale": (0.88, 1.15, 1.0),
            "head_scale": (0.88, 1.18, 1.0),
            "neck_length_scale": (0.88, 1.15, 1.0),
            "leg_length_scale": (0.90, 1.15, 1.0),
            "crest_scale": (0.80, 1.45, 1.0),
        },
        "appearance": {
            **_rgb("dorsal", 0.34, 0.22, 0.13),
            **_rgb("flank", 0.56, 0.39, 0.22),
            **_rgb("belly", 0.84, 0.77, 0.63),
            **_rgb("pattern", 0.13, 0.09, 0.07),
            **_rgb("accent", 0.78, 0.30, 0.12),
            **_rgb("face", 0.86, 0.36, 0.14),
            **_rgb("beak", 0.80, 0.68, 0.42),
            **_rgb("beak_tip", 0.16, 0.14, 0.13),
            **_rgb("leg", 0.62, 0.48, 0.26),
            **_rgb("eye", 0.96, 0.78, 0.12),
            **_rgb("claw", 0.14, 0.12, 0.11),
            "pattern_strength": (0.0, 1.0, 0.78),
            "accent_strength": (0.0, 1.0, 0.65),
            "feather_relief": (0.1, 1.5, 0.88),
            "muscle_definition": (0.0, 1.0, 0.80),
        },
    },
    "bones": list(terror_bird_family.PARENTS),
    "animations": terror_bird_family.CLIPS,
    "loops": list(terror_bird_family.LOOPS),
    "locomotion_mm_per_s": {
        "walk": terror_bird_family.WALK_SPEED_MM_PER_S,
        "run": terror_bird_family.RUN_SPEED_MM_PER_S,
    },
    "sockets": {},
    "markers": {},
    "aabb": None,
}

# Brazilian river spinosaurid (Irritator challengeri) shoreline predator.
TEMPLATES[irritator_family.TEMPLATE] = {
    "type": "creature",
    "rig": irritator_family.FAMILY,
    "sections": {
        "anatomy": {
            "height_m": (1.6, 2.8, 2.05),
            "body_width_scale": (0.85, 1.25, 1.0),
            "head_scale": (0.88, 1.20, 1.0),
            "neck_length_scale": (0.88, 1.18, 1.0),
            "tail_length_scale": (0.88, 1.20, 1.0),
            "leg_length_scale": (0.90, 1.14, 1.0),
            "sail_height_scale": (0.75, 1.40, 1.05),
        },
        "appearance": {
            **_rgb("dorsal", 0.16, 0.27, 0.20),
            **_rgb("flank", 0.30, 0.44, 0.31),
            **_rgb("belly", 0.78, 0.74, 0.58),
            **_rgb("pattern", 0.10, 0.14, 0.11),
            **_rgb("sail", 0.78, 0.44, 0.15),
            **_rgb("eye", 0.96, 0.74, 0.14),
            **_rgb("claw", 0.16, 0.15, 0.14),
            "pattern_style": (0.0, 2.0, 1.0),
            "pattern_strength": (0.0, 1.0, 0.74),
            "accent_strength": (0.0, 1.0, 0.85),
            "scale_size_mm": (6.0, 15.0, 8.2),
            "scale_relief": (0.1, 1.5, 0.92),
            "muscle_definition": (0.0, 1.0, 0.84),
        },
    },
    "bones": list(irritator_family.PARENTS),
    "animations": irritator_family.CLIPS,
    "loops": list(irritator_family.LOOPS),
    "locomotion_mm_per_s": {
        "walk": irritator_family.WALK_SPEED_MM_PER_S,
        "run": irritator_family.RUN_SPEED_MM_PER_S,
    },
    "sockets": {},
    "markers": {},
    "aabb": None,
}

# Brazilian Giant Ground Sloth (Megatherium americanum) colossal rearing mini-boss.
TEMPLATES[megatherium_family.TEMPLATE] = {
    "type": "creature",
    "rig": megatherium_family.FAMILY,
    "sections": {
        "anatomy": {
            "length_m": (2.6, 4.4, 3.3),
        },
        "appearance": {
            **_rgb("back", 0.28, 0.18, 0.11),
            **_rgb("flank", 0.44, 0.30, 0.18),
            **_rgb("mane", 0.62, 0.48, 0.31),
            **_rgb("belly", 0.34, 0.24, 0.16),
            **_rgb("face", 0.56, 0.44, 0.30),
            **_rgb("nose", 0.18, 0.13, 0.10),
            **_rgb("claw", 0.80, 0.73, 0.58),
            **_rgb("eye", 0.15, 0.08, 0.04),
            **_rgb("scar", 0.74, 0.58, 0.46),
            "mane_strength": (0.0, 1.0, 0.78),
            "fur_relief": (0.1, 1.5, 0.92),
            "scar": (0.0, 1.0, 0.0),
        },
    },
    "bones": list(megatherium_family.PARENTS),
    "animations": megatherium_family.CLIPS,
    "loops": list(megatherium_family.LOOPS),
    "locomotion_mm_per_s": {
        "walk": megatherium_family.WALK_SPEED_MM_PER_S,
        "run": megatherium_family.RUN_SPEED_MM_PER_S,
    },
    "sockets": {},
    "markers": {},
    "aabb": None,
}

# ADR-0028 Besta Tupi starter crossbow: recurved wooden prod, bone nut, latched string (ART-015).
TEMPLATES["equipment_crossbow_v1"] = {
    "type": "equipment",
    "rig": None,
    "sections": {"appearance": {
        **_rgb("wood", 0.46, 0.30, 0.16),
        **_rgb("leather", 0.44, 0.21, 0.10),
        **_rgb("bone", 0.84, 0.78, 0.64),
        **_rgb("metal", 0.38, 0.40, 0.43),
        **_rgb("fiber", 0.78, 0.66, 0.45),
    }},
    "bones": list(_CROSSBOW_BONES),
    "animations": {},
    "loops": [],
    "sockets": dict(_CROSSBOW_SOCKETS),
    "markers": {},
    "aabb": None,
    "attach": {"mode": "socket", "rigs": list(_WEAPON_RIGS), "socket": "weapon_right"},
}

# Flint blunderbuss: flared bell with a brass collar and two leather lashings (ART-015).
TEMPLATES["equipment_blunderbuss_v1"] = {
    "type": "equipment",
    "rig": None,
    "sections": {"appearance": {
        **_rgb("wood", 0.46, 0.28, 0.15),
        **_rgb("leather", 0.44, 0.23, 0.11),
        **_rgb("bone", 0.86, 0.80, 0.66),
        **_rgb("metal", 0.46, 0.48, 0.52),
        **_rgb("brass", 0.82, 0.63, 0.28),
        **_rgb("stone", 0.32, 0.30, 0.28),
        **_rgb("fiber", 0.72, 0.62, 0.44),
    }},
    "bones": list(_LONG_FLINTLOCK_BONES),
    "animations": {},
    "loops": [],
    "sockets": dict(_LONG_FLINTLOCK_SOCKETS),
    "markers": {},
    "aabb": None,
    "attach": {"mode": "socket", "rigs": list(_WEAPON_RIGS), "socket": "weapon_right"},
}

# Light Explorer's Carbine: buckhorn and bone sights, barred feathers under the fore-end (ART-015).
TEMPLATES["equipment_carbine_v1"] = {
    "type": "equipment",
    "rig": None,
    "sections": {"appearance": {
        **_rgb("wood", 0.50, 0.32, 0.17),
        **_rgb("leather", 0.40, 0.20, 0.10),
        **_rgb("bone", 0.88, 0.82, 0.68),
        **_rgb("metal", 0.48, 0.50, 0.54),
        **_rgb("brass", 0.84, 0.66, 0.29),
        **_rgb("stone", 0.32, 0.30, 0.28),
        **_rgb("fiber", 0.72, 0.62, 0.44),
        **_rgb("feather", 0.88, 0.22, 0.11),
    }},
    "bones": list(_LONG_FLINTLOCK_BONES),
    "animations": {},
    "loops": [],
    "sockets": dict(_LONG_FLINTLOCK_SOCKETS),
    "markers": {},
    "aabb": None,
    "attach": {"mode": "socket", "rigs": list(_WEAPON_RIGS), "socket": "weapon_right"},
}

# Twin-barrel break-action flintlock sidearm: barrels tip on a hinge pin, one side lock (ART-015).
TEMPLATES["equipment_twin_flintlock_v1"] = {
    "type": "equipment",
    "rig": None,
    "sections": {"appearance": {
        **_rgb("wood", 0.34, 0.19, 0.10),
        **_rgb("bone", 0.80, 0.73, 0.58),
        **_rgb("metal", 0.38, 0.40, 0.44),
        **_rgb("brass", 0.82, 0.64, 0.30),
        **_rgb("stone", 0.32, 0.30, 0.28),
    }},
    "bones": list(_TWIN_PISTOL_BONES),
    "animations": {},
    "loops": [],
    "sockets": dict(_TWIN_PISTOL_SOCKETS),
    "markers": {},
    "aabb": None,
    "attach": {"mode": "socket", "rigs": list(_WEAPON_RIGS), "socket": "weapon_right"},
}

# Recurved 1.45 m Ipe warbow with bone siyahs, held in the left hand like every bow (ART-015).
TEMPLATES["equipment_warbow_v1"] = {
    "type": "equipment",
    "rig": None,
    "sections": {"appearance": {
        **_rgb("wood", 0.72, 0.48, 0.18),
        **_rgb("leather", 0.38, 0.19, 0.09),
        **_rgb("bone", 0.88, 0.82, 0.67),
        **_rgb("metal", 0.44, 0.46, 0.50),
        **_rgb("fiber", 0.80, 0.69, 0.46),
        **_rgb("feather", 0.88, 0.24, 0.11),
    }},
    "bones": list(_BOW_BONES),
    "animations": {},
    "loops": [],
    "sockets": dict(_BOW_SOCKETS),
    "markers": {},
    "aabb": None,
    "attach": {"mode": "socket", "rigs": list(_WEAPON_RIGS), "socket": "weapon_left"},
}

# The starter Explorer's Bow: a plain 1.25 m self bow held in the left hand (ART-015).
TEMPLATES["equipment_explorer_bow_v1"] = {
    "type": "equipment",
    "rig": None,
    "sections": {"appearance": {
        **_rgb("wood", 0.56, 0.38, 0.22),
        **_rgb("rawhide", 0.80, 0.68, 0.50),
        **_rgb("fiber", 0.66, 0.50, 0.30),
        **_rgb("feather", 0.46, 0.36, 0.27),
        **_rgb("stone", 0.30, 0.28, 0.27),
        **_rgb("shaft", 0.80, 0.70, 0.46),
    }},
    "bones": list(_BOW_BONES),
    "animations": {},
    "loops": [],
    "sockets": dict(_BOW_SOCKETS),
    "markers": {},
    "aabb": None,
    "attach": {"mode": "socket", "rigs": list(_WEAPON_RIGS), "socket": "weapon_left"},
}

# Heavy long-range Alpha Hunter Musket: bone butt plate and fore-end cap, brass furniture, tang diopter (ART-015).
TEMPLATES["equipment_alpha_musket_v1"] = {
    "type": "equipment",
    "rig": None,
    "sections": {"appearance": {
        **_rgb("wood", 0.30, 0.17, 0.10),
        **_rgb("leather", 0.36, 0.20, 0.10),
        **_rgb("bone", 0.78, 0.71, 0.57),
        **_rgb("metal", 0.40, 0.42, 0.46),
        **_rgb("brass", 0.80, 0.62, 0.30),
        **_rgb("stone", 0.32, 0.30, 0.28),
        **_rgb("fiber", 0.72, 0.62, 0.44),
    }},
    "bones": list(_LONG_FLINTLOCK_BONES),
    "animations": {},
    "loops": [],
    "sockets": dict(_LONG_FLINTLOCK_SOCKETS),
    "markers": {},
    "aabb": None,
    "attach": {"mode": "socket", "rigs": list(_WEAPON_RIGS), "socket": "weapon_right"},
}

# Hunter's Bags (Bolsas de Cacador): 6-slot leather satchel & 12-slot explorer pack.
_BAG_APPEARANCE = {
    **_rgb("leather", 0.44, 0.25, 0.13),
    **_rgb("strap", 0.25, 0.14, 0.08),
    **_rgb("canvas", 0.46, 0.44, 0.32),
    **_rgb("brass", 0.84, 0.65, 0.26),
    **_rgb("trim", 0.82, 0.74, 0.58),
    **_rgb("accent", 0.68, 0.22, 0.12),
}

TEMPLATES["equipment_bag_satchel_v1"] = {
    "type": "equipment",
    "rig": None,
    "sections": {"appearance": dict(_BAG_APPEARANCE)},
    "bones": [],
    "animations": {},
    "loops": [],
    "sockets": {},
    "markers": {},
    "aabb": None,
    "attach": {"mode": "socket", "rigs": ["humanoid_v1", "humanoid_v2"], "socket": "hip"},
}

TEMPLATES["equipment_bag_pack_v1"] = {
    "type": "equipment",
    "rig": None,
    "sections": {"appearance": dict(_BAG_APPEARANCE)},
    "bones": [],
    "animations": {},
    "loops": [],
    "sockets": {},
    "markers": {},
    "aabb": None,
    "attach": {"mode": "socket", "rigs": ["humanoid_v1", "humanoid_v2"], "socket": "back"},
}


# Capybara, the first farm animal (SR12): sculpt-and-bake like the SR theropod.
TEMPLATES[capybara_family.TEMPLATE] = {
    "type": "creature",
    "rig": capybara_family.RIG,
    "sections": {
        # Elders (SR13) are recipe variants: larger, an ear notch, grizzled and scarred.
        "anatomy": {"length_m": (1.0, 1.7, 1.25), "ear_notch": (0.0, 1.0, 0.0)},
        "appearance": {
            # Display (sRGB) colors.
            **_rgb("back", 0.36, 0.23, 0.14),
            **_rgb("flank", 0.52, 0.35, 0.21),
            **_rgb("belly", 0.66, 0.50, 0.33),
            **_rgb("face", 0.40, 0.29, 0.20),
            **_rgb("nose", 0.10, 0.08, 0.07),
            **_rgb("eye", 0.10, 0.06, 0.04),
            **_rgb("scar", 0.70, 0.58, 0.48),
            "fur_strand_mm": (1.0, 6.0, 2.5),
            "fur_relief": (0.1, 1.5, 0.6),
            "grizzle": (0.0, 1.0, 0.32),
            "scar": (0.0, 1.0, 0.0),
        },
    },
    "bones": list(capybara_family.PARENTS),
    "animations": capybara_family.CLIPS,
    "loops": list(capybara_family.LOOPS),
    "locomotion_mm_per_s": {"walk": capybara_family.WALK_SPEED_MM_PER_S, "run": capybara_family.RUN_SPEED_MM_PER_S},
    "sockets": {},
    "markers": {},
    "aabb": None,
}


# Toxodon, the second farm animal (SR13): the capybara pipeline on a heavy
# ungulate; the ancestral mini-boss is a recipe variant (larger, darker, scars).
TEMPLATES[toxodon_family.TEMPLATE] = {
    "type": "creature",
    "rig": toxodon_family.RIG,
    "sections": {
        "anatomy": {"length_m": (2.2, 4.0, 2.9)},
        "appearance": {
            # Display (sRGB) colors.
            **_rgb("back", 0.30, 0.27, 0.23),
            **_rgb("flank", 0.45, 0.40, 0.34),
            **_rgb("belly", 0.58, 0.52, 0.44),
            **_rgb("face", 0.46, 0.42, 0.37),
            **_rgb("nose", 0.17, 0.15, 0.14),
            **_rgb("hoof", 0.20, 0.18, 0.16),
            **_rgb("eye", 0.16, 0.09, 0.05),
            **_rgb("scar", 0.72, 0.64, 0.55),
            "mottle": (0.0, 1.0, 0.45),
            "folds": (0.0, 1.5, 0.7),
            "scar": (0.0, 1.0, 0.0),
            "skin_relief": (0.1, 1.5, 0.7),
        },
    },
    "bones": list(toxodon_family.PARENTS),
    "animations": toxodon_family.CLIPS,
    "loops": list(toxodon_family.LOOPS),
    "locomotion_mm_per_s": {"walk": toxodon_family.WALK_SPEED_MM_PER_S, "run": toxodon_family.RUN_SPEED_MM_PER_S,
                            "charge": toxodon_family.CHARGE_SPEED_MM_PER_S},
    "sockets": {},
    "markers": {},
    "aabb": None,
}


# AF06: the base human of `humanoid_v2` (v1 plus per-digit joints), sculpted and baked like the SR
# creatures. Body variations warp one canonical runtime mesh (ART-004-I05).
TEMPLATES[humanoid_family.TEMPLATE] = {
    "authored_files": ["anatomical-head.npz", "anatomical-head-runtime.npz", "skin_detail.png", "anatomical-face-relief.png"],
    "third_party_inputs": [{"author": "MakeHuman Community", "asset": "hm08 head and facial action units",
                            "revision": "MPFB v2.0.17", "license": "CC0-1.0",
                            "sha256": "92409ef66fa1108fa13a9b842048e0568a5a7dec5983cc5ccb728e0696195bbe",
                            "source": "https://github.com/makehumancommunity/mpfb2/tree/v2.0.17/src/mpfb/data"}],
    "type": "character",
    "rig": humanoid_family.RIG,
    "sections": {
        "anatomy": {
            "height_m": (1.50, 2.00, 1.75),
            "shoulder_scale": (0.85, 1.15, 1.0),
            "hip_scale": (0.85, 1.20, 1.0),
            "build": (0.80, 1.25, 1.0),
            "survivor": (0, 3, 0),
            "muscularity": (0.20, 0.85, 0.55),
            "face_width": (0.92, 1.08, 1.0),
            "jaw_width": (0.88, 1.14, 1.0),
            "nose_length": (0.85, 1.18, 1.0),
            "stubble": (0.0, 2.5, 1.0),
            # Proposed (ART-002): the female base blend of body masses and face, weathering with age, and
            # the resting tone baked into the neutral face (brows, mouth corners, one-sided brow lift).
            "female": (0.0, 1.0, 0.0),
            "age": (0.0, 1.0, 0.35),
            "brow_set": (-1.0, 1.0, 0.0),
            "mouth_set": (-1.0, 1.0, 0.0),
            "asymmetry": (-1.0, 1.0, 0.0),
        },
        "appearance": {
            "outfit": (0, 5, 0),
            # Display (sRGB) colors.
            **_rgb("skin", 0.55, 0.37, 0.25),
            **_rgb("hair", 0.06, 0.05, 0.045),
            **_rgb("tunic", 0.74, 0.64, 0.46),
            **_rgb("pattern", 0.60, 0.20, 0.11),
            **_rgb("pattern_dark", 0.12, 0.09, 0.07),
            **_rgb("leather", 0.36, 0.22, 0.12),
            **_rgb("paint", 0.66, 0.18, 0.10),
            **_rgb("lip", 0.48, 0.25, 0.20),
            **_rgb("eye", 0.20, 0.11, 0.05),
        },
    },
    "bones": list(humanoid_family.PARENTS),
    "animations": humanoid_family.CLIPS,
    "loops": list(humanoid_family.LOOPS),
    "locomotion_mm_per_s": {"walk": humanoid_family.WALK_SPEED_MM_PER_S, "run": humanoid_family.RUN_SPEED_MM_PER_S},
    "sockets": dict(humanoid_family.SOCKETS),
    "markers": {},
    "aabb": None,
}

# ADR-0047 Living Identity: the one canonical human every customized explorer renders from, with its
# shape-target sidecar, tint mask and overlay layers (ART-016). The neutral body is fixed in code; the
# recipe only chooses the reference colours of the atlas.
TEMPLATES[identity_family.TEMPLATE] = {
    # No image-model input (ART-016-I06): the face microtexture is procedural, not `skin_detail.png`.
    "authored_files": ["anatomical-head.npz", "anatomical-head-runtime.npz", "anatomical-face-relief.png",
                       "identity-makehuman.npz"],
    "third_party_inputs": list(TEMPLATES[humanoid_family.TEMPLATE]["third_party_inputs"]) + [
        {"author": "MakeHuman Community", "asset": "hm08 base mesh, body and face modifier targets",
         "revision": "MPFB v2.0.17", "license": "CC0-1.0",
         "sha256": "92409ef66fa1108fa13a9b842048e0568a5a7dec5983cc5ccb728e0696195bbe",
         "source": "https://github.com/makehumancommunity/mpfb2/tree/v2.0.17/src/mpfb/data"}],
    "type": "character",
    "rig": humanoid_family.RIG,
    "sections": {
        "appearance": {
            # Display (sRGB) colors. The skin and lip colours are the sidecar's reference tones.
            **_rgb("skin", 0.75, 0.59, 0.47),
            **_rgb("hair", 0.06, 0.05, 0.045),
            **_rgb("tunic", 0.60, 0.53, 0.41),
            **_rgb("pattern", 0.44, 0.35, 0.26),
            **_rgb("pattern_dark", 0.28, 0.23, 0.18),
            **_rgb("leather", 0.34, 0.22, 0.13),
            **_rgb("lip", 0.62, 0.40, 0.36),
            **_rgb("eye", 0.42, 0.42, 0.42),
        },
    },
    "bones": list(humanoid_family.PARENTS),
    "animations": humanoid_family.CLIPS,
    "loops": list(humanoid_family.LOOPS),
    "locomotion_mm_per_s": {"walk": humanoid_family.WALK_SPEED_MM_PER_S, "run": humanoid_family.RUN_SPEED_MM_PER_S},
    "sockets": dict(humanoid_family.SOCKETS),
    "markers": {},
    "aabb": None,
}

# One hair or beard style of the Living Identity family: a skinned module on the head, neck and upper
# back joints of `humanoid_v2`, fitted to the canonical head (ART-016). `kind` 0 is hair, 1 a beard;
# `style` indexes the catalog's hair or beard styles.
TEMPLATES[identity_family.MODULE_TEMPLATE] = {
    # Every module fits the published canonical; beards also read its MakeHuman-fitted head
    # (`asset_source/characters/identity-makehuman.npz`) for their area.
    "third_party_inputs": list(TEMPLATES[identity_family.TEMPLATE]["third_party_inputs"][-1:]),
    "type": "equipment",
    "rig": None,
    "sections": {"module": {"kind": (0, 1, 0), "style": (0, 63, 0)}},
    "bones": list(identity_family.MODULE_PARENTS),
    "animations": {},
    "loops": [],
    "sockets": {},
    "markers": {},
    "aabb": None,
    "attach": {"mode": "skinned", "rigs": [humanoid_family.RIG]},
    # Proposed (ART-016): a module carries the hair atlas and the fur tile as two materials, and the fur
    # layers of scalps, beards, locks and tails need more triangles than other equipment.
    "budget": {"triangles": [identity_family.MODULE_TRIANGLES, identity_family.MODULE_LOD1_TRIANGLES, 150, 50],
               "materials": 2, "primitives": 2, "asset_bytes": 6291456},
}

# ADR-0056 human wear: one skinned module per wearable item with `wear.visual > 0`, fitted to the canonical
# and dressed by `identity.bin` anchors (ART-017). `visual` names the item; the joint set is `humanoid_v2`
# less the distal ring and little finger phalanges (the equipment ceiling is 50 bones).
TEMPLATES[wear_catalog.TEMPLATE] = {
    "third_party_inputs": list(TEMPLATES[identity_family.TEMPLATE]["third_party_inputs"][-1:]),
    "type": "equipment",
    "rig": None,
    "sections": {"piece": {"visual": (1, 255, 1)}},
    "bones": list(wear_catalog.JOINTS),
    "animations": {},
    "loops": [],
    "sockets": {},
    "markers": {},
    "aabb": None,
    "attach": {"mode": "skinned", "rigs": [humanoid_family.RIG]},
}

# Explorer Outpost modular frontier settlement kit (ADR-0029): static
# environment architecture and props sharing one weathered frontier palette.
_OUTPOST_PALETTE = {
    **_rgb("timber", 0.34, 0.23, 0.14),
    **_rgb("plank", 0.48, 0.35, 0.22),
    **_rgb("thatch", 0.66, 0.54, 0.30),
    **_rgb("stone", 0.50, 0.47, 0.42),
    **_rgb("leather", 0.43, 0.25, 0.14),
    **_rgb("rope", 0.68, 0.58, 0.39),
    **_rgb("iron", 0.24, 0.23, 0.22),
}

from generators.explorer_city.catalog import DESIGNS as CITY_DESIGNS

TEMPLATES["env_explorer_city_v1"] = _environment({
    **dict(_OUTPOST_PALETTE), "design": (0, len(CITY_DESIGNS) - 1, 0),
})

for _outpost_kind in ("lodge", "stable", "fence", "gate_post", "crates", "signpost", "vault"):
    TEMPLATES[f"env_outpost_{_outpost_kind}_v1"] = _environment(dict(_OUTPOST_PALETTE))

# Seamless Frontier stage 2 architecture: the Ancestral Arena coliseum kit selects a design
# by index; every piece shares one stone, bone and fire trim atlas.
from generators.ancestral_arena.catalog import DESIGNS as ARENA_DESIGNS, TEMPLATE as ARENA_TEMPLATE

TEMPLATES[ARENA_TEMPLATE] = _environment({"design": (0, len(ARENA_DESIGNS) - 1, 0)})

# Outlaw organization kits (Bandit City): forts, camps and ruins; org variants are designs.
from generators.outlaw_kit.catalog import DESIGNS as OUTLAW_DESIGNS, TEMPLATE as OUTLAW_TEMPLATE

TEMPLATES[OUTLAW_TEMPLATE] = _environment({"design": (0, len(OUTLAW_DESIGNS) - 1, 0)})


def _portable_light(template, socket=None, rigs=()):
    props = _environment(dict(_OUTPOST_PALETTE))
    props["sockets"] = {name: "asset_root" for name in ("attachment_origin", "flame_origin")}
    props["markers"] = {
        "socket_attachment_origin": (0.0, 0.0, 0.0),
        "socket_flame_origin": lightgear_spec.FLAME_ANCHORS[template],
    }
    if socket:
        props["type"] = "equipment"
        props["attach"] = {"mode": "socket", "rigs": list(rigs), "socket": socket}
    TEMPLATES[template] = props


_portable_light("equipment_explorer_torch_v1", "weapon_right", _WEAPON_RIGS)
_portable_light("equipment_resin_torch_v1", "weapon_right", _WEAPON_RIGS)
_portable_light("equipment_clay_oil_lamp_v1", "weapon_right", _WEAPON_RIGS)
_portable_light("equipment_frontier_belt_lantern_v1", "hip", _WEAPON_RIGS)
_portable_light("equipment_saddle_lantern_v1", "saddle", (FAMILY, carnotaurus_family.FAMILY, ankylosaurus_family.FAMILY))
_portable_light("env_portable_campfire_v1")


# Static, verified glTF-space attachment points for the runtime field and localized plaque.
TEMPLATES["env_ancestral_gateway_ruin"] = {
    **_environment({}),
    "authored_files": [
        "ancestral_gateway_ruin/ancestral_gateway_ruin.blend",
        *(f"ancestral_gateway_ruin/ancestral_{role}{suffix}.png"
          for role in ("basecolor", "normal", "orm") for suffix in ("", "_distant")),
    ],
    "markers": {
        "socket_energy": (0, 0.10, 0),
        "socket_core_l": (-5.35, 3.24, 0.92),
        "socket_core_r": (5.50, 2.78, 0.92),
        "socket_destination": (5.66, 1.39, 1.30),
    },
}

# The regional gateways share the city model's mounting and lettering markers.
for _gateway in ("forest_roots", "basin_basalt", "highlands_monolith"):
    TEMPLATES[f"env_gateway_{_gateway}_v1"] = {
        **_environment({}),
        "markers": dict(TEMPLATES["env_ancestral_gateway_ruin"]["markers"]),
    }

# TITAN01: Colossal sauropod (`Brontosaurus excelsus`) — 39 bones, 18 clips, 4 LODs.
TEMPLATES[sauropod_colossal_family.TEMPLATE] = {
    "type": "creature",
    "rig": sauropod_colossal_family.FAMILY,
    "sections": {
        "anatomy": {
            "length_m": (26.0, 34.0, 30.0),
            "body_width_scale": (0.85, 1.20, 1.0),
            "head_scale": (0.85, 1.20, 1.0),
            "neck_length_scale": (0.90, 1.15, 1.0),
            "tail_length_scale": (0.90, 1.15, 1.0),
        },
        "appearance": {
            **_rgb("dorsal", 0.24, 0.28, 0.19),
            **_rgb("flank", 0.36, 0.37, 0.27),
            **_rgb("belly", 0.60, 0.57, 0.46),
            **_rgb("pattern", 0.18, 0.19, 0.14),
            **_rgb("accent", 0.44, 0.39, 0.28),
            **_rgb("eye", 0.80, 0.56, 0.18),
            **_rgb("claw", 0.26, 0.23, 0.19),
            "pattern_style": (0.0, 3.0, 0.0),
            "pattern_strength": (0.0, 1.0, 0.65),
            "accent_strength": (0.0, 1.0, 0.45),
            "scar_strength": (0.0, 1.0, 0.35),
            "age_wear": (0.0, 1.0, 0.50),
        },
    },
    "bones": list(sauropod_colossal_family.PARENTS),
    "animations": sauropod_colossal_family.CLIPS,
    "loops": list(sauropod_colossal_family.LOOPS),
    "locomotion_mm_per_s": {
        "walk": sauropod_colossal_family.WALK_SPEED_MM_PER_S,
        "fast_walk": sauropod_colossal_family.FAST_WALK_SPEED_MM_PER_S,
    },
    "sockets": dict(sauropod_colossal_family.SOCKETS),
    "markers": {},
    "aabb": None,
}

# TITAN01: Colossal apex theropod (`Tyrannosaurus rex`) — 34 bones, 20 clips, 4 LODs.
TEMPLATES[theropod_colossal_family.TEMPLATE] = {
    "type": "creature",
    "rig": theropod_colossal_family.FAMILY,
    "sections": {
        "anatomy": {
            "length_m": (11.5, 14.8, 13.0),
            "body_width_scale": (0.85, 1.20, 1.0),
            "head_scale": (0.90, 1.20, 1.0),
            "neck_length_scale": (0.90, 1.15, 1.0),
            "tail_length_scale": (0.90, 1.15, 1.0),
        },
        "appearance": {
            **_rgb("dorsal", 0.21, 0.24, 0.16),
            **_rgb("flank", 0.34, 0.31, 0.22),
            **_rgb("belly", 0.68, 0.61, 0.46),
            **_rgb("pattern", 0.11, 0.10, 0.08),
            **_rgb("accent", 0.58, 0.34, 0.16),
            **_rgb("eye", 0.92, 0.58, 0.08),
            **_rgb("claw", 0.18, 0.16, 0.14),
            "pattern_style": (0.0, 3.0, 0.0),
            "pattern_strength": (0.0, 1.0, 0.78),
            "accent_strength": (0.0, 1.0, 0.55),
            "scar_strength": (0.0, 1.0, 0.55),
        },
    },
    "bones": list(theropod_colossal_family.PARENTS),
    "animations": theropod_colossal_family.CLIPS,
    "loops": list(theropod_colossal_family.LOOPS),
    "locomotion_mm_per_s": {
        "walk": theropod_colossal_family.WALK_SPEED_MM_PER_S,
        "run": theropod_colossal_family.RUN_SPEED_MM_PER_S,
        "charge": theropod_colossal_family.CHARGE_SPEED_MM_PER_S,
    },
    "sockets": dict(theropod_colossal_family.SOCKETS),
    "markers": {},
    "aabb": None,
}

# Playable Tyrannosaurus Rex Mount (`tyrannosaurus_mount_v1`) + fitted Old West frontier saddle.
TEMPLATES[theropod_colossal_family.MOUNT_TEMPLATE] = {
    **TEMPLATES[theropod_colossal_family.TEMPLATE],
    "rig": theropod_colossal_family.MOUNT_FAMILY,
    "sections": {
        "anatomy": {
            "length_m": (5.5, 9.0, theropod_colossal_family.MOUNT_LENGTH_M),
            "body_width_scale": (0.85, 1.20, 1.0),
            "head_scale": (0.90, 1.20, 1.0),
            "neck_length_scale": (0.90, 1.15, 1.0),
            "tail_length_scale": (0.90, 1.15, 1.0),
        },
        "appearance": dict(TEMPLATES[theropod_colossal_family.TEMPLATE]["sections"]["appearance"]),
    },
    "animations": theropod_colossal_family.MOUNT_CLIPS,
    "locomotion_mm_per_s": {
        "walk": theropod_colossal_family.MOUNT_WALK_SPEED_MM_PER_S,
        "run": theropod_colossal_family.MOUNT_RUN_SPEED_MM_PER_S,
        "charge": theropod_colossal_family.MOUNT_CHARGE_SPEED_MM_PER_S,
    },
    "sockets": dict(theropod_colossal_family.SOCKETS),
}

TEMPLATES["equipment_tyrannosaurus_saddle_v1"] = {
    "type": "equipment",
    "rig": None,
    "sections": {"appearance": {
        **_rgb("leather", 0.30, 0.17, 0.09),
        **_rgb("strap", 0.17, 0.10, 0.06),
        **_rgb("blanket", 0.68, 0.58, 0.44),
        **_rgb("pattern", 0.48, 0.22, 0.12),
        **_rgb("pattern_dark", 0.12, 0.10, 0.08),
        **_rgb("bone", 0.80, 0.74, 0.62),
    }},
    "bones": [],
    "animations": {},
    "loops": [],
    "sockets": dict(_SADDLE_SOCKETS),
    "markers": {},
    "aabb": None,
    "attach": {"mode": "socket", "rigs": [theropod_colossal_family.MOUNT_FAMILY], "socket": "saddle"},
}

# Playable Brontosaurus Mount (`brontosaurus_mount_v1`) + fitted Old West frontier saddle.
TEMPLATES[sauropod_colossal_family.MOUNT_TEMPLATE] = {
    **TEMPLATES[sauropod_colossal_family.TEMPLATE],
    "rig": sauropod_colossal_family.MOUNT_FAMILY,
    "sections": {
        "anatomy": {
            "length_m": (9.5, 16.0, sauropod_colossal_family.MOUNT_LENGTH_M),
            "body_width_scale": (0.85, 1.20, 1.0),
            "head_scale": (0.85, 1.20, 1.0),
            "neck_length_scale": (0.90, 1.15, 1.0),
            "tail_length_scale": (0.90, 1.15, 1.0),
        },
        "appearance": dict(TEMPLATES[sauropod_colossal_family.TEMPLATE]["sections"]["appearance"]),
    },
    "animations": sauropod_colossal_family.MOUNT_CLIPS,
    "locomotion_mm_per_s": {
        "walk": sauropod_colossal_family.MOUNT_WALK_SPEED_MM_PER_S,
        "fast_walk": sauropod_colossal_family.MOUNT_FAST_WALK_SPEED_MM_PER_S,
    },
    "sockets": dict(sauropod_colossal_family.MOUNT_SOCKETS),
}

# Market coats reuse the canonical mount's geometry, skeleton and PBR maps.
for mount_template, mount_id in (
    (theropod_colossal_family.MOUNT_TEMPLATE, "tyrannosaurus_mount"),
    (sauropod_colossal_family.MOUNT_TEMPLATE, "brontosaurus_mount"),
):
    TEMPLATES[mount_id.replace("_mount", "_coat_v1")] = {
        **TEMPLATES[mount_template],
        "coat_source": mount_id,
        "sections": {"appearance": {
            **_rgb("shadow", 0.04, 0.04, 0.04),
            **_rgb("midtone", 0.27, 0.27, 0.27),
            **_rgb("light", 0.62, 0.57, 0.44),
        }},
    }


TEMPLATES["equipment_brontosaurus_saddle_v1"] = {
    "type": "equipment",
    "rig": None,
    "sections": {"appearance": {
        **_rgb("leather", 0.34, 0.21, 0.12),
        **_rgb("strap", 0.19, 0.12, 0.07),
        **_rgb("blanket", 0.66, 0.57, 0.43),
        **_rgb("pattern", 0.42, 0.26, 0.14),
        **_rgb("pattern_dark", 0.13, 0.11, 0.09),
        **_rgb("bone", 0.80, 0.74, 0.62),
    }},
    "bones": [],
    "animations": {},
    "loops": [],
    "sockets": dict(_SADDLE_SOCKETS),
    "markers": {},
    "aabb": None,
    "attach": {"mode": "socket", "rigs": [sauropod_colossal_family.MOUNT_FAMILY], "socket": "saddle"},
}


# ENV08 prehistoric plant families and ENV11-12 ambient fauna declare their own templates.
TEMPLATES.update(prehistoric_flora_family.TEMPLATES)
# Seamless Frontier stage 2 biome rocks (sculpted, baked, lod0-lod3).
TEMPLATES.update(frontier_geology_family.TEMPLATES)
TEMPLATES.update(ambient_fauna_family.TEMPLATES)
# ADR-0042 Prehistoric Wildlife: ten species and the Alpha Aucasaurus, one template each.
TEMPLATES.update(paleo_family.TEMPLATES)
# ADR-0069 Frontier Fauna Library: Creature Realism wildlife, one template per form.
TEMPLATES.update(frontier_fauna_family.TEMPLATES)
# ADR-0071 Creature Lab expansion: thirty species on the Prehistoric Wildlife rig contract.
TEMPLATES.update(creature_lab_family.TEMPLATES)
# Starter herbivore mounts: Parasaurolophus and Triceratops, three forms and a fitted saddle each.
TEMPLATES.update(parasaurolophus_family.TEMPLATES)
TEMPLATES.update(triceratops_family.TEMPLATES)
