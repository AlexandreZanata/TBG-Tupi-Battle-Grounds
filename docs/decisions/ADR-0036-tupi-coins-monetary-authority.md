# ADR-0036: Tupi Coins and One Monetary Authority

- **Status:** Proposed. Requested by the owner on 2026-12-03. Only targeted PostgreSQL checks have run, and nothing is deployed.
- **Date:** 2026-12-03
- **Extends:** BE25 cutover Decision 1 (`docs/backend/DATA-MODEL.md` §4), ADR-0034 (Outpost Vault), C015 and C016.
- **Guide:** [`docs/economy/TUPI-COINS.md`](../economy/TUPI-COINS.md)

## Context

The game's only currency was the preview `reward_token`, shown as "tokens" or "fichas". Several problems made the money of record unclear:

- Rewards wrote `wallet_accounts` and the ledger whenever those tables existed, but nothing recorded whether the cutover had happened.
- Login silently fell back to `character_balances`.
- The vault copied a legacy balance into `wallet_accounts` without a ledger entry, so a later backfill could count it twice.
- Vault deposits posted to `EscrowPool outpost:*` with random operation ids, although the owner still owns those coins.
- Reconciliation ignored the vault, and transactions had no world scope.

The owner asked for one consolidated currency and a reusable monetary foundation for future modules: World Boss pools, NPC sales, trade, market, organizations and taxes.

## Decision

1. **One currency.** The currency is **Tupi Coins (TC)**, with the unchanged internal key `reward_token`. It is an integer whose smallest unit is 1, starts at 0 and has no real-money value. The owner approved the icon: a worn gold pixel coin with a T and a raptor (`tools/ui/tupi_coin.py`). *Amended 2026-12-03:* the owner replaced it with the minted gold coin bearing a dinosaur skull (`asset_source/branding/tupi-coin.png`, exported by `tools/assets/branding/export_desktop.py`); the pixel generator was retired.
2. **One authority with an explicit state.** Migration 1007 adds `monetary_authority` (`legacy` or `ledger`). `tbg-world-server migrate`:
   - backfills legacy balances once;
   - reclassifies old vault escrow into `CharacterBank`;
   - reconciles;
   - switches to `ledger` only when the reconciliation is clean, storing the before and after reports.

   After the cutover, `character_balances` is frozen and nothing falls back to it.
3. **One monetary core.** `tbg_world_backend::pg_store::monetary` provides mint, burn, fee, transfer, deposit, withdraw, reserve, release, capture, expire, budgets and reconciliation. Every operation:
   - runs inside the caller's PostgreSQL transaction;
   - recognizes a replay first;
   - locks budget, then bank, then wallets in ascending id;
   - validates before any write;
   - posts zero-sum entries.

   The live reward and vault paths call it, and no other code writes a balance.
4. **The Explorer Bank is the owner's own account.** The new account kind is `CharacterBank` (`bank:<id>`), materialized in `outpost_vaults.stored_coins`. Escrow now means custody for a counterparty only.
5. **Declarative issuance.** `content/economy/tupi-coins.json` lists the sources allowed to mint, each with a per-event cap and a budget requirement. Today only `creature_rewards` is enabled. `monetary_issuance` records source, beneficiary, amount, event, content revision and reason. Each beneficiary is paid at most once per source and event.
6. **Budgets.** `issuance_budgets` holds fixed pools authorized before payout, such as a World Boss pool, and never overdraws.
7. **Reconciliation never mints.** The supply equation `minted = available + reserved + banked + escrow + burned + fees` and the per-account checks run at every release and on demand (`tbg-world-server economy 24h|7d|all`). Divergences are recorded in `monetary_divergences`.
8. **The client shows only confirmed balances.** The HUD purse shows the icon and `N TC`. A settling reward shows `(+…)`. The Explorer Bank page is titled "Tupi Coins".

## Consequences

**Benefits**

- One place changes money, and future modules have a documented contract for using it.
- A retried, reconnected or restarted reward is still paid once, because existing reward operation ids are unchanged.
- An operator can answer "how many TC exist, where they are and where they came from" without reading player rows.

**Costs and risks**

- The release migration fails rather than switching authority when the reconciliation is dirty. An operator must then investigate the recorded divergences.
- A character whose wallet is missing while its frozen legacy balance is positive cannot log in until the operator investigates.
- The `--role worker` backend keeps its in-memory `WalletLedger` until it is migrated. It is not part of the live release.

## Reopen when

- A second currency, a real-money purchase, or a global supply cap is proposed.
- Multiple worlds need cross-world transfers.
- Organization, merchant or event treasuries need new account kinds and ownership rules.
