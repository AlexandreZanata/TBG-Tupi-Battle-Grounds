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
EXTRAS = (
    "resource_farm", "plaza_beacon", "plaza_bench", "plaza_planter",
    # ECO07 productive establishments (ADR-0050); appended so earlier design indices never move.
    "forest_sawmill", "basalt_quarry", "highland_mine", "frontier_tannery", "fiber_workshop",
)
TEMPLATE = "env_explorer_city_v1"
