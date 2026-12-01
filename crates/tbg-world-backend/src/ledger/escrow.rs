//! Trade wallet reservations and mail `EscrowPool` postings (`BE005`, `BE008`, `BE010`).

use crate::error::{BackendError, BackendResult};
use crate::ids::{CharacterId, OperationId, TimestampMs};

use super::{LedgerAccount, WalletEntry, WalletLedger};

impl WalletLedger {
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
}
