//! Dual-slot rolling deployment controller façade and `owner_generation` fencing (`BE018`, `BE020`).

mod handoff;
mod recovery;
mod types;

use std::collections::BTreeMap;

use crate::error::{BackendError, BackendResult};
use crate::ids::{DeploymentId, OwnerGeneration, TimestampMs};
use crate::observability::AtomicCounter;
use crate::snapshots::{RegionSnapshot, SealedRegionSnapshot};

pub use types::{
    DeploymentJournalEntry, DeploymentPhase, HostHeadroom, RegionHandoffStep, RegionOwnership,
    RegionOwnershipState, ReleaseCompatibility, WorkerSlot,
};

/// Authoritative dual-slot controller managing fencing, snapshots, handoff pause tracking, and crash recovery.
#[derive(Debug, Default, Clone)]
pub struct RollingDeployController {
    pub ownership: BTreeMap<String, RegionOwnership>,
    pub checkpoints: BTreeMap<String, SealedRegionSnapshot>,
    pub journal: BTreeMap<DeploymentId, DeploymentJournalEntry>,
    pub active_deployment: Option<DeploymentId>,
    drain_started_at_ms: BTreeMap<String, TimestampMs>,
    handoffs_completed_total: u64,
    handoff_pause_ms_max: u64,
    fencing_rejections: AtomicCounter,
}

impl RollingDeployController {
    pub fn handoffs_completed_total(&self) -> u64 {
        self.handoffs_completed_total
    }

    pub fn handoff_pause_ms_max(&self) -> u64 {
        self.handoff_pause_ms_max
    }

    pub fn fencing_rejections_total(&self) -> u64 {
        self.fencing_rejections.get()
    }
    /// Registers a region on `slot`: generation `1` when new, otherwise the next generation, so a
    /// re-registration never revives a generation an older worker may still hold.
    pub fn register_region(
        &mut self,
        region_id: impl Into<String>,
        slot: WorkerSlot,
        now_ms: TimestampMs,
    ) {
        let rid = region_id.into();
        let owner_generation = self
            .ownership
            .get(&rid)
            .map_or(1, |row| row.owner_generation + 1);
        self.ownership.insert(
            rid.clone(),
            RegionOwnership {
                region_id: rid,
                owner_slot: slot,
                owner_generation,
                state: RegionOwnershipState::Active,
                updated_at_ms: now_ms,
            },
        );
    }

    /// Strict fencing guard used by simulation ticks, snapshots, checkpoints, routing, and DB writes.
    /// Only an `Active` owner may write: a draining source is already handing its authority over.
    pub fn verify_owner_generation(
        &self,
        region_id: &str,
        slot: WorkerSlot,
        provided_generation: OwnerGeneration,
    ) -> BackendResult<()> {
        let row = self
            .ownership
            .get(region_id)
            .ok_or_else(|| BackendError::NotFound(format!("region {region_id}")))?;
        if row.owner_slot != slot || row.owner_generation != provided_generation {
            self.fencing_rejections.inc();
            return Err(BackendError::StaleOwnerGeneration {
                expected: row.owner_generation,
                provided: provided_generation,
            });
        }
        if row.state != RegionOwnershipState::Active {
            self.fencing_rejections.inc();
            return Err(BackendError::StaleOwnerGeneration {
                expected: row.owner_generation + 1,
                provided: provided_generation,
            });
        }
        Ok(())
    }

    /// Writes a fenced region checkpoint, rejecting stale workers immediately.
    pub fn persist_checkpoint(
        &mut self,
        slot: WorkerSlot,
        sealed: SealedRegionSnapshot,
    ) -> BackendResult<()> {
        self.verify_owner_generation(&sealed.region_id, slot, sealed.owner_generation)?;
        RegionSnapshot::unseal(&sealed)?;
        self.checkpoints.insert(sealed.region_id.clone(), sealed);
        Ok(())
    }
}
