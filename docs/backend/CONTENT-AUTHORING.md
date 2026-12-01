# TBG Origins — Backend Content Authoring Guide

How to add or tune backend content without editing Rust, as long as the
mechanic already exists in `crates/tbg-world-backend`. The backend catalog is
not yet used by the live preview server or any player-facing binary
([STATUS](STATUS.md)); edits here change what `tbg-backend-admin`, the tests
and the capacity benchmark load. New values stay **Proposed** until measured
in play.

## 0. Bundle Rules

- The bundle is `content/backend/`, described by `content/backend/manifest.json`
  (`schema_version` must be `1`, `revision`, and one `{path, bytes, sha256}`
  entry per file). The loader refuses a path with `..` or an absolute path, a
  size or SHA-256 that differs from the manifest, and a missing file.
- The loader parses exactly these files, so new content goes into them; a new
  file name or a new mechanic needs a code change:
  `items/items.json`, `abilities/abilities.json`, `creatures/creatures.json`,
  `loot_tables/loot_tables.json`, `shops/frontier_trader.json`,
  `crafting_recipes/recipes.json`, `quests/starter_quests.json`,
  `events/ancestral_hunt.json`, `territories/outer_forest_outpost.json`,
  `progression/levels.json`.
- After editing a file, update its `bytes` (`wc -c`) and `sha256`
  (`sha256sum`) in the manifest and raise `revision`. No script does this for
  the backend bundle.
- JSON keys are exactly the Rust field names; enum values are the Rust variant
  names (`"Weapon"`, `"WeightedSingle"`, `"KillCreature"`, `"Accessory1"`).
  Fields not listed below are ignored.
- IDs must be unique per file. Region ids (`"capital"`, `"outer_forest"`) are
  plain strings matched only inside the backend; they are not checked against
  `content/regions/`.

## 1. Item (`items/items.json`)

```json
{
  "id": "obsidian_spear",
  "name": "Obsidian Spear",
  "category": "Weapon",
  "stackable": false,
  "max_stack": 1,
  "base_value": 120,
  "required_level": 3,
  "equip_slot": "Weapon",
  "max_durability": 100,
  "attack_bonus": 14,
  "defense_bonus": 0,
  "hp_bonus": 0,
  "speed_bonus_bps": 0,
  "visual_asset_id": "fixture_orientation_probe",
  "placeholder_visual": true
}
```

- Categories: `Resource`, `Consumable`, `Equipment`, `Weapon`, `MountGear`,
  `QuestItem`, `CurrencyItem`, `RareCollectible`. Slots: `Weapon`, `Head`,
  `Chest`, `Legs`, `Hands`, `Feet`, `Accessory1`, `Accessory2`,
  `MountSaddle`, `MountArmor`.
- Checked: `base_value >= 0`, `required_level >= 1`; a non-stackable item has
  `max_stack = 1`, a stackable one `max_stack >= 1`; `Weapon`, `Equipment`
  and `MountGear` must be non-stackable with an `equip_slot` and
  `max_durability > 0`; `bind_policy` (`None`, `BindOnPickup`, `BindOnEquip`,
  default `None`) is allowed only on non-stackable items and `BindOnEquip`
  requires an `equip_slot`.
- `equip_slot`, `max_durability`, the bonuses and `heal_amount` default to
  empty or `0`. `placeholder_visual` is informational; nothing reads it.
- `visual_asset_id` must be a key of `assets/registry.json` when you run
  `validate-content --assets`. No prefix is special: the current weapons use
  the registry entry `fixture_orientation_probe` as a placeholder.

## 2. Ability (`abilities/abilities.json`)

```json
{
  "id": "healing_draught",
  "name": "Healing Draught",
  "cooldown_ms": 8000,
  "cast_time_ms": 0,
  "range_cm": 0,
  "damage_multiplier_bps": 0,
  "heal_amount": 45,
  "consumable_item_id": "healing_herb",
  "requires_pvp_territory": false
}
```

A `consumable_item_id` must be a `Consumable` item; one unit is consumed per
use. Damage is `attack × damage_multiplier_bps / 10_000`. `cast_time_ms` and
`range_cm` are stored but not enforced by the engine.

## 3. Creature (`creatures/creatures.json`)

```json
{
  "id": "forest_boar",
  "name": "Forest Boar",
  "region_id": "outer_forest",
  "spawn_group": "forest_graze_pack",
  "max_hp": 55,
  "attack": 9,
  "defense": 3,
  "xp_reward": 28,
  "token_reward": 4,
  "loot_table_id": "capybara_common",
  "is_mini_boss": false,
  "respawn_seconds": 20,
  "visual_asset_id": "capybara"
}
```

Checked: `loot_table_id` exists, `max_hp > 0`, `token_reward >= 0`. Kill
rewards use `xp_reward`, `token_reward` and the loot table. The backend does
not spawn or simulate creatures: `spawn_group`, `max_hp`, `attack`,
`defense`, `is_mini_boss` and `respawn_seconds` are stored but unused, and the
live preview's creatures come from its own `content/creatures/`.

## 4. Loot Table (`loot_tables/loot_tables.json`)

```json
{
  "id": "boar_common",
  "mode": "WeightedSingle",
  "rolls": 1,
  "guaranteed": [],
  "entries": [
    { "item_id": "toxodon_hide", "weight": 70, "min_qty": 1, "max_qty": 2 },
    { "item_id": "animal_bone", "weight": 25, "min_qty": 1, "max_qty": 2 },
    { "item_id": "rare_fossil", "weight": 5, "min_qty": 1, "max_qty": 1 }
  ]
}
```

- `WeightedSingle`: one pick by relative weight. `WeightedMulti`: `rolls`
  picks (at least 1). `Independent`: each entry drops when a roll of 1..=100
  is at most its `weight`, so `weight` is a percent chance (values above 100
  act as 100).
- `guaranteed` entries always drop. Every entry needs a known item,
  `min_qty >= 1`, `max_qty >= min_qty` and `weight >= 1`.

## 5. NPC Shop (`shops/frontier_trader.json`)

```json
{
  "id": "frontier_trader",
  "name": "Capital Frontier Quartermaster",
  "region_id": "capital",
  "x_cm": 1200,
  "z_cm": 800,
  "interaction_radius_cm": 600,
  "price_revision": 1,
  "sell_multiplier_bps": 5000,
  "offers": [
    { "item_id": "healing_herb", "buy_price": 15, "initial_stock": null },
    { "item_id": "besta_tupi", "buy_price": 80, "initial_stock": 10 }
  ]
}
```

- `initial_stock: null` is unlimited. Republishing or rolling back never
  refills limited stock that was sold.
- Players sell stackable, non-quest items for
  `max(1, floor(base_value × sell_multiplier_bps / 10_000))` each
  (`sell_multiplier_bps <= 10_000`).
- Raise `price_revision` (at least 1) whenever prices change, so a purchase
  sent with the old revision fails with `PriceRevisionMismatch`.

## 6. Crafting Stations & Recipes (`crafting_recipes/recipes.json`)

The file holds both `"stations"` (`CraftingStationDef { id, name, region_id,
x_cm, z_cm, interaction_radius_cm }`) and `"recipes"`:

```json
{
  "id": "frontier_weapon_recipe",
  "name": "Craft Frontier Bone Carbine",
  "required_level": 1,
  "station_id": "capital_workbench",
  "inputs": [
    { "item_id": "wood", "qty": 4 },
    { "item_id": "animal_bone", "qty": 3 }
  ],
  "cost_tokens": 20,
  "output_item_id": "frontier_weapon",
  "output_qty": 1,
  "upgrade_target_item_id": null
}
```

Inputs must be stackable items (at least one, `qty >= 1`); `cost_tokens >= 0`
is burned. When `station_id` is set, it must reference an entry in `"stations"`,
and the server verifies that the character is in that station's `region_id`
within `interaction_radius_cm` (clients never send `station_id`). With
`upgrade_target_item_id` set, it must reference an existing non-stackable item
and the recipe raises the caller's chosen instance of that item by one upgrade
level (maximum 15) instead of minting the output.

## 7. Quest (`quests/starter_quests.json`)

```json
{
  "id": "hunt_meadow_toxodon",
  "name": "Clear the Wallow",
  "min_level": 1,
  "objectives": [
    { "kind": "KillCreature", "target_id": "toxodon", "required_count": 3 }
  ],
  "reward_xp": 120,
  "reward_tokens": 25,
  "reward_items": [{ "item_id": "healing_herb", "qty": 3 }]
}
```

Objective kinds: `KillCreature` (target must exist in `creatures.json`),
`CollectItem` / `DeliverItem` (target must exist in `items.json`),
`VisitRegion` (target must be a known catalog region), `InteractWithNpc`
(target must exist in `shops`), `CraftItem` (target must exist in `items.json`
and be produced by a recipe). Nothing emits the events for `DeliverItem` and
`VisitRegion` yet, so avoid them in quests meant to be completable. At least
one objective (`required_count >= 1`); `reward_tokens >= 0`; reward items must
exist.

## 8. World Event (`events/ancestral_hunt.json`) and Territory (`territories/outer_forest_outpost.json`)

```json
{
  "id": "ancestral_hunt",
  "name": "Ancestral Toxodon Surge",
  "region_id": "outer_forest",
  "duration_seconds": 900,
  "min_participation_points": 1,
  "reward_xp": 180,
  "reward_tokens": 60,
  "reward_items": [{ "item_id": "rare_fossil", "qty": 1 }]
}
```

```json
{
  "id": "outer_forest_outpost",
  "name": "Outer Forest Watchpoint",
  "region_id": "outer_forest",
  "control_points_required": 100,
  "min_guild_members": 2,
  "pvp_enabled_by_default": false,
  "visual_asset_id": "forest_tree_a"
}
```

Events need `duration_seconds > 0` and `reward_tokens >= 0`. Keep
`pvp_enabled_by_default` `false` unless PvP in that region is a product
decision.

## 9. Progression and Balance (`progression/levels.json`)

Holds `max_characters_per_account`, `default_inventory_slots`,
`max_inventory_slots`, `default_storage_slots`, `max_pending_rewards`,
`market_fee_bps` (at most `2_500`), `mounts` (`species_id`, `name`,
`unlock_level`, `evolution_xp_thresholds`, `visual_asset_id`) and `levels`
(`level`, `min_xp`, `base_hp`, `base_attack`, `base_defense`). Levels must
start at 1, be consecutive and have strictly increasing `min_xp`. The first
mount listed is every new character's starter mount. The account character
limit actually enforced is `AuthConfig::max_characters_per_account`, not this
field.

## 10. Validate, Publish & Roll Back

```bash
# Schema, manifest digests, references and visual_asset_id links.
cargo run -p tbg-world-backend --bin tbg-backend-admin -- validate-content \
  --content content/backend --assets assets/registry.json
```

`validate-content` prints the revision, the manifest SHA-256 and a count per
table, and with `--assets` the number of visual references checked.

Publishing and rolling back exist only as engine methods:
`BackendEngine::admin_publish_content` (stages an in-memory candidate with a
higher revision than any staged before, recomputes its digest, refuses to
drop an item still held by any character, listing or escrow, and activates
it) and `admin_rollback_content` (only to an older, previously active
revision). Both need the Admin role and a reason, write an audit entry and a
receipt, and are refused while operations are pinned to the active revision.
They do not re-check `assets/registry.json`. **Planned**: an admin route or
`tbg-backend-admin` command to call them; until then a content change reaches
the backend only by editing the bundle and restarting whatever loads it.
