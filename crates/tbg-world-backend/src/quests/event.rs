//! Authoritative gameplay events the Chronicles engine consumes (`ADR-0067`).

use crate::content::QuestObjectiveKind;

/// Lowercases an id and unifies `-` with `_`, so world JSON (`capybara-juvenile`) and backend
/// JSON (`capybara_juvenile`) share one namespace.
pub fn norm(id: &str) -> String {
    id.trim().to_ascii_lowercase().replace('-', "_")
}

/// The wildcard target an objective may name.
pub const ANY: &str = "*";

/// Whether the actor fought beside another explorer when the event happened.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct GroupContext {
    pub party: bool,
    pub clan: bool,
}

impl GroupContext {
    pub fn satisfies(self, rule: crate::content::GroupRule) -> bool {
        use crate::content::GroupRule::{Any, Clan, Party};
        match rule {
            Party => self.party,
            Clan => self.clan,
            Any => self.party || self.clan,
        }
    }
}

/// One thing that happened to one explorer, already committed by the authority.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChronicleEvent {
    pub kind: QuestObjectiveKind,
    /// Normalised with [`norm`].
    pub target: String,
    pub qty: u32,
    /// Normalised region key where it happened, when it matters.
    pub region: Option<String>,
    pub group: GroupContext,
}

impl ChronicleEvent {
    pub fn new(kind: QuestObjectiveKind, target: &str, qty: u32) -> Self {
        Self {
            kind,
            target: norm(target),
            qty,
            region: None,
            group: GroupContext::default(),
        }
    }

    pub fn in_region(mut self, region: &str) -> Self {
        self.region = Some(norm(region));
        self
    }

    pub fn with_group(mut self, group: GroupContext) -> Self {
        self.group = group;
        self
    }
}
