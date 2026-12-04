# Resource Market (ECO02)

The first real commerce in the Explorer City. Davi (`resource_trader`) at the Resource Market counter buys, sells and barters the frontier's resources. His stock is finite and shared, his treasury lives in the Tupi Coins ledger, and every trade has a private receipt. The design is in [ADR-0037](../decisions/ADR-0037-universal-npc-commerce.md) and the reusable guide in [NPC Commerce](../economy/NPC-COMMERCE.md).

## Where to play

Ride to the commerce district of the capital. Approach the **Mercado de Recursos** counter and press **G**. **Tab** or the arrow keys switch between **Comprar**, **Vender** and **Escambo**. Choose an offer, set the quantity and confirm. **Histórico** lists your receipts. The purse in the HUD and in the panel changes only when the server confirms.

## In the native Linux client

[Recording (71 s, at 2× speed)](media/origins-resource-market/market-demo.mp4) · [Sale](media/origins-resource-market/sale.jpg) · [Purchase](media/origins-resource-market/purchase.jpg) · [Barter](media/origins-resource-market/barter.jpg) · [History](media/origins-resource-market/history.jpg) · [After reconnecting](media/origins-resource-market/after-reconnect.jpg)

`scripts/origins-market-demo.sh` staged a disposable world against a release `tbg-world-server serve --dev` and PostgreSQL 19. It placed two explorers at the counter, the first carrying what a hunt leaves in the bag: 12 wood, 3 capybara pelts and 4 megatherium hides. The release native client (pt-BR) ran on a private headless display and was driven with `scripts/origins-market-input.py`.

| Step | What the screen showed (authority values) |
| --- | --- |
| Counter | `[G] Mercado de Recursos · Davi`, without "Em breve". The panel shows 0 TC available, merchant funds 5,000 TC, 27 free slots, and the buy button disabled with its reason. |
| Sell 12 wood at 2 TC | HUD and panel at **24 TC**, funds 4,976, wood stock 40 → 52, 0 wood in the bag. "Venda concluída: recebeu 24 TC · #1". |
| Buy 3 plant fiber at 5 TC | **9 TC**, funds 4,991, fiber stock 40 → 37, 3 in the bag. "Compra concluída: pagou 15 TC · #2". |
| Barter 3 pelts → 1 toxodon hide | Pelt stock 20 → 23 and hide stock 10 → 9, with no coins moved. "Escambo concluído · #3". The button is then disabled because no pelts remain. |
| History | #3 barter, #2 purchase −15 TC, #1 sale +24 TC, with UTC dates and the merchant. |
| Reconnect | A new client process sees the same 9 TC, stock and owned quantities. |

`tbg-world-server merchants all` on that world reported a treasury of 4,991 TC, 12 wood and 3 pelts bought from players, 3 fiber and 1 hide sold to players, and no `treasury_vs_ledger` or `stock_vs_history` divergences. `economy all` reported **minted 5,000 = treasuries 4,991 + available 9**, balanced, with no unbalanced transactions.

**Not recorded here:**

- **Hunting.** The bag was filled with the same rows a ground-loot pickup writes; the hunt and pickup themselves were not filmed.
- **Bank round trip, second player and refusals.** These are proven by the contract below rather than filmed.
- **Windows and desktop web.** Captures are pending; the web phase is deferred by owner rule.

## Contract on PostgreSQL (two wire clients, real authority)

`scripts/origins-db-fixture.sh cargo test --locked -p tbg-world-server --test resource_market_pg -- --ignored` runs the real authority against a disposable PostgreSQL with two wire clients, Alice and Bruno, on the release path (`migrate` plus `prepare_hunting`). It checks, in order:

1. **The counter.** The merchant `resource_trader`, price list 1, revision 1, wallet 0 TC, treasury 5,000 TC, and a wood stock of 40.
2. **A sale.** Alice sells the 10 wood a hunt left in her bag, at the quoted 2 TC. Her wallet goes to 20, the treasury to 4,980 and the wood stock to 50. Receipt #1 pays +20 TC.
3. **A replay.** The same revision and terms again, as after a lost reply or a double click, return receipt #1 with the wallet still at 20.
4. **A conflict.** The same revision with another quantity returns `Conflict`.
5. **A stale quote.** Buying plant fiber at the stale price 4 returns `OfferChanged`.
6. **Too few coins.** A toxodon hide at 22 TC with 20 TC in the wallet returns `InsufficientFunds`.
7. **A purchase.** Three plant fiber at 5 TC leave a wallet of 5 and a treasury of 4,995. The fiber stock drops from 40 to 37.
8. **A barter.** Three capybara pelts for one toxodon hide: the pelt stock goes 20 → 23 and the hide stock 10 → 9, and no coins move.
9. **Missing items.** Selling wood she no longer has returns `MissingItems`.
10. **The bank.** The authority is stopped and Alice is moved to the Explorer Bank. She deposits the bartered hide and withdraws it. The authority is stopped again and she is moved back to the market.
11. **After the restart.** Her revision is 4, her wallet 5, and her history reads barter #3, purchase #2, sale #1. She sells the same hide at 9 TC, for a wallet of 14.
12. **The last fossil.** Alice and Bruno both buy it at once: one `Applied`, one `InsufficientStock`, and a stock of 0.
13. **An empty treasury.** After the treasury is emptied through the monetary core, Bruno's sale of two bones returns `MerchantNoFunds` and he keeps the bones.
14. **A full bag.** Bruno's 30-slot bag refuses a wood purchase (`InventoryFull`), and his wallet and the wood stock do not change.
15. **Out of reach.** After a restart at the capital spawn, Bruno's request is refused (`RuleRejected`) with no view.
16. **Reconciliation.** The Tupi Coins reconciliation is clean, and the merchant report shows no `treasury_vs_ledger` and no `stock_vs_history` divergences. The refusal counters cover seven reasons.

Result: **1 passed, 0 failed** in 3.6 s.

## Other checks

| Check | Result |
| --- | --- |
| `cargo test -p tbg-world-protocol` (wire 1.15, every fixture at the new minor, ECO02 round trip at full size within 20 KiB, trade bounds) | ✅ |
| `cargo test -p tbg-world-core --test p06_content_contract` (the catalog with the enabled market capabilities) | ✅ |
| `cargo check` of `tbg-world-backend`, `tbg-world-server` (lib, bin, test) and `tbg-world-client` | ✅ |
