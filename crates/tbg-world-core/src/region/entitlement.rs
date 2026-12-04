//! Per-character weapon entitlements (ADR-0035): a new explorer owns only its starter.

use super::RegionState;
use crate::{EntityHandle, WorldError};

impl RegionState {
    /// The catalog weapons this character may carry or keep in the Outpost Vault.
    pub fn entitled_weapon_mask(&self, handle: EntityHandle) -> u16 {
        let entitled = self
            .entity(handle)
            .and_then(|entity| entity.character())
            .map_or(0, |character| character.entitled_weapons);
        self.catalog_weapon_mask() & entitled
    }

    pub(crate) fn set_entitled_weapons(
        &mut self,
        handle: EntityHandle,
        mask: u16,
    ) -> Result<(), WorldError> {
        self.entity_mut(handle)?.character_mut()?.entitled_weapons = mask;
        Ok(())
    }
}
