# Origins mount customization evidence (ADR-0055)

## Scope

Per-individual cosmetic mount customization (body skins, saddle finishes, and
character-wide skin entitlements) integrated over
[ADR-0052](../decisions/ADR-0052-dinosaur-commerce.md) individuals
(`MountInstanceId`) without creating a second source of truth beside ECO05
functional mount gear (`tbg_origins.mount_equipment`, `MountGear` `0x10`,
`Gear` `0x90`).

- **Wire version:** `1.27` (`0x1b`), canonical fixture
  [`v1_27.hex`](../../crates/tbg-world-protocol/tests/fixtures/v1_27.hex).
- **Opcodes:** client intent `0x14 MountCustomize`, server `0x99 MountCustomization`
  and `0x9a MountStyles`.
- **Content catalog:** revision `23` (`content/mounts/starter-mount.json`
  `customization`, `content/ground-loot.json`, refreshed `content/catalog.json`).
- **Backend catalog:** revision `14` (`content/backend/items/items.json`
  cosmetic unlock tokens, independent `bonus` rolls in
  `content/backend/loot_tables/loot_tables.json`, updated
  `content/backend/manifest.json`).
- **Backend migration:** `1016-mount-customization.sql`
  (`mount_unlocked_skins`, `mount_instance_styles`, and
  `mount_instances_clear_style_on_transfer` custody-transfer reset trigger).
- **Hot cutover image:** version `7` (`crates/tbg-world-server/src/runtime/cutover/image.rs`).

## Verified checks

- Content & asset checks:
  - `python3 scripts/refresh-content-catalog.py --check`
  - `python3 tools/assets/cli.py registry --check` (`findings: []`)
  - `python3 -S tools/assets/world_surfaces/bake.py --check`
- Rust formatting & metadata:
  - `cargo fmt --all -- --check`
  - `cargo metadata --locked --no-deps --format-version 1`
- Core, protocol, backend, server & client unit/contract suites:
  - `tbg-world-core`: `p06_core_contract`, `p06_content_contract`,
    `adr0026_navigation_contract`, `live_handoff`, and
    `adr0055_shipped_mount_customization_maps_every_species_and_raptor_skins`.
  - `tbg-world-protocol`: full unit + integration suite including
    `customization_wire_contract` and `v1_27.hex` golden fixtures.
  - `tbg-world-backend`: `--lib` and `account_security`, `economy_fixes`,
    `security_fixes`, `distributed_fixes`, `integrity_and_concurrency`,
    `protocol_v2`.
  - `tbg-world-server`: `--lib` (including cutover image v7 round-trip and
    catalog validation).
  - `tbg-world-client`: `--all-targets` and `--lib` (302 passed, including
    `adr0055_material_variants_share_handles_and_leave_original_pbr_unchanged`
    and `adr0055_resolve_surface_enforces_species_family_and_skin_target`).
- Disposable PostgreSQL 19 integration (`scripts/origins-db-fixture.sh`, `--test-threads=1`):
  - `persistence::customization::pg_test::adr0055_individual_styles_unlock_replay_and_custody_transfer_reset`
    (verified locked-skin rejection, token unlock consumption, UUIDv7 replay
    idempotency & payload conflict, per-individual separation across two Raptors,
    optimistic revision enforcement, foreign-owner rejection, custody-transfer
    automatic style reset trigger, and default restore).
  - `customization_wire::adr0055_per_individual_skins_broadcast_to_observer_and_survive_restart`
    (verified WebSocket browse/unlock/apply, observer `MountStyles` AOI
    broadcast, restart durability, clear/restore when swapping between styled
    and unpainted individuals, and `MountResult::Restricted` outside Casa da
    Montaria).

## Pending checks

- Native Linux and Windows visual captures of the Casa da Montaria appearance
  strip, hover preview, and live world body/saddle tints remain pending visual
  review on desktop targets.
