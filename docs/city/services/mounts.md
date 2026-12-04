# Mount Stable

`mount_stable` serves the mounts district. The stable selects an owned dinosaur, preserves individual XP and, since ECO05, installs and removes its saddles and armor ([ADR-0040](../../decisions/ADR-0040-mount-gear.md)). Skin and accessory tabs remain previews.

## Command and response

`SelectMount` and the private stable ledger are unchanged; the ledger's stats include installed gear. The saddle and armor tabs send `MountGear` at the gear revision:

- `Inspect` returns every owned dinosaur with its natural stats and pieces, and the bag's pieces with the dinosaurs they fit;
- `Equip { mount, item }` installs a bag piece, returning any replaced piece to the slot it left;
- `Unequip { mount, slot }` returns a piece to a free bag slot.

Nearby observers learn only the public visual variants through row flags.

## Authority and permissions

The server checks reach of the counter while it offers saddles or armor, a living explorer, no climb on or off, no combat tag, ownership of the dinosaur and the piece, and the coat's rig against the piece's rigs. The ridden dinosaur's gear changes only on foot, so removing its saddle needs a dismount. A gear change never heals and never touches genes, seed, rarity, experience, identity or species.

## Persistence and acceptance

Gear is keyed by mount instance in `mount_equipment`; each equip or unequip writes one receipt at the character's gear revision under the progression lock, inside a savepoint. Acceptance ([`mount_artisan_pg`](../../../crates/tbg-world-server/tests/mount_artisan_pg.rs)): a refused ride and a refused misfit move nothing, a retry is idempotent, other terms conflict, stats rise once, a second client sees the saddle and barding, and every piece is where it was after a restart, once.

The implementation also satisfies the [shared transaction and replay contract](../INTERACTION-ARCHITECTURE.md). [loadout.rs](../../../crates/tbg-world-core/src/region/loadout.rs) · [mount_gear.rs](../../../crates/tbg-world-core/src/region/mount_gear.rs) · [stable gear](../../../crates/tbg-world-server/src/persistence/mount_gear/stable.rs)
