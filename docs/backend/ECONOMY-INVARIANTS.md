# TBG Origins — Economy Invariants & Reconciliation (`BE005`, `BE009`, `BE010`, `BE012`, `BE013`, `C016`)

## 0. Scope

Everything below is enforced by `BackendEngine` **in memory**. Nothing is
durable: no SQL adapter writes the `1004`–`1005` wallet, item, receipt or
outbox tables, so a restart loses all of it, and the engine acknowledges an
effect when its in-memory state changes, not after a durable commit. Making
these invariants hold across PostgreSQL transactions is **Planned**.

## 1. Invariants

1. **No negative balances**: `WalletBalance.available >= 0` and
   `reserved >= 0`. Debits check `available` only; reserved tokens cannot be
   spent. (`ledger.rs`; `integrity_and_concurrency::scenario_04`.)
2. **Double-entry zero sum**: every posted `WalletTransaction` sums to `0`
   across `LedgerAccount::Character(id)` and the system accounts `SystemMint`,
   `SystemBurn`, `SystemFeeSink` and `EscrowPool`; an unbalanced posting is
   refused with `EconomyInvariantViolation`.
3. **Escrow conservation**:
   - *Trade escrow* lives in the wallet: `reserve` moves tokens from
     `available` to `reserved` of the same character and posts no ledger
     entry, because the character's ledger total is `available + reserved`.
     A trade commit posts `Character(from) -> Character(to)` from `reserved`.
     Each character's `reserved` must equal the tokens it offers in
     non-terminal trades.
   - *Mail escrow* is the only use of `EscrowPool`: `send_mail` posts
     `Character -> EscrowPool`; a claim or an expiry refund posts
     `EscrowPool -> Character`. `EscrowPool` must equal the tokens of mail
     neither claimed nor refunded.
   - *Market* listings escrow goods, not tokens; a purchase debits the buyer's
     `available` directly.
4. **Single-location unique items**: every non-stackable `ItemInstanceId`
   is in exactly one location (`Inventory`, `Equipment`, `Storage`,
   `TradeEscrow`, `MarketEscrow`, `MailEscrow`, `PendingReward`) or is
   `Destroyed`. Stack paths (NPC sell, stack listings, trade stacks, storage
   stacks, crafting inputs) refuse unique items. Stacks offered in a trade
   stay in their slot as `reserved_qty`; stacks listed on the market leave
   the inventory and live on the listing.
5. **Idempotency**: an economic or admin method takes an `OperationId` and
   fingerprints its request (SHA-256 over the operation kind and the
   JSON-encoded arguments). The same id with the same fingerprint returns the
   stored response without side effects; a different fingerprint fails with
   `IdempotencyConflict`. Receipts are kept 24 h (`RECORD_RETENTION_MS`) and
   then dropped by the sweep, after which a retried id executes again.
   Trade request, accept, lock and cancel, trade stack, instance and token
   offers, market cancel or reclaim, and equip take no `OperationId`.
6. **All-or-nothing settlement**: each method checks every precondition
   before its first mutation. Trade settlement runs first on copies of both
   inventories and the item store, and a trade that cannot settle is
   cancelled with its escrow returned; kill, quest and world-event rewards are
   delivered first to a copy of the inventory. There is no database
   transaction behind this.
7. **Lock ordering (Planned)**: the engine is single-threaded (`&mut self`),
   so it takes no locks. `transactions::ordered_pair` (ascending
   `CharacterId`) has no caller; ordered row locking belongs to the future SQL
   adapter.

## 2. System Ledger Accounts

| Account | Counterparty for |
| --- | --- |
| `SystemMint` | Kill rewards, quest rewards, world-event rewards, NPC sales, admin grants (Admin only) |
| `SystemBurn` | NPC purchases, crafting and upgrade fees (`crafting_fee`), repairs |
| `SystemFeeSink` | Marketplace fees |
| `EscrowPool` | Tokens attached to unsettled mail |

**Marketplace fee**: `fee = ceil(gross_price × market_fee_bps / 10_000)` for a
positive price, so any sale pays at least 1 token while `market_fee_bps > 0`;
the seller receives `gross_price - fee`. `market_fee_bps` comes from
`content/backend/progression/levels.json` (`500` = 5% in the current bundle)
and is refused above `2_500`.

## 3. Reconciliation (`BackendEngine::reconcile_economy`)

The routine verifies, and fails with `EconomyInvariantViolation` otherwise:

- every transaction and the whole ledger sum to `0`;
- no wallet is negative, and each character's `available + reserved` equals
  the sum of its ledger entries;
- the `EscrowPool` ledger balance equals the ledger's tracked mail escrow and
  the tokens of unsettled mail;
- each character's `reserved` equals its token offers in non-terminal trades;
- every inventory slot's item exists in the active catalog, with
  `1 <= quantity <= max_stack` and `reserved_qty <= quantity`;
- every unique instance not `Destroyed` appears exactly once across inventory
  and pending-box slots, equipment, storage, non-terminal trade offers,
  `Active` or `Expired` listings and unsettled mail; a `Destroyed` one appears
  nowhere.

It does not check storage stack bounds, pending-box stack entries, market
stack listings or the item transaction log.

Coverage: 11 of the 14 scenarios in
`crates/tbg-world-backend/tests/integrity_and_concurrency.rs` (all but
`scenario_01`, `scenario_10` and `scenario_11`), 7 of the 10 tests in
`tests/economy_fixes.rs`, one test in `tests/security_fixes.rs`, and the
in-process capacity benchmark (`run_local_capacity_benchmark`) call it.
