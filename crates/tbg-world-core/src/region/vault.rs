//! Server-owned carriage limits and the authored personal-vault interaction footprint.
use super::RegionState;
use crate::content::ServiceAvailability;
use crate::{ControlLease, EntityHandle, NO_WEAPON, WorldError};

impl RegionState {
    pub fn catalog_weapon_mask(&self) -> u16 {
        u16::MAX
            .checked_shr(16u32.saturating_sub(self.weapons.len() as u32))
            .unwrap_or(0)
    }

    pub fn vault_in_reach(&self, lease: ControlLease) -> bool {
        // Migration and development tools may serve the previous outpost catalogue.
        if self.definition.key() == "capital" && self.definition.settlement_services().is_empty() {
            let Ok(entity) = self.entity(lease.entity()) else {
                return false;
            };
            let living = entity
                .character()
                .is_ok_and(|c| c.verify(lease).is_ok() && !c.passage_fenced)
                && entity.vitals.hp > 0;
            return living
                && self
                    .definition
                    .map_places()
                    .iter()
                    .find(|p| p.id == "outpost-vault")
                    .is_some_and(|p| p.in_radius(entity.pose.position));
        }
        let Some(service) = self.counter_in_reach(lease) else {
            return false;
        };
        let Ok(standing) = self.standing(lease.entity()) else {
            return false;
        };
        service.capabilities.iter().any(|capability| {
            capability.id == "bank"
                && capability.availability == ServiceAvailability::Available
                && capability.admits(standing.reputation)
        })
    }

    pub(crate) fn set_carried_weapons(
        &mut self,
        handle: EntityHandle,
        mask: u16,
    ) -> Result<(), WorldError> {
        if mask.count_ones() > 2 || mask & !self.catalog_weapon_mask() != 0 {
            return Err(WorldError::InvalidContent);
        }
        let actor = self.entity_mut(handle)?.character_mut()?;
        actor.carried_weapons = mask;
        if !actor.carries(actor.weapon_id) {
            actor.weapon_id = if mask == 0 {
                NO_WEAPON
            } else {
                mask.trailing_zeros() as u8
            };
            actor.shot = None;
        }
        Ok(())
    }
}
