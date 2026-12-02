//! Carry the final swing into authored touchdown before blending out of the gait.

#[derive(Clone, Copy, Debug)]
pub(super) struct FootPlant {
    remaining: f32,
    cadence: f32,
    release_rate: f32,
    travelling: bool,
    pub weight: f32,
    pub markers: [f32; 4],
    landing: f32,
}

impl Default for FootPlant {
    fn default() -> Self {
        Self {
            remaining: 0.0,
            cadence: 0.0,
            release_rate: 0.0,
            travelling: false,
            weight: 0.0,
            markers: [0.0, 0.5, 0.0, 0.5],
            landing: 0.0,
        }
    }
}

impl FootPlant {
    pub fn advance(
        &mut self,
        phase: &mut f32,
        distance: f32,
        stride: f32,
        speed_weight: f32,
        reverse: bool,
        dt: f32,
    ) {
        if dt <= 0.0 || stride < 0.01 {
            return;
        }
        let travelling = distance > 0.08 * dt;
        let travel_step = distance / stride;
        if self.travelling && self.remaining <= 0.00001 && (!travelling || reverse) {
            self.landing = self
                .markers
                .into_iter()
                .min_by(|a, b| {
                    (*a - *phase)
                        .rem_euclid(1.0)
                        .total_cmp(&(*b - *phase).rem_euclid(1.0))
                })
                .unwrap_or(0.0);
            self.remaining = (self.landing - *phase).rem_euclid(1.0);
            // A paw just above the soil lands at its current cadence. A slow,
            // interrupted swing still finishes in at most 160 ms.
            self.release_rate = self.cadence.max(self.remaining / 0.16);
        }
        self.travelling = travelling;
        if travelling {
            self.cadence = travel_step / dt;
            // Pursuit may restart before touchdown. Count every metre of
            // resumed travel, including any distance beyond this contact.
            *phase = (*phase + travel_step).rem_euclid(1.0);
            self.remaining = (self.remaining - travel_step).max(0.0);
        } else if self.remaining > 0.00001 {
            let step = (dt * self.release_rate).min(self.remaining);
            self.remaining -= step;
            *phase = (*phase + step).rem_euclid(1.0);
            if self.remaining <= 0.00001 {
                *phase = self.landing;
            }
        }
        // Keep the swing visible until touchdown; only then release to idle.
        let goal = if self.remaining > 0.00001 {
            self.weight.max(speed_weight)
        } else if travelling {
            speed_weight
        } else {
            0.0
        };
        self.weight += (goal - self.weight) * (1.0 - (-dt * 22.0).exp());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn stopped_swing_lands_before_idle_and_resumes_on_that_same_contact() {
        for start in [0.08, 0.24, 0.52, 0.81] {
            let mut phase: f32 = start;
            let mut plant = FootPlant {
                travelling: true,
                weight: 1.0,
                ..Default::default()
            };
            for _ in 0..9 {
                plant.advance(&mut phase, 0.0, 1.0, 0.0, false, 0.01);
            }
            assert!(plant.weight > 0.99);
            for _ in 0..80 {
                plant.advance(&mut phase, 0.0, 1.0, 0.0, false, 0.01);
            }
            let contact = if start < 0.5 { 0.5 } else { 0.0 };
            assert_eq!(phase, contact);
            assert!(plant.weight < 0.001);
            plant.advance(&mut phase, 0.025, 1.0, 1.0, false, 0.01);
            assert!((phase - contact - 0.025).abs() < 1e-5);
        }
    }
    #[test]
    fn reversal_and_short_restarts_finish_without_skipping_a_contact() {
        let mut phase = 0.24;
        let mut plant = FootPlant::default();
        plant.advance(&mut phase, 0.08, 2.0, 1.0, false, 0.04);
        for i in 0..5 {
            plant.advance(&mut phase, 0.0, 2.0, 0.0, false, 0.01);
            let before_restart = phase;
            plant.advance(&mut phase, 0.12, 2.0, 1.0, i == 0, 0.04);
            // C022-I03: the rendered support phase follows actual travel as
            // soon as the root moves again, even across a pending contact.
            assert!((phase - before_restart - 0.06).abs() < 1e-5);
        }
        for _ in 0..90 {
            plant.advance(&mut phase, 0.0, 1.0, 0.0, false, 0.01);
        }
        assert_eq!(phase, 0.0);
    }

    #[test]
    fn stops_just_before_touchdown_keep_the_previous_cadence() {
        for hz in [20, 60, 144] {
            let dt = 1.0 / hz as f32;
            let mut phase = 0.48 - dt;
            let mut plant = FootPlant::default();
            plant.advance(&mut phase, dt, 1.0, 1.0, false, dt);
            for _ in 0..(0.021 / dt).ceil() as usize {
                plant.advance(&mut phase, 0.0, 1.0, 0.0, false, dt);
            }
            assert_eq!(phase, 0.5);
            plant.advance(&mut phase, 0.0, 1.0, 0.0, false, dt);
            assert_eq!(phase, 0.5);
        }
    }
}
