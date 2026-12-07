//! Catalog-wide Chronicles checks against world residents: hosts, chapter chain, prepared quests, contract caps and chart regions.

use std::collections::{BTreeMap, BTreeSet};

use super::super::{Availability, BackendCatalog, QuestCategory, QuestDef, RepeatPolicy};
use super::Problems;
use super::map::WorldMap;

/// Givers, turn-ins, trust grants and milestones name residents; givers and turn-ins must offer
/// the `quests` capability, and every quest host offers at least one live quest.
pub(super) fn check_residents(catalog: &BackendCatalog, world: &WorldMap, out: &mut Problems) {
    let mut offered: BTreeSet<&str> = BTreeSet::new();
    for def in catalog.quests.values() {
        for (role, npc) in [("giver", &def.giver), ("turn_in", &def.turn_in)] {
            let Some(npc) = npc else { continue };
            match world.residents.get(npc) {
                None => out.add(&def.id, format!("{role} {npc} is not a world resident")),
                Some(r) if !r.hosts_quests => out.add(
                    &def.id,
                    format!("{role} {npc} does not offer the quests capability"),
                ),
                Some(_) => {}
            }
        }
        if def.availability == Availability::Live
            && let Some(g) = &def.giver
        {
            offered.insert(g);
        }
        for t in &def.rewards.trust {
            if !world.residents.contains_key(&t.npc) {
                out.add(
                    &def.id,
                    format!("trust grant names unknown resident {}", t.npc),
                );
            }
        }
        for c in &def.rewards.charts {
            if !world.regions.contains_key(c) {
                out.add(&def.id, format!("chart {c} is not a world region"));
            }
        }
        if !def.objectives().any(|(_, o)| o.waypoint.is_some()) {
            out.add(&def.id, "needs at least one waypoint");
        }
    }
    for m in &catalog.chronicles.trust_milestones {
        if !world.residents.contains_key(&m.npc) {
            out.add(
                "meta",
                format!("trust milestone names unknown resident {}", m.npc),
            );
        }
    }
    for c in &catalog.chronicles.chapters {
        if !world.regions.contains_key(&c.art_region) {
            out.add(
                "meta",
                format!("chapter {} art region is not a world region", c.id),
            );
        }
    }
    for (id, r) in &world.residents {
        if r.hosts_quests && !offered.contains(id.as_str()) {
            out.add("catalog", format!("quest host {id} offers no live quest"));
        }
    }
}

/// Each chapter has main quests, and its first one requires the previous chapter's last one.
pub(super) fn check_chapter_chain(catalog: &BackendCatalog, out: &mut Problems) {
    let mut by_chapter: BTreeMap<&str, Vec<&QuestDef>> = BTreeMap::new();
    for def in catalog.quests.values() {
        if def.category == QuestCategory::Main
            && let Some(c) = &def.chapter
        {
            by_chapter.entry(c).or_default().push(def);
        }
    }
    let mut chapters: Vec<_> = catalog.chronicles.chapters.iter().collect();
    chapters.sort_by_key(|c| c.order);
    let mut previous_last: Option<&QuestDef> = None;
    for chapter in chapters {
        let Some(quests) = by_chapter.get_mut(chapter.id.as_str()) else {
            out.add("meta", format!("chapter {} has no main quest", chapter.id));
            continue;
        };
        quests.sort_by_key(|q| (q.order, q.id.as_str()));
        let first = quests[0];
        if let Some(prev) = previous_last
            && !first.requires.contains(&prev.id)
        {
            out.add(
                &first.id,
                format!("opens {} but does not require {}", chapter.id, prev.id),
            );
        }
        previous_last = quests.last().copied();
    }
}

/// Prepared quests are never drawn or auto-offered, and the best possible draw of contracts
/// stays inside each period's coin cap.
pub(super) fn check_offers(catalog: &BackendCatalog, out: &mut Problems) {
    for def in catalog.quests.values() {
        if def.availability == Availability::Prepared && (def.is_contract() || def.auto_accept) {
            out.add(
                &def.id,
                "a prepared quest cannot be a contract or auto_accept",
            );
        }
    }
    let limits = catalog.chronicles.contracts;
    for (repeat, slots, cap) in [
        (
            RepeatPolicy::Daily,
            limits.daily_slots,
            limits.daily_coin_cap,
        ),
        (
            RepeatPolicy::Weekly,
            limits.weekly_slots,
            limits.weekly_coin_cap,
        ),
    ] {
        let mut coins: Vec<u32> = catalog
            .quests
            .values()
            .filter(|q| q.repeat == repeat && q.availability == Availability::Live)
            .map(|q| q.rewards.coins)
            .collect();
        coins.sort_unstable_by(|a, b| b.cmp(a));
        let best: u64 = coins
            .iter()
            .take(usize::from(slots))
            .map(|c| u64::from(*c))
            .sum();
        if best > u64::from(cap) {
            out.add(
                "catalog",
                format!("{repeat:?} contracts can pay {best} coins, above the cap of {cap}"),
            );
        }
    }
}
