//! Pure loading and validation of the versioned Origins gameplay catalog.

mod definition;
mod fauna;
mod geometry;
mod validate;
mod validate_fauna;

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::marker::PhantomData;

use serde::de::{self, IgnoredAny, SeqAccess, Visitor};
use serde::{Deserialize, Deserializer};
use sha2::{Digest, Sha256};

pub use definition::{
    AttackDefinition, AttackTuning, CreatureDefinition, CreatureTuning, EvolutionStage,
    MountDefinition, PassageDefinition, RegionDefinition, RewardDefinition, RiderDefinition,
    WeaponDefinition,
};
pub use fauna::{
    FaunaAttack, FaunaCharge, FaunaTuning, Resident, SpeciesDefinition, Temperament,
    TerritoryDefinition,
};
pub use geometry::Bounds;

use definition::RegionSource;
use validate::validate_definitions;

pub const MAX_MANIFEST_BYTES: usize = 256 * 1024;
pub const MAX_DEFINITION_BYTES: usize = 16 * 1024;
pub const MANIFEST_PATH: &str = "catalog.json";

const SCHEMA_VERSION: u16 = 1;
const PREVIEW_DEFINITION_COUNT: usize = 6;
pub const MAX_MANIFEST_ENTRIES: usize = 64;
const MAX_PATH_BYTES: usize = 128;

pub type CatalogDigest = [u8; 32];

/// The caller supplies exact, in-bundle bytes rather than filesystem paths.
#[derive(Clone, Copy, Debug)]
pub struct ContentFile<'a> {
    pub path: &'a str,
    pub bytes: &'a [u8],
}

/// The enum order is the canonical ASCII order of the kind names in schema 1.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq, PartialOrd, Ord)]
#[serde(rename_all = "snake_case")]
pub enum DefinitionKind {
    Attack,
    Creature,
    Mount,
    Region,
    Reward,
    /// The character on foot (ADR-0027); never a manifest entry.
    Rider,
}

/// The durable identity is the kind together with the stable key.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct ContentId<'a> {
    pub kind: DefinitionKind,
    pub key: &'a str,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CatalogErrorClass {
    SizeLimit,
    InvalidJson,
    UnsupportedSchema,
    InvalidKey,
    UnsafePath,
    DuplicateDefinition,
    DuplicatePath,
    MissingFile,
    InvalidManifestOrder,
    HashMismatch,
    InvalidDefinition,
    InvalidReference,
    InvalidGeometry,
    InvalidTopology,
    InvalidTuning,
}

/// Diagnostics carry a stable field name and, after identity validation, its key.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CatalogError {
    pub class: CatalogErrorClass,
    pub field: &'static str,
    pub definition_key: Option<String>,
}

impl CatalogError {
    fn new(class: CatalogErrorClass, field: &'static str) -> Self {
        Self {
            class,
            field,
            definition_key: None,
        }
    }

    fn for_definition(class: CatalogErrorClass, field: &'static str, key: &str) -> Self {
        Self {
            class,
            field,
            definition_key: Some(key.to_owned()),
        }
    }
}

impl fmt::Display for CatalogError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:?} in {}", self.class, self.field)?;
        if let Some(key) = &self.definition_key {
            write!(f, " for {key}")?;
        }
        Ok(())
    }
}

impl std::error::Error for CatalogError {}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Manifest {
    schema_version: u16,
    revision: u32,
    #[serde(deserialize_with = "limited_vec::<_, _, MAX_MANIFEST_ENTRIES>")]
    entries: Vec<ManifestEntry>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct ManifestEntry {
    path: String,
    kind: DefinitionKind,
    id: String,
    sha256: String,
}

impl ManifestEntry {
    fn id(&self) -> ContentId<'_> {
        ContentId {
            kind: self.kind,
            key: &self.id,
        }
    }

    fn error(&self, class: CatalogErrorClass, field: &'static str) -> CatalogError {
        CatalogError::for_definition(class, field, &self.id)
    }
}

/// An immutable, fully validated schema-1 Preview registry.
#[derive(Debug)]
pub struct Catalog {
    digest: CatalogDigest,
    revision: u32,
    regions: Vec<RegionDefinition>,
    mount: MountDefinition,
    creature: CreatureDefinition,
    attack: AttackDefinition,
    reward: RewardDefinition,
    public: Vec<(DefinitionKind, String)>,
}

impl Catalog {
    /// Lets a trusted file adapter read only paths from a checked manifest (content-driven regions).
    pub fn all_definition_paths(manifest_bytes: &[u8]) -> Result<Vec<String>, CatalogError> {
        Ok(parse_manifest(manifest_bytes)?
            .entries
            .into_iter()
            .map(|entry| entry.path)
            .collect())
    }

    /// Fixed-size preview helper for the baseline 6-definition catalog.
    pub fn definition_paths(
        manifest_bytes: &[u8],
    ) -> Result<[String; PREVIEW_DEFINITION_COUNT], CatalogError> {
        Self::all_definition_paths(manifest_bytes)?
            .try_into()
            .map_err(|_| CatalogError::new(CatalogErrorClass::InvalidTopology, "entries"))
    }

    pub fn load(manifest_bytes: &[u8], files: &[ContentFile<'_>]) -> Result<Self, CatalogError> {
        if files.len() > MAX_MANIFEST_ENTRIES {
            return Err(CatalogError::new(CatalogErrorClass::SizeLimit, "files"));
        }
        let manifest = parse_manifest(manifest_bytes)?;
        if files.len() > manifest.entries.len() {
            return Err(CatalogError::new(CatalogErrorClass::SizeLimit, "files"));
        }
        let verified = verify_files(&manifest, files)?;

        let mut regions = Vec::with_capacity(manifest.entries.len().saturating_sub(4));
        let mut mount = None;
        let mut creature = None;
        let mut attack = None;
        let mut reward = None;

        for (entry, bytes) in manifest.entries.iter().zip(verified) {
            match entry.kind {
                DefinitionKind::Region => {
                    regions.push(read_definition::<RegionSource>(entry, bytes)?)
                }
                DefinitionKind::Mount => {
                    mount = Some(read_definition::<MountDefinition>(entry, bytes)?)
                }
                DefinitionKind::Creature => {
                    creature = Some(read_definition::<CreatureDefinition>(entry, bytes)?)
                }
                DefinitionKind::Attack => {
                    attack = Some(read_definition::<AttackDefinition>(entry, bytes)?)
                }
                DefinitionKind::Reward => {
                    reward = Some(read_definition::<RewardDefinition>(entry, bytes)?)
                }
                // The manifest check admits no rider entry; it lives in the mount.
                DefinitionKind::Rider => {
                    return Err(entry.error(CatalogErrorClass::InvalidTopology, "kind"));
                }
            }
        }
        let (Some(mount), Some(creature), Some(attack), Some(reward)) =
            (mount, creature, attack, reward)
        else {
            return Err(CatalogError::new(
                CatalogErrorClass::InvalidTopology,
                "entries",
            ));
        };
        let regions = validate_definitions(regions, &mount, &creature, &attack, &reward)?;
        let public = public_definitions(&creature, &mount, &regions);

        Ok(Self {
            digest: sha256(manifest_bytes),
            revision: manifest.revision,
            regions,
            mount,
            creature,
            attack,
            reward,
            public,
        })
    }

    pub fn digest(&self) -> CatalogDigest {
        self.digest
    }

    pub fn revision(&self) -> u32 {
        self.revision
    }

    pub fn regions(&self) -> &[RegionDefinition] {
        &self.regions
    }

    pub fn region(&self, key: &str) -> Option<&RegionDefinition> {
        self.regions.iter().find(|region| region.key() == key)
    }

    pub fn mount(&self) -> &MountDefinition {
        &self.mount
    }

    pub fn creature(&self) -> &CreatureDefinition {
        &self.creature
    }

    pub fn attack(&self) -> &AttackDefinition {
        &self.attack
    }

    pub fn reward(&self) -> &RewardDefinition {
        &self.reward
    }

    /// Number of definitions eligible for a C007 public entity row.
    pub fn public_definition_count(&self) -> u16 {
        u16::try_from(self.public.len()).unwrap_or(u16::MAX)
    }

    /// Resolve the one-based C007 ordinal for a public definition.
    pub fn definition_id(&self, content_ref: u16) -> Option<ContentId<'_>> {
        let index = usize::from(content_ref.checked_sub(1)?);
        self.public
            .get(index)
            .map(|(kind, key)| ContentId { kind: *kind, key })
    }

    /// Encode a public definition for this catalog. Persist its ContentId.
    pub fn content_ref(&self, id: ContentId<'_>) -> Option<u16> {
        let index = self
            .public
            .iter()
            .position(|(kind, key)| *kind == id.kind && key == id.key)?;
        u16::try_from(index + 1).ok()
    }

    /// A farm species (regular or elite) by its public key, with its region.
    pub fn species(&self, key: &str) -> Option<(&RegionDefinition, &SpeciesDefinition)> {
        self.regions
            .iter()
            .find_map(|region| region.species_named(key).map(|species| (region, species)))
    }
}

/// The first creature and the mount keep ordinals 1 and 2 (C007); Evolution
/// forms and herd species follow in catalog order (ADR-0024), then the rider
/// on foot (ADR-0027), so earlier ordinals never move.
fn public_definitions(
    creature: &CreatureDefinition,
    mount: &MountDefinition,
    regions: &[RegionDefinition],
) -> Vec<(DefinitionKind, String)> {
    let mut public = vec![
        (DefinitionKind::Creature, creature.key().to_owned()),
        (DefinitionKind::Mount, mount.key().to_owned()),
    ];
    public.extend(
        mount
            .evolution()
            .iter()
            .map(|stage| (DefinitionKind::Mount, stage.key().to_owned())),
    );
    for species in regions.iter().flat_map(|region| region.species()) {
        public.push((DefinitionKind::Creature, species.key().to_owned()));
        if let Some(elite) = species.elite() {
            public.push((DefinitionKind::Creature, elite.key().to_owned()));
        }
    }
    public.push((DefinitionKind::Rider, mount.rider().key().to_owned()));
    public
}

fn parse_manifest(bytes: &[u8]) -> Result<Manifest, CatalogError> {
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
    for entry in &manifest.entries {
        match entry.kind {
            DefinitionKind::Attack => attacks += 1,
            DefinitionKind::Creature => creatures += 1,
            DefinitionKind::Mount => mounts += 1,
            DefinitionKind::Region => regions += 1,
            DefinitionKind::Reward => rewards += 1,
            DefinitionKind::Rider => riders += 1,
        }
    }
    if attacks != 1 || creatures != 1 || mounts != 1 || regions < 2 || rewards != 1 || riders != 0 {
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

fn verify_files<'a>(
    manifest: &Manifest,
    files: &[ContentFile<'a>],
) -> Result<Vec<&'a [u8]>, CatalogError> {
    use CatalogErrorClass as Error;

    let mut supplied = BTreeMap::new();
    for file in files {
        if !valid_relative_path(file.path) {
            return Err(CatalogError::new(Error::UnsafePath, "files.path"));
        }
        if file.bytes.len() > MAX_DEFINITION_BYTES {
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

fn sha256(bytes: &[u8]) -> CatalogDigest {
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

fn valid_key(key: &str) -> bool {
    let mut bytes = key.bytes();
    key.len() <= 64
        && bytes.next().is_some_and(|byte| byte.is_ascii_lowercase())
        && bytes.all(|byte| {
            byte.is_ascii_lowercase() || byte.is_ascii_digit() || matches!(byte, b'_' | b'-')
        })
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

trait DefinitionHeader {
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
    RewardDefinition
);

fn read_definition<T: for<'de> Deserialize<'de> + DefinitionHeader>(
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

fn limited_vec<'de, D, T, const LIMIT: usize>(deserializer: D) -> Result<Vec<T>, D::Error>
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
