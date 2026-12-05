"""Stable Asset Factory recipe keys for Explorer City architecture."""

BUILDINGS = (
    "resource_market",
    "weapon_workshop",
    "frontier_forge",
    "mount_artisan",
    "clan_hall",
    "expedition_center",
    "player_market",
    "training_ground",
    "ancestral_museum",
    "explorer_tavern",
    "world_event_center",
    "frontier_apothecary",
)
EXTRAS = ("resource_farm", "plaza_beacon", "plaza_bench", "plaza_planter")
# ADR-0048 counters follow the extras so every published recipe keeps its design index.
COUNTERS = ("explorer_outfitter", "ancestral_armory")
DESIGNS = BUILDINGS + EXTRAS + COUNTERS
TEMPLATE = "env_explorer_city_v1"
