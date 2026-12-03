# Player Market

`player_market` serves the commerce district. The exchange previews purchase, listing and history. The marketplace domain already models listings, item reservations, search and transactions.

## Command and response

Bind page-based search, quote, list, cancel and buy to the marketplace. Return a listing revision, transaction receipt and private delivery history. Leave price, fees and expiration to the server catalog and approved policy.

## Authority and permissions

Verify seller inventory, reservation ownership, buyer funds and delivery capacity. Reject self-purchase or stale offers according to the domain rules. Keep unpaid or reserved units unavailable to other buyers.

## Persistence and acceptance

Atomically settle buyer, seller, fee and delivery. Persist offline delivery and release reservations on cancellation or expiry. Test competing buyers, restart after settlement and return of an unsold item.

The implementation must also satisfy the [shared transaction and replay contract](../INTERACTION-ARCHITECTURE.md). [marketplace.rs](../../../crates/tbg-world-backend/src/marketplace.rs) · [marketplace.rs](../../../crates/tbg-world-backend/src/engine/marketplace.rs) · [reservations.rs](../../../crates/tbg-world-backend/src/inventory/reservations.rs) · [commerce.rs](../../../crates/tbg-world-backend/src/pg_store/commerce.rs)
