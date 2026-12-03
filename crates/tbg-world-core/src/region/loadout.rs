//! Authoritative weapon switching (Hunter's Bag) and mount swapping (Casa da Montaria, ADR-0030).

use crate::{EntityHandle, MoveProfile, WorldError, entity::Riding};

use super::RegionState;

/// Authoritative mount stats selectable at Casa da Montaria.
#[derive(Clone, Debug)]
pub(crate) struct StableMountRule {
    pub(crate) key: String,
    pub(crate) profile: MoveProfile,
    pub(crate) max_hp: u16,
}

/// Ordered loadout change queued on the region stream alongside movement/ride commands.
#[derive(Clone, Debug, Eq, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum LoadoutCommand {
    /// Equip ranged weapon slot `weapon_id` from the catalog's ordered Hunter's Bag slots.
    SelectWeapon(u8),
    /// Swap the active mount at Casa da Montaria to a catalog-validated mount key.
    SelectMount(String),
    /// Public selected target, independent of firing and cooldowns.
    Aim(Option<EntityHandle>),
}

impl RegionState {
    pub(crate) fn configure_stable_mounts(&mut self, mounts: Vec<StableMountRule>) {
        self.stable_mounts = mounts;
    }

    pub(super) fn apply_loadout(
        &mut self,
        handle: EntityHandle,
        command: LoadoutCommand,
    ) -> Result<(), WorldError> {
        match command {
            LoadoutCommand::Aim(target) => self.select_aim(handle, target),
            LoadoutCommand::SelectWeapon(weapon_id) => self.select_weapon(handle, weapon_id),
            LoadoutCommand::SelectMount(mount_key) => self.select_mount(handle, &mount_key),
        }
    }

    fn select_aim(
        &mut self,
        actor: EntityHandle,
        target: Option<EntityHandle>,
    ) -> Result<(), WorldError> {
        if let Some(target) = target {
            let victim = self.entity(target)?;
            if target == actor
                || victim.vitals.hp == 0
                || victim.vitals.returning
                || !(victim.is_animal() || victim.character().is_ok_and(|c| c.lease.is_some()))
            {
                return Err(WorldError::InvalidContent);
            }
        }
        let entity = self.entity_mut(actor)?;
        if entity.vitals.hp == 0 || entity.character()?.passage_fenced {
            return Err(WorldError::InvalidContent);
        }
        entity.character_mut()?.aim_target = target;
        Ok(())
    }

    fn select_weapon(&mut self, handle: EntityHandle, weapon_id: u8) -> Result<(), WorldError> {
        let index = usize::from(weapon_id);
        if index >= self.weapons.len() {
            return Err(WorldError::InvalidContent);
        }
        let entity = self.entity_mut(handle)?;
        if entity.vitals.hp == 0 {
            return Err(WorldError::InvalidRide);
        }
        let actor = entity.character_mut()?;
        if actor.passage_fenced {
            return Err(WorldError::TransferPending);
        }
        actor.weapon_id = weapon_id;
        Ok(())
    }

    /// One authorization sample after the current tick's movement and combat.
    pub fn can_customize_mount(&self, handle: EntityHandle) -> bool {
        self.entity(handle).is_ok_and(|entity| {
            self.definition
                .stable()
                .is_some_and(|zone| zone.contains(entity.pose.position))
                && entity.vitals.hp > 0
                && self.tick >= entity.vitals.locked_until
                && entity.character().is_ok_and(|actor| {
                    !actor.passage_fenced
                        && !matches!(
                            actor.riding,
                            Riding::Mounting { .. } | Riding::Dismounting { .. }
                        )
                })
        })
    }

    pub fn active_mount_key(&self, handle: EntityHandle) -> Option<&str> {
        Some(
            self.entity(handle)
                .ok()?
                .character()
                .ok()?
                .mount_key
                .as_str(),
        )
    }

    fn select_mount(&mut self, handle: EntityHandle, mount_key: &str) -> Result<(), WorldError> {
        let stable_zone = self.definition.stable().ok_or(WorldError::InvalidRide)?;
        let (position, experience, current_hp, old_max_hp, riding, fenced) = {
            let entity = self.entity(handle)?;
            let actor = entity.character()?;
            // ADR-0031. The form follows what the chosen mount earned itself.
            let experience = if actor.mount_key == mount_key {
                actor.experience
            } else {
                actor
                    .stabled_experience
                    .get(mount_key)
                    .copied()
                    .unwrap_or(0)
            };
            (
                entity.pose.position,
                experience,
                entity.vitals.hp,
                entity.vitals.max_hp,
                actor.riding,
                actor.passage_fenced,
            )
        };
        if current_hp == 0 || fenced || !stable_zone.contains(position) {
            return Err(WorldError::InvalidRide);
        }
        if matches!(riding, Riding::Mounting { .. } | Riding::Dismounting { .. }) {
            return Err(WorldError::InvalidRide);
        }

        // Resolve target form: either the starter Raptor line (at current Evolution)
        // or one of the unlocked Casa da Montaria dinosaur mounts.
        let (new_key, new_profile, new_max_hp) =
            if self.forms.first().is_some_and(|base| base.key == mount_key) {
                let form = self
                    .forms
                    .iter()
                    .rev()
                    .find(|form| form.experience <= experience)
                    .ok_or(WorldError::InvalidContent)?;
                (form.key.clone(), form.profile, form.max_hp)
            } else if let Some(entry) = self
                .stable_mounts
                .iter()
                .find(|entry| entry.key == mount_key)
            {
                (entry.key.clone(), entry.profile, entry.max_hp)
            } else {
                return Err(WorldError::InvalidContent);
            };

        if !self
            .definition
            .is_walkable(position, new_profile.half_extent_cm())
        {
            return Err(WorldError::InvalidPosition);
        }

        // If on foot inside the stable, retire the old parked mount and mount the new dinosaur cleanly!
        if let Some(parked) = riding.parked() {
            let _ = self.despawn(parked);
        }

        let new_hp = if old_max_hp > 0 {
            let scaled = (u32::from(current_hp) * u32::from(new_max_hp)) / u32::from(old_max_hp);
            u16::try_from(scaled.max(1))
                .unwrap_or(new_max_hp)
                .min(new_max_hp)
        } else {
            new_max_hp
        };

        let entity = self.entity_mut(handle)?;
        let actor = entity.character_mut()?;
        actor.swap_mount(mount_key);
        actor.riding = Riding::Mounted;
        entity.content_key = new_key;
        entity.profile = new_profile;
        entity.vitals.max_hp = new_max_hp;
        entity.vitals.hp = new_hp;
        Ok(())
    }
}
