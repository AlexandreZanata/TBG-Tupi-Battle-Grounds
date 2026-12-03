# Weaponsmith Workshop

`weapon_workshop` serves the crafts district. The bench presents weapon categories and recipes. The live [Universal Crafting Core](../../economy/CRAFTING.md) (ECO03) already settles stackable recipes at counters. This workshop adds the next step: products that are individual item instances.

## Command and response

Bind a station to `weapon_workshop` (`service_id`) and give the weapon recipes `category: weapons`. Extend the workshop settlement to mint one `item_instances` row per product inside the same savepoint, and keep its id in the receipt so a replay returns the same weapon. Recipes may use forge components, such as `metal_fittings` once mining exists or `reinforced_bone_plate`. Upgrades and repairs target one owned instance by id.

## Authority and permissions

Resolve learned or level-gated recipes, station, inputs, funds, ownership and capacity server-side. The existing capital_workbench prototype has a historical position. Keep tools and UI previews free of ingredient debits.

## Persistence and acceptance

Commit all ingredient reservations, the wallet charge and the produced instance atomically. A replay must return the same output instance. A failed repair must leave durability and funds intact.

The implementation must also satisfy the [shared transaction and replay contract](../INTERACTION-ARCHITECTURE.md). [recipes.json](../../../content/backend/crafting_recipes/recipes.json) · [crafting.rs](../../../crates/tbg-world-backend/src/engine/crafting.rs) · [crafting.rs](../../../crates/tbg-world-backend/src/crafting.rs) · [equipment.rs](../../../crates/tbg-world-backend/src/equipment.rs)
