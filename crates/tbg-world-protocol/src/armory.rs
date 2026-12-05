//! ECO04 wire 1.17: individual weapons as the recipient sees them. A card names one owned
//! instance with its effective profile, durability and server-recorded provenance; the
//! armoury quotes upgrades and repairs per card; the arsenal frame carries the belt live.
use crate::{
    WireError,
    codec::{Reader, Writer},
    workshop::{CraftGood, MAX_WORKSHOP_INPUTS, goods, goods_ok, key, read_goods},
};

/// Most weapons carried on the belt (the Hunter's Bag limit).
pub const MAX_ARMED_WEAPONS: usize = 2;
/// The armed position of an explorer holding no weapon: the dinosaur's claw (1.22, ADR-0049).
pub const UNARMED_SLOT: u8 = u8::MAX;
/// Most weapon cards in one bank or workshop view.
/// ponytail: a bank view details the first 16 weapons by slot so the largest view still fits one
/// frame; more stored weapons show as plain slots. Page the cards if hoards grow.
pub const MAX_WEAPON_CARDS: usize = 16;
pub const MAX_MAKER_NAME: usize = 32;
/// `WeaponCard::place`.
pub const WEAPON_IN_BAG: u8 = 0;
pub const WEAPON_IN_VAULT: u8 = 1;

/// The effective profile the server fires with.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct WeaponStats {
    pub damage: u16,
    pub range_cm: u32,
    pub cooldown_ticks: u16,
    pub reload_ticks: u16,
}

/// One owned weapon instance. `origin`: 0 unknown, 1 legacy grant, 2 starter, 3 crafted,
/// 4 loot, 5 reward.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct WeaponCard {
    pub instance: [u8; 16],
    /// The catalog model: visuals, animation and name.
    pub weapon_id: u8,
    pub item_id: String,
    pub place: u8,
    pub slot: u16,
    pub upgrade: u8,
    pub durability: u16,
    pub max_durability: u16,
    /// How many times the weapon was repaired; wear is measured against this generation.
    pub repairs: u32,
    pub stats: WeaponStats,
    pub bound: bool,
    pub origin: u8,
    /// The crafter's name as the server signed the weapon; empty unless crafted.
    pub maker: String,
    pub made_unix: u64,
}

/// What one upgrade or repair takes and gives: the damage after an upgrade, the durability
/// after a repair.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ServiceQuote {
    pub inputs: Vec<CraftGood>,
    pub cost: u32,
    pub result: u16,
}

/// A carried weapon at the armoury with what each service would do now; `None` when the
/// weapon is at its upgrade limit or at full durability.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct WeaponOffer {
    pub weapon: WeaponCard,
    pub upgrade: Option<ServiceQuote>,
    pub repair: Option<ServiceQuote>,
}

/// The recipient's belt with live durability, pushed whenever it changes.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct ArsenalView {
    /// The armed belt position, or `UNARMED_SLOT` while the explorer holds no weapon.
    pub armed: u8,
    pub weapons: Vec<WeaponCard>,
}

pub(crate) fn card_ok(c: &WeaponCard) -> bool {
    key(&c.item_id)
        && usize::from(c.weapon_id) <= usize::from(crate::MAX_WEAPON_ID)
        && c.place <= WEAPON_IN_VAULT
        && c.upgrade <= 15
        && c.max_durability > 0
        && c.durability <= c.max_durability
        && c.stats.damage > 0
        && c.origin <= 5
        && c.maker.len() <= MAX_MAKER_NAME
        && (c.origin == 3) == !c.maker.is_empty()
}

pub(crate) fn cards_ok(cards: &[WeaponCard]) -> bool {
    cards.len() <= MAX_WEAPON_CARDS
        && cards.iter().all(card_ok)
        && cards
            .iter()
            .enumerate()
            .all(|(i, c)| cards[..i].iter().all(|o| o.instance != c.instance))
}

pub(crate) fn quote_ok(q: &ServiceQuote) -> bool {
    goods_ok(&q.inputs, true) && q.cost <= 1_000_000
}

pub(crate) fn offers_ok(offers: &[WeaponOffer]) -> bool {
    offers.len() <= MAX_ARMED_WEAPONS
        && offers.iter().all(|o| {
            card_ok(&o.weapon)
                && o.upgrade.as_ref().is_none_or(quote_ok)
                && o.repair.as_ref().is_none_or(quote_ok)
        })
}

pub(crate) fn card(w: &mut Writer, c: &WeaponCard) -> Result<(), WireError> {
    w.append(&c.instance)?;
    w.append(&(
        c.weapon_id,
        c.place,
        c.slot,
        c.upgrade,
        c.durability,
        c.max_durability,
        c.stats.damage,
        c.stats.range_cm,
        c.stats.cooldown_ticks,
        c.stats.reload_ticks,
    ))?;
    w.append(&(c.bound, c.origin, c.made_unix, c.repairs))?;
    w.append(&c.item_id)?;
    w.append(&c.maker)
}

pub(crate) fn read_card(r: &mut Reader<'_>) -> Result<WeaponCard, WireError> {
    let instance = r.take()?;
    let (weapon_id, place, slot, upgrade, durability, max_durability, damage, range_cm) =
        r.take()?;
    let (cooldown_ticks, reload_ticks) = r.take()?;
    let (bound, origin, made_unix, repairs) = r.take()?;
    Ok(WeaponCard {
        instance,
        weapon_id,
        place,
        slot,
        upgrade,
        durability,
        max_durability,
        repairs,
        stats: WeaponStats {
            damage,
            range_cm,
            cooldown_ticks,
            reload_ticks,
        },
        bound,
        origin,
        made_unix,
        item_id: r.take()?,
        maker: r.take()?,
    })
}

pub(crate) fn cards(w: &mut Writer, list: &[WeaponCard]) -> Result<(), WireError> {
    w.append(&(list.len() as u8))?;
    list.iter().try_for_each(|c| card(w, c))
}

pub(crate) fn read_cards(r: &mut Reader<'_>, limit: usize) -> Result<Vec<WeaponCard>, WireError> {
    let count = usize::from(r.take::<u8>()?);
    if count > limit {
        return Err(WireError::InvalidCount);
    }
    (0..count).map(|_| read_card(r)).collect()
}

pub(crate) fn quote(w: &mut Writer, q: Option<&ServiceQuote>) -> Result<(), WireError> {
    w.append(&u8::from(q.is_some()))?;
    if let Some(q) = q {
        w.append(&(q.cost, q.result))?;
        goods(w, &q.inputs)?;
    }
    Ok(())
}

pub(crate) fn read_quote(r: &mut Reader<'_>) -> Result<Option<ServiceQuote>, WireError> {
    match r.take::<u8>()? {
        0 => Ok(None),
        1 => {
            let (cost, result) = r.take()?;
            Ok(Some(ServiceQuote {
                cost,
                result,
                inputs: read_goods(r, MAX_WORKSHOP_INPUTS)?,
            }))
        }
        _ => Err(WireError::InvalidCount),
    }
}

pub(crate) fn offers(w: &mut Writer, list: &[WeaponOffer]) -> Result<(), WireError> {
    w.append(&(list.len() as u8))?;
    for o in list {
        card(w, &o.weapon)?;
        quote(w, o.upgrade.as_ref())?;
        quote(w, o.repair.as_ref())?;
    }
    Ok(())
}

pub(crate) fn read_offers(r: &mut Reader<'_>) -> Result<Vec<WeaponOffer>, WireError> {
    let count = usize::from(r.take::<u8>()?);
    if count > MAX_ARMED_WEAPONS {
        return Err(WireError::InvalidCount);
    }
    (0..count)
        .map(|_| {
            Ok(WeaponOffer {
                weapon: read_card(r)?,
                upgrade: read_quote(r)?,
                repair: read_quote(r)?,
            })
        })
        .collect()
}

impl ArsenalView {
    pub(crate) fn validate(&self) -> Result<(), WireError> {
        let valid = self.weapons.len() <= MAX_ARMED_WEAPONS
            && cards_ok(&self.weapons)
            && self.weapons.iter().all(|c| c.place == WEAPON_IN_BAG)
            && (self.weapons.is_empty()
                || self.armed == UNARMED_SLOT
                || usize::from(self.armed) < self.weapons.len());
        valid.then_some(()).ok_or(WireError::InvalidEconomy)
    }

    pub(crate) fn encode(&self, w: &mut Writer) -> Result<(), WireError> {
        w.append(&self.armed)?;
        cards(w, &self.weapons)
    }

    pub(crate) fn decode(r: &mut Reader<'_>) -> Result<Self, WireError> {
        Ok(Self {
            armed: r.take()?,
            weapons: read_cards(r, MAX_ARMED_WEAPONS)?,
        })
    }
}
