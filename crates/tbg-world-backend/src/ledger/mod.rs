//! Double-entry zero-sum `reward_token` wallet ledger façade (`BE005`, `BE010`).

mod checkpoints;
mod escrow;
mod postings;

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

    /// Hydrates a character wallet row loaded from PostgreSQL on restart (`BE25` F3).
    pub fn hydrate_wallet(&mut self, character_id: CharacterId, balance: WalletBalance) {
        self.wallets.insert(character_id, balance);
    }

    /// Hydrates the cumulative zero-sum checkpoint balance for one `LedgerAccount` from PostgreSQL.
    pub fn hydrate_checkpoint_balance(&mut self, account: LedgerAccount, total_delta: i64) {
        if total_delta != 0 {
            self.checkpoint_balances.insert(account, total_delta);
        }
        if account == LedgerAccount::EscrowPool {
            self.external_escrow_total = total_delta.max(0);
        }
    }

    /// Mints tokens from `SystemMint` into character `available`.

    pub(super) fn post_balanced(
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

    pub fn transactions(&self) -> &VecDeque<WalletTransaction> {
        &self.transactions
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LedgerAuditReport {
    pub transaction_count: usize,
    pub total_circulating: i64,
    pub total_minted: i64,
    pub total_burned: i64,
    pub total_fee_sink: i64,
    pub external_escrow: i64,
}
