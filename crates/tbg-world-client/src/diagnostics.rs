//! Bounded frame-time windows and their summary for profiling (SR09, PERF01).
//!
//! Percentiles use nearest rank. Low FPS is 1000 divided by the mean of
//! the slowest 1% or 0.1% of frame times, rounded down to whole samples
//! with a minimum of one.

use std::collections::VecDeque;

/// Keeps the most recent frames so a capture reports a steady-state window.
const WINDOW: usize = 600;
pub(crate) struct FrameWindow {
    samples: VecDeque<f32>,
    capacity: usize,
    discarded: usize,
}

impl Default for FrameWindow {
    fn default() -> Self {
        Self::with_capacity(WINDOW)
    }
}

impl FrameWindow {
    pub fn with_capacity(capacity: usize) -> Self {
        Self {
            samples: VecDeque::with_capacity(capacity.min(4096)),
            capacity: capacity.max(1),
            discarded: 0,
        }
    }

    pub fn push(&mut self, milliseconds: f32) {
        if self.samples.len() == self.capacity {
            self.samples.pop_front();
            self.discarded += 1;
        }
        self.samples.push_back(milliseconds);
    }

    pub fn clear(&mut self) {
        self.samples.clear();
        self.discarded = 0;
    }

    pub fn len(&self) -> usize {
        self.samples.len()
    }

    pub fn discarded(&self) -> usize {
        self.discarded
    }

    /// Nearest-rank percentile in milliseconds, or `None` before any sample.
    pub fn percentile(&self, fraction: f64) -> Option<f32> {
        (!self.samples.is_empty()).then(|| nearest_rank(&self.sorted(), fraction))
    }

    /// Every retained sample in observation order, without rounding.
    pub fn samples(&self) -> Vec<f32> {
        self.samples.iter().copied().collect()
    }

    fn sorted(&self) -> Vec<f32> {
        let mut sorted: Vec<f32> = self.samples.iter().copied().collect();
        sorted.sort_by(f32::total_cmp);
        sorted
    }

    /// Frame time and FPS statistics, including the budget misses.
    pub fn summary(&self) -> serde_json::Value {
        let sorted = self.sorted();
        if sorted.is_empty() {
            return serde_json::json!({ "frames": 0 });
        }
        let count = sorted.len();
        let total = total_ms(&sorted);
        let mean = total / count as f64;
        let percentile = |fraction| round(f64::from(nearest_rank(&sorted, fraction)));
        let low_fps = |denominator: usize| {
            let count_slow = (count / denominator).max(1);
            round(1000.0 * count_slow as f64 / total_ms(&sorted[count - count_slow..]))
        };
        let over = |limit: f32| sorted.iter().filter(|&&value| value > limit).count();
        serde_json::json!({
            "frames": count,
            "seconds": round(total / 1000.0),
            "mean_fps": round(1000.0 / mean),
            "median_fps": round(median_fps(&sorted)),
            "frame_ms_mean": round(mean),
            "frame_ms_p50": percentile(0.50),
            "frame_ms_p95": percentile(0.95),
            "frame_ms_p99": percentile(0.99),
            "frame_ms_p99_9": percentile(0.999),
            "frame_ms_max": round(f64::from(sorted[count - 1])),
            "one_percent_low_fps": low_fps(100),
            "point_one_percent_low_fps": low_fps(1_000),
            "frames_over_8_33_ms": over(1000.0 / 120.0),
            "frames_over_16_67_ms": over(1000.0 / 60.0),
            "frames_over_33_33_ms": over(1000.0 / 30.0),
            "frames_over_16_7_ms": over(16.7),
            "frames_over_33_3_ms": over(33.3),
            "frames_over_50_ms": over(50.0),
            "frames_over_100_ms": over(100.0),
        })
    }
}

fn total_ms(samples: &[f32]) -> f64 {
    samples.iter().copied().map(f64::from).sum()
}

fn round(value: f64) -> f64 {
    (value * 100.0).round() / 100.0
}

fn nearest_rank(sorted: &[f32], fraction: f64) -> f32 {
    let rank = ((fraction * sorted.len() as f64).ceil() as usize).clamp(1, sorted.len());
    sorted[rank - 1]
}

fn median_fps(sorted: &[f32]) -> f64 {
    let middle = sorted.len() / 2;
    let middle_fps = 1000.0 / f64::from(sorted[middle]);
    if sorted.len().is_multiple_of(2) {
        (middle_fps + 1000.0 / f64::from(sorted[middle - 1])) / 2.0
    } else {
        middle_fps
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nearest_rank_percentiles_over_a_bounded_window() {
        let mut window = FrameWindow::default();
        assert_eq!(window.percentile(0.5), None);
        for value in 1..=700 {
            window.push(value as f32);
        }
        assert_eq!(window.len(), WINDOW);
        assert_eq!(window.percentile(0.5), Some(400.0));
        assert_eq!(window.percentile(0.99), Some(694.0));
    }

    #[test]
    fn one_percent_low_uses_the_slowest_percent_of_frames() {
        let mut window = FrameWindow::with_capacity(100);
        for _ in 0..99 {
            window.push(10.0);
        }
        window.push(100.0);
        let summary = window.summary();
        assert_eq!(summary["one_percent_low_fps"], 10.0);
        assert_eq!(summary["frames_over_50_ms"], 1);
        assert_eq!(summary["frame_ms_p50"], 10.0);
    }

    #[test]
    fn percentile_and_budget_reports_use_observed_frames_and_count_overflow() {
        let mut window = FrameWindow::with_capacity(1_000);
        window.push(500.0);
        for _ in 0..997 {
            window.push(8.0);
        }
        window.push(16.69);
        window.push(39.0);
        window.push(150.0);

        let summary = window.summary();
        assert_eq!(window.discarded(), 1);
        assert_eq!(window.samples()[0], 8.0);
        assert_eq!(summary["frame_ms_p99_9"], 39.0);
        assert_eq!(summary["point_one_percent_low_fps"], 6.67);
        assert_eq!(summary["median_fps"], 125.0);
        assert_eq!(summary["frames_over_8_33_ms"], 3);
        assert_eq!(summary["frames_over_16_67_ms"], 3);
        assert_eq!(summary["frames_over_33_33_ms"], 2);
        assert_eq!(summary["frames_over_100_ms"], 1);
        window.clear();
        assert_eq!(window.discarded(), 0);
    }
}
