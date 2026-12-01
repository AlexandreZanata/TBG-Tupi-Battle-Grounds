//! Double-entry balanced wallet ledger, systemic accounts, and escrow reservation invariants (`BE007`, `BE008`).

use std::collections::{BTreeMap, VecDeque};

use serde::{Deserialize, Serialize};

use crate::error::{BackendError, BackendResult};
use crate::ids::{CharacterId, OperationId, TimestampMs, Uuid128};

/// Maximum wallet transactions kept in memory before older postings fold into the balance checkpoint.
pub const MAX_IN_MEMORY_LEDGER_TX: usize = 10_000;

/// Account participating in a double-entry wallet ledger transaction.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum LedgerAccount {
    Character(CharacterId),
    SystemMint,
    SystemBurn,
    SystemFeeSink,
    EscrowPool,
}

/// One signed posting line inside a balanced `WalletTransaction`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WalletEntry {
    pub account: LedgerAccount,
    pub delta_amount: i64,
}

/// Balanced double-entry transaction (`SUM(entries.delta_amount) == 0`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WalletTransaction {
    pub tx_id: Uuid128,
    pub operation_id: OperationId,
    pub kind: String,
    pub entries: Vec<WalletEntry>,
    pub created_at_ms: TimestampMs,
}

/// Character wallet separating immediately spendable vs escrow-reserved `reward_token`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct WalletBalance {
    pub available: i64,
    pub reserved: i64,
    pub economy_revision: u64,
}

/// Authoritative wallet & double-entry ledger guaranteeing zero negative balances and exact zero-sum postings.
#[derive(Debug, Clone)]
pub struct WalletLedger {
    wallets: BTreeMap<CharacterId, WalletBalance>,
    /// Tracks escrow held outside per-character `reserved` (e.g., unclaimed mail attachments).
    external_escrow_total: i64,
    /// Cumulative zero-sum account balances folded from compacted (checkpointed) transactions.
    checkpoint_balances: BTreeMap<LedgerAccount, i64>,
    /// Count of transactions already folded into `checkpoint_balances`.
    compacted_tx_count: usize,
    /// Upper bound on retained in-memory transactions before folding oldest into the checkpoint.
    max_retained_transactions: usize,
    transactions: VecDeque<WalletTransaction>,
}

impl Default for WalletLedger {
    fn default() -> Self {
        Self {
            wallets: BTreeMap::new(),
            external_escrow_total: 0,
            checkpoint_balances: BTreeMap::new(),
            compacted_tx_count: 0,
            max_retained_transactions: MAX_IN_MEMORY_LEDGER_TX,
            transactions: VecDeque::new(),
        }
    }
}

impl WalletLedger {
    /// Sets the maximum number of retained in-memory transactions and compacts immediately.
    pub fn set_max_retained_transactions(&mut self, max_retained: usize) {
        self.max_retained_transactions = max_retained;
        self.compact_to(max_retained);
    }

    /// Folds the oldest transactions past `max_retained` into `checkpoint_balances`,
    /// preserving zero-sum ledger reconciliation in bounded memory.
    pub fn compact_to(&mut self, max_retained: usize) -> usize {
        let mut folded = 0usize;
        while self.transactions.len() > max_retained {
            let Some(tx) = self.transactions.pop_front() else {
                break;
            };
            for entry in tx.entries {
                let next = self
                    .checkpoint_balances
                    .get(&entry.account)
                    .copied()
                    .unwrap_or(0)
                    + entry.delta_amount;
                if next == 0 {
                    self.checkpoint_balances.remove(&entry.account);
                } else {
                    self.checkpoint_balances.insert(entry.account, next);
                }
            }
            self.compacted_tx_count += 1;
            folded += 1;
        }
        folded
    }

    pub fn retained_transaction_count(&self) -> usize {
        self.transactions.len()
    }

    pub fn compacted_transaction_count(&self) -> usize {
        self.compacted_tx_count
    }

    pub fn checkpoint_balances(&self) -> &BTreeMap<LedgerAccount, i64> {
        &self.checkpoint_balances
    }
    /// Ensures a wallet row exists for `character_id`.
    pub fn ensure_wallet(&mut self, character_id: CharacterId) {
        self.wallets.entry(character_id).or_insert(WalletBalance {
            available: 0,
            reserved: 0,
            economy_revision: 1,
        });
    }

    pub fn balance(&self, character_id: CharacterId) -> WalletBalance {
        self.wallets.get(&character_id).copied().unwrap_or_default()
    }

    /// Mints tokens from `SystemMint` into character `available`.
    pub fn credit_from_mint(
        &mut self,
        character_id: CharacterId,
        amount: i64,
        operation_id: OperationId,
        kind: &str,
        now_ms: TimestampMs,
    ) -> BackendResult<()> {
        if amount <= 0 {
            return Err(BackendError::InvalidInput(
                "credit amount must be > 0".into(),
            ));
        }
        self.ensure_wallet(character_id);
        let w = self.wallets.get_mut(&character_id).unwrap();
        w.available = w
            .available
            .checked_add(amount)
            .ok_or_else(|| BackendError::InvalidState("wallet overflow".into()))?;
        w.economy_revision += 1;
        self.post_balanced(
            operation_id,
            kind,
            vec![
                WalletEntry {
                    account: LedgerAccount::SystemMint,
                    delta_amount: -amount,
                },
                WalletEntry {
                    account: LedgerAccount::Character(character_id),
                    delta_amount: amount,
                },
            ],
            now_ms,
        )
    }

    /// Burns tokens from character `available` to `SystemBurn` (NPC purchase, craft fee, repair).
    pub fn debit_to_burn(
        &mut self,
        character_id: CharacterId,
        amount: i64,
        operation_id: OperationId,
        kind: &str,
        now_ms: TimestampMs,
    ) -> BackendResult<()> {
        if amount <= 0 {
            return Err(BackendError::InvalidInput(
                "debit amount must be > 0".into(),
            ));
        }
        let w = self
            .wallets
            .get_mut(&character_id)
            .ok_or_else(|| BackendError::NotFound(format!("wallet {character_id}")))?;
        if w.available < amount {
            return Err(BackendError::InsufficientFunds {
                available: w.available,
                required: amount,
            });
        }
        w.available -= amount;
        w.economy_revision += 1;
        self.post_balanced(
            operation_id,
            kind,
            vec![
                WalletEntry {
                    account: LedgerAccount::Character(character_id),
                    delta_amount: -amount,
                },
                WalletEntry {
                    account: LedgerAccount::SystemBurn,
                    delta_amount: amount,
                },
            ],
            now_ms,
        )
    }

    /// Reserves `amount` from `available` into `reserved` (preventing double-spend).
    pub fn reserve(&mut self, character_id: CharacterId, amount: i64) -> BackendResult<()> {
        if amount < 0 {
            return Err(BackendError::InvalidInput("reserve amount < 0".into()));
        }
        if amount == 0 {
            return Ok(());
        }
        let w = self
            .wallets
            .get_mut(&character_id)
            .ok_or_else(|| BackendError::NotFound(format!("wallet {character_id}")))?;
        if w.available < amount {
            return Err(BackendError::InsufficientFunds {
                available: w.available,
                required: amount,
            });
        }
        w.available -= amount;
        w.reserved = w
            .reserved
            .checked_add(amount)
            .ok_or_else(|| BackendError::InvalidState("reserved overflow".into()))?;
        w.economy_revision += 1;
        Ok(())
    }

    /// Releases previously reserved funds back to `available`.
    pub fn release_reserved(
        &mut self,
        character_id: CharacterId,
        amount: i64,
    ) -> BackendResult<()> {
        if amount == 0 {
            return Ok(());
        }
        let w = self
            .wallets
            .get_mut(&character_id)
            .ok_or_else(|| BackendError::NotFound(format!("wallet {character_id}")))?;
        if amount < 0 || w.reserved < amount {
            return Err(BackendError::InvalidState(format!(
                "cannot release {amount} from reserved {}",
                w.reserved
            )));
        }
        let available = w
            .available
            .checked_add(amount)
            .ok_or_else(|| BackendError::InvalidState("wallet overflow".into()))?;
        w.reserved -= amount;
        w.available = available;
        w.economy_revision += 1;
        Ok(())
    }

    /// Atomically transfers reserved funds from `from` to `to` (e.g., direct player trade commit).
    pub fn settle_reserved_transfer(
        &mut self,
        from: CharacterId,
        to: CharacterId,
        amount: i64,
        operation_id: OperationId,
        kind: &str,
        now_ms: TimestampMs,
    ) -> BackendResult<()> {
        if amount == 0 {
            return Ok(());
        }
        if amount < 0 || from == to {
            return Err(BackendError::InvalidInput(
                "invalid reserved transfer".into(),
            ));
        }
        self.ensure_wallet(to);
        let src = self
            .wallets
            .get_mut(&from)
            .ok_or_else(|| BackendError::NotFound(format!("wallet {from}")))?;
        if src.reserved < amount {
            return Err(BackendError::InsufficientFunds {
                available: src.reserved,
                required: amount,
            });
        }
        // The credit is computed before the debit, so an overflow changes nothing.
        let credited = self
            .wallets
            .get(&to)
            .ok_or_else(|| BackendError::NotFound(format!("wallet {to}")))?
            .available
            .checked_add(amount)
            .ok_or_else(|| BackendError::InvalidState("wallet overflow".into()))?;
        let src = self
            .wallets
            .get_mut(&from)
            .ok_or_else(|| BackendError::NotFound(format!("wallet {from}")))?;
        src.reserved -= amount;
        src.economy_revision += 1;
        let dst = self
            .wallets
            .get_mut(&to)
            .ok_or_else(|| BackendError::NotFound(format!("wallet {to}")))?;
        dst.available = credited;
        dst.economy_revision += 1;

        self.post_balanced(
            operation_id,
            kind,
            vec![
                WalletEntry {
                    account: LedgerAccount::Character(from),
                    delta_amount: -amount,
                },
                WalletEntry {
                    account: LedgerAccount::Character(to),
                    delta_amount: amount,
                },
            ],
            now_ms,
        )
    }

    /// Atomically settles a marketplace purchase: debits buyer, credits seller net, credits `SystemFeeSink`.
    pub fn settle_market_purchase(
        &mut self,
        buyer: CharacterId,
        seller: CharacterId,
        gross_price: i64,
        fee_amount: i64,
        operation_id: OperationId,
        now_ms: TimestampMs,
    ) -> BackendResult<i64> {
        if buyer == seller || gross_price <= 0 || fee_amount < 0 || fee_amount > gross_price {
            return Err(BackendError::InvalidInput(
                "invalid market settlement".into(),
            ));
        }
        self.ensure_wallet(seller);
        let buyer_wallet = self
            .wallets
            .get_mut(&buyer)
            .ok_or_else(|| BackendError::NotFound(format!("wallet {buyer}")))?;
        if buyer_wallet.available < gross_price {
            return Err(BackendError::InsufficientFunds {
                available: buyer_wallet.available,
                required: gross_price,
            });
        }
        let net_seller = gross_price - fee_amount;
        // The seller's credit is computed before the buyer is debited.
        let credited = self
            .wallets
            .get(&seller)
            .ok_or_else(|| BackendError::NotFound(format!("wallet {seller}")))?
            .available
            .checked_add(net_seller)
            .ok_or_else(|| BackendError::InvalidState("seller wallet overflow".into()))?;
        let buyer_wallet = self
            .wallets
            .get_mut(&buyer)
            .ok_or_else(|| BackendError::NotFound(format!("wallet {buyer}")))?;
        buyer_wallet.available -= gross_price;
        buyer_wallet.economy_revision += 1;
        let seller_wallet = self
            .wallets
            .get_mut(&seller)
            .ok_or_else(|| BackendError::NotFound(format!("wallet {seller}")))?;
        seller_wallet.available = credited;
        seller_wallet.economy_revision += 1;

        let mut entries = vec![WalletEntry {
            account: LedgerAccount::Character(buyer),
            delta_amount: -gross_price,
        }];
        if net_seller > 0 {
            entries.push(WalletEntry {
                account: LedgerAccount::Character(seller),
                delta_amount: net_seller,
            });
        }
        if fee_amount > 0 {
            entries.push(WalletEntry {
                account: LedgerAccount::SystemFeeSink,
                delta_amount: fee_amount,
            });
        }
        self.post_balanced(operation_id, "market_purchase", entries, now_ms)?;
        Ok(net_seller)
    }

    /// Moves funds from character `available` into `EscrowPool` (e.g., persistent mail attachment).
    pub fn deposit_to_escrow_pool(
        &mut self,
        sender: CharacterId,
        amount: i64,
        operation_id: OperationId,
        kind: &str,
        now_ms: TimestampMs,
    ) -> BackendResult<()> {
        if amount == 0 {
            return Ok(());
        }
        if amount < 0 {
            return Err(BackendError::InvalidInput("escrow amount < 0".into()));
        }
        let w = self
            .wallets
            .get_mut(&sender)
            .ok_or_else(|| BackendError::NotFound(format!("wallet {sender}")))?;
        if w.available < amount {
            return Err(BackendError::InsufficientFunds {
                available: w.available,
                required: amount,
            });
        }
        w.available -= amount;
        w.economy_revision += 1;
        self.external_escrow_total += amount;

        self.post_balanced(
            operation_id,
            kind,
            vec![
                WalletEntry {
                    account: LedgerAccount::Character(sender),
                    delta_amount: -amount,
                },
                WalletEntry {
                    account: LedgerAccount::EscrowPool,
                    delta_amount: amount,
                },
            ],
            now_ms,
        )
    }

    /// Releases funds from `EscrowPool` to recipient (mail claim) or sender (mail expiry refund).
    pub fn release_from_escrow_pool(
        &mut self,
        recipient: CharacterId,
        amount: i64,
        operation_id: OperationId,
        kind: &str,
        now_ms: TimestampMs,
    ) -> BackendResult<()> {
        if amount == 0 {
            return Ok(());
        }
        if amount < 0 || self.external_escrow_total < amount {
            return Err(BackendError::InvalidState("escrow pool underflow".into()));
        }
        self.ensure_wallet(recipient);
        let w = self
            .wallets
            .get_mut(&recipient)
            .ok_or_else(|| BackendError::NotFound(format!("wallet {recipient}")))?;
        w.available = w
            .available
            .checked_add(amount)
            .ok_or_else(|| BackendError::InvalidState("recipient wallet overflow".into()))?;
        w.economy_revision += 1;
        self.external_escrow_total -= amount;

        self.post_balanced(
            operation_id,
            kind,
            vec![
                WalletEntry {
                    account: LedgerAccount::EscrowPool,
                    delta_amount: -amount,
                },
                WalletEntry {
                    account: LedgerAccount::Character(recipient),
                    delta_amount: amount,
                },
            ],
            now_ms,
        )
    }

    fn post_balanced(
        &mut self,
        operation_id: OperationId,
        kind: &str,
        entries: Vec<WalletEntry>,
        now_ms: TimestampMs,
    ) -> BackendResult<()> {
        let sum: i64 = entries.iter().map(|e| e.delta_amount).sum();
        if sum != 0 {
            return Err(BackendError::EconomyInvariantViolation(format!(
                "unbalanced double-entry transaction {kind}: sum={sum}"
            )));
        }
        self.transactions.push_back(WalletTransaction {
            tx_id: Uuid128::random_v4()?,
            operation_id,
            kind: kind.to_string(),
            entries,
            created_at_ms: now_ms,
        });
        self.compact_to(self.max_retained_transactions);
        Ok(())
    }

    /// Verifies every ledger invariant: zero negatives, zero-sum checkpoint and postings,
    /// exact character totals, and exact escrow total.
    pub fn reconcile(&self, expected_external_escrow: i64) -> BackendResult<LedgerAuditReport> {
        let mut account_sums: BTreeMap<LedgerAccount, i64> = BTreeMap::new();
        let mut checkpoint_sum: i64 = 0;
        let mut grand_sum: i64 = 0;

        for (&account, &amount) in &self.checkpoint_balances {
            *account_sums.entry(account).or_insert(0) += amount;
            checkpoint_sum += amount;
            grand_sum += amount;
        }
        if checkpoint_sum != 0 {
            return Err(BackendError::EconomyInvariantViolation(format!(
                "ledger checkpoint sum is {checkpoint_sum}, expected 0"
            )));
        }

        for tx in &self.transactions {
            let tx_sum: i64 = tx.entries.iter().map(|e| e.delta_amount).sum();
            if tx_sum != 0 {
                return Err(BackendError::EconomyInvariantViolation(format!(
                    "tx {} sum is {tx_sum}, expected 0",
                    tx.tx_id.to_hyphenated()
                )));
            }
            for entry in &tx.entries {
                *account_sums.entry(entry.account).or_insert(0) += entry.delta_amount;
                grand_sum += entry.delta_amount;
            }
        }
        if grand_sum != 0 {
            return Err(BackendError::EconomyInvariantViolation(format!(
                "global ledger sum is {grand_sum}, expected 0"
            )));
        }

        let mut total_circulating = 0i64;
        for (&char_id, wallet) in &self.wallets {
            if wallet.available < 0 || wallet.reserved < 0 {
                return Err(BackendError::EconomyInvariantViolation(format!(
                    "negative balance on character {char_id}: available={}, reserved={}",
                    wallet.available, wallet.reserved
                )));
            }
            let expected_total = account_sums
                .get(&LedgerAccount::Character(char_id))
                .copied()
                .unwrap_or(0);
            let actual_total = wallet.available + wallet.reserved;
            if actual_total != expected_total {
                return Err(BackendError::EconomyInvariantViolation(format!(
                    "wallet mismatch on character {char_id}: actual={actual_total}, ledger={expected_total}"
                )));
            }
            total_circulating += actual_total;
        }

        let ledger_escrow = account_sums
            .get(&LedgerAccount::EscrowPool)
            .copied()
            .unwrap_or(0);
        if ledger_escrow != self.external_escrow_total || ledger_escrow != expected_external_escrow
        {
            return Err(BackendError::EconomyInvariantViolation(format!(
                "escrow mismatch: ledger={ledger_escrow}, tracked={}, expected={expected_external_escrow}",
                self.external_escrow_total
            )));
        }

        Ok(LedgerAuditReport {
            transaction_count: self.compacted_tx_count + self.transactions.len(),
            total_circulating,
            total_fee_sink: account_sums
                .get(&LedgerAccount::SystemFeeSink)
                .copied()
                .unwrap_or(0),
            total_burned: account_sums
                .get(&LedgerAccount::SystemBurn)
                .copied()
                .unwrap_or(0),
            total_minted: -account_sums
                .get(&LedgerAccount::SystemMint)
                .copied()
                .unwrap_or(0),
            external_escrow: ledger_escrow,
        })
    }

    pub fn transactions(&self) -> &VecDeque<WalletTransaction> {
        &self.transactions
    }
}

/// Summary produced by `WalletLedger::reconcile`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LedgerAuditReport {
    pub transaction_count: usize,
    pub total_circulating: i64,
    pub total_minted: i64,
    pub total_burned: i64,
    pub total_fee_sink: i64,
    pub external_escrow: i64,
}
