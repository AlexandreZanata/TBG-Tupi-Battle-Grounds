# TBG Origins — Economy Invariants & Reconciliation (`BE005`, `BE009`, `BE010`, `BE012`, `BE013`, `C016`)

## 0. Scope

Everything below is enforced by `BackendEngine` **in memory**. Nothing is
durable: no SQL adapter writes the `1004`–`1005` wallet, item, receipt or
outbox tables, so a restart loses all of it, and the engine acknowledges an
effect when its in-memory state changes, not after a durable commit. Making
these invariants hold across PostgreSQL transactions is **Planned** for this
engine. The live game server's Tupi Coins already hold them durably through
the PostgreSQL monetary core of ADR-0036 ([guide](../economy/TUPI-COINS.md)),
which also adds the `CharacterBank` account for the Explorer Bank; this
in-memory engine must move to that core before its shops, trade, market or
mail go live.

## 1. Invariants

1. **No negative balances**: `WalletBalance.available >= 0` and
   `reserved >= 0`. Debits check `available` only; reserved tokens cannot be
   spent. (`ledger.rs`; `integrity_and_concurrency::scenario_04`.)
2. **Double-entry zero sum & bounded in-memory logs**: every posted
   `WalletTransaction` sums to `0` across `LedgerAccount::Character(id)` and
   the system accounts `SystemMint`, `SystemBurn`, `SystemFeeSink` and
   `EscrowPool`; an unbalanced posting is refused with
   `EconomyInvariantViolation`. Both `WalletLedger` (`MAX_IN_MEMORY_LEDGER_TX =
   10_000`) and `ItemStore` (`MAX_IN_MEMORY_ITEM_TX = 10_000`) bound their
   in-memory `VecDeque` logs by folding evicted entries into zero-sum
   `checkpoint_balances` and `checkpoint_stack_supply` so reconciliation stays
   exact (`economy_fixes::ledger_and_item_transaction_logs_stay_bounded_and_reconcile_through_checkpoints`).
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
4. **Single-location unique items & bind policy**: every non-stackable
   `ItemInstanceId` is in exactly one location (`Inventory`, `Equipment`,
   `Storage`, `TradeEscrow`, `MarketEscrow`, `MailEscrow`, `PendingReward`) or
   is `Destroyed`, and its `ItemInstance::location` matches the container
   holding it. Items carry `BindPolicy` (`None`, `BindOnPickup` at mint,
   `BindOnEquip` at equip) and bound instances are refused in trade, market and
   mail (`economy_fixes::bound_items_are_refused_in_trade_market_and_mail`).
   Stack paths (NPC sell, stack listings, trade stacks, storage stacks,
   crafting inputs) refuse unique items. Stacks offered in a trade stay in
   their slot as `reserved_qty`; stacks listed on the market leave the
   inventory and live on the listing.
5. **Idempotency & 24 h expiry watermark (`BE012-I04`)**: economic and admin
   methods — including all direct-trade sub-operations (`request`, `accept`,
   `set_tokens`, `add_instance`, `add_stack`, `lock`, `cancel`, `confirm`) and
   `market_cancel_or_reclaim` — take an `OperationId` and fingerprint the
   request (SHA-256 over the operation kind and JSON-encoded arguments). The
   same id with the same fingerprint returns the stored response without side
   effects; a different fingerprint fails with `IdempotencyConflict`. Receipts
   are retained 24 h (`IDEMPOTENCY_RETENTION_MS`); compaction advances a
   per-actor watermark (`actor_watermarks`), so an `OperationId` older than
   24 h or at/below the actor watermark is refused with `BackendError::Expired`
   and never re-executed (`economy_fixes::expired_operation_id_is_refused_by_per_character_watermark_never_reexecuted`,
   `economy_fixes::trade_sub_operations_and_market_cancel_have_idempotent_receipts`).
   Only `equip_item` / `unequip_item` take no `OperationId`.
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

## 3. Reconciliation (`BackendEngine::reconcile_economy` / `reconciliation.rs`)

The routine verifies, and fails with `EconomyInvariantViolation` otherwise:

- every retained transaction, the checkpointed balances, and the whole ledger
  sum to `0`;
- no wallet is negative, and each character's `available + reserved` equals
  its checkpointed plus retained ledger entries;
- the `EscrowPool` ledger balance equals the ledger's tracked mail escrow and
  the tokens of unsettled mail;
- each character's `reserved` equals its token offers in non-terminal trades;
- every inventory slot, storage slot, pending-box entry, active/expired market
  listing and unsettled mail attachment references a valid catalog item within
  capacity and `1..=max_stack` bounds (storage slots have `reserved_qty == 0`;
  pending rewards have unique `reward_id`s);
- each character's per-item `reserved_qty` across inventory slots equals the
  exact stack quantities offered across non-terminal trades;
- total live stackable quantities across all inventories, pending boxes,
  personal storages and active/expired market listings equal
  `ItemStore::expected_stack_supply()` (checkpointed + retained item
  transaction deltas);
- every unique instance not `Destroyed` appears exactly once across inventory,
  pending-box, equipment, storage, non-terminal trade offers, `Active` or
  `Expired` listings and unsettled mail, with exact `ItemLocation`, container
  `item_id`, `owner_character_id` and durability (`<= max_durability`)
  consistency, and no bound instance sitting in trade, market or mail escrow;
  a `Destroyed` instance appears nowhere.

Coverage: `economy_fixes::reconciliation_detects_stack_drift_reserve_mismatch_container_bounds_and_location_drift`,
`economy_fixes::ledger_and_item_transaction_logs_stay_bounded_and_reconcile_through_checkpoints`,
11 of the 14 scenarios in
`crates/tbg-world-backend/tests/integrity_and_concurrency.rs`, most tests in
`tests/economy_fixes.rs`, `tests/security_fixes.rs`, and the in-process
capacity benchmark (`run_local_capacity_benchmark`) call it.
