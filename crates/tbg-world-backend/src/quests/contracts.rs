//! Server-defined contract periods and the deterministic draw of each explorer's contracts
//! (`ADR-0067` P-04). The period comes from the server clock, so reconnecting, restarting or
//! changing the local clock cannot renew an occurrence.

use crate::content::{BackendCatalog, QuestDef, RepeatPolicy};
use crate::ids::sha256_bytes;

use super::character::CharacterQuests;

const DAY_SECONDS: u64 = 86_400;

/// The day and ISO-week (Monday start, UTC) a unix time falls in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Periods {
    pub day: u32,
    pub week: u32,
}

impl Periods {
    pub fn at(unix_seconds: u64) -> Self {
        let day = unix_seconds / DAY_SECONDS;
        // 1970-01-01 was a Thursday: shifting by 3 days makes weeks start on Monday.
        let week = (day + 3) / 7;
        Self {
            day: day as u32 + 1,
            week: week as u32 + 1,
        }
    }

    pub fn occurrence(self, repeat: RepeatPolicy) -> u32 {
        match repeat {
            RepeatPolicy::Once => 0,
            RepeatPolicy::Daily => self.day,
            RepeatPolicy::Weekly => self.week,
        }
    }

    /// Unix seconds at which the period of `repeat` ends.
    pub fn ends_at(self, repeat: RepeatPolicy) -> u64 {
        match repeat {
            RepeatPolicy::Once => u64::MAX,
            RepeatPolicy::Daily => u64::from(self.day) * DAY_SECONDS,
            RepeatPolicy::Weekly => (u64::from(self.week) * 7).saturating_sub(3) * DAY_SECONDS,
        }
    }
}

fn rank(seed: &[u8; 16], period: u32, quest: &str) -> [u8; 32] {
    let mut bytes = Vec::with_capacity(16 + 4 + quest.len());
    bytes.extend_from_slice(seed);
    bytes.extend_from_slice(&period.to_be_bytes());
    bytes.extend_from_slice(quest.as_bytes());
    sha256_bytes(&bytes)
}

/// The contracts offered to the explorer for `repeat`'s current period. Deterministic in
/// `(seed, period)`; at most one per pool until the slots outnumber the pools.
pub fn draw(
    catalog: &BackendCatalog,
    quests: &CharacterQuests,
    seed: &[u8; 16],
    periods: Periods,
    repeat: RepeatPolicy,
) -> Vec<String> {
    let slots = match repeat {
        RepeatPolicy::Daily => catalog.chronicles.contracts.daily_slots,
        RepeatPolicy::Weekly => catalog.chronicles.contracts.weekly_slots,
        RepeatPolicy::Once => 0,
    };
    let period = periods.occurrence(repeat);
    let mut eligible: Vec<(&QuestDef, [u8; 32])> = catalog
        .quests
        .values()
        .filter(|d| d.repeat == repeat && quests.is_unlocked(d))
        .map(|d| (d, rank(seed, period, &d.id)))
        .collect();
    eligible.sort_by(|a, b| a.1.cmp(&b.1).then_with(|| a.0.id.cmp(&b.0.id)));
    let mut picked: Vec<&QuestDef> = Vec::new();
    for (def, _) in &eligible {
        if picked.len() >= usize::from(slots) {
            break;
        }
        if def.pool.is_none() || !picked.iter().any(|p| p.pool == def.pool) {
            picked.push(def);
        }
    }
    for (def, _) in &eligible {
        if picked.len() >= usize::from(slots) {
            break;
        }
        if !picked.iter().any(|p| p.id == def.id) {
            picked.push(def);
        }
    }
    picked.sort_by(|a, b| a.id.cmp(&b.id));
    picked.into_iter().map(|d| d.id.clone()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn periods_roll_at_midnight_utc_and_monday() {
        // 2026-12-07 (a Monday) 00:00:00 UTC.
        let monday = 1_796_601_600;
        let a = Periods::at(monday - 1);
        let b = Periods::at(monday);
        assert_eq!(b.day, a.day + 1);
        assert_eq!(b.week, a.week + 1);
        assert_eq!(Periods::at(monday + 6 * DAY_SECONDS).week, b.week);
        assert_eq!(Periods::at(monday + 7 * DAY_SECONDS).week, b.week + 1);
        assert_eq!(b.ends_at(RepeatPolicy::Daily), monday + DAY_SECONDS);
        assert_eq!(b.ends_at(RepeatPolicy::Weekly), monday + 7 * DAY_SECONDS);
    }
}
