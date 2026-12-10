# Tupi Coins (TC)

This is the canonical guide to the game's money. [ADR-0036](../decisions/ADR-0036-tupi-coins-monetary-authority.md) records the decisions. Each section is marked **implemented** (code exists), **integrated** (the live game uses it), **planned**, or **published** (deployed). Nothing in this document is published yet.

## Definition (implemented, integrated)

| Property | Value |
| --- | --- |
| Name | Tupi Coins |
| Symbol | TC |
| Internal key | `reward_token` (unchanged; there is no second currency) |
| Smallest unit | 1 |
| Representation | Signed 64-bit integers (`bigint`), checked arithmetic, never floats |
| Initial balance | 0 |
| Real-money value | None; no conversion in or out |
| Icon | `assets/ui/icons/tupi_coin.png`, the 128 px owner-chosen minted coin with a dinosaur skull, exported from `asset_source/branding/tupi-coin.png` by `tools/assets/branding/export_desktop.py` (replaced the earlier pixel coin on 2026-12-03) |

The issuance policy lives in `content/economy/tupi-coins.json` and is compiled into the server.

## Monetary authority (implemented, integrated)

The money of record is `wallet_accounts` (materialized positions) together with the double-entry ledger (`wallet_transactions`, `wallet_entries`). `tbg_origins.monetary_authority` records which authority stands:

- **`legacy`**: before the cutover. Rewards write `character_balances`. This applies only to historical catalogs older than revision 12.
- **`ledger`**: after the cutover. `character_balances` is frozen and never read for a balance.

The cutover runs inside `tbg-world-server migrate`, which is part of every release install. It:

1. moves historical `character_balances` into the ledger once (`preview_migration`; deterministic operation ids, never twice);
2. moves coins the old vault posted to `EscrowPool outpost:<world>:<id>` into the owner's `CharacterBank`;
3. reconciles;
4. only then records `ledger` with the before and after totals in `before_report` and `after_report`.

A dirty reconciliation records its divergences and fails the release. It never changes the authority and never mints.

Under `ledger` there is no fallback:

- Login reads only `wallet_accounts`.
- A character whose wallet is missing (created by an older server during a release) receives an empty wallet only if its frozen legacy balance is zero. Otherwise its login is refused, so no stale balance is ever shown.
- A new character is created with an empty wallet.
- The reward path never creates wallet storage.

## Accounts (implemented)

| Kind | Account ref | Owner | Meaning |
| --- | --- | --- | --- |
| `Character` | `char:<id>` | the character | Wallet: available + reserved |
| `CharacterBank` | `bank:<id>` | the character | Explorer Bank (the Outpost Vault's coin page); materialized in `outpost_vaults.stored_coins` |
| `SystemMint` | `issuance:<source>` (history also `preview_reward`, `preview_migration`, `system`) | the system | Source of new coins; its total is negative |
| `SystemBurn` | `burn:<reason>` | the system | Coins destroyed for good |
| `SystemFeeSink` | `fee:<purpose>` (history `market_fee`) | the system | System fees retired from circulation |
| `MerchantTreasury` | `merchant:<id>` | the merchant (system today) | A merchant's own coins (ECO02); materialized in `merchants.treasury` |
| `EscrowPool` | `mail_escrow`, history `outpost:*` | custody | Coins held for a counterparty |

- **Scope.** Every transaction carries `world_id`; all history so far is world 1, the only world. The core locks wallets only in the operation's world, so coins cannot cross worlds by accident.
- **Future owners.** Clan, business and event treasuries are planned; merchant treasuries exist (ECO02). Each will be a new account kind with a stable owner id and explicit ownership rules, added by migration.

## Balances (implemented)

- **Available:** spendable now.
- **Reserved:** held for one operation. It is still the owner's money: the ledger account is `Character`, and `available + reserved` is the ledger sum, so reserving and releasing post no entries.
- **Bank:** coins in the Explorer Bank. They can only be withdrawn back to the wallet.

A character's total is `available + reserved + bank`, and nothing is counted twice. No position can be negative: `bigint` `CHECK` constraints and checked arithmetic enforce this.

## Ledger (implemented, integrated)

Every transaction's entries sum to zero:

| Operation | Entries |
| --- | --- |
| Issue 100 TC | `SystemMint −100`, `Character +100` |
| Transfer 50 | `Character A −50`, `Character B +50` |
| Deposit 30 | `Character −30`, `CharacterBank +30` |
| Withdraw 30 | `CharacterBank −30`, `Character +30` |
| Burn 20 | `Character −20`, `SystemBurn +20` |
| System fee 5 | `Character −5`, `SystemFeeSink +5` |
| Capture a reservation | `Character (owner) −n`, recipient `+n` |
| Buy from a merchant (ECO02) | `Character −n`, `MerchantTreasury +n` |
| Sell to a merchant (ECO02) | `MerchantTreasury −n`, `Character +n` |
| Fund a merchant (ECO02) | `SystemMint −n`, `MerchantTreasury +n` |

## Monetary core (implemented; rewards and bank integrated)

`tbg_world_backend::pg_store::monetary` is the only code that changes a balance. Every operation:

- runs inside the caller's PostgreSQL transaction;
- takes an `Operation { id, kind, world }`;
- returns `Applied { before, after }` or `Replayed`.

| Operation | Function |
| --- | --- |
| Mint | `mint(tx, policy, op, &Issuance)` |
| Burn | `burn(tx, op, payer, coins, reason)` |
| System fee | `fee(tx, op, payer, coins, purpose)` |
| Transfer | `transfer(tx, op, from, to, coins)` |
| Deposit / Withdraw | `deposit` / `withdraw(tx, op, character, coins)` |
| Reserve | `reserve(tx, op, owner, coins, purpose, expires_in_seconds)` |
| Release reservation | `release(tx, world, reservation_id)` |
| Settle reservation | `capture(tx, op, reservation_id, Recipient::{Character, Burn, FeeSink})` |
| Expire reservations | `expire(tx, world, limit)` |
| Budgets | `open_budget`, `issue_from_budget`, `close_budget` |
| Crafting cost (ECO03) | `fee` or `burn` per the station's `fee_sink`, in the craft's savepoint ([Crafting](CRAFTING.md)) |
| Weapon craft, upgrade and repair (ECO04) | The same `fee` into `SystemFeeSink` at the Weaponsmith Workshop; upgrades cost the recipe × level reached, and repairs a rate per ten missing points ([Equipment](EQUIPMENT.md)) |
| Merchant treasury (ECO02) | `fund_treasury(tx, policy, op, &Funding)`, `settle_with_merchant(tx, op, customer, merchant, to_merchant)` |
| Balance / history | `wallet_accounts` and `outpost_vaults` rows; `wallet_entries` by `char:<id>` / `bank:<id>` |
| Reconcile | `reconcile(client, world)`, `record_divergences`, `finalize_cutover` |

**Rules every operation follows:**

1. **Replay first.** A retry of a committed operation is recognized first, even when the balance has moved since. The check uses `wallet_transactions UNIQUE (operation_id, kind)`, or for reservations the reservation id.
2. **Lock order.** Locks are taken in canonical order: issuance budget, then Explorer Bank row, then wallets by ascending character id, then merchant treasuries.
3. **Validate, then write.** Funds and overflow are checked before anything is written, so a refused operation leaves nothing behind.
4. **One atomic transaction.** The balanced entries, the materialized positions, the issuance record and the budget consumption are written in the same transaction.

**Uncertain commits.** When the outcome of a commit is unknown, the caller retries with the same operation id, and the core answers `Replayed` instead of acting twice. PostgreSQL is the only authority: no in-memory balance substitutes for it while the database is unavailable.

## Issuance (implemented; creature rewards integrated)

Only server-side sources in `content/economy/tupi-coins.json` may mint, and a client never chooses a source.

| Source | State | Per event | Budget |
| --- | --- | ---: | --- |
| `creature_rewards` | enabled (the live forest-encounter reward, 1 TC per defeat) | 1,000 | no |
| `quest_rewards` | disabled (planned) | 1,000 | no |
| `world_boss_rewards` | disabled (planned) | 100,000 | required |
| `merchant_funding` | enabled: the catalog seed of a treasury and the operator's `merchant-fund` command only (ECO02) | 20,000 | no |

`monetary_issuance` records every new coin: the transaction, world, source, beneficiary (`char:<id>` or `merchant:<id>`), amount, event key (`defeat:<run>:<ordinal>`), content revision, reason and an optional budget key. One beneficiary is paid at most once per source and event.

A defeat keeps its pre-ADR-0036 operation id and its `reward_receipts` row. A reconnect, a retried message, a restart, a region transfer or a server update therefore never mints the same defeat again. Not every animal pays coins: only definitions that promise a reward do (today the forest encounter).

There is no global cap on supply. Limits are per source (per event) and per budget.

## Budgets (implemented, planned use)

`open_budget` authorizes a fixed pool, for example `World Boss Reward Pool: 10,000 TC`, before any payout. `issue_from_budget`:

1. locks only that budget row;
2. recognizes a repeated payout;
3. checks that `issued + amount ≤ authorized`;
4. mints and consumes the budget in the same transaction.

The World Boss module decides who gets what. The core validates, pays and refuses duplicates and overdrafts.

## Burn, fees and custody

| Case | Account | Leaves circulation? |
| --- | --- | --- |
| Destroyed for good (e.g. a future system service) | `SystemBurn` | yes |
| Fee kept by the system | `SystemFeeSink`; reported apart from burns | yes |
| Fee charged by a player or organization | a `transfer` to the owner; not a burn and not a system fee | no |
| Held for a counterparty | `EscrowPool` or a reservation | no; still owned |

This task adds no new mandatory fee or tax, and existing balancing is unchanged.

## Reconciliation (implemented, integrated at release)

Every entry sums to zero, so the supply equation is:

```text
minted = available + reserved + banked + treasuries + escrow + burned + system fees
         (circulating = available + reserved + banked + treasuries + escrow)
```

`reconcile` checks five things: unbalanced transactions, each wallet against its `Character` ledger sum, each bank against its `CharacterBank` sum, each merchant treasury against its `MerchantTreasury` sum, and each wallet's reserved coins against its active reservations. Merchant stock is reconciled by `tbg-world-server merchants` (ECO02). It also reports how many of the minted coins were historical (`migrated`), as opposed to new issuance.

Divergences go to `monetary_divergences` for investigation. Reconciliation never mints to close a gap. `migrate` runs the reconciliation on every release, and the operator report runs it on demand.

## Operator report (implemented)

```sh
tbg-world-server economy 24h   # or 7d, all
```

The command uses `TBG_ORIGINS_MIGRATOR_URL` and prints JSON with:

- the authority state;
- the supply: minted, migrated, circulating, available, reserved, banked, escrow, burned, fees, and whether it balances;
- issuance by source, transfer count and volume, bank deposits and withdrawals, and recorded divergences for the period.

It lists aggregates only, never a player's balance.

## Player view (implemented)

- **HUD purse:** the coin icon and `N TC`, from the authority's confirmed balance. A reward still settling shows `(+…)`, and a committed one `(+n)`; the client never adds coins on its own.
- **Explorer Bank (Outpost Vault):** a "Tupi Coins" page with the wallet and bank amounts. Both locales are supported.
- **Reserved amounts:** not shown, because no gameplay reserves coins yet.
- **Snapshots:** balances never travel in public entity snapshots. The private wallet reaches its owner in `Welcome`, the reward notice and the vault view.

## Multiplayer (integrated)

- **Rewards:** settled asynchronously by the persistence worker, outside the 20 Hz tick, with one short transaction per defeat.
- **Bank moves:** one transaction per request.
- **Simulation:** no economic query runs inside the simulation.

## Migration policy

| Situation | Behavior |
| --- | --- |
| Releases from 0.7.x | Migration 1007 and the cutover are additive and preserve every balance, bank coin and receipt |
| History | Receipts and ledger history are append-only: no deletes, no rewrites |
| Destructive reset | Never automatic; follow the reset procedure in `docs/gameplay/GENETICS-AND-MOUNT-IDENTITY.md` and get the owner's written approval |

## Using the monetary core from a new module

1. **Name an operation id that survives retries.** Derive it from your own durable identity, for example a defeat, a trade id or a request revision. A retry must reuse it.
2. **Call the core inside your transaction**, together with your own rows (a receipt, an item move), then commit.
3. **Treat `Replayed` as already done.**
4. **Map `InsufficientFunds` to a refusal for the player.**
5. **Need a new way to create coins?** Add a source to `content/economy/tupi-coins.json`, disabled until approved. Never write `wallet_accounts` or `wallet_entries` yourself.
6. **Paying a group from a fixed pool?** Open a budget first and pay with `issue_from_budget`.
7. **Holding coins while a deal is pending?** `reserve`, then `capture` or `release`.

## Known limits

- **`--role worker` / `--role gateway` backend** (not part of the live release): it keeps its own in-memory ledger for NPC shops, crafting, trade, market and mail. It must move to this core before any of those systems goes live.
- **Bank balance on the HUD.** Open the personal vault at the Explorer Bank or a field counter that offers vault access.
- **Reservations, transfers, burns, budgets and fees:** implemented and tested, but no gameplay uses them yet. Merchant trades use treasury settlements instead (ECO02, [NPC Commerce](NPC-COMMERCE.md)).
