# Building and service directory

The map point is the accessible counter. The structure pivot and yaw are supplied separately by the region. Coordinates below use integer world centimeters. Each link describes its own public or private output, permissions, validation, persistence and retry conditions.

| Building | Asset | Counter X, Z | Resident | Availability |
| --- | --- | ---: | --- | --- |
| [Explorer Bank](services/bank.md) | `outpost_vault_a` | 1500, 1760 | Lídia | Personal vault |
| [Resource Market](services/npc-market.md) | `city_resource_market_a` | -3445, -300 | Davi | Buy, sell and barter available (ECO02) |
| [Weaponsmith Workshop](services/crafting.md) | `city_weapon_workshop_a` | 650, -3765 | Gael | Coming soon |
| [Frontier Forge](services/forge.md) | `city_frontier_forge_a` | -650, -3765 | Maíra | Refine, components and recipes available (ECO03) |
| [Mount Stable](services/mounts.md) | `outpost_stable_a` | 1550, -1190 | Nilo | Mounts |
| [Mount Artisan](services/mount-artisan.md) | `city_mount_artisan_a` | 2075, -3765 | Iraci | Coming soon |
| [Explorer Lodge](services/quests.md) | `outpost_lodge_a` | -1270, -1000 | Joana | Coming soon |
| [Clan Hall](services/clans.md) | `city_clan_hall_a` | -3945, -1850 | Raul | Coming soon |
| [Expedition Center](services/expeditions.md) | `city_expedition_center_a` | -3945, -3310 | Celina | Coming soon |
| [Player Market](services/player-market.md) | `city_player_market_a` | -3965, 850 | Bira | Coming soon |
| [Resource Farm](services/farming.md) | `city_resource_farm_a` | -1555, 3975 | Zélia | Farmers; buy, sell, barter and orders available (ECO07) |
| [Training Ground](services/training.md) | `city_training_ground_a` | 2110, 3875 | Rui | Coming soon |
| [Ancestral Museum](services/museum.md) | `city_ancestral_museum_a` | -3945, 2390 | Luzia | Coming soon |
| [Explorer Tavern](services/tavern.md) | `city_explorer_tavern_a` | 670, 3845 | Tadeu | Coming soon |
| [World Event Center](services/events.md) | `city_world_event_center_a` | -680, 3985 | Sol | Coming soon |
| [Frontier Apothecary](services/apothecary.md) | `city_frontier_apothecary_a` | -2100, -3765 | Alda | Coming soon |
| [Frontier Tannery](../economy/NPC-COMMERCE.md#regional-production-eco07) | `city_frontier_tannery_a` | -3550, -3765 | Inês | Buy, sell, barter and orders available (ECO07) |
| [Fiber Workshop](../economy/NPC-COMMERCE.md#regional-production-eco07) | `city_fiber_workshop_a` | -2665, 4300 | Jaci | Buy, sell, barter and orders available (ECO07) |
| [Grand Frontier Ranch](../decisions/ADR-0051-grand-frontier-ranch.md) | `city_grand_ranch_hall_a` | 0, -7350 | Tainá | Animals on show, mount trade and breeding coming soon (ADR-0051) |

The Grand Frontier Ranch district (ADR-0051) adds the ranch gate (`city_ranch_gate_a`), palisades (`city_ranch_palisade_a`), five species pens (`city_ranch_pen_*_a`), the training ring, recovery yard and breeding reserve (`city_ranch_training_ring_a`, `city_ranch_recovery_a`, `city_ranch_nursery_a`) and one plaque per exhibit slot (`city_ranch_plaque_a`). The pens are enclosures: their footprints are obstacles and visitors watch from the promenade.

Outside the capital, ECO07 (ADR-0050) places three productive establishments, each inside its own sanctuary: the Forest Sawmill (`wild_forest_sawmill_a`, Outer Forest, counter -3400, 1700, Caetano), the Basalt Quarry (`wild_basalt_quarry_a`, River Basin, -2250, 200, Bruna) and the Highland Iron Mine (`wild_highland_mine_a`, Ancient Highlands, -3150, 1900, Tobias).
