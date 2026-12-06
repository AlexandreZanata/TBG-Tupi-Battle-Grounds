//! ADR-0056 explorer wear as the client draws it: each wearable's public visual, slot, the body
//! regions it hides, its hair rule and dye flag (read from the shared gameplay catalog), the
//! shared dye table, and the ART-017 hidden-region joints.

use std::collections::HashMap;
use std::sync::LazyLock;

use bevy::prelude::*;
use serde::Deserialize;

use super::catalog::{catalog, srgb};

/// Explorer wear slots (`WearSlot` ordinals 0–13).
pub const WEAR_SLOTS: usize = 14;

/// The `wear` block of a wearable, as the client needs it.
#[derive(Deserialize, Debug, Clone)]
pub struct WearBlock {
    pub slot: String,
    #[serde(default)]
    pub covers: Vec<String>,
    pub class: String,
    pub family: String,
    #[serde(default)]
    pub visual: u16,
    #[serde(default)]
    pub asset: Option<String>,
    #[serde(default)]
    pub hides: Vec<String>,
    #[serde(default)]
    pub hair: String,
    #[serde(default)]
    pub dyeable: bool,
    #[serde(default)]
    pub bag: u8,
    #[serde(default)]
    pub set: Option<String>,
}

/// One wearable of the shared catalog.
#[derive(Deserialize, Debug, Clone)]
pub struct WearItem {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub name_pt: Option<String>,
    #[serde(default)]
    pub description_en: Option<String>,
    #[serde(default)]
    pub description_pt: Option<String>,
    #[serde(default)]
    pub rarity: u8,
    #[serde(default)]
    pub placeholder_visual: bool,
    pub wear: WearBlock,
    /// Its ART-017 icon, `ui/field-kit/wear/<item_id>.png`.
    #[serde(skip)]
    pub icon: String,
}

impl WearItem {
    /// The `identity.bin` module id of its ART-017 mesh, when it has one.
    pub fn module(&self) -> Option<String> {
        (self.wear.visual > 0).then(|| format!("wear.{}", self.id))
    }

    pub fn hides_hair(&self) -> bool {
        self.wear.hair == "hide"
    }

    /// The slots it may be worn in, preferred first (`ring` takes either ring slot).
    pub fn slots(&self) -> Vec<u8> {
        if self.wear.slot == "ring" {
            return vec![11, 12];
        }
        slot_ordinal(&self.wear.slot).into_iter().collect()
    }

    /// Every slot it occupies when worn in `slot` (a long robe takes the legs too).
    pub fn occupies(&self, slot: u8) -> Vec<u8> {
        std::iter::once(slot)
            .chain(self.wear.covers.iter().filter_map(|key| slot_ordinal(key)))
            .collect()
    }

    /// The hidden-region bits of [`region_bit`].
    pub fn hidden_mask(&self) -> u16 {
        self.wear
            .hides
            .iter()
            .filter_map(|region| region_bit(region))
            .fold(0, |mask, bit| mask | bit)
    }
}

#[derive(Deserialize)]
struct Items {
    items: Vec<serde_json::Value>,
}

/// Every wearable, by item id and by public visual.
pub struct WearCatalog {
    pub items: Vec<WearItem>,
    by_id: HashMap<String, usize>,
    by_visual: HashMap<u16, usize>,
}

impl WearCatalog {
    fn parse(source: &str) -> Self {
        let items: Vec<WearItem> = serde_json::from_str::<Items>(source)
            .map(|all| all.items)
            .unwrap_or_default()
            .into_iter()
            .filter(|value| value.get("wear").is_some_and(|wear| !wear.is_null()))
            .filter_map(|value| serde_json::from_value::<WearItem>(value).ok())
            .filter(|item| !item.placeholder_visual)
            .map(|item| WearItem {
                icon: format!("ui/field-kit/wear/{}.png", item.id),
                ..item
            })
            .collect();
        let by_id = items
            .iter()
            .enumerate()
            .map(|(i, item)| (item.id.clone(), i))
            .collect();
        let by_visual = items
            .iter()
            .enumerate()
            .filter(|(_, item)| item.wear.visual > 0)
            .map(|(i, item)| (item.wear.visual, i))
            .collect();
        Self {
            items,
            by_id,
            by_visual,
        }
    }

    pub fn item(&self, id: &str) -> Option<&WearItem> {
        self.items.get(*self.by_id.get(id)?)
    }

    pub fn visual(&self, visual: u16) -> Option<&WearItem> {
        self.items.get(*self.by_visual.get(&visual)?)
    }
}

static WEAR: LazyLock<WearCatalog> = LazyLock::new(|| {
    WearCatalog::parse(include_str!("../../../../content/backend/items/items.json"))
});

/// The shipped wear catalog; parsed once.
pub fn wear_catalog() -> &'static WearCatalog {
    &WEAR
}

/// `WearSlot` keys in ordinal order (head 0 … utility 13).
pub const SLOT_KEYS: [&str; WEAR_SLOTS] = [
    "head",
    "chest",
    "shoulders",
    "arms",
    "hands",
    "legs",
    "feet",
    "waist",
    "back",
    "backpack",
    "amulet",
    "ring_left",
    "ring_right",
    "utility",
];

pub fn slot_ordinal(key: &str) -> Option<u8> {
    SLOT_KEYS
        .iter()
        .position(|known| *known == key)
        .and_then(|index| u8::try_from(index).ok())
}

/// ART-017 hidden regions, in `BodyRegion` order.
const REGIONS: [&str; 9] = [
    "torso",
    "belly",
    "hips",
    "upper_arms",
    "forearms",
    "hands",
    "thighs",
    "shins",
    "feet",
];

pub fn region_bit(region: &str) -> Option<u16> {
    REGIONS
        .iter()
        .position(|known| *known == region)
        .map(|index| 1 << index)
}

/// The hidden region a body joint belongs to (the ART-017 table), as a region bit.
pub fn joint_region(joint: &str) -> Option<u16> {
    let region = match joint {
        "spine_02" | "spine_03" | "clavicle_l" | "clavicle_r" => "torso",
        "spine_01" => "belly",
        "pelvis" => "hips",
        "upperarm_l" | "upperarm_r" => "upper_arms",
        "forearm_l" | "forearm_r" => "forearms",
        "thigh_l" | "thigh_r" => "thighs",
        "shin_l" | "shin_r" => "shins",
        "foot_l" | "foot_r" | "toe_l" | "toe_r" => "feet",
        _ if ["hand_", "thumb_", "index_", "middle_", "ring_", "pinky_"]
            .iter()
            .any(|prefix| joint.starts_with(prefix)) =>
        {
            "hands"
        }
        _ => return None,
    };
    region_bit(region)
}

/// The linear colour of a dye; `None` for natural (0) and unknown entries.
pub fn dye_color(dye: u8) -> Option<Color> {
    let entry = catalog().dyes.get(usize::from(dye)).filter(|_| dye > 0)?;
    entry.srgb.as_deref().map(srgb)
}

/// One slot as an attire notice names it: its public visual (0 empty) and dye.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct WornVisual {
    pub visual: u16,
    pub dye: u8,
}

/// ADR-0056: what an explorer wears, by slot, as the authority's attire notice named it. Insert
/// it with [`super::AppearanceLook`]; a change re-dresses the body.
#[derive(Component, Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Attire(pub [WornVisual; WEAR_SLOTS]);

impl Attire {
    /// From `(slot, visual, dye)` entries; unknown slots are ignored.
    pub fn from_pieces(pieces: impl IntoIterator<Item = (u8, u16, u8)>) -> Self {
        let mut attire = Self::default();
        for (slot, visual, dye) in pieces {
            if let Some(worn) = attire.0.get_mut(usize::from(slot)) {
                *worn = WornVisual { visual, dye };
            }
        }
        attire
    }

    /// The pieces this client can draw, with their dye.
    pub fn drawn(&self) -> impl Iterator<Item = (&'static WearItem, u8)> + '_ {
        self.0
            .iter()
            .filter(|worn| worn.visual > 0)
            .filter_map(|worn| Some((wear_catalog().visual(worn.visual)?, worn.dye)))
    }

    /// Whether anything visible is worn: such an explorer renders on the parametric body.
    pub fn visible(&self) -> bool {
        self.drawn().next().is_some()
    }

    /// The pieces whose module this client has (`has` names a module id): only these hide body
    /// regions or hair, so a piece that cannot be drawn never opens a hole in the body.
    fn shown<'a>(
        &'a self,
        has: &'a dyn Fn(&str) -> bool,
    ) -> impl Iterator<Item = &'static WearItem> + 'a {
        self.drawn()
            .map(|(item, _)| item)
            .filter(move |item| item.module().is_some_and(|id| has(&id)))
    }

    pub fn hidden_mask(&self, has: &dyn Fn(&str) -> bool) -> u16 {
        self.shown(has)
            .fold(0, |mask, item| mask | item.hidden_mask())
    }

    pub fn hides_hair(&self, has: &dyn Fn(&str) -> bool) -> bool {
        self.shown(has).any(WearItem::hides_hair)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn adr0056_every_visual_names_one_module_and_known_regions() {
        let wear = wear_catalog();
        assert!(wear.items.len() >= 50, "the shipped wearables load");
        let visible: Vec<_> = wear.items.iter().filter(|i| i.wear.visual > 0).collect();
        for item in &visible {
            assert_eq!(wear.visual(item.wear.visual).map(|i| &i.id), Some(&item.id));
            assert_eq!(
                item.wear.asset.as_deref(),
                Some(format!("wear_{}", item.id).as_str())
            );
            assert!(
                item.wear.hides.iter().all(|r| region_bit(r).is_some()),
                "{}",
                item.id
            );
        }
        let attire =
            Attire::from_pieces([(1, wear.item("herbalist_coat").unwrap().wear.visual, 3)]);
        assert!(attire.visible());
        assert_ne!(
            attire.hidden_mask(&|_| true) & region_bit("thighs").unwrap(),
            0
        );
        // A piece whose module this client lacks hides nothing.
        assert_eq!(attire.hidden_mask(&|_| false), 0);
        assert_eq!(joint_region("index_02_l"), region_bit("hands"));
        assert_eq!(joint_region("head"), None);
        assert!(dye_color(0).is_none() && dye_color(1).is_some());
        let coat = wear.item("herbalist_coat").unwrap();
        assert_eq!((coat.slots(), coat.occupies(1)), (vec![1], vec![1, 5]));
        let ring = wear.items.iter().find(|i| i.wear.slot == "ring").unwrap();
        assert_eq!(ring.slots(), vec![11, 12]);
        assert!(
            wear.items.iter().all(|i| !i.slots().is_empty()),
            "every kind has a slot"
        );
    }
}
