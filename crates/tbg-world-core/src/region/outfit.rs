//! ADR-0056 human equipment on the live explorer: the pieces worn, their totals composed once
//! over the explorer's base (defense, maximum life, walking step), and the wear hits and defeats
//! cause. Mounted, every blow lands on the dinosaur and none of this applies.

use serde::{Deserialize, Serialize};

use super::{DEFAULT_HUMAN_HP, RegionState, mount_individual::HpPolicy};
use crate::entity::{Character, Riding};
use crate::{ControlLease, EntityHandle, MoveProfile, WorldError, upgraded_damage};

/// Head to utility: the fourteen explorer positions (ADR-0056).
pub const MAX_WEAR_SLOTS: usize = 14;
/// However many pieces stack, worn totals stay inside these limits (ADR-0056, Proposed).
pub const WEAR_DEFENSE_MAX: u16 = 60;
pub const WEAR_HP_MAX: u16 = 60;
pub const WEAR_SPEED_MIN_BPS: i32 = -1_500;
pub const WEAR_SPEED_MAX_BPS: i32 = 500;

/// What a worn piece adds on foot; a negative mobility is the weight's trade-off.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
pub struct WearModifiers {
    pub hp: i16,
    pub defense: i16,
    pub speed_bps: i16,
}

impl WearModifiers {
    /// Upgraded modifiers: +10% per level on each positive bonus, rounded up (the weapon and
    /// mount gear rule). Mobility never changes with upgrades.
    pub fn upgraded(self, level: u8) -> Self {
        let up = |value: i16| match u16::try_from(value) {
            Ok(positive) if positive > 0 => {
                i16::try_from(upgraded_damage(positive, level)).unwrap_or(i16::MAX)
            }
            _ => value,
        };
        Self {
            hp: up(self.hp),
            defense: up(self.defense),
            speed_bps: self.speed_bps,
        }
    }
}

/// One worn piece as persistence confirmed it, worn down by live hits.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct WornPiece {
    /// The `item_instances` id.
    pub instance: u128,
    /// The `WearSlot` ordinal it is worn in (0 head … 13 utility).
    pub slot: u8,
    /// The public visual ordinal; 0 shows nothing of its own.
    pub visual: u16,
    /// The dye from the shared table; 0 is the natural colour.
    pub dye: u8,
    /// Already upgraded.
    pub modifiers: WearModifiers,
    pub durability: u16,
    pub max_durability: u16,
    /// Repair generation, as for weapons and mount gear.
    pub maintenance: u32,
}

/// What the explorer gains on foot, inside the worn limits.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct OutfitTotals {
    pub hp: u16,
    pub defense: u16,
    pub speed_bps: i16,
}

/// The combined bonuses of the worn pieces; a broken piece gives nothing.
pub fn outfit_totals(pieces: &[WornPiece]) -> OutfitTotals {
    let (hp, defense, speed) = pieces.iter().filter(|piece| piece.durability > 0).fold(
        (0i32, 0i32, 0i32),
        |(hp, defense, speed), piece| {
            (
                hp + i32::from(piece.modifiers.hp),
                defense + i32::from(piece.modifiers.defense),
                speed + i32::from(piece.modifiers.speed_bps),
            )
        },
    );
    let limit = |value: i32, high: u16| u16::try_from(value.clamp(0, i32::from(high))).unwrap_or(0);
    OutfitTotals {
        hp: limit(hp, WEAR_HP_MAX),
        defense: limit(defense, WEAR_DEFENSE_MAX),
        speed_bps: i16::try_from(speed.clamp(WEAR_SPEED_MIN_BPS, WEAR_SPEED_MAX_BPS)).unwrap_or(0),
    }
}

/// The explorer's walking step with the outfit's mobility, to the nearest whole centimetre: the
/// same function serves the simulation, the client's prediction and the equipment screen.
pub fn walking_step(base_cm: i32, speed_bps: i16) -> i32 {
    let speed =
        i64::from(speed_bps).clamp(i64::from(WEAR_SPEED_MIN_BPS), i64::from(WEAR_SPEED_MAX_BPS));
    let scaled = (i64::from(base_cm) * (10_000 + speed) + 5_000) / 10_000;
    i32::try_from(scaled.clamp(2, 100)).unwrap_or(base_cm)
}

/// Whether the explorer's own body takes the blows: on foot, including while climbing up.
pub(super) fn on_foot(riding: Riding) -> bool {
    !matches!(riding, Riding::Mounted | Riding::Dismounting { .. })
}

impl Character {
    /// The outfit's armor and walking step, on foot only; mounted, the dinosaur's own apply.
    pub(super) fn worn_defense(&self) -> u16 {
        if on_foot(self.riding) {
            outfit_totals(&self.outfit).defense
        } else {
            0
        }
    }
}

impl RegionState {
    /// The worn pieces with their live wear, and the attire revision they were installed at.
    pub fn outfit(&self, handle: EntityHandle) -> Result<(u32, Vec<WornPiece>), WorldError> {
        let actor = self.entity(handle)?.character()?;
        Ok((actor.attire_revision, actor.outfit.clone()))
    }

    /// The public attire revision and worn pieces of an explorer, without copying them.
    pub fn attire(&self, handle: EntityHandle) -> Option<(u32, &[WornPiece])> {
        let actor = self.entity(handle).ok()?.character().ok()?;
        Some((actor.attire_revision, &actor.outfit))
    }

    /// Install the outfit persistence confirmed. Live wear of the same piece and repair
    /// generation is kept; a new maximum life never heals, it only clamps.
    pub(crate) fn set_outfit(
        &mut self,
        handle: EntityHandle,
        mut pieces: Vec<WornPiece>,
        revision: u32,
    ) -> Result<(), WorldError> {
        let mut slots = 0u16;
        for piece in &pieces {
            let bit = 1u16.checked_shl(u32::from(piece.slot)).unwrap_or(0);
            if usize::from(piece.slot) >= MAX_WEAR_SLOTS
                || slots & bit != 0
                || piece.durability > piece.max_durability
            {
                return Err(WorldError::InvalidContent);
            }
            slots |= bit;
        }
        let actor = self.entity_mut(handle)?.character_mut()?;
        for piece in &mut pieces {
            if let Some(worn) = actor
                .outfit
                .iter()
                .find(|l| l.instance == piece.instance && l.maintenance == piece.maintenance)
            {
                piece.durability = piece.durability.min(worn.durability);
            }
        }
        actor.outfit = pieces;
        actor.attire_revision = revision;
        self.refit(handle);
        Ok(())
    }

    /// Recompute the explorer's maximum life, armor and walking step from the worn pieces.
    fn refit(&mut self, handle: EntityHandle) {
        self.stash_body(handle);
        let Ok(actor) = self.entity_mut(handle).and_then(|e| e.character_mut()) else {
            return;
        };
        let totals = outfit_totals(&actor.outfit);
        actor.human.max_hp = DEFAULT_HUMAN_HP.saturating_add(totals.hp);
        actor.human.hp = actor.human.hp.min(actor.human.max_hp);
        self.refresh_mount(handle, HpPolicy::Keep);
        self.load_body(handle);
    }

    /// The explorer's own step on foot with the outfit, or `None` while another form shows.
    pub(super) fn walking_profile(&self, handle: EntityHandle) -> Option<MoveProfile> {
        let rules = self.rider.as_ref()?;
        let entity = self.entity(handle).ok()?;
        let actor = entity.character().ok()?;
        if !on_foot(actor.riding) || entity.content_key != rules.key {
            return None;
        }
        let speed = outfit_totals(&actor.outfit).speed_bps;
        MoveProfile::new(
            walking_step(rules.profile.step_cm(), speed),
            rules.profile.half_extent_cm(),
        )
    }

    /// The step the entity moves with now: on foot, the explorer's walking step with the
    /// outfit, which the owner's prediction and equipment screen show as it is.
    pub fn movement_step_cm(&self, handle: EntityHandle) -> Result<i32, WorldError> {
        Ok(self.entity(handle)?.profile.step_cm())
    }

    /// Where the outfit may change: alive, on foot, not climbing and not tagged for combat.
    pub fn outfit_access(&self, lease: ControlLease) -> bool {
        let handle = lease.entity();
        let Ok(entity) = self.entity(handle) else {
            return false;
        };
        let Ok(actor) = entity.character() else {
            return false;
        };
        actor.lease == Some(lease)
            && entity.vitals.hp > 0
            && matches!(actor.riding, Riding::OnFoot { .. } | Riding::Unmounted)
            && self.player_combat_flags(handle) & 1 == 0
    }

    /// One hit that cost the explorer health on foot wears every worn piece by one point; a
    /// piece that breaks stops giving its bonuses at once (life is clamped, never healed).
    pub(super) fn wear_outfit(&mut self, target: EntityHandle) {
        let Ok(actor) = self.entity_mut(target).and_then(|e| e.character_mut()) else {
            return;
        };
        if !on_foot(actor.riding) {
            return;
        }
        let mut broke = false;
        for piece in actor.outfit.iter_mut().filter(|p| p.durability > 0) {
            piece.durability -= 1;
            broke |= piece.durability == 0;
        }
        if broke {
            self.refit(target);
        }
    }

    /// A defeat costs every worn piece `percent` of its full durability, once.
    pub(super) fn wear_outfit_on_death(&mut self, handle: EntityHandle, percent: u16) {
        let Ok(actor) = self.entity_mut(handle).and_then(|e| e.character_mut()) else {
            return;
        };
        let mut broke = false;
        for piece in &mut actor.outfit {
            let before = piece.durability;
            piece.durability = super::life::worn(piece.durability, piece.max_durability, percent);
            broke |= before > 0 && piece.durability == 0;
        }
        if broke {
            self.refit(handle);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn piece(slot: u8, hp: i16, defense: i16, speed_bps: i16, durability: u16) -> WornPiece {
        WornPiece {
            instance: u128::from(slot) + 1,
            slot,
            visual: 1,
            dye: 0,
            modifiers: WearModifiers {
                hp,
                defense,
                speed_bps,
            },
            durability,
            max_durability: 100,
            maintenance: 0,
        }
    }

    #[test]
    fn adr0056_totals_add_once_broken_gives_nothing_and_limits_hold() {
        let outfit = [piece(1, 11, 11, -200, 50), piece(5, 6, 6, -125, 50)];
        assert_eq!(
            outfit_totals(&outfit),
            OutfitTotals {
                hp: 17,
                defense: 17,
                speed_bps: -325
            }
        );
        let broken = [piece(1, 11, 11, -200, 0), piece(5, 6, 6, -125, 50)];
        assert_eq!(
            outfit_totals(&broken).defense,
            6,
            "a broken piece gives nothing"
        );
        let wild = [
            piece(0, i16::MAX, i16::MAX, i16::MIN, 1),
            piece(1, i16::MAX, i16::MAX, i16::MIN, 1),
        ];
        assert_eq!(
            outfit_totals(&wild),
            OutfitTotals {
                hp: WEAR_HP_MAX,
                defense: WEAR_DEFENSE_MAX,
                speed_bps: -1_500
            }
        );
        // Upgrades raise positive bonuses only, never mobility.
        let up = WearModifiers {
            hp: 11,
            defense: 11,
            speed_bps: -200,
        }
        .upgraded(3);
        assert_eq!((up.hp, up.defense, up.speed_bps), (15, 15, -200));
    }

    #[test]
    fn adr0056_walking_step_rounds_to_whole_centimetres() {
        assert_eq!(walking_step(11, 0), 11);
        assert_eq!(
            walking_step(11, -175),
            11,
            "a medium set rounds back to 11 cm"
        );
        assert_eq!(walking_step(11, -550), 10, "a heavy set costs a centimetre");
        assert_eq!(
            walking_step(11, i16::MIN),
            9,
            "never below the mobility limit"
        );
        assert_eq!(walking_step(11, 500), 12);
    }
}
