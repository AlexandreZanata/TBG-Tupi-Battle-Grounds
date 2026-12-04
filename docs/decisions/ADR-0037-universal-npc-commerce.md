# ADR-0037: Universal NPC Commerce and the Resource Market

- **Status:** Proposed. Requested by the owner on 2026-12-03 (ECO02). Only targeted PostgreSQL checks have run, and nothing is deployed.
- **Date:** 2026-12-03
- **Extends:** ADR-0036 (Tupi Coins), ADR-0034 (Outpost Vault), the Explorer City counters (PR #128), C016. Wire 1.14 → 1.15.
- **Guide:** [`docs/economy/NPC-COMMERCE.md`](../economy/NPC-COMMERCE.md)

## Context

The Explorer City had sixteen counters, but every commerce capability was a preview. The backend crate held a prototype shop (`frontier_trader`) with these problems:

- it was in-memory only;
- it sat at a historical position;
- its stock refilled on content changes;
- its sales minted coins.

The owner asked for a real market where hunted materials sell for Tupi Coins, other materials can be bought, and materials can be bartered. That market becomes the pattern every later merchant reuses.

## Decision

1. **One commerce path for every counter.**
   - A counter's `buy`, `sell` and `barter` capabilities are served by the same server module (`persistence/market`), whichever establishment it is.
   - The merchant is resolved from the counter the character reaches. Its only position is the counter marker.
   - Startup refuses an available commerce counter with no bound merchant.
2. **Merchants are catalog data.**
   - The existing shop catalog gains a `merchant` block holding the service binding, owner, currency, modes, treasury, explicit prices, finite stock and barters.
   - Every `shops/` manifest file is loaded.
   - The `resource_trader` merchant serves `resource_market` with the twelve resource items that exist.
   - `frontier_trader`, which sells weapons, saddles and consumables, stays an unbound worker-engine prototype until its own establishments are built.
3. **Prices cannot be cycled for profit (ECO02-A1).**
   - The merchant pays at most an item's `base_value` and charges at least it, with buy strictly below sell.
   - A barter never returns more `base_value` than it takes.
   - Catalog loading enforces both rules.
4. **Goods are conserved.**
   - Sold goods enter the shared stock and bought goods leave it, in the canonical `inventory_slots`. The bag, bank and loot use the same slots, so the systems see the same item.
   - The seed and operator restocks are explicit, idempotent stock events. A restart never refills a stock.
5. **Coins come from the merchant's treasury.**
   - The `MerchantTreasury` ledger account `merchant:<id>` pays for what the merchant buys and receives what it sells.
   - Only the explicit `merchant_funding` source creates its coins: the catalog seed once, or a capped, keyed operator command.
   - The planned `npc_sales` mint source is removed.
6. **The operation identity is the character's commerce revision.**
   - A trade names it. The same revision and terms replay the receipt, and other terms conflict.
   - Every trade runs in a savepoint, under one lock order: progression, bag, stock (item order), wallet, treasury, receipt.
7. **Wire 1.15.**
   - Intent `0x0d` (`Market`) and server message `0x8d` (`MarketView`), with bounds checked before allocation.
   - The view is private to the requester and never part of a snapshot.

## Consequences

**Benefits**

- A forge, apothecary or seasonal merchant needs catalog data and a counter, not new Rust.
- No trade can create coins. The supply equation now counts treasuries, and reconciliation checks every treasury and stock row.
- The owner columns, the account-neutral settlement and the receipts already fit player-owned counters later.

**Costs and risks**

- Selling stops when a treasury is empty until an operator funds it. That is the intended pressure, but it needs watching.
- Catalog prices are static until real trade data exists.
- The client needs wire 1.15; older clients cannot connect to this authority.

## Reopen when

- Players or clans may own counters, or set prices.
- A merchant needs dynamic prices.
- Unique instances (weapons, mounts) become tradable.
