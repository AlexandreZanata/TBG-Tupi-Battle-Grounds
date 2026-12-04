//! ECO05 wire 1.18: mount gear as the owner sees it. A gear card names one owned saddle or
//! armor piece with its slot, level, wear, modifiers and provenance; the stable's view lists
//! every owned dinosaur's loadout and the pieces in the bag, and requests install or remove
//! one piece at the view's revision. Other players only see the visual bits of a row.
use crate::{
    WireError,
    armory::MAX_MAKER_NAME,
    codec::{Reader, Writer},
    stable::MAX_STABLE_ROWS,
    workshop::key,
};
use serde::{Deserialize, Serialize};

pub const MAX_GEAR_SLOTS: usize = 5;
/// Most gear pieces listed from the bag; with every dinosaur's five slots full the largest
/// stable view still fits one server frame. ponytail: a bag holding more gear lists the
/// first 16 by bag slot; page the list if players hoard gear.
pub const MAX_GEAR_CARDS: usize = 16;
/// `GearCard::place`.
pub const GEAR_IN_BAG: u8 = 0;
pub const GEAR_IN_VAULT: u8 = 1;
pub const GEAR_INSTALLED: u8 = 2;
/// Row flags: bits 0–1 PvP state, bits 2–4 the saddle visual, bits 5–7 the body armor visual.
pub const PVP_FLAG_MASK: u8 = 0b11;
pub const GEAR_SADDLE_SHIFT: u8 = 2;
pub const GEAR_ARMOR_SHIFT: u8 = 5;

/// What a piece adds once over the genetic stats (already upgraded).
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
pub struct GearMods {
    pub hp: i16,
    pub damage: i16,
    pub defense: i16,
    pub speed_bps: i16,
}

/// One owned saddle or armor piece. `origin` as for weapon cards.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct GearCard {
    pub instance: [u8; 16],
    pub item_id: String,
    /// 0 saddle, 1 head, 2 body, 3 legs, 4 accessory.
    pub slot: u8,
    pub visual: u8,
    pub place: u8,
    /// The dinosaur it is installed on, else 0.
    pub mount: u64,
    pub upgrade: u8,
    pub durability: u16,
    pub max_durability: u16,
    pub repairs: u32,
    pub mods: GearMods,
    pub bound: bool,
    pub origin: u8,
    pub maker: String,
    pub made_unix: u64,
    /// Which of the stable view's dinosaurs (bit = position in `mounts`) it fits; 0 at the
    /// mount artisan, whose recipes name the coats instead.
    pub fits: u32,
}

/// The stats a dinosaur's genes, level and Evolution give before any gear.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct NaturalStats {
    pub max_hp: u16,
    pub damage: u16,
    pub defense: u16,
    pub step_cm: u8,
}

/// One owned dinosaur and what it wears.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct MountLoadout {
    pub instance: u64,
    pub mount_ref: u16,
    pub natural: NaturalStats,
    pub pieces: Vec<GearCard>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub enum GearAction {
    Inspect,
    /// Install a piece from the bag on one of the owner's dinosaurs.
    Equip {
        mount: u64,
        item: [u8; 16],
    },
    /// Return the piece in `slot` of a dinosaur to the bag.
    Unequip {
        mount: u64,
        slot: u8,
    },
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub enum GearResult {
    Ready,
    Applied,
    /// The revision is not the next one: refresh first.
    Stale,
    /// The revision was used by a different request.
    Conflict,
    /// The dinosaur or the piece is not the owner's, or the piece is not in the bag.
    NotOwned,
    /// The piece does not fit this dinosaur's anatomy.
    Incompatible,
    /// No bag slot for the piece coming off.
    InventoryFull,
    /// The ridden dinosaur's gear changes only on foot.
    Riding,
    /// Away from the stable, in combat, mid-transfer or mounting.
    Unavailable,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct GearView {
    pub epoch: u64,
    /// The revision the next equip or unequip must name.
    pub revision: u64,
    pub result: GearResult,
    pub mounts: Vec<MountLoadout>,
    /// Gear in the bag, the only place it can be installed from.
    pub bag: Vec<GearCard>,
}

impl GearAction {
    pub(crate) fn validate(self, revision: u64) -> Result<(), WireError> {
        let valid = match self {
            Self::Inspect => true,
            Self::Equip { mount, .. } => mount > 0 && revision > 0,
            Self::Unequip { mount, slot } => {
                mount > 0 && usize::from(slot) < MAX_GEAR_SLOTS && revision > 0
            }
        };
        (valid && revision <= i64::MAX as u64)
            .then_some(())
            .ok_or(WireError::InvalidEconomy)
    }
}

pub(crate) fn card_ok(c: &GearCard) -> bool {
    key(&c.item_id)
        && usize::from(c.slot) < MAX_GEAR_SLOTS
        && c.visual <= 7
        && c.place <= GEAR_INSTALLED
        && (c.place == GEAR_INSTALLED) == (c.mount > 0)
        && c.upgrade <= 15
        && c.max_durability > 0
        && c.durability <= c.max_durability
        && c.origin <= 5
        && c.maker.len() <= MAX_MAKER_NAME
        && (c.origin == 3) == !c.maker.is_empty()
}

pub(crate) fn cards_ok(cards: &[GearCard]) -> bool {
    cards.len() <= MAX_GEAR_CARDS
        && cards.iter().all(card_ok)
        && cards
            .iter()
            .enumerate()
            .all(|(i, c)| cards[..i].iter().all(|o| o.instance != c.instance))
}

pub(crate) fn mods(w: &mut Writer, m: GearMods) -> Result<(), WireError> {
    w.append(&(m.hp, m.damage, m.defense, m.speed_bps))
}

pub(crate) fn read_mods(r: &mut Reader<'_>) -> Result<GearMods, WireError> {
    let (hp, damage, defense, speed_bps) = r.take()?;
    Ok(GearMods {
        hp,
        damage,
        defense,
        speed_bps,
    })
}

pub(crate) fn card(w: &mut Writer, c: &GearCard) -> Result<(), WireError> {
    w.append(&c.instance)?;
    w.append(&(c.slot, c.visual, c.place, c.mount, c.upgrade))?;
    w.append(&(c.durability, c.max_durability, c.repairs, c.fits))?;
    mods(w, c.mods)?;
    w.append(&(c.bound, c.origin, c.made_unix))?;
    w.append(&c.item_id)?;
    w.append(&c.maker)
}

pub(crate) fn read_card(r: &mut Reader<'_>) -> Result<GearCard, WireError> {
    let instance = r.take()?;
    let (slot, visual, place, mount, upgrade) = r.take()?;
    let (durability, max_durability, repairs, fits) = r.take()?;
    let mods = read_mods(r)?;
    let (bound, origin, made_unix) = r.take()?;
    Ok(GearCard {
        instance,
        slot,
        visual,
        place,
        mount,
        upgrade,
        durability,
        max_durability,
        repairs,
        fits,
        mods,
        bound,
        origin,
        made_unix,
        item_id: r.take()?,
        maker: r.take()?,
    })
}

pub(crate) fn cards(w: &mut Writer, list: &[GearCard]) -> Result<(), WireError> {
    w.append(&(list.len() as u8))?;
    list.iter().try_for_each(|c| card(w, c))
}

pub(crate) fn read_cards(r: &mut Reader<'_>, limit: usize) -> Result<Vec<GearCard>, WireError> {
    let count = usize::from(r.take::<u8>()?);
    if count > limit {
        return Err(WireError::InvalidCount);
    }
    (0..count).map(|_| read_card(r)).collect()
}

impl GearView {
    pub(crate) fn validate(&self) -> Result<(), WireError> {
        let loadouts = self.mounts.len() <= MAX_STABLE_ROWS
            && self.mounts.iter().all(|m| {
                m.instance > 0
                    && m.mount_ref > 0
                    && m.pieces.len() <= MAX_GEAR_SLOTS
                    && m.pieces
                        .iter()
                        .all(|p| p.place == GEAR_INSTALLED && p.mount == m.instance)
                    && cards_ok(&m.pieces)
            });
        let valid = self.epoch > 0
            && self.revision > 0
            && self.revision <= i64::MAX as u64
            && loadouts
            && cards_ok(&self.bag)
            && self.bag.iter().all(|c| c.place == GEAR_IN_BAG);
        valid.then_some(()).ok_or(WireError::InvalidEconomy)
    }

    pub(crate) fn encode(&self, w: &mut Writer) -> Result<(), WireError> {
        w.append(&(self.epoch, self.revision, self.result))?;
        w.append(&(self.mounts.len() as u8))?;
        for m in &self.mounts {
            let n = m.natural;
            w.append(&(
                m.instance,
                m.mount_ref,
                n.max_hp,
                n.damage,
                n.defense,
                n.step_cm,
            ))?;
            cards(w, &m.pieces)?;
        }
        cards(w, &self.bag)
    }

    pub(crate) fn decode(r: &mut Reader<'_>) -> Result<Self, WireError> {
        let (epoch, revision, result) = r.take()?;
        let count = usize::from(r.take::<u8>()?);
        if count > MAX_STABLE_ROWS {
            return Err(WireError::InvalidCount);
        }
        let mut mounts = Vec::with_capacity(count);
        for _ in 0..count {
            let (instance, mount_ref, max_hp, damage, defense, step_cm) = r.take()?;
            mounts.push(MountLoadout {
                instance,
                mount_ref,
                natural: NaturalStats {
                    max_hp,
                    damage,
                    defense,
                    step_cm,
                },
                pieces: read_cards(r, MAX_GEAR_SLOTS)?,
            });
        }
        Ok(Self {
            epoch,
            revision,
            result,
            mounts,
            bag: read_cards(r, MAX_GEAR_CARDS)?,
        })
    }
}
