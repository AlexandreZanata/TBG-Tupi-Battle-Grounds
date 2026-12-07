//! What the journal lists and offers (`ADR-0067` §7, C-J01): the chapter tree, the quests by
//! state, the contract board and the actions a quest's detail allows. Pure, so the grouping and
//! the action rules are tested without a renderer.

use crate::game::chronicles::{
    catalog::{ChronicleCatalog, Quest},
    state::{Chronicles, QuestState},
};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(in crate::game) enum Tab {
    #[default]
    Campaign,
    Quests,
    Contracts,
    Trust,
}

impl Tab {
    pub(in crate::game) const ALL: [Tab; 4] =
        [Tab::Campaign, Tab::Quests, Tab::Contracts, Tab::Trust];

    pub(in crate::game) fn next(self, back: bool) -> Self {
        let at = Self::ALL.iter().position(|t| *t == self).unwrap_or(0);
        let n = Self::ALL.len();
        Self::ALL[(at + if back { n - 1 } else { 1 }) % n]
    }

    /// Whether the tab has a quest list and detail.
    pub(in crate::game) fn lists(self) -> bool {
        self != Tab::Trust
    }
}

/// A group heading of the list.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::game) enum Heading {
    /// Index into the catalog's chapters.
    Chapter(usize),
    Ready,
    Active,
    Offered,
    Done,
    Daily,
    Weekly,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::game) enum Row {
    Heading(Heading),
    /// Index into the catalog's quests.
    Quest(usize),
    /// How many quests of the chapter above are not revealed yet.
    Hidden(usize),
}

fn group(
    catalog: &ChronicleCatalog,
    out: &mut Vec<Row>,
    heading: Heading,
    keep: impl Fn(&Quest) -> bool,
) {
    let start = out.len();
    out.extend(
        catalog
            .quests
            .iter()
            .enumerate()
            .filter(|(_, q)| keep(q))
            .map(|(i, _)| Row::Quest(i)),
    );
    if out.len() > start {
        out.insert(start, Row::Heading(heading));
    }
}

/// The rows of a tab, headings included; empty groups are left out.
pub(in crate::game) fn rows(
    catalog: &ChronicleCatalog,
    journal: &Chronicles,
    tab: Tab,
) -> Vec<Row> {
    let mut out = Vec::new();
    let state = |q: &Quest| journal.state(&q.id);
    match tab {
        Tab::Campaign => {
            // Revealed quests by chapter; the locked rest folds into one line per chapter.
            for (index, chapter) in catalog.meta.chapters.iter().enumerate() {
                let inside = |q: &Quest| q.chapter.as_deref() == Some(chapter.id.as_str());
                let hidden = catalog
                    .quests
                    .iter()
                    .filter(|q| inside(q) && state(q) == QuestState::Locked)
                    .count();
                let start = out.len();
                group(catalog, &mut out, Heading::Chapter(index), |q| {
                    inside(q) && state(q) != QuestState::Locked
                });
                if hidden > 0 {
                    if out.len() == start {
                        out.push(Row::Heading(Heading::Chapter(index)));
                    }
                    out.push(Row::Hidden(hidden));
                }
            }
        }
        Tab::Quests => {
            let story = |q: &Quest| !q.is_contract();
            group(catalog, &mut out, Heading::Ready, |q| {
                story(q) && state(q) == QuestState::Ready
            });
            group(catalog, &mut out, Heading::Active, |q| {
                story(q) && state(q) == QuestState::Active
            });
            group(catalog, &mut out, Heading::Offered, |q| {
                story(q) && matches!(state(q), QuestState::Offered { .. })
            });
            group(catalog, &mut out, Heading::Done, |q| {
                story(q) && state(q) == QuestState::Done
            });
        }
        Tab::Contracts => {
            let shown = |q: &Quest| q.is_contract() && state(q) != QuestState::Locked;
            group(catalog, &mut out, Heading::Daily, |q| {
                shown(q) && q.repeat == "daily"
            });
            group(catalog, &mut out, Heading::Weekly, |q| {
                shown(q) && q.repeat != "daily"
            });
        }
        Tab::Trust => {}
    }
    out
}

/// The quest indices of a list, for keyboard selection.
pub(in crate::game) fn quests(rows: &[Row]) -> impl Iterator<Item = usize> + '_ {
    rows.iter().filter_map(|r| match r {
        Row::Quest(i) => Some(*i),
        Row::Heading(_) | Row::Hidden(_) => None,
    })
}

/// What the detail of a quest lets the explorer ask for.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(in crate::game) struct DetailActions {
    /// `Some(true)` when the quest is the tracked one.
    pub track: Option<bool>,
    pub abandon: bool,
    pub accept: bool,
    pub claim: bool,
    /// The quest is accepted or claimed in person: the detail points at the NPC instead.
    pub in_person: bool,
}

/// Quests with a giver are accepted in conversation; quests settled by an NPC are claimed beside
/// it. Contracts and quests without an NPC are handled from the journal. The server decides.
pub(in crate::game) fn actions(
    quest: &Quest,
    state: QuestState,
    tracked: Option<&str>,
) -> DetailActions {
    let open = matches!(state, QuestState::Active | QuestState::Ready);
    let desk = quest.is_contract() || quest.giver.is_none();
    let settles_alone = quest.turn_in.is_none() && quest.giver.is_none();
    DetailActions {
        track: open.then(|| tracked == Some(quest.id.as_str())),
        abandon: open && quest.abandonable,
        accept: matches!(state, QuestState::Offered { .. }) && desk,
        claim: state == QuestState::Ready && settles_alone,
        in_person: (matches!(state, QuestState::Offered { .. }) && !desk)
            || (state == QuestState::Ready && !settles_alone),
    }
}

/// The NPC the explorer should see in person for this quest, if any.
pub(in crate::game) fn contact(quest: &Quest, state: QuestState) -> Option<&str> {
    match state {
        QuestState::Offered { .. } => quest.giver.as_deref(),
        _ => quest.turn_in.as_deref().or(quest.giver.as_deref()),
    }
}
