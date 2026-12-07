//! The marker each NPC shows one explorer, derived from that explorer's quest state
//! (`ADR-0067` P-06). Never shared between explorers.

use std::collections::BTreeMap;

use crate::content::{BackendCatalog, QuestCategory, QuestDef, RiskNotice};

use super::character::CharacterQuests;
use super::progress::QuestStatus;

/// What floats over an NPC. The numeric values are wire values (`ADR-0067` W-04).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
#[repr(u8)]
pub enum Marker {
    /// Grey question mark: a quest of this NPC is in progress.
    InProgress = 1,
    /// Blue exclamation mark: a side quest is available.
    SideAvailable = 2,
    /// Red exclamation mark: a dangerous or competitive quest is available.
    Perilous = 3,
    /// Gold exclamation mark: a campaign quest is available.
    MainAvailable = 4,
    /// Gold question mark: a quest is ready to hand in here.
    ReadyToTurnIn = 5,
    /// Green check: finished a moment ago.
    RecentlyDone = 6,
}

impl Marker {
    pub fn from_wire(value: u8) -> Option<Self> {
        Some(match value {
            1 => Self::InProgress,
            2 => Self::SideAvailable,
            3 => Self::Perilous,
            4 => Self::MainAvailable,
            5 => Self::ReadyToTurnIn,
            6 => Self::RecentlyDone,
            _ => return None,
        })
    }

    /// Display priority: a quest to hand in outranks everything.
    fn priority(self) -> u8 {
        match self {
            Self::ReadyToTurnIn => 6,
            Self::MainAvailable => 5,
            Self::Perilous => 4,
            Self::SideAvailable => 3,
            Self::InProgress => 2,
            Self::RecentlyDone => 1,
        }
    }
}

fn offer_marker(def: &QuestDef) -> Marker {
    if matches!(def.risk, RiskNotice::Lawless | RiskNotice::Competitive)
        || def.category == QuestCategory::Competitive
    {
        Marker::Perilous
    } else if def.category == QuestCategory::Main {
        Marker::MainAvailable
    } else {
        Marker::SideAvailable
    }
}

fn raise(map: &mut BTreeMap<String, Marker>, npc: &str, marker: Marker) {
    map.entry(npc.to_string())
        .and_modify(|m| {
            if marker.priority() > m.priority() {
                *m = marker;
            }
        })
        .or_insert(marker);
}

impl CharacterQuests {
    /// Markers for every NPC that has something to show this explorer. `offers` are the
    /// contracts drawn for the current periods.
    pub fn markers(
        &self,
        catalog: &BackendCatalog,
        offers: &[String],
        recently_done: &[String],
    ) -> BTreeMap<String, Marker> {
        let mut out = BTreeMap::new();
        for def in catalog.quests.values() {
            let Some(giver) = def.giver.as_deref() else {
                continue;
            };
            if def.is_contract() && !offers.contains(&def.id) {
                continue;
            }
            if self.can_offer(def) {
                raise(&mut out, giver, offer_marker(def));
            }
        }
        for progress in self.active.values() {
            let Some(def) = catalog.quests.get(&progress.quest_id) else {
                continue;
            };
            let hand_in = def.turn_in.as_deref().or(def.giver.as_deref());
            match (progress.status, hand_in) {
                (QuestStatus::Ready, Some(npc)) => raise(&mut out, npc, Marker::ReadyToTurnIn),
                (QuestStatus::Active, Some(npc)) => raise(&mut out, npc, Marker::InProgress),
                _ => {}
            }
        }
        for id in recently_done {
            if let Some(def) = catalog.quests.get(id)
                && let Some(npc) = def.turn_in.as_deref().or(def.giver.as_deref())
            {
                raise(&mut out, npc, Marker::RecentlyDone);
            }
        }
        out
    }
}
