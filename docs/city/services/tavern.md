# Explorer Tavern

`explorer_tavern` serves the social district. The tavern is a physical gathering place with a host and common-room seating. The social domain already owns chat and parties. No gameplay buff or purchased service is active.

## Command and response

Reuse existing social presence and party invitations for future invitations. If a benefit is approved, publish its cost, scope and duration, then return a server-issued effect receipt after acceptance.

## Authority and permissions

Check proximity for a sold service, recipient identity and applicable server cooldown. Invitations and chat must observe the existing block and social-permission rules.

## Persistence and acceptance

Keep ambient gatherings free of durable player mutations. A future paid effect must debit and grant atomically, expire on the server clock and resist duplicate activation.

The implementation must also satisfy the [shared transaction and replay contract](../INTERACTION-ARCHITECTURE.md). [chat.rs](../../../crates/tbg-world-backend/src/social/chat.rs) · [friends_parties.rs](../../../crates/tbg-world-backend/src/social/friends_parties.rs) · [mod.rs](../../../crates/tbg-world-backend/src/ledger/mod.rs)
