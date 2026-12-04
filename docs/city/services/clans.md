# Clan Hall

`clan_hall` serves the social district. The hall previews guild membership, search, invitations and rankings. Backend support exists for creating guilds, changing roles and membership.

## Command and response

Wire guild creation, search, invite, accept and member administration through the same social aggregate. Return a bounded public search page or a private membership and pending-invitation view.

## Authority and permissions

Check unique guild identity, inviter role, capacity, existing membership and the final leader rule. Rate-limit invitations. Only members with the requisite role can change membership.

## Persistence and acceptance

Serialize membership changes by guild and character. Competing acceptance into two guilds must choose one. Test leadership transfer before departure and recovery of the same invite after reconnect.

The implementation must also satisfy the [shared transaction and replay contract](../INTERACTION-ARCHITECTURE.md). [guilds.rs](../../../crates/tbg-world-backend/src/social/guilds.rs) · [party_guild_territory.rs](../../../crates/tbg-world-backend/src/engine/party_guild_territory.rs) · [mod.rs](../../../crates/tbg-world-backend/src/social/mod.rs)
