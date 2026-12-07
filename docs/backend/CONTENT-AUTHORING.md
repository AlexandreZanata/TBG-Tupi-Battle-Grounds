# TBG Origins — Unified Content Authoring Guide

How to add or tune dinos/mounts, weapons, mobs, and maps/regions using **only
JSON + migrations/publish**, with **zero Rust code changes** whenever the
mechanic already exists in `tbg-world-core`, `tbg-world-server`, and
`tbg-world-backend`. New gameplay values remain **Proposed** in
`docs/GAME-DESIGN.md` until validated in play.

## 0. Unified Namespace & Bundle Rules

TBG Origins uses **one logical ID namespace** across:

1. **World simulation catalog** (`content/catalog.json` + `content/{regions,mounts,creatures,attacks,rewards}/*.json`)
2. **Backend economy/progression catalog** (`content/backend/manifest.json` + `content/backend/**/*.json`)
3. **3D visual asset registry** (`assets/registry.json`)

Rules enforced automatically by `tbg-backend-admin validate-content --content content/backend --world-content content --assets assets/registry.json`:

- **Regions are kebab-case everywhere** (for example `capital`, `outer-forest`, `serra-dourada`). Every `region_id` used in `content/backend/` (creatures, shops, stations, events, `VisitRegion` quests, territories) MUST exist as a `kind: "region"` entry in `content/catalog.json`.
- **Canonical ID matching (`-` ↔ `_`)**: World simulation IDs (`besta-tupi`, `capybara-elder`) and backend economy/asset IDs (`besta_tupi`, `capybara_elder`) normalize via lowercase `-` → `_` so world fauna species and weapon blocks cross-validate deterministically against `content/backend/creatures/creatures.json` and `content/backend/items/items.json`.
- **World species ↔ backend loot/XP**: Every `species[].id` and `species[].elite.id` in `content/regions/<region>.json` MUST have a matching entry in `content/backend/creatures/creatures.json` assigned to the same `region_id`.
- **World weapon block ↔ backend weapon item**: Every `weapon` block in `content/mounts/*.json` (such as ADR-0028 `besta-tupi`) MUST match its backend `Weapon` entry in `items/items.json` (`damage_hp == attack_bonus`, `range_cm`, `cooldown_ticks`, `reload_ticks`).
- **Every `visual_asset_id`** across items, creatures, mounts, and territories MUST exist in `assets/registry.json`.
- **Backend manifest integrity**: `content/backend/manifest.json` records `schema_version: 1`, monotonically increasing `revision`, and `{path, bytes, sha256}` for all 10 bundle files:
  `items/items.json`, `abilities/abilities.json`, `creatures/creatures.json`,
  `loot_tables/loot_tables.json`, `shops/frontier_trader.json`,
  `crafting_recipes/recipes.json`, `quests/starter_quests.json`,
  `events/ancestral_hunt.json`, `territories/outer_forest_outpost.json`,
  `progression/levels.json`.
- **Never delete an `item_id`** that any live character, storage slot, market listing, or escrow still holds (`BE015-I01`); `publish-content` refuses it automatically.

---

## 1. Quick Recipes & Checklists (Zero Rust Code)

### A. Adding a New Dino / Mount

1. **Visual asset** (`assets/registry.json`): Register the mount model (e.g. `estegossauro_serra`) and optional fitted saddle (`estegossauro_saddle`), then verify with `python3 tools/assets/cli.py registry --check`.
2. **Backend mount species** (`content/backend/progression/levels.json` → `"mounts"`):

```json
{
  "species_id": "estegossauro_serra",
  "name": "Serra Stegosaurus",
  "unlock_level": 6,
  "evolution_xp_thresholds": [0, 600, 2000],
  "visual_asset_id": "estegossauro_serra"
}
```

3. **Optional mount saddle** (`content/backend/items/items.json` → `"items"`):

```json
{
  "id": "estegossauro_saddle",
  "name": "Serra Spiked Saddle",
  "category": "MountGear",
  "stackable": false,
  "max_stack": 1,
  "base_value": 260,
  "required_level": 6,
  "bind_policy": "BindOnEquip",
  "equip_slot": "MountSaddle",
  "max_durability": 220,
  "attack_bonus": 4,
  "defense_bonus": 14,
  "hp_bonus": 45,
  "speed_bonus_bps": 450,
  "visual_asset_id": "estegossauro_saddle",
  "placeholder_visual": false
}
```

4. *(Optional)* Add a crafting recipe in `crafting_recipes/recipes.json` or shop offer in `shops/frontier_trader.json`.
5. **Checklist**:
   - [ ] `visual_asset_id` registered in `assets/registry.json`
   - [ ] `species_id` unique and `evolution_xp_thresholds` strictly increasing (`[0, adult, alpha]`)
   - [ ] New numbers added as **Proposed** in `docs/GAME-DESIGN.md`
   - [ ] Backend `manifest.json` updated (`bytes`, `sha256`, bumped `revision`)
   - [ ] `validate-content --world-content content --assets assets/registry.json` passes
   - [ ] Published with `tbg-backend-admin publish-content`

---

### B. Adding a New Weapon

1. **Visual asset** (`assets/registry.json`): Register the weapon model (e.g. `lanca_serra`) on `socket_weapon_right` and run `python3 tools/assets/cli.py registry --check`.
2. **Backend weapon item** (`content/backend/items/items.json` → `"items"`):

```json
{
  "id": "lanca_serra",
  "name": "Lanca da Serra",
  "category": "Weapon",
  "stackable": false,
  "max_stack": 1,
  "base_value": 150,
  "required_level": 2,
  "bind_policy": "BindOnEquip",
  "equip_slot": "Weapon",
  "max_durability": 130,
  "attack_bonus": 12,
  "defense_bonus": 1,
  "hp_bonus": 0,
  "speed_bonus_bps": 100,
  "range_cm": 900,
  "cooldown_ticks": 24,
  "reload_ticks": 14,
  "visual_asset_id": "lanca_serra",
  "placeholder_visual": false
}
```

   *Note*: If this weapon is also referenced by a world mount's `"weapon"` block (like ADR-0028 `besta-tupi` in `content/mounts/starter-mount.json`), `damage_hp`, `range_cm`, `cooldown_ticks`, and `reload_ticks` MUST match identically.
3. **Crafting recipe** (`content/backend/crafting_recipes/recipes.json` → `"recipes"`):

```json
{
  "id": "craft_lanca_serra",
  "name": "Craft Lanca da Serra",
  "required_level": 2,
  "station_id": "capital_workbench",
  "inputs": [
    { "item_id": "wood", "qty": 4 },
    { "item_id": "animal_bone", "qty": 3 }
  ],
  "cost_tokens": 30,
  "output_item_id": "lanca_serra",
  "output_qty": 1,
  "upgrade_target_item_id": null
}
```

4. *(Optional)* Add an NPC shop offer in `shops/frontier_trader.json` (and increment `price_revision`) or loot drop in `loot_tables/loot_tables.json`.
5. **Checklist**:
   - [ ] `stackable: false`, `max_stack: 1`, `equip_slot: "Weapon"`, `max_durability > 0`
   - [ ] Positive `attack_bonus`, `range_cm`, `cooldown_ticks`, `reload_ticks` when `placeholder_visual: false`
   - [ ] If bound to a world mount `weapon` block, stats match 1:1
   - [ ] `visual_asset_id` exists in `assets/registry.json`
   - [ ] New numbers marked **Proposed** in `docs/GAME-DESIGN.md`
   - [ ] `manifest.json` refreshed & `validate-content --world-content content --assets assets/registry.json` passes

---

### C. Adding a New Mob / Creature

1. **Visual asset** (`assets/registry.json`): Register the mob asset (e.g. `serra_boar`) and verify with `python3 tools/assets/cli.py registry --check`.
2. **World region spawn** (`content/regions/<region-id>.json` → `"species"` and `"territories"`):

```json
{
  "id": "serra-boar",
  "temperament": "defensive",
  "step_cm": 7,
  "run_step_cm": 15,
  "footprint_half_extent_cm": 45,
  "body_half_length_cm": 72,
  "body_half_width_cm": 30,
  "max_hp": 45,
  "experience": 45,
  "companions": [],
  "attack": { "range_cm": 45, "damage_hp": 7, "cooldown_ticks": 30 },
  "tuning": {
    "graze_ticks": 80, "wander_ticks": 40, "flee_ticks": 0,
    "alarm_cm": 900, "pursue_ticks": 100, "aggro_cm": 0, "corpse_ticks": 60
  }
}
```

   Then add `{ "species": "serra-boar", "count": 4, "respawn_ticks": 300 }` to a territory in the same region and run `python3 scripts/refresh-content-catalog.py`.
3. **Backend loot table** (`content/backend/loot_tables/loot_tables.json` → `"loot_tables"`):

```json
{
  "id": "serra_boar_common",
  "mode": "WeightedSingle",
  "rolls": 1,
  "guaranteed": [{ "item_id": "animal_bone", "weight": 100, "min_qty": 1, "max_qty": 1 }],
  "entries": [
    { "item_id": "toxodon_hide", "weight": 70, "min_qty": 1, "max_qty": 2 },
    { "item_id": "rare_fossil", "weight": 10, "min_qty": 1, "max_qty": 1 }
  ]
}
```

4. **Backend creature entry** (`content/backend/creatures/creatures.json` → `"creatures"`):

```json
{
  "id": "serra_boar",
  "name": "Serra Wild Boar",
  "region_id": "serra-dourada",
  "spawn_group": "serra_ridge_pack",
  "max_hp": 95,
  "attack": 12,
  "defense": 5,
  "xp_reward": 45,
  "token_reward": 10,
  "loot_table_id": "serra_boar_common",
  "is_mini_boss": false,
  "respawn_seconds": 25,
  "visual_asset_id": "serra_boar"
}
```

5. **Checklist**:
   - [ ] World species ID (`serra-boar`) matches backend creature ID (`serra_boar`) under canonical normalization
   - [ ] World region and backend `region_id` match identically (kebab-case)
   - [ ] `loot_table_id` exists and every drop `item_id` exists in `items.json`
   - [ ] `visual_asset_id` exists in `assets/registry.json`
   - [ ] `python3 scripts/refresh-content-catalog.py --check` and `validate-content --world-content content --assets assets/registry.json` pass

---

### D. Adding a New Map / Region

Adding a brand-new map requires **zero Rust code** (BE25 Decision 3).

1. **Create world region JSON** (`content/regions/serra-dourada.json`):

```json
{
  "schema_version": 1,
  "id": "serra-dourada",
  "bounds": { "min_x_cm": -4000, "min_z_cm": -4000, "max_x_cm": 4000, "max_z_cm": 4000 },
  "default_spawn_pad": "serra-arrival",
  "obstacles": [],
  "spawn_pads": [
    {
      "id": "serra-arrival",
      "role": "arrival",
      "bounds": { "min_x_cm": -200, "min_z_cm": -200, "max_x_cm": 200, "max_z_cm": 200 }
    },
    {
      "id": "serra-ridge",
      "role": "herd_home",
      "bounds": { "min_x_cm": 1200, "min_z_cm": 1000, "max_x_cm": 1600, "max_z_cm": 1400 }
    }
  ],
  "passages": [
    {
      "id": "capital-return",
      "trigger": { "min_x_cm": -3800, "min_z_cm": -200, "max_x_cm": -3400, "max_z_cm": 200 },
      "destination_region": "capital",
      "destination_pad": "capital-arrival"
    }
  ],
  "water": [],
  "species": [],
  "territories": []
}
```

2. **Connect a passage** from an existing region (for example `content/regions/capital.json` → `"passages"`) targeting `"destination_region": "serra-dourada"`, `"destination_pad": "serra-arrival"`.
3. **Refresh world catalog manifest**:

```bash
python3 scripts/refresh-content-catalog.py
python3 scripts/refresh-content-catalog.py --check
```

4. **Reference the new kebab-case `region_id`** (`"serra-dourada"`) in any backend creatures, shops, crafting stations, events, quests, or territories, and update `content/backend/manifest.json`.
5. **Validate & migrate** (registers the new region automatically in `tbg_origins.regions` and `tbg_origins.region_ownership`):

```bash
cargo run --locked -p tbg-world-backend --bin tbg-backend-admin -- validate-content \
  --content content/backend --world-content content --assets assets/registry.json

# On the host (migrator role):
# 1) Rebind updated world catalog digest (ADR-0024):
tbg-world-server rebind-catalog <OLD_CATALOG_JSON_SHA256>
# 2) Seed region_ownership & sync item_definitions (idempotent):
tbg-backend-admin cutover --apply --content content/backend
# 3) Publish backend revision & notify running workers over UDS:
tbg-backend-admin publish-content --content content/backend --assets assets/registry.json \
  --reason "add serra-dourada region" \
  --worker-uds /run/tbg-origins/worker-a.sock
```

---

## 2. Schema Reference (Backend Bundle)

- **Items (`items/items.json`)**: Categories `Resource`, `Consumable`, `Equipment`, `Weapon`, `MountGear`, `QuestItem`, `CurrencyItem`, `RareCollectible`. Slots `Weapon`, `Head`, `Chest`, `Legs`, `Hands`, `Feet`, `Accessory1`, `Accessory2`, `MountSaddle`, `MountArmor`. `bind_policy`: `None` (default), `BindOnPickup`, `BindOnEquip` (only non-stackable; `BindOnEquip` requires `equip_slot`). Non-placeholder `Weapon` items require positive `attack_bonus`, `range_cm`, `cooldown_ticks`, `reload_ticks`, `max_durability`.
- **Abilities (`abilities/abilities.json`)**: `consumable_item_id` (optional) must reference a `Consumable` item. Damage scales by `damage_multiplier_bps / 10_000`.
- **Creatures (`creatures/creatures.json`)**: `region_id` (kebab-case), `loot_table_id` must exist, `max_hp > 0`, `token_reward >= 0`.
- **Loot Tables (`loot_tables/loot_tables.json`)**: Modes `WeightedSingle`, `WeightedMulti` (`rolls >= 1`), `Independent` (percent roll `1..=100 <= weight`). Every item must exist in `items.json`.
- **NPC Shops (`shops/frontier_trader.json`)**: `region_id` (kebab-case), `initial_stock: null` means unlimited, `sell_multiplier_bps <= 10_000`. Increment `price_revision` whenever prices change.
- **Crafting (`crafting_recipes/recipes.json`)**: Holds `"stations"` (`region_id`, `x_cm`, `z_cm`, `interaction_radius_cm`) and `"recipes"`. The server derives station proximity from the character's authoritative position (clients never send `station_id`). `upgrade_target_item_id` (when set) must exist and be non-stackable.
- **Quests (`quests/*.json`, `quests/meta.json`)**: Chronicles of the Frontier (`ADR-0067`), 32 objective kinds; see [section 4](#4-chronicles-quests).
- **Events & Territories (`events/ancestral_hunt.json`, `territories/outer_forest_outpost.json`)**: Kebab-case `region_id`, `duration_seconds > 0`, `pvp_enabled_by_default: false` unless PvP is explicitly desired.
- **Progression (`progression/levels.json`)**: `market_fee_bps <= 2_500`, consecutive `levels` starting at 1 with strictly increasing `min_xp`, and `mounts` (first entry is the starter mount).

## 3. Validate, Publish & Roll Back Commands

```bash
# 1. Cross-validate backend bundle + world catalog + 3D asset registry:
tbg-backend-admin validate-content \
  --content content/backend \
  --world-content content \
  --assets assets/registry.json

# 2. Publish a higher revision (migrator role writes content_revisions + item_definitions + admin_audit_logs,
#    then notifies active workers over UDS):
TBG_ORIGINS_MIGRATOR_URL=... tbg-backend-admin publish-content \
  --content content/backend \
  --assets assets/registry.json \
  --reason "balance update rev 2" \
  --worker-uds /run/tbg-origins/worker-a.sock

# 3. Roll back to an older previously-active revision (migrator role + worker UDS notify):
TBG_ORIGINS_MIGRATOR_URL=... tbg-backend-admin rollback-content \
  --to-revision 1 \
  --reason "revert rev 2 tuning" \
  --worker-uds /run/tbg-origins/worker-a.sock
```

## 4. Chronicles Quests

Chronicles of the Frontier (`ADR-0067`) quests live in `content/backend/quests/`. There is one JSON file per chapter
or concern, each shaped `{"quests": [...]}`, plus `meta.json`. The service overview is in
[docs/city/services/quests.md](../city/services/quests.md), and the generated quest list is in
[docs/city/CHRONICLES-CATALOG.md](../city/CHRONICLES-CATALOG.md).

### Adding or changing a quest

1. Pick the file:
   - main chapters: `chNN_*.json`;
   - side quests: `side_city.json` or `side_frontier.json`;
   - contracts: `contracts_daily.json` or `contracts_weekly.json`.

   A new file must be listed in `content/backend/manifest.json`, which `scripts/refresh-backend-manifest.py`
   rewrites.
2. Ids:
   - Quest ids are permanent: 3–48 characters of `[a-z0-9_]`.
   - Step and objective ids are local to the quest and at most 32 characters.
   - Progress is stored under objective ids, so never rename one that has shipped. Bump `revision` when the
     structure changes.
3. Texts are bilingual (`pt_br` first-class, idiomatic `en_us`). Limits:
   - title 60;
   - summary 240;
   - each dialogue line (`offer`, `active`, `ready`, `done`) 280;
   - objective 160;
   - step title 120.
4. NPCs are settlement resident ids (`resident-…`). The giver and the turn-in must belong to a service with the
   `quests` capability. Every quest host must offer at least one live quest.
5. Targets follow the table in the service doc:
   - places, buildings and passages need an objective `region`;
   - kill targets must spawn in that region;
   - `guaranteed_drop_from` needs a creature whose loot table holds the item.
6. Every quest needs at least one waypoint (`npc`, `place`, `territory`, `passage` or a walkable `point`). It must
   lie in the objective's region.
7. Declare the honest risk notice: the highest tier among waypoints, places and the most lenient spawn of each kill
   target. A red tier must be declared `lawless`.
8. Rewards:
   - coins stay within the difficulty ceiling (10/40/90/200/400/800);
   - a quest with a UI-only objective pays at most 15;
   - trust grants are 1–25 points;
   - titles must exist in `meta.json`;
   - **no quest pays experience**.
9. Chapters: the first main quest of a chapter must require the last main quest of the previous chapter.
10. Contracts:
    - They need `repeat` `daily` or `weekly`, a matching category and a `pool`.
    - They are never abandonable.
    - The best draw (the highest coin templates filling every slot) must stay under the period cap in `meta.json`.
11. Use `availability: "prepared"` for quests whose mechanic is not live yet (for example `evolve_mount`). A live
    quest may not require one, and a contract may not be prepared.

### Validate

```bash
python3 scripts/refresh-backend-manifest.py          # after adding or editing quest files (no --bump in a branch)
python3 scripts/refresh-backend-manifest.py --check
python3 scripts/chronicles-catalog-report.py         # regenerate docs/city/CHRONICLES-CATALOG.md
python3 scripts/chronicles-catalog-report.py --check
cargo test -p tbg-world-backend --test chronicles_engine --test chronicles_world -j2
```

`BackendCatalog::load_from_dir` runs `chronicle_problems()`, and the server refuses a catalog with problems.
`validate_against_world_and_assets` (also run by `tbg-backend-admin validate-content`) adds the world checks.
Their error lists every problem as `quest_id: message`.
