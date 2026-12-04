//! What the online session actually did while a profile recorded.
//!
//! `ProfileReady` only decides when recording may start. A scripted walk is an intention and
//! a requested region is an expectation, so the report carries observations the laboratory can
//! check: a lost connection, a region change or a route that stalled all make a capture
//! unfit for comparison.

use serde_json::{Value, json};

/// Seconds of recording are judged one by one; a second moving less than this did not walk.
const MOVING_SECOND_MIN_CM: f32 = 20.0;

/// One frame of the online session, as the client sees it.
pub struct SessionSample<'a> {
    pub connected: bool,
    /// Content key of the region the server placed the local player in.
    pub region_key: Option<&'a str>,
    /// Server-confirmed position of the local player in centimetres.
    pub position_cm: Option<(f32, f32)>,
}

#[derive(Default)]
pub(super) struct SessionObservation {
    frames: u32,
    connected_frames: u32,
    disconnects: u32,
    was_connected: Option<bool>,
    regions: Vec<String>,
    region_changes: u32,
    missing_local_frames: u32,
    start: Option<(f32, f32)>,
    last: Option<(f32, f32)>,
    travelled_cm: f32,
    max_displacement_cm: f32,
    second: Option<(u32, (f32, f32))>,
    observed_seconds: u32,
    moving_seconds: u32,
}

impl SessionObservation {
    pub(super) fn record(&mut self, elapsed_seconds: f32, sample: &SessionSample) {
        self.frames += 1;
        if sample.connected {
            self.connected_frames += 1;
        }
        if self.was_connected == Some(true) && !sample.connected {
            self.disconnects += 1;
        }
        self.was_connected = Some(sample.connected);
        if let Some(key) = sample.region_key
            && self.regions.last().is_none_or(|last| last != key)
        {
            if !self.regions.is_empty() {
                self.region_changes += 1;
            }
            if !self.regions.iter().any(|seen| seen == key) {
                self.regions.push(key.to_owned());
            }
        }
        let Some(position) = sample.position_cm.filter(|_| sample.connected) else {
            self.missing_local_frames += 1;
            return;
        };
        let start = *self.start.get_or_insert(position);
        if let Some(last) = self.last {
            self.travelled_cm += (position.0 - last.0).hypot(position.1 - last.1);
        }
        self.max_displacement_cm = self
            .max_displacement_cm
            .max((position.0 - start.0).hypot(position.1 - start.1));
        self.last = Some(position);
        self.judge_second(elapsed_seconds, position);
    }

    fn judge_second(&mut self, elapsed_seconds: f32, position: (f32, f32)) {
        let index = elapsed_seconds.max(0.0) as u32;
        match self.second {
            Some((current, _)) if current == index => {}
            Some((_, from)) => {
                self.observed_seconds += 1;
                let moved = (position.0 - from.0).hypot(position.1 - from.1);
                self.moving_seconds += u32::from(moved >= MOVING_SECOND_MIN_CM);
                self.second = Some((index, position));
            }
            None => self.second = Some((index, position)),
        }
    }

    pub(super) fn summary(&self) -> Value {
        let cm = |value: f32| (value * 10.0).round() / 10.0;
        let point = |point: Option<(f32, f32)>| point.map(|(x, z)| [cm(x), cm(z)]);
        json!({
            "frames": self.frames,
            "connected_frames": self.connected_frames,
            "disconnects": self.disconnects,
            "region_keys": self.regions,
            "region_changes": self.region_changes,
            "missing_local_frames": self.missing_local_frames,
            "route": {
                "start_cm": point(self.start),
                "end_cm": point(self.last),
                "travelled_cm": cm(self.travelled_cm),
                "max_displacement_cm": cm(self.max_displacement_cm),
                "observed_seconds": self.observed_seconds,
                "moving_seconds": self.moving_seconds,
            },
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn frame(
        connected: bool,
        region: &'static str,
        at: Option<(f32, f32)>,
    ) -> SessionSample<'static> {
        SessionSample {
            connected,
            region_key: Some(region),
            position_cm: at,
        }
    }

    #[test]
    fn a_walk_that_keeps_moving_in_one_region_is_reported_as_continuous() {
        let mut observation = SessionObservation::default();
        for tick in 0..300u16 {
            let seconds = f32::from(tick) / 30.0;
            observation.record(
                seconds,
                &frame(true, "capital", Some((seconds * 150.0, 0.0))),
            );
        }
        let summary = observation.summary();
        assert_eq!(summary["disconnects"], 0);
        assert_eq!(summary["region_keys"], json!(["capital"]));
        assert_eq!(summary["region_changes"], 0);
        assert_eq!(summary["route"]["observed_seconds"], 9);
        assert_eq!(summary["route"]["moving_seconds"], 9);
        assert!(summary["route"]["travelled_cm"].as_f64().unwrap() > 1_400.0);
    }

    #[test]
    fn a_stalled_route_loses_its_moving_seconds() {
        let mut observation = SessionObservation::default();
        for tick in 0..300u16 {
            let seconds = f32::from(tick) / 30.0;
            // Walks for two seconds, then stands still against an obstacle.
            let x = seconds.min(2.0) * 150.0;
            observation.record(seconds, &frame(true, "capital", Some((x, 0.0))));
        }
        let route = &observation.summary()["route"];
        assert_eq!(route["observed_seconds"], 9);
        assert!(route["moving_seconds"].as_u64().unwrap() <= 2);
    }

    #[test]
    fn a_lost_session_and_a_region_change_are_counted() {
        let mut observation = SessionObservation::default();
        observation.record(0.0, &frame(true, "capital", Some((0.0, 0.0))));
        observation.record(0.5, &frame(false, "capital", None));
        observation.record(1.0, &frame(true, "outer-forest", Some((9_000.0, 0.0))));
        let summary = observation.summary();
        assert_eq!(summary["disconnects"], 1);
        assert_eq!(summary["connected_frames"], 2);
        assert_eq!(summary["missing_local_frames"], 1);
        assert_eq!(summary["region_changes"], 1);
        assert_eq!(summary["region_keys"], json!(["capital", "outer-forest"]));
    }
}
