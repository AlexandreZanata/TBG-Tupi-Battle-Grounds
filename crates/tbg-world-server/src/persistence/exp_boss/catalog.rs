//! Validate declarative boss definitions and pin their exact contents at admission.

use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, fs, path::Path};
use tbg_world_backend::{
    content::ContentManifest,
    ids::{hex_encode, sha256_bytes},
};
use tbg_world_core::{BossRules, Position};

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Definition {
    pub id: String,
    pub revision: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bundle_revision: Option<u32>,
    pub name_pt_br: String,
    pub name_en_us: String,
    pub anatomical_family: String,
    pub visual_asset_id: String,
    pub placeholder_catalog_key: String,
    pub visual_scale_permille: u16,
    pub region: String,
    pub home: Position,
    pub rules: BossRules,
    pub reward: Reward,
    pub ground_loot: DropRules,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Reward {
    pub currency_id: String,
    pub pool: u64,
    pub distribution: String,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct DropRules {
    pub min_drops: u16,
    pub max_drops: u16,
    pub scatter_radius_cm: i32,
    pub minimum_spacing_cm: i32,
    pub lifetime_seconds: i32,
    pub items: Vec<String>,
}

impl Definition {
    pub fn valid(&self) -> bool {
        self.revision > 0
            && valid_key(&self.id)
            && valid_key(&self.anatomical_family)
            && valid_key(&self.visual_asset_id)
            && valid_name(&self.name_pt_br)
            && valid_name(&self.name_en_us)
            && (1_000..=5_000).contains(&self.visual_scale_permille)
            && self.rules.valid()
            && self.reward.currency_id == "tupi_coin"
            && self.reward.distribution == "proportional_effective_damage"
            && (1..=1_000_000).contains(&self.reward.pool)
            && self.ground_loot.valid()
    }
}

impl DropRules {
    fn valid(&self) -> bool {
        (1..=40).contains(&self.min_drops)
            && (self.min_drops..=40).contains(&self.max_drops)
            && (250..=2_000).contains(&self.scatter_radius_cm)
            && (100..=500).contains(&self.minimum_spacing_cm)
            && (10..=600).contains(&self.lifetime_seconds)
            && (1..=16).contains(&self.items.len())
            && self.items.iter().all(|item| valid_key(item))
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) struct Revision {
    pub number: u32,
    pub sha256: [u8; 32],
}

pub(crate) struct Bundle {
    pub revision: Revision,
    pub definitions: BTreeMap<String, Definition>,
}

pub(crate) fn load(root: &Path) -> Option<Bundle> {
    let backend = root.join("backend");
    let manifest_bytes = fs::read(backend.join("manifest.json")).ok()?;
    let manifest: ContentManifest = serde_json::from_slice(&manifest_bytes).ok()?;
    let revision = Revision {
        number: manifest.revision,
        sha256: sha256_bytes(&manifest_bytes),
    };
    if manifest.schema_version != 1 {
        return None;
    }
    let mut definitions = BTreeMap::new();
    for entry in manifest
        .files
        .into_iter()
        .filter(|entry| entry.path.starts_with("world_bosses/"))
    {
        let name = entry
            .path
            .strip_prefix("world_bosses/")?
            .strip_suffix(".json")?;
        if !valid_key(name) || entry.bytes > 16_384 || definitions.len() >= 32 {
            return None;
        }
        let file = backend.join(&entry.path);
        if file.metadata().ok()?.len() != entry.bytes as u64 {
            return None;
        }
        let bytes = fs::read(file).ok()?;
        if bytes.len() != entry.bytes || hex_encode(&sha256_bytes(&bytes)) != entry.sha256 {
            return None;
        }
        let mut definition: Definition = serde_json::from_slice(&bytes).ok()?;
        definition.bundle_revision = Some(revision.number);
        if !definition.valid()
            || definition.id != name
            || definitions.insert(name.to_owned(), definition).is_some()
        {
            return None;
        }
    }
    Some(Bundle {
        revision,
        definitions,
    })
}

fn valid_key(value: &str) -> bool {
    value.as_bytes().first().is_some_and(u8::is_ascii_lowercase)
        && value.len() <= 64
        && value
            .bytes()
            .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'_')
}

fn valid_name(value: &str) -> bool {
    !value.is_empty() && value.len() <= 80 && !value.chars().any(char::is_control)
}
