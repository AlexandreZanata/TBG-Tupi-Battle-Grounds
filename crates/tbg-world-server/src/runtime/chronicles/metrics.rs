//! Aggregate Chronicles counters for `/metrics` (`ADR-0067`, `C020`): accepted, claimed,
//! rejected by reason, hook calls and flush sizes. No player ids or names, ever.

use std::fmt::Write as _;

use tbg_world_protocol::ChronicleResult;

/// Result labels in wire order (`ChronicleResult` 1..=17).
const RESULTS: [&str; 17] = [
    "ready",
    "applied",
    "stale",
    "conflict",
    "locked",
    "not_offered",
    "already_active",
    "already_done",
    "not_ready",
    "not_active",
    "not_abandonable",
    "too_far",
    "missing_items",
    "inventory_full",
    "too_many",
    "unknown_target",
    "unavailable",
];

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) struct ChronicleTotals {
    pub accepted: u64,
    pub claimed: u64,
    pub coins_paid: u64,
    pub delivered: u64,
    pub results: [u64; 17],
    pub hook_calls: u64,
    pub hook_dropped: u64,
    pub events_applied: u64,
    pub flushes: u64,
    pub flushed_rows: u64,
    pub flush_failures: u64,
    pub views_sent: u64,
}

impl ChronicleTotals {
    pub(super) fn result(&mut self, result: ChronicleResult) {
        let slot = &mut self.results[result as usize - 1];
        *slot = slot.saturating_add(1);
    }

    /// Appends the counters in the Prometheus text format of `operations.rs`.
    pub(crate) fn render(&self, report: &mut String) {
        for (name, value) in [
            ("accepted_total", self.accepted),
            ("claimed_total", self.claimed),
            ("coins_paid_total", self.coins_paid),
            ("delivered_units_total", self.delivered),
            ("hook_calls_total", self.hook_calls),
            ("hook_dropped_total", self.hook_dropped),
            ("events_applied_total", self.events_applied),
            ("flushes_total", self.flushes),
            ("flushed_rows_total", self.flushed_rows),
            ("flush_failures_total", self.flush_failures),
            ("views_sent_total", self.views_sent),
        ] {
            let _ = writeln!(report, "tbg_origins_chronicles_{name} {value}");
        }
        for (label, value) in RESULTS.iter().zip(self.results) {
            let _ = writeln!(
                report,
                "tbg_origins_chronicles_results_total{{result=\"{label}\"}} {value}"
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counters_render_without_player_labels() {
        let mut totals = ChronicleTotals::default();
        totals.result(ChronicleResult::TooFar);
        totals.claimed = 2;
        let mut report = String::new();
        totals.render(&mut report);
        assert!(report.contains("tbg_origins_chronicles_claimed_total 2"));
        assert!(report.contains("result=\"too_far\"} 1"));
        assert!(!report.contains("character"));
    }
}
