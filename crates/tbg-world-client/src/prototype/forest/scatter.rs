//! Deterministic seeded placement of border trees, groves, logs, and ground cover.

use std::f32::consts::TAU;

use bevy::prelude::*;

use super::Forest;
use super::schema::{Kind, Prop, Seed, distance_to_path};

impl Forest {
    pub(super) fn scatter(&mut self) {
        let mut random = Seed(self.layout.seed);
        for index in 0..self.layout.groves.len() {
            let (center, radius, trees, understory) = {
                let grove = &self.layout.groves[index];
                (
                    Vec2::from_array(grove.center),
                    grove.radius_m,
                    grove.trees,
                    grove.understory,
                )
            };
            for item in 0..(trees + understory) {
                let kind = if item < trees {
                    Kind::Tree
                } else {
                    [Kind::Rock, Kind::Shrub, Kind::Fern, Kind::Shrub][item as usize % 4]
                };
                let scale = 0.72 + random.unit() * 0.62;
                self.place(&mut random, kind, scale, |random| {
                    center + Vec2::from_angle(random.unit() * TAU) * random.unit().sqrt() * radius
                });
            }
        }
        // A natural boundary: a loose ring of trees just inside the ridge.
        let edge = self.layout.half_extent_m;
        for _ in 0..self.layout.border_trees {
            let scale = 0.85 + random.unit() * 0.5;
            self.place(&mut random, Kind::Tree, scale, |random| {
                let along = random.unit() * 2.0 - 1.0;
                let inset = edge - 2.0 - random.unit() * 7.0;
                match (random.unit() * 4.0) as u8 {
                    0 => Vec2::new(along * edge, inset),
                    1 => Vec2::new(along * edge, -inset),
                    2 => Vec2::new(inset, along * edge),
                    _ => Vec2::new(-inset, along * edge),
                }
            });
        }
        let cover = &self.layout.ground_cover;
        let counts = [
            (Kind::Log, u16::from(cover.log), 0.8_f32, 0.4_f32),
            (Kind::Rock, cover.pebble, 0.35_f32, 0.25_f32),
            (Kind::Fern, cover.fern, 0.7_f32, 0.6_f32),
            (Kind::Grass, cover.grass, 0.6_f32, 0.7_f32),
        ];
        for (kind, count, base, spread) in counts {
            for _ in 0..count {
                let scale = (base + random.unit() * spread).min(2.0);
                self.place(&mut random, kind, scale, |random| {
                    Vec2::new(random.unit() * 2.0 - 1.0, random.unit() * 2.0 - 1.0) * edge
                });
            }
        }
    }

    /// Try up to twelve candidate points; keep the first that fits.
    fn place(
        &mut self,
        random: &mut Seed,
        kind: Kind,
        scale: f32,
        mut candidate: impl FnMut(&mut Seed) -> Vec2,
    ) {
        for _ in 0..12 {
            let at = candidate(random);
            // Ferns prefer shade and grass prefers light.
            let cover = self.canopy_cover(at);
            let liked = match kind {
                Kind::Fern => 0.25 + cover,
                Kind::Grass => 1.0 - 0.8 * cover,
                _ => 1.0,
            };
            if random.unit() > liked || !self.fits(kind, at) {
                continue;
            }
            self.props.push(Prop {
                kind,
                at: at.to_array(),
                scale,
                yaw: random.unit() * TAU,
            });
            return;
        }
    }

    fn fits(&self, kind: Kind, at: Vec2) -> bool {
        let small = matches!(kind, Kind::Grass | Kind::Fern);
        let edge = if matches!(kind, Kind::Tree) { 1.0 } else { 1.8 };
        let clearing = at.distance(Vec2::from_array(self.layout.clearing.center));
        let trail = distance_to_path(&self.trail, at);
        let width = self.layout.trail_half_width_m;
        // Tree crowns reach 4 to 5 m, so trunks keep clear of the trail and clearing.
        let (clearing_gap, trail_gap) = match kind {
            Kind::Tree => (9.5, width + 3.6),
            _ if small => (self.layout.clearing.radius_m + 0.6, width * 0.85),
            _ => (7.5, width + 1.5),
        };
        if at.abs().max_element() > self.layout.half_extent_m - edge
            || clearing < clearing_gap
            || trail < trail_gap
        {
            return false;
        }
        self.props.iter().all(|prop| {
            let separation = match (kind, prop.kind) {
                (Kind::Tree, Kind::Tree) => 2.8,
                _ if small => 0.35,
                (_, Kind::Grass | Kind::Fern) => 0.35,
                _ => 0.9,
            };
            at.distance_squared(prop.at.into()) >= separation * separation
        })
    }
}
