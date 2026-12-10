# ADR-0065: World Expansion — Square Explorer City, Beginners' City, Five Trail Forests, Scorched Badlands, and Portal-Only Deserts

> ADR-0076 supersedes the portal network and connects both deserts by road. [Island routes](ADR-0076-continuous-island.md)

- **Status:** Accepted (Proposed tuning values subject to owner review)
- **Date:** 2026-12-07
- **Catalog revision:** `28` (`WORLD_EXPANSION_REVISION`)
- **Wire protocol:** unchanged (`1.32`)
- **Contracts:** `C005` (content catalog), `C014` (climate & world topology), `C015` (durable placement/rebind safety), `C021` (safe zones & frontier risk tiers)

## Context

The owner requested a major expansion of the Origins world using the general outward-hub-to-escalating-trail concept of *Dino Storm* while keeping every name, layout, creature, and visual asset 100% original to TBG Origins:

1. **Explorer City (`capital`)**: More than double its previous area (`88.5 m × 145.5 m = 12,877 m²`) and **square**, with plantations, small ambient/peaceful mobs, districts marked by **icon-only signposts (zero text)**, 100% Green Safe Zone, and the young capybara pen moved out.
2. **Beginners' City (`beginners-city`)**: A new safe starting town with **no portals**, linked directly by open road to Explorer City, housing the relocated **young capybara pen (`capybara-juvenile`)** and starter training yards.
3. **Five progressive trail forests**: Connected along a frontier trail with monotonically rising creature levels and escalating risk tiers.
4. **Scorched Badlands (`scorched-lands`), Sand Desert (`sand-desert`), and Frozen Desert (`frozen-desert`)**: Distinct biomes with Asset Factory biome gateways and surface/flora palettes; **both deserts reachable exclusively via portals**.

## Decision

1. **Square Explorer City (`180 m × 180 m = 32,400 m²`, `2.52×` old area):**
   - Bounds expanded to `[-8000..10000] × [-10000..8000]` cm — a strict superset of the previous `[-5350..3500] × [-9350..5200]` cm city and Revision 13 `[-3500..3500]²` core, preserving every previously legal saved coordinate in place during rebind (`C015`).
   - 100% Green Safe Zone (`C021-I05`).
   - Relocates `capybara-juvenile` and its pen out of `capital` into `beginners-city`.
   - Adds a dedicated East/Southeast Agricultural Quarter (`city_resource_farm_a` plots, crates, planters, irrigation pond outside Revision 13), peaceful Level 1–2 city critters (`gasparinisaura`, `bauruemys`, `jakapil`), and **6 Asset Factory icon-only district signposts (`city_sign_*_a`)** bearing pure sculpted 3D relief emblems with zero text.
2. **Typed passages (`PassageKind::Portal | Road`) and Biome Tag (`RegionBiome`):**
   - `PassageKind::Road` marks direct open-road crossings (`capital` <-> `beginners-city`), suppressing portal monuments, energy veils, and fallback blue squares on the client.
   - `PassageKind::Portal` marks ancestral portal crossings; every portal across all 13 regions is dressed in `assets/presentation/gateways.json` with either `ancestral_gateway_ruin` or the three new Asset Factory biome gateways (`gateway_scorched_obsidian`, `gateway_sand_sandstone`, `gateway_frozen_glacier`).
   - `RegionBiome` (`Frontier`, `Scorched`, `SandDesert`, `FrozenDesert`) drives cached GPU terrain shader tints (`terrain.wesl` `biome_tint`, leaving `Frontier` bit-identical), procedural biome flora/rock walls, and tactical map relief palettes.
3. **Authoritative 13-Region World Graph (`online_id` 1..=13):**
   - `1` `capital` (`Cidade dos Exploradores`, Green) <-> Road <-> `5` `beginners-city` (`Cidade dos Iniciantes`, Green, 0 portals)
   - `1` `capital` -> Portal -> `2` `outer-forest` -> `3` `river-basin` -> `4` `ancient-highlands`
   - `2` `outer-forest` -> Portal trail -> `6` `trail-forest-1` (Lv 3–6) -> `7` `trail-forest-2` (Lv 6–9) -> `8` `trail-forest-3` (Lv 9–13) -> `9` `trail-forest-4` (Lv 13–17) -> `10` `trail-forest-5` (Lv 17–22) -> `11` `scorched-lands` (Lv 21–26, Scorched)
   - `1` `capital` <-> Portal ONLY <-> `12` `sand-desert` (Lv 18–24, Sand Desert)
   - `1` `capital` <-> Portal ONLY <-> `13` `frozen-desert` (Lv 22–28, Frozen Desert)
4. **Shared species with stable wire ordinals:**
   - Existing authored species may inhabit multiple regions with per-territory level overrides in `content/genetics/genetics.json` while `public_definitions` deduplicates and preserves all released wire ordinals (`C007`).

## Consequences

- `Catalog` byte limit for `regions/*.json` raised from `64 KiB` to `128 KiB`, `MAX_OBSTACLES` to `128`, `MAX_STRUCTURES` to `192`, `MAX_SPAWN_PADS` to `24`, `MAX_MAP_PLACES` to `48`.
- `tools/world/generate_expansion.py` regenerates the expansion deterministically alongside `scripts/refresh-content-catalog.py --revision 28`.
- Server capacity with 13 regions must continue meeting the `<= 8.75 ms` crowded owner p99 tick budget.
