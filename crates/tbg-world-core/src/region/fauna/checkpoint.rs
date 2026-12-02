//! Dynamic herd state for a tick-boundary handoff against the same catalog.

use super::state::{Member, Territory};
use crate::{EntityHandle, Tick};
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(in crate::region) struct TerritoryImage {
    next_spawn: Tick,
    since_elite: Vec<u16>,
    members: Vec<Member>,
}

impl Territory {
    pub(in crate::region) fn checkpoint(&self) -> TerritoryImage {
        TerritoryImage {
            next_spawn: self.next_spawn,
            since_elite: self.populations.iter().map(|p| p.since_elite).collect(),
            members: self.members.clone(),
        }
    }

    pub(in crate::region) fn restore(&mut self, image: TerritoryImage) {
        self.next_spawn = image.next_spawn;
        self.members = image.members;
        for (population, count) in self.populations.iter_mut().zip(image.since_elite) {
            population.since_elite = count;
        }
    }
}

impl TerritoryImage {
    pub(in crate::region) fn matches(
        &self,
        definition: &Territory,
        mut owns: impl FnMut(usize, EntityHandle) -> bool,
    ) -> bool {
        self.since_elite.len() == definition.populations.len()
            && self.members.len() == definition.members.len()
            && self
                .members
                .iter()
                .zip(&definition.members)
                .enumerate()
                .all(|(i, (member, expected))| {
                    member.population == expected.population
                        && (!member.elite
                            || definition.populations[expected.population].elite.is_some())
                        && member.handle.is_none_or(|handle| owns(i, handle))
                })
    }
}
