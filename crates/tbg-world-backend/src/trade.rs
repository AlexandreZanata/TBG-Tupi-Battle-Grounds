//! Nine-state direct player trade state machine with coin/item escrow and revision invalidation (`BE011`).

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::error::{BackendError, BackendResult};
use crate::ids::{CharacterId, ItemInstanceId, TimestampMs, TradeId};

/// Canonical nine-state trade lifecycle (`BE011`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum TradeState {
    Requested,
    Active,
    LockedA,
    LockedB,
    BothLocked,
    Committing,
    Completed,
    Cancelled,
    Expired,
}

/// One side's currently escrowed trade offer.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct TradeSideOffer {
    pub tokens: i64,
    pub stack_items: BTreeMap<String, u32>,
    pub unique_instances: Vec<ItemInstanceId>,
    pub confirmed_revision: Option<u64>,
}

/// Active or completed direct player trade session (`tbg_origins.trade_sessions`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TradeSession {
    pub trade_id: TradeId,
    pub region_id: String,
    pub char_a: CharacterId,
    pub char_b: CharacterId,
    pub state: TradeState,
    pub offer_revision: u64,
    pub offer_a: TradeSideOffer,
    pub offer_b: TradeSideOffer,
    pub created_at_ms: TimestampMs,
    pub expires_at_ms: TimestampMs,
}

impl TradeSession {
    pub const TRADE_RADIUS_CM: u32 = 800;
    pub const TRADE_TTL_MS: u64 = 120_000;

    pub fn is_terminal(&self) -> bool {
        matches!(
            self.state,
            TradeState::Completed | TradeState::Cancelled | TradeState::Expired
        )
    }

    pub fn is_participant(&self, character_id: CharacterId) -> bool {
        self.char_a == character_id || self.char_b == character_id
    }

    pub fn side_mut(&mut self, character_id: CharacterId) -> BackendResult<&mut TradeSideOffer> {
        if character_id == self.char_a {
            Ok(&mut self.offer_a)
        } else if character_id == self.char_b {
            Ok(&mut self.offer_b)
        } else {
            Err(BackendError::PermissionDenied(
                "not a trade participant".into(),
            ))
        }
    }

    /// Any offer modification bumps `offer_revision`, clears locks, and invalidates confirmations.
    pub fn bump_revision_and_unlock(&mut self) {
        self.offer_revision += 1;
        self.offer_a.confirmed_revision = None;
        self.offer_b.confirmed_revision = None;
        if matches!(
            self.state,
            TradeState::LockedA | TradeState::LockedB | TradeState::BothLocked
        ) {
            self.state = TradeState::Active;
        }
    }

    /// Transitions lock state when participant `character_id` locks their offer.
    pub fn lock_side(&mut self, character_id: CharacterId) -> BackendResult<TradeState> {
        self.state = match (
            self.state,
            character_id == self.char_a,
            character_id == self.char_b,
        ) {
            (TradeState::Active, true, false) => TradeState::LockedA,
            (TradeState::Active, false, true) => TradeState::LockedB,
            (TradeState::LockedA, false, true) | (TradeState::LockedB, true, false) => {
                TradeState::BothLocked
            }
            (TradeState::LockedA, true, false) => TradeState::LockedA,
            (TradeState::LockedB, false, true) => TradeState::LockedB,
            (TradeState::BothLocked, _, _) => TradeState::BothLocked,
            _ => {
                return Err(BackendError::InvalidState(format!(
                    "cannot lock trade in state {:?}",
                    self.state
                )));
            }
        };
        Ok(self.state)
    }
}
