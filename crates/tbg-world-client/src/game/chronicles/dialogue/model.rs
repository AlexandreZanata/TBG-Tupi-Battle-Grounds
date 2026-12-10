//! What an NPC says and offers (`ADR-0067` §7, C-D01): the quests it gives or receives, the line the
//! catalog writes for each quest's state, and the actions the explorer may ask for. Pure, so the
//! choice of line and action is tested without a renderer.

use crate::game::chronicles::{
    catalog::{ChronicleCatalog, Localized, Quest, WaypointAt},
    state::{Chronicles, QuestState, query},
};

/// Which catalog line the giver speaks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::game) enum Line {
    Offer,
    Active,
    Ready,
    Done,
}

impl Line {
    pub(super) fn cue(self) -> &'static str {
        match self {
            Self::Offer => "offer",
            Self::Active => "active",
            Self::Ready => "ready",
            Self::Done => "done",
        }
    }
}

/// What the explorer may ask the NPC for.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(in crate::game) struct Actions {
    pub accept: bool,
    pub claim: bool,
    pub deliver: bool,
}

impl Actions {
    /// The action Enter performs: claim first, then delivery, then acceptance.
    pub(in crate::game) fn primary(self) -> Option<Primary> {
        if self.claim {
            Some(Primary::Claim)
        } else if self.deliver {
            Some(Primary::Deliver)
        } else if self.accept {
            Some(Primary::Accept)
        } else {
            None
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::game) enum Primary {
    Accept,
    Claim,
    Deliver,
}

#[derive(Clone, Debug)]
pub(in crate::game) struct Entry<'a> {
    pub quest: &'a Quest,
    pub state: QuestState,
    pub line: Line,
    pub actions: Actions,
}

impl Entry<'_> {
    pub(in crate::game) fn text(&self) -> &Localized {
        let d = &self.quest.dialogue;
        match self.line {
            Line::Offer => &d.offer,
            Line::Active => &d.active,
            Line::Ready => &d.ready,
            Line::Done => &d.done,
        }
    }
}

/// Whether the shown step still waits for items handed to `npc`.
fn awaits_delivery(quest: &Quest, journal: &Chronicles, npc: &str) -> bool {
    let row = journal.row(&quest.id);
    let step = query::shown_step(quest, row);
    query::counts(quest, row).any(|(s, o, count)| {
        let to_npc = match &o.waypoint {
            Some(w) => matches!(&w.at, WaypointAt::Npc(id) if id == npc),
            None => quest.turn_in.as_deref() == Some(npc),
        };
        s == step && o.kind == "deliver_item" && count < o.count && to_npc
    })
}

fn entry<'a>(quest: &'a Quest, journal: &Chronicles, npc: &str) -> Option<Entry<'a>> {
    let gives = quest.giver.as_deref() == Some(npc);
    let receives = quest.turn_in.as_deref() == Some(npc) || (quest.turn_in.is_none() && gives);
    let state = journal.state(&quest.id);
    let (line, actions) = match state {
        QuestState::Offered { .. } if gives => (
            Line::Offer,
            Actions {
                accept: true,
                ..Actions::default()
            },
        ),
        QuestState::Ready if receives => (
            Line::Ready,
            Actions {
                claim: true,
                ..Actions::default()
            },
        ),
        QuestState::Active => (
            Line::Active,
            Actions {
                deliver: awaits_delivery(quest, journal, npc),
                ..Actions::default()
            },
        ),
        QuestState::Ready if gives => (Line::Active, Actions::default()),
        QuestState::Done if gives || receives => (Line::Done, Actions::default()),
        _ => return None,
    };
    Some(Entry {
        quest,
        state,
        line,
        actions,
    })
}

fn rank(entry: &Entry) -> u8 {
    match (entry.line, entry.actions.deliver) {
        (Line::Ready, _) => 0,
        (_, true) => 1,
        (Line::Offer, _) => 2,
        (Line::Active, _) => 3,
        (Line::Done, _) => 4,
    }
}

/// Every quest `npc` has business with, the most urgent first; done quests only when nothing else.
pub(in crate::game) fn entries<'a>(
    catalog: &'a ChronicleCatalog,
    journal: &Chronicles,
    npc: &'a str,
) -> Vec<Entry<'a>> {
    let mut list: Vec<Entry> = catalog
        .for_npc(npc)
        .filter_map(|q| entry(q, journal, npc))
        .collect();
    list.sort_by_key(rank);
    if list.iter().any(|e| e.line != Line::Done) {
        list.retain(|e| e.line != Line::Done);
    } else if let Some(last) = list.pop() {
        // The most recent farewell line is enough.
        list = vec![last];
    }
    list
}

/// Whether opening this NPC's counter should report a conversation (`Talk`): it gives or receives a
/// listed quest, or an open quest asks to speak with it.
pub(in crate::game) fn talks(catalog: &ChronicleCatalog, journal: &Chronicles, npc: &str) -> bool {
    catalog.for_npc(npc).next().is_some()
        || journal.active.iter().any(|row| {
            catalog.quest(&row.quest).is_some_and(|q| {
                q.objectives()
                    .any(|(_, o)| o.kind == "interact_with_npc" && o.target == npc)
            })
        })
}
