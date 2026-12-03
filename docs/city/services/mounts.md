# Mount Stable

`mount_stable` serves the mounts district. The stable selects an owned dinosaur and preserves individual XP. Current progression and appearance selection rules continue through the existing stable. Skin, saddle, armor and accessory tabs identify pending capabilities.

## Command and response

Keep SelectMount and private stable progression updates. Future equipment requests identify an owned mount, an owned instance or unlocked appearance and a revision. Return the revised stable view and only the public cosmetic change to nearby observers.

## Authority and permissions

Check the entire existing stable apron, living actor, ownership, riding transition, actual per-mount XP and compatible anatomy. Apply a supported appearance identity for the instance. An arbitrary color value supplied by the player has no authority.

## Persistence and acceptance

Key progression and equipment by character and mount identity. Respect previously acquired mounts during reconnect. Acceptance must switch between two mounts with different XP and keep each loadout after restart.

The implementation must also satisfy the [shared transaction and replay contract](../INTERACTION-ARCHITECTURE.md). [loadout.rs](../../../crates/tbg-world-core/src/region/loadout.rs) · [checkpoint.rs](../../../crates/tbg-world-server/src/persistence/checkpoint.rs) · [identity.rs](../../../crates/tbg-world-server/src/persistence/identity.rs) · [equipment.rs](../../../crates/tbg-world-backend/src/equipment.rs)
