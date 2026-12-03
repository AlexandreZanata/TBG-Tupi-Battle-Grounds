# ADR-0031: Experience Belongs to Each Mount

- **Status:** Proposed (owner request of 2026-12-02; targeted checks listed below, no deployment yet)
- **Date:** 2026-12-02
- **Supersedes / Extends:** ADR-0024 (character experience and Evolution), ADR-0030 (Casa da Montaria mount swapping), server schema 7 -> 8, handoff images `TBGWH001` -> `TBGWH002` and runtime image version 1 -> 2. Wire protocol and content catalog are unchanged.

## Context

ADR-0024 stored one experience value per character. ADR-0030 then let a character swap between seven mounts at Casa da Montaria, and all of them showed and grew that same value. The owner asked on 2026-12-02 for experience to be individual to each dinosaur.

## Decision

### 1. Rule (`docs/GAME-DESIGN.md`, Proposed)

Each selectable mount of a character has its own experience. The selected mount earns everything its rider gains, mounted or on foot. A swap banks the value with the mount left behind and resumes the chosen mount's value. The starter Raptor's Evolution form reads the starter's own value. Everything earned before this rule belongs to `starter-mount`.

### 2. Core (`tbg-world-core`)

- `Character::experience` stays the experience of the selected `mount_key`, so Evolution, `remount`, `character_experience` and `Snapshot::self_experience` read the active mount without change.
- `Character::stabled_experience: BTreeMap<String, u32>` holds the other mounts' values by mount key. It never contains the selected key and never stores zero.
- `select_mount` resolves the starter form from the chosen mount's own value and calls `Character::swap_mount`. Rehydration and passage copy the whole loadout with `Character::inherit_loadout`.
- New public API: `WorldState::spawn_reserved_with_mounts(.., experience, stabled)` restores a resident, and `RegionState::character_mount_experience(handle)` lists `(mount key, experience)` with the selected mount first and the others in key order. Keys the catalog does not offer, and zero values, are ignored at admission.
- The world handoff image carries the character record, so its magic advances to `TBGWH002`. Image validation refuses a stabled key that is unknown or equal to the selected mount.

### 3. Storage (`migrations/0008-mount-experience.sql`)

```sql
CREATE TABLE tbg_origins.mount_experience (
    world_id bigint NOT NULL,
    character_id bigint NOT NULL,
    mount_content_id text COLLATE "C" NOT NULL
        CHECK (mount_content_id ~ '^[a-z][a-z0-9_-]{0,63}$'),
    experience bigint NOT NULL
        CHECK (experience >= 0 AND experience <= 4294967295),
    PRIMARY KEY (world_id, character_id, mount_content_id),
    FOREIGN KEY (world_id, character_id) REFERENCES tbg_origins.characters
);
```

- **Backfill.** Each character's `character_locations.experience` becomes the row of its `characters.mount_content_id` (the starter). Where the backend schema exists, the row takes the greater of that value and `character_progression.xp`, because that schema has received the starter's writes since BE25 Decision 2.
- **Writes.** `record_experience` upserts one `(character, mount)` row with `GREATEST`. A write for the starter mount then also runs the previous statement unchanged: `character_progression.xp` when the backend schema exists, otherwise `character_locations.experience`. Those legacy columns therefore keep meaning "the starter mount's experience". The two statements are not one transaction; both are idempotent maxima and a failed write is retried by `Progress`. Other mounts write only `mount_experience`; `character_mounts.mount_xp` of the backend schema is still not written by the game server.
- **Reads.** Login and location reconciliation read the starter value as `GREATEST(character_locations.experience, starter row)`, then load every other row with a positive value (at most 64) into `AuthenticatedCharacter::stabled`.
- **Selection is not durable**, as before: a login starts on the starter mount and finds the other mounts' experience at the stable.

### 4. Runtime (`tbg-world-server`)

- `Progress` tracks the stored value per mount and sends one monotonic write at a time for the first mount the region is ahead on. `settled` now means that no write is in flight and every mount's value is stored; the live-handoff freeze waits on it as before.
- The runtime handoff image stores `mounts: Vec<(String, u32)>` per resident in place of `experience`, checks it against the restored world and rebuilds `Progress` from it. Its `version` is 2 and any other version is refused.

## Consequences

- **Deployment order.** Run `tbg-world-server migrate` (schema 8) before starting the new authority. A server built before this ADR refuses a schema-8 database (`schema_migrations` holds a version it does not know), so a rollback needs the pre-migration backup or a forward fix.
- **Handoff.** `ops/origins/release_contract.py` classifies this release as `incompatible` with its predecessor twice over (schema digest and checkpoint magic), so promotion takes the existing COLD path. A hot handoff from an authority that writes `TBGWH001` / runtime image version 1 is refused by design: that image holds one shared value and cannot say which mount earned it.
- **Players.** A character riding a Carnotaurus or an Ankylosaurus at the cold restart logs back in on the starter Raptor with all previous experience on the Raptor. The other mounts start at 0.
- **Client.** No wire change. The HUD keeps showing `self_experience`, which is now the selected mount's.
- **Contract tests.** New: `crates/tbg-world-core/tests/adr0031_mount_experience_contract.rs`, `world::mount_experience_tests`, `runtime::progress::tests`, `runtime::cutover::image::tests` and the PostgreSQL test `persistence::mount_experience_pg_test`. No existing contract assertion changed. `tests/p07_server_contract.rs` still expects migration history `[1..6]`, which was already stale before this ADR (schema 7); it is left for consolidation.

## Reopen when

- Mounts other than the starter gain Evolution forms or levels (their stored experience is ready for it).
- The selected mount becomes durable across logins.
- The backend `character_mounts.mount_xp` becomes the game server's source of truth.
