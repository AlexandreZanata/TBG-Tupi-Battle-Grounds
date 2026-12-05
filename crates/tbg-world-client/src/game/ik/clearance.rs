//! Keep the mounted leg's continuous segments outside the animal's flank, and a held weapon's
//! volumes outside its holder's body and mount (ART-015 V2 body clearance).

use bevy::prelude::*;

use super::math::solve_two_bone_positions;
use super::volumes::Capsule;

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
    let (p, q) = closest_points(a, b, c, d);
    p.distance(q)
}

/// The closest points of segments `a`–`b` and `c`–`d`.
pub(in crate::game) fn closest_points(a: Vec3, b: Vec3, c: Vec3, d: Vec3) -> (Vec3, Vec3) {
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
    (a + u * s, c + v * t)
}

/// How deep two capsules overlap (positive) or how far apart they are (negative), and the unit
/// direction that separates the first from the second.
pub(in crate::game) fn overlap(first: &Capsule, second: &Capsule, fallback: Vec3) -> (f32, Vec3) {
    let (p, q) = closest_points(first.a, first.b, second.a, second.b);
    let gap = p.distance(q);
    let away = if gap > 1e-5 { (p - q) / gap } else { fallback };
    (first.r + second.r - gap, away)
}

/// The translation that moves `weapon` out of every `body` capsule, the deepest overlap first:
/// one overlap per body capsule, so a stock across the chest's two halves is not pushed twice.
/// `fallback` separates coincident axes (the body's forward). Returns `(push, deepest)`.
pub(in crate::game) fn push_out(
    weapon: &[Capsule],
    body: &[Capsule],
    fallback: Vec3,
) -> (Vec3, f32) {
    let mut push = Vec3::ZERO;
    let mut deepest = 0.0_f32;
    for part in body {
        let mut worst = (0.0_f32, Vec3::ZERO);
        for piece in weapon {
            let (depth, away) = overlap(piece, part, fallback);
            if depth > worst.0 {
                worst = (depth, away);
            }
        }
        if worst.0 > 0.0 {
            // Each capsule contributes only what the push gathered so far has not already solved.
            let along = push.dot(worst.1);
            push += worst.1 * (worst.0 - along).max(0.0);
            deepest = deepest.max(worst.0);
        }
    }
    (push, deepest)
}
