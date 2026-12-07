//! Manifest parsing, SHA-256 verification, and bounded JSON decoding for catalog files.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::marker::PhantomData;

use serde::de::{self, IgnoredAny, SeqAccess, Visitor};
use serde::{Deserialize, Deserializer};
use sha2::{Digest, Sha256};

use super::appearance::AppearanceDefinition;
use crate::climate::ClimateConfig;

use super::definition::{
    AttackDefinition, CreatureDefinition, MountDefinition, RegionSource, RewardDefinition,
};
use super::genetics::{GeneticsDefinition, OnboardingDefinition};
use super::lawless::LawlessConfig;
use super::physics::PhysicsDefinition;
use super::{
    CatalogDigest, CatalogError, CatalogErrorClass, ContentFile, ContentId, DefinitionKind,
    MAX_MANIFEST_BYTES, MAX_MANIFEST_ENTRIES, MAX_PATH_BYTES, SCHEMA_VERSION,
    definition_byte_limit, valid_key,
};

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Manifest {
    pub(super) schema_version: u16,
    pub(super) revision: u32,
    #[serde(deserialize_with = "limited_vec::<_, _, MAX_MANIFEST_ENTRIES>")]
    pub(super) entries: Vec<ManifestEntry>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct ManifestEntry {
    pub(super) path: String,
    pub(super) kind: DefinitionKind,
    pub(super) id: String,
    pub(super) sha256: String,
}

impl ManifestEntry {
    fn id(&self) -> ContentId<'_> {
        ContentId {
            kind: self.kind,
            key: &self.id,
        }
    }

    pub(super) fn error(&self, class: CatalogErrorClass, field: &'static str) -> CatalogError {
        CatalogError::for_definition(class, field, &self.id)
    }
}

pub(super) fn parse_manifest(bytes: &[u8]) -> Result<Manifest, CatalogError> {
    if bytes.len() > MAX_MANIFEST_BYTES {
        return Err(CatalogError::new(CatalogErrorClass::SizeLimit, "catalog"));
    }
    let manifest = serde_json::from_slice(bytes)
        .map_err(|_| CatalogError::new(CatalogErrorClass::InvalidJson, "catalog"))?;
    validate_manifest(&manifest)?;
    Ok(manifest)
}

fn validate_manifest(manifest: &Manifest) -> Result<(), CatalogError> {
    use CatalogErrorClass as Error;

    if manifest.schema_version != SCHEMA_VERSION {
        return Err(CatalogError::new(
            Error::UnsupportedSchema,
            "schema_version",
        ));
    }
    if manifest.revision == 0 {
        return Err(CatalogError::new(Error::InvalidDefinition, "revision"));
    }

    let mut paths = BTreeSet::new();
    let mut ids = BTreeSet::new();
    for entry in &manifest.entries {
        if !valid_key(&entry.id) {
            return Err(CatalogError::new(Error::InvalidKey, "id"));
        }
        if !valid_relative_path(&entry.path) {
            return Err(entry.error(Error::UnsafePath, "path"));
        }
        if !paths.insert(entry.path.as_str()) {
            return Err(entry.error(Error::DuplicatePath, "path"));
        }
        if !ids.insert(entry.id()) {
            return Err(entry.error(Error::DuplicateDefinition, "id"));
        }
    }

    let (mut attacks, mut creatures, mut mounts, mut regions, mut rewards, mut riders) =
        (0usize, 0usize, 0usize, 0usize, 0usize, 0usize);
    let (mut genetics, mut onboarding, mut physics, mut appearance, mut climates, mut lawless) =
        (0usize, 0usize, 0usize, 0usize, 0usize, 0usize);
    for entry in &manifest.entries {
        match entry.kind {
            DefinitionKind::Appearance => appearance += 1,
            DefinitionKind::Attack => attacks += 1,
            DefinitionKind::Climate => climates += 1,
            DefinitionKind::Creature => creatures += 1,
            DefinitionKind::Lawless => lawless += 1,
            DefinitionKind::Mount => mounts += 1,
            DefinitionKind::Region => regions += 1,
            DefinitionKind::Reward => rewards += 1,
            DefinitionKind::Genetics => genetics += 1,
            DefinitionKind::Onboarding => onboarding += 1,
            DefinitionKind::Physics => physics += 1,
            DefinitionKind::Rider | DefinitionKind::Farmer => riders += 1,
        }
    }
    if attacks != 1
        || creatures != 1
        || mounts != 1
        || regions < 2
        || rewards != 1
        || riders != 0
        || genetics > 1
        || onboarding > 1
        || physics > 1
        || appearance > 1
        || climates > 1
        || lawless > 1
    {
        return Err(CatalogError::new(Error::InvalidTopology, "entries"));
    }
    if manifest
        .entries
        .windows(2)
        .any(|pair| pair[0].id() >= pair[1].id())
    {
        return Err(CatalogError::new(Error::InvalidManifestOrder, "entries"));
    }
    Ok(())
}

pub(super) fn verify_files<'a>(
    manifest: &Manifest,
    files: &[ContentFile<'a>],
) -> Result<Vec<&'a [u8]>, CatalogError> {
    use CatalogErrorClass as Error;

    let mut supplied = BTreeMap::new();
    for file in files {
        if !valid_relative_path(file.path) {
            return Err(CatalogError::new(Error::UnsafePath, "files.path"));
        }
        if file.bytes.len() > definition_byte_limit(file.path) {
            return Err(CatalogError::new(Error::SizeLimit, "files.bytes"));
        }
        if supplied.insert(file.path, file.bytes).is_some() {
            return Err(CatalogError::new(Error::DuplicatePath, "files.path"));
        }
    }

    manifest
        .entries
        .iter()
        .map(|entry| {
            let bytes = supplied
                .get(entry.path.as_str())
                .copied()
                .ok_or_else(|| entry.error(Error::MissingFile, "path"))?;
            let expected = parse_digest(&entry.sha256)
                .ok_or_else(|| entry.error(Error::InvalidDefinition, "sha256"))?;
            if sha256(bytes) != expected {
                return Err(entry.error(Error::HashMismatch, "sha256"));
            }
            Ok(bytes)
        })
        .collect()
}

pub(super) fn sha256(bytes: &[u8]) -> CatalogDigest {
    Sha256::digest(bytes).into()
}

fn parse_digest(hex: &str) -> Option<CatalogDigest> {
    fn nibble(byte: u8) -> Option<u8> {
        match byte {
            b'0'..=b'9' => Some(byte - b'0'),
            b'a'..=b'f' => Some(byte - b'a' + 10),
            _ => None,
        }
    }

    if hex.len() != 64 {
        return None;
    }
    let mut digest = [0; 32];
    for (index, pair) in hex.as_bytes().chunks_exact(2).enumerate() {
        digest[index] = nibble(pair[0])? * 16 + nibble(pair[1])?;
    }
    Some(digest)
}

fn valid_relative_path(path: &str) -> bool {
    path.len() <= MAX_PATH_BYTES
        && path.ends_with(".json")
        && path.split('/').all(|component| {
            !component.is_empty()
                && component != "."
                && component != ".."
                && component.bytes().all(|byte| {
                    byte.is_ascii_lowercase()
                        || byte.is_ascii_digit()
                        || matches!(byte, b'.' | b'_' | b'-')
                })
        })
}

pub(super) trait DefinitionHeader {
    fn schema_version(&self) -> u16;
    fn definition_key(&self) -> &str;
}

macro_rules! definition_headers {
    ($($definition:ty),+ $(,)?) => {
        $(impl DefinitionHeader for $definition {
            fn schema_version(&self) -> u16 {
                self.schema_version
            }
            fn definition_key(&self) -> &str {
                &self.id
            }
        })+
    };
}

definition_headers!(
    RegionSource,
    MountDefinition,
    CreatureDefinition,
    AttackDefinition,
    ClimateConfig,
    RewardDefinition,
    GeneticsDefinition,
    OnboardingDefinition,
    PhysicsDefinition,
    AppearanceDefinition,
    LawlessConfig
);

pub(super) fn read_definition<T: for<'de> Deserialize<'de> + DefinitionHeader>(
    entry: &ManifestEntry,
    bytes: &[u8],
) -> Result<T, CatalogError> {
    let definition: T = serde_json::from_slice(bytes)
        .map_err(|_| entry.error(CatalogErrorClass::InvalidJson, "definition"))?;
    if definition.schema_version() != SCHEMA_VERSION {
        return Err(entry.error(CatalogErrorClass::UnsupportedSchema, "schema_version"));
    }
    if definition.definition_key() != entry.id {
        return Err(entry.error(CatalogErrorClass::InvalidDefinition, "id"));
    }
    Ok(definition)
}

pub(super) fn limited_vec<'de, D, T, const LIMIT: usize>(
    deserializer: D,
) -> Result<Vec<T>, D::Error>
where
    D: Deserializer<'de>,
    T: Deserialize<'de>,
{
    struct Limited<T, const LIMIT: usize>(PhantomData<T>);
    impl<'de, T: Deserialize<'de>, const LIMIT: usize> Visitor<'de> for Limited<T, LIMIT> {
        type Value = Vec<T>;

        fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
            write!(formatter, "an array with at most {LIMIT} elements")
        }

        fn visit_seq<S: SeqAccess<'de>>(self, mut sequence: S) -> Result<Vec<T>, S::Error> {
            let mut values = Vec::new();
            while values.len() < LIMIT {
                let Some(value) = sequence.next_element()? else {
                    return Ok(values);
                };
                values.push(value);
            }
            if sequence.next_element::<IgnoredAny>()?.is_some() {
                return Err(de::Error::invalid_length(LIMIT + 1, &self));
            }
            Ok(values)
        }
    }

    deserializer.deserialize_seq(Limited::<T, LIMIT>(PhantomData))
}
