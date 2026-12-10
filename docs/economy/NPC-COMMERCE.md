# Universal NPC Commerce (ECO02)

One infrastructure serves every merchant counter in the game. It covers buying, selling and material barter with a finite shared stock, a merchant treasury in the Tupi Coins ledger, private receipts and history.

The Resource Market (`resource_market`, merchant `resource_trader`, Davi) is the first counter that uses it. Each section below is marked **implemented** (the code exists), **integrated** (the live game uses it) or **planned**.

Related documents:

- Decision: [ADR-0037](../decisions/ADR-0037-universal-npc-commerce.md).
- Money: [Tupi Coins](TUPI-COINS.md).
- Counter: [service contract](../city/services/npc-market.md).

## How a trade flows (implemented, integrated)

1. The player opens the counter (G or a click). The client sends `Market { revision: 0, prices: 0, action: Inspect }`.
2. **Reach check.** The authority checks that the living, unfenced character can reach the counter, using the region, its position, the counter range and a clear line of access (`RegionState::counter_in_reach`). It then finds the merchant bound to that counter and which capabilities (`buy`, `sell`, `barter`) are available. The request names none of these.
3. **Inspect.** A persistence worker reads, in one PostgreSQL transaction:
   - the offers with shared stock;
   - the player's free quantities and free bag slots;
   - the wallet and the merchant's funds;
   - the next operation **revision**.

   It sends the private `MarketView` to the requester only.
4. **Trade request.** A buy, sell or barter names that `revision`, the `prices` revision and the quoted unit price. The authority re-checks reach, then:
   - refuses a different price list or price with `OfferChanged` and a fresh view;
   - settles the trade inside a savepoint. A refusal rolls everything back and reports the reason with a fresh view.
5. **Retries.** Repeating the same revision with the same terms returns the original receipt, so nothing is paid or delivered twice. The same revision with other terms returns `Conflict`. A revision ahead of the server returns `Stale`.

No commerce SQL runs inside the 20 Hz simulation tick: requests use the existing identity worker lanes. Snapshots carry no offers, stock or balances.

### Settlement order (the lock order for every commerce writer)

1. The character's `character_progression` row: it serializes all of this player's bag and commerce changes.
2. The character's `inventory_slots`, in slot order.
3. The merchant's `npc_shop_stock` rows, in item order.
4. The character's `wallet_accounts` row.
5. The merchant's `merchants` row (the treasury).
6. The receipt insert.

The bank and ground loot also start at the character's progression row. Only merchants touch stock and treasuries, so no two writers can wait on each other in a cycle. No world-wide lock exists.

## Catalog (implemented)

Merchants live in `content/backend/shops/*.json`, the shop catalog the backend already loads. Every manifest file under `shops/` is read, so a new merchant is a new file plus its manifest entry. Example:

```json
{
  "id": "resource_trader",
  "name": "Davi, Resource Merchant",
  "region_id": "capital",
  "price_revision": 1,
  "merchant": {
    "service_id": "resource_market",
    "owner_type": "system",
    "owner_id": null,
    "currency_key": "reward_token",
    "pricing_mode": "catalog",
    "stock_mode": "shared",
    "initial_treasury": 5000,
    "trades": [
      { "id": "trade_wood", "item_id": "wood",
        "merchant_buy_price": 2, "merchant_sell_price": 6,
        "initial_stock": 40, "maximum_stock": 400 }
    ],
    "barters": [
      { "id": "wood_for_fiber",
        "inputs": [{ "item_id": "wood", "qty": 1 }],
        "outputs": [{ "item_id": "plant_fiber", "qty": 1 }] }
    ]
  }
}
```

### Prices

- **`merchant_buy_price`** is what the merchant **pays** the player for one unit, i.e. what the player receives when selling.
- **`merchant_sell_price`** is what the player **pays** the merchant for one unit, i.e. what the player spends when buying.

A missing price means the merchant does not trade that direction. The legacy `sell_multiplier_bps` never applies to a merchant.

### Fields

| Field | Meaning |
| --- | --- |
| `service_id` | The `SettlementService` whose counter marker is the merchant's only position. A merchant has no coordinates of its own. |
| `owner_type`, `owner_id` | `system` and `null` today. `player` and `clan` are reserved (see below). |
| `pricing_mode`, `stock_mode` | `catalog` and `shared`; no other mode exists yet. |
| `initial_treasury` | Coins funded once, at the first `migrate`, from the `merchant_funding` issuance source. |
| `initial_stock` | Goods seeded once per world. A restart never refills them. |
| `maximum_stock` | Above this the merchant stops buying the item (`MerchantStockFull`). |
| `price_revision` | Must increase whenever an offer's price or its position in the list changes. A quote on the old revision is refused. |

### Validation (at catalog load; the server refuses to start otherwise)

- **Tradable items.** Items are stackable, unbound, and of category `Resource`, `Consumable` or `RareCollectible`. Dinosaurs, weapons, saddles, equipment, quest items and properties are refused.
- **Bounds.** At most 32 trades and 12 barters per merchant, at most 3 goods per barter side, and stock up to 9,999.
- **Anti-arbitrage (ECO02-A1).**
  - Prices satisfy `merchant_buy_price ≤ base_value ≤ merchant_sell_price`, and buy is strictly below sell.
  - In a barter, the `base_value` of what the player receives never exceeds that of what it gives.
  - So no sequence of system-merchant trades, at one merchant or across several, can raise the player's coins plus items valued at `base_value`. Buying something and selling it straight back always loses coins.
- **Crafting (ECO03-A2).** A forge recipe whose output a merchant trades may not create `base_value`. Davi buys four refined materials (treated wood, treated leather, bone plate, fiber rope) at a margin over their raw inputs, but never over inputs bought from him. See [Crafting](CRAFTING.md).
- **Farmers.** Farmer exchanges are not bound by A1, but their finite stock, which regrows slowly, caps any gain. A farmer loop only turns the farmer's real production into goods.
- **Counter binding.** Every counter whose `buy`, `sell` or `barter` capability is `available` must have exactly one bound merchant, or `migrate` fails. A stock row above a lowered `maximum_stock` also fails `migrate`: discard explicitly first.

## Stock (implemented, integrated)

The stock lives in `npc_shop_stock`: one row per world, merchant and item, with `remaining_stock ≤ maximum_stock`, never negative.

| Event | Stock | Recorded in |
| --- | --- | --- |
| Player sells | `+qty` | `merchant_receipts` |
| Player buys | `−qty` | `merchant_receipts` |
| Barter | inputs `+`, outputs `−` | `merchant_receipts` |
| Catalog seed | `+initial_stock`, once | `merchant_stock_events` (`seed`) |
| Operator restock | `+qty`, bounded, once per key | `merchant_stock_events` (`operator:<key>`) |

Goods sold to a merchant stay in its stock for other players to buy; nothing is destroyed and recreated. Reconciliation checks `remaining = Σ events + Σ (−player deltas)` for every row.

## Treasury (implemented, integrated)

The treasury is the `MerchantTreasury` ledger account `merchant:<id>`, materialized in `merchants.treasury`.

- **Buy:** the player's wallet pays the treasury.
- **Sell:** the treasury pays the wallet.
- **Barter:** moves no coins.
- **No funds:** a treasury cannot pay more than it holds, so an empty one refuses purchases from players (`MerchantNoFunds`). Sales never mint.

New coins come only from `merchant_funding`, and only explicitly:

- **Seed:** the catalog seed, once per merchant and world.
- **Operator funding:** `tbg-world-server merchant-fund MERCHANT COINS KEY REASON`. It is capped per event by `content/economy/tupi-coins.json` (20,000 TC), idempotent by `KEY`, and recorded in `monetary_issuance`.

Nothing refills a treasury automatically.

## Receipts and history (implemented, integrated)

`merchant_receipts` holds one immutable row per character revision. Each row records the exact request (offer, quantity, quoted price and price revision), the player's item and coin deltas, and the ledger transaction it produced.

`History { page }` returns eight rows at a time, newest first, and is only loaded on request, never at login. The history shows:

- the date (UTC);
- the merchant;
- the type (buy, sell or barter);
- the headline item and its quantity;
- the coins;
- the receipt number.

## Operator view (implemented)

```sh
tbg-world-server merchants 24h|7d|all     # per-merchant JSON, aggregates only
tbg-world-server merchant-fund MERCHANT COINS KEY REASON
tbg-world-server merchant-restock MERCHANT ITEM QUANTITY KEY
```

The report lists, per merchant:

- the stock and maximum of every item;
- the treasury;
- the quantities bought from and sold to players;
- the operations and coin volume by type;
- refused requests by reason (an aggregate count per day; never per player);
- stock events and funding.

It also lists both divergence checks (`treasury_vs_ledger`, `stock_vs_history`). `tbg-world-server economy` includes treasuries in the supply equation.

## Client (implemented)

The counter's `buy`, `sell` and `barter` tabs open the market panel. Tab or the arrow keys switch tabs, and Esc or G closes it.

**The panel shows:**

- the confirmed balance in TC and the merchant's funds;
- each offer's icon, name, category and rarity, the shared stock, the price and the player's quantity;
- the selected offer's terms and description;
- a quantity selector (−10, −1, +1, +10, Max) and the total;
- a confirm button.

**Feedback** covers every result:

- purchase, sale or barter done;
- not enough coins, stock, items or bag space;
- merchant out of funds or full;
- offer changed;
- out of reach or unavailable;
- no reply.

After no reply, retrying repeats the same revision, so it is safe. The balance changes only when a confirmed view arrives, and the panel exists in pt-BR and en-US.

## Adding a counter (the forge, apothecary or a seasonal merchant)

1. **Counter:** use the establishment's `SettlementService` in the region file. Mark its `buy`, `sell` or `barter` capabilities `available` only when the merchant below exists. Other capabilities stay `coming_soon`.
2. **Merchant:** add `content/backend/shops/<merchant>.json` with `merchant.service_id` set to that service, then add the file to `content/backend/manifest.json` (bytes and sha256) and bump the manifest revision. Update the region file's sha256 in `content/catalog.json` if the region changed.
3. **Prices:** respect ECO02-A1. Start rare goods with tiny stock and a low maximum.
4. **`migrate`:** it binds the merchant, seeds the stock and funds the treasury once.
5. **Client:** it finds the counter by capability. A new panel style needs code only when the counter offers something other than buy, sell, barter or orders.

No Rust change is needed for a new merchant, item or barter.

## Regional production (ECO07)

Implemented and integrated (ADR-0050); values in [`GAME-DESIGN.md`](../GAME-DESIGN.md#backend-economy-and-authority-rules-proposed).

- **Production on the stock row.** A trade's optional `production {per_hour, capacity}` is bound to its `npc_shop_stock` row at `migrate`. Every reader that locks the row applies `min(capacity, previous + elapsed × rate)` in unit-milliseconds with the database clock, writes the remainder and never moves the clock backwards. Consumption (`per_hour` < 0) drains toward zero. A view projects the level without writing it. `produced_total` keeps the stock-versus-history report balanced. A changed rate settles what the old rate earned first.
- **Orders.** `merchant.orders[]` hold a request (a good the merchant does not trade), `reward_coins` and/or `reward_items` (taken from the shelf), `lots_per_cycle`, `lots_per_character` and `cycle_hours`. A delivery settles in the commerce lock order: stock rows, `merchant_order_cycles`, then the wallet. It writes receipt kind `order` with the cycle, so the per-character count comes from receipts. **ECO07-A3** refuses an order whose rewards are worth more than its request.
- **Counters.** The Serraria, Pedreira and Mina stand in sanctuaries in their regions; the Curtume, Oficina de Fibras and Zélia's farm counter are in the capital. Their tabs are *Comprar*, *Vender*, *Trocar* and *Encomendas*. The map shows their icons, and the panel shows the NPC portrait, the place title, each good's rate (`+30/h`), lots left, the player's lots and the time to the cycle's end.

## Field provisions

The Forest Sawmill, Basalt Quarry, Highland Iron Mine and Vinewood Field Post sell healing herbs, restorative tonics and mount healing balm. The supply shelves use the apothecary's prices with smaller capacities and gradual restocking. Stocks and restocking rates are provisional until measured. The field post offers purchases and access to the character's existing personal vault. The productive establishments also retain their regional trades and supply orders. See the [personal vault contract](../contracts/C016-outpost-vault.md).

## Dinosaur commerce (ADR-0052)

Implemented and integrated ([ADR-0052](../decisions/ADR-0052-dinosaur-commerce.md)). Values are in [`GAME-DESIGN.md`](../GAME-DESIGN.md#proposed--dinosaur-commerce-adr-0052).

- **Goods are individuals.** The ranch sells `mount_instances` rows in custody (`ownership = 'stocked'`), never items. Stock, slots and restock live in `ranch_stock` and `ranch_families`. The policy file is `content/backend/ranch/grand_ranch.json`.
- **Lock order.** The buyer's `character_progression` row (revision and replay), the family rows in family order (lazy restock), then the stock row and its `mount_instances` row `FOR UPDATE`, the bag slots, and the wallet through `settle_with_merchant` into the `grand_ranch` treasury. One transaction writes the hand-over, the history entry and the `ranch_receipts` row.
- **Payment.** Coins, feed bundles (burned, never stocked), or half bundles plus the coin remainder. A bundle is never worth less than its coin price, so no buy-and-resell loop exists.

## Planned extensions (not implemented)

- **Player or clan owners.** `owner_type` and `owner_id` are already stored, and every settlement already goes through the owner-neutral treasury account. Still to do:
  - a purchase or claim flow for the counter;
  - owner-set prices (`pricing_mode: "owner"`, revalidated against A1 or a dedicated player-market rule);
  - owner withdrawals from the treasury as ordinary transfers;
  - competing merchants per counter.
- **Crafting and repairs.** A recipe is a barter whose outputs come from production rather than stock: consume the inputs into a sink, add the output to the bag, and pay a fee to the treasury or the `SystemFeeSink`. All three steps reuse the same savepoint, receipt and lock order. A repair moves no goods: it charges coins and writes the instance's durability inside the same transaction.
- **Combined offers.** Material plus coins: add a `coins` side to `BarterOfferDef`. The settlement already supports items and coins in one receipt.
- **Unique instances (weapons, mounts).** An instance is moved by identity and never re-created. A future dinosaur sale would:
  1. reserve the `MountInstanceId` row (an `item_instances`-style location such as `MarketEscrow`);
  2. settle the coins through `settle_with_merchant` or a player transfer;
  3. change the owner of the existing row, keeping its genes, level, experience, quality, rarity and saddle.

  Onboarding starters stay unsellable by rule, as `BindOnPickup` items do. None of this is enabled.
- **The `--role worker` engine.** Its in-memory `npc_buy` and `npc_sell_stack`, which still mint on sale, remain a prototype. Before it serves players, it must call this core or be retired.
