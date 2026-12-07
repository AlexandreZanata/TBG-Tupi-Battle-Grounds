//! The shared, immutable Chronicles context the owner builds once from the loaded catalogs
//! (`ADR-0067` P-01): the objective index, NPC and place positions resolved from the world
//! catalog, and the bounded event inbox every authoritative site writes to in O(1).

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use tbg_world_backend::content::{BackendCatalog, QuestObjectiveKind};
use tbg_world_backend::quests::{ChronicleEvent, ChronicleIndex, norm};
use tbg_world_core::{CharacterId, Position, RegionId, content::Catalog};

use super::metrics::ChronicleTotals;
use crate::persistence::ground::rules::Hunting;

/// Events waiting for the next Chronicles pass; beyond this the oldest work is dropped and
/// counted rather than letting a burst grow memory (`ADR-0067` §2).
pub(super) const MAX_INBOX: usize = 4_096;
/// Default radius of a structure that declares no footprint.
const STRUCTURE_RADIUS_CM: i32 = 1_200;
/// How close an explorer must stand to an NPC to talk, deliver or claim.
pub(super) const NPC_REACH_CM: i64 = 600;

/// A settlement NPC position.
#[derive(Clone, Copy, Debug)]
pub(super) struct NpcSpot {
    pub region: RegionId,
    pub position: Position,
}

/// A spatial objective target: a map place, a counter or a structure.
#[derive(Clone, Copy, Debug)]
pub(super) struct Spot {
    pub region: RegionId,
    pub position: Position,
    pub radius_cm: i32,
}

pub(crate) struct ChroniclesRuntime {
    pub(super) hunting: Arc<Hunting>,
    pub(super) index: Arc<ChronicleIndex>,
    pub(super) npcs: HashMap<String, NpcSpot>,
    pub(super) spots: HashMap<(QuestObjectiveKind, String), Vec<Spot>>,
    pub(super) spatial: HashSet<Arc<str>>,
    /// Whether any objective needs the party/clan context (C-C01).
    pub(super) has_group: bool,
    /// Normalised region keys by region id (index `id - 1`).
    pub(super) region_keys: Vec<String>,
    pub(super) inbox: Vec<(CharacterId, ChronicleEvent)>,
    pub(super) totals: ChronicleTotals,
}

fn spot(region: RegionId, position: Position, radius_cm: i32) -> Spot {
    Spot {
        region,
        position,
        radius_cm: radius_cm.max(100),
    }
}

impl ChroniclesRuntime {
    pub(crate) fn new(hunting: Arc<Hunting>, world: &Catalog) -> Self {
        let index = Arc::new(ChronicleIndex::build(&hunting.catalog));
        let mut npcs = HashMap::new();
        let mut spots: HashMap<(QuestObjectiveKind, String), Vec<Spot>> = HashMap::new();
        let mut region_keys = Vec::new();
        for region in world.ordered_regions() {
            let Some(id) = world.region_id(region.key()) else {
                continue;
            };
            let slot = usize::try_from(id.get().saturating_sub(1)).unwrap_or(usize::MAX);
            if region_keys.len() <= slot {
                region_keys.resize(slot + 1, String::new());
            }
            region_keys[slot] = norm(region.key());
            for place in region.map_places() {
                let at = spot(id, place.position(), i32::from(place.radius_cm));
                for kind in [
                    QuestObjectiveKind::ReachLocation,
                    QuestObjectiveKind::VisitBuilding,
                ] {
                    spots.entry((kind, norm(&place.id))).or_default().push(at);
                }
            }
            for service in region.settlement_services() {
                npcs.insert(
                    service.npc.id.clone(),
                    NpcSpot {
                        region: id,
                        position: Position::new(service.npc.x_cm, service.npc.z_cm),
                    },
                );
                if let Some(place) = region.settlement_place(service) {
                    spots
                        .entry((QuestObjectiveKind::VisitBuilding, norm(&service.id)))
                        .or_default()
                        .push(spot(id, place.position(), i32::from(place.radius_cm)));
                }
            }
            for structure in region.structures() {
                let radius = structure.footprint().map_or(STRUCTURE_RADIUS_CM, |b| {
                    let (min, max) = (b.min(), b.max());
                    ((max.x_cm - min.x_cm).max(max.z_cm - min.z_cm) / 2).max(STRUCTURE_RADIUS_CM)
                });
                spots
                    .entry((QuestObjectiveKind::VisitBuilding, norm(structure.key())))
                    .or_default()
                    .push(spot(id, structure.position(), radius));
            }
        }
        let spatial = index.spatial_quests().iter().cloned().collect();
        let has_group = hunting
            .catalog
            .quests
            .values()
            .any(|q| q.objectives().any(|(_, o)| o.group.is_some()));
        Self {
            has_group,
            hunting,
            index,
            npcs,
            spots,
            spatial,
            region_keys,
            inbox: Vec::new(),
            totals: ChronicleTotals::default(),
        }
    }

    pub(crate) fn catalog(&self) -> &BackendCatalog {
        &self.hunting.catalog
    }

    pub(crate) fn region_key(&self, region: RegionId) -> Option<&str> {
        let slot = usize::try_from(region.get().checked_sub(1)?).ok()?;
        self.region_keys
            .get(slot)
            .map(String::as_str)
            .filter(|k| !k.is_empty())
    }

    /// Queues one authoritative event. O(1): a kind no quest names costs one hash lookup.
    pub(crate) fn emit(&mut self, character: CharacterId, event: ChronicleEvent) {
        self.totals.hook_calls = self.totals.hook_calls.saturating_add(1);
        if !self.index.reacts_to(event.kind) || event.qty == 0 {
            return;
        }
        if self.inbox.len() >= MAX_INBOX {
            self.totals.hook_dropped = self.totals.hook_dropped.saturating_add(1);
            return;
        }
        self.inbox.push((character, event));
    }

    /// `kind` on `target` with an optional region, as one event.
    /// Whether any catalog objective reacts to `kind` (the O(1) hook guard, `ADR-0067` §2).
    pub(crate) fn reacts_to(&self, kind: QuestObjectiveKind) -> bool {
        self.index.reacts_to(kind)
    }

    pub(crate) fn emit_kind(
        &mut self,
        character: CharacterId,
        kind: QuestObjectiveKind,
        target: &str,
        qty: u32,
        region: Option<RegionId>,
    ) {
        if !self.index.reacts_to(kind) {
            self.totals.hook_calls = self.totals.hook_calls.saturating_add(1);
            return;
        }
        let mut event = ChronicleEvent::new(kind, target, qty);
        if let Some(key) = region.and_then(|r| self.region_key(r)) {
            event.region = Some(key.to_string());
        }
        self.emit(character, event);
    }

    /// Items entering the bag by a quest-relevant route (`collect_item`).
    pub(crate) fn emit_collect(
        &mut self,
        character: CharacterId,
        item: &str,
        qty: u32,
        region: Option<RegionId>,
    ) {
        self.emit_kind(
            character,
            QuestObjectiveKind::CollectItem,
            item,
            qty,
            region,
        );
    }
}
