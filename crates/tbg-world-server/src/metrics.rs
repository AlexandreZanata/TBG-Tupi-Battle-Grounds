//! Fixed-size latency observations at the runtime boundaries, in microseconds.

use std::time::Duration;

use tokio::time::Instant;

// Freeze these bounds for comparable before/after measurements. The two tick
// targets have explicit bounds immediately below 20 ms and 35 ms (C024).
const UPPER_MICROS: [u64; 27] = [
    0, 10, 25, 50, 100, 250, 500, 750, 1_000, 1_500, 2_000, 3_000, 5_000, 7_500, 10_000, 15_000,
    19_999, 25_000, 34_999, 50_000, 75_000, 100_000, 250_000, 500_000, 1_000_000, 3_000_000,
    10_000_000,
];

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) struct Latency {
    pub(crate) samples: u64,
    pub(crate) total_micros: u64,
    pub(crate) max_micros: u64,
    counts: [u64; UPPER_MICROS.len()],
}

impl Latency {
    pub(crate) fn record(&mut self, duration: Duration) {
        let micros = u64::try_from(duration.as_micros()).unwrap_or(u64::MAX);
        self.samples = self.samples.saturating_add(1);
        self.total_micros = self.total_micros.saturating_add(micros);
        self.max_micros = self.max_micros.max(micros);
        let bucket = UPPER_MICROS.partition_point(|&bound| bound < micros);
        if let Some(count) = self.counts.get_mut(bucket) {
            *count = count.saturating_add(1);
        }
    }

    pub(crate) fn buckets(&self) -> impl Iterator<Item = (u64, u64)> + '_ {
        UPPER_MICROS
            .iter()
            .copied()
            .zip(&self.counts)
            .scan(0_u64, |cumulative, (bound, &count)| {
                *cumulative = cumulative.saturating_add(count);
                Some((bound, *cumulative))
            })
    }

    pub(crate) fn percentiles(&self) -> [u64; 3] {
        [50_u64, 95, 99].map(|percentile| {
            if self.samples == 0 {
                return 0;
            }
            let rank =
                self.samples / 100 * percentile + (self.samples % 100 * percentile).div_ceil(100);
            self.buckets()
                .find(|&(_, count)| count >= rank)
                .map_or(self.max_micros, |(bound, _)| bound.min(self.max_micros))
        })
    }
}

/// ADR-0044 Dynamic Body Contact work in one region, cumulative since start.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) struct ContactTotals {
    pub(crate) ticks: u64,
    pub(crate) bodies_max: u64,
    pub(crate) pairs: u64,
    pub(crate) contacts: u64,
    pub(crate) swept: u64,
    pub(crate) reverted: u64,
    pub(crate) residual_max_cm: u64,
}

impl ContactTotals {
    pub(crate) fn record(&mut self, stats: tbg_world_core::contact::ContactStats) {
        self.ticks = self.ticks.saturating_add(1);
        self.bodies_max = self.bodies_max.max(u64::from(stats.grid.bodies));
        self.pairs = self.pairs.saturating_add(u64::from(stats.grid.pairs));
        self.contacts = self.contacts.saturating_add(u64::from(stats.contacts));
        self.swept = self.swept.saturating_add(u64::from(stats.swept_pairs));
        self.reverted = self.reverted.saturating_add(u64::from(stats.reverted));
        self.residual_max_cm = self.residual_max_cm.max(u64::from(stats.residual_cm));
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) struct StepTiming {
    pub(crate) processing: Latency,
    pub(crate) lag: Latency,
}

impl StepTiming {
    pub(crate) fn record(&mut self, due: Instant, started: Instant, completed: Instant) {
        self.lag.record(started.saturating_duration_since(due));
        self.processing
            .record(completed.saturating_duration_since(started));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn c024_i01_percentiles_use_nearest_rank_with_bounded_buckets() {
        let mut histogram = Latency::default();
        assert_eq!(histogram.percentiles(), [0; 3]);
        for _ in 0..95 {
            histogram.record(Duration::from_micros(990));
        }
        for _ in 0..4 {
            histogram.record(Duration::from_micros(19_999));
        }
        histogram.record(Duration::from_secs(15));
        assert_eq!(histogram.samples, 100);
        assert_eq!(histogram.percentiles(), [1_000, 1_000, 19_999]);
        assert_eq!(histogram.buckets().last(), Some((10_000_000, 99)));
        assert_eq!(histogram.max_micros, 15_000_000);

        let mut overflow = Latency::default();
        overflow.record(Duration::from_secs(15));
        assert_eq!(overflow.percentiles(), [15_000_000; 3]);
    }

    #[test]
    fn c024_i01_processing_excludes_time_spent_waiting_for_the_scheduled_step() {
        let due = Instant::now();
        let started = due + Duration::from_millis(60);
        let completed = started + Duration::from_millis(2);
        let mut timing = StepTiming::default();
        timing.record(due, started, completed);
        assert_eq!(timing.processing.samples, 1);
        assert_eq!(timing.processing.percentiles(), [2_000; 3]);
        assert_eq!(timing.lag.samples, 1);
        assert_eq!(timing.lag.percentiles(), [60_000; 3]);
    }
}
