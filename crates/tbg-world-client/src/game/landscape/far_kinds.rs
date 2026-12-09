//! Per-kind recipes of the MID-layer far clusters (ADR-0068): a tree is a handful of jittered
//! crown lumps over a tapered trunk, a butte a banded prism, a ruin a few broken blocks. Seen
//! beyond the near wall through fog they read as forest, rock and masonry masses at a few
//! dozen triangles each.

use std::f32::consts::TAU;

use bevy::prelude::*;

use super::{
    far_shapes::{Dice, Shape, rgb},
    profile::ClusterKind,
};

/// Foliage shading baked into the colour: darker underneath, lighter on top.
fn leafy(base: Vec3) -> impl Fn(Vec3, Vec3) -> Vec3 + Copy {
    move |_, n| base * (0.62 + 0.5 * n.y.max(-0.4))
}

/// Strata bands by height for sandstone and basalt.
fn banded(base: Vec3, band: Vec3, period: f32) -> impl Fn(Vec3, Vec3) -> Vec3 + Copy {
    move |p, n| {
        let stripe = 0.5 + 0.5 * (p.y / period * TAU).sin();
        base.lerp(band, stripe * 0.6) * (0.72 + 0.32 * n.y.abs())
    }
}

pub(super) fn build(kind: ClusterKind, dice: &mut Dice) -> Shape {
    let mut shape = Shape::default();
    let bark = |_: Vec3, _: Vec3| rgb(0.06, 0.04, 0.03);
    match kind {
        ClusterKind::Broadleaf => {
            let height = dice.range(7.0, 11.0);
            shape.prism(Vec3::ZERO, (0.35, 0.22), height * 0.75, 5, bark);
            let green = rgb(0.030, 0.062, 0.022).lerp(rgb(0.05, 0.075, 0.025), dice.unit());
            for _ in 0..3 {
                let at = Vec3::new(
                    dice.range(-1.6, 1.6),
                    height * dice.range(0.72, 0.95),
                    dice.range(-1.6, 1.6),
                );
                shape.lump(at, dice.range(2.4, 3.6), 0.72, dice, leafy(green));
            }
        }
        ClusterKind::Conifer | ClusterKind::SnowConifer => {
            let height = dice.range(9.0, 15.0);
            shape.prism(Vec3::ZERO, (0.3, 0.1), height * 0.3, 5, bark);
            let snow = kind == ClusterKind::SnowConifer;
            let needles = move |_: Vec3, n: Vec3| {
                let green = rgb(0.018, 0.04, 0.03) * (0.7 + 0.45 * n.y.max(0.0));
                if snow && n.y > 0.35 {
                    // Snow-laden boughs over dark needles, frosted rather than white cones.
                    green.lerp(rgb(0.62, 0.68, 0.74), 0.42)
                } else {
                    green
                }
            };
            for tier in 0..3 {
                let y = height * (0.18 + tier as f32 * 0.24);
                let radius = height * (0.24 - tier as f32 * 0.055);
                shape.prism(Vec3::Y * y, (radius, 0.0), height * 0.42, 7, needles);
            }
        }
        ClusterKind::TreeFern => {
            let height = dice.range(4.0, 6.5);
            shape.prism(Vec3::ZERO, (0.2, 0.16), height, 5, bark);
            shape.lump(
                Vec3::Y * height,
                dice.range(2.2, 3.0),
                0.32,
                dice,
                leafy(rgb(0.04, 0.075, 0.025)),
            );
        }
        ClusterKind::Deadwood => {
            let height = dice.range(5.0, 9.0);
            let grey = |_: Vec3, n: Vec3| rgb(0.045, 0.04, 0.036) * (0.8 + 0.3 * n.y.abs());
            shape.prism(Vec3::ZERO, (0.32, 0.08), height, 5, grey);
            for _ in 0..2 {
                let y = height * dice.range(0.45, 0.75);
                let angle = dice.range(0.0, TAU);
                let reach = Vec3::new(angle.cos(), 0.7, angle.sin()) * height * 0.3;
                shape.face(
                    Vec3::Y * y,
                    Vec3::Y * (y + 0.4) + reach,
                    Vec3::Y * (y + 0.25),
                    grey,
                );
            }
        }
        ClusterKind::Shrub => {
            let tone = rgb(0.06, 0.055, 0.025).lerp(rgb(0.035, 0.06, 0.02), dice.unit());
            shape.lump(Vec3::Y * 0.6, dice.range(1.2, 2.0), 0.6, dice, leafy(tone));
        }
        ClusterKind::Boulder => {
            let stone = |_: Vec3, n: Vec3| rgb(0.11, 0.1, 0.09) * (0.7 + 0.35 * n.y.max(0.0));
            shape.lump(Vec3::Y * 0.5, dice.range(1.4, 2.6), 0.62, dice, stone);
        }
        ClusterKind::Ice => {
            let ice = |_: Vec3, n: Vec3| rgb(0.42, 0.55, 0.66) * (0.75 + 0.3 * n.y.max(0.0));
            shape.lump(Vec3::Y * 1.2, dice.range(2.0, 3.4), 1.3, dice, ice);
        }
        ClusterKind::Spire => {
            // A hoodoo: a talus skirt, a leaning, pinched column and a wider caprock.
            let height = dice.range(9.0, 18.0);
            let r = dice.range(1.8, 2.8);
            let rock = banded(rgb(0.32, 0.17, 0.08), rgb(0.42, 0.27, 0.13), 2.3);
            let rings = [
                (0.0, r * 2.1),
                (height * 0.14, r * 1.25),
                (height * 0.5, r * 0.78),
                (height * 0.82, r * 0.62),
                (height * 0.9, r * 0.95),
                (height, r * 0.7),
            ];
            shape.crag(&rings, 7, dice, rock);
        }
        ClusterKind::Butte => {
            // A mesa remnant: a broad talus apron below sheer, banded cliffs and a flat top.
            let height = dice.range(11.0, 22.0);
            let radius = dice.range(9.0, 16.0);
            let rock = banded(rgb(0.30, 0.16, 0.08), rgb(0.44, 0.28, 0.14), 3.1);
            let rings = [
                (0.0, radius * 1.55),
                (height * 0.3, radius * 1.08),
                (height * 0.38, radius),
                (height * 0.94, radius * 0.92),
                (height, radius * 0.84),
            ];
            shape.crag(&rings, 11, dice, rock);
        }
        ClusterKind::Basalt => {
            // A lava outcrop: a broad, broken dome of dark rock with a few stubby jointed
            // columns breaking its crown; wider than tall, so it never reads as masonry.
            let rock = banded(rgb(0.025, 0.024, 0.026), rgb(0.05, 0.045, 0.045), 1.7);
            let reach = dice.range(4.5, 7.0);
            let crown = dice.range(2.4, 3.6);
            let mound = [
                (0.0, reach * 1.3),
                (crown * 0.45, reach * 0.95),
                (crown * 0.85, reach * 0.6),
                (crown, reach * 0.3),
            ];
            shape.crag(&mound, 8, dice, rock);
            for column in 0..4 {
                let angle = column as f32 / 4.0 * TAU + dice.range(0.0, 0.9);
                let out = dice.range(0.1, 0.55);
                let at = Vec3::new(angle.cos(), 0.0, angle.sin()) * reach * out;
                let height = crown + (1.0 - out) * dice.range(1.0, 2.6);
                shape.prism(at, (0.75, 0.7), height, 6, rock);
            }
        }
        ClusterKind::Ruin => {
            let stone = banded(rgb(0.2, 0.15, 0.1), rgb(0.26, 0.2, 0.14), 0.9);
            let mut x = -dice.range(4.0, 7.0);
            while x < 6.0 {
                let width = dice.range(1.2, 3.4);
                let height = dice.range(1.0, 5.5);
                shape.block(
                    Vec3::new(x, -0.3, -0.6),
                    Vec3::new(x + width, height, 0.6),
                    stone,
                );
                x += width + dice.range(0.0, 2.6);
            }
        }
        ClusterKind::Tower => {
            let stone = banded(rgb(0.19, 0.14, 0.09), rgb(0.25, 0.19, 0.13), 1.1);
            let (half, height) = (dice.range(2.0, 3.0), dice.range(8.0, 13.0));
            shape.block(
                Vec3::new(-half, -0.3, -half),
                Vec3::new(half, height, half),
                stone,
            );
            for i in 0..4 {
                let side = i as f32 / 4.0 * TAU;
                let at = Vec3::new(side.cos(), 0.0, side.sin()) * (half - 0.4) + Vec3::Y * height;
                shape.block(
                    at - Vec3::new(0.4, 0.0, 0.4),
                    at + Vec3::new(0.4, 0.9, 0.4),
                    stone,
                );
            }
        }
        ClusterKind::Camp => {
            let canvas = |_: Vec3, n: Vec3| rgb(0.22, 0.16, 0.1) * (0.7 + 0.35 * n.y.max(0.0));
            shape.prism(
                Vec3::ZERO,
                (dice.range(2.0, 2.8), 0.0),
                dice.range(2.4, 3.2),
                4,
                canvas,
            );
            let crate_wood = |_: Vec3, _: Vec3| rgb(0.12, 0.08, 0.05);
            shape.block(
                Vec3::new(2.6, 0.0, -0.5),
                Vec3::new(3.6, 1.0, 0.5),
                crate_wood,
            );
        }
    }
    shape
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_far_shape_is_a_few_dozen_triangles() {
        for kind in [
            ClusterKind::Broadleaf,
            ClusterKind::Conifer,
            ClusterKind::SnowConifer,
            ClusterKind::TreeFern,
            ClusterKind::Deadwood,
            ClusterKind::Shrub,
            ClusterKind::Boulder,
            ClusterKind::Spire,
            ClusterKind::Butte,
            ClusterKind::Basalt,
            ClusterKind::Ruin,
            ClusterKind::Tower,
            ClusterKind::Camp,
            ClusterKind::Ice,
        ] {
            let shape = build(kind, &mut Dice(7));
            let triangles = shape.positions.len() / 3;
            assert!((1..=160).contains(&triangles), "{kind:?}: {triangles}");
            assert!(shape.positions.iter().all(|p| p.is_finite()));
        }
    }
}
