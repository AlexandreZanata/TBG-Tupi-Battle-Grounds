//! ECO03 wire 1.16: a recipient-only workshop view (the station's recipes with their inputs,
//! the player's quantities, the next operation revision and private receipts) and the
//! bounded crafting requests that name it. ECO04 (1.17) adds individual weapons: weapon
//! recipes with their profile, and upgrades and repairs of one carried instance. ECO05
//! (1.18) adds saddle and armor recipes and the mount artisan's services on owned gear;
//! ADR-0056 (1.21) adds the explorer's wear recipes and services on worn and bagged pieces.
use crate::{
    WireError,
    armory::{self, ServiceQuote, WeaponCard, WeaponOffer, WeaponStats},
    codec::{Reader, Writer},
    gear::{self, GearCard, GearMods},
    outfit::{self, WearCard, WearMods},
};

/// Most gear pieces quoted at the mount artisan in one view (ECO05). ponytail: the active
/// dinosaur's pieces come first, then the bag; page the offers if players own more.
pub const MAX_GEAR_OFFERS: usize = 8;
/// Most coats one gear recipe lists as fitting.
pub const MAX_GEAR_FITS: usize = 8;
/// Most wearables quoted at the outfitter in one view (ADR-0056). ponytail: worn pieces come
/// first, then the bag by slot; page the offers if players hoard clothing.
pub const MAX_WEAR_OFFERS: usize = 20;

/// A saddle or armor recipe's piece: its slot, modifiers and the dinosaurs it fits.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct GearRecipe {
    pub slot: u8,
    pub mods: GearMods,
    /// Public mount ordinals of every coat whose rig it fits.
    pub fits: Vec<u16>,
}

/// An owned piece at the mount artisan with what each service would do now; `upgraded` is
/// its modifiers after the next level.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct GearOffer {
    pub card: GearCard,
    pub upgrade: Option<ServiceQuote>,
    pub upgraded: Option<GearMods>,
    pub repair: Option<ServiceQuote>,
}

/// A worn or bagged wearable at the outfitter with what each service would do now;
/// `upgraded` is its bonuses after the next level.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct WearOffer {
    pub card: WearCard,
    pub upgrade: Option<ServiceQuote>,
    pub upgraded: Option<WearMods>,
    pub repair: Option<ServiceQuote>,
}
use serde::{Deserialize, Serialize};

/// 32 from 1.21, for the outfitter's catalog (ADR-0056).
pub const MAX_WORKSHOP_RECIPES: usize = 32;
pub const MAX_WORKSHOP_INPUTS: usize = 4;
pub const MAX_WORKSHOP_STOCK: usize = 48;
pub const MAX_WORKSHOP_HISTORY: usize = 8;
pub const MAX_CRAFT_BATCH: u16 = 50;

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub enum CraftAction {
    /// The station's recipes; requires the counter in reach.
    Inspect,
    /// Settle recipe `recipe` this many times; requires the counter in reach.
    Craft { recipe: u8, batch: u16 },
    /// One page of the player's own receipts, newest first; anywhere.
    History { page: u16 },
    /// A committed receipt by revision, e.g. after a lost reply; anywhere.
    Receipt { revision: u64 },
    /// ECO04: raise one carried weapon instance by a level; requires the counter in reach.
    Upgrade { instance: [u8; 16] },
    /// ECO04: restore one carried weapon instance to full durability; requires the counter.
    Repair { instance: [u8; 16] },
}

impl CraftAction {
    /// Whether the action settles at the view's revision and catalog.
    pub fn crafts(self) -> bool {
        matches!(
            self,
            Self::Craft { .. } | Self::Upgrade { .. } | Self::Repair { .. }
        )
    }

    pub(crate) fn validate(self, revision: u64, catalog: u32) -> Result<(), WireError> {
        let valid = match self {
            Self::Inspect => true,
            Self::History { page } => page < 1_000,
            Self::Receipt { revision } => (1..=i64::MAX as u64).contains(&revision),
            Self::Craft { recipe, batch } => {
                usize::from(recipe) < MAX_WORKSHOP_RECIPES
                    && (1..=MAX_CRAFT_BATCH).contains(&batch)
                    && revision > 0
                    && catalog > 0
            }
            Self::Upgrade { .. } | Self::Repair { .. } => revision > 0 && catalog > 0,
        };
        (valid && revision <= i64::MAX as u64)
            .then_some(())
            .ok_or(WireError::InvalidEconomy)
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub enum CraftResult {
    Ready,
    Applied,
    /// The operation revision is not the next one: refresh before crafting again.
    Stale,
    /// The station's recipe list changed since the view; it carries the current one.
    RecipeChanged,
    MissingItems,
    InventoryFull,
    InsufficientFunds,
    BatchTooLarge,
    /// The revision was already used by a different request.
    Conflict,
    /// Out of the counter's tab, awaiting a source, or disabled.
    Unavailable,
    /// ECO04: the weapon is not a carried instance of this player.
    NotOwned,
    /// ECO04: the weapon is already at the station's upgrade limit.
    MaxLevel,
    /// ECO04: the weapon already has full durability.
    NotDamaged,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CraftGood {
    pub item_id: String,
    pub quantity: u16,
}

/// 1 refinement, 2 components, 3 weapons, 4 saddles, 5 armor, 6 consumables (1.19), 7 explorer
/// wear (1.21); status 0 available,
/// 1 awaiting a source, 2 disabled. A weapon recipe carries the model's profile, a gear
/// recipe its piece.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CraftRecipe {
    pub category: u8,
    pub status: u8,
    pub output: CraftGood,
    pub cost: u32,
    pub inputs: Vec<CraftGood>,
    pub stats: Option<WeaponStats>,
    pub max_durability: u16,
    /// ECO05: a saddle or armor recipe's piece.
    pub gear: Option<GearRecipe>,
    /// ADR-0056: a wear recipe's piece bonuses as made.
    pub wear: Option<WearMods>,
}

/// `CraftReceipt::operation`.
pub const CRAFT_OPERATION: u8 = 0;
pub const UPGRADE_OPERATION: u8 = 1;
pub const REPAIR_OPERATION: u8 = 2;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CraftReceipt {
    pub revision: u64,
    pub station: String,
    pub batch: u16,
    pub output: CraftGood,
    pub consumed: Vec<CraftGood>,
    /// Coins paid (0 for a free recipe).
    pub coins: u64,
    pub unix_seconds: u64,
    /// 0 craft, 1 upgrade, 2 repair.
    pub operation: u8,
    /// The weapon made or serviced, as it is now (receipts) or was left (history).
    pub weapon: Option<WeaponCard>,
    /// ECO05: the saddle or armor piece made or serviced, as it is now.
    pub gear: Option<GearCard>,
    /// ADR-0056: the wearable made or serviced, as it is now.
    pub wear: Option<WearCard>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CraftView {
    pub epoch: u64,
    /// Empty when the request came from away from any station (history or a receipt).
    pub station: String,
    pub catalog: u32,
    /// The revision the next craft must name.
    pub revision: u64,
    pub wallet: u64,
    pub wallet_revision: u64,
    pub free_slots: u16,
    pub max_batch: u16,
    /// ECO04: the highest upgrade level this station grants (0 where nothing is upgraded).
    pub max_upgrade: u8,
    pub recipes: Vec<CraftRecipe>,
    /// ECO04: the carried weapons with their upgrade and repair quotes at this station.
    pub services: Vec<WeaponOffer>,
    /// ECO05: the owner's gear (bag, vault, installed) with quotes at the mount artisan.
    pub gear_services: Vec<GearOffer>,
    /// ADR-0056: the explorer's worn and bagged wearables with quotes at the outfitter.
    pub wear_services: Vec<WearOffer>,
    /// Unreserved bag quantities of every item the recipes use or make.
    pub stock: Vec<CraftGood>,
    pub result: CraftResult,
    pub receipt: Option<CraftReceipt>,
    pub page: u16,
    pub more: bool,
    pub history: Vec<CraftReceipt>,
}

pub(crate) fn key(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 63
        && id
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || matches!(b, b'_' | b'-'))
}

pub(crate) fn goods_ok(goods: &[CraftGood], positive: bool) -> bool {
    goods.len() <= MAX_WORKSHOP_INPUTS
        && goods
            .iter()
            .all(|g| key(&g.item_id) && (!positive || g.quantity > 0))
}

fn receipt_ok(r: &CraftReceipt) -> bool {
    // A repair can need no materials (the starter bow's basic repair).
    let materials = r.operation == REPAIR_OPERATION || !r.consumed.is_empty();
    (1..=i64::MAX as u64).contains(&r.revision)
        && key(&r.station)
        && (1..=MAX_CRAFT_BATCH).contains(&r.batch)
        && r.coins <= i64::MAX as u64
        && key(&r.output.item_id)
        && r.output.quantity > 0
        && materials
        && goods_ok(&r.consumed, true)
        && r.operation <= REPAIR_OPERATION
        && r.weapon.as_ref().is_none_or(armory::card_ok)
        && r.gear.as_ref().is_none_or(gear::card_ok)
        && r.wear.as_ref().is_none_or(outfit::card_ok)
        && usize::from(r.weapon.is_some())
            + usize::from(r.gear.is_some())
            + usize::from(r.wear.is_some())
            <= 1
}

fn gear_recipe_ok(g: &GearRecipe) -> bool {
    usize::from(g.slot) < gear::MAX_GEAR_SLOTS
        && g.fits.len() <= MAX_GEAR_FITS
        && g.fits.iter().all(|r| *r > 0)
}

fn recipe_ok(r: &CraftRecipe) -> bool {
    (1..=7).contains(&r.category)
        && r.status <= 2
        && key(&r.output.item_id)
        && r.output.quantity > 0
        && !r.inputs.is_empty()
        && goods_ok(&r.inputs, true)
        && (r.category == 3) == r.stats.is_some()
        && matches!(r.category, 4 | 5) == r.gear.is_some()
        && (r.category == 7) == r.wear.is_some()
        && matches!(r.category, 3..=5 | 7) == (r.max_durability > 0)
        && r.gear.as_ref().is_none_or(gear_recipe_ok)
        && r.wear.is_none_or(|m| m.bag <= outfit::MAX_WEAR_BAG)
}

fn wear_offer_ok(o: &WearOffer) -> bool {
    outfit::card_ok(&o.card)
        && o.upgrade.as_ref().is_none_or(armory::quote_ok)
        && o.repair.as_ref().is_none_or(armory::quote_ok)
        && o.upgrade.is_some() == o.upgraded.is_some()
}

fn offer_ok(o: &GearOffer) -> bool {
    gear::card_ok(&o.card)
        && o.upgrade.as_ref().is_none_or(armory::quote_ok)
        && o.repair.as_ref().is_none_or(armory::quote_ok)
        && o.upgrade.is_some() == o.upgraded.is_some()
}

impl CraftView {
    pub(crate) fn validate(&self) -> Result<(), WireError> {
        if self.recipes.len() > MAX_WORKSHOP_RECIPES
            || self.stock.len() > MAX_WORKSHOP_STOCK
            || self.history.len() > MAX_WORKSHOP_HISTORY
        {
            return Err(WireError::InvalidCount);
        }
        let valid = self.epoch > 0
            && self.revision > 0
            && [self.revision, self.wallet, self.wallet_revision]
                .iter()
                .all(|v| *v <= i64::MAX as u64)
            && (self.station.is_empty() || key(&self.station))
            && (self.station.is_empty() == self.recipes.is_empty())
            && (!self.station.is_empty() || self.services.is_empty())
            && self.max_batch <= MAX_CRAFT_BATCH
            && self.max_upgrade <= 15
            && self.recipes.iter().all(recipe_ok)
            && armory::offers_ok(&self.services)
            && self.gear_services.len() <= MAX_GEAR_OFFERS
            && self.gear_services.iter().all(offer_ok)
            && (!self.station.is_empty() || self.gear_services.is_empty())
            && self.wear_services.len() <= MAX_WEAR_OFFERS
            && self.wear_services.iter().all(wear_offer_ok)
            && (!self.station.is_empty() || self.wear_services.is_empty())
            // A station services weapons, mount gear or wear, never two of them, and a history
            // page carries no gear or wear offers (the client keeps the last ones), so either
            // fits one frame.
            && [
                self.services.is_empty(),
                self.gear_services.is_empty(),
                self.wear_services.is_empty(),
            ]
            .iter()
            .filter(|empty| !**empty)
            .count()
                <= 1
            && (self.history.is_empty() || self.gear_services.is_empty())
            && (self.history.is_empty() || self.wear_services.is_empty())
            && self.stock.iter().all(|g| key(&g.item_id))
            && self.receipt.as_ref().is_none_or(receipt_ok)
            && self.history.iter().all(receipt_ok);
        valid.then_some(()).ok_or(WireError::InvalidEconomy)
    }

    pub(crate) fn encode(&self, w: &mut Writer) -> Result<(), WireError> {
        w.append(&(
            self.epoch,
            self.catalog,
            self.revision,
            self.wallet,
            self.wallet_revision,
            self.free_slots,
            self.max_batch,
            self.result,
            self.page,
            self.more,
        ))?;
        w.append(&self.max_upgrade)?;
        w.append(&self.station)?;
        w.append(&(self.recipes.len() as u8))?;
        for r in &self.recipes {
            w.append(&(r.category, r.status, r.cost, r.max_durability))?;
            w.append(
                &r.stats
                    .map(|s| (s.damage, s.range_cm, s.cooldown_ticks, s.reload_ticks)),
            )?;
            good(w, &r.output)?;
            goods(w, &r.inputs)?;
            w.append(&u8::from(r.gear.is_some()))?;
            if let Some(g) = &r.gear {
                w.append(&g.slot)?;
                gear::mods(w, g.mods)?;
                w.append(&g.fits)?;
            }
            w.append(&r.wear.map(|m| (m.hp, m.defense, m.speed_bps, m.bag)))?;
        }
        goods(w, &self.stock)?;
        armory::offers(w, &self.services)?;
        w.append(&(self.gear_services.len() as u8))?;
        for o in &self.gear_services {
            gear::card(w, &o.card)?;
            armory::quote(w, o.upgrade.as_ref())?;
            w.append(&o.upgraded.map(|m| (m.hp, m.damage, m.defense, m.speed_bps)))?;
            armory::quote(w, o.repair.as_ref())?;
        }
        w.append(&(self.wear_services.len() as u8))?;
        for o in &self.wear_services {
            outfit::card(w, &o.card)?;
            armory::quote(w, o.upgrade.as_ref())?;
            w.append(&o.upgraded.map(|m| (m.hp, m.defense, m.speed_bps, m.bag)))?;
            armory::quote(w, o.repair.as_ref())?;
        }
        w.append(&(u8::from(self.receipt.is_some()), self.history.len() as u8))?;
        for r in self.receipt.iter().chain(&self.history) {
            w.append(&(r.revision, r.batch, r.coins, r.unix_seconds, r.operation))?;
            w.append(&r.station)?;
            good(w, &r.output)?;
            goods(w, &r.consumed)?;
            w.append(&u8::from(r.weapon.is_some()))?;
            if let Some(card) = &r.weapon {
                armory::card(w, card)?;
            }
            w.append(&u8::from(r.gear.is_some()))?;
            if let Some(card) = &r.gear {
                gear::card(w, card)?;
            }
            w.append(&u8::from(r.wear.is_some()))?;
            if let Some(card) = &r.wear {
                outfit::card(w, card)?;
            }
        }
        Ok(())
    }

    pub(crate) fn decode(r: &mut Reader<'_>) -> Result<Self, WireError> {
        let (epoch, catalog, revision, wallet, wallet_revision, free_slots, max_batch, result) =
            r.take()?;
        let (page, more) = r.take()?;
        let max_upgrade = r.take()?;
        let station = r.take()?;
        let count = usize::from(r.take::<u8>()?);
        if count > MAX_WORKSHOP_RECIPES {
            return Err(WireError::InvalidCount);
        }
        let mut recipes = Vec::with_capacity(count);
        for _ in 0..count {
            let (category, status, cost, max_durability) = r.take()?;
            let stats: Option<(u16, u32, u16, u16)> = r.take()?;
            recipes.push(CraftRecipe {
                category,
                status,
                cost,
                max_durability,
                stats: stats.map(
                    |(damage, range_cm, cooldown_ticks, reload_ticks)| WeaponStats {
                        damage,
                        range_cm,
                        cooldown_ticks,
                        reload_ticks,
                    },
                ),
                output: read_good(r)?,
                inputs: read_goods(r, MAX_WORKSHOP_INPUTS)?,
                gear: read_gear_recipe(r)?,
                wear: read_wear_mods(r)?,
            });
        }
        let stock = read_goods(r, MAX_WORKSHOP_STOCK)?;
        let services = armory::read_offers(r)?;
        let gear_services = read_gear_offers(r)?;
        let wear_services = read_wear_offers(r)?;
        let (present, count): (u8, u8) = r.take()?;
        if present > 1 || usize::from(count) > MAX_WORKSHOP_HISTORY {
            return Err(WireError::InvalidCount);
        }
        let receipt = (present == 1).then(|| read_receipt(r)).transpose()?;
        let history = (0..count)
            .map(|_| read_receipt(r))
            .collect::<Result<_, _>>()?;
        Ok(Self {
            epoch,
            station,
            catalog,
            revision,
            wallet,
            wallet_revision,
            free_slots,
            max_batch,
            max_upgrade,
            recipes,
            services,
            gear_services,
            wear_services,
            stock,
            result,
            receipt,
            page,
            more,
            history,
        })
    }
}

fn good(w: &mut Writer, g: &CraftGood) -> Result<(), WireError> {
    w.append(&g.quantity)?;
    w.append(&g.item_id)
}

pub(crate) fn goods(w: &mut Writer, list: &[CraftGood]) -> Result<(), WireError> {
    w.append(&(list.len() as u8))?;
    list.iter().try_for_each(|g| good(w, g))
}

fn read_good(r: &mut Reader<'_>) -> Result<CraftGood, WireError> {
    let quantity = r.take()?;
    Ok(CraftGood {
        quantity,
        item_id: r.take()?,
    })
}

pub(crate) fn read_goods(r: &mut Reader<'_>, limit: usize) -> Result<Vec<CraftGood>, WireError> {
    let count = usize::from(r.take::<u8>()?);
    if count > limit {
        return Err(WireError::InvalidCount);
    }
    (0..count).map(|_| read_good(r)).collect()
}

fn read_gear_recipe(r: &mut Reader<'_>) -> Result<Option<GearRecipe>, WireError> {
    match r.take::<u8>()? {
        0 => Ok(None),
        1 => {
            let slot = r.take()?;
            let mods = gear::read_mods(r)?;
            let fits: Vec<u16> = r.take()?;
            if fits.len() > MAX_GEAR_FITS {
                return Err(WireError::InvalidCount);
            }
            Ok(Some(GearRecipe { slot, mods, fits }))
        }
        _ => Err(WireError::InvalidCount),
    }
}

fn read_gear_offers(r: &mut Reader<'_>) -> Result<Vec<GearOffer>, WireError> {
    let count = usize::from(r.take::<u8>()?);
    if count > MAX_GEAR_OFFERS {
        return Err(WireError::InvalidCount);
    }
    (0..count)
        .map(|_| {
            let card = gear::read_card(r)?;
            let upgrade = armory::read_quote(r)?;
            let upgraded: Option<(i16, i16, i16, i16)> = r.take()?;
            Ok(GearOffer {
                card,
                upgrade,
                upgraded: upgraded.map(|(hp, damage, defense, speed_bps)| GearMods {
                    hp,
                    damage,
                    defense,
                    speed_bps,
                }),
                repair: armory::read_quote(r)?,
            })
        })
        .collect()
}

fn read_wear_mods(r: &mut Reader<'_>) -> Result<Option<WearMods>, WireError> {
    let mods: Option<(i16, i16, i16, u8)> = r.take()?;
    Ok(mods.map(|(hp, defense, speed_bps, bag)| WearMods {
        hp,
        defense,
        speed_bps,
        bag,
    }))
}

fn read_wear_offers(r: &mut Reader<'_>) -> Result<Vec<WearOffer>, WireError> {
    let count = usize::from(r.take::<u8>()?);
    if count > MAX_WEAR_OFFERS {
        return Err(WireError::InvalidCount);
    }
    (0..count)
        .map(|_| {
            Ok(WearOffer {
                card: outfit::read_card(r)?,
                upgrade: armory::read_quote(r)?,
                upgraded: read_wear_mods(r)?,
                repair: armory::read_quote(r)?,
            })
        })
        .collect()
}

fn read_receipt(r: &mut Reader<'_>) -> Result<CraftReceipt, WireError> {
    let (revision, batch, coins, unix_seconds, operation) = r.take()?;
    let station = r.take()?;
    let output = read_good(r)?;
    let consumed = read_goods(r, MAX_WORKSHOP_INPUTS)?;
    let weapon = match r.take::<u8>()? {
        0 => None,
        1 => Some(armory::read_card(r)?),
        _ => return Err(WireError::InvalidCount),
    };
    let gear = match r.take::<u8>()? {
        0 => None,
        1 => Some(gear::read_card(r)?),
        _ => return Err(WireError::InvalidCount),
    };
    let wear = match r.take::<u8>()? {
        0 => None,
        1 => Some(outfit::read_card(r)?),
        _ => return Err(WireError::InvalidCount),
    };
    Ok(CraftReceipt {
        revision,
        batch,
        coins,
        unix_seconds,
        operation,
        station,
        output,
        consumed,
        weapon,
        gear,
        wear,
    })
}
