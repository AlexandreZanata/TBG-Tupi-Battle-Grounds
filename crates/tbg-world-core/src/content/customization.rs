//! Authored cosmetic mount families and per-individual skin definitions (`ADR-0055`).
//!
//! Functional saddles and mount armor belong exclusively to ECO05 (`ADR-0040`,
//! `tbg_origins.mount_equipment`). This module declares only species-family membership and
//! cosmetic body/saddle finishes applied per owned dinosaur individual (`ADR-0052`).

use std::collections::{BTreeMap, BTreeSet};

use serde::Deserialize;

use super::{CatalogError, CatalogErrorClass as Error, MountDefinition};

/// Maximum families declared in the mount customization catalog.
pub const MAX_MOUNT_FAMILIES: usize = 16;
/// Maximum cosmetic skins declared in the mount customization catalog.
pub const MAX_MOUNT_SKINS: usize = 64;

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MountCustomizationCatalog {
    #[serde(default)]
    pub families: Vec<MountFamily>,
    #[serde(default)]
    pub skins: Vec<MountSkinDefinition>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MountFamily {
    pub id: String,
    /// Owned coat keys and Evolution form keys belonging to this dinosaur species.
    pub members: Vec<String>,
    pub rig: String,
    #[serde(default)]
    pub sockets: Vec<String>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MountRarity {
    Common,
    Uncommon,
    Rare,
    Epic,
    Legendary,
    Mythic,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MountSkinTarget {
    Body,
    Saddle,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MountSkinDefinition {
    pub ordinal: u16,
    pub id: String,
    pub token_item: String,
    pub name_pt_br: String,
    pub name_en_us: String,
    pub description: String,
    pub description_pt_br: Option<String>,
    pub icon: Option<String>,
    pub rarity: MountRarity,
    pub species: Vec<String>,
    pub target: MountSkinTarget,
    pub tint_rgb: Option<[u8; 3]>,
    #[serde(default)]
    pub material_sources: BTreeMap<String, String>,
    /// Optional fitted visual variants reserved for compatible future geometry.
    #[serde(default)]
    pub visuals: BTreeMap<String, String>,
}

impl MountSkinDefinition {
    pub fn name(&self, portuguese: bool) -> &str {
        if portuguese {
            &self.name_pt_br
        } else {
            &self.name_en_us
        }
    }

    pub fn description(&self, portuguese: bool) -> &str {
        if portuguese && let Some(text) = &self.description_pt_br {
            return text;
        }
        &self.description
    }
}

impl MountCustomizationCatalog {
    pub fn family(&self, mount_key: &str) -> Option<&MountFamily> {
        self.families
            .iter()
            .find(|family| family.members.iter().any(|key| key == mount_key))
    }

    pub fn skin(&self, ordinal: u16) -> Option<&MountSkinDefinition> {
        self.skins.iter().find(|def| def.ordinal == ordinal)
    }

    pub fn skin_by_id(&self, id: &str) -> Option<&MountSkinDefinition> {
        self.skins.iter().find(|def| def.id == id)
    }

    pub fn skin_fits(&self, skin: &MountSkinDefinition, form: &str) -> bool {
        self.family(form)
            .is_some_and(|family| skin.species.iter().any(|species| species == &family.id))
    }

    pub(super) fn validate(&self, mount: &MountDefinition) -> Result<(), CatalogError> {
        if self.families.len() > MAX_MOUNT_FAMILIES {
            return Err(invalid(
                Error::InvalidTuning,
                mount.key(),
                "customization.families",
            ));
        }
        if self.skins.len() > MAX_MOUNT_SKINS {
            return Err(invalid(
                Error::InvalidTuning,
                mount.key(),
                "customization.skins",
            ));
        }
        let mut known_forms = BTreeSet::from([mount.key()]);
        known_forms.extend(mount.evolution().iter().map(|stage| stage.key()));
        for stable in mount.stable_mounts() {
            known_forms.insert(stable.key());
            known_forms.extend(stable.evolution().iter().map(|stage| stage.key()));
        }

        let mut family_ids = BTreeSet::new();
        let mut assigned_forms = BTreeSet::new();
        for family in &self.families {
            if !valid_id(&family.id) || !family_ids.insert(family.id.as_str()) {
                return Err(invalid(
                    Error::DuplicateDefinition,
                    &family.id,
                    "customization.families.id",
                ));
            }
            if !valid_id(&family.rig) || family.members.is_empty() {
                return Err(invalid(
                    Error::InvalidTuning,
                    &family.id,
                    "customization.families.members",
                ));
            }
            for member in &family.members {
                if !known_forms.contains(member.as_str()) || !assigned_forms.insert(member.as_str())
                {
                    return Err(invalid(
                        Error::InvalidReference,
                        member,
                        "customization.families.members",
                    ));
                }
            }
        }

        let mut ordinals = BTreeSet::new();
        let mut skin_ids = BTreeSet::new();
        for skin in &self.skins {
            if skin.ordinal == 0 || !ordinals.insert(skin.ordinal) {
                return Err(invalid(
                    Error::DuplicateDefinition,
                    &skin.id,
                    "customization.skins.ordinal",
                ));
            }
            if !valid_id(&skin.id) || !skin_ids.insert(skin.id.as_str()) {
                return Err(invalid(
                    Error::DuplicateDefinition,
                    &skin.id,
                    "customization.skins.id",
                ));
            }
            if !valid_id(&skin.token_item)
                || skin.name_pt_br.trim().is_empty()
                || skin.name_en_us.trim().is_empty()
                || skin.description.trim().is_empty()
                || skin.species.is_empty()
            {
                return Err(invalid(
                    Error::InvalidTuning,
                    &skin.id,
                    "customization.skins",
                ));
            }
            for species in &skin.species {
                if !family_ids.contains(species.as_str()) {
                    return Err(invalid(
                        Error::InvalidReference,
                        species,
                        "customization.skins.species",
                    ));
                }
            }
            for form in skin.material_sources.keys().chain(skin.visuals.keys()) {
                if !known_forms.contains(form.as_str()) {
                    return Err(invalid(
                        Error::InvalidReference,
                        form,
                        "customization.skins.material_sources",
                    ));
                }
            }
        }
        Ok(())
    }
}

fn valid_id(text: &str) -> bool {
    let bytes = text.as_bytes();
    !bytes.is_empty()
        && bytes.len() <= 64
        && bytes[0].is_ascii_lowercase()
        && bytes
            .iter()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || *b == b'_' || *b == b'-')
}

fn invalid(class: Error, key: &str, field: &'static str) -> CatalogError {
    CatalogError::for_definition(class, field, key)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::content::Catalog;

    #[test]
    fn adr0055_shipped_mount_customization_maps_every_species_and_raptor_skins() {
        let catalog = Catalog::shipped().unwrap();
        let custom = catalog.mount().customization();
        assert!(custom.family("starter-mount").is_some());
        assert!(custom.family("starter-mount-alpha").is_some());
        assert!(custom.family("carnotaurus-forest").is_some());
        assert!(custom.family("ankylosaurus-moss").is_some());
        assert!(custom.family("parasaurolophus").is_some());
        assert!(custom.family("triceratops").is_some());
        assert!(custom.family("tyrannosaurus-mount").is_some());
        assert!(custom.family("brontosaurus-mount").is_some());
        let ember = custom.skin_by_id("raptor_ember").unwrap();
        assert_eq!(ember.target, MountSkinTarget::Body);
        assert!(custom.skin_fits(ember, "starter-mount"));
        assert!(custom.skin_fits(ember, "starter-mount-adult"));
        assert!(!custom.skin_fits(ember, "carnotaurus-forest"));
        let sun = custom.skin_by_id("raptor_saddle_sun").unwrap();
        assert_eq!(sun.target, MountSkinTarget::Saddle);
        assert!(custom.skin_fits(sun, "starter-mount"));
    }
}
