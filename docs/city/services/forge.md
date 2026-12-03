# Frontier Forge

`frontier_forge` serves the crafts district. The forge previews ore refinement, fittings and recipes. Its furnace and anvil have no live crafting action.

## Command and response

Extend the current station/recipe map with approved refining recipes and the forge counter. Submit the existing crafting transaction shape and return consumed ore, delivered ingots or components and their resulting inventory revision.

## Authority and permissions

Check proximity, furnace-compatible recipe, quantity, material quality where defined and capacity for all outputs. Bind final output to the server recipe and include any approved cost in the quote.

## Persistence and acceptance

Reuse the workshop reservation and receipt path. Two simultaneous attempts against one ore stack must not overconsume. Acceptance needs a real forge craft, a duplicate operation and a denied wrong-station operation.

The implementation must also satisfy the [shared transaction and replay contract](../INTERACTION-ARCHITECTURE.md). [recipes.json](../../../content/backend/crafting_recipes/recipes.json) · [crafting.rs](../../../crates/tbg-world-backend/src/engine/crafting.rs) · [reservations.rs](../../../crates/tbg-world-backend/src/inventory/reservations.rs)
