# TBG Origins — Economy Invariants & Reconciliation (`BE007–BE013`, `C016`)

## 1. Fundamental Invariants

Every persistent economic operation must satisfy all seven invariants at every
commit boundary:

1. **Zero Negative Balances**: `wallet_accounts.available >= 0` and
   `wallet_accounts.reserved >= 0` for every character at all times.
2. **Double-Entry Zero Sum**: For every `WalletTransaction`,
   `SUM(wallet_entries.delta_amount) == 0` across character accounts and
   systemic accounts (`SystemMint`, `SystemBurn`, `SystemFeeSink`,
   `EscrowPool`).
3. **Escrow Conservation**: Total `reserved` across all characters plus
   in-flight escrow balances equals the exact balance of `EscrowPool`. Reserved
   funds can never be double-spent across concurrent trades, market purchases,
   or mail sends.
4. **Single-Occupancy Unique Items**: Every non-stackable `ItemInstanceId`
   exists in at most one active location (`Inventory`, `Equipment`, `Storage`,
   `TradeEscrow`, `MarketEscrow`, `MailEscrow`, `PendingReward`) or is
   explicitly marked `Destroyed`. Zero duplication is possible.
5. **Strict Idempotency**: Every economic mutation carries an `OperationId` and
   SHA-256 payload fingerprint. Replaying `(operation_id, same_payload)` returns
   the persisted `OperationReceipt` without re-executing; reusing `operation_id`
   with a different payload fails with `IdempotencyConflict`.
6. **Atomic Multi-Party Settlement**: Direct trade, marketplace purchase,
   crafting, NPC buy/sell, and mail claim commit all debits, credits, fees,
   inventory transfers, and receipts inside a single ACID transaction, or roll
   back completely.
7. **Deterministic Deadlock-Free Locking**: Multi-party operations lock
   character accounts and slots in strictly ascending ID order so concurrent
   opposing trades (`A -> B` and `B -> A`) never deadlock.

## 2. Systemic Ledger Accounts

| Account | Meaning |
| --- | --- |
| `SystemMint` | Counterparty when tokens enter circulation (kill loot, quests, world events, NPC sell, audited admin grants) |
| `SystemBurn` | Counterparty when tokens leave circulation permanently (NPC purchases, crafting fees, repair/upgrade costs) |
| `SystemFeeSink` | Counterparty collecting marketplace transaction fees (`5%` default) |
| `EscrowPool` | Counterparty holding funds reserved in active direct trades or unclaimed mail attachments |

## 3. Continuous Reconciliation (`BackendEngine::reconcile_economy`)

The reconciliation routine verifies:
- Sum of all `wallet_entries` across the entire ledger == `0`.
- For every character, `available + reserved` equals the sum of all ledger
  entries posted to `LedgerAccount::Character(id)`.
- Total character `reserved` + unclaimed mail attached tokens equals the
  inverted `EscrowPool` ledger balance.
- Every `ItemInstanceId` appears in exactly one location consistent with
  `inventory_slots`, `equipment_slots`, `storage_slots`, `trade_offers`,
  `market_escrow`, `mail_messages`, and `pending_rewards`.
- Zero negative stack quantities, zero stacks exceeding `max_stack`, and zero
  `reserved_qty > quantity`.

All 20 scenarios in `crates/tbg-world-backend/tests/integrity_and_concurrency.rs`
and the 1,000-player capacity benchmark assert `reconcile_economy().is_ok()` at
completion.
