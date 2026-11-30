//! A bounded window of real frame durations and its percentiles (SR09).

use std::collections::VecDeque;

/// Keeps the most recent frames so a capture reports a steady-state window.
const WINDOW: usize = 600;

#[derive(Default)]
pub(super) struct FrameWindow {
    samples: VecDeque<f32>,
}

impl FrameWindow {
    pub fn push(&mut self, milliseconds: f32) {
        if self.samples.len() == WINDOW {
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
        let mut sorted: Vec<f32> = self.samples.iter().copied().collect();
        sorted.sort_by(f32::total_cmp);
        let rank = ((fraction * sorted.len() as f32).ceil() as usize).clamp(1, sorted.len());
        Some(sorted[rank - 1])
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
}
