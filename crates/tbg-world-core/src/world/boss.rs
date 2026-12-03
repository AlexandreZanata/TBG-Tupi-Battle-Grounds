//! Route operator-admitted boss lifetimes to the owning region.

use std::collections::BTreeMap;

use super::{WorldError, WorldState};
use crate::{BossIdentity, BossRules, BossSnapshot, CharacterId, EntityHandle, Position, RegionId};

impl WorldState {
    pub fn spawn_world_boss(
        &mut self,
        region: RegionId,
        encounter: u64,
        placeholder_key: &str,
        position: Position,
        rules: BossRules,
        restored: Option<BossSnapshot>,
    ) -> Result<EntityHandle, WorldError> {
        if placeholder_key != self.creature.catalog_key {
            return Err(WorldError::InvalidContent);
        }
        self.regions
            .get_mut(&region)
            .ok_or(WorldError::UnknownRegion)?
            .spawn_boss(encounter, placeholder_key, position, rules, restored)
    }

    pub fn fail_world_boss(&mut self, region: RegionId, encounter: u64) {
        if let Some(owner) = self.regions.get_mut(&region) {
            owner.fail_boss(encounter);
        }
    }

    pub fn remove_world_boss(&mut self, region: RegionId, encounter: u64) {
        if let Some(owner) = self.regions.get_mut(&region) {
            owner.remove_boss(encounter);
        }
    }

    pub fn set_world_boss_identities(
        &mut self,
        region: RegionId,
        identities: BTreeMap<CharacterId, BossIdentity>,
    ) {
        if let Some(owner) = self.regions.get_mut(&region) {
            owner.set_boss_identities(identities);
        }
    }
}
