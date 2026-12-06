//! ADR-0056 human wear in the gameplay catalog: the fourteen explorer slots, the slot kind an
//! item fits, its weight class, the visual it shows and the body regions it hides (ART-017),
//! and the catalog rules every wearable obeys.

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

use super::BackendCatalog;
use super::types::{ItemCategory, ItemDef};
use super::workshop::RecipeCategory;
use crate::error::{BackendError, BackendResult};

/// Most bag slots one worn piece adds.
pub const MAX_WEAR_BAG: u8 = 12;

/// The explorer's fourteen equipment positions; the ordinal is the wire and database order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WearSlot {
    Head,
    Chest,
    Shoulders,
    Arms,
    Hands,
    Legs,
    Feet,
    Waist,
    Back,
    Backpack,
    Amulet,
    RingLeft,
    RingRight,
    Utility,
}

impl WearSlot {
    pub const ALL: [Self; 14] = [
        Self::Head,
        Self::Chest,
        Self::Shoulders,
        Self::Arms,
        Self::Hands,
        Self::Legs,
        Self::Feet,
        Self::Waist,
        Self::Back,
        Self::Backpack,
        Self::Amulet,
        Self::RingLeft,
        Self::RingRight,
        Self::Utility,
    ];

    pub fn ordinal(self) -> u8 {
        self as u8
    }

    pub fn from_ordinal(ordinal: u8) -> Option<Self> {
        Self::ALL.get(usize::from(ordinal)).copied()
    }

    /// The `explorer_outfit.slot` value.
    pub fn key(self) -> &'static str {
        match self {
            Self::Head => "head",
            Self::Chest => "chest",
            Self::Shoulders => "shoulders",
            Self::Arms => "arms",
            Self::Hands => "hands",
            Self::Legs => "legs",
            Self::Feet => "feet",
            Self::Waist => "waist",
            Self::Back => "back",
            Self::Backpack => "backpack",
            Self::Amulet => "amulet",
            Self::RingLeft => "ring_left",
            Self::RingRight => "ring_right",
            Self::Utility => "utility",
        }
    }

    pub fn from_key(key: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|slot| slot.key() == key)
    }
}

/// The kind of position an item fits: every slot by name, and `ring` for either ring slot.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WearKind {
    Head,
    Chest,
    Shoulders,
    Arms,
    Hands,
    Legs,
    Feet,
    Waist,
    Back,
    Backpack,
    Amulet,
    Ring,
    Utility,
}

impl WearKind {
    /// Whether an item of this kind may be worn in `slot`.
    pub fn fits(self, slot: WearSlot) -> bool {
        self.slots().contains(&slot)
    }

    /// The slots this kind may take, preferred first.
    pub fn slots(self) -> &'static [WearSlot] {
        match self {
            Self::Head => &[WearSlot::Head],
            Self::Chest => &[WearSlot::Chest],
            Self::Shoulders => &[WearSlot::Shoulders],
            Self::Arms => &[WearSlot::Arms],
            Self::Hands => &[WearSlot::Hands],
            Self::Legs => &[WearSlot::Legs],
            Self::Feet => &[WearSlot::Feet],
            Self::Waist => &[WearSlot::Waist],
            Self::Back => &[WearSlot::Back],
            Self::Backpack => &[WearSlot::Backpack],
            Self::Amulet => &[WearSlot::Amulet],
            Self::Ring => &[WearSlot::RingLeft, WearSlot::RingRight],
            Self::Utility => &[WearSlot::Utility],
        }
    }
}

/// Light pieces cost no mobility; heavy pieces protect most and cost most.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WeightClass {
    Light,
    Medium,
    Heavy,
}

impl WeightClass {
    pub fn ordinal(self) -> u8 {
        self as u8
    }
}

/// ART-017 body regions a piece hides; the client resolves them to dominant joints.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BodyRegion {
    Torso,
    Belly,
    Hips,
    UpperArms,
    Forearms,
    Hands,
    Thighs,
    Shins,
    Feet,
}

impl BodyRegion {
    /// The bit of this region in a coverage mask.
    pub fn bit(self) -> u16 {
        1 << (self as u16)
    }
}

/// Whether a piece on the head leaves the hair module.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HairRule {
    #[default]
    Keep,
    Hide,
}

/// The `wear` block of a wearable item.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WearDef {
    pub slot: WearKind,
    /// Further slots the piece occupies (a long robe on chest and legs).
    #[serde(default)]
    pub covers: Vec<WearSlot>,
    pub class: WeightClass,
    /// The upgrade and repair family that services it (ADR-0056).
    pub family: String,
    /// The public visual ordinal; 0 shows nothing of its own (rings).
    #[serde(default)]
    pub visual: u16,
    /// The ART-017 module, present exactly when `visual` is.
    #[serde(default)]
    pub asset: Option<String>,
    #[serde(default)]
    pub hides: Vec<BodyRegion>,
    #[serde(default)]
    pub hair: HairRule,
    #[serde(default)]
    pub dyeable: bool,
    /// Bag slots added while worn.
    #[serde(default)]
    pub bag: u8,
    /// The set the piece belongs to, for the full-set preview.
    #[serde(default)]
    pub set: Option<String>,
}

impl WearDef {
    /// Every slot the piece occupies when worn in `slot`.
    pub fn occupies(&self, slot: WearSlot) -> impl Iterator<Item = WearSlot> + '_ {
        std::iter::once(slot).chain(self.covers.iter().copied())
    }

    /// The coverage mask of the regions it hides.
    pub fn hidden_mask(&self) -> u16 {
        self.hides
            .iter()
            .fold(0, |mask, region| mask | region.bit())
    }
}

fn invalid(item: &str, what: &str) -> BackendError {
    BackendError::ContentValidation(format!("wear {item}: {what}"))
}

fn family_key(family: &str) -> bool {
    !family.is_empty()
        && family.len() <= 24
        && family
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_')
}

impl BackendCatalog {
    /// A wearable: an individual Equipment item with durability and a `wear` block.
    pub fn wearable(&self, item: &str) -> Option<(&ItemDef, &WearDef)> {
        let def = self.items.get(item)?;
        let wear = def.wear.as_ref()?;
        (def.category == ItemCategory::Equipment && !def.stackable && def.max_durability > 0)
            .then_some((def, wear))
    }

    /// The wearable whose public visual is `visual`.
    pub fn wear_visual(&self, visual: u16) -> Option<(&ItemDef, &WearDef)> {
        (visual > 0)
            .then(|| {
                self.items
                    .values()
                    .filter_map(|i| Some((i, i.wear.as_ref()?)))
                    .find(|(_, w)| w.visual == visual)
            })
            .flatten()
    }

    pub(super) fn validate_wear(&self) -> BackendResult<()> {
        let mut visuals = BTreeSet::new();
        for item in self.items.values() {
            let Some(wear) = &item.wear else {
                continue;
            };
            let id = item.id.as_str();
            if self.wearable(id).is_none() || item.placeholder_visual {
                return Err(invalid(
                    id,
                    "must be a non-placeholder individual Equipment item",
                ));
            }
            // A cover is another slot, named once; a ring takes one finger and nothing else.
            let mut slots = BTreeSet::new();
            if wear
                .covers
                .iter()
                .any(|s| wear.slot.fits(*s) || !slots.insert(*s))
                || wear.covers.len() > 3
                || (wear.slot == WearKind::Ring && !wear.covers.is_empty())
            {
                return Err(invalid(id, "covers"));
            }
            let hides: BTreeSet<_> = wear.hides.iter().collect();
            if hides.len() != wear.hides.len()
                || !family_key(&wear.family)
                || wear.bag > MAX_WEAR_BAG
            {
                return Err(invalid(id, "terms"));
            }
            let module = wear
                .asset
                .as_deref()
                .is_some_and(|a| a == format!("wear_{id}") && a == item.visual_asset_id);
            if (wear.visual > 0) != module || (wear.visual > 0 && !visuals.insert(wear.visual)) {
                return Err(invalid(id, "visual"));
            }
            // Every piece can be repaired and upgraded somewhere.
            for kind in [RecipeCategory::Upgrade, RecipeCategory::Repair] {
                let served = self.recipes.values().any(|r| {
                    r.category == Some(kind) && r.service_family.as_ref() == Some(&wear.family)
                });
                if !served {
                    return Err(invalid(id, "family has no upgrade or repair"));
                }
            }
        }
        Ok(())
    }
}
