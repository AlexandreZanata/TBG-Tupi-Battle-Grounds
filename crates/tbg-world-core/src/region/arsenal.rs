//! ECO04 individual weapons on the live actor: the carried instances persistence confirmed,
//! the armed one, its effective profile and the wear its authoritative shots cause.

use super::{RegionState, WeaponRules};
use crate::{EntityHandle, NO_WEAPON, WorldError, entity::Character};

/// Most weapon instances a character carries in the Hunter's Bag belt.
pub const MAX_ARMED: usize = 2;
/// The armed position of an explorer who holds no weapon and fights with the dinosaur's own
/// attack (the claw slot). A weapon that breaks leaves the hand for it (ADR-0049).
pub const UNARMED: u8 = u8::MAX;

/// One carried weapon instance as persistence last confirmed it, worn by live shots.
#[derive(Clone, Copy, Debug, Eq, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct ArmedWeapon {
    /// The `item_instances` id: two weapons of one model are two instances.
    pub instance: u128,
    /// The catalog model: rules, visuals and animation.
    pub weapon_id: u8,
    pub upgrade: u8,
    pub durability: u16,
    pub max_durability: u16,
    /// Repair generation. Wear is recorded against the generation it was measured in, so
    /// wear from before a repair never overwrites the repaired durability.
    pub maintenance: u32,
}

/// The effective combat profile of a weapon model at an upgrade level.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct WeaponProfile {
    pub damage_hp: u16,
    pub range_cm: i32,
    pub cooldown_ticks: u16,
    pub reload_ticks: u16,
}

/// A weapon's damage after upgrades: +10% of its base per level, rounded up (the BE006 rule).
/// Range, cadence and reload never change with upgrades.
pub fn upgraded_damage(base: u16, level: u8) -> u16 {
    let bonus = (u32::from(base) * u32::from(level)).div_ceil(10);
    u16::try_from(u32::from(base) + bonus).unwrap_or(u16::MAX)
}

impl WeaponRules {
    pub(super) fn upgraded(self, level: u8) -> Self {
        Self {
            damage_hp: upgraded_damage(self.damage_hp, level),
            ..self
        }
    }
}

/// The carried instances and the armed position; present once the server admits instances.
#[derive(Clone, Debug, Default, serde::Serialize, serde::Deserialize)]
pub(crate) struct Arsenal {
    pub(crate) weapons: Vec<ArmedWeapon>,
    pub(crate) armed: u8,
}

impl Arsenal {
    fn armed(&self) -> Option<&ArmedWeapon> {
        self.weapons.get(usize::from(self.armed))
    }
}

impl Arsenal {
    /// The position to hold after a belt change: no weapon when the explorer chose none, the
    /// weapon held before while it still works (none once it broke), else the first working one.
    fn holding(previous: Option<&Arsenal>, weapons: &[ArmedWeapon]) -> u8 {
        let working = |i: &usize| weapons.get(*i).is_some_and(|w| w.durability > 0);
        if previous.is_some_and(|p| p.armed == UNARMED) {
            return UNARMED;
        }
        let kept = previous
            .and_then(Arsenal::armed)
            .and_then(|held| weapons.iter().position(|w| w.instance == held.instance));
        let position = match kept {
            Some(i) => Some(i).filter(working),
            None => (0..weapons.len()).find(working),
        };
        position
            .and_then(|i| u8::try_from(i).ok())
            .unwrap_or(UNARMED)
    }
}

impl Character {
    /// One authoritative shot wears the armed instance by one point, however many
    /// projectiles the client draws for it. The shot that breaks it puts it away.
    pub(crate) fn wear_armed(&mut self) {
        let Some(arsenal) = self.arsenal.as_mut() else {
            return;
        };
        let Some(weapon) = arsenal.weapons.get_mut(usize::from(arsenal.armed)) else {
            return;
        };
        weapon.durability = weapon.durability.saturating_sub(1);
        if weapon.durability == 0 {
            arsenal.armed = UNARMED;
            self.weapon_id = NO_WEAPON;
            self.shot = None;
        }
    }
}

impl RegionState {
    /// The effective profile of a catalog weapon at an upgrade level.
    pub fn weapon_profile(&self, weapon_id: u8, upgrade: u8) -> Option<WeaponProfile> {
        let rules = self.weapons.get(usize::from(weapon_id))?.upgraded(upgrade);
        Some(WeaponProfile {
            damage_hp: rules.damage_hp,
            range_cm: rules.range_cm,
            cooldown_ticks: rules.cooldown_ticks,
            reload_ticks: rules.reload_ticks,
        })
    }

    /// The rules the character fires with: its armed instance unless broken, or the legacy
    /// catalog slot of a character the server admitted without instances.
    pub(super) fn armed_rules(&self, character: &Character) -> Option<WeaponRules> {
        match &character.arsenal {
            Some(arsenal) => {
                let weapon = arsenal.armed().filter(|w| w.durability > 0)?;
                Some(
                    self.weapons
                        .get(usize::from(weapon.weapon_id))?
                        .upgraded(weapon.upgrade),
                )
            }
            None => self.weapons.get(usize::from(character.weapon_id)).copied(),
        }
    }

    /// The carried instances (live durability) and the armed position, if instanced.
    pub fn arsenal(
        &self,
        handle: EntityHandle,
    ) -> Result<Option<(Vec<ArmedWeapon>, u8)>, WorldError> {
        Ok(self
            .entity(handle)?
            .character()?
            .arsenal
            .as_ref()
            .map(|a| (a.weapons.clone(), a.armed)))
    }

    /// Install the carried instances persistence confirmed. Live wear of the same instance and
    /// repair generation is kept, so a reload, a bank trip or a reconnect never restores it.
    pub(crate) fn set_arsenal(
        &mut self,
        handle: EntityHandle,
        mut weapons: Vec<ArmedWeapon>,
    ) -> Result<(), WorldError> {
        let models = self.weapons.len().min(16);
        if weapons.len() > MAX_ARMED
            || weapons
                .iter()
                .any(|w| usize::from(w.weapon_id) >= models || w.durability > w.max_durability)
        {
            return Err(WorldError::InvalidContent);
        }
        let actor = self.entity_mut(handle)?.character_mut()?;
        if let Some(previous) = &actor.arsenal {
            for weapon in &mut weapons {
                if let Some(live) = previous
                    .weapons
                    .iter()
                    .find(|p| p.instance == weapon.instance && p.maintenance == weapon.maintenance)
                {
                    weapon.durability = weapon.durability.min(live.durability);
                }
            }
        }
        let armed = Arsenal::holding(actor.arsenal.as_ref(), &weapons);
        let mask = weapons.iter().fold(0u16, |m, w| m | (1 << w.weapon_id));
        let ordinal = weapons
            .get(usize::from(armed))
            .map_or(NO_WEAPON, |w| w.weapon_id);
        if actor.weapon_id != ordinal {
            actor.shot = None;
        }
        actor.weapon_id = ordinal;
        actor.carried_weapons = mask;
        actor.entitled_weapons = mask;
        actor.arsenal = Some(Arsenal { weapons, armed });
        Ok(())
    }

    /// Arm the carried instance at `slot` of the belt, or `UNARMED` to fight with the dinosaur
    /// alone. A broken weapon stays in the bag until it is repaired (ADR-0049).
    pub(super) fn arm_weapon(&mut self, handle: EntityHandle, slot: u8) -> Result<(), WorldError> {
        let entity = self.entity_mut(handle)?;
        if entity.vitals.hp == 0 {
            return Err(WorldError::InvalidRide);
        }
        let actor = entity.character_mut()?;
        if actor.passage_fenced {
            return Err(WorldError::TransferPending);
        }
        let arsenal = actor.arsenal.as_mut().ok_or(WorldError::InvalidContent)?;
        let held = if slot == UNARMED {
            NO_WEAPON
        } else {
            arsenal
                .weapons
                .get(usize::from(slot))
                .filter(|weapon| weapon.durability > 0)
                .ok_or(WorldError::InvalidContent)?
                .weapon_id
        };
        arsenal.armed = slot;
        if actor.weapon_id != held {
            actor.shot = None;
        }
        actor.weapon_id = held;
        Ok(())
    }

    /// The legacy model selection on an instanced actor arms the first instance of that model.
    pub(super) fn arm_model(
        &mut self,
        handle: EntityHandle,
        weapon_id: u8,
    ) -> Result<bool, WorldError> {
        let Some(slot) = self
            .entity(handle)?
            .character()?
            .arsenal
            .as_ref()
            .map(|a| a.weapons.iter().position(|w| w.weapon_id == weapon_id))
        else {
            return Ok(false);
        };
        let slot = slot
            .and_then(|slot| u8::try_from(slot).ok())
            .ok_or(WorldError::InvalidContent)?;
        self.arm_weapon(handle, slot)?;
        Ok(true)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn eco04_upgrades_add_ten_percent_of_base_damage_per_level_rounded_up() {
        assert_eq!(upgraded_damage(8, 0), 8);
        assert_eq!(upgraded_damage(8, 1), 9);
        assert_eq!(upgraded_damage(8, 3), 11);
        assert_eq!(upgraded_damage(21, 3), 28);
        assert_eq!(upgraded_damage(10, 2), 12);
    }
}
