//! Immutable catalog index from event key to the objectives that react to it (`ADR-0067` P-01).
//! Built once per catalog and shared by every explorer; a kill never scans other quests.

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use crate::content::{BackendCatalog, QuestDef, QuestObjectiveKind};

use super::event::{ANY, ChronicleEvent, norm};

/// One objective that reacts to an event key.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ObjRef {
    pub quest: Arc<str>,
    pub step: u8,
    pub objective: u8,
}

/// The index over every quest of a catalog.
#[derive(Debug, Clone, Default)]
pub struct ChronicleIndex {
    /// Kind, then normalised target: a lookup borrows the event's target and never allocates.
    by_key: HashMap<QuestObjectiveKind, HashMap<Box<str>, Vec<ObjRef>>>,
    kinds: HashSet<QuestObjectiveKind>,
    /// Quests whose objectives need position sampling (`reach_location`, `visit_building`).
    spatial: Vec<Arc<str>>,
}

impl ChronicleIndex {
    pub fn build(catalog: &BackendCatalog) -> Self {
        let mut index = Self::default();
        for def in catalog.quests.values() {
            index.add(def);
        }
        index
    }

    fn add(&mut self, def: &QuestDef) {
        let id: Arc<str> = Arc::from(def.id.as_str());
        let mut spatial = false;
        for (step, s) in def.steps.iter().enumerate() {
            for (objective, o) in s.objectives.iter().enumerate() {
                self.kinds.insert(o.kind);
                spatial |= matches!(
                    o.kind,
                    QuestObjectiveKind::ReachLocation | QuestObjectiveKind::VisitBuilding
                );
                self.by_key
                    .entry(o.kind)
                    .or_default()
                    .entry(norm(&o.target).into_boxed_str())
                    .or_default()
                    .push(ObjRef {
                        quest: id.clone(),
                        step: step as u8,
                        objective: objective as u8,
                    });
            }
        }
        if spatial {
            self.spatial.push(id);
        }
    }

    /// The objectives an event can advance: exact target plus the wildcard.
    pub fn matching<'a>(&'a self, event: &'a ChronicleEvent) -> impl Iterator<Item = &'a ObjRef> {
        let targets = self.by_key.get(&event.kind);
        let exact = targets.and_then(|t| t.get(event.target.as_str()));
        let any = targets
            .filter(|_| event.target != ANY)
            .and_then(|t| t.get(ANY));
        exact.into_iter().chain(any).flatten()
    }

    /// Whether any quest reacts to this kind at all (a cheap early-out for hot paths).
    pub fn reacts_to(&self, kind: QuestObjectiveKind) -> bool {
        self.kinds.contains(&kind)
    }

    /// Quests that need the server to sample a position.
    pub fn spatial_quests(&self) -> &[Arc<str>] {
        &self.spatial
    }
}
