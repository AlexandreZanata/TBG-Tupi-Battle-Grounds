# ADR-0032: Private Stable Ledger on Wire 1.12

- **Status:** Proposed (owner request of 2026-12-02; checks and a live Linux observation are in the evidence, no deployment yet)
- **Date:** 2026-12-02
- **Extends:** ADR-0031 (experience belongs to each mount), ADR-0030 (Casa da Montaria). Wire 1.11 -> 1.12. Content catalog, schema and handoff images are unchanged by this ADR.

## Context

ADR-0031 gave every mount its own experience but kept the wire unchanged, so a client only learns the selected mount's value from `Snapshot::self_experience`. At Casa da Montaria the player chooses between seven mounts and could not see what the other six had earned.

## Decision

1. **Message.** Server opcode `0x8b Stable` carries `StableView { mounts: Vec<MountExperience { mount_ref, experience }> }`: at most 17 pairs, strictly ascending by the mount's public ordinal, zero values omitted. It fits a control frame. See C007, Version 1.12.
2. **Privacy.** The ledger is built from the recipient's own character (`RegionState::character_mount_experience`) and queued on that connection's reliable channel only. No public row gains a field.
3. **When.** The authority compares the ledger with the one the connection last received at each published view and sends it only when it differs. A connection starts from the empty ledger on both sides, so a character without experience receives nothing; a character with experience receives it with its first view, then after each gain. A full control reserve postpones it to the next view. A restored or new connection starts empty again and receives the current ledger.
4. **Scope.** The ledger belongs to the character. It is not fenced by a region epoch and survives passages on the client.
5. **Client.** `GameFrame::mount_experience` holds the pairs. Each Mount Stable card shows `XP n`; the starter card adds the Evolution form its own experience has reached. The unit frame keeps reading `self_experience`.
6. **Version.** The envelope requires an exact minor. `VERSION_MINOR` becomes 12, the canonical fixtures are re-pinned in `v1_12.hex`, and the helper scripts that speak the wire use the 1.12 prefix.

## Consequences

- **Compatibility.** A 1.11 client is refused by a 1.12 authority and the reverse (`WireError::Version`, `UnsupportedVersion`). Clients and the authority must be released together; `ops/origins/release_contract.py` reports the wire change.
- **Cost.** At most one small reliable message per change per player. Farming changes the selected mount's value on each defeat, so a hunter receives one ledger per kill.
- **Tests.** `tests/adr0031_wire_contract.rs` pins the frames, the bounds, the single encoding and the version refusal. `runtime::session::stable::tests` checks ordinal mapping and omission. `game::stable::ledger::tests` checks the card captions. The inherited header pins in `p09_wire_contract.rs` and `p10_wire_contract.rs` move from minor 11 to 12 with this decision.

## Reopen when

- Mounts other than the starter gain Evolution forms or levels and the card needs more than a total.
- The selected mount becomes durable across logins and the ledger should mark it.
- A minor version negotiation replaces the exact-version rule.
