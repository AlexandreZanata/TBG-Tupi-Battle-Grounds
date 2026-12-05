//! ADR-0052 wire 1.24: the public ranch stock board every visitor of the capital receives,
//! the bounded purchase request at the ranch counter, and the buyer's private result.
use crate::{
    BarterGood, WireError,
    codec::{Reader, Writer},
};
use serde::{Deserialize, Serialize};

pub const MAX_RANCH_OFFERS: usize = 24;
pub const MAX_RANCH_FAMILIES: usize = 8;
pub const MAX_RANCH_BUNDLE: usize = 6;
pub const RANCH_RARITIES: u8 = 5;

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub enum RanchPayment {
    Coins,
    Materials,
    Mixed,
}

/// A request at the ranch counter the player stands at. The server resolves the ranch.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub enum RanchAction {
    /// The private view: balance, owned materials, roster room and the next revision.
    Inspect,
    /// Buy listed individual `instance` at the quoted `price`, paying with `payment`.
    Buy {
        instance: u64,
        price: u32,
        payment: RanchPayment,
    },
}

impl RanchAction {
    pub(crate) fn validate(self, revision: u64) -> Result<(), WireError> {
        let valid = match self {
            Self::Inspect => true,
            Self::Buy {
                instance, price, ..
            } => revision > 0 && instance > 0 && instance <= i64::MAX as u64 && price > 0,
        };
        (valid && revision <= i64::MAX as u64)
            .then_some(())
            .ok_or(WireError::InvalidEconomy)
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub enum RanchResult {
    Ready,
    Applied,
    /// The operation revision is not the next one: refresh before buying again.
    Stale,
    /// The price changed since the quote; the board carries the current one.
    OfferChanged,
    /// Another explorer bought the individual first, or it is no longer listed.
    Sold,
    InsufficientFunds,
    MissingItems,
    /// The buyer already owns as many dinosaurs as the ranch allows.
    RosterFull,
    /// The revision was already used by a different request.
    Conflict,
    Unavailable,
}

/// One listed individual, identical for every visitor.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RanchOffer {
    /// The permanent MountInstanceId and public registry number.
    pub instance: u64,
    /// Index into the board's families.
    pub family: u8,
    pub coat: String,
    /// The exhibit slot it stands in; empty while it waits in the paddock.
    pub slot: String,
    pub level: u16,
    /// Vitality, strength, resistance, agility.
    pub genes: [u8; 4],
    pub quality_bps: u16,
    pub rarity: u8,
    pub max_hp: u16,
    pub damage: u16,
    pub defense: u16,
    pub step_cm: u16,
    pub price: u32,
    /// Bundle units the materials payment takes.
    pub units: u16,
    /// Bundle units and coins the mixed payment takes.
    pub mixed_units: u16,
    pub mixed_coins: u32,
    pub listed_unix: u64,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RanchFamily {
    pub key: String,
    pub base_price: u32,
    /// False for a family priced but not stocked (no mount support yet).
    pub open: bool,
    pub capacity: u8,
    /// Seconds until the next restock; zero while full or closed.
    pub restock_in_s: u32,
    pub saddle_included: bool,
}

/// The public stock: sent on joining the capital and whenever its revision changes.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RanchBoard {
    pub revision: u64,
    pub ranch: String,
    /// One payment unit of feed and bedding.
    pub bundle: Vec<BarterGood>,
    pub unit_value: u32,
    pub families: Vec<RanchFamily>,
    pub offers: Vec<RanchOffer>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RanchReceipt {
    pub revision: u64,
    pub instance: u64,
    pub coat: String,
    pub payment: RanchPayment,
    pub price: u32,
    pub coins: u32,
    pub units: u16,
    pub unix_seconds: u64,
}

/// The buyer's private result.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RanchView {
    pub epoch: u64,
    /// The revision the next purchase must name.
    pub revision: u64,
    pub result: RanchResult,
    pub wallet: u64,
    pub wallet_revision: u64,
    /// Unreserved units of each bundle item in the bag, in bundle order.
    pub owned: Vec<u16>,
    pub roster: u8,
    pub roster_capacity: u8,
    /// The receipt this request created or replayed.
    pub receipt: Option<RanchReceipt>,
}

fn key(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 63
        && id
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || matches!(b, b'_' | b'-'))
}

fn offer_ok(o: &RanchOffer, families: usize) -> bool {
    o.instance > 0
        && o.instance <= i64::MAX as u64
        && usize::from(o.family) < families
        && key(&o.coat)
        && (o.slot.is_empty() || key(&o.slot))
        && o.level > 0
        && o.genes.iter().all(|g| *g <= 100)
        && o.quality_bps <= 10_000
        && o.rarity < RANCH_RARITIES
        && o.price > 0
        && o.units > 0
        && o.mixed_units <= o.units
}

impl RanchBoard {
    pub(crate) fn validate(&self) -> Result<(), WireError> {
        if self.offers.len() > MAX_RANCH_OFFERS
            || self.families.len() > MAX_RANCH_FAMILIES
            || self.bundle.len() > MAX_RANCH_BUNDLE
        {
            return Err(WireError::InvalidCount);
        }
        let valid = self.revision > 0
            && self.revision <= i64::MAX as u64
            && key(&self.ranch)
            && self.unit_value > 0
            && !self.bundle.is_empty()
            && self
                .bundle
                .iter()
                .all(|g| g.quantity > 0 && key(&g.item_id))
            && self
                .families
                .iter()
                .all(|f| key(&f.key) && f.base_price > 0)
            && self.offers.iter().all(|o| offer_ok(o, self.families.len()))
            && self
                .offers
                .windows(2)
                .all(|pair| pair[0].instance < pair[1].instance);
        valid.then_some(()).ok_or(WireError::InvalidEconomy)
    }

    pub(crate) fn encode(&self, w: &mut Writer) -> Result<(), WireError> {
        w.append(&(self.revision, self.unit_value))?;
        w.append(&self.ranch)?;
        w.append(&(self.bundle.len() as u8))?;
        for g in &self.bundle {
            w.append(&g.quantity)?;
            w.append(&g.item_id)?;
        }
        w.append(&(self.families.len() as u8))?;
        for f in &self.families {
            w.append(&(
                f.base_price,
                f.open,
                f.capacity,
                f.restock_in_s,
                f.saddle_included,
            ))?;
            w.append(&f.key)?;
        }
        w.append(&(self.offers.len() as u8))?;
        for o in &self.offers {
            w.append(&(
                o.instance,
                o.family,
                o.level,
                o.genes,
                o.quality_bps,
                o.rarity,
                (o.max_hp, o.damage, o.defense, o.step_cm),
                o.price,
                o.units,
                o.mixed_units,
                o.mixed_coins,
                o.listed_unix,
            ))?;
            w.append(&o.coat)?;
            w.append(&o.slot)?;
        }
        Ok(())
    }

    pub(crate) fn decode(r: &mut Reader<'_>) -> Result<Self, WireError> {
        let (revision, unit_value) = r.take()?;
        let ranch = r.take()?;
        let count = usize::from(r.take::<u8>()?);
        if count > MAX_RANCH_BUNDLE {
            return Err(WireError::InvalidCount);
        }
        let mut bundle = Vec::with_capacity(count);
        for _ in 0..count {
            let quantity = r.take()?;
            bundle.push(BarterGood {
                quantity,
                item_id: r.take()?,
            });
        }
        let count = usize::from(r.take::<u8>()?);
        if count > MAX_RANCH_FAMILIES {
            return Err(WireError::InvalidCount);
        }
        let mut families = Vec::with_capacity(count);
        for _ in 0..count {
            let (base_price, open, capacity, restock_in_s, saddle_included) = r.take()?;
            families.push(RanchFamily {
                key: r.take()?,
                base_price,
                open,
                capacity,
                restock_in_s,
                saddle_included,
            });
        }
        let count = usize::from(r.take::<u8>()?);
        if count > MAX_RANCH_OFFERS {
            return Err(WireError::InvalidCount);
        }
        let mut offers = Vec::with_capacity(count);
        for _ in 0..count {
            offers.push(read_offer(r)?);
        }
        Ok(Self {
            revision,
            ranch,
            bundle,
            unit_value,
            families,
            offers,
        })
    }
}

fn read_offer(r: &mut Reader<'_>) -> Result<RanchOffer, WireError> {
    type Stats = (u16, u16, u16, u16);
    let (instance, family, level, genes, quality_bps, rarity, stats, price): (
        u64,
        u8,
        u16,
        [u8; 4],
        u16,
        u8,
        Stats,
        u32,
    ) = r.take()?;
    let (units, mixed_units, mixed_coins, listed_unix) = r.take()?;
    let (max_hp, damage, defense, step_cm) = stats;
    Ok(RanchOffer {
        instance,
        family,
        coat: r.take()?,
        slot: r.take()?,
        level,
        genes,
        quality_bps,
        rarity,
        max_hp,
        damage,
        defense,
        step_cm,
        price,
        units,
        mixed_units,
        mixed_coins,
        listed_unix,
    })
}

impl RanchView {
    pub(crate) fn validate(&self) -> Result<(), WireError> {
        if self.owned.len() > MAX_RANCH_BUNDLE {
            return Err(WireError::InvalidCount);
        }
        let receipt_ok = |r: &RanchReceipt| {
            r.revision > 0
                && r.revision <= i64::MAX as u64
                && r.instance > 0
                && key(&r.coat)
                && r.price > 0
                && r.coins <= r.price
        };
        let valid = self.epoch > 0
            && self.revision > 0
            && [self.revision, self.wallet, self.wallet_revision]
                .iter()
                .all(|v| *v <= i64::MAX as u64)
            && self.receipt.as_ref().is_none_or(receipt_ok);
        valid.then_some(()).ok_or(WireError::InvalidEconomy)
    }

    pub(crate) fn encode(&self, w: &mut Writer) -> Result<(), WireError> {
        w.append(&(
            self.epoch,
            self.revision,
            self.result,
            self.wallet,
            self.wallet_revision,
            self.roster,
            self.roster_capacity,
        ))?;
        w.append(&(self.owned.len() as u8))?;
        for owned in &self.owned {
            w.append(owned)?;
        }
        w.append(&u8::from(self.receipt.is_some()))?;
        if let Some(r) = &self.receipt {
            w.append(&(
                r.revision,
                r.instance,
                r.payment,
                r.price,
                r.coins,
                r.units,
                r.unix_seconds,
            ))?;
            w.append(&r.coat)?;
        }
        Ok(())
    }

    pub(crate) fn decode(r: &mut Reader<'_>) -> Result<Self, WireError> {
        let (epoch, revision, result, wallet, wallet_revision, roster, roster_capacity) =
            r.take()?;
        let count = usize::from(r.take::<u8>()?);
        if count > MAX_RANCH_BUNDLE {
            return Err(WireError::InvalidCount);
        }
        let owned = (0..count).map(|_| r.take()).collect::<Result<_, _>>()?;
        let present: u8 = r.take()?;
        if present > 1 {
            return Err(WireError::InvalidCount);
        }
        let receipt = if present == 1 {
            let (revision, instance, payment, price, coins, units, unix_seconds) = r.take()?;
            Some(RanchReceipt {
                revision,
                instance,
                coat: r.take()?,
                payment,
                price,
                coins,
                units,
                unix_seconds,
            })
        } else {
            None
        };
        Ok(Self {
            epoch,
            revision,
            result,
            wallet,
            wallet_revision,
            owned,
            roster,
            roster_capacity,
            receipt,
        })
    }
}
