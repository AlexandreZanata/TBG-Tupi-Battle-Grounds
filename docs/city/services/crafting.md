# Weaponsmith Workshop

`weapon_workshop` serves the crafts district. The bench presents weapon categories and recipes. The backend crafting engine already derives nearby stations and validates recipe inputs.

## Command and response

Bind this bench to the existing weapon recipes. Accept a craft, upgrade or repair request with recipe, owned item instance if relevant, quantity and inventory revision. Return the crafting receipt and updated instance or material stacks.

## Authority and permissions

Resolve learned or level-gated recipes, station, inputs, funds, ownership and capacity server-side. The existing capital_workbench prototype has a historical position. Keep tools and UI previews free of ingredient debits.

## Persistence and acceptance

Commit all ingredient reservations, the wallet charge and the produced instance atomically. A replay must return the same output instance. A failed repair must leave durability and funds intact.

The implementation must also satisfy the [shared transaction and replay contract](../INTERACTION-ARCHITECTURE.md). [recipes.json](../../../content/backend/crafting_recipes/recipes.json) · [crafting.rs](../../../crates/tbg-world-backend/src/engine/crafting.rs) · [crafting.rs](../../../crates/tbg-world-backend/src/crafting.rs) · [equipment.rs](../../../crates/tbg-world-backend/src/equipment.rs)
