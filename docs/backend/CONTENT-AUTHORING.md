# TBG Origins — Backend Content Authoring Guide

This guide explains how the owner adds or tunes game content **declaratively without editing Rust code**, as long as the mechanic category is already supported by the backend engine.

All declarative backend content lives under `content/backend/`, versioned by `content/backend/manifest.json` with SHA-256 digests and cross-checked against `assets/registry.json`.

---

## 1. Add a New Item or Weapon (`content/backend/items/items.json`)

```json
{
  "id": "obsidian_spear",
  "version": 1,
  "category": "weapon",
  "rarity": "rare",
  "description": "Volcanic glass hunting spear forged in the Outer Forest.",
  "required_level": 3,
  "stackable": false,
  "max_stack": 1,
  "tradable": true,
  "base_value": 120,
  "max_durability": 100,
  "bind_policy": "bind_on_equip",
  "equip_slot": "main_hand",
  "stats": { "attack_power": 14, "defense": 0, "max_hp": 0, "move_bonus_pct": 0 },
  "icon_id": "icon_obsidian_spear",
  "visual_asset_id": "besta_tupi"
}
```

- Set `"stackable": true` and `"max_stack": 99` for materials/consumables (`max_durability: null`, `equip_slot: null`).
- `visual_asset_id` must exist in `assets/registry.json` (or start with `fixture_` for explicit placeholders).

---

## 2. Add a New Creature & Mini-Boss (`content/backend/creatures/creatures.json`)

```json
{
  "id": "forest_boar",
  "version": 1,
  "visual_asset_id": "capybara",
  "max_health": 55,
  "attack_damage": 9,
  "defense": 3,
  "speed_cm_per_tick": 14,
  "collision_radius_cm": 48,
  "experience_reward": 28,
  "behavior_profile": "defensive",
  "loot_table_id": "toxodon_common",
  "spawn_group": {
    "region_id": "outer-forest",
    "max_population": 6,
    "respawn_ticks": 400,
    "min_spacing_cm": 320,
    "compatible_species": ["capybara"],
    "exclusive_species": ["toxodon"],
    "mini_boss_every_spawns": 12,
    "mini_boss_id": "forest_boar_alpha"
  }
}
```

- The backend uses only authoritative numbers and `visual_asset_id`; replacing the 3D GLB never alters combat math or economy.

---

## 3. Add a Loot Table (`content/backend/loot_tables/loot_tables.json`)

Supported `mode` values: `"weighted_single"`, `"weighted_multi"` (with `rolls`), or `"independent"` (each entry's `weight` is a basis-point chance out of `10000`).

```json
{
  "id": "boar_common",
  "mode": "weighted_single",
  "rolls": 1,
  "guaranteed_currency": 2,
  "entries": [
    { "item_id": "toxodon_hide", "min_quantity": 1, "max_quantity": 2, "weight": 70 },
    { "item_id": "animal_bone", "min_quantity": 1, "max_quantity": 2, "weight": 25 },
    { "item_id": "rare_fossil", "min_quantity": 1, "max_quantity": 1, "weight": 5 }
  ]
}
```

---

## 4. Create an NPC Shop (`content/backend/shops/frontier_trader.json`)

```json
{
  "id": "frontier_trader",
  "version": 1,
  "region_id": "capital",
  "x_cm": 400,
  "z_cm": 200,
  "interact_range_cm": 500,
  "price_revision": 1,
  "entries": [
    { "item_id": "healing_herb", "buy_price": 15, "sell_price": 6, "stock": { "type": "unlimited" }, "required_level": 1 },
    { "item_id": "besta_tupi", "buy_price": 80, "sell_price": 32, "stock": { "type": "limited", "max": 20 }, "required_level": 1 }
  ]
}
```

Increment `price_revision` whenever prices change so stale client purchase requests are cleanly rejected (`PriceRevisionMismatch`).

---

## 5. Create a Crafting Recipe (`content/backend/crafting_recipes/recipes.json`)

```json
{
  "id": "frontier_weapon_recipe",
  "version": 1,
  "required_level": 1,
  "station_tag": "workbench",
  "coin_cost": 10,
  "inputs": [
    { "item_id": "wood", "quantity": 10 },
    { "item_id": "animal_bone", "quantity": 4 }
  ],
  "outputs": [
    { "item_id": "frontier_weapon", "quantity": 1 }
  ]
}
```

---

## 6. Define a Quest (`content/backend/quests/starter_quests.json`)

Supported objective types: `kill_creature`, `collect_item`, `deliver_item`, `visit_region`, `interact_with_npc`, `craft_item`.

```json
{
  "id": "hunt_meadow_toxodon",
  "version": 1,
  "title": "Clear the Wallow",
  "required_level": 1,
  "objectives": [
    { "kind": "kill_creature", "target_id": "toxodon", "required": 3 }
  ],
  "reward_xp": 120,
  "reward_currency": 25,
  "reward_items": [{ "item_id": "healing_herb", "quantity": 3 }]
}
```

---

## 7. Add a Region or Tune Balance
- **Regions**: Add region definitions in `content/regions/<id>.json` (and update region routing manifest for multi-region worlds). Collision/navigation geometry changes require safe character repositioning checks before live activation (`BE015-I02`).
- **Balance**: Adjust `content/backend/progression/levels.json`, `abilities/abilities.json`, item `stats`, or `loot_tables/` and bump the manifest revision.

---

## 8. Validate, Publish & Rollback Content

```bash
# 1. Validate schema, references, visual_asset_id links against assets/registry.json, and impact checks
cargo run -p tbg-world-backend --bin tbg-backend-admin -- validate-content \
  --content content/backend --assets assets/registry.json

# 2. Stage and activate a live content revision (zero server restart for compatible edits)
cargo run -p tbg-world-backend --bin tbg-backend-admin -- publish-content \
  --admin-url http://127.0.0.1:8788 --content content/backend --reason "Balance update"

# 3. Roll back to the previous validated revision
cargo run -p tbg-world-backend --bin tbg-backend-admin -- rollback-content \
  --admin-url http://127.0.0.1:8788 --target-revision <prev> --reason "Revert tuning"
```
