//! Bounded ledger history compaction into zero-sum checkpoints and full audit reconciliation (`BE005`).

use std::collections::BTreeMap;

use crate::error::{BackendError, BackendResult};

use super::{LedgerAccount, LedgerAuditReport, WalletLedger};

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
}
