//! Authoritative weapon switching (Hunter's Bag) and mount swapping (Casa da Montaria, ADR-0030).

use crate::{EntityHandle, WorldError, entity::Riding};

use super::{RegionState, progression::Form};

/// Authoritative mount stats selectable at Casa da Montaria.
#[derive(Clone, Debug)]
pub(crate) struct StableMountRule {
    pub(crate) key: String,
    /// The species line: its base form first, then any Evolution forms (ADR-0049).
    pub(crate) forms: Vec<Form>,
}

/// Ordered loadout change queued on the region stream alongside movement/ride commands.
#[derive(Clone, Debug, Eq, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum LoadoutCommand {
    /// Equip ranged weapon slot `weapon_id` from the catalog's ordered Hunter's Bag slots.
    SelectWeapon(u8),
    /// ECO04: arm the carried weapon instance at this belt position (0 or 1).
    Arm(u8),
    /// Swap the active mount at Casa da Montaria to a catalog-validated mount key. A roster
    /// character takes its selected individual of that coat, else the lowest (ADR-0052).
    SelectMount(String),
    /// ADR-0052: swap to one owned individual by `MountInstanceId`.
    SelectIndividual(u64),
    /// Public selected target, independent of firing and cooldowns.
    Aim(Option<EntityHandle>),
}

/// What a selection names: a coat (legacy and coat-level intents) or one individual.
#[derive(Clone, Copy)]
enum Choice<'a> {
    Coat(&'a str),
    Individual(u64),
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
            LoadoutCommand::SelectMount(mount_key) => {
                self.select_mount(handle, Choice::Coat(&mount_key))
            }
            LoadoutCommand::SelectIndividual(id) => {
                self.select_mount(handle, Choice::Individual(id))
            }
        }
    }

    fn select_aim(
        &mut self,
        actor: EntityHandle,
        target: Option<EntityHandle>,
    ) -> Result<(), WorldError> {
        if let Some(target) = target {
            let victim = self.entity(target)?;
            // A passive animal on its way home can still be struck (ADR-0025), so it can be aimed.
            if target == actor
                || victim.vitals.hp == 0
                || (victim.vitals.returning && !self.flees_when_struck(target))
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

    /// ADR-0055: one authorization sample after the current tick's movement and combat.
    /// Cosmetic customization requires standing at Casa da Montaria while alive, out of
    /// combat, not climbing on/off, and not passage-fenced.
    pub fn can_customize_mount(&self, handle: EntityHandle) -> bool {
        self.entity(handle).is_ok_and(|entity| {
            let open = self.definition.settlement_services().is_empty()
                || self
                    .definition
                    .settlement_at(entity.pose.position)
                    .is_some_and(|s| s.id == "mount_stable" && s.offers("mounts"));
            self.definition
                .stable()
                .is_some_and(|zone| zone.contains(entity.pose.position))
                && open
                && entity.vitals.hp > 0
                && self.tick >= entity.vitals.locked_until
                && self.player_combat_flags(handle) & 1 == 0
                && entity.character().is_ok_and(|actor| {
                    !actor.passage_fenced
                        && !matches!(
                            actor.riding,
                            Riding::Mounting { .. } | Riding::Dismounting { .. }
                        )
                })
        })
    }

    /// ADR-0055: the current evolution form key for one owned dinosaur individual.
    pub fn owned_mount_form(&self, handle: EntityHandle, instance_id: u64) -> Option<String> {
        let owned = self.owned_mounts(handle).ok()?;
        let view = owned
            .into_iter()
            .find(|view| view.individual.instance == instance_id)?;
        self.line_form(&view.mount_key, view.experience)
            .map(|form| form.key.clone())
            .or(Some(view.mount_key))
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

    /// The coat, the individual (roster characters) and the experience a choice names.
    fn resolve_choice(
        actor: &crate::entity::Character,
        choice: Choice<'_>,
    ) -> Result<(String, Option<u64>, u32), WorldError> {
        if actor.roster {
            let id = match choice {
                Choice::Individual(id) => id,
                Choice::Coat(coat) => actor
                    .individual_of_coat(coat)
                    .ok_or(WorldError::InvalidRide)?,
            };
            let coat = actor
                .individuals
                .get(&id)
                .ok_or(WorldError::InvalidRide)?
                .coat
                .clone();
            return Ok((coat, Some(id), actor.experience_of(id)));
        }
        let Choice::Coat(coat) = choice else {
            return Err(WorldError::InvalidRide);
        };
        if !actor.owns_stable_mount(coat) {
            return Err(WorldError::InvalidRide);
        }
        // ADR-0031. The form follows what the chosen mount earned itself.
        let experience = if actor.mount_key == coat {
            actor.experience
        } else {
            actor.stabled_experience.get(coat).copied().unwrap_or(0)
        };
        Ok((coat.to_owned(), None, experience))
    }

    fn select_mount(&mut self, handle: EntityHandle, choice: Choice<'_>) -> Result<(), WorldError> {
        let stable_zone = self.definition.stable().ok_or(WorldError::InvalidRide)?;
        let (mount_key, instance, position, experience, current_hp, old_max_hp, riding, fenced) = {
            let entity = self.entity(handle)?;
            let actor = entity.character()?;
            let (mount_key, instance, experience) = Self::resolve_choice(actor, choice)?;
            (
                mount_key,
                instance,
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

        // Resolve the target form: the starter Raptor line or a Casa da Montaria species,
        // each at the Evolution its own experience reached.
        let (new_key, new_profile, new_max_hp) = self
            .line_form(&mount_key, experience)
            .map(|form| (form.key.clone(), form.profile, form.max_hp))
            .ok_or(WorldError::InvalidContent)?;

        if !self
            .definition
            .is_walkable(position, new_profile.half_extent_cm())
        {
            return Err(WorldError::InvalidPosition);
        }

        // ECO06: a fallen dinosaur waits for the stable's recovery; it cannot be chosen.
        let actor = self.entity(handle)?.character()?;
        let fallen = instance
            .and_then(|id| actor.mount_health.get(&id))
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
                && let Some(instance) = actor.ridden_instance()
            {
                actor.mount_health.entry(instance).or_default().hp = Some(hp);
            }
            let _ = self.despawn(parked);
        }
        let _ = (current_hp, old_max_hp);

        let entity = self.entity_mut(handle)?;
        let actor = entity.character_mut()?;
        match instance {
            Some(id) => actor.select_individual(id),
            None => actor.swap_mount(&mount_key),
        }
        actor.riding = Riding::Mounted;
        entity.content_key = new_key;
        entity.profile = new_profile;
        entity.vitals.max_hp = new_max_hp;
        self.load_body(handle);
        Ok(())
    }
}
