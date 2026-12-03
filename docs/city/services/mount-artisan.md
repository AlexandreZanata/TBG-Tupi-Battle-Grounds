# Mount Artisan

`mount_artisan` serves the mounts district. The artisan previews saddles, armor and accessory categories. Published saddle recipes already exist in the backend catalog.

## Command and response

Bind a station to `mount_artisan` in the [Universal Crafting Core](../../economy/CRAFTING.md) and give the saddle recipes `category: saddles`. Saddles may then use forge components (`reinforced_leather`, `reinforced_bone_plate`, later `metal_plate`), with one instance per saddle as planned for the weapon workshop. A future craft, repair or customization request identifies a recipe or owned instance and a compatible mount family. Return the real item instance and revised costs.

## Authority and permissions

Verify materials, mount ownership where fitting is requested, item slot and anatomical rig compatibility. Preserve equipped state until the finished instance and consumed inputs commit. No current tab grants a stat bonus.

## Persistence and acceptance

Reuse crafting reservations and equipment ownership. Do not create a second inventory. Completing a saddle order twice with one operation ID must produce one saddle, and an incompatible rig must be rejected.

The implementation must also satisfy the [shared transaction and replay contract](../INTERACTION-ARCHITECTURE.md). [recipes.json](../../../content/backend/crafting_recipes/recipes.json) · [crafting.rs](../../../crates/tbg-world-backend/src/engine/crafting.rs) · [equipment.rs](../../../crates/tbg-world-backend/src/equipment.rs)
