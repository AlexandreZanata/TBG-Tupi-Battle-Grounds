//! Presentation registry schema v1: strict, bounded parsing of `assets/registry.json` (ART-011).
//!
//! This is the client half of the schema the asset factory writes. Both sides
//! are checked against the shared vectors in `tools/assets/tests/vectors/`.

mod parse_json;
mod schema;

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use parse_json::{NoDuplicates, RawRegistry, VersionPeek};
pub use schema::is_safe_relative_path;
use schema::{check_entry, is_identifier};

pub const SCHEMA_VERSION: u64 = 1;
// Matches the factory's registry_bytes: ADR-0056 raised it to 384 KiB for wear modules, ADR-0068 to
// 1 MiB for the Seamless Frontier plants, kits and ambient fauna.
pub const MAX_REGISTRY_BYTES: usize = 1024 * 1024;
pub const MAX_ASSETS: usize = 1024;
pub const MAX_PATH_BYTES: usize = 128;
// ART-010 limits any one GLB to the same 32 MiB in the factory and the runtime.
pub const MAX_GLB_BYTES: u64 = 32 * 1024 * 1024;
const MEDIA_TYPE: &str = "model/gltf-binary";
const LOD_KEYS: [&str; 4] = ["lod0", "lod1", "lod2", "lod3"];
/// `rider` is the character on foot (ADR-0027).
const BINDABLE_KINDS: [&str; 4] = ["creature", "mount", "region", "rider"];

/// Why a registry was rejected. `class` matches the factory's finding codes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RegistryError {
    pub class: &'static str,
    pub detail: String,
}

impl RegistryError {
    fn new(class: &'static str, detail: impl Into<String>) -> Self {
        Self {
            class,
            detail: detail.into(),
        }
    }
}

impl fmt::Display for RegistryError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}: {}", self.class, self.detail)
    }
}

impl std::error::Error for RegistryError {}

/// A stable asset identifier: `[a-z][a-z0-9_]{0,63}`.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct AssetId(String);

impl AssetId {
    pub fn parse(value: &str) -> Option<Self> {
        is_identifier(value, 64).then(|| Self(value.to_owned()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for AssetId {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AssetType {
    Character,
    Creature,
    Environment,
    Equipment,
    Fixture,
}

impl AssetType {
    fn parse(value: &str) -> Option<Self> {
        Some(match value {
            "character" => Self::Character,
            "creature" => Self::Creature,
            "environment" => Self::Environment,
            "equipment" => Self::Equipment,
            "fixture" => Self::Fixture,
            _ => return None,
        })
    }

    pub fn directory(self) -> &'static str {
        match self {
            Self::Character => "characters",
            Self::Creature => "creatures",
            Self::Environment => "environment",
            Self::Equipment => "equipment",
            Self::Fixture => "fixtures",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Character => "character",
            Self::Creature => "creature",
            Self::Environment => "environment",
            Self::Equipment => "equipment",
            Self::Fixture => "fixture",
        }
    }

    fn needs_rig(self) -> bool {
        matches!(self, Self::Character | Self::Creature)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LodFile {
    pub path: String,
    pub bytes: u64,
    pub sha256: String,
    /// Triangle count recorded by the factory; an estimate until the renderer observes it.
    pub triangles: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Attach {
    Socket { socket: String, rigs: Vec<String> },
    Skinned { rigs: Vec<String> },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AssetEntry {
    pub asset_type: AssetType,
    pub rig: Option<String>,
    pub placeholder: bool,
    pub visual_approved: bool,
    pub license: String,
    pub provenance_path: String,
    /// Gameplay definitions this asset presents, as `(kind, id)` (C014-I06).
    pub definitions: Vec<(String, String)>,
    pub lods: Vec<LodFile>,
    /// Animation state key to clip name inside the GLB.
    pub animations: BTreeMap<String, String>,
    pub locomotion_mm_per_s: BTreeMap<String, u32>,
    /// Logical socket key to node name.
    pub sockets: BTreeMap<String, String>,
    pub attach: Option<Attach>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Registry {
    pub revision: u64,
    assets: BTreeMap<AssetId, AssetEntry>,
    retired: BTreeSet<String>,
    /// The asset presenting each definition, by kind then id. Parsing refuses a definition bound
    /// twice, so this is the one entry a scan of `assets` would find; avatars look it up every frame.
    presenting: BTreeMap<String, BTreeMap<String, AssetId>>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AttachError {
    UnknownAsset,
    NotAttachable,
    IncompatibleRig,
    WrongSocket,
    MissingSocket,
}

impl Registry {
    /// Validates the whole document before exposing any entry (ART-011-I09).
    pub fn parse(bytes: &[u8]) -> Result<Self, RegistryError> {
        if bytes.len() > MAX_REGISTRY_BYTES {
            return Err(RegistryError::new(
                "json.too_large",
                "registry exceeds its byte limit",
            ));
        }
        if !bytes.is_ascii() {
            return Err(RegistryError::new(
                "json.malformed",
                "registry must be ASCII",
            ));
        }
        // Same order as the factory: syntax and duplicate keys first, then the version.
        serde_json::from_slice::<NoDuplicates>(bytes)
            .map_err(|error| RegistryError::new("json.malformed", error.to_string()))?;
        let peek: VersionPeek = serde_json::from_slice(bytes).map_err(classify)?;
        if peek.schema_version != SCHEMA_VERSION {
            return Err(RegistryError::new(
                "registry.unsupported_version",
                format!("schema_version {} is not supported", peek.schema_version),
            ));
        }
        let raw: RawRegistry = serde_json::from_slice(bytes).map_err(classify)?;
        if raw.revision < 1 || raw.assets.0.len() > MAX_ASSETS {
            return Err(malformed("revision must be positive and assets bounded"));
        }
        let retired: BTreeSet<String> = raw.retired.iter().cloned().collect();
        if retired.len() != raw.retired.len()
            || !raw.retired.is_sorted()
            || !raw.retired.iter().all(|id| is_identifier(id, 64))
        {
            return Err(malformed(
                "retired must be a sorted list of unique asset IDs",
            ));
        }
        let mut assets = BTreeMap::new();
        let mut bound = BTreeSet::new();
        let mut presenting: BTreeMap<String, BTreeMap<String, AssetId>> = BTreeMap::new();
        for (key, entry) in raw.assets.0 {
            let id = AssetId::parse(&key)
                .ok_or_else(|| RegistryError::new("registry.invalid_id", key.clone()))?;
            if retired.contains(&key) {
                return Err(RegistryError::new("registry.retired_id", key));
            }
            let entry = check_entry(&key, entry)?;
            for definition in &entry.definitions {
                if !bound.insert(definition.clone()) {
                    return Err(RegistryError::new(
                        "registry.dangling_reference",
                        format!("{} {} is bound twice", definition.0, definition.1),
                    ));
                }
                presenting
                    .entry(definition.0.clone())
                    .or_default()
                    .insert(definition.1.clone(), id.clone());
            }
            assets.insert(id, entry);
        }
        Ok(Self {
            revision: raw.revision,
            assets,
            retired,
            presenting,
        })
    }

    pub fn get(&self, id: &AssetId) -> Option<&AssetEntry> {
        self.assets.get(id)
    }

    pub fn ids(&self) -> impl Iterator<Item = &AssetId> {
        self.assets.keys()
    }

    pub fn len(&self) -> usize {
        self.assets.len()
    }

    pub fn is_empty(&self) -> bool {
        self.assets.is_empty()
    }

    /// The asset bound to a gameplay definition, if any (C014-I06).
    pub fn presenting(&self, kind: &str, id: &str) -> Option<&AssetId> {
        self.presenting.get(kind)?.get(id)
    }

    /// Whether `equipment` may be attached to `owner` at `socket` (ART-008-I02).
    pub fn check_attachment(
        &self,
        owner: &AssetId,
        socket: &str,
        equipment: &AssetId,
    ) -> Result<(), AttachError> {
        let owner = self.get(owner).ok_or(AttachError::UnknownAsset)?;
        let equipment = self.get(equipment).ok_or(AttachError::UnknownAsset)?;
        let Some(Attach::Socket { socket: slot, rigs }) = &equipment.attach else {
            return Err(AttachError::NotAttachable);
        };
        if !owner.rig.as_ref().is_some_and(|rig| rigs.contains(rig)) {
            return Err(AttachError::IncompatibleRig);
        }
        if slot != socket {
            return Err(AttachError::WrongSocket);
        }
        if !owner.sockets.contains_key(socket) {
            return Err(AttachError::MissingSocket);
        }
        Ok(())
    }
}

pub(super) fn malformed(detail: impl Into<String>) -> RegistryError {
    RegistryError::new("registry.malformed", detail)
}

fn classify(error: serde_json::Error) -> RegistryError {
    let text = error.to_string();
    let class = if text.contains("duplicate") || error.is_syntax() || error.is_eof() {
        "json.malformed"
    } else if text.contains("unknown field") || text.contains("missing field") {
        "registry.unknown_field"
    } else {
        "registry.malformed"
    };
    RegistryError::new(class, text)
}
