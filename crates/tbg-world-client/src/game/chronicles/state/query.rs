//! Read-only questions the interface asks of the journal: a quest's state, its displayed step and
//! the authoritative count of each objective. Display only; the server decides every transition.

use tbg_world_protocol::ChronicleStatus;

use super::{ActiveQuest, Chronicles};
use crate::game::chronicles::catalog::{Objective, Quest, Step};

/// Where a quest stands for this explorer, as the last view says.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::game) enum QuestState {
    /// Not offered now (requirements unmet, prepared, or out of period).
    Locked,
    /// May be accepted; `expires_unix` is the contract period end, `0` for a one-time quest.
    Offered {
        expires_unix: u32,
    },
    Active,
    /// Every objective met; the reward waits for the claim.
    Ready,
    Done,
}

impl Chronicles {
    pub(in crate::game) fn state(&self, quest: &str) -> QuestState {
        if let Some(row) = self.row(quest) {
            return match row.status {
                ChronicleStatus::Ready => QuestState::Ready,
                ChronicleStatus::Active => QuestState::Active,
            };
        }
        if let Some(offer) = self.offers.iter().find(|o| o.quest == quest) {
            return QuestState::Offered {
                expires_unix: offer.expires_unix,
            };
        }
        if self.done.contains(quest) {
            QuestState::Done
        } else {
            QuestState::Locked
        }
    }

    pub(in crate::game) fn row(&self, quest: &str) -> Option<&ActiveQuest> {
        self.active.iter().find(|q| q.quest == quest)
    }

    pub(in crate::game) fn trust_of(&self, npc: &str) -> u8 {
        self.trust.get(npc).copied().unwrap_or(0)
    }
}

/// The authoritative count of every objective of `quest`, in catalog order; missing ones read 0.
pub(in crate::game) fn counts<'a>(
    quest: &'a Quest,
    row: Option<&'a ActiveQuest>,
) -> impl Iterator<Item = (usize, &'a Objective, u32)> + 'a {
    quest.objectives().enumerate().map(move |(i, (step, o))| {
        let count = row
            .and_then(|r| r.counts.get(i))
            .map_or(0, |c| u32::from(*c));
        (step, o, count.min(o.count))
    })
}

fn step_met(step: &Step, counts: impl Iterator<Item = u32>) -> bool {
    let mut met = counts.zip(&step.objectives).map(|(c, o)| c >= o.count);
    if step.any() {
        met.any(|m| m)
    } else {
        met.all(|m| m)
    }
}

/// The step the journal shows: the first one whose objectives the server has not counted as met,
/// or the last step once all are met.
pub(in crate::game) fn shown_step(quest: &Quest, row: Option<&ActiveQuest>) -> usize {
    let all: Vec<u32> = counts(quest, row).map(|(_, _, c)| c).collect();
    let mut offset = 0;
    for (index, step) in quest.steps.iter().enumerate() {
        let len = step.objectives.len();
        if !step_met(step, all[offset..offset + len].iter().copied()) {
            return index;
        }
        offset += len;
    }
    quest.steps.len().saturating_sub(1)
}
