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
    /// Whether the animal wears its saddle; a presentation fact kept by the server.
    #[serde(default)]
    pub saddled: bool,
}

/// The authored base of one owned coat: a stable-mount entry, or the starter line whose
/// Evolution form follows its own experience.
#[derive(Clone, Debug)]
enum CoatBase {
    Stable { max_hp: u16, step_cm: i32 },
    Starter { forms: Vec<(u32, u16, i32)> },
}

/// The catalog's growth rules for every owned dinosaur: one canonical computation for the
/// simulation, the server's onboarding receipt and the private ledger.
#[derive(Clone, Debug)]
pub struct MountGrowth {
    profile: GeneticsProfile,
    curve: GrowthCurve,
    ladder: LevelLadder,
    defense: u16,
    damage: u16,
    rarity: RarityThresholds,
    coats: std::collections::BTreeMap<String, CoatBase>,
}

/// One owned dinosaur's level, rarity and effective stats at some experience.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct MountPreview {
    pub level: u16,
    /// Experience earned toward the next level and that level's full cost.
    pub progress: (u64, u64),
    pub quality_bps: u16,
    pub rarity: Rarity,
    pub stats: EffectiveStats,
}

impl MountGrowth {
    pub fn from_catalog(catalog: &Catalog) -> Option<Self> {
        let genetics = catalog.genetics()?;
        let mount = catalog.mount();
        let mut forms = vec![(0, mount.max_hp(), mount.step_cm())];
        forms.extend(
            mount
                .evolution()
                .iter()
                .map(|stage| (stage.experience(), stage.max_hp(), mount.step_cm())),
        );
        let mut coats = std::collections::BTreeMap::new();
        coats.insert(mount.key().to_owned(), CoatBase::Starter { forms });
        for stable in mount.stable_mounts() {
            coats.insert(
                stable.key().to_owned(),
                CoatBase::Stable {
                    max_hp: stable.max_hp(),
                    step_cm: stable.step_cm(),
                },
            );
        }
        Some(Self {
            profile: *genetics.mount_profile()?,
            curve: *genetics.mount_curve()?,
            ladder: genetics.mounts().ladder(),
            defense: genetics.mounts().defense(),
            damage: catalog.attack().tuning().damage_hp,
            rarity: genetics.rarity(),
            coats,
        })
    }

    pub fn ladder(&self) -> LevelLadder {
        self.ladder
    }

    pub fn owns_coat(&self, key: &str) -> bool {
        self.coats.contains_key(key)
    }

    /// The level, rarity and stats of `key` with these genes at this experience.
    pub fn preview(
        &self,
        key: &str,
        genetics: CreatureGenetics,
        experience: u32,
    ) -> Option<MountPreview> {
        let (max_hp, step_cm) = match self.coats.get(key)? {
            CoatBase::Stable { max_hp, step_cm } => (*max_hp, *step_cm),
            CoatBase::Starter { forms } => forms
                .iter()
                .rev()
                .find(|(threshold, _, _)| *threshold <= experience)
                .map(|(_, hp, step)| (*hp, *step))?,
        };
        let base = BaseStats {
            max_hp,
            damage: self.damage,
            defense: self.defense,
            step_cm,
            run_step_cm: step_cm,
        };
        let (level, earned) = self.ladder.level_for(experience);
        let quality_bps = genetics.quality_bps();
        let rarity = self.rarity.classify(quality_bps);
        let stats = effective_stats(
            base,
            &Growth {
                level,
                reference: 1,
                genetics,
                rarity,
                profile: &self.profile,
                curve: &self.curve,
            },
        );
        Some(MountPreview {
            level,
            progress: (earned, self.ladder.to_next(level)),
            quality_bps,
            rarity,
            stats,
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
    /// ECO05: the stats from species, genes, level and Evolution alone.
    pub natural: EffectiveStats,
    /// The stats the simulation uses: the natural ones with the installed gear.
    pub stats: EffectiveStats,
    pub active: bool,
}

impl RegionState {
    pub(crate) fn configure_mount_rules(&mut self, rules: Option<MountGrowth>) {
        self.mount_rules = rules;
    }

    /// The individual's view with its installed gear composed once over its genetic stats.
    fn mount_view(
        &self,
        key: &str,
        individual: MountIndividual,
        experience: u32,
        (active, gear): (bool, super::GearModifiers),
    ) -> Option<OwnedMountView> {
        let preview = self
            .mount_rules
            .as_ref()?
            .preview(key, individual.genetics, experience)?;
        Some(OwnedMountView {
            mount_key: key.to_owned(),
            individual,
            experience,
            level: preview.level,
            progress: preview.progress,
            quality_bps: preview.quality_bps,
            rarity: preview.rarity,
            natural: preview.stats,
            stats: super::with_gear(preview.stats, gear),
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
            let gear = self.gear_of(handle, individual.instance);
            if let Some(view) = self.mount_view(key, *individual, experience, (active, gear)) {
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
        // ECO06: the pools start full until persistence installs the stored health.
        self.remount(handle);
        Ok(())
    }

    /// Recompute the ridden individual's HP, step, natural attack, armor and public level.
    /// On foot, or without an individual, the natural attack falls back and the outfit's armor
    /// and walking step apply.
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
                let gear = self.gear_of(handle, individual.instance);
                self.mount_view(
                    &character.mount_key,
                    *individual,
                    character.experience,
                    (true, gear),
                )
            });
        let mount_level = character
            .individuals
            .get(&character.mount_key)
            .and(self.mount_rules.as_ref())
            .map_or(0, |rules| rules.ladder().level_for(character.experience).0);
        let extent = entity.profile.half_extent_cm();
        // ADR-0048: on foot, the explorer's outfit sets armor and walking step.
        let worn_defense = character.worn_defense();
        let walking = self.walking_profile(handle);
        let Ok(entity) = self.entity_mut(handle) else {
            return;
        };
        let Some(view) = ridden else {
            if let Ok(actor) = entity.character_mut() {
                actor.natural_damage = None;
                actor.defense = worn_defense;
                actor.mount_level = mount_level;
            }
            if let Some(profile) = walking {
                entity.profile = profile;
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
