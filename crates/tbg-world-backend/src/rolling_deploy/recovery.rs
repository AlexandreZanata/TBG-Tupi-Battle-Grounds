//! Interrupted rolling-deploy crash recovery and forward-generation rollback (`BE018`, `BE020`).

use crate::error::{BackendError, BackendResult};
use crate::ids::{DeploymentId, OwnerGeneration, TimestampMs};

use super::RollingDeployController;
use super::types::{
    DeploymentPhase, RegionHandoffStep, RegionOwnership, RegionOwnershipState, WorkerSlot,
};

impl RollingDeployController {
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
