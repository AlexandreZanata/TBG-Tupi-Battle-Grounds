//! Where every settlement NPC stands (`ADR-0067` §3, C-N01): NPC ids are the region JSON resident
//! ids, so quests, markers, dialogue and the trail resolve them through this one index, built once.

use bevy::prelude::*;
use tbg_world_core::{
    Position, RegionId,
    content::{Catalog, LocalizedText},
};

#[derive(Clone, Debug)]
pub(in crate::game) struct NpcEntry {
    pub id: String,
    pub name: String,
    pub role: LocalizedText,
    pub model: String,
    pub region: RegionId,
    pub region_key: String,
    pub at: Position,
    /// Index of its counter in the region's `settlement_services`.
    pub service: usize,
    /// The counter offers the `quests` capability: the dialogue opens there.
    pub quests: bool,
}

#[derive(Resource, Default)]
pub(in crate::game) struct NpcDirectory {
    entries: Vec<NpcEntry>,
}

impl NpcDirectory {
    pub(in crate::game) fn build(catalog: &Catalog) -> Self {
        let mut entries = Vec::new();
        for region in catalog.regions() {
            let Some(id) = catalog.region_id(region.key()) else {
                continue;
            };
            for (service, s) in region.settlement_services().iter().enumerate() {
                entries.push(NpcEntry {
                    id: s.npc.id.clone(),
                    name: s.npc.name.clone(),
                    role: s.npc.role.clone(),
                    model: s.npc.model.clone(),
                    region: id,
                    region_key: region.key().to_owned(),
                    at: Position::new(s.npc.x_cm, s.npc.z_cm),
                    service,
                    quests: s.offers("quests"),
                });
            }
        }
        Self { entries }
    }

    pub(in crate::game) fn get(&self, id: &str) -> Option<&NpcEntry> {
        self.entries.iter().find(|e| e.id == id)
    }

    /// The NPCs of one region.
    pub(in crate::game) fn in_region(&self, region: RegionId) -> impl Iterator<Item = &NpcEntry> {
        self.entries.iter().filter(move |e| e.region == region)
    }

    /// The NPC at a region's counter.
    pub(in crate::game) fn at_counter(
        &self,
        region: RegionId,
        service: usize,
    ) -> Option<&NpcEntry> {
        self.entries
            .iter()
            .find(|e| e.region == region && e.service == service)
    }
}

pub(super) fn setup(mut commands: Commands, catalog: Res<crate::game::GameCatalog>) {
    commands.insert_resource(NpcDirectory::build(&catalog.0));
}
