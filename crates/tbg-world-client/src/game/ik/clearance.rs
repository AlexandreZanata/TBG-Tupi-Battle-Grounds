//! Keep the mounted leg's continuous segments outside the animal's flank.

use bevy::prelude::*;

use super::math::solve_two_bone_positions;

#[derive(Clone, Copy)]
pub(super) struct Flank {
    pub a: Vec3,
    pub b: Vec3,
    pub radius: f32,
    pub outward: Vec3,
}

impl Flank {
    pub fn place_leg(
        self,
        hip: Vec3,
        ankle: Vec3,
        pole: Vec3,
        thigh: f32,
        shin: f32,
    ) -> (Vec3, Vec3) {
        let (mut knee, ankle) = solve_two_bone_positions(hip, ankle, pole, thigh, shin);
        let mut gap = self.leg_gap(hip, knee, ankle);
        if gap >= 0.0 {
            return (knee, ankle);
        }

        // Search the two-bone bend circle. Moving the knee directly would change the
        // limb lengths or pull its foot out of the stirrup. Prefer the authored bend.
        let mut previous = 0.0;
        for fraction in [0.25, 0.5, 0.75, 1.0] {
            let direction = pole.lerp(self.outward, fraction);
            let (candidate, _) = solve_two_bone_positions(hip, ankle, direction, thigh, shin);
            let candidate_gap = self.leg_gap(hip, candidate, ankle);
            if candidate_gap > gap {
                knee = candidate;
                gap = candidate_gap;
            }
            if candidate_gap >= 0.0 {
                return (
                    self.nearest_clear_knee(
                        hip, ankle, pole, thigh, shin, previous, fraction, knee,
                    ),
                    ankle,
                );
            }
            previous = fraction;
        }
        (knee, ankle)
    }

    #[allow(clippy::too_many_arguments)]
    fn nearest_clear_knee(
        self,
        hip: Vec3,
        ankle: Vec3,
        pole: Vec3,
        thigh: f32,
        shin: f32,
        mut blocked: f32,
        mut clear: f32,
        mut knee: Vec3,
    ) -> Vec3 {
        for _ in 0..5 {
            let fraction = (blocked + clear) * 0.5;
            let direction = pole.lerp(self.outward, fraction);
            let (candidate, _) = solve_two_bone_positions(hip, ankle, direction, thigh, shin);
            if self.leg_gap(hip, candidate, ankle) >= 0.0 {
                clear = fraction;
                knee = candidate;
            } else {
                blocked = fraction;
            }
        }
        knee
    }

    pub(super) fn leg_gap(self, hip: Vec3, knee: Vec3, ankle: Vec3) -> f32 {
        // The top of the thigh remains in contact with the saddle seat. Measure the
        // free leg from its first quarter through the boot, including its skin depth.
        let thigh_gap = segment_distance(hip.lerp(knee, 0.25), knee, self.a, self.b) - 0.057;
        let shin_gap = segment_distance(knee, ankle, self.a, self.b) - 0.046;
        thigh_gap.min(shin_gap) - self.radius
    }
}

fn segment_distance(a: Vec3, b: Vec3, c: Vec3, d: Vec3) -> f32 {
    let u = b - a;
    let v = d - c;
    let w = a - c;
    let uu = u.length_squared().max(1e-8);
    let vv = v.length_squared().max(1e-8);
    let uv = u.dot(v);
    let uw = u.dot(w);
    let vw = v.dot(w);
    let det = uu * vv - uv * uv;
    let initial = if det > 1e-8 {
        ((uv * vw - uw * vv) / det).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let t = ((uv * initial + vw) / vv).clamp(0.0, 1.0);
    let s = ((uv * t - uw) / uu).clamp(0.0, 1.0);
    (w + u * s - v * t).length()
}
