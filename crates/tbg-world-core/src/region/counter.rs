//! Resolve the city counter a living, unfenced character stands at from authoritative state.
use super::RegionState;
use crate::ControlLease;
use crate::content::SettlementService;

impl RegionState {
    /// The service whose counter this character reaches now: position, range and a clear
    /// line of access come from the simulation, never from the request (ECO02).
    pub fn counter_in_reach(&self, lease: ControlLease) -> Option<&SettlementService> {
        let entity = self.entity(lease.entity()).ok()?;
        let living = entity
            .character()
            .is_ok_and(|c| c.verify(lease).is_ok() && !c.passage_fenced)
            && entity.vitals.hp > 0;
        if !living {
            return None;
        }
        self.definition.settlement_at(entity.pose.position)
    }
}
