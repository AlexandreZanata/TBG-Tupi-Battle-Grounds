//! Direct player-to-player trade offer lifecycle, locking, and cancellation (`BE008`, `BE012`).

use crate::error::{BackendError, BackendResult};
use crate::ids::{CharacterId, ItemInstanceId, OperationId, TimestampMs, TradeId, Uuid128};
use crate::items::ItemLocation;
use crate::trade::{TradeSession, TradeState};
use crate::transactions::{ReceiptCheck, fingerprint_payload};

use super::BackendEngine;
use super::support::{char_actor, stackable_item};

impl BackendEngine {
    pub fn trade_request(
        &mut self,
        char_a: CharacterId,
        char_b: CharacterId,
        operation_id: OperationId,
        now_ms: TimestampMs,
    ) -> BackendResult<TradeId> {
        self.ensure_db_available()?;
        let actor = char_actor(char_a);
        let fp = fingerprint_payload("trade_request", &(char_a, char_b))?;
        if let ReceiptCheck::Replay(r) =
            self.receipts
                .check_for_actor(&actor, operation_id, fp, now_ms)?
        {
            return serde_json::from_str(&r.response_json)
                .map_err(|e| BackendError::InvalidState(format!("decode replay: {e}")));
        }
        self.maybe_maintain(now_ms);
        self.ensure_trade_room(char_a)?;
        self.ensure_trade_room(char_b)?;
        if char_a == char_b {
            return Err(BackendError::SelfActionForbidden(
                "cannot trade with self".into(),
            ));
        }
        let prof_a = self
            .characters
            .get(&char_a)
            .ok_or_else(|| BackendError::NotFound("char_a".into()))?;
        let prof_b = self
            .characters
            .get(&char_b)
            .ok_or_else(|| BackendError::NotFound("char_b".into()))?;
        if prof_a.region_id != prof_b.region_id
            || !prof_a.within_radius_cm(prof_b.x_cm, prof_b.z_cm, TradeSession::TRADE_RADIUS_CM)
        {
            return Err(BackendError::OutOfRange(
                "trade participants must be in same region and within trade radius".into(),
            ));
        }
        let trade_id = Uuid128::random_v4()?;
        self.trades.insert(
            trade_id,
            TradeSession {
                trade_id,
                region_id: prof_a.region_id.clone(),
                char_a,
                char_b,
                state: TradeState::Requested,
                offer_revision: 1,
                offer_a: Default::default(),
                offer_b: Default::default(),
                created_at_ms: now_ms,
                expires_at_ms: now_ms.saturating_add(TradeSession::TRADE_TTL_MS),
            },
        );
        self.record_committed_receipt(operation_id, actor, "trade_request", fp, &trade_id, now_ms)?;
        Ok(trade_id)
    }

    pub fn trade_accept(
        &mut self,
        trade_id: TradeId,
        acceptor: CharacterId,
        operation_id: OperationId,
        now_ms: TimestampMs,
    ) -> BackendResult<()> {
        self.ensure_db_available()?;
        let actor = char_actor(acceptor);
        let fp = fingerprint_payload("trade_accept", &(trade_id, acceptor))?;
        if let ReceiptCheck::Replay(_) =
            self.receipts
                .check_for_actor(&actor, operation_id, fp, now_ms)?
        {
            return Ok(());
        }
        let expired = now_ms
            >= self
                .trades
                .get(&trade_id)
                .ok_or_else(|| BackendError::NotFound("trade not found".into()))?
                .expires_at_ms;
        if expired {
            // Expiry always runs the rollback, so nothing stays reserved.
            self.cancel_trade_internal(trade_id, true, now_ms)?;
            return Err(BackendError::Expired("trade expired".into()));
        }
        let trade = self
            .trades
            .get_mut(&trade_id)
            .ok_or_else(|| BackendError::NotFound("trade not found".into()))?;
        if trade.char_b != acceptor || trade.state != TradeState::Requested {
            return Err(BackendError::InvalidState("cannot accept trade".into()));
        }
        trade.state = TradeState::Active;
        self.record_committed_receipt(operation_id, actor, "trade_accept", fp, &true, now_ms)?;
        Ok(())
    }

    /// Sets escrowed `reward_token` offer for one participant, bumping `offer_revision` and resetting locks.
    pub fn trade_set_tokens(
        &mut self,
        trade_id: TradeId,
        character_id: CharacterId,
        new_tokens: i64,
        operation_id: OperationId,
        now_ms: TimestampMs,
    ) -> BackendResult<u64> {
        self.ensure_db_available()?;
        if new_tokens < 0 {
            return Err(BackendError::InvalidInput("negative trade tokens".into()));
        }
        let actor = char_actor(character_id);
        let fp = fingerprint_payload("trade_set_tokens", &(trade_id, character_id, new_tokens))?;
        if let ReceiptCheck::Replay(r) =
            self.receipts
                .check_for_actor(&actor, operation_id, fp, now_ms)?
        {
            return serde_json::from_str(&r.response_json)
                .map_err(|e| BackendError::InvalidState(format!("decode replay: {e}")));
        }
        let prev_tokens = {
            let trade = self
                .trades
                .get(&trade_id)
                .ok_or_else(|| BackendError::NotFound("trade not found".into()))?;
            if now_ms >= trade.expires_at_ms {
                return Err(BackendError::Expired("trade expired".into()));
            }
            if !matches!(
                trade.state,
                TradeState::Active
                    | TradeState::LockedA
                    | TradeState::LockedB
                    | TradeState::BothLocked
            ) {
                return Err(BackendError::InvalidState("trade not editable".into()));
            }
            if character_id == trade.char_a {
                trade.offer_a.tokens
            } else if character_id == trade.char_b {
                trade.offer_b.tokens
            } else {
                return Err(BackendError::PermissionDenied("not participant".into()));
            }
        };

        if new_tokens > prev_tokens {
            self.ledger
                .reserve(character_id, new_tokens - prev_tokens)?;
        } else if prev_tokens > new_tokens {
            self.ledger
                .release_reserved(character_id, prev_tokens - new_tokens)?;
        }
        let rev = {
            let trade = self.trades.get_mut(&trade_id).unwrap();
            trade.side_mut(character_id)?.tokens = new_tokens;
            trade.bump_revision_and_unlock();
            trade.offer_revision
        };
        self.record_committed_receipt(operation_id, actor, "trade_set_tokens", fp, &rev, now_ms)?;
        Ok(rev)
    }

    /// Escrows a unique item instance into a direct trade (single-occupancy prevents offering in two trades!).
    pub fn trade_add_instance(
        &mut self,
        trade_id: TradeId,
        character_id: CharacterId,
        instance_id: ItemInstanceId,
        operation_id: OperationId,
        now_ms: TimestampMs,
    ) -> BackendResult<u64> {
        self.ensure_db_available()?;
        let actor = char_actor(character_id);
        let fp = fingerprint_payload("trade_add_instance", &(trade_id, character_id, instance_id))?;
        if let ReceiptCheck::Replay(r) =
            self.receipts
                .check_for_actor(&actor, operation_id, fp, now_ms)?
        {
            return serde_json::from_str(&r.response_json)
                .map_err(|e| BackendError::InvalidState(format!("decode replay: {e}")));
        }
        {
            let trade = self
                .trades
                .get(&trade_id)
                .ok_or_else(|| BackendError::NotFound("trade not found".into()))?;
            if now_ms >= trade.expires_at_ms {
                return Err(BackendError::Expired("trade expired".into()));
            }
            if !trade.is_participant(character_id) {
                return Err(BackendError::PermissionDenied("not participant".into()));
            }
            if !matches!(
                trade.state,
                TradeState::Active
                    | TradeState::LockedA
                    | TradeState::LockedB
                    | TradeState::BothLocked
            ) {
                return Err(BackendError::InvalidState("trade not editable".into()));
            }
        }
        let inst = self
            .items
            .get(instance_id)
            .ok_or_else(|| BackendError::NotFound("instance not found".into()))?;
        if inst.bound {
            return Err(BackendError::ItemUnavailable(
                "bound item cannot be traded".into(),
            ));
        }
        // Removing from character inventory + moving into TradeEscrow guarantees it CANNOT be offered twice!
        self.inventories
            .get_mut(&character_id)
            .ok_or_else(|| BackendError::NotFound("inventory".into()))?
            .remove_instance(instance_id)?;
        self.items.move_instance(
            instance_id,
            Some(character_id),
            ItemLocation::TradeEscrow {
                trade_id,
                owner_id: character_id,
            },
        )?;
        let rev = {
            let trade = self.trades.get_mut(&trade_id).unwrap();
            trade
                .side_mut(character_id)?
                .unique_instances
                .push(instance_id);
            trade.bump_revision_and_unlock();
            trade.offer_revision
        };
        self.record_committed_receipt(operation_id, actor, "trade_add_instance", fp, &rev, now_ms)?;
        Ok(rev)
    }

    pub fn trade_add_stack(
        &mut self,
        trade_id: TradeId,
        character_id: CharacterId,
        item_id: &str,
        qty: u32,
        operation_id: OperationId,
        now_ms: TimestampMs,
    ) -> BackendResult<u64> {
        self.ensure_db_available()?;
        if qty == 0 {
            return Err(BackendError::InvalidInput("qty must be > 0".into()));
        }
        let actor = char_actor(character_id);
        let fp = fingerprint_payload("trade_add_stack", &(trade_id, character_id, item_id, qty))?;
        if let ReceiptCheck::Replay(r) =
            self.receipts
                .check_for_actor(&actor, operation_id, fp, now_ms)?
        {
            return serde_json::from_str(&r.response_json)
                .map_err(|e| BackendError::InvalidState(format!("decode replay: {e}")));
        }
        {
            let trade = self
                .trades
                .get(&trade_id)
                .ok_or_else(|| BackendError::NotFound("trade not found".into()))?;
            if now_ms >= trade.expires_at_ms || !trade.is_participant(character_id) {
                return Err(BackendError::InvalidState(
                    "trade invalid or expired".into(),
                ));
            }
            // The same editable states as instances: a closed trade never reserves.
            if !matches!(
                trade.state,
                TradeState::Active
                    | TradeState::LockedA
                    | TradeState::LockedB
                    | TradeState::BothLocked
            ) {
                return Err(BackendError::InvalidState("trade not editable".into()));
            }
        }
        stackable_item(self.content.active(), item_id)?;
        self.inventories
            .get_mut(&character_id)
            .ok_or_else(|| BackendError::NotFound("inventory".into()))?
            .reserve_stack(item_id, qty)?;
        let rev = {
            let trade = self.trades.get_mut(&trade_id).unwrap();
            *trade
                .side_mut(character_id)?
                .stack_items
                .entry(item_id.to_string())
                .or_insert(0) += qty;
            trade.bump_revision_and_unlock();
            trade.offer_revision
        };
        self.record_committed_receipt(operation_id, actor, "trade_add_stack", fp, &rev, now_ms)?;
        Ok(rev)
    }

    pub fn trade_lock(
        &mut self,
        trade_id: TradeId,
        character_id: CharacterId,
        operation_id: OperationId,
        now_ms: TimestampMs,
    ) -> BackendResult<TradeState> {
        self.ensure_db_available()?;
        let actor = char_actor(character_id);
        let fp = fingerprint_payload("trade_lock", &(trade_id, character_id))?;
        if let ReceiptCheck::Replay(r) =
            self.receipts
                .check_for_actor(&actor, operation_id, fp, now_ms)?
        {
            return serde_json::from_str(&r.response_json)
                .map_err(|e| BackendError::InvalidState(format!("decode replay: {e}")));
        }
        let state = {
            let trade = self
                .trades
                .get_mut(&trade_id)
                .ok_or_else(|| BackendError::NotFound("trade not found".into()))?;
            if now_ms >= trade.expires_at_ms {
                return Err(BackendError::Expired("trade expired".into()));
            }
            trade.lock_side(character_id)?
        };
        self.record_committed_receipt(operation_id, actor, "trade_lock", fp, &state, now_ms)?;
        Ok(state)
    }
}
