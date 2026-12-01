//! Dual-slot Rolling Deployment Controller, monotonic `owner_generation` fencing, and crash recovery (`BE020`, `BE023`).

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::error::{BackendError, BackendResult};
use crate::ids::{DeploymentId, OwnerGeneration, TimestampMs, Uuid128};
use crate::observability::AtomicCounter;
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
    /// Source `owner_generation` G recorded when a region starts draining. Commit and recovery act
    /// only on an ownership row still at exactly `(from_slot, G)`, so they never touch a row that
    /// another transition already moved.
    pub drain_generations: BTreeMap<String, OwnerGeneration>,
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
                drain_generations: BTreeMap::new(),
                started_at_ms: now_ms,
                updated_at_ms: now_ms,
                completed_at_ms: None,
            },
        );
        self.active_deployment = Some(deployment_id);
        Ok(deployment_id)
    }

    /// Phase 1 of region handoff: fences the source (`Draining`) and journals its generation G.
    /// Only the active, unfinished deployment may drain a `Pending` member region it still owns.
    pub fn start_region_drain(
        &mut self,
        deployment_id: DeploymentId,
        region_id: &str,
        now_ms: TimestampMs,
    ) -> BackendResult<OwnerGeneration> {
        let entry = self.in_flight_entry(deployment_id)?;
        let from_slot = entry.from_slot;
        match entry.region_steps.get(region_id) {
            Some(RegionHandoffStep::Pending) => {}
            Some(step) => {
                return Err(BackendError::InvalidState(format!(
                    "region {region_id} handoff is already {step:?}"
                )));
            }
            None => {
                return Err(BackendError::InvalidState(format!(
                    "region {region_id} is not part of this deployment"
                )));
            }
        }
        let row = self
            .ownership
            .get_mut(region_id)
            .ok_or_else(|| BackendError::NotFound(format!("region {region_id}")))?;
        if row.owner_slot != from_slot || row.state != RegionOwnershipState::Active {
            return Err(BackendError::InvalidState(format!(
                "region {region_id} is {:?} on {:?}, expected Active on {from_slot:?}",
                row.state, row.owner_slot
            )));
        }
        row.state = RegionOwnershipState::Draining;
        row.updated_at_ms = now_ms;
        let generation = row.owner_generation;

        let entry = self.journal_entry_mut(deployment_id)?;
        entry.phase = DeploymentPhase::HandingOff;
        entry
            .region_steps
            .insert(region_id.to_string(), RegionHandoffStep::DrainingSource);
        entry
            .drain_generations
            .insert(region_id.to_string(), generation);
        entry.updated_at_ms = now_ms;
        self.drain_started_at_ms
            .insert(region_id.to_string(), now_ms);
        Ok(generation)
    }

    /// Phase 2 of region handoff: verifies sealed snapshot, advances `owner_generation = G + 1` on Candidate,
    /// stores checkpoint, and cuts ownership cleanly over to Candidate slot.
    pub fn commit_region_handoff(
        &mut self,
        deployment_id: DeploymentId,
        mut snapshot: RegionSnapshot,
        now_ms: TimestampMs,
    ) -> BackendResult<(WorkerSlot, OwnerGeneration, RegionSnapshot)> {
        let region_id = snapshot.region_id.clone();
        let (from_slot, to_slot, drained_gen) = self.draining_handoff(deployment_id, &region_id)?;
        let row = self
            .ownership
            .get(&region_id)
            .ok_or_else(|| BackendError::NotFound(format!("region {region_id}")))?;
        if row.owner_slot != from_slot
            || row.owner_generation != drained_gen
            || snapshot.owner_generation != drained_gen
        {
            self.fencing_rejections.inc();
            return Err(BackendError::StaleOwnerGeneration {
                expected: row.owner_generation,
                provided: snapshot.owner_generation,
            });
        }
        if row.state != RegionOwnershipState::Draining {
            return Err(BackendError::InvalidState(format!(
                "region {region_id} is {:?}, expected Draining",
                row.state
            )));
        }

        // Verify the source seal and seal the candidate copy before any state changes.
        RegionSnapshot::unseal(&snapshot.seal()?)?;
        let next_gen = drained_gen + 1;
        snapshot.owner_generation = next_gen;
        let candidate_sealed = snapshot.seal()?;

        // Advance generation strictly forward (`G -> G + 1`) and transfer authority atomically.
        let row = self
            .ownership
            .get_mut(&region_id)
            .ok_or_else(|| BackendError::NotFound(format!("region {region_id}")))?;
        row.owner_slot = to_slot;
        row.owner_generation = next_gen;
        row.state = RegionOwnershipState::Active;
        row.updated_at_ms = now_ms;
        self.checkpoints.insert(region_id.clone(), candidate_sealed);

        let entry = self.journal_entry_mut(deployment_id)?;
        entry
            .region_steps
            .insert(region_id.clone(), RegionHandoffStep::CutoverCommitted);
        entry.updated_at_ms = now_ms;
        self.handoffs_completed_total += 1;
        if let Some(started_ms) = self.drain_started_at_ms.remove(&region_id) {
            let pause_ms = now_ms.saturating_sub(started_ms);
            self.handoff_pause_ms_max = self.handoff_pause_ms_max.max(pause_ms);
        }

        Ok((to_slot, next_gen, snapshot))
    }

    /// Completes a rolling deployment once all regions have moved to the candidate slot.
    pub fn finish_rolling_deploy(
        &mut self,
        deployment_id: DeploymentId,
        now_ms: TimestampMs,
    ) -> BackendResult<()> {
        let entry = self.in_flight_entry(deployment_id)?;
        if entry
            .region_steps
            .values()
            .any(|s| *s != RegionHandoffStep::CutoverCommitted)
        {
            return Err(BackendError::InvalidState(
                "cannot finish deployment with unfinished region handoffs".into(),
            ));
        }
        let entry = self.journal_entry_mut(deployment_id)?;
        entry.phase = DeploymentPhase::Completed;
        entry.updated_at_ms = now_ms;
        entry.completed_at_ms = Some(now_ms);
        self.active_deployment = None;
        Ok(())
    }

    /// Crash recovery after an interrupted handoff of the active deployment: a region whose cutover
    /// never committed goes back to the source at `G + 1`, but only while its row is still exactly
    /// `(from_slot, G)`. Committed cutovers and rows moved by anything else stay untouched. A
    /// finished or superseded deployment is refused and nothing changes.
    pub fn recover_interrupted_deploy(
        &mut self,
        deployment_id: DeploymentId,
        now_ms: TimestampMs,
    ) -> BackendResult<Vec<(String, WorkerSlot, OwnerGeneration)>> {
        self.in_flight_entry(deployment_id)?;
        let journal_entry = self
            .journal
            .get_mut(&deployment_id)
            .ok_or_else(|| BackendError::NotFound("deployment not found".into()))?;
        let from_slot = journal_entry.from_slot;
        let mut recovered = Vec::new();
        for (region_id, step) in &mut journal_entry.region_steps {
            let Some(row) = self.ownership.get_mut(region_id) else {
                continue;
            };
            let uncommitted = matches!(
                *step,
                RegionHandoffStep::DrainingSource | RegionHandoffStep::SnapshotLoadedOnCandidate
            );
            let drained_gen = journal_entry.drain_generations.get(region_id).copied();
            if uncommitted && roll_back_drained_row(row, from_slot, drained_gen, now_ms) {
                *step = RegionHandoffStep::RolledBackForward;
            }
            recovered.push((region_id.clone(), row.owner_slot, row.owner_generation));
        }
        journal_entry.phase = DeploymentPhase::Aborted;
        journal_entry.updated_at_ms = now_ms;
        journal_entry.completed_at_ms = Some(now_ms);
        self.drain_started_at_ms.clear();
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

    /// The journal entry of the active deployment, refusing finished or superseded deployments.
    fn in_flight_entry(
        &self,
        deployment_id: DeploymentId,
    ) -> BackendResult<&DeploymentJournalEntry> {
        let entry = self
            .journal
            .get(&deployment_id)
            .ok_or_else(|| BackendError::NotFound("deployment not found".into()))?;
        if self.active_deployment != Some(deployment_id) {
            return Err(BackendError::InvalidState(
                "deployment is not the active deployment".into(),
            ));
        }
        match entry.phase {
            DeploymentPhase::CandidateReady | DeploymentPhase::HandingOff => Ok(entry),
            phase => Err(BackendError::InvalidState(format!(
                "deployment is already {phase:?}"
            ))),
        }
    }

    /// `(from_slot, to_slot, G)` for a region the active deployment is draining right now.
    fn draining_handoff(
        &self,
        deployment_id: DeploymentId,
        region_id: &str,
    ) -> BackendResult<(WorkerSlot, WorkerSlot, OwnerGeneration)> {
        let entry = self.in_flight_entry(deployment_id)?;
        if entry.phase != DeploymentPhase::HandingOff {
            return Err(BackendError::InvalidState(format!(
                "deployment is {:?}, expected HandingOff",
                entry.phase
            )));
        }
        let step = entry.region_steps.get(region_id);
        let drained_gen = entry.drain_generations.get(region_id).copied();
        match (step, drained_gen) {
            (Some(RegionHandoffStep::DrainingSource), Some(generation)) => {
                Ok((entry.from_slot, entry.to_slot, generation))
            }
            _ => Err(BackendError::InvalidState(format!(
                "region {region_id} is not draining in this deployment ({step:?})"
            ))),
        }
    }

    fn journal_entry_mut(
        &mut self,
        deployment_id: DeploymentId,
    ) -> BackendResult<&mut DeploymentJournalEntry> {
        self.journal
            .get_mut(&deployment_id)
            .ok_or_else(|| BackendError::NotFound("deployment not found".into()))
    }
}

/// Returns a never-committed region to `from_slot` at `G + 1`; false when the row moved on since G.
fn roll_back_drained_row(
    row: &mut RegionOwnership,
    from_slot: WorkerSlot,
    drained_gen: Option<OwnerGeneration>,
    now_ms: TimestampMs,
) -> bool {
    if row.owner_slot != from_slot || Some(row.owner_generation) != drained_gen {
        return false;
    }
    row.owner_generation += 1;
    row.state = RegionOwnershipState::Active;
    row.updated_at_ms = now_ms;
    true
}
