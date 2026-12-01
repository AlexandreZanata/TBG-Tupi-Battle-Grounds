//! Deterministic ground noise and color helpers shared by every scene.

use bevy::prelude::*;

pub(crate) fn linear(rgb: [u8; 3]) -> Vec3 {
    let color = Color::srgb_u8(rgb[0], rgb[1], rgb[2]).to_linear();
    Vec3::new(color.red, color.green, color.blue)
}

/// Smooth value noise in [0, 1] from an integer hash; deterministic everywhere.
pub(crate) fn noise(at: Vec2) -> f32 {
    let cell = at.floor();
    let fraction = at - cell;
    let smooth = fraction * fraction * (Vec2::splat(3.0) - 2.0 * fraction);
    let corner = |dx: f32, dz: f32| hash(cell + Vec2::new(dx, dz));
    let bottom = corner(0.0, 0.0) + (corner(1.0, 0.0) - corner(0.0, 0.0)) * smooth.x;
    let top = corner(0.0, 1.0) + (corner(1.0, 1.0) - corner(0.0, 1.0)) * smooth.x;
    bottom + (top - bottom) * smooth.y
}

fn hash(cell: Vec2) -> f32 {
    let mut value = (cell.x as i32 as u32).wrapping_mul(0x8da6_b343)
        ^ (cell.y as i32 as u32).wrapping_mul(0xd816_3841);
    value ^= value >> 13;
    value = value.wrapping_mul(0x85eb_ca6b);
    value ^= value >> 16;
    (value & 0x00ff_ffff) as f32 / 16_777_215.0
}

pub(crate) fn fractal(at: Vec2) -> f32 {
    0.55 * noise(at) + 0.30 * noise(at * 2.03 + 17.0) + 0.15 * noise(at * 4.1 - 9.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn noise_is_bounded_and_deterministic() {
        for step in 0..200 {
            let at = Vec2::new(step as f32 * 0.37 - 30.0, step as f32 * -0.21 + 12.0);
            let value = fractal(at);
            assert!((0.0..=1.0).contains(&value));
            assert_eq!(value, fractal(at));
        }
    }
}
