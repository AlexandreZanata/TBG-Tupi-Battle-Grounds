//! Authoritative frontier justice (`ADR-0041`, `ADR-0057`, `ADR-0063`): who may strike whom
//! across Green Safe Zones, Yellow Mixed Areas, and Red Lawless Lands, how lawful defenders
//! earn Vigilante standing, how unprovoked assaults and unlawful kills progress through
//! Outsider, Fugitive, and Bandit notoriety tiers, and the server-defined nameplate palette.

use serde::{Deserialize, Serialize};

use super::RegionState;
use crate::{EntityHandle, TICKS_PER_SECOND, Tick, WorldError};

const fn seconds(s: u32) -> u32 {
    s * TICKS_PER_SECOND
}

/// How long a Vigilante keeps lawful defender status after bringing down a criminal (ADR-0063, Proposed).
pub const VIGILANTE_TICKS: u32 = seconds(1_800);
/// An Outsider's time after an unprovoked hit on a lawful explorer (ECO06, Proposed).
pub const OUTSIDER_TICKS: u32 = seconds(600);
/// A Fugitive's time after a first unlawful kill or fleeing into a protected zone while tagged (ADR-0063, Proposed).
pub const FUGITIVE_TICKS: u32 = seconds(1_200);
/// A Bandit's time upon escalating from repeat unlawful kills (ADR-0063, Proposed).
pub const BANDIT_TICKS: u32 = seconds(1_800);
/// Each further unlawful kill adds this, up to the cap (ECO06, Proposed).
pub const BANDIT_KILL_TICKS: u32 = seconds(900);
pub const BANDIT_CAP_TICKS: u32 = seconds(7_200);
/// How long a victim may answer an aggression in self-defense (ECO06, Proposed).
pub const AGGRESSION_TICKS: u64 = 30 * TICKS_PER_SECOND as u64;
/// The initiator of a fight stays in combat this long: no safe haven, no clean logout.
pub const INITIATOR_TAG_TICKS: u16 = 30 * TICKS_PER_SECOND as u16;

/// Public standing, carried on every snapshot row and paired with a server-defined RGB tint.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Ord, PartialOrd, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[repr(u8)]
pub enum Reputation {
    #[default]
    Citizen = 0,
    Vigilante = 1,
    Outsider = 2,
    Fugitive = 3,
    Bandit = 4,
}

impl Reputation {
    /// Total number of public justice standings (ADR-0063).
    pub const COUNT: usize = 5;

    /// Canonical server-defined sRGB nameplate colors indexed by `wire_code()` (ADR-0063, Proposed):
    /// 0 Citizen (calm green), 1 Vigilante (sky blue), 2 Outsider (warm amber),
    /// 3 Fugitive (fiery orange), 4 Bandit (crimson red).
    pub const DEFAULT_NAMEPLATE_RGB: [[u8; 3]; Self::COUNT] = [
        [140, 209, 133],
        [92, 200, 255],
        [245, 179, 76],
        [242, 116, 53],
        [242, 82, 68],
    ];

    pub const fn wire_code(self) -> u8 {
        self as u8
    }

    pub const fn from_wire_code(code: u8) -> Option<Self> {
        match code {
            0 => Some(Self::Citizen),
            1 => Some(Self::Vigilante),
            2 => Some(Self::Outsider),
            3 => Some(Self::Fugitive),
            4 => Some(Self::Bandit),
            _ => None,
        }
    }

    /// True for explorers in good standing before the law (Citizen and Vigilante).
    pub const fn is_lawful(self) -> bool {
        matches!(self, Self::Citizen | Self::Vigilante)
    }

    /// True for explorers outside the law who may be struck lawfully in Mixed Areas.
    pub const fn is_criminal(self) -> bool {
        !self.is_lawful()
    }

    /// True for wanted offenders listed on the Wanted Board and barred from vault deposits.
    pub const fn is_wanted(self) -> bool {
        matches!(self, Self::Fugitive | Self::Bandit)
    }

    /// Server-defined sRGB color for this standing.
    pub const fn nameplate_rgb(self) -> [u8; 3] {
        Self::DEFAULT_NAMEPLATE_RGB[self.wire_code() as usize]
    }
}

/// An explorer's criminal record: the live standing and lifetime counters.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
pub struct Standing {
    pub reputation: Reputation,
    /// Ticks of active status time left; zero for a Citizen.
    pub remaining_ticks: u32,
    /// Unlawful kills since the explorer was last lawful.
    pub streak_kills: u16,
    pub illegal_kills: u32,
    /// Criminals brought down lawfully: the Vigilante's tally.
    pub justice_kills: u32,
    pub pvp_deaths: u32,
}

impl Standing {
    /// 0 none (including Fugitive), 1 Procurado, 2 Perigoso, 3 Criminoso habitual, 4 Fora da lei
    /// (ADR-0063 Proposed tiers by unlawful kills in the current streak; only Bandits carry one).
    pub fn notoriety(&self) -> u8 {
        if self.reputation != Reputation::Bandit {
            return 0;
        }
        match self.streak_kills {
            0..=2 => 1,
            3..=4 => 2,
            5..=6 => 3,
            _ => 4,
        }
    }

    pub fn remaining_seconds(&self) -> u32 {
        self.remaining_ticks.div_ceil(TICKS_PER_SECOND)
    }

    /// Compact 5-bit public status code (0..=7) for `EntityRow.standing` bits 0..=4 (wire 1.31):
    /// 0 Citizen, 1 Vigilante, 2 Outsider, 3 Fugitive, 4..=7 Bandit notoriety 1..=4.
    pub fn status_code(&self) -> u8 {
        match self.reputation {
            Reputation::Citizen => 0,
            Reputation::Vigilante => 1,
            Reputation::Outsider => 2,
            Reputation::Fugitive => 3,
            Reputation::Bandit => 3 + self.notoriety().clamp(1, 4),
        }
    }

    /// An unprovoked hit on a lawful explorer (Citizen or Vigilante) in a Mixed Area.
    fn aggress(&mut self) {
        match self.reputation {
            Reputation::Citizen | Reputation::Vigilante => {
                self.reputation = Reputation::Outsider;
                self.remaining_ticks = OUTSIDER_TICKS;
            }
            Reputation::Outsider => {
                self.remaining_ticks = self.remaining_ticks.max(OUTSIDER_TICKS);
            }
            Reputation::Fugitive | Reputation::Bandit => {}
        }
    }

    /// A combat-tagged Outsider fled into a Green protected zone: promoted to Fugitive.
    fn flee_to_sanctuary(&mut self) {
        if self.reputation == Reputation::Outsider {
            self.reputation = Reputation::Fugitive;
            self.remaining_ticks = self.remaining_ticks.max(FUGITIVE_TICKS);
        }
    }

    /// An unlawful kill in a Mixed Area: first kill makes a Fugitive, repeat kills make a Bandit.
    fn murder(&mut self) {
        self.streak_kills = self.streak_kills.saturating_add(1);
        self.illegal_kills = self.illegal_kills.saturating_add(1);
        if self.reputation == Reputation::Bandit {
            self.remaining_ticks = self
                .remaining_ticks
                .saturating_add(BANDIT_KILL_TICKS)
                .min(BANDIT_CAP_TICKS);
        } else if self.streak_kills >= 2 || self.reputation == Reputation::Fugitive {
            self.reputation = Reputation::Bandit;
            self.remaining_ticks = BANDIT_TICKS;
        } else {
            self.reputation = Reputation::Fugitive;
            self.remaining_ticks = FUGITIVE_TICKS;
        }
    }

    /// Lawful takedown of a criminal outside Red Lawless zones: increments justice tally and
    /// grants or refreshes Vigilante standing for lawful explorers.
    fn reward_justice(&mut self) {
        self.justice_kills = self.justice_kills.saturating_add(1);
        if self.reputation.is_lawful() {
            self.reputation = Reputation::Vigilante;
            self.remaining_ticks = VIGILANTE_TICKS;
        }
    }

    /// One tick served; time spent returns the explorer to Citizen standing.
    fn serve(&mut self) {
        self.remaining_ticks = self.remaining_ticks.saturating_sub(1);
        if self.remaining_ticks == 0 {
            self.reputation = Reputation::Citizen;
            self.streak_kills = 0;
        }
    }

    /// Row bits 0..=4: compact 5-bit standing status code (`0..=7`, wire 1.31).
    pub fn flags(&self) -> u8 {
        self.status_code()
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
    /// Lawful: Red-zone free PvP, self-defense, or the victim is a criminal.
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
            lawful: lawless || self_defense || victim.standing.reputation.is_criminal(),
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

    /// Judge a player kill: an unlawful one progresses through Fugitive then Bandit; a lawful
    /// takedown of a criminal outside Red Lawless zones rewards Vigilante standing.
    pub(super) fn judge_kill(&mut self, hitter: EntityHandle, target: EntityHandle) -> bool {
        let Some(verdict) = self.verdict(hitter, target) else {
            return true;
        };
        let criminal = self
            .entity(target)
            .ok()
            .and_then(|e| e.character().ok())
            .is_some_and(|v| v.standing.reputation.is_criminal());
        let victim_id = self
            .entity(target)
            .ok()
            .and_then(|e| e.character().ok())
            .map(|c| c.id);
        if let Ok(attacker) = self.entity_mut(hitter).and_then(|e| e.character_mut()) {
            if !verdict.lawful {
                attacker.standing.murder();
            } else if criminal && !verdict.lawless {
                attacker.standing.reward_justice();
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

    /// Per tick: promote combat-tagged Outsiders who flee into Green sanctuaries to Fugitive;
    /// count down Vigilante time online out of combat; count down criminal sentences only while
    /// online, alive, out of combat, and outside Green protected zones; lapse stale aggressions.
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
            let alive = entity.vitals.hp > 0;
            let tagged = tick < entity.vitals.pvp_tag_until;
            let calm = !tagged && alive;
            let protected = self.definition.is_protected_zone(pos);
            let Ok(actor) = entity.character_mut() else {
                continue;
            };
            if !actor.aggressors.is_empty() {
                actor.aggressors.retain(|_, until| tick < *until);
            }
            if actor.lease.is_none() || !alive {
                continue;
            }
            if actor.standing.reputation == Reputation::Outsider && tagged && protected {
                actor.standing.flee_to_sanctuary();
            }
            match actor.standing.reputation {
                Reputation::Citizen => {}
                Reputation::Vigilante => {
                    if calm {
                        actor.standing.serve();
                    }
                }
                Reputation::Outsider | Reputation::Fugitive | Reputation::Bandit => {
                    if calm && !protected {
                        actor.standing.serve();
                    }
                }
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

    /// Public row bits (wire 1.31): 0–4 compact standing status (`0..=7`), 5 in combat as
    /// initiator, 6–7 mount cargo visual tier (`ADR-0057`).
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
