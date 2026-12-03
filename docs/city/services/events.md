# World Event Center

`world_event_center` serves the events district. The event board previews a calendar, active occurrences, bosses and rewards. The backend has event occurrence and contribution rules. Both colossal species have encounter profiles.

## Command and response

Add a bounded event feed plus join, contribution observation and claim when their handlers are integrated. Return the occurrence identity, server schedule, player eligibility and receipt for the actual authorized reward.

## Authority and permissions

Use the current occurrence generation, server clock and accepted participation events. Boss profiles and ordinary wild residents have distinct reward paths. Only event authority can settle contributions or prize currency.

## Persistence and acceptance

Persist occurrence status, contributions and one claim per eligible player. Test resuming a live occurrence after restart and replaying a claim without creating another coin or drop.

The implementation must also satisfy the [shared transaction and replay contract](../INTERACTION-ARCHITECTURE.md). [ancestral_hunt.json](../../../content/backend/events/ancestral_hunt.json) · [world_bosses](../../../content/backend/world_bosses) · [world_events.rs](../../../crates/tbg-world-backend/src/world_events.rs) · [quests_events.rs](../../../crates/tbg-world-backend/src/engine/quests_events.rs)
