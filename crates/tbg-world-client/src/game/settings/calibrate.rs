//! Steps an automatic graphics profile down when this machine cannot keep its pace in the
//! world, and stores the result so the next launch on the same renderer starts there.
//!
//! The pace is 55 frames per second, except on Ultra, which must keep the display's refresh
//! rate up to 120 Hz: its extra detail is only worth having when it costs no smoothness. The
//! check never steps up and never touches a profile the player picked.

use bevy::{
    prelude::*,
    window::{Monitor, PrimaryMonitor, PrimaryWindow},
};
use tbg_world_core::RegionId;

use super::{SettingsState, quality::Detail};
use crate::game::GameFrame;

/// Region entry streams models and builds pipelines; its hitches are not the steady pace.
const SETTLE_SECONDS: f32 = 20.0;
const WINDOW_SECONDS: f32 = 8.0;
/// Consecutive slow windows before a step down, so one busy moment never costs a profile.
const SLOW_WINDOWS: u8 = 2;
const FLOOR_FPS: f32 = 55.0;
const ULTRA_PACE_CAP_HZ: f32 = 120.0;

/// Longest median frame time `detail` may keep on a display refreshing at `refresh_hz`.
pub(crate) fn budget_ms(detail: Detail, refresh_hz: Option<f32>) -> f32 {
    let pace = match detail {
        // A tenth of slack keeps a display-paced Ultra from failing on scheduling jitter.
        Detail::Ultra => refresh_hz.unwrap_or(60.0).clamp(60.0, ULTRA_PACE_CAP_HZ) / 1.1,
        Detail::Low | Detail::Medium | Detail::High => FLOOR_FPS,
    };
    1000.0 / pace
}

pub(crate) const fn step_down(detail: Detail) -> Option<Detail> {
    match detail {
        Detail::Low => None,
        Detail::Medium => Some(Detail::Low),
        Detail::High => Some(Detail::Medium),
        Detail::Ultra => Some(Detail::High),
    }
}

#[derive(Default)]
pub(in crate::game) struct Pace {
    region: Option<RegionId>,
    settled: f32,
    elapsed: f32,
    frames_ms: Vec<f32>,
    slow: u8,
}

impl Pace {
    fn restart(&mut self, region: Option<RegionId>) {
        *self = Self {
            region,
            ..default()
        };
    }

    /// Adds one frame; returns the median of a finished window.
    fn record(&mut self, seconds: f32) -> Option<f32> {
        if self.settled < SETTLE_SECONDS {
            self.settled += seconds;
            return None;
        }
        self.frames_ms.push(seconds * 1000.0);
        self.elapsed += seconds;
        if self.elapsed < WINDOW_SECONDS {
            return None;
        }
        self.elapsed = 0.0;
        self.frames_ms.sort_unstable_by(f32::total_cmp);
        let median = self.frames_ms[self.frames_ms.len() / 2];
        self.frames_ms.clear();
        Some(median)
    }
}

pub(in crate::game) fn calibrate(
    time: Res<Time<Real>>,
    frame: Res<GameFrame>,
    windows: Query<&Window, With<PrimaryWindow>>,
    monitors: Query<&Monitor, With<PrimaryMonitor>>,
    mut settings: ResMut<SettingsState>,
    mut pace: Local<Pace>,
) {
    let focused = windows.single().is_ok_and(|window| window.focused);
    // An unfocused window may be throttled by the compositor, and a region change resettles.
    if !settings.follows_hardware() || !focused || frame.region_id != pace.region {
        pace.restart(frame.region_id);
        return;
    }
    if frame.region_id.is_none() {
        return;
    }
    let Some(median) = pace.record(time.delta_secs()) else {
        return;
    };
    let refresh_hz = monitors
        .single()
        .ok()
        .and_then(|monitor| monitor.refresh_rate_millihertz)
        .map(|millihertz| millihertz as f32 / 1000.0);
    if median <= budget_ms(settings.detail, refresh_hz) {
        pace.slow = 0;
        return;
    }
    pace.slow += 1;
    if pace.slow < SLOW_WINDOWS {
        return;
    }
    pace.restart(frame.region_id);
    if let Some(lower) = step_down(settings.detail) {
        info!(
            "Automatic graphics: median frame {median:.1} ms on {:?}, stepping down to {lower:?}",
            settings.detail
        );
        settings.detail = lower;
        super::storage::save(&settings);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ultra_must_keep_the_display_pace_and_other_profiles_55_fps() {
        assert!((budget_ms(Detail::High, Some(144.0)) - 1000.0 / 55.0).abs() < 1e-3);
        assert!((budget_ms(Detail::Low, None) - 1000.0 / 55.0).abs() < 1e-3);
        // 144 Hz caps at 120 Hz: Ultra must stay under 9.2 ms.
        assert!((budget_ms(Detail::Ultra, Some(144.0)) - 1100.0 / 120.0).abs() < 1e-3);
        assert!((budget_ms(Detail::Ultra, Some(60.0)) - 1100.0 / 60.0).abs() < 1e-3);
        assert_eq!(step_down(Detail::Ultra), Some(Detail::High));
        assert_eq!(step_down(Detail::Low), None);
    }

    #[test]
    fn a_window_reports_its_median_only_after_settling() {
        let mut pace = Pace::default();
        let settle_frames = (SETTLE_SECONDS / 0.05).ceil() as usize;
        for _ in 0..settle_frames {
            assert_eq!(pace.record(0.05), None);
        }
        // One long hitch among steady 20 ms frames leaves the median at 20 ms.
        assert_eq!(pace.record(1.0), None);
        let mut median = None;
        while median.is_none() {
            median = pace.record(0.02);
        }
        assert!((median.unwrap() - 20.0).abs() < 1e-3);
    }
}
