//! Summarize observed render diagnostics and native process metadata.

use std::collections::BTreeMap;

use bevy::{diagnostic::DiagnosticsStore, render::renderer::RenderAdapterInfo};
use serde_json::{Map, Value, json};
use web_time::{Instant, SystemTime, UNIX_EPOCH};

#[derive(Default)]
pub(super) struct RenderObservations(BTreeMap<String, Observation>);

#[derive(Default)]
struct Observation {
    count: usize,
    sum: f64,
}

impl RenderObservations {
    /// Read only measurements published in this frame. A pass can be absent,
    /// and GPU readback can publish fewer observations than presented frames.
    pub(super) fn record(&mut self, store: &DiagnosticsStore, frame_started: Instant) {
        for diagnostic in store.iter() {
            let name = diagnostic.path().as_str();
            let Some(sample) = diagnostic.measurement() else {
                continue;
            };
            if name.starts_with("render/")
                && sample.time >= frame_started
                && sample.value.is_finite()
            {
                let observation = match self.0.get_mut(name) {
                    Some(observation) => observation,
                    None => self.0.entry(name.to_owned()).or_default(),
                };
                observation.count += 1;
                observation.sum += sample.value;
            }
        }
    }

    pub(super) fn means(&self) -> Map<String, Value> {
        self.0
            .iter()
            .map(|(name, observation)| {
                let mean = observation.sum / observation.count as f64;
                (name.clone(), json!((mean * 1000.0).round() / 1000.0))
            })
            .collect()
    }

    pub(super) fn counts(&self) -> Map<String, Value> {
        self.0
            .iter()
            .map(|(name, observation)| (name.clone(), json!(observation.count)))
            .collect()
    }
}

pub(super) fn renderer(adapter: Option<&RenderAdapterInfo>) -> Value {
    adapter.map_or(Value::Null, |adapter| {
        json!({
            "adapter": adapter.name,
            "vendor_id": adapter.vendor,
            "device_id": adapter.device,
            "device_type": format!("{:?}", adapter.device_type),
            "pci_bus_id": adapter.device_pci_bus_id,
            "backend": format!("{:?}", adapter.backend),
            "driver": adapter.driver,
            "driver_info": adapter.driver_info,
        })
    })
}

pub(super) fn finished_unix_seconds() -> Option<u64> {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .ok()
        .map(|age| age.as_secs())
}

pub(super) fn process_memory() -> Value {
    #[cfg(target_os = "linux")]
    if let Ok(status) = std::fs::read_to_string("/proc/self/status") {
        let rss = linux_status_bytes(&status, "VmRSS:");
        let peak = linux_status_bytes(&status, "VmHWM:");
        if rss.is_some() || peak.is_some() {
            return json!({
                "source": "Linux procfs",
                "resident_at_report_bytes": rss,
                "peak_resident_process_lifetime_bytes": peak,
            });
        }
    }
    json!({"unavailable": "Linux procfs memory counters unavailable"})
}

#[cfg(target_os = "linux")]
fn linux_status_bytes(status: &str, key: &str) -> Option<u64> {
    let mut fields = status
        .lines()
        .find_map(|line| line.strip_prefix(key))?
        .split_whitespace();
    let kibibytes = fields.next()?.parse::<u64>().ok()?;
    (fields.next()? == "kB")
        .then_some(kibibytes)?
        .checked_mul(1024)
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::diagnostic::{Diagnostic, DiagnosticMeasurement, DiagnosticPath};
    use std::time::Duration;

    #[test]
    fn render_capture_ignores_stale_values_and_missing_gpu_passes() {
        let mut store = DiagnosticsStore::default();
        let path = DiagnosticPath::const_new("render/opaque/elapsed_gpu");
        store.add(Diagnostic::new(path.clone()));
        let mut observed = RenderObservations::default();
        let frame = Instant::now();
        store
            .get_mut(&path)
            .unwrap()
            .add_measurement(DiagnosticMeasurement {
                time: frame,
                value: 3.0,
            });
        observed.record(&store, frame);
        let later = frame + Duration::from_millis(5);
        observed.record(&store, later);
        store
            .get_mut(&path)
            .unwrap()
            .add_measurement(DiagnosticMeasurement {
                time: later,
                value: 2.0,
            });
        observed.record(&store, later);
        assert_eq!(observed.means()[path.as_str()], 2.5);
        assert_eq!(observed.counts()[path.as_str()], 2);
        assert_eq!(observed.counts().len(), 1);
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn process_status_uses_kernel_kibibyte_units_and_keeps_missing_unknown() {
        let status = "VmSize:\t400 kB\nVmHWM:\t128 kB\nVmRSS:\t64 kB\n";
        assert_eq!(linux_status_bytes(status, "VmRSS:"), Some(65_536));
        assert_eq!(linux_status_bytes(status, "VmHWM:"), Some(131_072));
        assert_eq!(linux_status_bytes(status, "VmPeak:"), None);
        assert_eq!(linux_status_bytes("VmRSS: 64 other", "VmRSS:"), None);
    }
}
