# Ancestral Museum

`ancestral_museum` serves the social district. The gallery offers informational tabs for species, fossils, collections and achievements. The gameplay catalog already identifies wild species and qualified loot. A character collection ledger remains future work.

## Command and response

Expose a bounded collection view indexed by stable species or artifact ID. Progress should consume authoritative discoveries, verified fossil acquisitions and completed goals. Return the unlocked definition and revised collection state.

## Authority and permissions

Resolve the active catalog and actual character provenance. Validate required item custody if a physical donation consumes it. Public display cases should not reveal another character’s private inventory.

## Persistence and acceptance

Store each unlock once per character and definition. Test duplicate discovery events and two simultaneous donations. Reopen after restart and verify the same discovery count.

The implementation must also satisfy the [shared transaction and replay contract](../INTERACTION-ARCHITECTURE.md). [fauna.rs](../../../crates/tbg-world-core/src/content/fauna.rs) · [quests.rs](../../../crates/tbg-world-backend/src/quests.rs) · [ground](../../../crates/tbg-world-server/src/persistence/ground)
