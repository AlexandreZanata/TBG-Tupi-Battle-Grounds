//! Direct double-entry mint, burn, and marketplace purchase postings (`BE005`, `BE009`).

use crate::error::{BackendError, BackendResult};
use crate::ids::{CharacterId, OperationId, TimestampMs};

use super::{LedgerAccount, WalletEntry, WalletLedger};

impl WalletLedger {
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
}
