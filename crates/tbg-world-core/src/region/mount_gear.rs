//! ECO05 mount gear on the live actor: the pieces installed on each owned dinosaur, their
//! modifiers composed once over the individual's genetic stats, and the wear hits cause.
//! Gear never touches genes, seed, rarity, experience or identity.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::{RegionState, mount_individual::HpPolicy};
use crate::entity::{EntityKind, Riding};
use crate::genetics::{EffectiveStats, MAX_DAMAGE, MAX_DEFENSE, MAX_HP, MAX_STEP_CM, MIN_STEP_CM};
use crate::{ControlLease, EntityHandle, WorldError, upgraded_damage};

/// One of each: saddle, head, body, legs, accessory.
pub const MAX_GEAR_SLOTS: usize = 5;
pub const SADDLE_SLOT: u8 = 0;
pub const BODY_SLOT: u8 = 2;
/// However many pieces stack, gear moves speed at most this far (basis points).
pub const GEAR_SPEED_MIN_BPS: i32 = -3_000;
pub const GEAR_SPEED_MAX_BPS: i32 = 1_500;

/// What a piece adds once over the genetic stats; negative values are trade-offs.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
pub struct GearModifiers {
    pub hp: i16,
    pub damage: i16,
    pub defense: i16,
    pub speed_bps: i16,
}

impl GearModifiers {
    /// Upgraded modifiers: +10% per level on each positive bonus, rounded up (the rule weapons
    /// use). Penalties and speed never change with upgrades.
    pub fn upgraded(self, level: u8) -> Self {
        let up = |value: i16| match u16::try_from(value) {
            Ok(positive) if positive > 0 => {
                i16::try_from(upgraded_damage(positive, level)).unwrap_or(i16::MAX)
            }
            _ => value,
        };
        Self {
            hp: up(self.hp),
            damage: up(self.damage),
            defense: up(self.defense),
            speed_bps: self.speed_bps,
        }
    }

    fn add(self, other: Self) -> Self {
        Self {
            hp: self.hp.saturating_add(other.hp),
            damage: self.damage.saturating_add(other.damage),
            defense: self.defense.saturating_add(other.defense),
            speed_bps: self.speed_bps.saturating_add(other.speed_bps),
        }
    }
}

/// One installed piece as persistence confirmed it, worn by live hits.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct GearPiece {
    /// The `item_instances` id.
    pub instance: u128,
    /// 0 saddle, 1 head, 2 body, 3 legs, 4 accessory.
    pub slot: u8,
    /// The public visual variant within its slot.
    pub visual: u8,
    /// Already upgraded.
    pub modifiers: GearModifiers,
    pub durability: u16,
    pub max_durability: u16,
    /// Repair generation, as for weapons.
    pub maintenance: u32,
}

/// The combined modifiers of the pieces; a broken piece gives nothing.
pub fn gear_totals(pieces: &[GearPiece]) -> GearModifiers {
    pieces
        .iter()
        .filter(|piece| piece.durability > 0)
        .fold(GearModifiers::default(), |sum, piece| {
            sum.add(piece.modifiers)
        })
}

/// Species, genes, level and Evolution first; equipment once; the hard limits last. The same
/// function serves the simulation, the owner's view and the client's comparison.
pub fn with_gear(stats: EffectiveStats, gear: GearModifiers) -> EffectiveStats {
    let clamp = |base: u16, add: i16, low: i32, high: u32| {
        let value =
            (i32::from(base) + i32::from(add)).clamp(low, i32::try_from(high).unwrap_or(i32::MAX));
        u16::try_from(value).unwrap_or(base)
    };
    let speed = i64::from(i32::from(gear.speed_bps).clamp(GEAR_SPEED_MIN_BPS, GEAR_SPEED_MAX_BPS));
    let step = |base: i32| {
        let scaled = i64::from(base) * (10_000 + speed) / 10_000;
        i32::try_from(scaled.clamp(i64::from(MIN_STEP_CM), i64::from(MAX_STEP_CM))).unwrap_or(base)
    };
    EffectiveStats {
        max_hp: clamp(stats.max_hp, gear.hp, 1, MAX_HP),
        damage: clamp(stats.damage, gear.damage, 1, MAX_DAMAGE),
        defense: clamp(stats.defense, gear.defense, 0, MAX_DEFENSE),
        step_cm: step(stats.step_cm),
        run_step_cm: step(stats.run_step_cm),
    }
}

impl RegionState {
    /// The pieces installed on every owned dinosaur, by mount instance (live wear).
    pub fn mount_gear(
        &self,
        handle: EntityHandle,
    ) -> Result<BTreeMap<u64, Vec<GearPiece>>, WorldError> {
        Ok(self.entity(handle)?.character()?.gear.clone())
    }

    /// Install the gear persistence confirmed. Live wear of the same piece and repair
    /// generation is kept, the saddle flags follow, and stats refresh without healing; a
    /// character entering the world (`spawned`) keeps its share of HP instead.
    pub(crate) fn set_mount_gear(
        &mut self,
        handle: EntityHandle,
        mut gear: BTreeMap<u64, Vec<GearPiece>>,
        spawned: bool,
    ) -> Result<(), WorldError> {
        if gear.values().any(|pieces| {
            pieces.len() > MAX_GEAR_SLOTS
                || pieces.iter().any(|p| {
                    usize::from(p.slot) >= MAX_GEAR_SLOTS || p.durability > p.max_durability
                })
        }) {
            return Err(WorldError::InvalidContent);
        }
        let actor = self.entity_mut(handle)?.character_mut()?;
        for (mount, pieces) in &mut gear {
            let Some(live) = actor.gear.get(mount) else {
                continue;
            };
            for piece in pieces.iter_mut() {
                if let Some(worn) = live
                    .iter()
                    .find(|l| l.instance == piece.instance && l.maintenance == piece.maintenance)
                {
                    piece.durability = piece.durability.min(worn.durability);
                }
            }
        }
        for individual in actor.individuals.values_mut() {
            individual.saddled = gear
                .get(&individual.instance)
                .is_some_and(|pieces| pieces.iter().any(|p| p.slot == SADDLE_SLOT));
        }
        actor.gear = gear;
        let policy = if spawned {
            HpPolicy::Ratio
        } else {
            HpPolicy::Keep
        };
        self.refresh_mount(handle, policy);
        Ok(())
    }

    /// Where gear may change: alive at Casa da Montaria's counter while it offers saddles or
    /// armor, not climbing on or off, and not tagged for combat. Yields the ridden dinosaur's
    /// instance, whose gear changes only on foot.
    pub fn gear_access(&self, lease: ControlLease) -> Option<Option<u64>> {
        let service = self.counter_in_reach(lease)?;
        if service.id != "mount_stable" || !(service.offers("saddles") || service.offers("armor")) {
            return None;
        }
        let actor = self.entity(lease.entity()).ok()?.character().ok()?;
        let climbing = matches!(
            actor.riding,
            Riding::Mounting { .. } | Riding::Dismounting { .. }
        );
        if climbing || self.player_combat_flags(lease.entity()) & 1 != 0 {
            return None;
        }
        Some(
            (actor.riding == Riding::Mounted)
                .then(|| actor.individuals.get(&actor.mount_key).map(|i| i.instance))
                .flatten(),
        )
    }

    /// One received hit wears every piece of the ridden dinosaur by one point; a piece that
    /// breaks stops giving its bonuses at once (HP is clamped, never healed).
    pub(super) fn wear_ridden_gear(&mut self, target: EntityHandle) {
        let Ok(actor) = self.entity_mut(target).and_then(|e| e.character_mut()) else {
            return;
        };
        if actor.riding != Riding::Mounted {
            return;
        }
        let Some(instance) = actor.individuals.get(&actor.mount_key).map(|i| i.instance) else {
            return;
        };
        let Some(pieces) = actor.gear.get_mut(&instance) else {
            return;
        };
        let mut broke = false;
        for piece in pieces.iter_mut().filter(|p| p.durability > 0) {
            piece.durability -= 1;
            broke |= piece.durability == 0;
        }
        if broke {
            self.refresh_mount(target, HpPolicy::Keep);
        }
    }

    /// Public visuals of a ridden or parked dinosaur's gear: the saddle variant in bits 2–4 and
    /// the body armor variant in bits 5–7 of the row's flags. Nothing else is public.
    pub fn gear_visuals(&self, handle: EntityHandle) -> u8 {
        let Ok(entity) = self.entity(handle) else {
            return 0;
        };
        let rider = match &entity.kind {
            EntityKind::Character(c) if c.riding == Riding::Mounted => Some(c),
            EntityKind::ParkedMount => self.entities.values().find_map(|e| match &e.kind {
                EntityKind::Character(c) if c.riding.parked() == Some(handle) => Some(c),
                _ => None,
            }),
            _ => None,
        };
        let Some(pieces) = rider.and_then(|c| {
            let instance = c.individuals.get(&c.mount_key)?.instance;
            c.gear.get(&instance)
        }) else {
            return 0;
        };
        let visual = |slot: u8| {
            pieces
                .iter()
                .find(|p| p.slot == slot)
                .map_or(0, |p| p.visual.min(7))
        };
        (visual(SADDLE_SLOT) << 2) | (visual(BODY_SLOT) << 5)
    }

    /// The ridden or listed individual's equipment modifiers.
    pub(super) fn gear_of(&self, handle: EntityHandle, instance: u64) -> GearModifiers {
        self.entity(handle)
            .and_then(|e| e.character())
            .ok()
            .and_then(|c| c.gear.get(&instance))
            .map_or_else(GearModifiers::default, |pieces| gear_totals(pieces))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn stats() -> EffectiveStats {
        EffectiveStats {
            max_hp: 250,
            damage: 35,
            defense: 20,
            step_cm: 15,
            run_step_cm: 15,
        }
    }

    #[test]
    fn eco05_gear_adds_once_with_trade_offs_and_limits() {
        let saddle = GearModifiers {
            hp: 20,
            damage: 0,
            defense: 2,
            speed_bps: 0,
        };
        let barding = GearModifiers {
            hp: 30,
            damage: 3,
            defense: 12,
            speed_bps: -300,
        };
        let piece = |slot, modifiers, durability| GearPiece {
            instance: u128::from(slot) + 1,
            slot,
            visual: 1,
            modifiers,
            durability,
            max_durability: 100,
            maintenance: 0,
        };
        let total = gear_totals(&[piece(0, saddle, 50), piece(2, barding, 50)]);
        let equipped = with_gear(stats(), total);
        assert_eq!(
            (equipped.max_hp, equipped.damage, equipped.defense),
            (300, 38, 34)
        );
        assert_eq!(equipped.step_cm, 14, "3% slower, rounded down");
        // A broken piece gives nothing.
        let broken = with_gear(
            stats(),
            gear_totals(&[piece(0, saddle, 50), piece(2, barding, 0)]),
        );
        assert_eq!(
            (broken.max_hp, broken.defense, broken.step_cm),
            (270, 22, 15)
        );
        // Stacked speed stops at the gear limit, and the hard limits still hold.
        let wild = GearModifiers {
            hp: i16::MAX,
            damage: 0,
            defense: i16::MAX,
            speed_bps: i16::MIN,
        };
        let capped = with_gear(stats(), wild);
        assert_eq!((capped.max_hp, capped.defense), (10_000, 300));
        assert_eq!(capped.step_cm, 10, "never below 70% of the step");
        // Upgrades raise positive bonuses only.
        assert_eq!(
            barding.upgraded(2),
            GearModifiers {
                hp: 36,
                damage: 4,
                defense: 15,
                speed_bps: -300
            }
        );
    }
}
