# Mount Artisan

`mount_artisan` serves the mounts district. The artisan previews saddles, armor and accessory categories. Published saddle recipes already exist in the backend catalog.

## Command and response

Bind a station to `mount_artisan` in the [Universal Crafting Core](../../economy/CRAFTING.md) and give the saddle recipes `category: saddles`. Saddles may then use forge components (`reinforced_leather`, `reinforced_bone_plate`, later `metal_plate`).

The Weaponsmith Workshop (ECO04) already built what this needs; see [individual equipment, *Reusing it*](../../economy/EQUIPMENT.md#reusing-it-for-saddles-and-armor-planned):

- one minted instance per product, with origin and maker;
- upgrade and repair services on one owned instance, with the `maintenance` generation;
- receipts and replay, and bank moves by slot.

A saddle adds its own profile (mount speed, defense and HP), its place (`equipment_slots` `MountSaddle`, equipped deliberately) and a compatible mount family check. Return the real item instance and revised costs.

## Authority and permissions

Verify materials, mount ownership where fitting is requested, item slot and anatomical rig compatibility. Preserve equipped state until the finished instance and consumed inputs commit. No current tab grants a stat bonus.

## Persistence and acceptance

Reuse crafting reservations and equipment ownership. Do not create a second inventory. Completing a saddle order twice with one operation ID must produce one saddle, and an incompatible rig must be rejected.

The implementation must also satisfy the [shared transaction and replay contract](../INTERACTION-ARCHITECTURE.md). [recipes.json](../../../content/backend/crafting_recipes/recipes.json) · [crafting.rs](../../../crates/tbg-world-backend/src/engine/crafting.rs) · [equipment.rs](../../../crates/tbg-world-backend/src/equipment.rs)
