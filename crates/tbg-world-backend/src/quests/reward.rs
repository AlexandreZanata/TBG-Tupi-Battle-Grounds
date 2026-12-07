//! Claim planning: what one settled quest pays, clipped to the period cap (`ADR-0067` P-05).

use crate::content::{BackendCatalog, ItemQty, QuestDef, RewardDef};

/// Everything a claim transaction must apply. Computed from the catalog and the explorer's
/// state; the durable commit happens in the server's single transaction (`C-R01`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClaimPlan {
    pub quest_id: String,
    pub occurrence: u32,
    pub coins: u32,
    /// The period cap trimmed the coin payout.
    pub coins_clipped: bool,
    pub items: Vec<ItemQty>,
    /// `(npc id, points gained, percent after)`.
    pub trust: Vec<(String, u8, u8)>,
    /// Region keys whose chart is unlocked.
    pub charts: Vec<String>,
    pub titles: Vec<String>,
}

fn merge(plan: &mut ClaimPlan, reward: &RewardDef) {
    plan.coins = plan.coins.saturating_add(reward.coins);
    for item in &reward.items {
        match plan.items.iter_mut().find(|i| i.item_id == item.item_id) {
            Some(existing) => existing.qty = existing.qty.saturating_add(item.qty),
            None => plan.items.push(item.clone()),
        }
    }
    for chart in &reward.charts {
        if !plan.charts.contains(chart) {
            plan.charts.push(chart.clone());
        }
    }
    for title in &reward.titles {
        if !plan.titles.contains(title) {
            plan.titles.push(title.clone());
        }
    }
}

/// Builds the plan for `def`. `trust_before` is the explorer's current percent per NPC, and
/// `period_coins_paid` what contracts already paid this period.
pub fn plan(
    catalog: &BackendCatalog,
    def: &QuestDef,
    occurrence: u32,
    trust_before: impl Fn(&str) -> u8,
    owned_titles: impl Fn(&str) -> bool,
    period_coins_paid: u32,
) -> ClaimPlan {
    let mut plan = ClaimPlan {
        quest_id: def.id.clone(),
        occurrence,
        coins: 0,
        coins_clipped: false,
        items: Vec::new(),
        trust: Vec::new(),
        charts: Vec::new(),
        titles: Vec::new(),
    };
    merge(&mut plan, &def.rewards);
    let meta = &catalog.chronicles;
    for grant in &def.rewards.trust {
        let before = trust_before(&grant.npc);
        let after = before.saturating_add(grant.points).min(100);
        if after > before {
            plan.trust.push((grant.npc.clone(), after - before, after));
        }
        for milestone in meta
            .trust_milestones
            .iter()
            .filter(|m| m.npc == grant.npc && before < m.at && after >= m.at)
        {
            merge(&mut plan, &milestone.reward);
        }
    }
    plan.titles.retain(|t| !owned_titles(t));
    if def.is_contract() {
        let cap = match def.repeat {
            crate::content::RepeatPolicy::Daily => meta.contracts.daily_coin_cap,
            _ => meta.contracts.weekly_coin_cap,
        };
        let room = cap.saturating_sub(period_coins_paid);
        if plan.coins > room {
            plan.coins = room;
            plan.coins_clipped = true;
        }
    }
    plan
}
