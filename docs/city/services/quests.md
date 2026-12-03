# Explorer Lodge

`explorer_lodge` serves the plaza district. The lodge displays its notice board and catalog-backed quest previews. The quest domain already accepts objectives, records progress and claims rewards.

## Command and response

Expose eligible definitions, active progress and completed history to their owner. Bind future accept, deliver and claim commands to the authenticated character. Return a progress revision and existing reward receipt where applicable.

## Authority and permissions

Accept only eligible quests and count authoritative kill, exploration or delivery events. Validate possession for a delivery. Daily and weekly resets need an approved schedule and a server-owned period identity.

## Persistence and acceptance

Persist quest state and a unique receipt for each completed objective or reward. Simultaneous claims must pay once. An interrupted material delivery must restore the items or commit both items and progress.

The implementation must also satisfy the [shared transaction and replay contract](../INTERACTION-ARCHITECTURE.md). [starter_quests.json](../../../content/backend/quests/starter_quests.json) · [quests.rs](../../../crates/tbg-world-backend/src/quests.rs) · [quests_events.rs](../../../crates/tbg-world-backend/src/engine/quests_events.rs)
