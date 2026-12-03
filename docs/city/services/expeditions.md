# Expedition Center

`expedition_center` serves the social district. The meeting point previews party discovery and formation. The domain can create parties, invite members and accept invitations.

## Command and response

Expose a bounded notice list, invite, join, leave and leader-owned objective selection. Return the party roster and current objective privately. Expiring public listings can reference an existing party.

## Authority and permissions

Check invitation recipient, leader rights, minimum requirements and party capacity. Read cooperative objective progress from server events. Only a leader can change a posted objective.

## Persistence and acceptance

Guard membership and reserved places together. Expire listings when the party disbands or the notice times out. Test two players accepting the last place and an offline invite expiring.

The implementation must also satisfy the [shared transaction and replay contract](../INTERACTION-ARCHITECTURE.md). [friends_parties.rs](../../../crates/tbg-world-backend/src/social/friends_parties.rs) · [party_guild_territory.rs](../../../crates/tbg-world-backend/src/engine/party_guild_territory.rs) · [mail_social.rs](../../../crates/tbg-world-backend/src/engine/mail_social.rs)
