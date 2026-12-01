//! Bounded-cardinality Prometheus metrics and `/health/live`, `/health/ready` diagnostics (`BE025`).

use std::collections::{BTreeMap, VecDeque};
use std::fmt::{self, Write as _};
use std::sync::atomic::{AtomicU64, Ordering};

use serde::{Deserialize, Serialize};

/// Bounded rolling latency sample window (`BE025`).
pub const MAX_LATENCY_SAMPLES: usize = 1_024;

/// Cloneable atomic counter so `&self` fencing guards can record rejections without `unsafe`.
#[derive(Default)]
pub struct AtomicCounter(AtomicU64);

impl AtomicCounter {
    pub fn inc(&self) {
        self.0.fetch_add(1, Ordering::Relaxed);
    }

    pub fn get(&self) -> u64 {
        self.0.load(Ordering::Relaxed)
    }
}

impl Clone for AtomicCounter {
    fn clone(&self) -> Self {
        Self(AtomicU64::new(self.get()))
    }
}

impl fmt::Debug for AtomicCounter {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("AtomicCounter").field(&self.get()).finish()
    }
}

/// Bounded rolling window of microsecond duration samples for percentile calculation.
#[derive(Debug, Clone)]
pub struct LatencyWindow {
    samples: VecDeque<u64>,
    capacity: usize,
}

impl Default for LatencyWindow {
    fn default() -> Self {
        Self::new(MAX_LATENCY_SAMPLES)
    }
}

impl LatencyWindow {
    pub fn new(capacity: usize) -> Self {
        let cap = capacity.max(1);
        Self {
            samples: VecDeque::with_capacity(cap),
            capacity: cap,
        }
    }

    pub fn record_us(&mut self, duration_us: u64) {
        if self.samples.len() >= self.capacity {
            self.samples.pop_front();
        }
        self.samples.push_back(duration_us);
    }

    pub fn len(&self) -> usize {
        self.samples.len()
    }

    pub fn is_empty(&self) -> bool {
        self.samples.is_empty()
    }

    pub fn percentile(&self, p: usize) -> u64 {
        if self.samples.is_empty() {
            return 0;
        }
        let slice: Vec<u64> = self.samples.iter().copied().collect();
        percentile_u64(&slice, p)
    }

    pub fn p95(&self) -> u64 {
        self.percentile(95)
    }

    pub fn p99(&self) -> u64 {
        self.percentile(99)
    }
}

/// Bounded-cardinality operational metrics snapshot (`BE025`).
///
/// Tick metrics (`delayed_ticks_total`, `tick_duration_us_*`) are intentionally omitted here
/// because `BackendEngine` has no 20 Hz tick loop yet; they belong to the wired worker runtime
/// (`BE24-WIRING.md`).
#[derive(Debug, Default, Clone, Serialize, Deserialize)]
pub struct BackendMetrics {
    pub active_sessions: u64,
    pub active_players: u64,
    pub active_regions: u64,
    pub economic_tx_total: u64,
    pub economic_tx_failures_total: u64,
    pub economic_tx_duration_us_p95: u64,
    pub economic_tx_duration_us_p99: u64,
    pub market_active_listings: u64,
    pub market_sales_total: u64,
    pub trades_completed_total: u64,
    pub trades_cancelled_total: u64,
    pub crafts_completed_total: u64,
    pub outbox_pending: u64,
    pub rolling_handoffs_total: u64,
    pub rolling_handoff_pause_ms_max: u64,
    pub content_active_revision: u32,
    pub auth_failures_total: u64,
    pub rate_limited_total: u64,
    pub fencing_rejections_total: u64,
    pub db_available: bool,
    /// Per-region player counts (bounded strictly to configured region IDs, never player IDs!).
    pub region_players: BTreeMap<String, u64>,
}

/// Structured readiness probe status.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReadinessStatus {
    pub live: bool,
    pub ready: bool,
    pub db_available: bool,
    pub content_revision: u32,
    pub detail: String,
}

impl BackendMetrics {
    /// Evaluates `/health/ready` without leaking secrets or unbounded cardinality.
    pub fn readiness(&self) -> ReadinessStatus {
        let ready = self.db_available && self.content_active_revision >= 1;
        ReadinessStatus {
            live: true,
            ready,
            db_available: self.db_available,
            content_revision: self.content_active_revision,
            detail: if ready {
                "ready".into()
            } else if !self.db_available {
                "database_unavailable".into()
            } else {
                "content_not_loaded".into()
            },
        }
    }

    /// Renders Prometheus text exposition format with strictly bounded label cardinality.
    pub fn render_prometheus(&self) -> String {
        let mut out = String::with_capacity(2_048);
        let _ = writeln!(out, "# TYPE tbg_backend_active_sessions gauge");
        let _ = writeln!(out, "tbg_backend_active_sessions {}", self.active_sessions);
        let _ = writeln!(out, "# TYPE tbg_backend_active_players gauge");
        let _ = writeln!(out, "tbg_backend_active_players {}", self.active_players);
        let _ = writeln!(out, "# TYPE tbg_backend_active_regions gauge");
        let _ = writeln!(out, "tbg_backend_active_regions {}", self.active_regions);
        let _ = writeln!(out, "# TYPE tbg_backend_economic_tx_total counter");
        let _ = writeln!(
            out,
            "tbg_backend_economic_tx_total {}",
            self.economic_tx_total
        );
        let _ = writeln!(out, "# TYPE tbg_backend_economic_tx_failures_total counter");
        let _ = writeln!(
            out,
            "tbg_backend_economic_tx_failures_total {}",
            self.economic_tx_failures_total
        );
        let _ = writeln!(out, "# TYPE tbg_backend_economic_tx_micros_p95 gauge");
        let _ = writeln!(
            out,
            "tbg_backend_economic_tx_micros_p95 {}",
            self.economic_tx_duration_us_p95
        );
        let _ = writeln!(out, "# TYPE tbg_backend_economic_tx_micros_p99 gauge");
        let _ = writeln!(
            out,
            "tbg_backend_economic_tx_micros_p99 {}",
            self.economic_tx_duration_us_p99
        );
        let _ = writeln!(out, "# TYPE tbg_backend_market_active_listings gauge");
        let _ = writeln!(
            out,
            "tbg_backend_market_active_listings {}",
            self.market_active_listings
        );
        let _ = writeln!(out, "# TYPE tbg_backend_market_sales_total counter");
        let _ = writeln!(
            out,
            "tbg_backend_market_sales_total {}",
            self.market_sales_total
        );
        let _ = writeln!(out, "# TYPE tbg_backend_trades_completed_total counter");
        let _ = writeln!(
            out,
            "tbg_backend_trades_completed_total {}",
            self.trades_completed_total
        );
        let _ = writeln!(out, "# TYPE tbg_backend_trades_cancelled_total counter");
        let _ = writeln!(
            out,
            "tbg_backend_trades_cancelled_total {}",
            self.trades_cancelled_total
        );
        let _ = writeln!(out, "# TYPE tbg_backend_crafts_completed_total counter");
        let _ = writeln!(
            out,
            "tbg_backend_crafts_completed_total {}",
            self.crafts_completed_total
        );
        let _ = writeln!(out, "# TYPE tbg_backend_outbox_pending gauge");
        let _ = writeln!(out, "tbg_backend_outbox_pending {}", self.outbox_pending);
        let _ = writeln!(out, "# TYPE tbg_backend_rolling_handoffs_total counter");
        let _ = writeln!(
            out,
            "tbg_backend_rolling_handoffs_total {}",
            self.rolling_handoffs_total
        );
        let _ = writeln!(out, "# TYPE tbg_backend_rolling_handoff_pause_ms_max gauge");
        let _ = writeln!(
            out,
            "tbg_backend_rolling_handoff_pause_ms_max {}",
            self.rolling_handoff_pause_ms_max
        );
        let _ = writeln!(out, "# TYPE tbg_backend_content_active_revision gauge");
        let _ = writeln!(
            out,
            "tbg_backend_content_active_revision {}",
            self.content_active_revision
        );
        let _ = writeln!(out, "# TYPE tbg_backend_auth_failures_total counter");
        let _ = writeln!(
            out,
            "tbg_backend_auth_failures_total {}",
            self.auth_failures_total
        );
        let _ = writeln!(out, "# TYPE tbg_backend_rate_limited_total counter");
        let _ = writeln!(
            out,
            "tbg_backend_rate_limited_total {}",
            self.rate_limited_total
        );
        let _ = writeln!(out, "# TYPE tbg_backend_fencing_rejections_total counter");
        let _ = writeln!(
            out,
            "tbg_backend_fencing_rejections_total {}",
            self.fencing_rejections_total
        );
        let _ = writeln!(out, "# TYPE tbg_backend_db_available gauge");
        let _ = writeln!(
            out,
            "tbg_backend_db_available {}",
            u8::from(self.db_available)
        );
        for (region_id, count) in &self.region_players {
            let _ = writeln!(
                out,
                "tbg_backend_region_players{{region=\"{region_id}\"}} {count}"
            );
        }
        out
    }
}

/// Computes an exact nearest-rank percentile (`p` in `0..=100`) from unsorted microsecond samples.
pub fn percentile_u64(samples: &[u64], p: usize) -> u64 {
    if samples.is_empty() {
        return 0;
    }
    let mut sorted = samples.to_vec();
    sorted.sort_unstable();
    let idx = (sorted.len() * p).div_ceil(100).saturating_sub(1);
    sorted[idx.min(sorted.len() - 1)]
}
