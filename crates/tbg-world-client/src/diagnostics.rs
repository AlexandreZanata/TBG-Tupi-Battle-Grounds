//! Bounded frame-time windows and their summary for profiling (SR09, PERF01).
//!
//! Percentiles use the nearest-rank method. "1% low FPS" is 1000 divided by
//! the mean of the slowest 1% of frame times in the window (at least one
//! frame), the convention of common frame-time capture tools.

use std::collections::VecDeque;

/// Keeps the most recent frames so a capture reports a steady-state window.
const WINDOW: usize = 600;
/// Profiling runs keep up to two minutes at 240 FPS.
pub(crate) const PROFILE_WINDOW: usize = 28_800;

pub(crate) struct FrameWindow {
    samples: VecDeque<f32>,
    capacity: usize,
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
            capacity,
        }
    }

    pub fn push(&mut self, milliseconds: f32) {
        if self.samples.len() == self.capacity {
            self.samples.pop_front();
        }
        self.samples.push_back(milliseconds);
    }

    pub fn clear(&mut self) {
        self.samples.clear();
    }

    pub fn len(&self) -> usize {
        self.samples.len()
    }

    /// Nearest-rank percentile in milliseconds, or `None` before any sample.
    pub fn percentile(&self, fraction: f32) -> Option<f32> {
        if self.samples.is_empty() {
            return None;
        }
        let sorted = self.sorted();
        let rank = ((fraction * sorted.len() as f32).ceil() as usize).clamp(1, sorted.len());
        Some(sorted[rank - 1])
    }

    /// Every sample in order, rounded to 0.01 ms, for offline analysis.
    pub fn samples(&self) -> Vec<f32> {
        self.samples
            .iter()
            .map(|value| (value * 100.0).round() / 100.0)
            .collect()
    }

    fn sorted(&self) -> Vec<f32> {
        let mut sorted: Vec<f32> = self.samples.iter().copied().collect();
        sorted.sort_by(f32::total_cmp);
        sorted
    }

    /// Mean, percentiles, 1% low FPS and slow-frame counts as a JSON object.
    pub fn summary(&self) -> serde_json::Value {
        let sorted = self.sorted();
        if sorted.is_empty() {
            return serde_json::json!({ "frames": 0 });
        }
        let total: f32 = sorted.iter().sum();
        let worst = (sorted.len() / 100).max(1);
        let worst_mean = sorted[sorted.len() - worst..].iter().sum::<f32>() / worst as f32;
        let over = |limit: f32| sorted.iter().filter(|&&value| value > limit).count();
        let round = |value: f32| (value * 100.0).round() / 100.0;
        serde_json::json!({
            "frames": sorted.len(),
            "seconds": round(total / 1000.0),
            "mean_fps": round(1000.0 * sorted.len() as f32 / total),
            "frame_ms_p50": self.percentile(0.50).map(round),
            "frame_ms_p95": self.percentile(0.95).map(round),
            "frame_ms_p99": self.percentile(0.99).map(round),
            "frame_ms_max": round(sorted[sorted.len() - 1]),
            "one_percent_low_fps": round(1000.0 / worst_mean),
            "frames_over_16_7_ms": over(16.7),
            "frames_over_33_3_ms": over(33.3),
            "frames_over_50_ms": over(50.0),
        })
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
        let mut window = FrameWindow::with_capacity(PROFILE_WINDOW);
        for _ in 0..99 {
            window.push(10.0);
        }
        window.push(100.0);
        let summary = window.summary();
        assert_eq!(summary["one_percent_low_fps"], 10.0);
        assert_eq!(summary["frames_over_50_ms"], 1);
        assert_eq!(summary["frame_ms_p50"], 10.0);
    }
}
