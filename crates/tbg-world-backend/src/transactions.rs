//! Idempotent operation receipts, SHA-256 payload fingerprints, canonical lock order, and transactional outbox.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::error::{BackendError, BackendResult};
use crate::ids::{CharacterId, OperationId, TimestampMs, sha256_bytes};

/// Outcome status recorded for an idempotent economic or admin operation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum OperationStatus {
    Committed,
    Rejected,
}

/// Persistent idempotency receipt (`tbg_origins.operation_receipts`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OperationReceipt {
    pub operation_id: OperationId,
    pub actor_id: String,
    pub operation_kind: String,
    pub payload_sha256: [u8; 32],
    pub status: OperationStatus,
    pub response_json: String,
    pub created_at_ms: TimestampMs,
}

/// Result of inspecting an `OperationId` before mutating state.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ReceiptCheck {
    /// Operation has never been recorded; caller should proceed.
    Proceed,
    /// Exact same `(operation_id, payload_sha256)` was already processed.
    Replay(OperationReceipt),
}

/// Computes canonical SHA-256 fingerprint of a serializable operation payload.
pub fn fingerprint_payload<T: Serialize>(kind: &str, payload: &T) -> BackendResult<[u8; 32]> {
    let mut bytes = kind.as_bytes().to_vec();
    bytes.push(0xff);
    let encoded = serde_json::to_vec(payload)
        .map_err(|e| BackendError::InvalidInput(format!("serialize payload fingerprint: {e}")))?;
    bytes.extend_from_slice(&encoded);
    Ok(sha256_bytes(&bytes))
}

/// Canonical ascending order for deadlock-free multi-entity locking.
pub const fn ordered_pair(a: CharacterId, b: CharacterId) -> (CharacterId, CharacterId) {
    if a <= b { (a, b) } else { (b, a) }
}

/// Idempotency receipt retention window (24 hours; `BE012-I04`).
pub const IDEMPOTENCY_RETENTION_MS: u64 = 24 * 60 * 60 * 1_000;

/// In-memory ACID mirror of `tbg_origins.operation_receipts`.
#[derive(Debug, Default, Clone)]
pub struct ReceiptStore {
    receipts: BTreeMap<OperationId, OperationReceipt>,
    /// Highest compacted `OperationId` per actor (e.g. `"char:42"` or operator id).
    /// Any unseen `OperationId <= watermark` is rejected as expired rather than re-executed (`BE012-I04`).
    actor_watermarks: BTreeMap<String, OperationId>,
}

impl ReceiptStore {
    /// Checks whether `operation_id` was already committed, conflicts on payload,
    /// or falls outside the 24 h retention window / per-actor compaction watermark (`BE012-I04`).
    pub fn check_for_actor(
        &self,
        actor_id: &str,
        operation_id: OperationId,
        payload_sha256: [u8; 32],
        now_ms: TimestampMs,
    ) -> BackendResult<ReceiptCheck> {
        if let Some(existing) = self.receipts.get(&operation_id) {
            if existing.payload_sha256 != payload_sha256 {
                return Err(BackendError::IdempotencyConflict(format!(
                    "operation {} reused with different payload",
                    operation_id.to_hyphenated()
                )));
            }
            if now_ms.saturating_sub(existing.created_at_ms) > IDEMPOTENCY_RETENTION_MS {
                return Err(BackendError::Expired(format!(
                    "operation {} is older than the 24 h idempotency retention window",
                    operation_id.to_hyphenated()
                )));
            }
            return Ok(ReceiptCheck::Replay(existing.clone()));
        }
        if let Some(&watermark) = self.actor_watermarks.get(actor_id)
            && operation_id <= watermark
        {
            return Err(BackendError::Expired(format!(
                "operation {} is at or below actor watermark (older than 24 h retention)",
                operation_id.to_hyphenated()
            )));
        }
        if let Some(ts_ms) = operation_id.v7_timestamp_ms()
            && now_ms.saturating_sub(ts_ms) > IDEMPOTENCY_RETENTION_MS
        {
            return Err(BackendError::Expired(format!(
                "operation {} timestamp is older than the 24 h idempotency retention window",
                operation_id.to_hyphenated()
            )));
        }
        Ok(ReceiptCheck::Proceed)
    }

    /// Checks whether `operation_id` was already committed with the same or conflicting payload.
    pub fn check(
        &self,
        operation_id: OperationId,
        payload_sha256: [u8; 32],
    ) -> BackendResult<ReceiptCheck> {
        match self.receipts.get(&operation_id) {
            None => Ok(ReceiptCheck::Proceed),
            Some(existing) if existing.payload_sha256 == payload_sha256 => {
                Ok(ReceiptCheck::Replay(existing.clone()))
            }
            Some(_) => Err(BackendError::IdempotencyConflict(format!(
                "operation {} reused with different payload",
                operation_id.to_hyphenated()
            ))),
        }
    }

    /// Records a newly committed receipt.
    pub fn record(&mut self, receipt: OperationReceipt) {
        self.receipts.insert(receipt.operation_id, receipt);
    }

    /// Drops receipts committed before `cutoff_ms` while advancing each actor's high watermark
    /// so expired ids are refused instead of re-executed (`BE012-I04`).
    pub fn compact_before(&mut self, cutoff_ms: u64) -> usize {
        let mut removed = 0usize;
        self.receipts.retain(|_, receipt| {
            if receipt.created_at_ms < cutoff_ms {
                let entry = self
                    .actor_watermarks
                    .entry(receipt.actor_id.clone())
                    .or_insert(receipt.operation_id);
                if receipt.operation_id > *entry {
                    *entry = receipt.operation_id;
                }
                removed += 1;
                false
            } else {
                true
            }
        });
        removed
    }

    /// Returns the highest compacted `OperationId` recorded for `actor_id`, if any.
    pub fn actor_watermark(&self, actor_id: &str) -> Option<OperationId> {
        self.actor_watermarks.get(actor_id).copied()
    }

    /// Hydrates a durable per-actor high watermark from `tbg_origins.operation_watermarks`.
    pub fn set_actor_watermark(&mut self, actor_id: String, watermark: OperationId) {
        self.actor_watermarks
            .entry(actor_id)
            .and_modify(|cur| {
                if watermark > *cur {
                    *cur = watermark;
                }
            })
            .or_insert(watermark);
    }

    /// Looks up a persisted receipt by ID.
    pub fn get(&self, operation_id: OperationId) -> Option<&OperationReceipt> {
        self.receipts.get(&operation_id)
    }

    pub fn len(&self) -> usize {
        self.receipts.len()
    }

    pub fn is_empty(&self) -> bool {
        self.receipts.is_empty()
    }
}

/// Structured server domain events emitted transactionally into the outbox.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum DomainEvent {
    CreatureKilled {
        character_id: CharacterId,
        creature_id: String,
    },
    ItemCollected {
        character_id: CharacterId,
        item_id: String,
        qty: u32,
    },
    ItemDelivered {
        character_id: CharacterId,
        item_id: String,
        qty: u32,
    },
    RegionVisited {
        character_id: CharacterId,
        region_id: String,
    },
    NpcInteracted {
        character_id: CharacterId,
        npc_id: String,
    },
    ItemCrafted {
        character_id: CharacterId,
        item_id: String,
        qty: u32,
    },
    MarketSold {
        seller_id: CharacterId,
        buyer_id: CharacterId,
        item_id: String,
        net_tokens: i64,
    },
    TradeCompleted {
        char_a: CharacterId,
        char_b: CharacterId,
    },
    AdminActionAudited {
        actor_id: String,
        action: String,
        target_ref: String,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum OutboxStatus {
    Pending,
    Processed,
    DeadLetter,
}

/// Persistent transactional outbox row (`tbg_origins.outbox_events`).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OutboxEvent {
    pub event_id: u64,
    pub operation_id: OperationId,
    pub topic: String,
    pub event: DomainEvent,
    pub status: OutboxStatus,
    pub attempts: u32,
    pub next_attempt_at_ms: TimestampMs,
    pub processed_at_ms: Option<TimestampMs>,
}

/// Transactional outbox with retry backoff, dead-lettering, retention, and consumer idempotency.
#[derive(Debug, Default, Clone)]
pub struct OutboxQueue {
    next_id: u64,
    events: BTreeMap<u64, OutboxEvent>,
    consumed_by_worker: BTreeSet<(String, u64)>,
}

impl OutboxQueue {
    pub const MAX_ATTEMPTS: u32 = 5;

    pub fn enqueue(
        &mut self,
        operation_id: OperationId,
        topic: impl Into<String>,
        event: DomainEvent,
        now_ms: TimestampMs,
    ) -> u64 {
        self.next_id += 1;
        let id = self.next_id;
        self.events.insert(
            id,
            OutboxEvent {
                event_id: id,
                operation_id,
                topic: topic.into(),
                event,
                status: OutboxStatus::Pending,
                attempts: 0,
                next_attempt_at_ms: now_ms,
                processed_at_ms: None,
            },
        );
        id
    }

    pub fn due_pending(&self, now_ms: TimestampMs, limit: usize) -> Vec<OutboxEvent> {
        self.events
            .values()
            .filter(|e| e.status == OutboxStatus::Pending && e.next_attempt_at_ms <= now_ms)
            .take(limit)
            .cloned()
            .collect()
    }

    /// Marks event processed by a named consumer idempotently.
    pub fn mark_processed(&mut self, consumer: &str, event_id: u64, now_ms: TimestampMs) -> bool {
        if !self
            .consumed_by_worker
            .insert((consumer.to_string(), event_id))
        {
            return false;
        }
        if let Some(ev) = self.events.get_mut(&event_id) {
            ev.status = OutboxStatus::Processed;
            ev.processed_at_ms = Some(now_ms);
        }
        true
    }

    /// Records a failed delivery attempt with bounded exponential backoff or dead-lettering.
    pub fn mark_failed(&mut self, event_id: u64, now_ms: TimestampMs) {
        if let Some(ev) = self.events.get_mut(&event_id) {
            ev.attempts += 1;
            if ev.attempts >= Self::MAX_ATTEMPTS {
                ev.status = OutboxStatus::DeadLetter;
            } else {
                let backoff_ms = 1_000u64 << ev.attempts.min(6);
                ev.next_attempt_at_ms = now_ms.saturating_add(backoff_ms);
            }
        }
    }

    /// Prunes processed events older than `older_than_ms`.
    pub fn prune_processed(&mut self, older_than_ms: TimestampMs) -> usize {
        let stale: Vec<u64> = self
            .events
            .iter()
            .filter(|(_, e)| {
                e.status == OutboxStatus::Processed
                    && e.processed_at_ms.is_some_and(|ts| ts < older_than_ms)
            })
            .map(|(id, _)| *id)
            .collect();
        for id in &stale {
            self.events.remove(id);
        }
        // Consumer marks for dropped events are no longer needed.
        self.consumed_by_worker
            .retain(|(_, event_id)| self.events.contains_key(event_id));
        stale.len()
    }

    pub fn pending_count(&self) -> usize {
        self.events
            .values()
            .filter(|e| e.status == OutboxStatus::Pending)
            .count()
    }

    pub fn all_events(&self) -> impl Iterator<Item = &OutboxEvent> {
        self.events.values()
    }
}
