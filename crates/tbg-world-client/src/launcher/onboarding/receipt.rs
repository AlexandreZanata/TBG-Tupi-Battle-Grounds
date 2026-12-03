//! Bounded parsing of the server's onboarding state and receipt. The seed is never sent.

use crate::launcher::form::look_index;
use serde_json::Value;

/// What the account service reports about the signed-in explorer.
pub(in crate::launcher) enum Status {
    Required,
    Completed(Option<Receipt>),
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(in crate::launcher) enum Rarity {
    Common,
    Uncommon,
    Rare,
    Legendary,
    Mythic,
}
impl Rarity {
    fn from_key(key: &str) -> Option<Self> {
        Some(match key {
            "common" => Self::Common,
            "uncommon" => Self::Uncommon,
            "rare" => Self::Rare,
            "legendary" => Self::Legendary,
            "mythic" => Self::Mythic,
            _ => return None,
        })
    }
}

/// The authority-computed starter dinosaur, weapon and human, as the server stored them.
pub(in crate::launcher) struct Receipt {
    pub(in crate::launcher) instance: String,
    pub(in crate::launcher) mount: String,
    pub(in crate::launcher) weapon: String,
    /// Index into the launcher's appearance list; unknown ids keep the current selection.
    pub(in crate::launcher) appearance: Option<usize>,
    /// Vitality, strength, resistance and agility, each 0..=100.
    pub(in crate::launcher) genes: [u8; 4],
    pub(in crate::launcher) quality_bps: u16,
    pub(in crate::launcher) rarity: Rarity,
    pub(in crate::launcher) level: u16,
    pub(in crate::launcher) max_hp: u32,
    pub(in crate::launcher) damage: u32,
    pub(in crate::launcher) defense: u32,
    pub(in crate::launcher) step_cm: u32,
}

pub(in crate::launcher) fn status(data: &Value) -> Option<Status> {
    match data["state"].as_str()? {
        "required" => Some(Status::Required),
        "completed" if data["receipt"].is_null() => Some(Status::Completed(None)),
        "completed" => Some(Status::Completed(Some(receipt(&data["receipt"])?))),
        _ => None,
    }
}

fn key(value: &Value) -> Option<String> {
    value
        .as_str()
        .filter(|s| (1..=64).contains(&s.len()) && s.bytes().all(|b| b.is_ascii_graphic()))
        .map(str::to_owned)
}
fn number<T: TryFrom<u64>>(value: &Value) -> Option<T> {
    T::try_from(value.as_u64()?).ok()
}
fn genes(value: &Value) -> Option<[u8; 4]> {
    let list = value.as_array().filter(|list| list.len() == 4)?;
    let mut genes = [0; 4];
    for (gene, raw) in genes.iter_mut().zip(list) {
        *gene = number::<u8>(raw).filter(|v| *v <= 100)?;
    }
    Some(genes)
}
fn receipt(r: &Value) -> Option<Receipt> {
    let instance = r["instance"]
        .as_str()
        .filter(|s| super::character::valid(s))?;
    Some(Receipt {
        instance: instance.to_owned(),
        mount: key(&r["mount"])?,
        weapon: key(&r["weapon"])?,
        appearance: r["appearance"].as_str().and_then(look_index),
        genes: genes(&r["genes"])?,
        quality_bps: number::<u16>(&r["quality_bps"]).filter(|v| *v <= 10_000)?,
        rarity: Rarity::from_key(r["rarity"].as_str()?)?,
        level: number(&r["level"])?,
        max_hp: number(&r["max_hp"])?,
        damage: number(&r["damage"])?,
        defense: number(&r["defense"])?,
        step_cm: number(&r["step_cm"])?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn onboarding_receipt_is_read_exactly_and_rejects_out_of_range_genes() {
        let mut reply = json!({"state":"completed","receipt":{
            "instance":"1042","mount":"starter-mount","weapon":"arco-explorador",
            "appearance":"relic_scout","genes":[74,58,82,65],"quality_bps":6975,
            "rarity":"rare","level":1,"max_hp":107,"damage":10,"defense":4,"step_cm":15}});
        let Some(Status::Completed(Some(r))) = status(&reply) else {
            panic!("a complete receipt must parse");
        };
        assert_eq!((r.instance.as_str(), r.appearance), ("1042", Some(2)));
        assert_eq!(
            (r.genes, r.quality_bps, r.rarity),
            ([74, 58, 82, 65], 6975, Rarity::Rare)
        );
        reply["receipt"]["genes"][1] = json!(101);
        assert!(status(&reply).is_none());
        assert!(matches!(
            status(&json!({"state":"required","receipt":null})),
            Some(Status::Required)
        ));
        assert!(status(&json!({"state":"other"})).is_none());
    }
}
