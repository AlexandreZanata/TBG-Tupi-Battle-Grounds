//! Carry the final swing into authored touchdown before blending out of the gait.

#[derive(Clone, Copy, Debug, Default)]
pub(super) struct FootPlant {
    remaining: f32,
    release_rate: f32,
    travelling: bool,
    pub weight: f32,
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
        let dt = dt.clamp(0.0, 0.1);
        if dt <= 0.0 || stride < 0.01 {
            return;
        }
        let travelling = distance > 0.08 * dt;
        if self.travelling && self.remaining <= 0.00001 && (!travelling || reverse) {
            // Alternating left/right contacts occur every half-cycle in the
            // biped and quadruped clips (the latter adds intermediate forefeet).
            let next = (*phase * 2.0).ceil() * 0.5;
            self.remaining = (next - *phase).max(0.0);
            self.release_rate = self.remaining / 0.16;
        }
        self.travelling = travelling;
        if self.remaining > 0.00001 {
            let step = (dt * self.release_rate).min(self.remaining);
            self.remaining -= step;
            *phase = (*phase + step).rem_euclid(1.0);
            if self.remaining <= 0.00001 {
                *phase = ((*phase * 2.0).round() * 0.5).rem_euclid(1.0);
            }
        } else if travelling {
            *phase = (*phase + distance / stride).rem_euclid(1.0);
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
        let mut phase = 0.38;
        let mut plant = FootPlant {
            travelling: true,
            weight: 1.0,
            ..Default::default()
        };
        for i in 0..16 {
            plant.advance(
                &mut phase,
                if i % 2 == 0 { 0.02 } else { 0.0 },
                1.0,
                0.8,
                i == 0,
                0.01,
            );
            assert!((0.38..=0.51).contains(&phase));
        }
        for _ in 0..90 {
            plant.advance(&mut phase, 0.0, 1.0, 0.0, false, 0.01);
        }
        assert_eq!(phase, 0.5);
    }
}
