//! ECO06 criminality: who may strike whom in the frontier without breaking the law, and what
//! an unlawful blow or kill makes of the explorer. Every player hit records an aggression the
//! victim may answer in self-defense; an unprovoked hit on a citizen makes the attacker an
//! Outsider, an unlawful kill a Bandit. Criminal time runs down only while the explorer is
//! online, in the frontier and out of combat. Nothing here pays or takes money.

use serde::{Deserialize, Serialize};

use super::RegionState;
use crate::{EntityHandle, TICKS_PER_SECOND, Tick, WorldError};

const fn seconds(s: u32) -> u32 {
    s * TICKS_PER_SECOND
}

/// An Outsider's time after an unprovoked hit on a citizen (ECO06, Proposed).
pub const OUTSIDER_TICKS: u32 = seconds(600);
/// A Bandit's time after a first unlawful kill (ECO06, Proposed).
pub const BANDIT_TICKS: u32 = seconds(1_800);
/// Each further unlawful kill adds this, up to the cap (ECO06, Proposed).
pub const BANDIT_KILL_TICKS: u32 = seconds(900);
pub const BANDIT_CAP_TICKS: u32 = seconds(7_200);
/// How long a victim may answer an aggression in self-defense (ECO06, Proposed).
pub const AGGRESSION_TICKS: u64 = 30 * TICKS_PER_SECOND as u64;
/// The initiator of a fight stays in combat this long: no safe haven, no clean logout.
pub const INITIATOR_TAG_TICKS: u16 = 30 * TICKS_PER_SECOND as u16;

/// Public standing, shown on every row (colors and icons in the client).
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Ord, PartialOrd, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Reputation {
    #[default]
    Citizen,
    Outsider,
    Bandit,
}

/// An explorer's criminal record: the live standing and lifetime counters.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
pub struct Standing {
    pub reputation: Reputation,
    /// Ticks of criminal time left; zero for a citizen.
    pub remaining_ticks: u32,
    /// Unlawful kills since the explorer was last a citizen.
    pub streak_kills: u16,
    pub illegal_kills: u32,
    /// Criminals brought down: the justiceiro's tally.
    pub justice_kills: u32,
    pub pvp_deaths: u32,
}

impl Standing {
    /// 0 none, 1 Procurado, 2 Perigoso, 3 Criminoso habitual, 4 Fora da lei (Proposed tiers
    /// by unlawful kills in the current streak).
    pub fn notoriety(&self) -> u8 {
        if self.reputation != Reputation::Bandit {
            return 0;
        }
        match self.streak_kills {
            0 | 1 => 1,
            2..=3 => 2,
            4..=6 => 3,
            _ => 4,
        }
    }

    pub fn remaining_seconds(&self) -> u32 {
        self.remaining_ticks.div_ceil(TICKS_PER_SECOND)
    }

    /// An unprovoked hit on a citizen.
    fn aggress(&mut self) {
        match self.reputation {
            Reputation::Citizen => {
                self.reputation = Reputation::Outsider;
                self.remaining_ticks = OUTSIDER_TICKS;
            }
            Reputation::Outsider => self.remaining_ticks = self.remaining_ticks.max(OUTSIDER_TICKS),
            Reputation::Bandit => {}
        }
    }

    /// An unlawful kill.
    fn murder(&mut self) {
        self.streak_kills = self.streak_kills.saturating_add(1);
        self.illegal_kills = self.illegal_kills.saturating_add(1);
        self.remaining_ticks = if self.reputation == Reputation::Bandit {
            self.remaining_ticks
                .saturating_add(BANDIT_KILL_TICKS)
                .min(BANDIT_CAP_TICKS)
        } else {
            BANDIT_TICKS
        };
        self.reputation = Reputation::Bandit;
    }

    /// One tick served; time spent brings the explorer back to citizenship.
    fn serve(&mut self) {
        self.remaining_ticks = self.remaining_ticks.saturating_sub(1);
        if self.remaining_ticks == 0 {
            self.reputation = Reputation::Citizen;
            self.streak_kills = 0;
        }
    }

    /// Row bits: 0–1 reputation, 2–4 notoriety.
    pub fn flags(&self) -> u8 {
        self.reputation as u8 | (self.notoriety() << 2)
    }
}

/// Combat tag applied to legitimate Red Zone PvP engagements (10 s) to prevent combat-logging
/// or instant portal escape without turning players into criminals (`ADR-0057`).
pub(super) const LAWLESS_COMBAT_TAG_TICKS: u16 = 200;

/// How a hit or a kill stood before the law.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) struct Verdict {
    /// The victim had struck the attacker first, recently.
    self_defense: bool,
    /// Lawful: red-zone free PvP, self-defense, or the victim is a criminal.
    lawful: bool,
    /// Both combatants are inside an enabled Red Lawless Zone (`ADR-0057`).
    lawless: bool,
}

impl RegionState {
    fn verdict(&self, hitter: EntityHandle, target: EntityHandle) -> Option<Verdict> {
        let attacker_entity = self.entity(hitter).ok()?;
        let victim_entity = self.entity(target).ok()?;
        let attacker = attacker_entity.character().ok()?;
        let victim = victim_entity.character().ok()?;
        let lawless = self.risk_tier_at(attacker_entity.pose.position) == crate::RiskTier::Red
            && self.risk_tier_at(victim_entity.pose.position) == crate::RiskTier::Red;
        let self_defense = attacker
            .aggressors
            .get(&victim.id)
            .is_some_and(|until| self.tick < *until);
        Some(Verdict {
            self_defense,
            lawful: lawless || self_defense || victim.standing.reputation != Reputation::Citizen,
            lawless,
        })
    }

    /// Judge a landed player hit before its damage: record the aggression and return how
    /// long the attacker stays in combat (an initiator longer than a defender).
    pub(super) fn judge_hit(
        &mut self,
        hitter: EntityHandle,
        target: EntityHandle,
        tick: Tick,
    ) -> u16 {
        let Some(verdict) = self.verdict(hitter, target) else {
            return super::combat::COMBAT_TAG_TICKS;
        };
        let attacker_id = self
            .entity(hitter)
            .ok()
            .and_then(|e| e.character().ok())
            .map(|c| c.id);
        if !verdict.lawful
            && let Ok(attacker) = self.entity_mut(hitter).and_then(|e| e.character_mut())
        {
            attacker.standing.aggress();
        }
        if let (Some(id), Ok(victim)) = (
            attacker_id,
            self.entity_mut(target).and_then(|e| e.character_mut()),
        ) {
            victim
                .aggressors
                .insert(id, Tick::new(tick.get().saturating_add(AGGRESSION_TICKS)));
        }
        if verdict.lawless {
            LAWLESS_COMBAT_TAG_TICKS
        } else if verdict.self_defense {
            super::combat::COMBAT_TAG_TICKS
        } else {
            INITIATOR_TAG_TICKS
        }
    }

    /// Judge a player kill: an unlawful one makes a Bandit, a criminal's fall counts for the
    /// justiceiro. Returns whether it was lawful.
    pub(super) fn judge_kill(&mut self, hitter: EntityHandle, target: EntityHandle) -> bool {
        let Some(verdict) = self.verdict(hitter, target) else {
            return true;
        };
        let criminal = self
            .entity(target)
            .ok()
            .and_then(|e| e.character().ok())
            .is_some_and(|v| v.standing.reputation != Reputation::Citizen);
        let victim_id = self
            .entity(target)
            .ok()
            .and_then(|e| e.character().ok())
            .map(|c| c.id);
        if let Ok(attacker) = self.entity_mut(hitter).and_then(|e| e.character_mut()) {
            if !verdict.lawful {
                attacker.standing.murder();
            } else if criminal {
                attacker.standing.justice_kills = attacker.standing.justice_kills.saturating_add(1);
            }
            if let Some(id) = victim_id {
                attacker.aggressors.remove(&id);
            }
        }
        if let Ok(victim) = self.entity_mut(target).and_then(|e| e.character_mut()) {
            victim.standing.pvp_deaths = victim.standing.pvp_deaths.saturating_add(1);
            victim.aggressors.clear();
        }
        verdict.lawful
    }

    /// Per tick: criminal time runs down for explorers online, alive, in the frontier and out
    /// of combat; stale aggressions lapse.
    pub(super) fn advance_justice(&mut self, tick: Tick) {
        if self.characters.is_empty() {
            return;
        }
        let mut handles = std::mem::take(&mut self.scratch_handles);
        handles.clear();
        handles.extend(self.characters.values().copied());
        for &handle in &handles {
            let Some(entity) = self
                .entities
                .get_mut(&handle.id)
                .filter(|entity| entity.handle == handle)
            else {
                continue;
            };
            let pos = entity.pose.position;
            let calm = tick >= entity.vitals.pvp_tag_until && entity.vitals.hp > 0;
            let Ok(actor) = entity.character_mut() else {
                continue;
            };
            if !actor.aggressors.is_empty() {
                actor.aggressors.retain(|_, until| tick < *until);
            }
            if actor.standing.reputation != Reputation::Citizen
                && actor.lease.is_some()
                && calm
                && !self.definition.is_protected_zone(pos)
            {
                actor.standing.serve();
            }
        }
        self.scratch_handles = handles;
    }

    /// The explorer's criminal record, live.
    pub fn standing(&self, handle: EntityHandle) -> Result<Standing, WorldError> {
        Ok(self.entity(handle)?.character()?.standing)
    }

    /// Install the record persistence confirmed (a login).
    pub(crate) fn set_standing(
        &mut self,
        handle: EntityHandle,
        standing: Standing,
    ) -> Result<(), WorldError> {
        self.entity_mut(handle)?.character_mut()?.standing = standing;
        Ok(())
    }

    /// Public row bits: 0–1 reputation, 2–4 notoriety, 5 in combat as initiator, 6–7 cargo tier (ADR-0057).
    pub fn standing_flags(&self, handle: EntityHandle) -> u8 {
        self.entity(handle).map_or(0, |e| {
            let (record, cargo) = e
                .character()
                .map(|c| (c.standing.flags(), (c.cargo_tier & 0x03) << 6))
                .unwrap_or((0, 0));
            let tagged = e.vitals.pvp_tag_until.get()
                > self
                    .tick
                    .get()
                    .saturating_add(u64::from(super::combat::COMBAT_TAG_TICKS));
            record | (u8::from(tagged) << 5) | cargo
        })
    }
}
