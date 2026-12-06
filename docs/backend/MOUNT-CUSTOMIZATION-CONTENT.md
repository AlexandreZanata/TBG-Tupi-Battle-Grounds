# Author mount customization content (ADR-0055)

Cosmetic mount customization adds per-individual body skins and saddle finishes
on top of [ADR-0052](../decisions/ADR-0052-dinosaur-commerce.md) individuals and
ECO05 mount gear. Functional saddles and armor remain owned exclusively by ECO05
(`tbg_origins.mount_equipment` and `content/backend/items/items.json` `MountGear`
items); this layer never duplicates equipment slots or gameplay stats.

## Add a cosmetic skin or saddle finish

1. Declare the skin in `customization.skins` inside
   [the starter-mount definition](../../content/mounts/starter-mount.json):
   - Assign a stable snake_case `id` and unused nonzero `ordinal`.
   - Set `target` to `"body"` or `"saddle"`, and list `species` matching
     keys in `customization.families`.
   - Set `token_item` to a stackable backend item ID and configure `tint_rgb`
     and/or `material_sources` (per-form published registered assets with
     matching material labels and UVs).
   - Refresh the gameplay catalog manifest with
     `python3 scripts/refresh-content-catalog.py --revision <N>`.
2. Register the stackable token item in
   [the backend item catalog](../../content/backend/items/items.json) and add
   an optional independent `bonus` roll entry in
   [loot tables](../../content/backend/loot_tables/loot_tables.json) (and its
   display rarity in [ground loot](../../content/ground-loot.json)).
   Update byte lengths and SHA-256 digests in
   [the backend manifest](../../content/backend/manifest.json).

## Shipped demonstration placements (proposed)

- `raptor_ember_skin` (`raptor_ember`, body): independent `bonus` roll on
  `capybara` and `toxodon`.
- `raptor_moss_skin` (`raptor_moss`, body): independent `bonus` roll on
  `capybara`.
- `raptor_saddle_sun_skin` (`raptor_saddle_sun`, saddle finish): independent
  `bonus` roll on `toxodon`.

All `bonus` entries roll independently after the table's normal rewards and obey
the outer Ground Loot gate and atomic inventory pickup.

## Storage and upgrade

Backend migration `1016-mount-customization.sql` adds:
- `tbg_origins.mount_unlocked_skins` (character-wide permanent entitlements),
- `tbg_origins.mount_instance_styles` (sparse per-individual style overrides keyed
  by `mount_instance_id`), and
- `mount_instances_clear_style_on_transfer` (clears applied styles automatically
  when an individual's `owner_character_id` changes).

Existing individuals begin at revision `1` with default appearance; no backfill
is required.
