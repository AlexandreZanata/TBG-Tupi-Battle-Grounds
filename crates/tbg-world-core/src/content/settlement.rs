//! Authored service counters, occupants and capabilities shared by the city and its authority.

use std::collections::BTreeSet;

use serde::Deserialize;

use super::{
    CatalogError, CatalogErrorClass, MapPlace, RegionDefinition, limited_vec, valid_key,
    validate::invalid,
};
use crate::Position;

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LocalizedText {
    pub pt_br: String,
    pub en_us: String,
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ServiceAvailability {
    Available,
    ComingSoon,
    TemporarilyUnavailable,
    Disabled,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ServiceCapability {
    pub id: String,
    pub label: LocalizedText,
    pub availability: ServiceAvailability,
    /// ECO06: who may use it; absent serves every reputation.
    #[serde(default)]
    pub allowed_reputations: Option<Vec<crate::Reputation>>,
}

impl ServiceCapability {
    /// Whether an explorer of this reputation may use the capability.
    /// ADR-0063: Vigilantes share every lawful citizen permission.
    pub fn admits(&self, reputation: crate::Reputation) -> bool {
        let lawful_equiv = match reputation {
            crate::Reputation::Vigilante => crate::Reputation::Citizen,
            other => other,
        };
        self.allowed_reputations
            .as_ref()
            .is_none_or(|allowed| allowed.contains(&reputation) || allowed.contains(&lawful_equiv))
    }
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SettlementNpc {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub gender: Option<super::NpcGender>,
    #[serde(default)]
    pub age_band: Option<super::NpcAgeBand>,
    #[serde(default)]
    pub temperament: Option<String>,
    #[serde(default)]
    pub voice_profile_id: Option<String>,
    pub role: LocalizedText,
    pub model: String,
    pub animation: String,
    pub x_cm: i32,
    pub z_cm: i32,
    pub yaw_deg: i16,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SettlementService {
    pub id: String,
    pub structure_id: String,
    pub marker_id: String,
    pub sector: String,
    pub description: LocalizedText,
    pub npc: SettlementNpc,
    #[serde(deserialize_with = "limited_vec::<_, _, 8>")]
    pub capabilities: Vec<ServiceCapability>,
}

impl SettlementService {
    pub fn offers(&self, capability: &str) -> bool {
        self.capabilities
            .iter()
            .any(|c| c.id == capability && c.availability == ServiceAvailability::Available)
    }

    /// ECO06: whether every available capability of the counter serves this reputation.
    pub fn admits(&self, reputation: crate::Reputation) -> bool {
        self.capabilities
            .iter()
            .filter(|c| c.availability == ServiceAvailability::Available)
            .all(|c| c.admits(reputation))
    }
}

impl MapPlace {
    pub fn in_radius(&self, position: Position) -> bool {
        squared_distance(position, self.position()) <= i128::from(self.radius_cm).pow(2)
    }
}

impl RegionDefinition {
    pub fn settlement_services(&self) -> &[SettlementService] {
        &self.source.settlement_services
    }

    pub fn settlement_place(&self, service: &SettlementService) -> Option<&MapPlace> {
        self.map_places().iter().find(|p| p.id == service.marker_id)
    }

    /// A counter is reached from its public side. The id breaks a distance tie identically on all peers.
    pub fn settlement_at(&self, position: Position) -> Option<&SettlementService> {
        self.settlement_services()
            .iter()
            .filter_map(|service| {
                let place = self.settlement_place(service)?;
                let dist = squared_distance(position, place.position());
                // Keep the whole established stable apron usable by returning players.
                let apron = service.id == "mount_stable"
                    && self.stable().is_some_and(|area| area.contains(position));
                ((apron || dist <= i128::from(place.radius_cm).pow(2))
                    && self.clear_attack_line(position, place.position()))
                .then_some((dist, service))
            })
            .min_by(|(a, left), (b, right)| a.cmp(b).then_with(|| left.id.cmp(&right.id)))
            .map(|(_, service)| service)
    }
}

fn squared_distance(a: Position, b: Position) -> i128 {
    i128::from(a.x_cm.abs_diff(b.x_cm)).pow(2) + i128::from(a.z_cm.abs_diff(b.z_cm)).pow(2)
}

fn label_ok(text: &LocalizedText, max: usize) -> bool {
    [&text.pt_br, &text.en_us].iter().all(|s| {
        !s.trim().is_empty() && s.chars().count() <= max && !s.chars().any(char::is_control)
    })
}

fn connected(service: &str, capability: &str) -> bool {
    // ECO02/ECO03: buy, sell and barter are served by Universal NPC Commerce, and refine,
    // components and recipes by the Universal Crafting Core; ECO04 adds weapon crafting,
    // upgrades and repairs to that core. The authority refuses to start when an available
    // counter has no bound merchant or station.
    matches!(
        (service, capability),
        ("explorer_bank", "bank")
            | ("mount_stable", "mounts")
            | ("resource_farm", "farmer")
            | (_, "buy" | "sell" | "barter")
            // ECO07: supply orders at productive establishments, on the same merchant.
            | (_, "orders")
            | (_, "refine" | "components" | "recipes")
            | (_, "craft" | "upgrade" | "repair" | "gear")
            // ECO05: the stable installs and removes mount gear through its own service.
            | ("mount_stable", "saddles" | "armor")
            // ECO06 / ADR-0064: the stable and the Botica recover and heal; the lodge pages the
            // wanted board and sells regional survey charts.
            | ("mount_stable" | "frontier_apothecary", "recovery")
            | ("explorer_lodge", "wanted" | "charts")
            // ADR-0052: the ranch shows its stock and sells individual dinosaurs.
            | ("grand_ranch", "exhibits" | "mount_trade")
            // ADR-0056: the outfitter and the armoury preview wearables on the explorer.
            | ("explorer_outfitter" | "ancestral_armory", "fitting")
            // ADR-0057: Lawless Frontier clan hall and world event center counters.
            | ("clan_hall", "my_clan" | "invites" | "alliances")
            | ("world_event_center", "active" | "rewards")
            // ADR-0067: any resident may host Chronicles quests; the quest engine serves them.
            | (_, "quests")
            // ADR-0070: the Arena Master and the Duel Organizer open the arena panel.
            | ("arena_master" | "arena_duels", "arena")
    )
}

pub(super) fn validate(region: &RegionDefinition) -> Result<(), CatalogError> {
    let err = |field| invalid(CatalogErrorClass::InvalidDefinition, region.key(), field);
    let mut ids = BTreeSet::new();
    let mut occupants = BTreeSet::new();
    let mut markers = BTreeSet::new();
    let mut buildings = BTreeSet::new();
    for service in region.settlement_services() {
        let npc = &service.npc;
        let place = region
            .settlement_place(service)
            .ok_or_else(|| err("settlement.marker_id"))?;
        if !valid_key(&service.id)
            || !valid_key(&service.sector)
            || !ids.insert(&service.id)
            || !markers.insert(&service.marker_id)
            || !buildings.insert(&service.structure_id)
            || !region.structures().iter().any(|s| {
                s.key() == service.structure_id && s.kind() == super::StructureKind::Building
            })
        {
            return Err(err("settlement.structure"));
        }
        if !label_ok(&service.description, 240)
            || !(100..=500).contains(&place.radius_cm)
            || !region.is_safe_zone(place.position())
            || !region.is_walkable(place.position(), 45)
        {
            return Err(err("settlement.counter"));
        }
        let npc_pos = Position::new(npc.x_cm, npc.z_cm);
        if !valid_key(&npc.id)
            || !occupants.insert(&npc.id)
            || npc.name.trim().is_empty()
            || npc.name.chars().count() > 40
            || npc.name.chars().any(char::is_control)
            || !label_ok(&npc.role, 64)
            || !super::npc_voice::valid(
                npc.gender,
                npc.age_band,
                npc.temperament.as_deref(),
                npc.voice_profile_id.as_deref(),
            )
            || !valid_key(&npc.model)
            || !valid_key(&npc.animation)
            || !(-180..=180).contains(&npc.yaw_deg)
            || !region.is_walkable(npc_pos, 20)
            || !region.is_safe_zone(npc_pos)
            || squared_distance(npc_pos, place.position()) > i128::from(place.radius_cm).pow(2)
        {
            return Err(err("settlement.npc"));
        }
        let mut capabilities = BTreeSet::new();
        if service.capabilities.is_empty()
            || service.capabilities.iter().any(|c| {
                !valid_key(&c.id)
                    || !capabilities.insert(&c.id)
                    || !label_ok(&c.label, 64)
                    || c.allowed_reputations
                        .as_ref()
                        .is_some_and(|l| l.is_empty() || l.len() > crate::Reputation::COUNT)
                    || (c.availability == ServiceAvailability::Available
                        && !connected(&service.id, &c.id))
            })
        {
            return Err(err("settlement.capabilities"));
        }
    }
    Ok(())
}
