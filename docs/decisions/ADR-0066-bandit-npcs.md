# ADR-0066: Mounted Aggressive Bandit NPCs, Organizations, Alphas, and Bandit City

- **Status:** Accepted (Proposed stats, level bands, and spawn cadence subject to owner review)
- **Date:** 2026-12-07
- **Catalog revision:** `29` (`BANDIT_NPCS_REVISION`)
- **Wire protocol:** unchanged (`1.32`; appends public ordinals `45..=50`, zero snapshot byte growth)
- **Contracts:** `C005` (content catalog), `C007` (stable wire ordinals), `C012` (authoritative combat & aggression), `C021` (Red lawless stronghold)

## Context

The owner requested mounted, aggressive Bandit NPC packs with Alpha leaders, multiple level tiers, distinct criminal organizations, and a dedicated Bandit City.

## Decision

1. **Authoritative Mounted Bandit NPC Species (`BanditOrg`, `BanditProfile`):**
   - Three distinct original frontier outlaw organizations, each with a regular mounted raider and an Alpha pack boss (`elite_every_spawns`), aggressive `Temperament::Territorial`, proximity aggro (`9.5–11.5 m`), pack coordination (`alert_together`, `defend_kin`, `assist_companions`), melee + telegraphed mounted charges, and scaled XP/ground loot drops:
     - **Garra de Cinza (`ash_claw` / Ashclaw Raiders):** `bandit-raider` (ordinal `45`, Lv 6–15) & `bandit-raider-alpha` (ordinal `46`, Lv 12–16) mounted on Forest Raptors.
     - **Dente de Ferro (`iron_fang` / Ironfang Syndicate):** `bandit-pillager` (ordinal `47`, Lv 14–24) & `bandit-pillager-alpha` (ordinal `48`, Lv 20–25) mounted on Crimson Carnotaurus.
     - **Coroa de Geada (`frost_crown` / Frostfang Cartel):** `bandit-marauder` (ordinal `49`, Lv 22–30) & `bandit-marauder-alpha` (ordinal `50`, Lv 27–32) mounted on Armored Obsidian Carnotaurus.
2. **Bandit City (`bandit-city`, `online_id: 14`, `Cidade dos Bandidos`):**
   - Fortified `130 m × 130 m` Lawless Red stronghold (`biome: "scorched"`), framed by palisade walls, outlaw tavern, forge, armory, camp hearths, and stolen cargo crates.
   - Connected by `gateway_scorched_obsidian` portals to both `scorched-lands` and `ancient-highlands`.
   - Houses 4 mounted outlaw packs spanning all 3 organizations and escalating level bands (Lv 12–32) with Alpha leaders; additional roaming mounted bandit packs patrol `trail-forest-2`, `trail-forest-4`, `sand-desert`, and `frozen-desert`.
3. **Zero-bloat Client Presentation:**
   - The client detects `species.bandit()` in `game/scene/avatars.rs`, mounts the bandit onto its authored dinosaur rig (`raptor_forest`, `carnotaurus_crimson`, `carnotaurus_obsidian`) with `saddled = true`, `ridden = true`, faction weapon & armor, reusing `riders::equip` and `riders::pose` for full stride-synced mounted riding and weapon presentation.
   - `game/nameplates.rs` shows crimson outlaw nameplates with organization tag, Alpha diamond (`♦`), and level.
