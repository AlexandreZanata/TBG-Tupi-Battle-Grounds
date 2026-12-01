//! Presentation registry schema v1: strict, bounded parsing of `assets/registry.json` (ART-011).
//!
//! This is the client half of the schema the asset factory writes. Both sides
//! are checked against the shared vectors in `tools/assets/tests/vectors/`.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use serde::Deserialize;
use serde::de::{self, Deserializer, MapAccess, SeqAccess, Visitor};

pub const SCHEMA_VERSION: u64 = 1;
pub const MAX_REGISTRY_BYTES: usize = 256 * 1024;
pub const MAX_ASSETS: usize = 1024;
pub const MAX_PATH_BYTES: usize = 128;
pub const MAX_GLB_BYTES: u64 = 8 * 1024 * 1024;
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
            }
            assets.insert(id, entry);
        }
        Ok(Self {
            revision: raw.revision,
            assets,
            retired,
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
        self.assets
            .iter()
            .find(|(_, entry)| entry.definitions.iter().any(|(k, i)| k == kind && i == id))
            .map(|(asset_id, _)| asset_id)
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

fn malformed(detail: impl Into<String>) -> RegistryError {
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

fn is_identifier(value: &str, max: usize) -> bool {
    let mut bytes = value.bytes();
    value.len() <= max
        && bytes.next().is_some_and(|first| first.is_ascii_lowercase())
        && bytes.all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'_')
}

fn is_clip_name(value: &str) -> bool {
    let mut bytes = value.bytes();
    value.len() <= 32
        && bytes.next().is_some_and(|first| first.is_ascii_uppercase())
        && bytes.all(|byte| byte.is_ascii_alphanumeric())
}

fn is_sha256(value: &str) -> bool {
    value.len() == 64
        && value
            .bytes()
            .all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'))
}

/// Mirrors the factory rule: relative, normalized, lowercase segments, no traversal.
pub fn is_safe_relative_path(value: &str) -> bool {
    let segments: Vec<&str> = value.split('/').collect();
    !value.is_empty()
        && value.len() <= MAX_PATH_BYTES
        && segments.len() >= 2
        && segments.iter().all(|segment| {
            let mut bytes = segment.bytes();
            *segment != "."
                && *segment != ".."
                && bytes
                    .next()
                    .is_some_and(|b| b.is_ascii_lowercase() || b.is_ascii_digit())
                && bytes.all(|b| {
                    b.is_ascii_lowercase() || b.is_ascii_digit() || matches!(b, b'_' | b'.' | b'-')
                })
        })
}

fn check_entry(id: &str, raw: RawEntry) -> Result<AssetEntry, RegistryError> {
    let asset_type = AssetType::parse(&raw.asset_type)
        .ok_or_else(|| malformed(format!("{id}: unknown type")))?;
    let base = format!("{}/{id}", asset_type.directory());
    let rig_ok = raw.rig.as_ref().is_none_or(|rig| is_identifier(rig, 64));
    let rig_allowed = !matches!(asset_type, AssetType::Environment | AssetType::Equipment);
    // Stand-in art may be static; final characters and creatures always carry a rig.
    let rig_missing = asset_type.needs_rig() && !raw.placeholder && raw.rig.is_none();
    if !rig_ok || rig_missing || (raw.rig.is_some() && !rig_allowed) {
        return Err(malformed(format!(
            "{id}: rig does not fit a {} asset",
            asset_type.label()
        )));
    }
    let visual_approved = match raw.visual_review.as_str() {
        "approved" => true,
        "pending" => false,
        _ => return Err(malformed(format!("{id}: unknown visual_review state"))),
    };
    if raw.license.is_empty() || raw.license.len() > 64 {
        return Err(RegistryError::new(
            "license.missing",
            format!("{id}: license is required"),
        ));
    }
    if raw.provenance.path != format!("{base}/provenance.json")
        || !is_sha256(&raw.provenance.sha256)
    {
        return Err(RegistryError::new(
            "license.missing",
            format!("{id}: provenance record"),
        ));
    }
    let lods = check_lods(id, &base, raw.lods.0)?;
    let mut definitions = Vec::new();
    for definition in raw.definitions {
        if !BINDABLE_KINDS.contains(&definition.kind.as_str()) {
            return Err(RegistryError::new(
                "registry.dangling_reference",
                format!("{id}: kind"),
            ));
        }
        definitions.push((definition.kind, definition.id));
    }
    let animations = raw.animations.0;
    if !animations
        .iter()
        .all(|(state, clip)| is_identifier(state, 32) && is_clip_name(clip))
    {
        return Err(malformed(format!("{id}: animation state or clip name")));
    }
    let locomotion = raw.locomotion_mm_per_s.0;
    if !locomotion
        .iter()
        .all(|(state, speed)| animations.contains_key(state) && (1..=20_000).contains(speed))
    {
        return Err(malformed(format!("{id}: locomotion speeds")));
    }
    let sockets = raw.sockets.0;
    if !sockets
        .iter()
        .all(|(key, node)| is_identifier(key, 32) && *node == format!("socket_{key}"))
    {
        return Err(malformed(format!("{id}: socket names")));
    }
    let attach = check_attach(id, asset_type, raw.attach)?;
    Ok(AssetEntry {
        asset_type,
        rig: raw.rig,
        placeholder: raw.placeholder,
        visual_approved,
        license: raw.license,
        provenance_path: raw.provenance.path,
        definitions,
        lods,
        animations,
        locomotion_mm_per_s: locomotion,
        sockets,
        attach,
    })
}

fn check_lods(
    id: &str,
    base: &str,
    mut raw: BTreeMap<String, RawLod>,
) -> Result<Vec<LodFile>, RegistryError> {
    let mut lods = Vec::new();
    for key in LOD_KEYS {
        let Some(lod) = raw.remove(key) else { break };
        if lod.path != format!("{base}/{key}.glb") || !is_safe_relative_path(&lod.path) {
            return Err(RegistryError::new(
                "registry.unsafe_path",
                format!("{id}: {}", lod.path),
            ));
        }
        if lod.bytes == 0 || lod.bytes > MAX_GLB_BYTES {
            return Err(RegistryError::new(
                "asset.size_exceeded",
                format!("{id}: {key} bytes"),
            ));
        }
        if lod.media_type != MEDIA_TYPE || !is_sha256(&lod.sha256) {
            return Err(malformed(format!("{id}: {key} media type or digest")));
        }
        lods.push(LodFile {
            path: lod.path,
            bytes: lod.bytes,
            sha256: lod.sha256,
            triangles: lod.triangles,
        });
    }
    if lods.is_empty() || !raw.is_empty() {
        return Err(malformed(format!(
            "{id}: lods must be contiguous from lod0"
        )));
    }
    Ok(lods)
}

fn check_attach(
    id: &str,
    asset_type: AssetType,
    raw: Option<RawAttach>,
) -> Result<Option<Attach>, RegistryError> {
    let error = || malformed(format!("{id}: attach does not fit the asset type"));
    let Some(raw) = raw else {
        return if asset_type == AssetType::Equipment {
            Err(error())
        } else {
            Ok(None)
        };
    };
    let rigs_ok = !raw.rigs.is_empty() && raw.rigs.iter().all(|rig| is_identifier(rig, 64));
    if asset_type != AssetType::Equipment || !rigs_ok {
        return Err(error());
    }
    match (raw.mode.as_str(), raw.socket) {
        ("socket", Some(socket)) if is_identifier(&socket, 32) => Ok(Some(Attach::Socket {
            socket,
            rigs: raw.rigs,
        })),
        ("skinned", None) => Ok(Some(Attach::Skinned { rigs: raw.rigs })),
        _ => Err(error()),
    }
}

#[derive(Deserialize)]
struct VersionPeek {
    schema_version: u64,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawRegistry {
    #[allow(dead_code)]
    schema_version: u64,
    revision: u64,
    assets: UniqueMap<RawEntry>,
    retired: Vec<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawEntry {
    #[serde(rename = "type")]
    asset_type: String,
    rig: Option<String>,
    placeholder: bool,
    visual_review: String,
    license: String,
    provenance: RawProvenance,
    definitions: Vec<RawDefinition>,
    lods: UniqueMap<RawLod>,
    #[serde(default)]
    animations: UniqueMap<String>,
    #[serde(default)]
    locomotion_mm_per_s: UniqueMap<u32>,
    #[serde(default)]
    sockets: UniqueMap<String>,
    attach: Option<RawAttach>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawProvenance {
    path: String,
    sha256: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawDefinition {
    kind: String,
    id: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawLod {
    path: String,
    media_type: String,
    bytes: u64,
    sha256: String,
    triangles: u32,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawAttach {
    mode: String,
    rigs: Vec<String>,
    socket: Option<String>,
}

/// A JSON object whose repeated keys are an error instead of last-wins.
struct UniqueMap<V>(BTreeMap<String, V>);

impl<V> Default for UniqueMap<V> {
    fn default() -> Self {
        Self(BTreeMap::new())
    }
}

impl<'de, V: Deserialize<'de>> Deserialize<'de> for UniqueMap<V> {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct UniqueVisitor<V>(std::marker::PhantomData<V>);

        impl<'de, V: Deserialize<'de>> Visitor<'de> for UniqueVisitor<V> {
            type Value = UniqueMap<V>;

            fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
                formatter.write_str("an object with unique keys")
            }

            fn visit_map<A: MapAccess<'de>>(self, mut access: A) -> Result<Self::Value, A::Error> {
                let mut map = BTreeMap::new();
                while let Some((key, value)) = access.next_entry::<String, V>()? {
                    if map.insert(key.clone(), value).is_some() {
                        return Err(de::Error::custom(format!("duplicate key `{key}`")));
                    }
                }
                Ok(UniqueMap(map))
            }
        }

        deserializer.deserialize_map(UniqueVisitor(std::marker::PhantomData))
    }
}

/// Accepts any JSON value but rejects a repeated key at any depth.
struct NoDuplicates;

impl<'de> Deserialize<'de> for NoDuplicates {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct Walk;

        impl<'de> Visitor<'de> for Walk {
            type Value = NoDuplicates;

            fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
                formatter.write_str("any JSON value")
            }

            fn visit_map<A: MapAccess<'de>>(self, mut access: A) -> Result<Self::Value, A::Error> {
                let mut seen = BTreeSet::new();
                while let Some(key) = access.next_key::<String>()? {
                    if !seen.insert(key.clone()) {
                        return Err(de::Error::custom(format!("duplicate key `{key}`")));
                    }
                    access.next_value::<NoDuplicates>()?;
                }
                Ok(NoDuplicates)
            }

            fn visit_seq<A: SeqAccess<'de>>(self, mut access: A) -> Result<Self::Value, A::Error> {
                while access.next_element::<NoDuplicates>()?.is_some() {}
                Ok(NoDuplicates)
            }

            fn visit_bool<E>(self, _: bool) -> Result<Self::Value, E> {
                Ok(NoDuplicates)
            }

            fn visit_i64<E>(self, _: i64) -> Result<Self::Value, E> {
                Ok(NoDuplicates)
            }

            fn visit_u64<E>(self, _: u64) -> Result<Self::Value, E> {
                Ok(NoDuplicates)
            }

            fn visit_f64<E>(self, _: f64) -> Result<Self::Value, E> {
                Ok(NoDuplicates)
            }

            fn visit_str<E>(self, _: &str) -> Result<Self::Value, E> {
                Ok(NoDuplicates)
            }

            fn visit_unit<E>(self) -> Result<Self::Value, E> {
                Ok(NoDuplicates)
            }
        }

        deserializer.deserialize_any(Walk)
    }
}
