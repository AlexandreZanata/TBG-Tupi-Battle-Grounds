//! Server-owned carriage limits and the authored personal-vault interaction footprint.
use super::RegionState;
use crate::{ControlLease, EntityHandle, NO_WEAPON, WorldError};

impl RegionState {
    pub fn catalog_weapon_mask(&self) -> u16 {
        u16::MAX
            .checked_shr(16u32.saturating_sub(self.weapons.len() as u32))
            .unwrap_or(0)
    }

    pub fn vault_in_reach(&self, lease: ControlLease) -> bool {
        if self.definition.key() != "capital" {
            return false;
        }
        let Ok(entity) = self.entity(lease.entity()) else {
            return false;
        };
        if !entity
            .character()
            .is_ok_and(|c| c.verify(lease).is_ok() && !c.passage_fenced)
            || entity.vitals.hp == 0
        {
            return false;
        }
        self.definition
            .map_places()
            .iter()
            .find(|place| place.id == "outpost-vault")
            .is_some_and(|place| {
                let x = u64::from(entity.pose.position.x_cm.abs_diff(place.x_cm));
                let z = u64::from(entity.pose.position.z_cm.abs_diff(place.z_cm));
                let r = u64::from(place.radius_cm);
                x <= r && z <= r && x * x + z * z <= r * r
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
