# ADR-0055: Per-individual cosmetic mount customization

- **Status** — Accepted.
- **Date** — 2026-12-06.
- **Extends** — [ADR-0052](ADR-0052-dinosaur-commerce.md), [C007](../contracts/C007-wire-protocol.md), [C011](../contracts/C011-characters-and-mounts.md), [C016](../contracts/C016-inventory-and-economy.md) and [C022](../contracts/C022-rendering-and-presentation.md).

## Context

`phase/origins-mount-customization` originally introduced both functional mount equipment slots (`mount_equipment_slots`) and cosmetic mount/saddle skins keyed by `(world_id, character_id, mount_content_id)`. Since then, two authoritative systems landed on `main`:

1. **ECO05 (`tbg_origins.mount_equipment`, migration `1011`, `MountGear` / `Gear` wire messages)** owns every functional saddle and body armor piece as a durable `item_instances` row installed on a specific `mount_instance_id`, complete with crafting, upgrades, durability, repair generations, and stat modifiers.
2. **ADR-0052 (`tbg_origins.mount_instances`, migration `1015`)** represents every owned dinosaur as an individual (`MountInstanceId`) rather than one row per coat, allowing one character to own multiple animals of the same coat and transfer custody of individuals.

Re-introducing a second equipment-slot table or coat-keyed cosmetic state would create a second source of truth that conflicts with ECO05 gear and collapses distinct owned individuals of the same species into one look.

## Decision

- **Single source of truth for equipment (ECO05 unchanged).** Functional saddles, barding, crafting, upgrades, durability and stats remain owned exclusively by ECO05 (`tbg_origins.mount_equipment`, `Gear` `0x90`, `MountGear` `0x10`, `game/mount_gear/`). This ADR adds no `mount_equipment_slots` table, no duplicate saddle equipment definitions, and no free saddle drops outside ECO05 crafting.
- **Per-individual cosmetic layer (`MountInstanceId`).** Backend migration `1016-mount-customization.sql` adds two additive tables:
  - `tbg_origins.mount_unlocked_skins (world_id, character_id, skin_id)` — permanent character-wide cosmetic entitlements unlocked by consuming one stackable token item from `inventory_slots` under the shared `character_progression` lock and backend UUIDv7 idempotency receipts (`operation_watermarks` / `item_transactions`).
  - `tbg_origins.mount_instance_styles (world_id, mount_instance_id PRIMARY KEY REFERENCES mount_instances(instance_id), revision, skin_id, saddle_skin_id)` — sparse cosmetic overrides per individual dinosaur. Two Raptors owned by the same character carry independent skins and revisions; uncustomized individuals require no backfill.
- **Custody transfer clears applied styles.** An `AFTER UPDATE OF owner_character_id ON tbg_origins.mount_instances` trigger (`mount_instances_clear_style_on_transfer`) deletes any row in `tbg_origins.mount_instance_styles` whenever an individual changes owner. A buyer receives the animal unpainted without inheriting the seller's cosmetic entitlements, while the seller retains their unlocked skin collection.
- **Authoritative validation and AOI sync (wire 1.27).**
  - Client intent `0x14` (`MountCustomize(MountIntent)`) names `mount_instance_id`, `action` (`Browse`, `ApplySkin`, `UnlockSkin`, `ApplySaddleSkin`, `RestoreDefaults`), optimistic `revision`, and a UUIDv7 `operation` for mutations.
  - Mutations require live ownership of `mount_instance_id`, compatibility with the individual's current evolution form (`MountCustomizationCatalog::skin_fits`), and standing alive out of combat at Casa da Montaria (`RegionState::can_customize_mount`). Committed receipts remain replayable even after leaving the stable.
  - Server opcode `0x99` (`MountCustomizationView`) returns the private style, revision, and compatible skin options (`unlocked`, `has_token`) to the owner.
  - Server opcode `0x9a` (`MountStyles`) broadcasts compact, change-only `(entity_id, entity_generation, skin, saddle_skin)` rows for visible mounted or parked dinosaurs in each observer's AOI, automatically updating when an owner swaps between styled and unpainted individuals.
- **Catalog, backend manifest, and hot cutover.**
  - Gameplay catalog revision `23` adds `customization` (species families and cosmetic skins) to `content/mounts/starter-mount.json` and rarity entries to `content/ground-loot.json`.
  - Backend catalog manifest revision `14` adds the stackable cosmetic unlock token items (`raptor_ember_skin`, `raptor_moss_skin`, `raptor_saddle_sun_skin`) and independent `bonus` roll entries on `loot_tables.json` (cosmetic tokens only).
  - Hot cutover image version advances from `6` to `7` (`runtime/cutover/image.rs`) to carry per-individual `customization` styles validated against the sealed catalog.
- **Client presentation.**
  - `assets/instance/material.rs` caches per-instance material variants (`SurfaceStyle`) without mutating shared GLB geometry, animations, baked mip chains, or base PBR maps.
  - `game/riders/customize.rs` applies body skins to the mount root and saddle finishes to ECO05's attached `Equipped.saddle` entity.
  - `game/stable/appearance.rs` exposes a cosmetic strip inside Casa da Montaria bound to the active `mount_instance_id` with live hover preview, token unlock, apply, clear, and restore defaults.
