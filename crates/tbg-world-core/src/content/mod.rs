//! Pure loading and validation of the versioned Origins gameplay catalog.

mod appearance;
mod customization;
mod definition;
mod farmers;
mod fauna;
mod npc_voice;
pub use npc_voice::{NpcAgeBand, NpcGender};
mod genetics;
mod lawless;
pub use farmers::{FARMER_IDS, FarmerDefinition};
pub use lawless::{
    CaravanConfig, CaravanFamilyPct, ChatConfig, ExpiryPolicy, LawlessConfig, LawlessFlags,
    RiskPolicies, RiskPolicy, RiskTier, WorldEventConfig,
};
mod geometry;
mod settlement;
pub use settlement::{
    LocalizedText, ServiceAvailability, ServiceCapability, SettlementNpc, SettlementService,
};
mod loader;
mod physics;
mod ranch;
pub(crate) use physics::MAX_BODY_REACH_CM;
pub use physics::{
    BodyPhysicsProfile, ContactMode, ContactTuning, PhysicsDefinition, ServiceTether,
};
pub use ranch::{
    Diet, ExhibitFamily, ExhibitPen, ExhibitSlot, ExhibitState, PenPurpose, PenStatus, RanchSource,
    RanchWorker, WorkerRole, WorkerStop, WorkerTask,
};
mod validate;
mod validate_appearance;
mod validate_fauna;
mod validate_genetics;
mod validate_physics;
mod validate_ranch;

use std::collections::BTreeMap;
use std::fmt;

use serde::Deserialize;

use crate::climate::ClimateConfig;
pub use appearance::{
    AppearanceDefinition, AppearanceName, AppearanceOption, AppearancePreset, AppearanceSwatch,
    Dye, FacePaint, FaceShape, HairStyle, MAX_DYES,
};
pub use customization::{
    MAX_MOUNT_FAMILIES, MAX_MOUNT_SKINS, MountCustomizationCatalog, MountFamily, MountRarity,
    MountSkinDefinition, MountSkinTarget,
};

pub use definition::{
    ArenaDefinition, ArenaField, ArenaPoint, ArenaTuning, DuelMarks, MAX_DUEL_MARKS,
    PREPARATION_POINTS,
};
pub use definition::{
    AttackDefinition, AttackTuning, CreatureDefinition, CreatureTuning, EvolutionStage,
    MAX_MAP_PLACES, MapPalette, MapPlace, MountDefinition, PassageDefinition, PassageKind,
    PlazaDefinition, RegionBiome, RegionDefinition, RewardDefinition, RiderDefinition,
    StableMountDefinition, StructureDefinition, StructureKind, WeaponDefinition,
};
pub(crate) use fauna::MAX_TORSO_HALF_LENGTH_CM;
pub use fauna::{
    BanditOrg, BanditProfile, ColossalContact, FaunaAttack, FaunaCharge, FaunaTuning,
    PrimaryContact, Resident, SpeciesDefinition, Temperament, TerritoryDefinition,
};
pub use genetics::{
    GeneticsDefinition, MountGenetics, OnboardingDefinition, StarterItem, StarterMount,
    StarterWeapon, WildlifeGeneration,
};
pub use geometry::Bounds;

use definition::RegionSource;
use loader::{limited_vec, parse_manifest, read_definition, sha256, verify_files};
use validate::validate_definitions;

pub const MAX_MANIFEST_BYTES: usize = 256 * 1024;
pub const MAX_DEFINITION_BYTES: usize = 16 * 1024;
/// Region files can include an entire expanded settlement and its bilingual service catalogue;
/// the appearance catalog names every creator option in both locales (ADR-0047, ADR-0065).
pub fn definition_byte_limit(path: &str) -> usize {
    if path.starts_with("regions/") {
        128 * 1024
    } else if path.starts_with("appearance/")
        || path.starts_with("physics/")
        || path.starts_with("genetics/")
    {
        64 * 1024
    } else {
        MAX_DEFINITION_BYTES
    }
}

pub const MANIFEST_PATH: &str = "catalog.json";
/// The first catalog revision whose creatures and mounts are individuals (ADR-0035).
pub const GENETICS_REVISION: u32 = 15;
/// The first catalog revision with the character creator's appearance catalog (ADR-0047).
pub const APPEARANCE_REVISION: u32 = 17;
/// The first catalog revision that binds authored Living Skies profiles (ADR-0053).
pub const CLIMATE_REVISION: u32 = 22;
/// The first catalog revision with authored Lunar Frontier lighting. Skies and the lunar
/// calendar ship together on this base, so it equals `CLIMATE_REVISION`.
pub const LUNAR_REVISION: u32 = 22;
/// The first catalog revision with per-individual cosmetic mount customization (ADR-0055).
pub const MOUNT_CUSTOMIZATION_REVISION: u32 = 23;
pub const LIVING_EQUIPMENT_REVISION: u32 = 24;
/// The first catalog revision with Lawless Frontier risk tiers, flags, and tuning (ADR-0057).
pub const LAWLESS_FRONTIER_REVISION: u32 = 25;
/// The first catalog revision with running and stamina tuning (ADR-0062).
pub const RUNNING_REVISION: u32 = 26;
/// ADR-0064: Explorer City Cartographer counter (`explorer_lodge.charts`) ships in revision 27.
pub const DISCOVERY_REVISION: u32 = 27;
/// ADR-0065: Square Explorer City, Beginners' City, 5 trail forests, Scorched Badlands, and portal-only deserts.
pub const WORLD_EXPANSION_REVISION: u32 = 28;
/// ADR-0066: Mounted aggressive Bandit NPC packs, alphas, 3 organizations, and Bandit City.
pub const BANDIT_NPCS_REVISION: u32 = 29;
/// ADR-0067: Aruan's Apprentice Lodge in Beginners' City and the `quests` capability on every
/// quest-hosting resident (Chronicles of the Frontier).
pub const CHRONICLES_REVISION: u32 = 30;
/// ADR-0070: the Ancestral Arena region (15), its River Basin road and arena residents.
pub const ANCESTRAL_ARENA_REVISION: u32 = 31;
/// ADR-0071: the thirty Creature Lab expansion species and their habitats.
pub const CREATURE_EXPANSION_REVISION: u32 = 32;
pub const RANCH_TITAN_REVISION: u32 = 33;
/// ADR-0074: settlement residents and farmers carry authored voice assignments.
pub const NPC_VOICE_REVISION: u32 = 34;
/// ADR-0076: two portal destinations and one connected island atlas.
pub const CONTINUOUS_ISLAND_REVISION: u32 = 35;
/// ADR-0076: the Explorer City gates leave the full road open on both sides.
pub const CONTINUOUS_CITY_ROADS_REVISION: u32 = 36;

const SCHEMA_VERSION: u16 = 1;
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
    /// The character creator's options (ADR-0047); never public.
    Appearance,
    Attack,
    /// Authoritative clock and regional weather tuning. Never a public entity.
    Climate,
    Creature,
    /// Genetics, growth and level ladders (ADR-0035); never public.
    Genetics,
    /// Lawless Frontier risk tiers, feature flags and limits (ADR-0057); never public.
    Lawless,
    Mount,
    /// Character creation starters (ADR-0035); never public.
    Onboarding,
    /// Body contact volumes and physics profiles (ADR-0044); never public.
    Physics,
    Region,
    Reward,
    /// The character on foot (ADR-0027); never a manifest entry.
    Rider,
    /// Settlement workers are public residents, never manifest entries.
    Farmer,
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
    climate: Option<ClimateConfig>,
    genetics: Option<GeneticsDefinition>,
    onboarding: Option<OnboardingDefinition>,
    physics: Option<PhysicsDefinition>,
    appearance: Option<AppearanceDefinition>,
    lawless: Option<LawlessConfig>,
    public: Vec<(DefinitionKind, String)>,
    public_index: [BTreeMap<String, u16>; 13],
}

#[path = "../../../../content/embedded.rs"]
mod embedded;
pub use embedded::SHIPPED_DEFINITIONS;
pub const SHIPPED_MANIFEST: &[u8] = include_bytes!("../../../../content/catalog.json");

impl Catalog {
    /// Load the exact same authored bundle for native, web and integration clients.
    pub fn shipped() -> Result<Self, CatalogError> {
        Self::load(SHIPPED_MANIFEST, SHIPPED_DEFINITIONS)
    }

    /// Lets a trusted file adapter read only paths from a checked manifest (content-driven regions).
    pub fn all_definition_paths(manifest_bytes: &[u8]) -> Result<Vec<String>, CatalogError> {
        Ok(parse_manifest(manifest_bytes)?
            .entries
            .into_iter()
            .map(|entry| entry.path)
            .collect())
    }

    pub fn load(manifest_bytes: &[u8], files: &[ContentFile<'_>]) -> Result<Self, CatalogError> {
        Self::decode(manifest_bytes, files, false)
    }

    /// Offline schema migration may bind an already-released pre-aim catalog by its original digest.
    pub fn load_for_migration(
        manifest_bytes: &[u8],
        files: &[ContentFile<'_>],
    ) -> Result<Self, CatalogError> {
        Self::decode(manifest_bytes, files, true)
    }

    fn decode(
        manifest_bytes: &[u8],
        files: &[ContentFile<'_>],
        historical_migration: bool,
    ) -> Result<Self, CatalogError> {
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
        let mut climate = None;
        let mut genetics = None;
        let mut onboarding = None;
        let mut physics = None;
        let mut appearance = None;
        let mut lawless = None;

        for (entry, bytes) in manifest.entries.iter().zip(verified) {
            match entry.kind {
                DefinitionKind::Region => {
                    regions.push(read_definition::<RegionSource>(entry, bytes)?)
                }
                DefinitionKind::Mount => {
                    let mut definition = read_definition::<MountDefinition>(entry, bytes)?;
                    if historical_migration
                        && manifest.revision <= 7
                        && definition.rider.mounted_aim_rear_permille.is_none()
                    {
                        // The database binding reads the historical geometry and mount key. This
                        // value is used only for validation; live gameplay uses the current reader.
                        definition.rider.mounted_aim_rear_permille = Some(364);
                    }
                    mount = Some(definition)
                }
                DefinitionKind::Creature => {
                    creature = Some(read_definition::<CreatureDefinition>(entry, bytes)?)
                }
                DefinitionKind::Attack => {
                    attack = Some(read_definition::<AttackDefinition>(entry, bytes)?)
                }
                DefinitionKind::Climate => {
                    climate = Some(read_definition::<ClimateConfig>(entry, bytes)?)
                }
                DefinitionKind::Reward => {
                    reward = Some(read_definition::<RewardDefinition>(entry, bytes)?)
                }
                DefinitionKind::Genetics => {
                    genetics = Some(read_definition::<GeneticsDefinition>(entry, bytes)?)
                }
                DefinitionKind::Onboarding => {
                    onboarding = Some(read_definition::<OnboardingDefinition>(entry, bytes)?)
                }
                DefinitionKind::Physics => {
                    physics = Some(read_definition::<PhysicsDefinition>(entry, bytes)?)
                }
                DefinitionKind::Appearance => {
                    appearance = Some(read_definition::<AppearanceDefinition>(entry, bytes)?)
                }
                DefinitionKind::Lawless => {
                    lawless = Some(read_definition::<LawlessConfig>(entry, bytes)?)
                }
                // The manifest check admits no rider entry; it lives in the mount.
                DefinitionKind::Rider | DefinitionKind::Farmer => {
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
        // Revision 15 introduced individual genetics; older catalogs still bind history.
        match (&genetics, &onboarding) {
            (Some(genetics), Some(onboarding)) => {
                validate_genetics::validate_genetics(genetics, onboarding, &mount, &regions)?
            }
            (None, None) if manifest.revision < GENETICS_REVISION => {}
            _ => {
                return Err(CatalogError::new(
                    CatalogErrorClass::InvalidTopology,
                    "genetics",
                ));
            }
        }
        // Revision 17 introduced the appearance catalog; older catalogs still bind history.
        match &appearance {
            Some(appearance) => validate_appearance::validate_appearance(appearance)?,
            None if manifest.revision < APPEARANCE_REVISION => {}
            None => {
                return Err(CatalogError::new(
                    CatalogErrorClass::InvalidTopology,
                    "appearance",
                ));
            }
        }
        if manifest.revision >= 9
            && !regions
                .iter()
                .any(|r| r.key() == "capital" && r.farmers().len() == FARMER_IDS.len())
        {
            return Err(CatalogError::new(
                CatalogErrorClass::InvalidTopology,
                "capital.farmers",
            ));
        }
        if let Some(physics) = &physics {
            validate_physics::validate_physics(physics, &mount, &creature, &regions)?;
        }
        let public = public_definitions(&creature, &mount, &regions);
        if let Some(climate) = &climate {
            if let Some(field) =
                climate.invalid_field(&regions, manifest.revision >= LUNAR_REVISION)
            {
                return Err(CatalogError::for_definition(
                    CatalogErrorClass::InvalidTuning,
                    field,
                    &climate.id,
                ));
            }
        } else if manifest.revision >= CLIMATE_REVISION {
            return Err(CatalogError::new(
                CatalogErrorClass::InvalidTopology,
                "climate",
            ));
        }
        match &lawless {
            Some(cfg) => cfg.validate()?,
            None if manifest.revision < LAWLESS_FRONTIER_REVISION => {}
            None => {
                return Err(CatalogError::new(
                    CatalogErrorClass::InvalidTopology,
                    "lawless",
                ));
            }
        }

        let mut public_index: [BTreeMap<String, u16>; 13] = Default::default();
        for (index, (kind, key)) in public.iter().enumerate() {
            if let Ok(ordinal) = u16::try_from(index + 1) {
                public_index[*kind as usize].insert(key.clone(), ordinal);
            }
        }

        Ok(Self {
            digest: sha256(manifest_bytes),
            revision: manifest.revision,
            regions,
            mount,
            creature,
            attack,
            reward,
            climate,
            genetics,
            onboarding,
            physics,
            appearance,
            lawless,
            public,
            public_index,
        })
    }

    pub fn digest(&self) -> CatalogDigest {
        self.digest
    }
    pub fn revision(&self) -> u32 {
        self.revision
    }

    /// Present from `CLIMATE_REVISION` on. Earlier bundles remain readable for rebind.
    pub fn climate(&self) -> Option<&ClimateConfig> {
        self.climate.as_ref()
    }

    /// Present from `GENETICS_REVISION` on.
    pub fn genetics(&self) -> Option<&GeneticsDefinition> {
        self.genetics.as_ref()
    }

    /// Present from `GENETICS_REVISION` on.
    pub fn onboarding(&self) -> Option<&OnboardingDefinition> {
        self.onboarding.as_ref()
    }

    /// Body contact profiles (ADR-0044); absent catalogs keep MOTION08–09 blocking.
    pub fn physics(&self) -> Option<&PhysicsDefinition> {
        self.physics.as_ref()
    }

    /// The character creator's options (ADR-0047); present from `APPEARANCE_REVISION` on.
    pub fn appearance(&self) -> Option<&AppearanceDefinition> {
        self.appearance.as_ref()
    }

    /// Lawless Frontier risk policies, feature flags, and system limits (ADR-0057).
    pub fn lawless(&self) -> Option<&LawlessConfig> {
        self.lawless.as_ref()
    }

    /// Active Lawless Frontier config, falling back to safe defaults on pre-25 catalogs.
    pub fn lawless_or_default(&self) -> LawlessConfig {
        self.lawless.clone().unwrap_or_default()
    }

    pub fn regions(&self) -> &[RegionDefinition] {
        &self.regions
    }
    /// Wire and persistence region identities are one-based indices in this validated ordering.
    pub fn ordered_regions(&self) -> &[RegionDefinition] {
        &self.regions
    }
    pub fn region_by_id(&self, id: crate::RegionId) -> Option<&RegionDefinition> {
        self.regions.get(usize::try_from(id.get() - 1).ok()?)
    }
    pub fn region_id(&self, key: &str) -> Option<crate::RegionId> {
        let index = self.regions.iter().position(|region| region.key() == key)?;
        crate::RegionId::new(index as u64 + 1)
    }
    pub fn region(&self, key: &str) -> Option<&RegionDefinition> {
        self.regions.iter().find(|region| region.key() == key)
    }

    /// Test-only: give an authored region an arena without a content revision.
    #[cfg(test)]
    pub(crate) fn with_test_arena(mut self, key: &str, arena: ArenaDefinition) -> Self {
        if let Some(region) = self.regions.iter_mut().find(|r| r.key() == key) {
            region.source.arena = Some(arena);
        }
        self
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
        self.public_index[id.kind as usize].get(id.key).copied()
    }

    /// A farm species (regular or elite) by its public key, with its region.
    pub fn species(&self, key: &str) -> Option<(&RegionDefinition, &SpeciesDefinition)> {
        self.regions
            .iter()
            .find_map(|region| region.species_named(key).map(|species| (region, species)))
    }
}

/// Seamless Frontier fauna forms (ADR-0069) in their fixed public ordinal order.
const FRONTIER_FAUNA_ORDER: [&str; 7] = [
    "protoceratops",
    "oviraptor",
    "woolly-mammoth",
    "woolly-mammoth-alpha",
    "woolly-rhino",
    "dire-wolf",
    "megalania",
];

/// Creature Lab expansion forms (ADR-0071) in their fixed public ordinal order, 53..=82.
pub const CREATURE_EXPANSION_ORDER: [&str; 30] = [
    "protypotherium",
    "ubirajara",
    "chilesaurus",
    "noasaurus",
    "talenkauen",
    "protocyon",
    "borhyaena",
    "hippidion",
    "macrauchenia",
    "unenlagia",
    "thylacosmilus",
    "dinodontosaurus",
    "herrerasaurus",
    "pampaphoneus",
    "prestosuchus",
    "saltasaurus",
    "skorpiovenator",
    "glyptodon",
    "doedicurus",
    "tupandactylus",
    "stupendemys",
    "prionosuchus",
    "purussaurus",
    "brachytrachelopan",
    "amargasaurus",
    "maip",
    "arctotherium",
    "notiomastodon",
    "smilodon-populator",
    "giganotosaurus",
];

/// Ranch titan coats (ADR-0073) in their fixed public ordinal order, 83..=88.
pub const RANCH_TITAN_COATS: [&str; 6] = [
    "tyrannosaurus-forest",
    "tyrannosaurus-russet",
    "tyrannosaurus-obsidian",
    "brontosaurus-fern",
    "brontosaurus-clay",
    "brontosaurus-stoneback",
];

/// The first creature and the mount keep ordinals 1 and 2 (C007); Evolution
/// forms and Outer Forest herd species keep ordinals 3..=8 (ADR-0024/0025),
/// followed by the rider on foot at 9 (ADR-0027), and species from other
/// regions (such as Explorer Outpost juvenile fauna, ADR-0029) append after 9
/// so earlier ordinals never move.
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
    // The rider and stable predate the roost. Preserve the released order
    // even when a new species is inserted earlier in a region's JSON.
    let forms = regions.iter().flat_map(|region| {
        region.species().iter().flat_map(|species| {
            std::iter::once(species).chain(species.elite()).map(|form| {
                (
                    species.key(),
                    (DefinitionKind::Creature, form.key().to_owned()),
                )
            })
        })
    });
    let (forest, later): (Vec<_>, Vec<_>) =
        forms.partition(|(family, _)| matches!(*family, "capybara" | "toxodon"));
    let (farm, later): (Vec<_>, Vec<_>) = later
        .into_iter()
        .partition(|(family, _)| *family == "capybara-juvenile");
    public.extend(forest.into_iter().map(|(_, row)| row));
    public.push((DefinitionKind::Rider, mount.rider().key().to_owned()));
    public.extend(farm.into_iter().map(|(_, row)| row));
    // ADR-0030: Casa da Montaria unlocked dinosaur mounts append after all
    // earlier ordinals (1..=10) so existing public ordinals never shift.
    let (released_mounts, starter_lines): (Vec<_>, Vec<_>) =
        mount.stable_mounts().iter().partition(|entry| {
            matches!(
                entry.key().split('-').next(),
                Some("carnotaurus" | "ankylosaurus")
            )
        });
    public.extend(
        released_mounts
            .into_iter()
            .map(|entry| (DefinitionKind::Mount, entry.key().to_owned())),
    );
    let (roost, frontier): (Vec<_>, Vec<_>) = later
        .into_iter()
        .partition(|(family, _)| *family == "terror-bird");
    public.extend(roost.into_iter().map(|(_, row)| row));
    public.extend(
        regions
            .iter()
            .flat_map(|r| r.farmers())
            .map(|f| (DefinitionKind::Farmer, f.id.clone())),
    );
    // The two revision 13 titan species follow the released frontier residents.
    let (released, additions): (Vec<_>, Vec<_>) = frontier
        .into_iter()
        .partition(|(family, _)| matches!(*family, "irritator" | "megatherium"));
    let (titans, wildlife): (Vec<_>, Vec<_>) = additions
        .into_iter()
        .partition(|(family, _)| matches!(*family, "ancestral-brontosaurus" | "tyrannosaurus-rex"));
    // Revision 16 Prehistoric Wildlife (ADR-0042) preserves released ordinal order even when
    // existing species also inhabit new regions or Explorer City gardens (ADR-0065).
    let rev16_order = |key: &str| match key {
        "gasparinisaura" => 0,
        "jakapil" => 1,
        "buitreraptor" => 2,
        "mussaurus" => 3,
        "bauruemys" => 4,
        "campinasuchus" => 5,
        "austroraptor" => 6,
        "stegouros" => 7,
        "secernosaurus" => 8,
        "aucasaurus" => 9,
        "aucasaurus-alpha" => 10,
        _ => 11,
    };
    let (mut bandits, wildlife): (Vec<_>, Vec<_>) = wildlife
        .into_iter()
        .partition(|(_, (_, key))| key.starts_with("bandit-"));
    let fauna_order = |key: &str| FRONTIER_FAUNA_ORDER.iter().position(|known| *known == key);
    let (mut fauna, wildlife): (Vec<_>, Vec<_>) = wildlife
        .into_iter()
        .partition(|(_, (_, key))| fauna_order(key).is_some());
    let expansion_order = |key: &str| {
        CREATURE_EXPANSION_ORDER
            .iter()
            .position(|known| *known == key)
    };
    let (mut expansion, mut wildlife): (Vec<_>, Vec<_>) = wildlife
        .into_iter()
        .partition(|(_, (_, key))| expansion_order(key).is_some());
    wildlife.sort_by_key(|(_, (_, key))| rev16_order(key));
    public.extend(
        released
            .into_iter()
            .chain(titans)
            .chain(wildlife)
            .map(|(_, row)| row),
    );
    let (legacy_lines, later_mounts): (Vec<_>, Vec<_>) =
        starter_lines.into_iter().partition(|entry| {
            matches!(
                entry.key(),
                "parasaurolophus" | "triceratops" | "tyrannosaurus-mount" | "brontosaurus-mount"
            )
        });
    // ADR-0049 starter lines and the original titan mounts keep ordinals 39..=46.
    public.extend(legacy_lines.into_iter().flat_map(|entry| {
        std::iter::once(entry.key())
            .chain(entry.evolution().iter().map(|stage| stage.key()))
            .map(|key| (DefinitionKind::Mount, key.to_owned()))
    }));
    // Revision 29 mounted Bandit NPCs (ADR-0066) append at 47..=52 in canonical order.
    let bandit_order = |key: &str| match key {
        "bandit-raider" => 0,
        "bandit-raider-alpha" => 1,
        "bandit-pillager" => 2,
        "bandit-pillager-alpha" => 3,
        "bandit-marauder" => 4,
        "bandit-marauder-alpha" => 5,
        _ => 6,
    };
    bandits.sort_by_key(|(_, (_, key))| bandit_order(key));
    public.extend(bandits.into_iter().map(|(_, row)| row));
    // ADR-0071 Creature Lab expansion forms append after the bandits at 53..=82.
    expansion.sort_by_key(|(_, (_, key))| expansion_order(key));
    public.extend(expansion.into_iter().map(|(_, row)| row));
    let (mut ranch_titans, later_mounts): (Vec<_>, Vec<_>) = later_mounts
        .into_iter()
        .partition(|entry| RANCH_TITAN_COATS.contains(&entry.key()));
    ranch_titans.sort_by_key(|entry| RANCH_TITAN_COATS.iter().position(|key| *key == entry.key()));
    public.extend(
        ranch_titans
            .into_iter()
            .map(|entry| (DefinitionKind::Mount, entry.key().to_owned())),
    );
    // ADR-0069 Frontier Fauna Library forms append after the ranch coats. They are still held.
    fauna.sort_by_key(|(_, (_, key))| fauna_order(key));
    public.extend(fauna.into_iter().map(|(_, row)| row));
    public.extend(later_mounts.into_iter().flat_map(|entry| {
        std::iter::once(entry.key())
            .chain(entry.evolution().iter().map(|stage| stage.key()))
            .map(|key| (DefinitionKind::Mount, key.to_owned()))
    }));
    // ADR-0065/0066: when an existing species appears in multiple regions, keep only its first
    // stable wire ordinal so released public ordinals never shift or duplicate.
    let mut seen = std::collections::BTreeSet::new();
    public.retain(|row| seen.insert(row.clone()));
    public
}

fn valid_key(key: &str) -> bool {
    let mut bytes = key.bytes();
    key.len() <= 64
        && bytes.next().is_some_and(|byte| byte.is_ascii_lowercase())
        && bytes.all(|byte| {
            byte.is_ascii_lowercase() || byte.is_ascii_digit() || matches!(byte, b'_' | b'-')
        })
}
