//! Owned dinosaurs as individuals (ADR-0035): the roster a character owns, the ridden
//! individual's effective stats and level, and the state of an explorer with no dinosaur.

use serde::{Deserialize, Serialize};

use super::RegionState;
use crate::content::Catalog;
use crate::entity::Riding;
use crate::genetics::{
    BaseStats, CreatureGenetics, EffectiveStats, GeneticsProfile, Growth, GrowthCurve, LevelLadder,
    Rarity, RarityThresholds, effective_stats,
};
use crate::{EntityHandle, MoveProfile, WorldError};

/// One owned dinosaur as the simulation sees it. The server owns its identity and genes.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MountIndividual {
    /// The permanent `MountInstanceId`; it survives evolution, coats and owners.
    pub instance: u64,
    pub genetics: CreatureGenetics,
    pub generation_version: u16,
}

/// The catalog's growth rules for every owned dinosaur.
#[derive(Clone, Debug)]
pub(crate) struct MountRules {
    profile: GeneticsProfile,
    curve: GrowthCurve,
    ladder: LevelLadder,
    defense: u16,
    rarity: RarityThresholds,
}

impl MountRules {
    pub(crate) fn from_catalog(catalog: &Catalog) -> Option<Self> {
        let genetics = catalog.genetics()?;
        Some(Self {
            profile: *genetics.mount_profile()?,
            curve: *genetics.mount_curve()?,
            ladder: genetics.mounts().ladder(),
            defense: genetics.mounts().defense(),
            rarity: genetics.rarity(),
        })
    }
}

/// How a stat refresh treats current HP.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum HpPolicy {
    /// A level-up raises the maximum and never heals.
    Keep,
    /// A swap, mount or Evolution keeps the share of HP the explorer had.
    Ratio,
}

/// What the owner may see of one owned dinosaur, all computed by the authority.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct OwnedMountView {
    pub mount_key: String,
    pub individual: MountIndividual,
    pub experience: u32,
    pub level: u16,
    /// Experience earned toward the next level and that level's full cost.
    pub progress: (u64, u64),
    pub quality_bps: u16,
    pub rarity: Rarity,
    pub stats: EffectiveStats,
    pub active: bool,
}

impl RegionState {
    pub(crate) fn configure_mount_rules(&mut self, rules: Option<MountRules>) {
        self.mount_rules = rules;
    }

    /// The authored stats a key starts from at this experience: its Evolution form or its
    /// stable-mount entry.
    fn mount_base(&self, key: &str, experience: u32) -> Option<(BaseStats, MoveProfile)> {
        let (max_hp, profile) =
            if let Some(stable) = self.stable_mounts.iter().find(|entry| entry.key == key) {
                (stable.max_hp, stable.profile)
            } else if self.forms.first().is_some_and(|base| base.key == key) {
                let form = self
                    .forms
                    .iter()
                    .rev()
                    .find(|form| form.experience <= experience)?;
                (form.max_hp, form.profile)
            } else {
                return None;
            };
        let base = BaseStats {
            max_hp,
            damage: self.attack.damage_hp,
            defense: self.mount_rules.as_ref().map_or(0, |rules| rules.defense),
            step_cm: profile.step_cm(),
            run_step_cm: profile.step_cm(),
        };
        Some((base, profile))
    }

    fn mount_view(
        &self,
        key: &str,
        individual: MountIndividual,
        experience: u32,
        active: bool,
    ) -> Option<OwnedMountView> {
        let rules = self.mount_rules.as_ref()?;
        let (base, _) = self.mount_base(key, experience)?;
        let (level, earned) = rules.ladder.level_for(experience);
        let quality = individual.genetics.quality_bps();
        let rarity = rules.rarity.classify(quality);
        let stats = effective_stats(
            base,
            &Growth {
                level,
                reference: 1,
                genetics: individual.genetics,
                rarity,
                profile: &rules.profile,
                curve: &rules.curve,
            },
        );
        Some(OwnedMountView {
            mount_key: key.to_owned(),
            individual,
            experience,
            level,
            progress: (earned, rules.ladder.to_next(level)),
            quality_bps: quality,
            rarity,
            stats,
            active,
        })
    }

    /// Every owned dinosaur, the ridden one first. Empty for an explorer on foot for good,
    /// and for a character admitted without a roster (development fixtures).
    pub fn owned_mounts(&self, handle: EntityHandle) -> Result<Vec<OwnedMountView>, WorldError> {
        let character = self.entity(handle)?.character()?;
        let mut views = Vec::new();
        for (key, individual) in &character.individuals {
            let active = *key == character.mount_key && character.riding != Riding::Unmounted;
            let experience = if *key == character.mount_key {
                character.experience
            } else {
                character.stabled_experience.get(key).copied().unwrap_or(0)
            };
            if let Some(view) = self.mount_view(key, *individual, experience, active) {
                views.push(view);
            }
        }
        views.sort_by_key(|view| (!view.active, view.individual.instance));
        Ok(views)
    }

    /// Admit the server's roster. An empty roster leaves the explorer on foot with no
    /// dinosaur; a roster without the selected key rides its first animal.
    pub(crate) fn admit_roster(
        &mut self,
        handle: EntityHandle,
        roster: &[(String, MountIndividual)],
    ) -> Result<(), WorldError> {
        let known: Vec<(String, MountIndividual)> = roster
            .iter()
            .filter(|(key, _)| self.is_stable_mount(key))
            .cloned()
            .collect();
        let rider = self.rider.clone();
        let entity = self.entity_mut(handle)?;
        let actor = entity.character_mut()?;
        actor.roster = true;
        actor.individuals = known.into_iter().collect();
        if actor.individuals.is_empty() {
            actor.riding = Riding::Unmounted;
            actor.experience = 0;
            if let Some(rider) = rider {
                entity.content_key = rider.key;
                entity.profile = rider.profile;
            }
        } else if !actor.individuals.contains_key(&actor.mount_key) {
            let first = actor.individuals.keys().next().cloned().unwrap_or_default();
            actor.swap_mount(&first);
        }
        self.remount(handle);
        self.refresh_mount(handle, HpPolicy::Ratio);
        if let Ok(entity) = self.entity_mut(handle) {
            entity.vitals.hp = entity.vitals.max_hp;
        }
        Ok(())
    }

    /// Recompute the ridden individual's HP, step, natural attack, armor and public level.
    /// On foot, or without an individual, the natural attack and armor fall back.
    pub(crate) fn refresh_mount(&mut self, handle: EntityHandle, policy: HpPolicy) {
        let Ok(entity) = self.entity(handle) else {
            return;
        };
        let Ok(character) = entity.character() else {
            return;
        };
        let ridden = (character.riding == Riding::Mounted)
            .then(|| character.individuals.get(&character.mount_key))
            .flatten()
            .and_then(|individual| {
                self.mount_view(
                    &character.mount_key,
                    *individual,
                    character.experience,
                    true,
                )
            });
        let mount_level = character
            .individuals
            .get(&character.mount_key)
            .and(self.mount_rules.as_ref())
            .map_or(0, |rules| rules.ladder.level_for(character.experience).0);
        let extent = entity.profile.half_extent_cm();
        let Ok(entity) = self.entity_mut(handle) else {
            return;
        };
        let Some(view) = ridden else {
            if let Ok(actor) = entity.character_mut() {
                actor.natural_damage = None;
                actor.defense = 0;
                actor.mount_level = mount_level;
            }
            entity.level = 0;
            return;
        };
        let stats = view.stats;
        let before = entity.vitals.max_hp;
        entity.vitals.max_hp = stats.max_hp;
        let hp = entity.vitals.hp;
        entity.vitals.hp = match policy {
            HpPolicy::Keep => hp.min(stats.max_hp),
            HpPolicy::Ratio if before > 0 && hp > 0 => {
                let share = u32::from(hp) * u32::from(stats.max_hp) / u32::from(before);
                u16::try_from(share.clamp(1, u32::from(stats.max_hp))).unwrap_or(hp)
            }
            HpPolicy::Ratio => hp.min(stats.max_hp),
        };
        if let Some(profile) = MoveProfile::new(stats.step_cm, extent) {
            entity.profile = profile;
        }
        entity.level = view.level;
        if let Ok(actor) = entity.character_mut() {
            actor.natural_damage = Some(stats.damage);
            actor.defense = stats.defense;
            actor.mount_level = view.level;
        }
    }
}
