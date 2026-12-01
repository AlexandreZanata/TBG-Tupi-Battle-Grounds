//! Atomic direct trade terminal transitions: confirmation, cancellation, rehearsal, and escrow rollback (`BE008`, `BE010`, `BE012`).

use crate::content::BackendCatalog;
use crate::error::{BackendError, BackendResult};
use crate::ids::{CharacterId, OperationId, TimestampMs, TradeId};
use crate::trade::{TradeSession, TradeState};
use crate::transactions::{DomainEvent, ReceiptCheck, fingerprint_payload};

use super::BackendEngine;
use super::support::{TRADE_CANCEL_ACTOR, char_actor};

impl BackendEngine {
    /// Confirms a locked trade at `expected_revision`; once both confirm, settles atomically in canonical lock order.
    pub fn trade_confirm(
        &mut self,
        trade_id: TradeId,
        character_id: CharacterId,
        expected_revision: u64,
        operation_id: OperationId,
        now_ms: TimestampMs,
    ) -> BackendResult<TradeState> {
        self.ensure_db_available()?;
        let actor = char_actor(character_id);
        let fp = fingerprint_payload(
            "trade_confirm",
            &(trade_id, character_id, expected_revision),
        )?;
        if let ReceiptCheck::Replay(r) =
            self.receipts
                .check_for_actor(&actor, operation_id, fp, now_ms)?
        {
            return serde_json::from_str(&r.response_json)
                .map_err(|e| BackendError::InvalidState(format!("decode replay: {e}")));
        }

        let both_confirmed = {
            let trade = self
                .trades
                .get_mut(&trade_id)
                .ok_or_else(|| BackendError::NotFound("trade not found".into()))?;
            if now_ms >= trade.expires_at_ms {
                return Err(BackendError::Expired("trade expired".into()));
            }
            if trade.state != TradeState::BothLocked {
                return Err(BackendError::InvalidState(format!(
                    "trade must be BothLocked to confirm, got {:?}",
                    trade.state
                )));
            }
            if trade.offer_revision != expected_revision {
                return Err(BackendError::InvalidState("offer revision changed".into()));
            }
            let rev = trade.offer_revision;
            trade.side_mut(character_id)?.confirmed_revision = Some(rev);
            trade.offer_a.confirmed_revision == Some(rev)
                && trade.offer_b.confirmed_revision == Some(rev)
        };

        if !both_confirmed {
            // The first confirmation is applied too: a retry replays it.
            self.record_committed_receipt(
                operation_id,
                format!("char:{character_id}"),
                "trade_confirm",
                fp,
                &TradeState::BothLocked,
                now_ms,
            )?;
            return Ok(TradeState::BothLocked);
        }

        // Settlement is rehearsed on copies first, so no step below can fail
        // halfway; a trade that cannot settle is cancelled untouched.
        let catalog = self.content.active().clone();
        let candidate = self
            .trades
            .get(&trade_id)
            .ok_or_else(|| BackendError::NotFound("trade missing".into()))?
            .clone();
        if let Err(e) = self.rehearse_trade_settlement(&catalog, &candidate) {
            self.rollback_trade_escrow(trade_id, TradeState::Cancelled, now_ms)?;
            return Err(e);
        }
        // Transition explicitly through Committing -> Completed (serialized against cancel/disconnect!).
        let trade_snapshot = {
            let trade = self
                .trades
                .get_mut(&trade_id)
                .ok_or_else(|| BackendError::NotFound("trade missing".into()))?;
            trade.state = TradeState::Committing;
            trade.clone()
        };

        // Settle reserved tokens atomically in ledger.
        if trade_snapshot.offer_a.tokens > 0 {
            self.ledger.settle_reserved_transfer(
                trade_snapshot.char_a,
                trade_snapshot.char_b,
                trade_snapshot.offer_a.tokens,
                operation_id,
                "trade_commit_a_to_b",
                now_ms,
            )?;
        }
        if trade_snapshot.offer_b.tokens > 0 {
            self.ledger.settle_reserved_transfer(
                trade_snapshot.char_b,
                trade_snapshot.char_a,
                trade_snapshot.offer_b.tokens,
                operation_id,
                "trade_commit_b_to_a",
                now_ms,
            )?;
        }

        // Transfer stackable items.
        for (item_id, &qty) in &trade_snapshot.offer_a.stack_items {
            self.inventories
                .get_mut(&trade_snapshot.char_a)
                .unwrap()
                .consume_reserved_stack(item_id, qty)?;
            self.inventories
                .get_mut(&trade_snapshot.char_b)
                .unwrap()
                .add_stack(&catalog, item_id, qty)?;
        }
        for (item_id, &qty) in &trade_snapshot.offer_b.stack_items {
            self.inventories
                .get_mut(&trade_snapshot.char_b)
                .unwrap()
                .consume_reserved_stack(item_id, qty)?;
            self.inventories
                .get_mut(&trade_snapshot.char_a)
                .unwrap()
                .add_stack(&catalog, item_id, qty)?;
        }

        // Transfer unique item instances from TradeEscrow into recipient inventories.
        for &inst_id in &trade_snapshot.offer_a.unique_instances {
            self.inventories
                .get_mut(&trade_snapshot.char_b)
                .unwrap()
                .add_instance(&mut self.items, inst_id)?;
        }
        for &inst_id in &trade_snapshot.offer_b.unique_instances {
            self.inventories
                .get_mut(&trade_snapshot.char_a)
                .unwrap()
                .add_instance(&mut self.items, inst_id)?;
        }

        if let Some(trade) = self.trades.get_mut(&trade_id) {
            trade.state = TradeState::Completed;
        }
        self.metrics.trades_completed_total += 1;
        self.emit_domain_event(
            operation_id,
            "commerce",
            DomainEvent::TradeCompleted {
                char_a: trade_snapshot.char_a,
                char_b: trade_snapshot.char_b,
            },
            now_ms,
        );
        self.record_committed_receipt(
            operation_id,
            format!("char:{character_id}"),
            "trade_confirm",
            fp,
            &TradeState::Completed,
            now_ms,
        )?;
        Ok(TradeState::Completed)
    }

    /// Run the whole settlement on copies of both inventories and the item
    /// store: the real settlement then cannot fail on space (BE010-I03).
    fn rehearse_trade_settlement(
        &self,
        catalog: &BackendCatalog,
        trade: &TradeSession,
    ) -> BackendResult<()> {
        let inventory = |id: CharacterId| {
            self.inventories
                .get(&id)
                .cloned()
                .ok_or_else(|| BackendError::NotFound(format!("inventory {id}")))
        };
        let mut inv_a = inventory(trade.char_a)?;
        let mut inv_b = inventory(trade.char_b)?;
        let mut items = self.items.clone();
        for (item_id, &qty) in &trade.offer_a.stack_items {
            inv_a.consume_reserved_stack(item_id, qty)?;
        }
        for (item_id, &qty) in &trade.offer_b.stack_items {
            inv_b.consume_reserved_stack(item_id, qty)?;
        }
        let full = |_| BackendError::InventoryFull;
        for (item_id, &qty) in &trade.offer_a.stack_items {
            inv_b.add_stack(catalog, item_id, qty).map_err(full)?;
        }
        for (item_id, &qty) in &trade.offer_b.stack_items {
            inv_a.add_stack(catalog, item_id, qty).map_err(full)?;
        }
        for &inst_id in &trade.offer_a.unique_instances {
            inv_b.add_instance(&mut items, inst_id).map_err(full)?;
        }
        for &inst_id in &trade.offer_b.unique_instances {
            inv_a.add_instance(&mut items, inst_id).map_err(full)?;
        }
        Ok(())
    }

    /// Return every escrowed token, stack and instance and set the terminal
    /// state. Room for the returning instances is checked before anything
    /// moves; an instance whose slot was taken meanwhile goes to the pending box.
    pub(super) fn rollback_trade_escrow(
        &mut self,
        trade_id: TradeId,
        terminal_state: TradeState,
        now_ms: TimestampMs,
    ) -> BackendResult<()> {
        let snap = self
            .trades
            .get(&trade_id)
            .ok_or_else(|| BackendError::NotFound("trade missing".into()))?
            .clone();
        for (owner, offer) in [(snap.char_a, &snap.offer_a), (snap.char_b, &snap.offer_b)] {
            let room = self
                .inventories
                .get(&owner)
                .ok_or_else(|| BackendError::NotFound(format!("inventory {owner}")))?
                .instance_room();
            if room < offer.unique_instances.len() {
                return Err(BackendError::PendingRewardsFull);
            }
        }
        self.ledger
            .release_reserved(snap.char_a, snap.offer_a.tokens)?;
        self.ledger
            .release_reserved(snap.char_b, snap.offer_b.tokens)?;
        for (item_id, &qty) in &snap.offer_a.stack_items {
            self.inventories
                .get_mut(&snap.char_a)
                .unwrap()
                .release_stack(item_id, qty);
        }
        for (item_id, &qty) in &snap.offer_b.stack_items {
            self.inventories
                .get_mut(&snap.char_b)
                .unwrap()
                .release_stack(item_id, qty);
        }
        for (owner, offer) in [(snap.char_a, &snap.offer_a), (snap.char_b, &snap.offer_b)] {
            for &inst_id in &offer.unique_instances {
                self.inventories
                    .get_mut(&owner)
                    .ok_or_else(|| BackendError::NotFound(format!("inventory {owner}")))?
                    .return_instance(&mut self.items, inst_id, trade_id, now_ms)?;
            }
        }
        if let Some(trade) = self.trades.get_mut(&trade_id) {
            trade.state = terminal_state;
        }
        Ok(())
    }

    /// Cancels a trade on behalf of one of its participants idempotently (`BE008`, `BE012`).
    pub fn trade_cancel(
        &mut self,
        trade_id: TradeId,
        character_id: CharacterId,
        operation_id: OperationId,
        now_ms: TimestampMs,
    ) -> BackendResult<TradeState> {
        self.ensure_db_available()?;
        let actor = char_actor(character_id);
        let fp = fingerprint_payload("trade_cancel", &(trade_id, character_id))?;
        if let ReceiptCheck::Replay(r) =
            self.receipts
                .check_for_actor(&actor, operation_id, fp, now_ms)?
        {
            return serde_json::from_str(&r.response_json)
                .map_err(|e| BackendError::InvalidState(format!("decode replay: {e}")));
        }
        let trade = self
            .trades
            .get(&trade_id)
            .ok_or_else(|| BackendError::NotFound("trade not found".into()))?;
        if !trade.is_participant(character_id) {
            return Err(BackendError::PermissionDenied("not participant".into()));
        }
        let state = self.cancel_trade_internal(trade_id, false, now_ms)?;
        self.record_committed_receipt(operation_id, actor, "trade_cancel", fp, &state, now_ms)?;
        Ok(state)
    }

    /// Cancels or expires a trade (also invoked on participant disconnect); refuses to tear a `Committing`/`Completed` trade!
    pub fn trade_cancel_or_disconnect(
        &mut self,
        trade_id: TradeId,
        expired: bool,
        operation_id: OperationId,
        now_ms: TimestampMs,
    ) -> BackendResult<TradeState> {
        self.ensure_db_available()?;
        let fp = fingerprint_payload("trade_cancel_or_disconnect", &(trade_id, expired))?;
        if let ReceiptCheck::Replay(r) =
            self.receipts
                .check_for_actor(TRADE_CANCEL_ACTOR, operation_id, fp, now_ms)?
        {
            return serde_json::from_str(&r.response_json)
                .map_err(|e| BackendError::InvalidState(format!("decode replay: {e}")));
        }
        let state = self.cancel_trade_internal(trade_id, expired, now_ms)?;
        self.record_committed_receipt(
            operation_id,
            TRADE_CANCEL_ACTOR.to_string(),
            "trade_cancel_or_disconnect",
            fp,
            &state,
            now_ms,
        )?;
        Ok(state)
    }

    /// Internal trade expiry/cancellation used by receipted handlers and periodic maintenance sweep.
    pub(crate) fn cancel_trade_internal(
        &mut self,
        trade_id: TradeId,
        expired: bool,
        now_ms: TimestampMs,
    ) -> BackendResult<TradeState> {
        let state = self
            .trades
            .get(&trade_id)
            .ok_or_else(|| BackendError::NotFound("trade not found".into()))?
            .state;
        if state == TradeState::Committing || state == TradeState::Completed {
            return Err(BackendError::InvalidState(format!(
                "cannot cancel trade in state {state:?}"
            )));
        }
        if state == TradeState::Cancelled || state == TradeState::Expired {
            return Ok(state);
        }
        let target = if expired {
            TradeState::Expired
        } else {
            TradeState::Cancelled
        };
        self.rollback_trade_escrow(trade_id, target, now_ms)?;
        self.metrics.trades_cancelled_total += 1;
        Ok(target)
    }
}
