//! ADR-0056 wire 1.21: the explorer's equipment as the owner sees it (every worn piece and
//! every wearable in the bag with its slot, level, wear, bonuses, dye and provenance; the
//! totals and the walking step they give), the bounded requests that change it, and the
//! public attire of one entity, sent outside snapshots. Names, classes, sets and visuals are
//! read by item id from the shared gameplay catalog on both sides.
use crate::{
    WireError,
    armory::MAX_MAKER_NAME,
    codec::{Reader, Writer, require_nonzero},
    workshop::key,
};
use serde::{Deserialize, Serialize};

pub const MAX_WEAR_SLOTS: usize = 14;
/// Most wearables listed from the bag: every slot of the largest bag (ADR-0056).
pub const MAX_WEAR_CARDS: usize = 72;
/// The shared dye table's last ordinal (0 is the natural colour).
pub const MAX_DYE: u8 = 63;
/// `WearCard::place`.
pub const WEAR_IN_BAG: u8 = 0;
pub const WEAR_WORN: u8 = 1;
/// Most bag slots the worn pieces add together: the bag ceiling over its 60 base slots.
pub const MAX_WEAR_BAG: u8 = 12;

/// What a piece adds on foot (already upgraded), and the bag slots it adds while worn.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
pub struct WearMods {
    pub hp: i16,
    pub defense: i16,
    pub speed_bps: i16,
    pub bag: u8,
}

/// One owned wearable. `origin` as for weapon cards.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct WearCard {
    pub instance: [u8; 16],
    pub item_id: String,
    /// The slot it is worn in; in the bag, the first slot its kind fits.
    pub slot: u8,
    pub place: u8,
    pub upgrade: u8,
    pub durability: u16,
    pub max_durability: u16,
    pub repairs: u32,
    pub mods: WearMods,
    /// The dye it shows when worn (0 natural).
    pub dye: u8,
    pub bound: bool,
    pub origin: u8,
    pub maker: String,
    pub made_unix: u64,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub enum OutfitAction {
    Inspect,
    /// Wear a piece from the bag in `slot`; whatever its slots overlap returns to the bag.
    Wear {
        item: [u8; 16],
        slot: u8,
    },
    /// Return the piece worn in `slot` to the bag.
    Remove {
        slot: u8,
    },
    /// Show the piece worn in `slot` in dye `dye` (0 natural).
    Dye {
        slot: u8,
        dye: u8,
    },
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub enum OutfitResult {
    Ready,
    Applied,
    /// The revision is not the next one: refresh first.
    Stale,
    /// The revision was used by a different request.
    Conflict,
    /// The piece is not the owner's wearable in the bag, or nothing is worn there.
    NotOwned,
    /// The piece does not fit that slot.
    Incompatible,
    /// No bag slot for what comes off.
    InventoryFull,
    /// The backpack's extra slots still hold items.
    BagInUse,
    /// The piece is reserved for a trade.
    Reserved,
    /// The piece takes no dye, or the dye is unknown.
    NotDyeable,
    /// Mounted, climbing, defeated, in combat or mid-transfer.
    Unavailable,
}

/// The explorer's equipment screen.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct OutfitView {
    pub epoch: u64,
    /// The revision the next wear, removal or dye must name.
    pub revision: u64,
    pub result: OutfitResult,
    pub worn: Vec<WearCard>,
    /// Wearables in the bag, the only place a piece is worn from.
    pub bag: Vec<WearCard>,
    /// The worn totals inside the limits; `bag` is the extra slots they add.
    pub totals: WearMods,
    /// The explorer's life and walking step before and with the outfit.
    pub base_hp: u16,
    pub base_step_cm: u8,
    pub step_cm: u8,
    pub capacity: u16,
}

/// One visible worn piece in a public attire notice. `pattern` is reserved (0).
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct AttirePiece {
    pub slot: u8,
    pub visual: u16,
    pub dye: u8,
    pub pattern: u8,
}

/// What one explorer in view wears, at a revision; never part of a snapshot.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AttireNotice {
    pub entity_id: u64,
    pub entity_generation: u64,
    /// Starts at 1 and grows whenever a piece is worn, removed or dyed.
    pub revision: u32,
    pub pieces: Vec<AttirePiece>,
}

impl OutfitAction {
    pub(crate) fn validate(self, revision: u64) -> Result<(), WireError> {
        let slot_ok = |slot: u8| usize::from(slot) < MAX_WEAR_SLOTS;
        let valid = match self {
            Self::Inspect => true,
            Self::Wear { slot, .. } | Self::Remove { slot } => slot_ok(slot) && revision > 0,
            Self::Dye { slot, dye } => slot_ok(slot) && dye <= MAX_DYE && revision > 0,
        };
        (valid && revision <= i64::MAX as u64)
            .then_some(())
            .ok_or(WireError::InvalidEconomy)
    }
}

pub(crate) fn card_ok(c: &WearCard) -> bool {
    key(&c.item_id)
        && usize::from(c.slot) < MAX_WEAR_SLOTS
        && c.place <= WEAR_WORN
        && c.upgrade <= 15
        && c.max_durability > 0
        && c.durability <= c.max_durability
        && c.dye <= MAX_DYE
        && c.mods.bag <= MAX_WEAR_BAG
        && c.origin <= 5
        && c.maker.len() <= MAX_MAKER_NAME
        && (c.origin == 3) == !c.maker.is_empty()
}

fn cards_ok(cards: &[WearCard], limit: usize) -> bool {
    cards.len() <= limit
        && cards.iter().all(card_ok)
        && cards
            .iter()
            .enumerate()
            .all(|(i, c)| cards[..i].iter().all(|o| o.instance != c.instance))
}

pub(crate) fn mods(w: &mut Writer, m: WearMods) -> Result<(), WireError> {
    w.append(&(m.hp, m.defense, m.speed_bps, m.bag))
}

pub(crate) fn read_mods(r: &mut Reader<'_>) -> Result<WearMods, WireError> {
    let (hp, defense, speed_bps, bag) = r.take()?;
    Ok(WearMods {
        hp,
        defense,
        speed_bps,
        bag,
    })
}

pub(crate) fn card(w: &mut Writer, c: &WearCard) -> Result<(), WireError> {
    w.append(&c.instance)?;
    w.append(&(c.slot, c.place, c.upgrade, c.dye))?;
    w.append(&(c.durability, c.max_durability, c.repairs))?;
    mods(w, c.mods)?;
    w.append(&(c.bound, c.origin, c.made_unix))?;
    w.append(&c.item_id)?;
    w.append(&c.maker)
}

pub(crate) fn read_card(r: &mut Reader<'_>) -> Result<WearCard, WireError> {
    let instance = r.take()?;
    let (slot, place, upgrade, dye) = r.take()?;
    let (durability, max_durability, repairs) = r.take()?;
    let mods = read_mods(r)?;
    let (bound, origin, made_unix) = r.take()?;
    Ok(WearCard {
        instance,
        slot,
        place,
        upgrade,
        dye,
        durability,
        max_durability,
        repairs,
        mods,
        bound,
        origin,
        made_unix,
        item_id: r.take()?,
        maker: r.take()?,
    })
}

fn cards(w: &mut Writer, list: &[WearCard]) -> Result<(), WireError> {
    w.append(&(list.len() as u8))?;
    list.iter().try_for_each(|c| card(w, c))
}

fn read_cards(r: &mut Reader<'_>, limit: usize) -> Result<Vec<WearCard>, WireError> {
    let count = usize::from(r.take::<u8>()?);
    if count > limit {
        return Err(WireError::InvalidCount);
    }
    (0..count).map(|_| read_card(r)).collect()
}

impl OutfitView {
    pub(crate) fn validate(&self) -> Result<(), WireError> {
        let mut slots = 0u16;
        let worn = self.worn.iter().all(|c| {
            let bit = 1u16 << c.slot.min(15);
            let fresh = slots & bit == 0;
            slots |= bit;
            c.place == WEAR_WORN && fresh
        });
        let valid = self.epoch > 0
            && self.revision > 0
            && self.revision <= i64::MAX as u64
            && cards_ok(&self.worn, MAX_WEAR_SLOTS)
            && worn
            && cards_ok(&self.bag, MAX_WEAR_CARDS)
            && self.bag.iter().all(|c| c.place == WEAR_IN_BAG)
            && self.totals.bag <= MAX_WEAR_BAG
            && self.base_hp > 0
            && (2..=100).contains(&self.base_step_cm)
            && (2..=100).contains(&self.step_cm)
            && (1..=crate::MAX_BAG_SLOTS).contains(&self.capacity);
        valid.then_some(()).ok_or(WireError::InvalidEconomy)
    }

    pub(crate) fn encode(&self, w: &mut Writer) -> Result<(), WireError> {
        w.append(&(self.epoch, self.revision, self.result))?;
        mods(w, self.totals)?;
        w.append(&(self.base_hp, self.base_step_cm, self.step_cm, self.capacity))?;
        cards(w, &self.worn)?;
        cards(w, &self.bag)
    }

    pub(crate) fn decode(r: &mut Reader<'_>) -> Result<Self, WireError> {
        let (epoch, revision, result) = r.take()?;
        let totals = read_mods(r)?;
        let (base_hp, base_step_cm, step_cm, capacity) = r.take()?;
        Ok(Self {
            epoch,
            revision,
            result,
            totals,
            base_hp,
            base_step_cm,
            step_cm,
            capacity,
            worn: read_cards(r, MAX_WEAR_SLOTS)?,
            bag: read_cards(r, MAX_WEAR_CARDS)?,
        })
    }
}

impl AttireNotice {
    pub(crate) fn validate(&self) -> Result<(), WireError> {
        require_nonzero(&[self.entity_id, self.entity_generation])?;
        let mut slots = 0u16;
        let pieces = self.pieces.len() <= MAX_WEAR_SLOTS
            && self.pieces.iter().all(|p| {
                let bit = 1u16 << p.slot.min(15);
                let fresh = slots & bit == 0;
                slots |= bit;
                usize::from(p.slot) < MAX_WEAR_SLOTS
                    && fresh
                    && p.visual > 0
                    && p.dye <= MAX_DYE
                    && p.pattern == 0
            });
        (self.revision > 0 && pieces)
            .then_some(())
            .ok_or(WireError::InvalidAppearance)
    }

    pub(crate) fn encode(&self, w: &mut Writer) -> Result<(), WireError> {
        w.append(&(self.entity_id, self.entity_generation, self.revision))?;
        w.append(&(self.pieces.len() as u8))?;
        self.pieces.iter().try_for_each(|p| w.append(p))
    }

    pub(crate) fn decode(r: &mut Reader<'_>) -> Result<Self, WireError> {
        let (entity_id, entity_generation, revision) = r.take()?;
        let count = usize::from(r.take::<u8>()?);
        if count > MAX_WEAR_SLOTS {
            return Err(WireError::InvalidCount);
        }
        Ok(Self {
            entity_id,
            entity_generation,
            revision,
            pieces: (0..count).map(|_| r.take()).collect::<Result<_, _>>()?,
        })
    }
}
