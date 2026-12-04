# Resource Market

`resource_market` serves the commerce district. Davi (`resource_trader`) buys, sells and barters the frontier's resources there. The counter is implemented on the [Universal NPC Commerce](../../economy/NPC-COMMERCE.md) infrastructure ([ADR-0037](../../decisions/ADR-0037-universal-npc-commerce.md)).

## Command and response

The client sends wire 1.15 intent `Market` with one of these actions:

- `Inspect`;
- `Buy` or `Sell`, with an offer, a quantity and the quoted unit price;
- `Barter`, with an offer and a repetition count;
- `History`, with a page.

Each trade also names the character's operation revision and the quoted price revision.

The server answers with the private `MarketView`, which carries:

- the offers, with shared stock and the player's own quantities;
- the barters;
- the wallet and the merchant's treasury;
- the free bag slots;
- the next revision;
- the result, the receipt and the history page.

## Authority and permissions

The server derives the following from authoritative state; the request never supplies them:

- the region, counter, range and clear line of access (`RegionState::counter_in_reach`);
- the bound merchant;
- the capabilities the counter offers;
- the character.

An open panel grants nothing: every request is checked again. Prices, stock, funds, item ownership (unreserved bag units only), stack limits and bag capacity are all resolved server-side. Purchases use the wallet only, never the Explorer Bank.

## Persistence and acceptance

**Persistence.** One transaction per request, and one savepoint per trade. The goods, the shared stock row, the wallet, the treasury and the receipt settle together, or nothing does. Two players buying the last unit get one purchase, and the other buyer gets `InsufficientStock` with the refreshed stock.

**Acceptance** comes from `tests/resource_market_pg.rs`, which runs the real authority with two wire clients on disposable PostgreSQL:

- selling hunted goods;
- a replay and a conflict;
- a changed quote;
- missing coins, items or space;
- buying and bartering;
- a bank round trip of the bought item across authority restarts;
- private history after a restart;
- the last-unit race;
- an empty treasury;
- an out-of-reach refusal;
- clean ledger, treasury and stock reconciliation.

The implementation satisfies the [shared transaction and replay contract](../INTERACTION-ARCHITECTURE.md). Sources:

- [resource_market.json](../../../content/backend/shops/resource_market.json)
- [market persistence](../../../crates/tbg-world-server/src/persistence/market)
- [market wire](../../../crates/tbg-world-protocol/src/market.rs)
- [market panel](../../../crates/tbg-world-client/src/game/market)
