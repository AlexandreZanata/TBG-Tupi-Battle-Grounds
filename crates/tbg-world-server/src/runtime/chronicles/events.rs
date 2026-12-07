//! Applies authoritative events to resident journals (`ADR-0067` §2): the inbox drained once a
//! tick, the party/clan context of `group` objectives (C-C01) and the retroactive objectives a
//! newly opened step reads from live state. An explorer with nothing open pays one map lookup.

use std::collections::HashMap;

use tbg_world_backend::content::QuestObjectiveKind as K;
use tbg_world_backend::quests::{ANY, Change, ChronicleEvent, GroupContext};
use tbg_world_core::{CharacterId, RegionId};

use super::super::{Owner, Resident};
use super::catalog::ChroniclesRuntime;
use super::resident::ResidentChronicles;
use super::unix_ms;

/// Applies one event and records what the client must see. Returns quests whose step opened.
pub(super) fn apply(
    rt: &mut ChroniclesRuntime,
    r: &mut ResidentChronicles,
    event: &ChronicleEvent,
    now_ms: u64,
) -> Vec<String> {
    if !r.ready() || r.quests.active.is_empty() {
        return Vec::new();
    }
    let changes = r.quests.apply(&rt.index, rt.catalog(), event, now_ms);
    record(rt, r, changes)
}

pub(super) fn record(
    rt: &mut ChroniclesRuntime,
    r: &mut ResidentChronicles,
    changes: Vec<Change>,
) -> Vec<String> {
    let mut opened = Vec::new();
    for change in changes {
        rt.totals.events_applied = rt.totals.events_applied.saturating_add(1);
        match change {
            Change::Progress { quest, .. } | Change::Ready { quest } => {
                r.changed.insert(quest);
            }
            Change::StepAdvanced { quest, .. } => {
                r.changed.insert(quest.clone());
                opened.push(quest);
            }
        }
    }
    opened
}

/// Party and clan members online per region, built only when a `group` objective could care.
#[derive(Default)]
struct Groups {
    parties: HashMap<(u64, RegionId), u32>,
    clans: HashMap<(u64, RegionId), u32>,
}

impl Groups {
    fn build(residents: &std::collections::BTreeMap<CharacterId, Resident>) -> Self {
        let mut groups = Self::default();
        for resident in residents.values().filter(|r| r.session.is_some()) {
            let region = resident.handle.region;
            if let Some(party) = resident.lawless.party_id {
                *groups.parties.entry((party, region)).or_default() += 1;
            }
            if let Some(clan) = resident.lawless.guild_id {
                *groups.clans.entry((clan, region)).or_default() += 1;
            }
        }
        groups
    }

    fn context(&self, resident: &Resident) -> GroupContext {
        let region = resident.handle.region;
        let near = |map: &HashMap<(u64, RegionId), u32>, id: Option<u64>| {
            id.is_some_and(|id| map.get(&(id, region)).copied().unwrap_or(0) >= 2)
        };
        GroupContext {
            party: near(&self.parties, resident.lawless.party_id),
            clan: near(&self.clans, resident.lawless.guild_id),
        }
    }
}

impl Owner {
    /// Drains the inbox: O(events), never a scan of other explorers' quests.
    pub(super) fn drain_chronicle_events(&mut self) {
        if self.chronicles.inbox.is_empty() {
            return;
        }
        let events = std::mem::take(&mut self.chronicles.inbox);
        let mut groups: Option<Groups> = None;
        let now_ms = unix_ms();
        for (character, mut event) in events {
            let open = self
                .residents
                .get(&character)
                .is_some_and(|r| r.chronicles.ready() && !r.chronicles.quests.active.is_empty());
            if !open {
                continue;
            }
            if self.chronicles.has_group {
                let groups = groups.get_or_insert_with(|| Groups::build(&self.residents));
                if let Some(resident) = self.residents.get(&character) {
                    event.group = groups.context(resident);
                }
            }
            let Some(resident) = self.residents.get_mut(&character) else {
                continue;
            };
            let opened = apply(
                &mut self.chronicles,
                &mut resident.chronicles,
                &event,
                now_ms,
            );
            for quest in opened {
                self.open_step(character, &quest, now_ms);
            }
        }
    }

    /// Counts the retroactive objectives of a step that just opened from live state.
    pub(super) fn open_step(&mut self, character: CharacterId, quest: &str, now_ms: u64) {
        // A step chain is at most six long (C-O01).
        let mut pending = vec![quest.to_string()];
        let mut guard = 0;
        while let Some(quest) = pending.pop() {
            guard += 1;
            if guard > 8 {
                break;
            }
            let Some(resident) = self.residents.get(&character) else {
                return;
            };
            let targets = resident
                .chronicles
                .quests
                .retroactive(self.chronicles.catalog(), &quest);
            if targets.is_empty() {
                continue;
            }
            let view = self
                .world
                .region(resident.handle.region)
                .and_then(|region| region.entity_view(resident.handle).ok());
            let Some(view) = view else {
                continue;
            };
            let mut events = Vec::new();
            for (kind, _) in targets {
                let holds = match kind {
                    // A rider with no parked mount is in the saddle.
                    K::Mount => view.parked_mount.is_none(),
                    K::EquipItem => view.weapon_id != tbg_world_protocol::UNARMED_SLOT,
                    _ => false,
                };
                if holds {
                    events.push(ChronicleEvent::new(kind, ANY, 1));
                }
            }
            let Some(resident) = self.residents.get_mut(&character) else {
                return;
            };
            for event in events {
                pending.extend(apply(
                    &mut self.chronicles,
                    &mut resident.chronicles,
                    &event,
                    now_ms,
                ));
            }
        }
    }
}
