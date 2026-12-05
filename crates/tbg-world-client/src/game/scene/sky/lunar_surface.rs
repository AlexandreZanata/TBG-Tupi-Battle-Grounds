//! Bake stylized lunar maria and impact formations into the shared sky texture.

use bevy::prelude::Vec2;

// Disc coordinates point east and north. The shader uses the same alpha subrect.
const UV_RADIUS: f32 = 0.40;
const MARIA: [([f32; 2], [f32; 2]); 6] = [
    ([-0.46, 0.17], [0.33, 0.48]),
    ([-0.22, 0.46], [0.28, 0.20]),
    ([0.24, 0.32], [0.24, 0.21]),
    ([0.39, 0.09], [0.24, 0.23]),
    ([0.42, -0.27], [0.19, 0.15]),
    ([-0.19, -0.42], [0.17, 0.22]),
];

// Broad impact basins and bright smaller rims remain identifiable as the disk shrinks.
const CRATERS: [([f32; 2], f32, f32); 14] = [
    ([-0.23, -0.58], 0.120, 0.92),
    ([-0.31, 0.11], 0.102, 0.83),
    ([0.56, 0.44], 0.124, 0.56),
    ([0.63, -0.26], 0.096, 0.74),
    ([0.14, -0.41], 0.112, 0.66),
    ([-0.52, 0.56], 0.121, 0.49),
    ([-0.55, -0.30], 0.097, 0.56),
    ([-0.39, -0.74], 0.100, 0.54),
    ([0.24, -0.64], 0.084, 0.64),
    ([0.45, -0.51], 0.077, 0.45),
    ([0.05, 0.57], 0.061, 0.69),
    ([0.32, 0.66], 0.078, 0.49),
    ([-0.62, -0.54], 0.073, 0.45),
    ([-0.62, 0.03], 0.063, 0.48),
];

pub(super) fn albedo(u: f32, v: f32, broad: f32, grain: f32) -> f32 {
    let point = Vec2::new(u - 0.5, 0.5 - v) / UV_RADIUS;
    if point.length_squared() > 1.24 {
        return 0.70;
    }

    let irregular = (broad - 0.5) * 0.31 + (grain - 0.5) * 0.09;
    let mare = MARIA.into_iter().fold(0.0_f32, |amount, (center, radius)| {
        let elliptical = (point - Vec2::from_array(center)) / Vec2::from_array(radius);
        amount.max(1.0 - ease(0.46, 1.18, elliptical.length_squared() + irregular))
    });
    let highlands = 0.72 + 0.14 * broad + 0.09 * grain;
    let mut surface = highlands - 0.41 * mare;
    for (center, radius, strength) in CRATERS {
        let relative = (point - Vec2::from_array(center)) / radius;
        let squared = relative.length_squared();
        if squared > 2.25 {
            continue;
        }
        let floor = 1.0 - ease(0.19, 0.75, squared);
        let rim = ease(0.60, 0.91, squared) * (1.0 - ease(1.06, 1.61, squared));
        let ejecta = (1.0 - ease(0.85, 2.25, squared)) * 0.055 * grain;
        surface += strength * (0.28 * rim - 0.19 * floor + ejecta);
    }
    surface.clamp(0.16, 0.98)
}

fn ease(start: f32, end: f32, value: f32) -> f32 {
    let t = ((value - start) / (end - start)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn evaluate(x: f32, y: f32) -> f32 {
        albedo(0.5 + x * UV_RADIUS, 0.5 - y * UV_RADIUS, 0.5, 0.5)
    }

    #[test]
    fn lunar_albedo_keeps_maria_dark_and_impact_rims_bright() {
        assert!(evaluate(-0.46, 0.17) < evaluate(0.73, 0.12) - 0.3);
        assert!(evaluate(-0.11, -0.58) > evaluate(-0.23, -0.58) + 0.25);
    }
}
