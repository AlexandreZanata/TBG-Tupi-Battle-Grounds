# Weaponsmith Workshop

`weapon_workshop` serves the crafts district: Gael, the weaponsmith, at the Oficina do Armeiro. Its tabs are **Fabricar**, **Aprimorar** and **Reparar**. It is integrated (ECO04, [ADR-0039](../../decisions/ADR-0039-individual-weapons.md)) on the [Universal Crafting Core](../../economy/CRAFTING.md). The [individual equipment guide](../../economy/EQUIPMENT.md) has the full rules.

## Command and response

The counter is bound to station `capital_armory` (`service_id: weapon_workshop`, `max_batch: 1`, `max_upgrade: 3`).

A request is `Craft { revision, catalog, action }`. Any refusal consumes nothing. The actions are:

- **`Inspect`:** returns the private `CraftView`:
  - the weapon recipes with the model's profile and durability;
  - the materials the player holds and the wallet;
  - every carried weapon (`services`) with its card and the exact upgrade and repair quotes.
- **`Craft { recipe, batch: 1 }`:** mints one weapon instance into the belt, or the bank vault when the belt is full.
- **`Upgrade { instance }`:** raises one carried weapon by a level.
- **`Repair { instance }`:** restores one carried weapon to full durability.
- **`Receipt` / `History`:** work anywhere.

Refusals: `NotOwned`, `MaxLevel`, `NotDamaged`, `MissingItems`, `InsufficientFunds`, `InventoryFull`, `Unavailable`, `RecipeChanged`, `BatchTooLarge`, `Stale`, `Conflict`.

## Authority and permissions

- The authority checks that the living character reaches the counter for every craft, upgrade and repair; nothing settles remotely.
- Only the owner's own carried, unreserved instance can be serviced. A weapon in the bank must be withdrawn first.
- Recipes need no human level, and no mount is required.
- Firearm recipes await an ore source.
- The worker prototype's `capital_workbench` recipes keep their historical position and are not served here.

## Persistence and acceptance

- **One transaction.** Live wear is applied first. Inputs, the coin cost (monetary core, `SystemFeeSink`), the instance (minted, upgraded or repaired), the receipt with the instance and the `crafting.completed` event commit together.
- **Replays.** A replay returns the same receipt and weapon, and other terms conflict.
- **What it proves.** The contract [`weaponsmith_pg`](../../../crates/tbg-world-server/tests/weaponsmith_pg.rs) shows the conversion, crafting, replay, upgrades, real shots and wear, restart persistence, the bank round trip, paid and free repairs, ownership and reach refusals and an unchanged money supply.

The implementation satisfies the [shared transaction and replay contract](../INTERACTION-ARCHITECTURE.md). [recipes.json](../../../content/backend/crafting_recipes/recipes.json) · [workshop persistence](../../../crates/tbg-world-server/src/persistence/workshop) · [armory persistence](../../../crates/tbg-world-server/src/persistence/armory) · [arsenal](../../../crates/tbg-world-core/src/region/arsenal.rs)
