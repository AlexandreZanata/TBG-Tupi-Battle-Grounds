# ADR-0050: Regional production and productive establishments

- **Status:** Proposed. Requested by the owner on 2026-12-05 (Living Economy, stage 1 of 3: ECO07). Targeted core, backend, protocol and client checks; nothing is deployed.
- **Date:** 2026-12-05
- **Extends:** ADR-0036 (Tupi Coins), ADR-0037 (NPC commerce), ADR-0038 (crafting core), ADR-0039 (weapons), ADR-0040 (mount gear). Wire 1.20 → 1.23 (1.21 and 1.22 belong to the open delta-snapshot, explorer-outfit and starter-paths changes), backend migration 1014.
- **Guides:** [`NPC-COMMERCE.md`](../economy/NPC-COMMERCE.md#regional-production-eco07), [`CRAFTING.md`](../economy/CRAFTING.md), [`GAME-DESIGN.md`](../GAME-DESIGN.md#backend-economy-and-authority-rules-proposed)

## Context

Every good the frontier needed came from hunting or from one finite shared stock in the capital. Metallurgy, the four firearms and the ankylosaurus saddle waited for an ore source. The owner asked for productive establishments in the regions that produce over time, trade, barter and post limited supply orders. These had to reuse ECO02 commerce, the treasuries, the ledger, crafting, NPCs, structures and the asset and audio factories, without new services, databases, coin minting or SQL in the tick. The Great Frontier Breeding Ground is explicitly stage 2.

## Decision

1. **An establishment is an ECO02 merchant.** It has a counter in a region, a system treasury funded only by `merchant_funding`, shared stock rows and immutable receipts. Six counters ship:
   - Serraria da Floresta (Outer Forest).
   - Pedreira do Basalto (River Basin).
   - Mina de Ferro das Terras Altas (Ancient Highlands).
   - Curtume da Fronteira and Oficina de Fibras (capital industrial and agricultural districts).
   - Zélia's counter, which expands the Resource Farm.

   Each wild counter sits inside its own sanctuary (a PvP safe zone) clear of creature habitats (+6 m), spawns, arrival pads and passages, and is reachable on foot from the region's arrival (`eco07_establishments`).
2. **Production is computed on demand.** A trade may declare `production {per_hour, capacity}`:
   - `per_hour` > 0 refills toward `capacity` (≤ the stock maximum); < 0 consumes down to zero.
   - Whenever a stock row is read under its `FOR UPDATE` lock, the server applies `stock = min(capacity, previous + elapsed × rate)` in integer unit-milliseconds (one unit = 3,600,000).
   - The elapsed time comes from the database clock (`clock_timestamp()`), and the fractional remainder is stored, so production never drifts.
   - The stored clock never moves backwards, so two concurrent readers settle the same interval once. Nothing runs per tick, and production continues across restarts.
   - `produced_total` keeps the net quantity production moved, so the stock-versus-history reconciliation still balances.
3. **Supply orders.** An order asks for a good the merchant does not trade and pays coins from the treasury and/or goods from the shelf, per lot:
   - It is limited per cycle (shared by everyone, `merchant_order_cycles`) and per character (counted from the character's order receipts). The cycle is `floor(db_now / cycle_hours)`.
   - Rule **ECO07-A3**: reward coins plus the base value of the reward goods never exceed the base value of the request. An order can never be arbitraged into coins, and the catalog refuses an overpaying order.
   - Lock order: stock rows, then the order cycle, then the wallet. A delivery is receipt kind `order` (wire 4) at the same per-character market revision; a replay returns the same receipt and a different request at that revision is a conflict.
4. **No new money.** Sales, purchases and order rewards move coins between wallets and treasuries through `monetary::settle_with_merchant` (ledger kind `merchant_trade`). Nothing mints. ECO02 anti-arbitrage holds: a merchant pays at most an item's `base_value` and charges at least it.
5. **Metallurgy opens with complete recipes only.**
   - Recipes: 3 iron ore → 1 ingot; 1 ingot → 2 metal fittings; 2 ingots → 1 metal plate; 3 copper ore → 2 metal fittings.
   - The four firearms and the ankylosaurus saddle become available. Flint (Bacamarte, Pistola), crystal shard (Carabina) and rare minerals (the Mosquete upgrade) give new materials real uses.
   - The hardwood Ipê Warbow and the fine raptor saddle use hardwood, fine leather and fine cloth.
   - Each of the 20 new materials is sold, bought, bartered or asked for by at least one counter and consumed by at least one recipe, barter or order.
6. **Presentation is independent of authority.** Work routines, plumes, lanterns and work sounds are client-side decoration near the player and never reflect a stroke or a unit of production.
   - Attendants turn between counter and yard; vapor plumes rise at the charcoal clamp, the quarry bench, the ore cart and the tannery vats (sharing the forge's chimney pool). Lanterns glow amber.
   - Procedural work one-shots (`tools/audio/cli.py work-bank`) play as positioned spot ambience.
   - The buildings are Asset Factory models with three LODs.
7. **Wire 1.23.** `MarketOffer` gains `per_hour` (i16) and `capacity` (u16). `MarketView` gains up to 8 orders (request, coin and goods reward per lot, lots left, lots per cycle, own lots and limit, seconds to the cycle's end, the player's quantity). `MarketAction::Deliver {order, lots ≤ 99}`. `MarketResult::OrderFilled` and `OrderLimit`. The counter's capability list gains `orders` (*Encomendas*).

## Consequences

- Server and client must ship together (wire 1.23, migration 1014, content revision 18, backend catalog revision 12). Content revision 18 and migration numbering also collide with the open starter-paths change (revision 18, migration 1013): whichever merges second renumbers its revision and keeps migration history a strict prefix.
- **Deploy pre-check.** `rebind-catalog` refuses a catalog that places a saved character inside a new obstacle. Before deploying, query `tbg_origins.character_locations` for positions inside the five new building footprints and move any such character to the region's arrival.
- Production rates, capacities, prices, orders and treasuries are experimental (**Proposed**) and need balance evidence before promotion.
- The audio package grows by 560 KB (18 cues); the ADR-0033 budget trigger was already open.

## Reopen if

- One establishment's treasury is persistently drained or saturated, or an order is filled within minutes of every cycle.
- Players report production that seems to stop (a clock or lock fault), or the merchant report shows a stock or treasury divergence.
- Stage 2 (Great Frontier Breeding Ground) needs production attached to owned animals rather than to an establishment.
