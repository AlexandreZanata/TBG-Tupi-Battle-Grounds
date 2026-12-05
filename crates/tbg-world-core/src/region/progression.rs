//! Character experience and Evolution forms (ADR-0024).
//!
//! A character's form is a pure function of its experience: the last form
//! whose threshold it has reached. A form change waits until the larger
//! footprint fits where the character stands.

use crate::{EntityHandle, MoveProfile, WorldError};

use super::RegionState;

#[derive(Clone, Debug)]
pub(crate) struct Form {
    pub(crate) key: String,
    pub(crate) experience: u32,
    pub(crate) profile: MoveProfile,
    pub(crate) max_hp: u16,
}

impl RegionState {
    /// Forms in increasing threshold order; the first one is the base mount.
    pub(crate) fn configure_forms(&mut self, forms: Vec<Form>) {
        self.forms = forms;
    }

    pub fn character_experience(&self, handle: EntityHandle) -> Result<u32, WorldError> {
        Ok(self.entity(handle)?.character()?.experience)
    }

    /// ADR-0031. Each mount's own experience for one character: the selected
    /// mount first, then the others. Roster characters name individuals (ADR-0052).
    pub fn character_mount_experience(
        &self,
        handle: EntityHandle,
    ) -> Result<Vec<(crate::MountLedger, u32)>, WorldError> {
        Ok(self.entity(handle)?.character()?.mount_experience())
    }

    /// The selected mount earns the experience, also while its rider is on foot (ADR-0031).
    /// An explorer who owns no dinosaur credits nothing to an animal that does not exist.
    pub(crate) fn grant_experience(&mut self, handle: EntityHandle, amount: u32) {
        if let Ok(character) = self
            .entity_mut(handle)
            .and_then(|entity| entity.character_mut())
        {
            if character.riding == crate::entity::Riding::Unmounted {
                return;
            }
            character.experience = character.experience.saturating_add(amount);
        }
        self.evolve(handle);
        // A level-up raises the ceiling without healing (ADR-0035).
        self.refresh_mount(handle, super::mount_individual::HpPolicy::Keep);
    }

    pub(super) fn evolve_characters(&mut self) {
        let handles: Vec<_> = self.characters.values().copied().collect();
        for handle in handles {
            self.evolve(handle);
        }
    }

    fn evolve(&mut self, handle: EntityHandle) {
        let Ok(entity) = self.entity(handle) else {
            return;
        };
        let Ok(character) = entity.character() else {
            return;
        };
        // On foot the form waits on the parked mount (ADR-0027); non-starter
        // stable mounts (Carnotaurus, Ankylosaurus) keep their selected species.
        if character.riding != crate::entity::Riding::Mounted
            || self
                .forms
                .first()
                .is_none_or(|base| base.key != character.mount_key)
        {
            return;
        }
        let Some(form) = self
            .forms
            .iter()
            .rev()
            .find(|form| form.experience <= character.experience)
        else {
            return;
        };
        if entity.content_key == form.key
            || !self
                .definition
                .is_walkable(entity.pose.position, form.profile.half_extent_cm())
        {
            return;
        }
        let form = form.clone();
        if let Ok(entity) = self.entity_mut(handle) {
            let growth = form.max_hp.saturating_sub(entity.vitals.max_hp);
            entity.content_key = form.key;
            entity.profile = form.profile;
            entity.vitals.max_hp = form.max_hp;
            if entity.vitals.hp > 0 {
                entity.vitals.hp = entity.vitals.hp.saturating_add(growth).min(form.max_hp);
            }
        }
        self.refresh_mount(handle, super::mount_individual::HpPolicy::Ratio);
    }
}
