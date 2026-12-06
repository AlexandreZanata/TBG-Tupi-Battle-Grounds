//! Moving fixed-point value noise with spatial and temporal easing.

use super::{ClimateConfig, lerp, seed::mix, smooth_weight};

const CELL: i64 = 1024;
const SPATIAL_WEIGHT: i64 = 1 << 20;

impl ClimateConfig {
    pub(super) fn front(&self, seed: u64, position: [i32; 2], elapsed_ms: u64) -> i32 {
        let window = elapsed_ms / self.window_ms;
        let phase = elapsed_ms % self.window_ms;
        let current = self.front_window(seed, position, window);
        let drift_ms = self.window_ms - self.transition_ms;
        // Fronts drift throughout a window, with most of the visible change
        // concentrated in the authored transition at the end.
        let weight = if phase <= drift_ms {
            smooth_weight(phase, drift_ms) / 5
        } else {
            200 + 4 * smooth_weight(phase - drift_ms, self.transition_ms) / 5
        };
        if weight == 0 {
            return current;
        }
        lerp(
            current,
            self.front_window(seed, position, window + 1),
            weight,
        )
    }

    fn front_window(&self, seed: u64, position: [i32; 2], window: u64) -> i32 {
        let [x, z] = [0, 1].map(|axis| {
            i64::from(position[axis]) - window as i64 * i64::from(self.front_step[axis])
        });
        noise(seed, x, z)
    }
}

fn noise(seed: u64, x: i64, z: i64) -> i32 {
    let [cx, cz] = [x.div_euclid(CELL), z.div_euclid(CELL)];
    let [wx, wz] = [x, z].map(spatial_weight);
    let lane =
        |row| lattice(seed, cx, row) * (SPATIAL_WEIGHT - wx) + lattice(seed, cx + 1, row) * wx;
    let blend = lane(cz) * (SPATIAL_WEIGHT - wz) + lane(cz + 1) * wz;
    let area = SPATIAL_WEIGHT * SPATIAL_WEIGHT;
    // Restore the range lost to averaging, then quantize once to avoid
    // accumulating truncation at both interpolation axes.
    ((2 * blend + area / 2) / area - 500).clamp(0, 1000) as i32
}

fn spatial_weight(coordinate: i64) -> i64 {
    let t = coordinate.rem_euclid(CELL);
    t * t * (3 * CELL - 2 * t) * SPATIAL_WEIGHT / (CELL * CELL * CELL)
}

fn lattice(seed: u64, x: i64, z: i64) -> i64 {
    (mix(mix(seed ^ x as u64) ^ z as u64) % 1001) as i64
}
