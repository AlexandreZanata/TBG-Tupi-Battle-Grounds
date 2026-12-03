//! ECO03 wire 1.16: a recipient-only workshop view (the station's recipes with their inputs,
//! the player's quantities, the next operation revision and private receipts) and the
//! bounded crafting requests that name it. ECO04 (1.17) adds individual weapons: weapon
//! recipes with their profile, and upgrades and repairs of one carried instance.
use crate::{
    WireError,
    armory::{self, WeaponCard, WeaponOffer, WeaponStats},
    codec::{Reader, Writer},
};
use serde::{Deserialize, Serialize};

pub const MAX_WORKSHOP_RECIPES: usize = 24;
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

/// 1 refinement, 2 components, 3 weapons; status 0 available, 1 awaiting a source,
/// 2 disabled. A weapon recipe carries the model's profile.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CraftRecipe {
    pub category: u8,
    pub status: u8,
    pub output: CraftGood,
    pub cost: u32,
    pub inputs: Vec<CraftGood>,
    pub stats: Option<WeaponStats>,
    pub max_durability: u16,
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
}

fn recipe_ok(r: &CraftRecipe) -> bool {
    (1..=3).contains(&r.category)
        && r.status <= 2
        && key(&r.output.item_id)
        && r.output.quantity > 0
        && !r.inputs.is_empty()
        && goods_ok(&r.inputs, true)
        && (r.category == 3) == r.stats.is_some()
        && (r.category == 3) == (r.max_durability > 0)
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
        }
        goods(w, &self.stock)?;
        armory::offers(w, &self.services)?;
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
            });
        }
        let stock = read_goods(r, MAX_WORKSHOP_STOCK)?;
        let services = armory::read_offers(r)?;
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
    })
}
