//! Dual-slot rolling deploy start, region drain, fenced handoff commit, and completion (`BE018`, `BE020`).

use std::collections::BTreeMap;

use crate::error::{BackendError, BackendResult};
use crate::ids::{DeploymentId, OwnerGeneration, TimestampMs, Uuid128};
use crate::snapshots::RegionSnapshot;

use super::RollingDeployController;
use super::types::{
    DeploymentJournalEntry, DeploymentPhase, HostHeadroom, RegionHandoffStep, RegionOwnershipState,
    ReleaseCompatibility, WorkerSlot,
};

impl RollingDeployController {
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

    /// The journal entry of the active deployment, refusing finished or superseded deployments.
    pub(super) fn in_flight_entry(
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

    pub(super) fn journal_entry_mut(
        &mut self,
        deployment_id: DeploymentId,
    ) -> BackendResult<&mut DeploymentJournalEntry> {
        self.journal
            .get_mut(&deployment_id)
            .ok_or_else(|| BackendError::NotFound("deployment not found".into()))
    }
}
