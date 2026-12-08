//! Declarative Chronicles of the Frontier content: chapters, quests, steps, objectives, rewards,
//! contracts and NPC trust (`ADR-0067`). Pure data; the engine lives in `crate::quests`.

use serde::{Deserialize, Serialize};

use super::ItemQty;

/// Longest permitted quest, chapter, objective or title identifier.
pub const MAX_CHRONICLE_ID: usize = 48;
/// Most steps one quest may chain.
pub const MAX_QUEST_STEPS: usize = 6;
/// Most objectives one step may hold.
pub const MAX_STEP_OBJECTIVES: usize = 6;
/// Largest `count` one objective may require.
pub const MAX_OBJECTIVE_COUNT: u32 = 10_000;

/// A text in the two shipped languages. Both are required (`ADR-0067` C-T01).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Localized {
    pub pt_br: String,
    pub en_us: String,
}

impl Localized {
    pub fn get(&self, portuguese: bool) -> &str {
        if portuguese { &self.pt_br } else { &self.en_us }
    }
}

/// Server-driven objective kinds. The original six keep their names (`BE015`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum QuestObjectiveKind {
    // The six original kinds.
    KillCreature,
    CollectItem,
    DeliverItem,
    VisitRegion,
    InteractWithNpc,
    CraftItem,
    // Places and movement.
    VisitBuilding,
    ReachLocation,
    DiscoverArea,
    UsePassage,
    // Combat.
    KillAlpha,
    KillBandit,
    NaturalAttack,
    UseWeapon,
    // Commerce and production.
    BuyItem,
    SellItem,
    Barter,
    RefineItem,
    UpgradeItem,
    RepairItem,
    SupplyOrder,
    CaravanDelivery,
    // Inventory, bank and mount care.
    EquipItem,
    BankDeposit,
    BankWithdraw,
    UseConsumable,
    Mount,
    Dismount,
    RecoverMount,
    EvolveMount,
    // Events and interface acknowledgements.
    WorldEvent,
    UiAction,
    // ADR-0070 Ancestral Arena: target `duel`, `group` or `*`.
    ArenaEnter,
    ArenaBout,
    ArenaWin,
}

impl QuestObjectiveKind {
    /// Every kind, in declaration order.
    pub const ALL: [Self; 35] = [
        Self::KillCreature,
        Self::CollectItem,
        Self::DeliverItem,
        Self::VisitRegion,
        Self::InteractWithNpc,
        Self::CraftItem,
        Self::VisitBuilding,
        Self::ReachLocation,
        Self::DiscoverArea,
        Self::UsePassage,
        Self::KillAlpha,
        Self::KillBandit,
        Self::NaturalAttack,
        Self::UseWeapon,
        Self::BuyItem,
        Self::SellItem,
        Self::Barter,
        Self::RefineItem,
        Self::UpgradeItem,
        Self::RepairItem,
        Self::SupplyOrder,
        Self::CaravanDelivery,
        Self::EquipItem,
        Self::BankDeposit,
        Self::BankWithdraw,
        Self::UseConsumable,
        Self::Mount,
        Self::Dismount,
        Self::RecoverMount,
        Self::EvolveMount,
        Self::WorldEvent,
        Self::UiAction,
        Self::ArenaEnter,
        Self::ArenaBout,
        Self::ArenaWin,
    ];

    /// Whether the live server emits events for this kind. A kind that is not emitted may only
    /// appear in `Availability::Prepared` quests, which are never offered (`ADR-0067` C-O03).
    pub const fn emitted(self) -> bool {
        !matches!(self, Self::EvolveMount)
    }

    /// Kinds the client reports and the server cannot verify beyond the report (`UiAction`).
    pub const fn client_reported(self) -> bool {
        matches!(self, Self::UiAction)
    }

    /// Whether a target of `*` (any) is meaningful for this kind.
    pub const fn allows_wildcard(self) -> bool {
        !matches!(
            self,
            Self::VisitRegion
                | Self::DiscoverArea
                | Self::VisitBuilding
                | Self::ReachLocation
                | Self::UsePassage
                | Self::InteractWithNpc
                | Self::UiAction
        )
    }
}

/// How a step's objectives combine.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StepMode {
    /// Simultaneous: every objective must be met.
    #[default]
    All,
    /// Alternative: any one objective completes the step.
    Any,
}

/// Where the Ancestral Trail should lead for an objective. Resolved by the client against the
/// region content; validated against the world catalog (`ADR-0067` C-N01).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "snake_case")]
pub enum WaypointTarget {
    /// A settlement NPC (`resident-…`) of the region.
    Npc(String),
    /// A named map place of the region (`map_places[].id`).
    Place(String),
    /// A fauna territory home (`territories[].id`).
    Territory(String),
    /// A passage trigger (`passages[].id`).
    Passage(String),
    /// A literal point in centimetres.
    Point { x_cm: i32, z_cm: i32 },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Waypoint {
    pub region: String,
    pub at: WaypointTarget,
}

/// A requirement that other explorers fight alongside (`ADR-0067` C-C01).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GroupRule {
    /// A party of at least two online members in the same region.
    Party,
    /// A clan with at least two online members in the same region.
    Clan,
    /// Either of the above.
    Any,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ObjectiveDef {
    /// Unique within the quest; progress is stored under it, so it never changes once shipped.
    pub id: String,
    pub kind: QuestObjectiveKind,
    /// A catalog id, a region key, a place id, or `*` where the kind allows it.
    pub target: String,
    #[serde(default = "one_count")]
    pub count: u32,
    pub text: Localized,
    /// Only events in this region count.
    #[serde(default)]
    pub region: Option<String>,
    /// Counted from existing authoritative state when the step opens (e.g. a weapon already
    /// equipped). Only the kinds the server can read back (`equip_item`, `mount`) honour it.
    #[serde(default)]
    pub retroactive: bool,
    #[serde(default)]
    pub waypoint: Option<Waypoint>,
    /// While incomplete, this character's kills of the named creature always leave the objective
    /// item on the ground, up to the remaining count. Bounded, never repeatable (`C-O05`).
    #[serde(default)]
    pub guaranteed_drop_from: Option<String>,
    #[serde(default)]
    pub group: Option<GroupRule>,
}

const fn one_count() -> u32 {
    1
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StepDef {
    pub id: String,
    #[serde(default)]
    pub mode: StepMode,
    /// The short instruction shown as the step title.
    pub title: Localized,
    pub objectives: Vec<ObjectiveDef>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum QuestCategory {
    Main,
    Side,
    Daily,
    Weekly,
    Regional,
    Trust,
    Emergent,
    Cooperative,
    Competitive,
    Justice,
    Legendary,
}

impl QuestCategory {
    pub const ALL: [Self; 11] = [
        Self::Main,
        Self::Side,
        Self::Daily,
        Self::Weekly,
        Self::Regional,
        Self::Trust,
        Self::Emergent,
        Self::Cooperative,
        Self::Competitive,
        Self::Justice,
        Self::Legendary,
    ];
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Difficulty {
    Trivial,
    Easy,
    #[default]
    Normal,
    Hard,
    Elite,
    Legendary,
}

/// The risk the explorer must be told about before accepting (`ADR-0067` C-R02).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RiskNotice {
    #[default]
    Safe,
    /// Hostile fauna outside the cities.
    Wild,
    /// Red zones: explorers may attack and loot one another.
    Lawless,
    /// A contested objective others may also be racing for.
    Competitive,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RepeatPolicy {
    #[default]
    Once,
    /// A new occurrence per server day (UTC).
    Daily,
    /// A new occurrence per server ISO week (UTC).
    Weekly,
}

/// Whether the quest is playable now or waits for a system that does not exist yet.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Availability {
    #[default]
    Live,
    Prepared,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TrustGrant {
    pub npc: String,
    pub points: u8,
}

/// A reward bundle. XP is deliberately absent: no quest pays experience in this milestone
/// (`ADR-0067` C-X01); mount evolution stays driven by combat and care.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RewardDef {
    /// Tupi Coins minted from the `quest_rewards` issuance source.
    #[serde(default)]
    pub coins: u32,
    #[serde(default)]
    pub items: Vec<ItemQty>,
    #[serde(default)]
    pub trust: Vec<TrustGrant>,
    /// Region keys whose survey chart the reward unlocks.
    #[serde(default)]
    pub charts: Vec<String>,
    /// Title ids from the meta document.
    #[serde(default)]
    pub titles: Vec<String>,
}

impl RewardDef {
    pub fn is_empty(&self) -> bool {
        self.coins == 0
            && self.items.is_empty()
            && self.trust.is_empty()
            && self.charts.is_empty()
            && self.titles.is_empty()
    }
}

/// Short lines the giver speaks, by quest state (`ADR-0067` C-D01).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DialogueDef {
    pub offer: Localized,
    pub active: Localized,
    pub ready: Localized,
    pub done: Localized,
}

/// A quest, chain link or contract template.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct QuestDef {
    /// Permanent identifier; never reused.
    pub id: String,
    /// Bumped when the structure changes; progress maps by objective id across revisions.
    #[serde(default = "one_revision")]
    pub revision: u32,
    pub category: QuestCategory,
    #[serde(default)]
    pub chapter: Option<String>,
    /// Sort key inside the chapter or list.
    #[serde(default)]
    pub order: u16,
    pub title: Localized,
    pub summary: Localized,
    /// Settlement NPC that offers the quest. Absent: offered from the journal.
    #[serde(default)]
    pub giver: Option<String>,
    /// Settlement NPC that receives the claim. Absent: claimed from the journal when ready.
    #[serde(default)]
    pub turn_in: Option<String>,
    #[serde(default)]
    pub region: Option<String>,
    #[serde(default)]
    pub difficulty: Difficulty,
    #[serde(default)]
    pub recommended_level: Option<u8>,
    #[serde(default)]
    pub risk: RiskNotice,
    /// Quests that must be fully claimed first.
    #[serde(default)]
    pub requires: Vec<String>,
    /// Minimum trust, in percent, with the giver.
    #[serde(default)]
    pub requires_trust: u8,
    #[serde(default)]
    pub repeat: RepeatPolicy,
    /// Contract pool; daily and weekly templates of one pool are drawn per period.
    #[serde(default)]
    pub pool: Option<String>,
    #[serde(default)]
    pub availability: Availability,
    /// Offered to a character with a pending campaign without asking.
    #[serde(default)]
    pub auto_accept: bool,
    #[serde(default)]
    pub abandonable: bool,
    pub steps: Vec<StepDef>,
    pub dialogue: DialogueDef,
    #[serde(default)]
    pub rewards: RewardDef,
}

const fn one_revision() -> u32 {
    1
}

impl QuestDef {
    pub fn objectives(&self) -> impl Iterator<Item = (usize, &ObjectiveDef)> {
        self.steps
            .iter()
            .enumerate()
            .flat_map(|(s, step)| step.objectives.iter().map(move |o| (s, o)))
    }

    pub fn is_contract(&self) -> bool {
        self.repeat != RepeatPolicy::Once
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ChapterDef {
    pub id: String,
    pub order: u16,
    pub title: Localized,
    pub summary: Localized,
    /// The region whose real environment illustrates the chapter.
    pub art_region: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TrustLevelDef {
    pub id: String,
    /// Percent at which the level starts.
    pub at: u8,
    pub label: Localized,
}

/// A one-time gift at a trust threshold, claimed with the quest that crosses it (`C-S04`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TrustMilestoneDef {
    pub npc: String,
    pub at: u8,
    pub reward: RewardDef,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TitleDef {
    pub id: String,
    pub name: Localized,
}

/// How many contracts of each period one explorer is offered, and the coin ceiling per period.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ContractLimits {
    pub daily_slots: u8,
    pub weekly_slots: u8,
    pub daily_coin_cap: u32,
    pub weekly_coin_cap: u32,
}

/// The `quests/meta.json` document.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ChroniclesMeta {
    pub chapters: Vec<ChapterDef>,
    pub contracts: ContractLimits,
    pub trust_levels: Vec<TrustLevelDef>,
    #[serde(default)]
    pub trust_milestones: Vec<TrustMilestoneDef>,
    #[serde(default)]
    pub titles: Vec<TitleDef>,
}

impl ChroniclesMeta {
    pub fn chapter(&self, id: &str) -> Option<&ChapterDef> {
        self.chapters.iter().find(|c| c.id == id)
    }

    pub fn title(&self, id: &str) -> Option<&TitleDef> {
        self.titles.iter().find(|t| t.id == id)
    }

    /// The trust level an explorer standing at `percent` holds.
    pub fn trust_level(&self, percent: u8) -> Option<&TrustLevelDef> {
        self.trust_levels.iter().rev().find(|l| l.at <= percent)
    }
}

impl Default for ChroniclesMeta {
    fn default() -> Self {
        let text = |pt: &str, en: &str| Localized {
            pt_br: pt.into(),
            en_us: en.into(),
        };
        Self {
            chapters: Vec::new(),
            contracts: ContractLimits {
                daily_slots: 0,
                weekly_slots: 0,
                daily_coin_cap: 0,
                weekly_coin_cap: 0,
            },
            trust_levels: vec![TrustLevelDef {
                id: "unknown".into(),
                at: 0,
                label: text("Desconhecido", "Stranger"),
            }],
            trust_milestones: Vec::new(),
            titles: Vec::new(),
        }
    }
}
