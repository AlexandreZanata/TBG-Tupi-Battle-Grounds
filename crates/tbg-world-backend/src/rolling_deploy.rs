//! Dual-slot Rolling Deployment Controller, monotonic `owner_generation` fencing, and crash recovery (`BE020`, `BE023`).

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::error::{BackendError, BackendResult};
use crate::ids::{DeploymentId, OwnerGeneration, TimestampMs, Uuid128};
use crate::snapshots::{RegionSnapshot, SealedRegionSnapshot};

/// Dual worker slots alternating as Active and Candidate on a single VPS.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum WorkerSlot {
    A,
    B,
}

impl WorkerSlot {
    pub const fn other(self) -> Self {
        match self {
            Self::A => Self::B,
            Self::B => Self::A,
        }
    }

    pub const fn worker_id(self) -> &'static str {
        match self {
            Self::A => "worker-a",
            Self::B => "worker-b",
        }
    }
}

/// Compatibility classification for a candidate server release.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ReleaseCompatibility {
    CompatibleRolling,
    MaintenanceWindowRequired,
}

/// Measured host headroom checked before spawning Candidate Worker B alongside Active Worker A.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct HostHeadroom {
    pub free_ram_mib: u64,
    pub free_disk_gib: u64,
    pub cpu_utilization_pct: u8,
}

impl HostHeadroom {
    pub const MIN_FREE_RAM_MIB: u64 = 2_048;
    pub const MIN_FREE_DISK_GIB: u64 = 10;
    pub const MAX_CPU_PCT: u8 = 85;

    pub fn check_rolling_safe(&self) -> BackendResult<()> {
        if self.free_ram_mib < Self::MIN_FREE_RAM_MIB {
            return Err(BackendError::DeploymentRejected(format!(
                "insufficient free RAM {} MiB < {} MiB for dual-slot overlap",
                self.free_ram_mib,
                Self::MIN_FREE_RAM_MIB
            )));
        }
        if self.free_disk_gib < Self::MIN_FREE_DISK_GIB {
            return Err(BackendError::DeploymentRejected(format!(
                "insufficient free disk {} GiB < {} GiB",
                self.free_disk_gib,
                Self::MIN_FREE_DISK_GIB
            )));
        }
        if self.cpu_utilization_pct > Self::MAX_CPU_PCT {
            return Err(BackendError::DeploymentRejected(format!(
                "host CPU utilization {}% exceeds {}% rolling deploy ceiling",
                self.cpu_utilization_pct,
                Self::MAX_CPU_PCT
            )));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum RegionOwnershipState {
    Active,
    Draining,
    Transferring,
    Fenced,
}

/// Authoritative region lease & monotonic `owner_generation` row (`tbg_origins.region_ownership`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RegionOwnership {
    pub region_id: String,
    pub owner_slot: WorkerSlot,
    pub owner_generation: OwnerGeneration,
    pub state: RegionOwnershipState,
    pub updated_at_ms: TimestampMs,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum DeploymentPhase {
    Preflight,
    CandidateReady,
    HandingOff,
    Completed,
    Aborted,
    RolledBack,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum RegionHandoffStep {
    Pending,
    DrainingSource,
    SnapshotLoadedOnCandidate,
    CutoverCommitted,
    RolledBackForward,
}

/// Durable journal record (`tbg_origins.deployment_journal`) enabling deterministic crash recovery.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DeploymentJournalEntry {
    pub deployment_id: DeploymentId,
    pub from_slot: WorkerSlot,
    pub to_slot: WorkerSlot,
    pub phase: DeploymentPhase,
    pub region_steps: BTreeMap<String, RegionHandoffStep>,
    pub started_at_ms: TimestampMs,
    pub updated_at_ms: TimestampMs,
    pub completed_at_ms: Option<TimestampMs>,
}

/// Authoritative dual-slot controller managing fencing, snapshots, handoff pause tracking, and crash recovery.
#[derive(Debug, Default, Clone)]
pub struct RollingDeployController {
    pub ownership: BTreeMap<String, RegionOwnership>,
    pub checkpoints: BTreeMap<String, SealedRegionSnapshot>,
    pub journal: BTreeMap<DeploymentId, DeploymentJournalEntry>,
    pub active_deployment: Option<DeploymentId>,
}

impl RollingDeployController {
    /// Initializes a region owned by `slot` at generation `1`.
    pub fn register_region(
        &mut self,
        region_id: impl Into<String>,
        slot: WorkerSlot,
        now_ms: TimestampMs,
    ) {
        let rid = region_id.into();
        self.ownership.insert(
            rid.clone(),
            RegionOwnership {
                region_id: rid,
                owner_slot: slot,
                owner_generation: 1,
                state: RegionOwnershipState::Active,
                updated_at_ms: now_ms,
            },
        );
    }

    /// Strict fencing guard used by simulation ticks, snapshots, checkpoints, routing, and DB writes.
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
            return Err(BackendError::StaleOwnerGeneration {
                expected: row.owner_generation,
                provided: provided_generation,
            });
        }
        if row.state == RegionOwnershipState::Fenced {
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

    /// Starts a dual-slot rolling deployment after validating compatibility and host headroom.
    pub fn begin_rolling_deploy(
        &mut self,
        from_slot: WorkerSlot,
        compatibility: ReleaseCompatibility,
        headroom: HostHeadroom,
        now_ms: TimestampMs,
    ) -> BackendResult<DeploymentId> {
        if self.active_deployment.is_some() {
            return Err(BackendError::DeploymentRejected(
                "another rolling deployment is already active".into(),
            ));
        }
        if compatibility != ReleaseCompatibility::CompatibleRolling {
            return Err(BackendError::DeploymentRejected(
                "release requires maintenance window; rolling handoff refused".into(),
            ));
        }
        headroom.check_rolling_safe()?;

        let to_slot = from_slot.other();
        let mut region_steps = BTreeMap::new();
        for (rid, row) in &self.ownership {
            if row.owner_slot == from_slot {
                region_steps.insert(rid.clone(), RegionHandoffStep::Pending);
            }
        }
        let deployment_id = Uuid128::random_v4()?;
        self.journal.insert(
            deployment_id,
            DeploymentJournalEntry {
                deployment_id,
                from_slot,
                to_slot,
                phase: DeploymentPhase::CandidateReady,
                region_steps,
                started_at_ms: now_ms,
                updated_at_ms: now_ms,
                completed_at_ms: None,
            },
        );
        self.active_deployment = Some(deployment_id);
        Ok(deployment_id)
    }

    /// Phase 1 of region handoff: pauses source worker and marks region `Draining` in journal.
    pub fn start_region_drain(
        &mut self,
        deployment_id: DeploymentId,
        region_id: &str,
        now_ms: TimestampMs,
    ) -> BackendResult<OwnerGeneration> {
        let entry = self
            .journal
            .get_mut(&deployment_id)
            .ok_or_else(|| BackendError::NotFound("deployment not found".into()))?;
        entry.phase = DeploymentPhase::HandingOff;
        entry
            .region_steps
            .insert(region_id.to_string(), RegionHandoffStep::DrainingSource);
        entry.updated_at_ms = now_ms;

        let row = self
            .ownership
            .get_mut(region_id)
            .ok_or_else(|| BackendError::NotFound(format!("region {region_id}")))?;
        row.state = RegionOwnershipState::Draining;
        row.updated_at_ms = now_ms;
        Ok(row.owner_generation)
    }

    /// Phase 2 of region handoff: verifies sealed snapshot, advances `owner_generation = G + 1` on Candidate,
    /// stores checkpoint, and cuts ownership cleanly over to Candidate slot.
    pub fn commit_region_handoff(
        &mut self,
        deployment_id: DeploymentId,
        mut snapshot: RegionSnapshot,
        now_ms: TimestampMs,
    ) -> BackendResult<(WorkerSlot, OwnerGeneration, RegionSnapshot)> {
        let (from_slot, to_slot) = {
            let entry = self
                .journal
                .get(&deployment_id)
                .ok_or_else(|| BackendError::NotFound("deployment not found".into()))?;
            (entry.from_slot, entry.to_slot)
        };
        let row = self
            .ownership
            .get_mut(&snapshot.region_id)
            .ok_or_else(|| BackendError::NotFound(format!("region {}", snapshot.region_id)))?;
        if row.owner_slot != from_slot || snapshot.owner_generation != row.owner_generation {
            return Err(BackendError::StaleOwnerGeneration {
                expected: row.owner_generation,
                provided: snapshot.owner_generation,
            });
        }

        // Verify source snapshot seal before advancing generation.
        let source_sealed = snapshot.seal()?;
        let _verified = RegionSnapshot::unseal(&source_sealed)?;

        // Advance generation strictly forward (`G -> G + 1`) and transfer authority atomically.
        let next_gen = row.owner_generation + 1;
        row.owner_slot = to_slot;
        row.owner_generation = next_gen;
        row.state = RegionOwnershipState::Active;
        row.updated_at_ms = now_ms;

        snapshot.owner_generation = next_gen;
        let candidate_sealed = snapshot.seal()?;
        self.checkpoints
            .insert(snapshot.region_id.clone(), candidate_sealed);

        let entry = self.journal.get_mut(&deployment_id).unwrap();
        entry.region_steps.insert(
            snapshot.region_id.clone(),
            RegionHandoffStep::CutoverCommitted,
        );
        entry.updated_at_ms = now_ms;

        Ok((to_slot, next_gen, snapshot))
    }

    /// Completes a rolling deployment once all regions have moved to the candidate slot.
    pub fn finish_rolling_deploy(
        &mut self,
        deployment_id: DeploymentId,
        now_ms: TimestampMs,
    ) -> BackendResult<()> {
        let entry = self
            .journal
            .get_mut(&deployment_id)
            .ok_or_else(|| BackendError::NotFound("deployment not found".into()))?;
        if entry
            .region_steps
            .values()
            .any(|s| *s != RegionHandoffStep::CutoverCommitted)
        {
            return Err(BackendError::InvalidState(
                "cannot finish deployment with unfinished region handoffs".into(),
            ));
        }
        entry.phase = DeploymentPhase::Completed;
        entry.updated_at_ms = now_ms;
        entry.completed_at_ms = Some(now_ms);
        self.active_deployment = None;
        Ok(())
    }

    /// Crash recovery after an interrupted handoff: reads durable `deployment_journal` and restores
    /// clean single-owner `Active` state without duplicating or losing any region.
    pub fn recover_interrupted_deploy(
        &mut self,
        deployment_id: DeploymentId,
        now_ms: TimestampMs,
    ) -> BackendResult<Vec<(String, WorkerSlot, OwnerGeneration)>> {
        let entry = self
            .journal
            .get_mut(&deployment_id)
            .ok_or_else(|| BackendError::NotFound("deployment journal entry missing".into()))?;
        let mut recovered = Vec::new();
        for (region_id, step) in &mut entry.region_steps {
            if let Some(row) = self.ownership.get_mut(region_id) {
                if *step == RegionHandoffStep::DrainingSource
                    || *step == RegionHandoffStep::SnapshotLoadedOnCandidate
                {
                    // Cutover never committed -> fence stale attempt by bumping generation forward on source!
                    row.owner_slot = entry.from_slot;
                    row.owner_generation += 1;
                    row.state = RegionOwnershipState::Active;
                    row.updated_at_ms = now_ms;
                    *step = RegionHandoffStep::RolledBackForward;
                } else {
                    row.state = RegionOwnershipState::Active;
                    row.updated_at_ms = now_ms;
                }
                recovered.push((region_id.clone(), row.owner_slot, row.owner_generation));
            }
        }
        entry.phase = DeploymentPhase::Aborted;
        entry.updated_at_ms = now_ms;
        entry.completed_at_ms = Some(now_ms);
        self.active_deployment = None;
        Ok(recovered)
    }

    /// Forward-generation rollback: returns a region to `target_slot` using `owner_generation + 1`
    /// (NEVER reusing a prior generation number!).
    pub fn rollback_region_forward(
        &mut self,
        region_id: &str,
        target_slot: WorkerSlot,
        now_ms: TimestampMs,
    ) -> BackendResult<OwnerGeneration> {
        let row = self
            .ownership
            .get_mut(region_id)
            .ok_or_else(|| BackendError::NotFound(format!("region {region_id}")))?;
        row.owner_slot = target_slot;
        row.owner_generation += 1;
        row.state = RegionOwnershipState::Active;
        row.updated_at_ms = now_ms;
        Ok(row.owner_generation)
    }
}
