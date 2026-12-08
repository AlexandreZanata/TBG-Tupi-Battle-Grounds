//! Catalog validation for the Chronicles (`ADR-0067` C-V01..C-V20). Collects every problem so an
//! author sees them all at once; the server refuses to activate a catalog with any.

use std::collections::{BTreeMap, BTreeSet};

use crate::error::{BackendError, BackendResult};

use super::chronicles::{
    Availability, Difficulty, Localized, MAX_CHRONICLE_ID, MAX_OBJECTIVE_COUNT, MAX_QUEST_STEPS,
    MAX_STEP_OBJECTIVES, ObjectiveDef, QuestCategory, QuestDef, QuestObjectiveKind as K,
    RepeatPolicy, RewardDef,
};
use super::{BackendCatalog, RecipeCategory, RecipeStatus};

/// Largest coin payout one quest may declare, by difficulty (`ADR-0067` C-R03).
pub const fn coin_ceiling(difficulty: Difficulty) -> u32 {
    match difficulty {
        Difficulty::Trivial => 10,
        Difficulty::Easy => 40,
        Difficulty::Normal => 90,
        Difficulty::Hard => 200,
        Difficulty::Elite => 400,
        Difficulty::Legendary => 800,
    }
}

/// Acknowledgements the client may report; the server cannot verify them beyond the report.
pub const UI_ACTIONS: [&str; 8] = [
    "bag_opened",
    "journal_opened",
    "map_opened",
    "mount_inspected",
    "controls_read",
    "camera_toggled",
    "target_selected",
    "weapon_reloaded",
];

/// Organisation keys `kill_bandit` may name.
pub const BANDIT_ORGS: [&str; 3] = ["ash_claw", "iron_fang", "frost_crown"];

/// World event kinds `world_event` may name.
pub const WORLD_EVENT_KINDS: [&str; 2] = ["ancestral_treasure", "ancestral_vein"];

/// A UI-only objective may only guard rewards this small (`ADR-0067` C-O04).
const UI_ONLY_COIN_CEILING: u32 = 15;

fn valid_id(id: &str) -> bool {
    id.len() >= 3
        && id.len() <= MAX_CHRONICLE_ID
        && id.as_bytes()[0].is_ascii_lowercase()
        && id
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_')
}

/// Step and objective ids are local to a quest, so they may be short.
fn valid_local_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 32
        && id.as_bytes()[0].is_ascii_lowercase()
        && id
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_')
}

fn valid_key(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 64
        && id.as_bytes()[0].is_ascii_lowercase()
        && id
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-' || b == b'_')
}

fn text_ok(text: &Localized, max: usize) -> bool {
    [&text.pt_br, &text.en_us].iter().all(|s| {
        !s.trim().is_empty() && s.chars().count() <= max && !s.chars().any(char::is_control)
    })
}

struct Report(Vec<String>);

impl Report {
    fn add(&mut self, quest: &str, message: impl std::fmt::Display) {
        self.0.push(format!("{quest}: {message}"));
    }
}

impl BackendCatalog {
    /// Every problem of the Chronicles content, in a stable order.
    pub fn chronicle_problems(&self) -> Vec<String> {
        let mut report = Report(Vec::new());
        self.check_meta(&mut report);
        let obtainable = self.obtainable_items();
        for def in self.quests.values() {
            self.check_quest(def, &obtainable, &mut report);
        }
        self.check_graph(&mut report);
        report.0
    }

    pub(super) fn validate_quests(&self) -> BackendResult<()> {
        self.validate_region_keys()?;
        let problems = self.chronicle_problems();
        if problems.is_empty() {
            return Ok(());
        }
        let shown = problems
            .iter()
            .take(24)
            .cloned()
            .collect::<Vec<_>>()
            .join("; ");
        let more = problems.len().saturating_sub(24);
        Err(BackendError::ContentValidation(format!(
            "invalid chronicles ({} problems): {shown}{}",
            problems.len(),
            if more > 0 {
                format!("; and {more} more")
            } else {
                String::new()
            }
        )))
    }

    fn check_meta(&self, report: &mut Report) {
        let meta = &self.chronicles;
        let mut chapters = BTreeSet::new();
        let mut orders = BTreeSet::new();
        for c in &meta.chapters {
            if !valid_id(&c.id) || !chapters.insert(c.id.as_str()) {
                report.add(
                    "meta",
                    format!("chapter id {:?} is invalid or repeated", c.id),
                );
            }
            if !orders.insert(c.order) {
                report.add(
                    "meta",
                    format!("chapter {} repeats order {}", c.id, c.order),
                );
            }
            if !text_ok(&c.title, 60) || !text_ok(&c.summary, 240) || !valid_key(&c.art_region) {
                report.add(
                    "meta",
                    format!("chapter {} has bad text or art_region", c.id),
                );
            }
        }
        let levels = &meta.trust_levels;
        if levels.first().is_none_or(|l| l.at != 0)
            || levels.windows(2).any(|w| w[0].at >= w[1].at)
            || levels.iter().any(|l| l.at > 100 || !text_ok(&l.label, 40))
        {
            report.add(
                "meta",
                "trust_levels must start at 0, ascend and stay within 100",
            );
        }
        let titles: BTreeSet<&str> = meta.titles.iter().map(|t| t.id.as_str()).collect();
        if titles.len() != meta.titles.len()
            || meta
                .titles
                .iter()
                .any(|t| !valid_id(&t.id) || !text_ok(&t.name, 48))
        {
            report.add(
                "meta",
                "titles must have unique ids and short bilingual names",
            );
        }
        let limits = meta.contracts;
        if limits.daily_slots > 8 || limits.weekly_slots > 6 {
            report.add("meta", "too many contract slots");
        }
        let has = |repeat| self.quests.values().any(|q| q.repeat == repeat);
        if (has(RepeatPolicy::Daily) && (limits.daily_slots == 0 || limits.daily_coin_cap == 0))
            || (has(RepeatPolicy::Weekly)
                && (limits.weekly_slots == 0 || limits.weekly_coin_cap == 0))
        {
            report.add(
                "meta",
                "contract templates exist but their slots or coin cap are zero",
            );
        }
        for m in &meta.trust_milestones {
            if !valid_key(&m.npc) || m.at == 0 || m.at > 100 {
                report.add("meta", format!("trust milestone for {} is invalid", m.npc));
            }
            self.check_reward("meta", &m.reward, Difficulty::Hard, report);
        }
    }

    fn check_quest(&self, def: &QuestDef, obtainable: &BTreeSet<&str>, report: &mut Report) {
        let id = def.id.as_str();
        if !valid_id(id) {
            report.add(
                id,
                "id must be 3-48 chars of [a-z0-9_] starting with a letter",
            );
        }
        if def.revision == 0 {
            report.add(id, "revision must start at 1");
        }
        if !text_ok(&def.title, 60) || !text_ok(&def.summary, 240) {
            report.add(
                id,
                "title and summary need both languages (title <= 60, summary <= 240)",
            );
        }
        let d = &def.dialogue;
        if ![&d.offer, &d.active, &d.ready, &d.done]
            .iter()
            .all(|t| text_ok(t, 280))
        {
            report.add(
                id,
                "every dialogue line needs both languages and at most 280 characters",
            );
        }
        match def.chapter.as_deref() {
            Some(c) if self.chronicles.chapter(c).is_none() => {
                report.add(id, format!("unknown chapter {c}"));
            }
            None if def.category == QuestCategory::Main => {
                report.add(id, "a main quest needs a chapter");
            }
            _ => {}
        }
        for npc in def.giver.iter().chain(def.turn_in.iter()) {
            if !valid_key(npc) {
                report.add(id, format!("npc id {npc:?} is malformed"));
            }
        }
        if let Some(region) = &def.region
            && !valid_key(region)
        {
            report.add(id, format!("region {region:?} is malformed"));
        }
        self.check_repeat(def, report);
        self.check_steps(def, obtainable, report);
        self.check_reward(id, &def.rewards, def.difficulty, report);
        let ui_only = def.objectives().any(|(_, o)| o.kind.client_reported());
        if ui_only && def.rewards.coins > UI_ONLY_COIN_CEILING {
            report.add(
                id,
                format!(
                    "a quest with ui_action objectives may pay at most {UI_ONLY_COIN_CEILING} coins"
                ),
            );
        }
        let unavailable = def.objectives().any(|(_, o)| !o.kind.emitted());
        if unavailable && def.availability == Availability::Live {
            report.add(
                id,
                "uses an objective kind the server does not emit yet; mark it prepared",
            );
        }
        if def.auto_accept && (def.category != QuestCategory::Main || !def.requires.is_empty()) {
            report.add(id, "auto_accept is reserved for the first main quest");
        }
        if def.abandonable && (def.category == QuestCategory::Main || def.is_contract()) {
            report.add(id, "main quests and contracts cannot be abandoned");
        }
        for r in &def.requires {
            match self.quests.get(r) {
                None => report.add(id, format!("requires unknown quest {r}")),
                Some(p) if p.id == def.id => report.add(id, "requires itself"),
                Some(p) if p.repeat != RepeatPolicy::Once => {
                    report.add(
                        id,
                        format!("requires {r}, which repeats and can never stay claimed"),
                    );
                }
                Some(p)
                    if def.availability == Availability::Live
                        && p.availability != Availability::Live =>
                {
                    report.add(id, format!("live quest requires prepared quest {r}"));
                }
                Some(_) => {}
            }
        }
        if def.requires_trust > 100 || (def.requires_trust > 0 && def.giver.is_none()) {
            report.add(id, "requires_trust needs a giver and at most 100");
        }
    }

    fn check_repeat(&self, def: &QuestDef, report: &mut Report) {
        let id = def.id.as_str();
        let category_repeat = match def.category {
            QuestCategory::Daily => RepeatPolicy::Daily,
            QuestCategory::Weekly => RepeatPolicy::Weekly,
            _ => RepeatPolicy::Once,
        };
        if def.repeat != category_repeat {
            report.add(
                id,
                "daily and weekly categories, and only they, must declare the matching repeat",
            );
        }
        if def.is_contract() && (def.pool.is_none() || def.auto_accept) {
            report.add(id, "a contract needs a pool and cannot auto_accept");
        }
        if !def.is_contract() && def.pool.is_some() {
            report.add(id, "pool is only for contracts");
        }
    }

    fn check_steps(&self, def: &QuestDef, obtainable: &BTreeSet<&str>, report: &mut Report) {
        let id = def.id.as_str();
        if def.steps.is_empty() || def.steps.len() > MAX_QUEST_STEPS {
            report.add(id, format!("needs 1..={MAX_QUEST_STEPS} steps"));
        }
        let mut step_ids = BTreeSet::new();
        let mut objective_ids = BTreeSet::new();
        for step in &def.steps {
            if !valid_local_id(&step.id)
                || !step_ids.insert(step.id.as_str())
                || !text_ok(&step.title, 120)
            {
                report.add(
                    id,
                    format!("step {:?} has a bad id, repeats, or lacks a title", step.id),
                );
            }
            if step.objectives.is_empty() || step.objectives.len() > MAX_STEP_OBJECTIVES {
                report.add(
                    id,
                    format!(
                        "step {} needs 1..={MAX_STEP_OBJECTIVES} objectives",
                        step.id
                    ),
                );
            }
            for o in &step.objectives {
                if !valid_local_id(&o.id) || !objective_ids.insert(o.id.as_str()) {
                    report.add(
                        id,
                        format!("objective id {:?} is invalid or repeated", o.id),
                    );
                }
                self.check_objective(def, o, obtainable, report);
            }
        }
    }

    fn check_objective(
        &self,
        def: &QuestDef,
        o: &ObjectiveDef,
        obtainable: &BTreeSet<&str>,
        report: &mut Report,
    ) {
        let id = def.id.as_str();
        let at = |m: &str| format!("objective {}: {m}", o.id);
        if o.count == 0 || o.count > MAX_OBJECTIVE_COUNT || !text_ok(&o.text, 160) {
            report.add(
                id,
                at("count must be 1..=10000 and text needs both languages"),
            );
        }
        let wildcard = o.target == "*";
        if wildcard && !o.kind.allows_wildcard() {
            report.add(id, at(&format!("{:?} cannot target *", o.kind)));
        }
        let target = o.target.as_str();
        if !wildcard && !valid_key(target) {
            report.add(id, at(&format!("target {target:?} is malformed")));
        }
        let item = |t: &str| self.items.contains_key(t);
        let exists = match o.kind {
            K::KillCreature | K::KillAlpha => wildcard || self.creature_known(target),
            K::KillBandit => {
                wildcard
                    || BANDIT_ORGS.contains(&target)
                    || (target.starts_with("bandit_") && self.creature_known(target))
            }
            K::BankDeposit | K::BankWithdraw => wildcard || target == "coins" || item(target),
            K::CollectItem
            | K::DeliverItem
            | K::BuyItem
            | K::SellItem
            | K::Barter
            | K::EquipItem
            | K::UseConsumable
            | K::UseWeapon => wildcard || item(target),
            K::CraftItem => self.recipe_for(
                target,
                &[
                    RecipeCategory::Weapons,
                    RecipeCategory::Armor,
                    RecipeCategory::Saddles,
                    RecipeCategory::Accessories,
                    RecipeCategory::Consumables,
                    RecipeCategory::Wear,
                ],
                wildcard,
            ),
            K::RefineItem => self.recipe_for(
                target,
                &[RecipeCategory::Refinement, RecipeCategory::Components],
                wildcard,
            ),
            K::UpgradeItem => self.recipe_for(target, &[RecipeCategory::Upgrade], wildcard),
            K::RepairItem => self.recipe_for(target, &[RecipeCategory::Repair], wildcard),
            K::SupplyOrder => wildcard || self.shops.contains_key(target),
            K::WorldEvent => wildcard || WORLD_EVENT_KINDS.contains(&target),
            K::UiAction => UI_ACTIONS.contains(&target),
            // ADR-0070: the arena field, or a bout kind.
            K::ArenaEnter => wildcard || target == "field",
            K::ArenaBout | K::ArenaWin => wildcard || target == "duel" || target == "group",
            K::Mount
            | K::Dismount
            | K::NaturalAttack
            | K::RecoverMount
            | K::EvolveMount
            | K::CaravanDelivery => wildcard,
            // Resolved against the world catalog by the cross-validation.
            K::VisitRegion
            | K::DiscoverArea
            | K::VisitBuilding
            | K::ReachLocation
            | K::UsePassage
            | K::InteractWithNpc => true,
        };
        if !exists {
            report.add(
                id,
                at(&format!(
                    "{:?} target {target:?} does not exist or has no available recipe",
                    o.kind
                )),
            );
        }
        if matches!(o.kind, K::ReachLocation | K::UsePassage) && o.region.is_none() {
            report.add(id, at("needs a region to resolve its place"));
        }
        if matches!(o.kind, K::DeliverItem) && def.giver.is_none() && def.turn_in.is_none() {
            report.add(id, at("a delivery needs an NPC to hand the items to"));
        }
        if matches!(o.kind, K::DeliverItem)
            && (wildcard || self.items.get(target).is_some_and(|item| !item.stackable))
        {
            // Deliveries take stack units from the bag (`ADR-0067` §4); instances never.
            report.add(id, at("a delivery must name a stackable item"));
        }
        if matches!(o.kind, K::CollectItem | K::DeliverItem)
            && !wildcard
            && !obtainable.contains(target)
        {
            report.add(
                id,
                at(&format!(
                    "item {target} has no source in loot, shops, recipes or rewards"
                )),
            );
        }
        if o.retroactive && !matches!(o.kind, K::EquipItem | K::Mount) {
            report.add(id, at("only equip_item and mount can be retroactive"));
        }
        if let Some(from) = &o.guaranteed_drop_from
            && (o.kind != K::CollectItem
                || def.repeat != RepeatPolicy::Once
                || !self.creature_known(from))
        {
            report.add(id, at("guaranteed_drop_from needs collect_item, a one-time quest and a known creature"));
        }
        if o.group.is_some()
            && !matches!(
                o.kind,
                K::KillCreature
                    | K::KillAlpha
                    | K::KillBandit
                    | K::CollectItem
                    | K::WorldEvent
                    | K::UseWeapon
                    | K::NaturalAttack
            )
        {
            report.add(
                id,
                at("group rules only fit combat, collection and world event objectives"),
            );
        }
        for region in o.region.iter().chain(o.waypoint.iter().map(|w| &w.region)) {
            if !valid_key(region) {
                report.add(id, at(&format!("region {region:?} is malformed")));
            }
        }
    }

    fn check_reward(
        &self,
        owner: &str,
        reward: &RewardDef,
        difficulty: Difficulty,
        report: &mut Report,
    ) {
        if reward.coins > coin_ceiling(difficulty) {
            report.add(
                owner,
                format!(
                    "pays {} coins, above the {difficulty:?} ceiling of {}",
                    reward.coins,
                    coin_ceiling(difficulty)
                ),
            );
        }
        let max_event = crate::monetary::TUPI_COINS
            .as_ref()
            .ok()
            .and_then(|p| p.issuance.get("quest_rewards"))
            .map_or(0, |rule| rule.max_per_event);
        if reward.coins > 0 && i64::from(reward.coins) > max_event {
            report.add(
                owner,
                "coins exceed the quest_rewards issuance max_per_event",
            );
        }
        for i in &reward.items {
            if !self.items.contains_key(&i.item_id) || i.qty == 0 || i.qty > 999 {
                report.add(
                    owner,
                    format!("reward item {} is unknown or has a bad quantity", i.item_id),
                );
            } else if !self.items[&i.item_id].stackable {
                // The claim transaction fills bag stacks only; instanced weapons and gear
                // come from the forge, the ranch and the loot paths (`ADR-0067` C-R01).
                report.add(
                    owner,
                    format!("reward item {} must be stackable", i.item_id),
                );
            }
        }
        for t in &reward.trust {
            if !valid_key(&t.npc) || t.points == 0 || t.points > 25 {
                report.add(
                    owner,
                    format!("trust grant to {} must be 1..=25 points", t.npc),
                );
            }
        }
        for c in &reward.charts {
            if !valid_key(c) {
                report.add(owner, format!("chart region {c:?} is malformed"));
            }
        }
        for t in &reward.titles {
            if self.chronicles.title(t).is_none() {
                report.add(owner, format!("unknown title {t}"));
            }
        }
    }

    fn check_graph(&self, report: &mut Report) {
        // Dependency cycles: depth-first colouring over `requires`.
        let mut colour: BTreeMap<&str, u8> = BTreeMap::new();
        fn visit<'a>(
            q: &'a BTreeMap<String, QuestDef>,
            id: &'a str,
            colour: &mut BTreeMap<&'a str, u8>,
            report: &mut Report,
        ) {
            match colour.get(id) {
                Some(2) => return,
                Some(1) => {
                    report.add(id, "belongs to a circular requires chain");
                    return;
                }
                _ => {}
            }
            colour.insert(id, 1);
            if let Some(def) = q.get(id) {
                for r in &def.requires {
                    visit(q, r.as_str(), colour, report);
                }
            }
            colour.insert(id, 2);
        }
        for id in self.quests.keys() {
            visit(&self.quests, id, &mut colour, report);
        }
        if self.quests.values().filter(|q| q.auto_accept).count() > 1 {
            report.add("catalog", "at most one quest may auto_accept");
        }
    }

    fn creature_known(&self, id: &str) -> bool {
        self.creatures.contains_key(id)
    }

    fn recipe_for(&self, target: &str, categories: &[RecipeCategory], wildcard: bool) -> bool {
        self.recipes.values().any(|r| {
            r.status == RecipeStatus::Available
                && r.category.is_none_or(|c| categories.contains(&c))
                && (wildcard
                    || r.output_item_id == target
                    || r.upgrade_target_item_id.as_deref() == Some(target))
        })
    }

    /// Items a character can legitimately come by: drops, shelves, crafting and rewards.
    fn obtainable_items(&self) -> BTreeSet<&str> {
        let mut out: BTreeSet<&str> = BTreeSet::new();
        for t in self.loot_tables.values() {
            out.extend(
                t.guaranteed
                    .iter()
                    .chain(&t.entries)
                    .chain(&t.bonus)
                    .map(|e| e.item_id.as_str()),
            );
        }
        for s in self.shops.values() {
            out.extend(s.offers.iter().map(|o| o.item_id.as_str()));
            if let Some(m) = &s.merchant {
                out.extend(
                    m.trades
                        .iter()
                        .filter(|t| t.merchant_sell_price.is_some())
                        .map(|t| t.item_id.as_str()),
                );
            }
        }
        for r in self
            .recipes
            .values()
            .filter(|r| r.status == RecipeStatus::Available)
        {
            out.insert(r.output_item_id.as_str());
        }
        for q in self.quests.values() {
            out.extend(q.rewards.items.iter().map(|i| i.item_id.as_str()));
        }
        for e in self.events.values() {
            out.extend(e.reward_items.iter().map(|i| i.item_id.as_str()));
        }
        out
    }
}
