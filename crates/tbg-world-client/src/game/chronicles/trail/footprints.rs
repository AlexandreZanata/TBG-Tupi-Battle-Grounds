//! Footprint placement along a path (`ADR-0067` §7): prints about 120 cm apart, alternating left
//! and right of the path, facing along it, up to the configured length. Prints fade in just ahead
//! of the explorer and fade out towards the far end. Pure, so spacing and fades are tested.

use bevy::math::Vec2;

/// Distance between successive prints along the path, in metres.
pub(in crate::game) const SPACING_M: f32 = 1.2;
/// Sideways offset of each print from the path centre, in metres.
const STRIDE_M: f32 = 0.16;
/// The first print sits this far ahead of the explorer.
const START_M: f32 = 1.4;
/// Prints within this distance from the start fade in.
const NEAR_FADE_M: f32 = 3.0;
/// Prints within this distance from the far end fade out.
const FAR_FADE_M: f32 = 9.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(in crate::game) struct Print {
    pub at: Vec2,
    /// Heading along the path, radians from +X towards +Z.
    pub heading: f32,
    pub left: bool,
    /// `0..=1` opacity factor.
    pub fade: f32,
}

/// Prints along `path` (explorer first) for at most `length_m` metres and `cap` prints.
pub(in crate::game) fn place(path: &[Vec2], length_m: f32, cap: usize) -> Vec<Print> {
    let total: f32 = path.windows(2).map(|w| w[0].distance(w[1])).sum();
    let span = total.min(length_m);
    let mut prints = Vec::new();
    if span <= START_M {
        return prints;
    }
    let mut walked = 0.;
    let mut next = START_M;
    let mut left = true;
    for leg in path.windows(2) {
        let (a, b) = (leg[0], leg[1]);
        let len = a.distance(b);
        if len <= f32::EPSILON {
            continue;
        }
        let dir = (b - a) / len;
        let side = Vec2::new(-dir.y, dir.x);
        while next <= walked + len && next <= span && prints.len() < cap {
            let centre = a + dir * (next - walked);
            let offset = if left { STRIDE_M } else { -STRIDE_M };
            let near = ((next - START_M) / NEAR_FADE_M).clamp(0., 1.);
            let far = ((span - next) / FAR_FADE_M).clamp(0., 1.);
            prints.push(Print {
                at: centre + side * offset,
                heading: dir.y.atan2(dir.x),
                left,
                fade: (0.25 + 0.75 * near).min(0.15 + 0.85 * far),
            });
            left = !left;
            next += SPACING_M;
        }
        walked += len;
        if next > span || prints.len() >= cap {
            break;
        }
    }
    prints
}

#[cfg(test)]
mod tests {
    use super::*;

    /// ADR-0067 §7: prints are evenly spaced, alternate sides and respect the length cap.
    #[test]
    fn adr0067_prints_alternate_and_keep_spacing() {
        let path = [Vec2::ZERO, Vec2::new(20., 0.), Vec2::new(20., 30.)];
        let prints = place(&path, 30., 200);
        assert!(!prints.is_empty());
        for pair in prints.windows(2) {
            assert_ne!(pair[0].left, pair[1].left);
        }
        // Spacing along a straight leg: centres 1.2 m apart (side offsets alternate).
        let a = prints[0].at;
        let c = prints[2].at;
        assert!((a.distance(c) - 2. * SPACING_M).abs() < 0.01);
        // Length cap: nothing beyond 30 m of walking.
        let last = prints.last().expect("prints");
        assert!(last.at.y <= 10.2, "{last:?}");
        // Count cap.
        assert_eq!(place(&path, 100., 5).len(), 5);
    }

    /// ADR-0067 §7: prints fade in near the explorer and out at the far end.
    #[test]
    fn adr0067_prints_fade_near_and_far() {
        let path = [Vec2::ZERO, Vec2::new(60., 0.)];
        let prints = place(&path, 60., 200);
        let first = prints.first().expect("first").fade;
        let middle = prints[prints.len() / 2].fade;
        let last = prints.last().expect("last").fade;
        assert!(first < middle && last < middle);
        assert!((middle - 1.).abs() < f32::EPSILON);
        // Facing along the path.
        assert!(prints[0].heading.abs() < 1e-4);
        assert!(place(&[Vec2::ZERO, Vec2::new(1., 0.)], 60., 10).is_empty());
    }
}
