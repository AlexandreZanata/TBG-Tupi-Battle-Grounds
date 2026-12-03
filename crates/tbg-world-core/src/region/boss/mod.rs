//! Region-owned, fixed-step cooperative world boss lifetimes.

mod strike;
mod timing;

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::{
    CharacterId, CreatureLifetime, EntityHandle, Facing, MoveProfile, Position, WorldError,
    entity::EntityKind,
};

use super::{MAX_CHARACTERS_PER_REGION, RegionState};

const PROJECTED_HP: u16 = 1_000;

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BossRules {
    pub max_health: u32,
    pub minimum_participants: u16,
    pub minimum_damage: u32,
    pub minimum_damage_permille: u16,
    pub encounter_ticks: u32,
    pub preparation_ticks: u16,
    pub territory_radius_cm: i32,
    pub footprint_cm: i32,
    pub walk_step_cm: i32,
    pub defense_permille: u16,
    pub player_damage_multiplier: u16,
    pub vulnerable_at_permille: u16,
    pub regroup_ticks: u16,
    pub abilities: Vec<BossAbility>,
}

impl BossRules {
    pub fn valid(&self) -> bool {
        self.max_health > 0
            && self.minimum_participants >= 2
            && usize::from(self.minimum_participants) <= MAX_CHARACTERS_PER_REGION
            && self.minimum_damage > 0
            && u32::from(self.minimum_participants) <= self.max_health / self.minimum_damage
            && u32::from(self.minimum_participants) * u32::from(self.minimum_damage_permille)
                <= 1_000
            && self.encounter_ticks <= 144_000
            && self.encounter_ticks > u32::from(self.preparation_ticks)
            && self.preparation_ticks > 0
            && (500..=3_200).contains(&self.territory_radius_cm)
            && (1..=250).contains(&self.player_damage_multiplier)
            && self.defense_permille < 1_000
            && (1..1_000).contains(&self.vulnerable_at_permille)
            && self.regroup_ticks > 0
            && self.movement().is_some()
            && (1..=4).contains(&self.abilities.len())
            && self
                .abilities
                .iter()
                .all(|ability| ability.valid(self.territory_radius_cm))
    }

    fn movement(&self) -> Option<MoveProfile> {
        MoveProfile::new(self.walk_step_cm, self.footprint_cm)
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BossAbilityKind {
    AreaStomp,
    TailSweep,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BossAbility {
    pub kind: BossAbilityKind,
    pub radius_cm: i32,
    pub damage_hp: u16,
    pub windup_ticks: u16,
    pub cooldown_ticks: u16,
}

impl BossAbility {
    fn valid(self, territory: i32) -> bool {
        (100..=territory).contains(&self.radius_cm)
            && self.damage_hp > 0
            && self.windup_ticks > 0
            && self.cooldown_ticks > self.windup_ticks
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[repr(u8)]
pub enum BossPhase {
    Preparing = 0,
    Combat = 1,
    Vulnerable = 2,
    Regrouping = 3,
    Defeated = 4,
    Failed = 5,
}

impl BossPhase {
    pub fn terminal(self) -> bool {
        matches!(self, Self::Defeated | Self::Failed)
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct BossIdentity {
    /// Backend accounts use positive IDs. Preview accounts use the negative of their character ID.
    pub account: i64,
    pub clan: Option<String>,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct BossContribution {
    pub character: CharacterId,
    pub clan: Option<String>,
    pub damage: u32,
    pub attacks: u32,
    pub first_tick: u32,
    pub last_tick: u32,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct BossSnapshot {
    pub encounter: u64,
    pub lifetime: CreatureLifetime,
    pub home: Position,
    pub position: Position,
    pub facing: Facing,
    pub rules: BossRules,
    pub hp: u32,
    pub elapsed_ticks: u32,
    pub phase: BossPhase,
    pub contributions: BTreeMap<i64, BossContribution>,
    next_ability: u32,
    ability_index: usize,
    #[serde(default)]
    telegraph: Option<BossTelegraph>,
    regrouped_at: u32,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct BossTelegraph {
    pub kind: BossAbilityKind,
    pub at: Position,
    pub radius_cm: i32,
    pub windup_ends_tick: u32,
}

impl BossSnapshot {
    fn new(encounter: u64, lifetime: CreatureLifetime, home: Position, rules: BossRules) -> Self {
        Self {
            encounter,
            lifetime,
            home,
            position: home,
            facing: Facing::North,
            hp: rules.max_health,
            rules,
            elapsed_ticks: 0,
            phase: BossPhase::Preparing,
            contributions: BTreeMap::new(),
            next_ability: 0,
            ability_index: 0,
            telegraph: None,
            regrouped_at: 0,
        }
    }

    pub fn telegraph(&self) -> Option<BossTelegraph> {
        self.telegraph
    }

    pub fn valid(&self) -> bool {
        if !self.rules.valid() || self.contributions.len() > MAX_CHARACTERS_PER_REGION {
            return false;
        }
        let total: u64 = self
            .contributions
            .values()
            .map(|row| u64::from(row.damage))
            .sum();
        self.encounter > 0
            && self.hp <= self.rules.max_health
            && self.elapsed_ticks <= self.rules.encounter_ticks
            && self.ability_index < self.rules.abilities.len()
            && (self.hp == 0) == (self.phase == BossPhase::Defeated)
            && total == u64::from(self.rules.max_health - self.hp)
            && self.contributions.iter().all(|(&account, row)| {
                account != 0
                    && row.damage > 0
                    && row.attacks > 0
                    && row.first_tick <= row.last_tick
                    && row.last_tick <= self.elapsed_ticks
            })
    }
}

#[derive(Clone, Serialize, Deserialize)]
pub(crate) struct BossActor {
    pub(crate) handle: EntityHandle,
    pub(crate) snapshot: BossSnapshot,
}

impl RegionState {
    pub fn boss(&self) -> Option<(&BossSnapshot, EntityHandle)> {
        self.boss.as_ref().map(|boss| (&boss.snapshot, boss.handle))
    }

    pub(crate) fn spawn_boss(
        &mut self,
        encounter: u64,
        placeholder_key: &str,
        home: Position,
        rules: BossRules,
        restored: Option<BossSnapshot>,
    ) -> Result<EntityHandle, WorldError> {
        if self.boss.is_some() {
            return Err(WorldError::CreatureOccupied);
        }
        let profile = rules.movement().ok_or(WorldError::InvalidContent)?;
        if encounter == 0
            || !rules.valid()
            || !self.definition.is_walkable(home, profile.half_extent_cm())
        {
            return Err(WorldError::InvalidContent);
        }
        let ordinal = self.next_spawn.ok_or(WorldError::CounterExhausted)?;
        i64::try_from(ordinal.get()).map_err(|_| WorldError::CounterExhausted)?;
        let snapshot = if let Some(snapshot) = restored {
            if !snapshot.valid()
                || snapshot.encounter != encounter
                || snapshot.rules != rules
                || snapshot.home != home
            {
                return Err(WorldError::InvalidContent);
            }
            snapshot
        } else {
            BossSnapshot::new(
                encounter,
                CreatureLifetime {
                    region_run: self.run,
                    ordinal,
                },
                home,
                rules,
            )
        };
        let handle = self.spawn(
            EntityKind::WorldBoss,
            snapshot.position,
            placeholder_key,
            profile,
            PROJECTED_HP,
        )?;
        self.next_spawn = ordinal.checked_next();
        if let Ok(entity) = self.entity_mut(handle) {
            entity.pose.facing = snapshot.facing;
        }
        self.boss = Some(BossActor { handle, snapshot });
        self.project_boss_hp();
        Ok(handle)
    }

    pub(crate) fn remove_boss(&mut self, encounter: u64) {
        if self
            .boss
            .as_ref()
            .is_some_and(|boss| boss.snapshot.encounter == encounter)
            && let Some(boss) = self.boss.take()
        {
            let _ = self.despawn(boss.handle);
        }
    }

    pub(crate) fn set_boss_identities(&mut self, identities: BTreeMap<CharacterId, BossIdentity>) {
        self.boss_identities = identities;
    }

    fn project_boss_hp(&mut self) {
        if let Some((state, handle)) = self.boss() {
            let hp = (u64::from(state.hp) * u64::from(PROJECTED_HP))
                .div_ceil(u64::from(state.rules.max_health)) as u16;
            if let Ok(entity) = self.entity_mut(handle) {
                entity.vitals.hp = hp;
            }
        }
    }

    pub(crate) fn fail_boss(&mut self, encounter: u64) {
        if let Some(boss) = self
            .boss
            .as_mut()
            .filter(|boss| boss.snapshot.encounter == encounter && !boss.snapshot.phase.terminal())
        {
            boss.snapshot.phase = BossPhase::Failed;
            boss.snapshot.telegraph = None;
        }
    }

    fn boss_active_actor(
        &self,
        id: CharacterId,
        home: Position,
        radius: i32,
    ) -> Option<EntityHandle> {
        let handle = self.character_handle(id)?;
        let entity = self.entity(handle).ok()?;
        let character = entity.character().ok()?;
        (character.lease.is_some()
            && !character.passage_fenced
            && entity.vitals.hp > 0
            && crate::spatial::in_radius(home, entity.pose.position, radius))
        .then_some(handle)
    }

    pub fn boss_participant_count(&self) -> usize {
        self.boss().map_or(0, |(boss, _)| {
            boss.contributions
                .iter()
                .filter(|&(account, contribution)| {
                    self.boss_identities
                        .get(&contribution.character)
                        .is_some_and(|entry| entry.account == *account)
                        && self
                            .boss_active_actor(
                                contribution.character,
                                boss.home,
                                boss.rules.territory_radius_cm,
                            )
                            .is_some()
                })
                .count()
        })
    }
}
