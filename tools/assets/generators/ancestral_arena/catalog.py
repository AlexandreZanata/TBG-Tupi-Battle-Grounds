"""Stable design keys of the Ancestral Arena coliseum kit and their LOD and texture budgets.

Recipes select a design by index; new designs are appended so published indices never move.
"""

TEMPLATE = "env_arena_kit_v1"
# design key: (LOD levels, lod0 atlas edge in px)
SPEC = {
    "stands_flank": (4, 1024),
    "stands_flank_m": (4, 1024),
    "stands_curve": (4, 1024),
    "stands_curve_m": (4, 1024),
    "stands_axis": (4, 1024),
    "stands_axis_m": (4, 1024),
    "barrier_quarter": (4, 1024),
    "barrier_quarter_m": (4, 1024),
    "field_gate": (3, 1024),
    "field_gate_m": (3, 1024),
    "great_gate": (4, 1024),
    "great_gate_m": (4, 1024),
    "hall_gate": (4, 1024),
    "hall_gate_m": (4, 1024),
    "tower": (4, 1024),
    "wall_standard": (2, 512),
    "wall_brazier": (2, 512),
    "barrier_totem": (2, 512),
    "column": (3, 512),
    "statue_rex": (3, 1024),
    "statue_titan": (3, 1024),
    "statue_horned": (3, 1024),
    "banner_standard": (3, 512),
    "brazier": (2, 512),
    "brazier_great": (3, 512),
    "prep_pavilion": (3, 1024),
    "weapon_rack": (2, 512),
    "master_booth": (3, 1024),
    "bone_arch": (3, 1024),
    "bone_arch_m": (3, 1024),
    "skull_trophy": (2, 512),
    "mount_post": (2, 512),
}
# Mirrored designs: the same builder with local x negated (quadrant and gate-half symmetry).
MIRRORED = tuple(name for name in SPEC if name.endswith("_m"))
DESIGNS = tuple(SPEC)
