# Frontier Apothecary

`frontier_apothecary` serves the crafts district. The counter previews buying and preparing supplies. Healing herb and stamina tonic already have backend item IDs and shop offers. Origins has no live apothecary consumption or recovery command.

## Command and response

Quote approved items through the shop or brew an existing consumable recipe via crafting. A future use command identifies an owned stack, target if permitted and revision. Return the consumed quantity and timed effect receipt.

## Authority and permissions

Check living target, cooldown, stacking rules, inventory, purchase quote and approved amount. Derive healing or stamina restoration on the server and cap by authoritative stats.

## Persistence and acceptance

Commit item consumption alongside the effect. Persist any durable cooldown deadline with the receipt. A repeated use or reconnect must not restore resources twice.

The implementation must also satisfy the [shared transaction and replay contract](../INTERACTION-ARCHITECTURE.md). [items.json](../../../content/backend/items/items.json) · [frontier_trader.json](../../../content/backend/shops/frontier_trader.json) · [crafting.rs](../../../crates/tbg-world-backend/src/engine/crafting.rs) · [combat_rules.rs](../../../crates/tbg-world-backend/src/combat_rules.rs)
