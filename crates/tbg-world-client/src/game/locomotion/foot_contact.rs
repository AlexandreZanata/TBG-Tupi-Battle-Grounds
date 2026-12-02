//! Preserve a planted world point or lift through a visible repositioning step when it leaves reach.

use bevy::prelude::*;

#[derive(Clone, Copy, Default)]
pub(super) enum FootContact {
    #[default]
    Free,
    Planted(Vec3),
    Landing {
        from: Vec3,
        to: Vec3,
        elapsed: f32,
    },
    Reposition {
        from: Vec3,
        elapsed: f32,
        // The next authored touchdown can acquire a new point only after a genuine swing.
        released: Option<f32>,
    },
}

impl FootContact {
    pub fn anchor(self) -> Option<Vec3> {
        match self {
            Self::Planted(point) => Some(point),
            _ => None,
        }
    }

    pub fn repositioning(self) -> bool {
        matches!(self, Self::Reposition { .. } | Self::Landing { .. })
    }

    pub fn contact_height(self) -> Option<f32> {
        match self {
            Self::Planted(point) | Self::Landing { to: point, .. } => Some(point.y),
            _ => None,
        }
    }

    pub fn landing(self) -> bool {
        matches!(self, Self::Landing { .. })
    }

    #[allow(clippy::too_many_arguments)]
    pub fn target(
        &mut self,
        toe: Vec3,
        knee: Vec3,
        leg: f32,
        soil_y: f32,
        weight: f32,
        speed: f32,
        dt: f32,
    ) -> Vec3 {
        let floor = Vec3::new(toe.x, soil_y, toe.z);
        if let Self::Landing { from, to, elapsed } = self {
            *elapsed += dt;
            let down = smooth(*elapsed / 0.085);
            let next = from.lerp(*to, down);
            if down >= 1.0 {
                *self = Self::Planted(*to);
            }
            return next;
        }
        if let Self::Reposition {
            from,
            elapsed,
            released,
        } = self
        {
            *elapsed += dt;
            if weight < 0.015 || released.is_some() {
                *released = Some(released.unwrap_or(0.0) + dt);
            }
            let progress = smooth(*elapsed / 0.14);
            let blend_out = released.map_or(1.0, |time| 1.0 - smooth(time / 0.085));
            let lift = leg * 0.12 * smooth(*elapsed / 0.075) * blend_out;
            let mut aim = from.lerp(toe, progress);
            aim.y = aim.y.max(soil_y) + lift;
            if progress >= 1.0 && released.is_none() && speed < 1.0 {
                // The body braked before the stride reached its next marker. After this real
                // swing, descend to a single reachable point instead of hovering through a hold.
                let reach = leg * 0.96;
                let vertical = (knee.y - soil_y).abs();
                let radius = (reach * reach - vertical * vertical).max(0.0).sqrt();
                let ground_xz = knee.xz() + (floor.xz() - knee.xz()).clamp_length_max(radius);
                *self = Self::Landing {
                    from: aim,
                    to: Vec3::new(ground_xz.x, soil_y, ground_xz.y),
                    elapsed: 0.0,
                };
            } else if progress >= 1.0 && blend_out <= 0.0 {
                *self = Self::Free;
            }
            return aim;
        }
        if weight < 0.015 {
            *self = Self::Free;
            return toe;
        }
        let anchor = self.anchor().unwrap_or(floor);
        let offset = anchor.xz().distance(toe.xz());
        let almost_extended = knee.distance(anchor) > leg * 0.97;
        if offset > leg * 0.52 || (almost_extended && offset > leg * 0.10) {
            // The authored swing faces the old direction in a pivot. Keeping this toe down would
            // stretch the shin or drag it. Lift from the existing contact and skip this stance.
            *self = Self::Reposition {
                from: anchor,
                elapsed: 0.0,
                released: None,
            };
            return anchor;
        }
        *self = Self::Planted(anchor);
        toe.lerp(anchor, smooth(weight / 0.75))
    }
}

fn smooth(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn interrupted_pivot_descends_to_a_fixed_reachable_point_before_rest() {
        let origin = Vec3::ZERO;
        let toe = Vec3::X * 0.65;
        let knee = toe + Vec3::Y * 0.55;
        let mut contact = FootContact::Planted(origin);
        let mut positions = Vec::new();
        let mut landing_frames = 0;
        for _ in 0..18 {
            let point = contact.target(toe, knee, 0.8, 0.0, 1.0, 0.45, 0.02);
            positions.push(point);
            landing_frames += usize::from(contact.landing());
        }
        assert!(positions.iter().any(|p| p.y > 0.07));
        assert!(landing_frames >= 3);
        assert_eq!(contact.anchor(), Some(toe));
        assert!(positions[14..].iter().all(|p| p.distance(toe) < 0.001));
    }

    #[test]
    fn pivot_lifts_off_the_same_anchor_and_cannot_replant_before_the_next_swing() {
        let mut step = FootContact::default();
        let original = Vec3::ZERO;
        let knee = Vec3::Y * 0.55;
        let dt = 0.02;
        assert_eq!(
            step.target(original, knee, 0.8, 0.0, 1.0, 3.0, dt),
            original
        );
        let behind = Vec3::X * 0.65;
        assert_eq!(
            step.target(behind, knee + behind, 0.8, 0.0, 1.0, 3.0, dt),
            original
        );
        let mut high = 0.0_f32;
        for _ in 0..15 {
            let airborne = step.target(behind, knee + behind, 0.8, 0.0, 1.0, 3.0, dt);
            high = high.max(airborne.y);
            assert!(step.repositioning() && step.anchor().is_none());
        }
        assert!(high > 0.07);
        for _ in 0..6 {
            step.target(behind, knee + behind, 0.8, 0.0, 0.0, 3.0, dt);
        }
        assert!(!step.repositioning());
        step.target(behind, knee + behind, 0.8, 0.0, 0.8, 3.0, dt);
        assert_eq!(step.anchor(), Some(behind));
    }
}
