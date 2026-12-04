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
    /// ECO04: arm the carried weapon instance at this belt position (0 or 1).
    Arm(u8),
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
            LoadoutCommand::Arm(slot) => self.arm_weapon(handle, slot),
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
        if self.arm_model(handle, weapon_id)? {
            return Ok(());
        }
        let entity = self.entity_mut(handle)?;
        if entity.vitals.hp == 0 {
            return Err(WorldError::InvalidRide);
        }
        let actor = entity.character_mut()?;
        if actor.passage_fenced {
            return Err(WorldError::TransferPending);
        }
        if !actor.carries(weapon_id) {
            return Err(WorldError::InvalidContent);
        }
        actor.weapon_id = weapon_id;
        Ok(())
    }

    fn select_mount(&mut self, handle: EntityHandle, mount_key: &str) -> Result<(), WorldError> {
        let stable_zone = self.definition.stable().ok_or(WorldError::InvalidRide)?;
        let (position, experience, current_hp, old_max_hp, riding, fenced) = {
            let entity = self.entity(handle)?;
            let actor = entity.character()?;
            if !actor.owns_stable_mount(mount_key) {
                return Err(WorldError::InvalidRide);
            }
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
        // Older catalogues only carry the stable rectangle. The live city also
        // publishes the capability, so a suspended counter rejects the intent.
        let open = self.definition.settlement_services().is_empty()
            || self
                .definition
                .settlement_at(position)
                .is_some_and(|s| s.id == "mount_stable" && s.offers("mounts"));
        if current_hp == 0 || fenced || !stable_zone.contains(position) || !open {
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

        // ECO06: a fallen dinosaur waits for the stable's recovery; it cannot be chosen.
        let actor = self.entity(handle)?.character()?;
        let fallen = actor
            .individuals
            .get(mount_key)
            .and_then(|i| actor.mount_health.get(&i.instance))
            .is_some_and(|h| h.incapacitated);
        if fallen {
            return Err(WorldError::InvalidRide);
        }
        // Each body keeps its own health: the one the explorer leaves and the one they take.
        self.stash_body(handle);
        // If on foot inside the stable, retire the old parked mount and mount the new dinosaur cleanly!
        if let Some(parked) = riding.parked() {
            let hp = self.entity(parked).map(|p| p.vitals.hp).ok();
            if let (Some(hp), Ok(actor)) =
                (hp, self.entity_mut(handle).and_then(|e| e.character_mut()))
                && let Some(instance) = actor.individuals.get(&actor.mount_key).map(|i| i.instance)
            {
                actor.mount_health.entry(instance).or_default().hp = Some(hp);
            }
            let _ = self.despawn(parked);
        }
        let _ = (current_hp, old_max_hp);

        let entity = self.entity_mut(handle)?;
        let actor = entity.character_mut()?;
        actor.swap_mount(mount_key);
        actor.riding = Riding::Mounted;
        entity.content_key = new_key;
        entity.profile = new_profile;
        entity.vitals.max_hp = new_max_hp;
        self.load_body(handle);
        Ok(())
    }
}
