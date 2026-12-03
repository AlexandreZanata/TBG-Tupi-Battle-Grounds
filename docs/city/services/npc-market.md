# Resource Market

`resource_market` serves the commerce district. The stalls preview materials. The backend already has a catalog-backed shop with buy and sell prices and optional stock. The active Origins protocol exposes worker barter elsewhere.

## Command and response

Bind the city counter to the existing frontier_trader shop. Request a catalog quote or submit buy, sell or barter against the quoted price and stock revision. Return accepted quantities, changed stock, private balance and inventory revisions.

## Authority and permissions

Resolve prices and stock server-side. Check eligibility, quantity, sellability, funds and free capacity. The prototype quartermaster has a different historical position. Use the settlement pose for its future Origins adapter.

## Persistence and acceptance

Reserve limited stock and funds within one transaction. Release both on failure. Two players purchasing the last tonic must receive one purchase and a refreshed quote for the other buyer.

The implementation must also satisfy the [shared transaction and replay contract](../INTERACTION-ARCHITECTURE.md). [frontier_trader.json](../../../content/backend/shops/frontier_trader.json) · [npc_shop.rs](../../../crates/tbg-world-backend/src/npc_shop.rs) · [npc_shop.rs](../../../crates/tbg-world-backend/src/engine/npc_shop.rs) · [commerce.rs](../../../crates/tbg-world-backend/src/pg_store/commerce.rs)
