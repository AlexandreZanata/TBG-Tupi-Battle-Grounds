//! `--wear`: dresses lab instances of the parametric family in ADR-0048 pieces, one set or item
//! list for every instance or a different set and dye each, for captures and crowd runs.

use bevy::prelude::*;

use crate::appearance::{
    Attire,
    wear::{WearItem, wear_catalog},
};

/// The seven sets, in the order `varied:SEED` deals them.
const SETS: [&str; 7] = [
    "explorer",
    "hunter",
    "herbalist",
    "guardian",
    "ancestral_bone",
    "colossus",
    "war",
];

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LabWear {
    /// Every instance wears these items at their preferred slots, in this dye.
    Items(Vec<String>, u8),
    /// Instance `i` wears set `(seed + i) % 7` in dye `(seed + i) % dyes`.
    Varied(u32),
}

fn set_items(set: &str) -> Vec<String> {
    wear_catalog()
        .items
        .iter()
        .filter(|item| item.wear.set.as_deref() == Some(set))
        .map(|item| item.id.clone())
        .collect()
}

impl LabWear {
    /// `set:NAME[@DYE]`, `items:A,B,…[@DYE]` or `varied:SEED`.
    pub fn parse(text: &str) -> Result<Self, String> {
        if let Some(seed) = text.strip_prefix("varied:") {
            return seed
                .parse()
                .map(Self::Varied)
                .map_err(|_| "varied:SEED expects a number".to_owned());
        }
        let (body, dye) = match text.split_once('@') {
            Some((body, dye)) => (body, dye.parse().map_err(|_| "@DYE expects a number")?),
            None => (text, 0),
        };
        let items = if let Some(set) = body.strip_prefix("set:") {
            set_items(set)
        } else if let Some(list) = body.strip_prefix("items:") {
            list.split(',').map(str::to_owned).collect()
        } else {
            return Err("--wear expects set:NAME, items:A,B or varied:SEED".to_owned());
        };
        if items.is_empty() {
            return Err(format!("--wear {body}: no such set"));
        }
        if let Some(unknown) = items.iter().find(|id| wear_catalog().item(id).is_none()) {
            return Err(format!("--wear: {unknown} is not a wearable"));
        }
        Ok(Self::Items(items, dye))
    }

    /// What instance `index` wears.
    pub fn attire(&self, index: usize) -> Attire {
        let (items, dye) = match self {
            Self::Items(items, dye) => (items.clone(), *dye),
            Self::Varied(seed) => {
                let turn = (*seed as usize).wrapping_add(index);
                let dyes = crate::appearance::catalog::catalog().dyes.len().max(1);
                let dye = u8::try_from(turn % dyes).unwrap_or(0);
                (set_items(SETS[turn % SETS.len()]), dye)
            }
        };
        let piece = |item: &WearItem| {
            let slot = *item.slots().first()?;
            let dye = if item.wear.dyeable { dye } else { 0 };
            Some((slot, item.wear.visual, dye))
        };
        Attire::from_pieces(
            items
                .iter()
                .filter_map(|id| wear_catalog().item(id))
                .filter_map(piece),
        )
    }
}

/// Puts the pieces on a freshly spawned instance, before its scene binds.
pub(super) fn dress(commands: &mut Commands, entity: Entity, wear: Option<&LabWear>, index: usize) {
    if let Some(wear) = wear {
        commands.entity(entity).insert(wear.attire(index));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn adr0048_lab_wear_parses_sets_items_and_varied_crowds() {
        let hunter = LabWear::parse("set:hunter@2").unwrap();
        let attire = hunter.attire(0);
        assert_eq!(attire.drawn().count(), 6, "the whole hunter set is visible");
        assert!(LabWear::parse("set:nobody").is_err());
        assert!(LabWear::parse("items:explorer_tunic,nope").is_err());
        let varied = LabWear::parse("varied:3").unwrap();
        assert_ne!(varied.attire(0), varied.attire(1));
        assert_eq!(varied.attire(4), varied.attire(4));
    }
}
