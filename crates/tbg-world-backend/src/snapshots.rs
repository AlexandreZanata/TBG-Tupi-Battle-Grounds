//! Versioned SHA-256 verified RegionSnapshot for dual-slot rolling handoff and checkpoints (`BE020`).

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::error::{BackendError, BackendResult};
use crate::ids::{CharacterId, OwnerGeneration, TimestampMs, Uuid128, sha256_bytes};

pub const REGION_SNAPSHOT_SCHEMA_VERSION: u32 = 1;

/// Transient per-character simulation state inside one region (excludes durable wallet/inventory/ledger!).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CharacterSimSnapshot {
    pub character_id: CharacterId,
    pub x_cm: i32,
    pub z_cm: i32,
    pub hp: i32,
    pub in_combat: bool,
    pub target_entity_id: Option<u64>,
    pub cooldowns_ms: BTreeMap<String, TimestampMs>,
}

/// Active creature instance inside a region snapshot.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CreatureSimSnapshot {
    pub entity_id: u64,
    pub creature_id: String,
    pub spawn_ordinal: u64,
    pub x_cm: i32,
    pub z_cm: i32,
    pub hp: i32,
    pub aggro_target: Option<CharacterId>,
    pub respawn_at_ms: Option<TimestampMs>,
}

/// Pending cross-region transfer reservation carried safely across handoff.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PendingTransferReservation {
    pub transfer_id: Uuid128,
    pub character_id: CharacterId,
    pub target_region_id: String,
    pub expires_at_ms: TimestampMs,
}

/// Versioned runtime snapshot of one region (`BE020`).
/// Deliberately excludes durable economy/ledger/inventory/marketplace/mail (PostgreSQL is truth).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RegionSnapshot {
    pub schema_version: u32,
    pub region_id: String,
    pub region_run_id: Uuid128,
    pub owner_generation: OwnerGeneration,
    pub tick_number: u64,
    pub content_revision: u32,
    pub rng_state: u64,
    pub characters: Vec<CharacterSimSnapshot>,
    pub creatures: Vec<CreatureSimSnapshot>,
    pub spawn_timers_ms: BTreeMap<String, TimestampMs>,
    /// Spawn-group mini-boss kill counters preserved across compatible worker upgrades!
    pub mini_boss_counters: BTreeMap<String, u32>,
    pub active_event_occurrences: Vec<(String, u64)>,
    pub pending_transfers: Vec<PendingTransferReservation>,
    pub captured_at_ms: TimestampMs,
}

/// Sealed binary snapshot frame with SHA-256 digest for transfer over UDS or DB checkpoint.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SealedRegionSnapshot {
    pub schema_version: u32,
    pub region_id: String,
    pub owner_generation: OwnerGeneration,
    pub sha256: [u8; 32],
    pub payload_bytes: Vec<u8>,
}

impl RegionSnapshot {
    /// Serializes and checksums the region snapshot for handoff or checkpoint persistence.
    pub fn seal(&self) -> BackendResult<SealedRegionSnapshot> {
        if self.schema_version != REGION_SNAPSHOT_SCHEMA_VERSION {
            return Err(BackendError::Protocol(format!(
                "unsupported snapshot schema_version {}",
                self.schema_version
            )));
        }
        let payload_bytes = postcard::to_allocvec(self)
            .map_err(|e| BackendError::Protocol(format!("encode region snapshot: {e}")))?;
        let sha256 = sha256_bytes(&payload_bytes);
        Ok(SealedRegionSnapshot {
            schema_version: self.schema_version,
            region_id: self.region_id.clone(),
            owner_generation: self.owner_generation,
            sha256,
            payload_bytes,
        })
    }

    /// Verifies SHA-256 integrity, schema version, and decodes a sealed snapshot cleanly.
    pub fn unseal(sealed: &SealedRegionSnapshot) -> BackendResult<Self> {
        if sealed.schema_version != REGION_SNAPSHOT_SCHEMA_VERSION {
            return Err(BackendError::Protocol(format!(
                "incompatible snapshot schema_version {} (expected {REGION_SNAPSHOT_SCHEMA_VERSION})",
                sealed.schema_version
            )));
        }
        let actual_digest = sha256_bytes(&sealed.payload_bytes);
        if actual_digest != sealed.sha256 {
            return Err(BackendError::Protocol(
                "region snapshot sha256 mismatch".into(),
            ));
        }
        let (snap, rest): (Self, &[u8]) = postcard::take_from_bytes(&sealed.payload_bytes)
            .map_err(|e| BackendError::Protocol(format!("decode region snapshot: {e}")))?;
        if !rest.is_empty() {
            return Err(BackendError::Protocol(
                "trailing bytes in region snapshot".into(),
            ));
        }
        if snap.region_id != sealed.region_id || snap.owner_generation != sealed.owner_generation {
            return Err(BackendError::Protocol(
                "snapshot header metadata mismatch".into(),
            ));
        }
        Ok(snap)
    }
}
