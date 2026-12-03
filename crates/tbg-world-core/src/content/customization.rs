//! Authored cosmetic families, logical mount equipment and material skins.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MountCustomizationCatalog {
    #[serde(default)]
    pub families: Vec<MountFamily>,
    #[serde(default)]
    pub equipment: Vec<MountEquipmentDefinition>,
    #[serde(default)]
    pub skins: Vec<MountSkinDefinition>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MountFamily {
    pub id: String,
    /// The existing owned mount keys and any Evolution form keys belonging to this species.
    pub members: Vec<String>,
    pub rig: String,
    pub sockets: Vec<String>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
#[repr(u8)]
pub enum MountSlot {
    Saddle,
    HeadArmor,
    BodyArmor,
    LegArmor,
    TailAccessory,
    Accessory,
}

impl MountSlot {
    pub const ALL: [Self; 6] = [
        Self::Saddle,
        Self::HeadArmor,
        Self::BodyArmor,
        Self::LegArmor,
        Self::TailAccessory,
        Self::Accessory,
    ];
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
pub enum MountAttachmentMode {
    RigidSocket,
    Skinned,
    MaterialOverride,
    Cosmetic,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MountAttachment {
    pub mode: MountAttachmentMode,
    pub socket: Option<String>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MountEquipmentDefinition {
    pub ordinal: u16,
    pub id: String,
    pub item: String,
    pub name_pt_br: String,
    pub name_en_us: String,
    pub description: String,
    pub description_pt_br: Option<String>,
    pub icon: Option<String>,
    pub rarity: MountRarity,
    pub slot: MountSlot,
    pub species: Vec<String>,
    pub rigs: Vec<String>,
    #[serde(default)]
    pub allowed_forms: Vec<String>,
    pub attachment: MountAttachment,
    /// Exact presentation definition key to a published registry asset.
    #[serde(default)]
    pub visuals: BTreeMap<String, String>,
    pub tint_rgb: Option<[u8; 3]>,
    #[serde(default)]
    pub seat_adjustments_mm: BTreeMap<String, [i16; 3]>,
    pub required_level: u8,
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

impl MountEquipmentDefinition {
    pub fn description(&self, portuguese: bool) -> &str {
        if portuguese && let Some(text) = &self.description_pt_br {
            return text;
        }
        &self.description
    }
}

impl MountSkinDefinition {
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

    pub fn equipment(&self, ordinal: u16) -> Option<&MountEquipmentDefinition> {
        self.equipment.iter().find(|def| def.ordinal == ordinal)
    }

    pub fn item(&self, item: &str) -> Option<&MountEquipmentDefinition> {
        self.equipment.iter().find(|def| def.item == item)
    }

    pub fn skin(&self, ordinal: u16) -> Option<&MountSkinDefinition> {
        self.skins.iter().find(|def| def.ordinal == ordinal)
    }

    pub fn fits(&self, def: &MountEquipmentDefinition, form: &str) -> bool {
        self.family(form).is_some_and(|family| {
            def.species.contains(&family.id)
                && def.rigs.contains(&family.rig)
                && (def.allowed_forms.is_empty() || def.allowed_forms.iter().any(|key| key == form))
                && def
                    .attachment
                    .socket
                    .as_ref()
                    .is_none_or(|socket| family.sockets.contains(socket))
        })
    }

    pub fn skin_fits(&self, def: &MountSkinDefinition, form: &str) -> bool {
        self.family(form)
            .is_some_and(|family| def.species.contains(&family.id))
    }

    pub(super) fn valid(&self, forms: &BTreeSet<&str>) -> bool {
        if self.families.is_empty() && self.equipment.is_empty() && self.skins.is_empty() {
            return true; // Previous bundles remain readable for the existing staged migration.
        }
        let listed: Vec<_> = self
            .families
            .iter()
            .flat_map(|family| family.members.iter().map(String::as_str))
            .collect();
        let covered: BTreeSet<_> = listed.iter().copied().collect();
        self.families.len() <= 17
            && covered == *forms
            && covered.len() == listed.len()
            && unique(self.families.iter().map(|family| family.id.as_str()))
            && self.families.iter().all(|family| {
                slug(&family.id)
                    && slug(&family.rig)
                    && !family.members.is_empty()
                    && family.sockets.len() <= 16
                    && family.sockets.iter().all(|socket| slug(socket))
                    && unique(family.sockets.iter().map(String::as_str))
            })
            && self.valid_equipment()
            && self.valid_skins()
    }

    fn valid_equipment(&self) -> bool {
        self.equipment.len() <= 256
            && unique(self.equipment.iter().map(|def| def.ordinal))
            && unique(self.equipment.iter().map(|def| def.id.as_str()))
            && unique(self.equipment.iter().map(|def| def.item.as_str()))
            && self.equipment.iter().all(|def| {
                def.ordinal != 0
                    && slug(&def.id)
                    && slug(&def.item)
                    && text(&def.name_pt_br, 64)
                    && text(&def.name_en_us, 64)
                    && text(&def.description, 256)
                    && def
                        .description_pt_br
                        .as_deref()
                        .is_none_or(|label| text(label, 256))
                    && def.icon.as_ref().is_none_or(|icon| slug(icon))
                    && def.required_level > 0
                    && self.valid_species(&def.species)
                    && !def.rigs.is_empty()
                    && def
                        .rigs
                        .iter()
                        .all(|rig| self.families.iter().any(|family| family.rig == *rig))
                    && def
                        .allowed_forms
                        .iter()
                        .all(|form| self.family(form).is_some())
                    && def
                        .attachment
                        .socket
                        .as_ref()
                        .is_none_or(|socket| slug(socket))
                    && (def.attachment.mode != MountAttachmentMode::RigidSocket
                        || def.attachment.socket.is_some())
                    && (def.slot != MountSlot::Saddle
                        || (def.attachment.mode == MountAttachmentMode::RigidSocket
                            && def.attachment.socket.as_deref() == Some("saddle")))
                    && def
                        .visuals
                        .iter()
                        .all(|(form, visual)| self.fits(def, form) && slug(visual))
                    && def.seat_adjustments_mm.iter().all(|(form, offset)| {
                        def.slot == MountSlot::Saddle
                            && self.fits(def, form)
                            && offset.iter().all(|axis| (-120..=120).contains(axis))
                    })
                    && self
                        .families
                        .iter()
                        .flat_map(|family| &family.members)
                        .any(|form| self.fits(def, form))
            })
    }

    fn valid_skins(&self) -> bool {
        self.skins.len() <= 256
            && self.families.iter().all(|family| {
                self.skins
                    .iter()
                    .filter(|def| def.species.contains(&family.id))
                    .count()
                    <= 64
            })
            && unique(self.skins.iter().map(|def| def.ordinal))
            && unique(self.skins.iter().map(|def| def.id.as_str()))
            && unique(self.skins.iter().map(|def| def.token_item.as_str()))
            && self.skins.iter().all(|def| {
                def.ordinal != 0
                    && slug(&def.id)
                    && slug(&def.token_item)
                    && text(&def.name_pt_br, 64)
                    && text(&def.name_en_us, 64)
                    && text(&def.description, 256)
                    && def
                        .description_pt_br
                        .as_deref()
                        .is_none_or(|label| text(label, 256))
                    && def.icon.as_ref().is_none_or(|icon| slug(icon))
                    && self.valid_species(&def.species)
                    && (def.tint_rgb.is_some()
                        || !def.visuals.is_empty()
                        || !def.material_sources.is_empty())
                    && def
                        .visuals
                        .iter()
                        .chain(&def.material_sources)
                        .all(|(form, visual)| self.skin_fits(def, form) && slug(visual))
            })
    }

    fn valid_species(&self, species: &[String]) -> bool {
        !species.is_empty()
            && unique(species)
            && species
                .iter()
                .all(|id| self.families.iter().any(|family| family.id == *id))
    }
}

fn unique<T: Ord>(items: impl IntoIterator<Item = T>) -> bool {
    let mut seen = BTreeSet::new();
    items.into_iter().all(|item| seen.insert(item))
}

fn slug(value: &str) -> bool {
    super::valid_key(value)
}

fn text(value: &str, limit: usize) -> bool {
    !value.is_empty() && value.len() <= limit && !value.chars().any(char::is_control)
}
