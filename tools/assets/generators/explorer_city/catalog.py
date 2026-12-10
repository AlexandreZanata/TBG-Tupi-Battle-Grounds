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
    # Grand Frontier Ranch district (ADR-0051); appended after ECO07 for the same reason.
    "ranch_gate", "ranch_palisade", "grand_ranch_hall", "ranch_pen_raptor", "ranch_pen_carnotaurus",
    "ranch_pen_ankylosaurus", "ranch_pen_parasaurolophus", "ranch_pen_triceratops", "ranch_nursery",
    "ranch_recovery", "ranch_training_ring", "ranch_plaque",
)
# ADR-0056 counters follow the extras so every published recipe keeps its design index.
COUNTERS = ("explorer_outfitter", "ancestral_armory")
# ADR-0065 icon-only district signposts (zero text) and new biome gateways; appended at tail.
SIGNS = (
    "sign_market",
    "sign_ranch",
    "sign_forge",
    "sign_farm",
    "sign_plaza",
    "sign_beginners",
)
BIOME_GATEWAYS = (
    "gateway_scorched_obsidian",
    "gateway_sand_sandstone",
    "gateway_frozen_glacier",
)
TITAN_PENS = (
    "ranch_pen_tyrannosaurus",
    "ranch_pen_brontosaurus",
)
ROAD_GATES = ("explorer_road_gate_east", "explorer_road_gate_west")
DESIGNS = BUILDINGS + EXTRAS + COUNTERS + SIGNS + BIOME_GATEWAYS + TITAN_PENS + ROAD_GATES
TEMPLATE = "env_explorer_city_v1"
