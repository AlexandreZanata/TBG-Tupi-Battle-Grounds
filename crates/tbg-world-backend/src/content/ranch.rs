//! ADR-0052 ranch commerce policy: stocked families, restock, integer prices, payment bundles
//! and the prepared buyback contract. Pure data and arithmetic; persistence lives in the server.

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

use crate::error::{BackendError, BackendResult};

/// The share of a price, in basis points.
pub const BPS: u32 = 10_000;
/// The genetic and level multiplier never exceeds four times the base price (owner rule).
pub const MAX_MULTIPLIER_BPS: u32 = 40_000;
pub const MAX_RANCH_FAMILIES: usize = 8;
pub const MAX_BUNDLE_ITEMS: usize = 6;
pub const MAX_FAMILY_CAPACITY: u16 = 12;
/// No family restocks faster than one animal every five minutes.
pub const MIN_RESTOCK_SECONDS: u32 = 300;

#[derive(Debug, Clone, Deserialize, Serialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct RanchDoc {
    pub ranches: Vec<RanchDef>,
}

/// One ranch counter: its settlement service, prices, payment bundle and stocked families.
#[derive(Debug, Clone, Deserialize, Serialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct RanchDef {
    /// The settlement service and the merchant whose treasury receives the coins.
    pub id: String,
    pub name: String,
    pub region_id: String,
    pub price_revision: u32,
    /// Multiplier by rarity ordinal (Common, Uncommon, Rare, Legendary, Mythic).
    pub rarity_bps: [u32; 5],
    /// Added per level above the first.
    pub level_step_bps: u32,
    /// Owned individuals a buyer may hold, starter included.
    pub roster_capacity: u16,
    /// One payment unit of feed and bedding; quantities per unit.
    pub bundle: Vec<BundleItemDef>,
    pub families: Vec<RanchFamilyDef>,
    pub buyback: BuybackDef,
}

#[derive(Debug, Clone, Deserialize, Serialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct BundleItemDef {
    pub item_id: String,
    pub quantity: u32,
    /// Coins one unit is worth: the highest price any merchant pays for it (checked at load).
    pub value: i64,
}

#[derive(Debug, Clone, Copy, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum FamilyStatus {
    Open,
    /// Priced but never stocked: the family has no mount support yet.
    Prepared,
}

#[derive(Debug, Clone, Deserialize, Serialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct RanchFamilyDef {
    pub family: String,
    pub status: FamilyStatus,
    /// Casa da Montaria coats a new individual of this family may wear.
    pub coats: Vec<String>,
    pub base_price: i64,
    pub capacity: u16,
    pub initial: u16,
    pub restock_seconds: u32,
    /// `(level, weight)` pairs a new individual's level is drawn from.
    pub levels: Vec<(u16, u16)>,
    pub saddle_included: bool,
}

#[derive(Debug, Clone, Copy, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum EquipmentReturn {
    /// Saddles and armour go back to the seller's bag before the animal changes hands.
    ReturnToOwner,
}

/// Prepared for Living Lineages; disabled until then.
#[derive(Debug, Clone, Deserialize, Serialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct BuybackDef {
    pub enabled: bool,
    pub daily_capacity: u16,
    /// The treasury never pays below this balance.
    pub treasury_floor: i64,
    /// The share of the sale price offered back.
    pub price_bps: u32,
    pub equipment: EquipmentReturn,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Payment {
    Coins,
    Materials,
    Mixed,
}

impl Payment {
    pub fn key(self) -> &'static str {
        match self {
            Self::Coins => "coins",
            Self::Materials => "materials",
            Self::Mixed => "mixed",
        }
    }
}

/// What a payment mode charges: coins plus whole bundle units.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Cost {
    pub coins: i64,
    pub units: u32,
}

impl RanchDef {
    pub fn family(&self, family: &str) -> Option<&RanchFamilyDef> {
        self.families.iter().find(|def| def.family == family)
    }

    pub fn unit_value(&self) -> i64 {
        self.bundle
            .iter()
            .map(|item| i64::from(item.quantity) * item.value)
            .sum()
    }

    pub fn multiplier_bps(&self, rarity: u8, level: u16) -> u32 {
        let rarity = self
            .rarity_bps
            .get(usize::from(rarity))
            .copied()
            .unwrap_or(BPS);
        let level = self
            .level_step_bps
            .saturating_mul(u32::from(level.max(1) - 1));
        rarity.saturating_add(level).min(MAX_MULTIPLIER_BPS)
    }

    /// `ceil(base × multiplier / 10,000)` in whole coins.
    pub fn price(&self, family: &RanchFamilyDef, rarity: u8, level: u16) -> i64 {
        let multiplier = i64::from(self.multiplier_bps(rarity, level));
        (family.base_price * multiplier + i64::from(BPS) - 1) / i64::from(BPS)
    }

    /// Materials: enough whole units to cover the price. Mixed: half those units (rounded
    /// down) and the coin remainder. A bundle is never worth less than what it replaces.
    pub fn cost(&self, price: i64, payment: Payment) -> Cost {
        let unit = self.unit_value().max(1);
        let units = u32::try_from((price + unit - 1) / unit).unwrap_or(u32::MAX);
        match payment {
            Payment::Coins => Cost {
                coins: price,
                units: 0,
            },
            Payment::Materials => Cost { coins: 0, units },
            Payment::Mixed => {
                let half = units / 2;
                Cost {
                    coins: (price - i64::from(half) * unit).max(0),
                    units: half,
                }
            }
        }
    }

    /// The items `units` bundle units take, in bundle order.
    pub fn materials(&self, units: u32) -> Vec<(&str, u32)> {
        if units == 0 {
            return Vec::new();
        }
        self.bundle
            .iter()
            .map(|item| (item.item_id.as_str(), item.quantity.saturating_mul(units)))
            .collect()
    }

    pub fn validate(&self) -> BackendResult<()> {
        let bad = |why: &str| {
            Err(BackendError::ContentValidation(format!(
                "ranch {}: {why}",
                self.id
            )))
        };
        if self.rarity_bps.windows(2).any(|pair| pair[0] > pair[1])
            || self.rarity_bps[0] < BPS
            || self.rarity_bps[4] > MAX_MULTIPLIER_BPS
        {
            return bad("rarity multipliers must rise from 1x to at most 4x");
        }
        if self.price_revision == 0 || self.roster_capacity < 2 {
            return bad("price revision and roster capacity must be positive");
        }
        if self.bundle.is_empty()
            || self.bundle.len() > MAX_BUNDLE_ITEMS
            || self
                .bundle
                .iter()
                .any(|item| item.quantity == 0 || item.value <= 0)
        {
            return bad("the payment bundle needs 1..=6 valued items");
        }
        if self.families.is_empty() || self.families.len() > MAX_RANCH_FAMILIES {
            return bad("a ranch stocks 1..=8 families");
        }
        let mut families = BTreeSet::new();
        for family in &self.families {
            family.validate().or_else(|why| bad(&why))?;
            if !families.insert(&family.family) {
                return bad("a ranch family must have a unique key");
            }
        }
        if self.buyback.enabled || self.buyback.price_bps > BPS || self.buyback.treasury_floor < 0 {
            return bad("buyback stays disabled until Living Lineages and pays at most 100%");
        }
        Ok(())
    }
}

impl RanchFamilyDef {
    fn validate(&self) -> Result<(), String> {
        let weights_ok = !self.levels.is_empty()
            && self.levels.len() <= 32
            && self
                .levels
                .iter()
                .all(|(level, weight)| *level >= 1 && *weight > 0)
            && self.levels.windows(2).all(|pair| pair[0].0 < pair[1].0);
        let stocked = self.status == FamilyStatus::Open;
        if self.base_price <= 0 || !weights_ok {
            return Err(format!("{}: price and level weights", self.family));
        }
        if stocked
            && (self.coats.is_empty()
                || self.capacity == 0
                || self.capacity > MAX_FAMILY_CAPACITY
                || self.initial > self.capacity
                || self.restock_seconds < MIN_RESTOCK_SECONDS)
        {
            return Err(format!("{}: coats, capacity and restock", self.family));
        }
        if !stocked && (self.capacity != 0 || self.initial != 0) {
            return Err(format!("{}: a prepared family holds no stock", self.family));
        }
        Ok(())
    }
}

/// The live state a buyback must check before it may take an animal.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct BuybackCandidate {
    pub mounted: bool,
    pub incapacitated: bool,
    pub reserved: bool,
    pub breeding: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BuybackRefusal {
    Disabled,
    Mounted,
    Incapacitated,
    Reserved,
    Breeding,
}

pub fn buyback_eligibility(
    policy: &BuybackDef,
    animal: BuybackCandidate,
) -> Result<(), BuybackRefusal> {
    if !policy.enabled {
        return Err(BuybackRefusal::Disabled);
    }
    if animal.mounted {
        return Err(BuybackRefusal::Mounted);
    }
    if animal.incapacitated {
        return Err(BuybackRefusal::Incapacitated);
    }
    if animal.reserved {
        return Err(BuybackRefusal::Reserved);
    }
    if animal.breeding {
        return Err(BuybackRefusal::Breeding);
    }
    Ok(())
}

impl crate::content::BackendCatalog {
    /// Every ranch is valid on its own, and each bundle item is a stackable catalog item
    /// valued exactly at the best price any merchant pays for it and never above what any
    /// merchant asks: neither coins nor materials can be cheaper than the other way.
    pub(super) fn validate_ranches(&self) -> BackendResult<()> {
        for ranch in self.ranches.values() {
            ranch.validate()?;
            for item in &ranch.bundle {
                let (bought, asked) = self.merchant_prices(&item.item_id);
                let stackable = self
                    .items
                    .get(&item.item_id)
                    .is_some_and(|def| def.stackable);
                if !stackable || bought != Some(item.value) || asked.is_some_and(|a| a < item.value)
                {
                    return Err(BackendError::ContentValidation(format!(
                        "ranch {}: bundle item {} must be stackable and valued at {:?}",
                        ranch.id, item.item_id, bought
                    )));
                }
            }
        }
        Ok(())
    }

    /// The highest price a merchant pays and the lowest a merchant asks for one item.
    fn merchant_prices(&self, item: &str) -> (Option<i64>, Option<i64>) {
        let trades = self
            .shops
            .values()
            .filter_map(|shop| shop.merchant.as_ref())
            .flat_map(|merchant| merchant.trades.iter())
            .filter(|trade| trade.item_id == item);
        let (mut bought, mut asked) = (None::<i64>, None::<i64>);
        for trade in trades {
            if let Some(price) = trade.merchant_buy_price {
                bought = Some(bought.map_or(price, |b| b.max(price)));
            }
            if let Some(price) = trade.merchant_sell_price {
                asked = Some(asked.map_or(price, |a| a.min(price)));
            }
        }
        (bought, asked)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ranch() -> RanchDef {
        let doc: RanchDoc = serde_json::from_str(include_str!(
            "../../../../content/backend/ranch/grand_ranch.json"
        ))
        .unwrap();
        doc.ranches.into_iter().next().unwrap()
    }

    #[test]
    fn adr0052_prices_follow_species_rarity_and_level_capped_at_four_times() {
        let ranch = ranch();
        ranch.validate().unwrap();
        let raptor = ranch.family("raptor").unwrap();
        let ankylosaurus = ranch.family("ankylosaurus").unwrap();
        assert_eq!(ranch.price(raptor, 0, 1), 300);
        assert_eq!(ranch.price(raptor, 2, 1), 600);
        assert_eq!(ranch.price(raptor, 0, 3), 360);
        assert_eq!(ranch.price(ankylosaurus, 2, 1), 1_300);
        // Mythic at a high level never exceeds four times the base.
        assert_eq!(ranch.price(ankylosaurus, 4, 9), 2_600);
    }

    #[test]
    fn adr0052_a_bundle_never_pays_less_than_the_coins_it_replaces() {
        let ranch = ranch();
        assert_eq!(ranch.unit_value(), 30);
        // The owner's example: 450 TC = 60 wood + 60 capybara pelts + 30 bones.
        let full = ranch.cost(450, Payment::Materials);
        assert_eq!(
            full,
            Cost {
                coins: 0,
                units: 15
            }
        );
        assert_eq!(
            ranch.materials(full.units),
            vec![("wood", 60), ("capybara_pelt", 60), ("animal_bone", 30)]
        );
        for price in [1, 29, 30, 31, 299, 300, 551, 2_600] {
            let materials = ranch.cost(price, Payment::Materials);
            let mixed = ranch.cost(price, Payment::Mixed);
            assert!(i64::from(materials.units) * 30 >= price);
            assert!(mixed.coins + i64::from(mixed.units) * 30 >= price);
            assert!(mixed.coins < price || price < 60);
        }
    }

    #[test]
    fn adr0052_buyback_refuses_mounted_incapacitated_reserved_and_breeding_animals() {
        let mut policy = ranch().buyback;
        assert_eq!(
            buyback_eligibility(&policy, BuybackCandidate::default()),
            Err(BuybackRefusal::Disabled)
        );
        policy.enabled = true;
        let cases = [
            (
                BuybackCandidate {
                    mounted: true,
                    ..Default::default()
                },
                BuybackRefusal::Mounted,
            ),
            (
                BuybackCandidate {
                    incapacitated: true,
                    ..Default::default()
                },
                BuybackRefusal::Incapacitated,
            ),
            (
                BuybackCandidate {
                    reserved: true,
                    ..Default::default()
                },
                BuybackRefusal::Reserved,
            ),
            (
                BuybackCandidate {
                    breeding: true,
                    ..Default::default()
                },
                BuybackRefusal::Breeding,
            ),
        ];
        for (animal, refusal) in cases {
            assert_eq!(buyback_eligibility(&policy, animal), Err(refusal));
        }
        assert_eq!(
            buyback_eligibility(&policy, BuybackCandidate::default()),
            Ok(())
        );
    }
}
