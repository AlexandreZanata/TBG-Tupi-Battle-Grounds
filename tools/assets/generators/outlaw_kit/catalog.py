"""Stable design keys of the outlaw organization kits and their LOD and texture budgets.

Recipes select a design by index; new designs are appended so published indices never move.
Organizations (Bandit City): Garra de Cinza `ash_claw`, Dente de Ferro `iron_fang`,
Coroa de Geada `frost_crown`; their variants are separate designs sharing one atlas.
"""

TEMPLATE = "env_outlaw_kit_v1"
ORGS = ("ashclaw", "ironfang", "frostcrown")
# design key: (LOD levels, lod0 atlas edge in px)
SPEC = {
    "wall": (3, 1024),
    "wall_corner": (3, 512),
    "wall_stone": (3, 1024),
    "watchtower": (3, 1024),
    "gate": (3, 1024),
    "gate_m": (3, 1024),
    "barricade_ashclaw": (2, 512),
    "barricade_ironfang": (2, 512),
    "barricade_frostcrown": (2, 512),
    "shelter": (2, 512),
    "tent_ashclaw": (3, 512),
    "tent_ironfang": (3, 512),
    "tent_frostcrown": (3, 512),
    "depot": (3, 1024),
    "stable": (3, 1024),
    "ruined_house": (3, 1024),
    "ruins": (3, 1024),
    "cart": (2, 512),
    "banner_ashclaw": (2, 512),
    "banner_ironfang": (2, 512),
    "banner_frostcrown": (2, 512),
    "hearth": (2, 512),
    "forge": (3, 512),
}
DESIGNS = tuple(SPEC)
