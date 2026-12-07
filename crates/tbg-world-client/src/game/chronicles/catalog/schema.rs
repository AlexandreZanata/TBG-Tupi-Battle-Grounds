//! Slim serde mirror of the Chronicles quest catalog (`content/backend/quests/*.json`, `ADR-0067`):
//! only what the journal, dialogue, tracker and trail display. Unknown fields are ignored, so the
//! client keeps parsing a catalog that grows fields the backend owns (pools, drops, groups).

use serde::Deserialize;

/// A text in the two shipped languages.
#[derive(Clone, Debug, Default, Deserialize, PartialEq, Eq)]
pub(in crate::game) struct Localized {
    pub pt_br: String,
    pub en_us: String,
}

/// Where the Ancestral Trail leads for an objective, as the catalog names it.
#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub(in crate::game) enum WaypointAt {
    Npc(String),
    Place(String),
    Territory(String),
    Passage(String),
    Point { x_cm: i32, z_cm: i32 },
}

#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
pub(in crate::game) struct Waypoint {
    pub region: String,
    pub at: WaypointAt,
}

#[derive(Clone, Debug, Deserialize)]
pub(in crate::game) struct Objective {
    pub id: String,
    /// `QuestObjectiveKind` in snake case; kept as text so a new kind never breaks the client.
    pub kind: String,
    pub target: String,
    #[serde(default = "one")]
    pub count: u32,
    pub text: Localized,
    #[serde(default)]
    pub region: Option<String>,
    #[serde(default)]
    pub waypoint: Option<Waypoint>,
}

#[derive(Clone, Debug, Deserialize)]
pub(in crate::game) struct Step {
    pub id: String,
    /// `all` (simultaneous) or `any` (alternative).
    #[serde(default = "all")]
    pub mode: String,
    pub title: Localized,
    pub objectives: Vec<Objective>,
}

impl Step {
    pub(in crate::game) fn any(&self) -> bool {
        self.mode == "any"
    }
}

#[derive(Clone, Debug, Deserialize)]
pub(in crate::game) struct ItemReward {
    pub item_id: String,
    pub qty: u32,
}

#[derive(Clone, Debug, Deserialize)]
pub(in crate::game) struct TrustReward {
    pub npc: String,
    pub points: u8,
}

#[derive(Clone, Debug, Default, Deserialize)]
pub(in crate::game) struct Rewards {
    #[serde(default)]
    pub coins: u32,
    #[serde(default)]
    pub items: Vec<ItemReward>,
    #[serde(default)]
    pub trust: Vec<TrustReward>,
    #[serde(default)]
    pub charts: Vec<String>,
    #[serde(default)]
    pub titles: Vec<String>,
}

#[derive(Clone, Debug, Deserialize)]
pub(in crate::game) struct Dialogue {
    pub offer: Localized,
    pub active: Localized,
    pub ready: Localized,
    pub done: Localized,
}

#[derive(Clone, Debug, Deserialize)]
pub(in crate::game) struct Quest {
    pub id: String,
    pub category: String,
    #[serde(default)]
    pub chapter: Option<String>,
    #[serde(default)]
    pub order: u16,
    pub title: Localized,
    pub summary: Localized,
    #[serde(default)]
    pub giver: Option<String>,
    #[serde(default)]
    pub turn_in: Option<String>,
    #[serde(default)]
    pub region: Option<String>,
    #[serde(default = "normal")]
    pub difficulty: String,
    #[serde(default)]
    pub recommended_level: Option<u8>,
    #[serde(default = "safe")]
    pub risk: String,
    #[serde(default)]
    pub requires_trust: u8,
    #[serde(default = "once")]
    pub repeat: String,
    #[serde(default = "live")]
    pub availability: String,
    #[serde(default)]
    pub abandonable: bool,
    pub steps: Vec<Step>,
    pub dialogue: Dialogue,
    #[serde(default)]
    pub rewards: Rewards,
}

impl Quest {
    /// Objectives in wire order: steps first, then objectives within a step (`counts` follow it).
    pub(in crate::game) fn objectives(&self) -> impl Iterator<Item = (usize, &Objective)> {
        self.steps
            .iter()
            .enumerate()
            .flat_map(|(s, step)| step.objectives.iter().map(move |o| (s, o)))
    }

    pub(in crate::game) fn is_contract(&self) -> bool {
        self.repeat != "once"
    }

    /// `availability: prepared` quests are never offered and the journal hides them (C-O03).
    pub(in crate::game) fn listed(&self) -> bool {
        self.availability != "prepared"
    }
}

#[derive(Clone, Debug, Deserialize)]
pub(in crate::game) struct Chapter {
    pub id: String,
    pub order: u16,
    pub title: Localized,
    pub summary: Localized,
}

#[derive(Clone, Debug, Deserialize)]
pub(in crate::game) struct TrustLevel {
    pub at: u8,
    pub label: Localized,
}

#[derive(Clone, Debug, Deserialize)]
pub(in crate::game) struct Title {
    pub id: String,
    pub name: Localized,
}

#[derive(Clone, Copy, Debug, Default, Deserialize)]
pub(in crate::game) struct ContractLimits {
    pub daily_slots: u8,
    pub weekly_slots: u8,
    pub daily_coin_cap: u32,
    pub weekly_coin_cap: u32,
}

#[derive(Clone, Debug, Deserialize)]
pub(in crate::game) struct Meta {
    pub chapters: Vec<Chapter>,
    pub contracts: ContractLimits,
    pub trust_levels: Vec<TrustLevel>,
    #[serde(default)]
    pub titles: Vec<Title>,
}

impl Meta {
    /// The trust level an explorer standing at `percent` holds.
    pub(in crate::game) fn trust_level(&self, percent: u8) -> Option<&TrustLevel> {
        self.trust_levels.iter().rev().find(|l| l.at <= percent)
    }

    pub(in crate::game) fn title(&self, id: &str) -> Option<&Title> {
        self.titles.iter().find(|t| t.id == id)
    }
}

/// One quest file: `{ "quests": [...] }`.
#[derive(Deserialize)]
pub(super) struct QuestFile {
    pub quests: Vec<Quest>,
}

fn one() -> u32 {
    1
}
fn all() -> String {
    "all".into()
}
fn normal() -> String {
    "normal".into()
}
fn safe() -> String {
    "safe".into()
}
fn once() -> String {
    "once".into()
}
fn live() -> String {
    "live".into()
}
