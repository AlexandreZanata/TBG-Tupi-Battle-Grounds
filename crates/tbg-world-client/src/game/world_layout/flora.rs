//! Region perimeter forest wall, meadow wildflower/grass ground cover, and prop selection.

use std::f32::consts::TAU;

use bevy::prelude::*;

use super::geometry::{PATH_HALF_WIDTH_M, gates, inset, rect_distance};
use super::{Builder, habitats::HabitatKind};
use crate::{
    assets::AssetId,
    scenery::statics::{Placement, PropPresentation},
};

const WALL_NEAR_M: f32 = 1.2;
const WALL_FAR_M: f32 = 15.5;
const GATE_GAP_M: f32 = 7.0;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Kind {
    Tree,
    Rock,
    Shrub,
    Fern,
    Grass,
    Flower,
    Reed,
    LilyPad,
    Log,
    Nest,
    Fossil,
    TreeFern,
    Strata,
}

impl Kind {
    fn asset(self, pick: u64) -> &'static str {
        let choices: &[&str] = match self {
            Self::Nest => &["forest_roost_nest_a"],
            Self::Fossil => &["forest_fossil_ribs_a"],
            Self::TreeFern => &["forest_tree_fern_a"],
            Self::Strata => &["forest_strata_a"],
            Self::Tree => &[
                "forest_cecropia_a",
                "forest_parana_pine_a",
                "forest_tree_a",
                "forest_cecropia_a",
                "forest_tree_b",
                "forest_parana_pine_a",
            ],
            Self::Rock => &["forest_rock_a", "forest_rock_b"],
            Self::Shrub => &["forest_shrub_a"],
            Self::Fern => &["forest_fern_a"],
            Self::Grass => &["forest_grass_a"],
            Self::Flower => &["forest_flower_a"],
            Self::Reed => &["forest_reed_a"],
            Self::LilyPad => &["forest_lilypad_a"],
            Self::Log => &["forest_log_a"],
        };
        choices[(pick % choices.len() as u64) as usize]
    }

    fn presentation(self) -> PropPresentation {
        match self {
            Self::Grass | Self::Flower => PropPresentation {
                shadows: false,
                visible_until: Some(42.0),
            },
            Self::Fern | Self::Reed | Self::LilyPad => PropPresentation {
                shadows: false,
                visible_until: Some(58.0),
            },
            Self::Nest | Self::Fossil | Self::TreeFern | Self::Strata => PropPresentation {
                shadows: true,
                visible_until: Some(72.0),
            },
            _ => PropPresentation {
                shadows: true,
                visible_until: None,
            },
        }
    }
}

pub(super) fn place(b: &mut Builder<'_>, kind: Kind, at: Vec2, scale: f32) {
    let Some(id) = AssetId::parse(kind.asset(b.random.pick())) else {
        return;
    };
    let height = if kind == Kind::LilyPad {
        0.044
    } else {
        b.layout.height(at) - 0.04
    };
    b.layout.placements.push(Placement {
        id,
        transform: Transform::from_xyz(at.x, height, at.y)
            .with_rotation(Quat::from_rotation_y(b.random.unit() * TAU))
            .with_scale(Vec3::splat(scale)),
        presentation: kind.presentation(),
    });
}

pub(super) fn cover_and_wall(b: &mut Builder<'_>) {
    wall(b);
    cover(b);
}

fn wall(b: &mut Builder<'_>) {
    use tbg_world_core::content::RegionBiome;
    let biome = b.region.biome();
    let gates = gates(b.region, b.layout.bounds);
    let outer = Rect::from_corners(
        b.layout.bounds.min - WALL_FAR_M,
        b.layout.bounds.max + WALL_FAR_M,
    );
    let perimeter = 2.0 * (b.layout.bounds.width() + b.layout.bounds.height());
    let density = if biome == RegionBiome::Frontier {
        2.2
    } else {
        4.6
    };
    let attempts = (perimeter * (WALL_FAR_M - WALL_NEAR_M) / density) as usize;
    for _ in 0..attempts {
        let at = b.random.within(outer);
        let outside = rect_distance(b.layout.bounds, at);
        if !(WALL_NEAR_M..=WALL_FAR_M).contains(&outside)
            || gates
                .iter()
                .any(|gate| gate.distance(at) < GATE_GAP_M + outside * 0.5)
        {
            continue;
        }
        let roll = b.random.unit();
        let grove = crate::scenery::ground::fractal(at * 0.057);
        let (kind, radius, scale) = match biome {
            RegionBiome::Frontier => {
                if outside > 8.5 {
                    if roll < 0.72 {
                        (
                            Kind::Tree,
                            1.75,
                            0.85 + b.random.unit() * 0.65 + grove * 0.30,
                        )
                    } else {
                        (Kind::Shrub, 0.80, 1.35 + b.random.unit() * 0.75)
                    }
                } else if roll < 0.34 + grove * 0.28 {
                    (
                        Kind::Tree,
                        1.75,
                        0.78 + b.random.unit() * 0.62 + grove * 0.30,
                    )
                } else if roll < 0.64 {
                    (Kind::TreeFern, 0.78, 1.05 + b.random.unit() * 1.25)
                } else if roll < 0.90 {
                    (Kind::Shrub, 0.72, 1.10 + b.random.unit() * 0.65)
                } else {
                    (Kind::Rock, 0.85, 0.82 + b.random.unit() * 0.85)
                }
            }
            RegionBiome::Scorched => {
                if roll < 0.45 {
                    (Kind::Strata, 1.50, 1.20 + b.random.unit() * 0.90)
                } else if roll < 0.82 {
                    (Kind::Rock, 1.05, 1.05 + b.random.unit() * 0.95)
                } else if roll < 0.92 {
                    (Kind::Fossil, 1.35, 0.95 + b.random.unit() * 0.45)
                } else {
                    (Kind::Log, 0.95, 0.95 + b.random.unit() * 0.40)
                }
            }
            RegionBiome::SandDesert => {
                if roll < 0.50 {
                    (Kind::Strata, 1.65, 1.25 + b.random.unit() * 0.95)
                } else if roll < 0.88 {
                    (Kind::Rock, 1.10, 0.95 + b.random.unit() * 0.85)
                } else {
                    (Kind::Fossil, 1.40, 1.0 + b.random.unit() * 0.45)
                }
            }
            RegionBiome::FrozenDesert => {
                if roll < 0.45 {
                    (Kind::Strata, 1.60, 1.30 + b.random.unit() * 0.95)
                } else if roll < 0.85 {
                    (Kind::Rock, 1.15, 1.05 + b.random.unit() * 0.90)
                } else {
                    (Kind::Fossil, 1.35, 0.95 + b.random.unit() * 0.40)
                }
            }
        };
        if b.solid_points
            .iter()
            .all(|(point, other)| point.distance(at) >= radius + other)
        {
            b.solid_points.push((at, radius));
            place(b, kind, at, scale);
        }
    }
}

fn cover(b: &mut Builder<'_>) {
    if b.region.biome() != tbg_world_core::content::RegionBiome::Frontier {
        return;
    }
    let bounds = b.layout.bounds;
    let area = bounds.width() * bounds.height();
    let mut plants = vec![
        (Kind::Grass, (area / 5.5) as usize, (0.62, 0.65)),
        (Kind::Fern, (area / 26.0) as usize, (0.60, 0.50)),
    ];
    for solid in b.layout.solids.clone() {
        let expanded = inset(solid, -0.55);
        for tuft in 0..18 {
            let side = (b.random.pick() % 4) as usize;
            let t = b.random.unit();
            let at = match side {
                0 => Vec2::new(expanded.min.x + t * expanded.width(), expanded.min.y),
                1 => Vec2::new(expanded.min.x + t * expanded.width(), expanded.max.y),
                2 => Vec2::new(expanded.min.x, expanded.min.y + t * expanded.height()),
                _ => Vec2::new(expanded.max.x, expanded.min.y + t * expanded.height()),
            };
            let kind = if tuft % 5 == 0 {
                Kind::Fern
            } else if tuft % 7 == 0 {
                Kind::Flower
            } else {
                Kind::Grass
            };
            cover_at(b, kind, at, (0.80, 0.55));
        }
    }
    for patch in b.layout.habitats.clone() {
        // Loose groups with open gaps frame the encounter and keep its center readable.
        let groups = (patch.radius * 1.7) as usize;
        for _ in 0..groups {
            let heading = b.random.unit() * TAU;
            let distance = (0.65 + 0.58 * b.random.unit()) * patch.radius;
            let center = patch.center + Vec2::from_angle(heading) * distance;
            for _ in 0..7 {
                let at = center + Vec2::new(b.random.unit() - 0.5, b.random.unit() - 0.5) * 3.1;
                let choice = b.random.unit();
                let kind = match patch.kind {
                    HabitatKind::Farm | HabitatKind::Lagoon if choice < 0.44 => Kind::Flower,
                    HabitatKind::Wallow | HabitatKind::Oxbow if choice < 0.54 => Kind::Reed,
                    HabitatKind::Den | HabitatKind::Roost | HabitatKind::Highlands
                        if choice < 0.70 =>
                    {
                        Kind::Fern
                    }
                    _ => Kind::Grass,
                };
                cover_at(b, kind, at, (0.72, 0.62));
            }
        }
    }
    for (kind, count, size) in plants.drain(..) {
        for _ in 0..count {
            let at = b.random.within(bounds);
            cover_at(b, kind, at, size);
        }
    }
    // Wildflowers seed in drifts of a few heads rather than one by one.
    for _ in 0..(area / 150.0) as usize {
        let center = b.random.within(bounds);
        for _ in 0..4 + b.random.pick() % 6 {
            let at =
                center + Vec2::from_angle(b.random.unit() * TAU) * b.random.unit().sqrt() * 1.4;
            cover_at(b, Kind::Flower, at, (0.62, 0.40));
        }
    }
}

fn cover_at(b: &mut Builder<'_>, kind: Kind, at: Vec2, (base, spread): (f32, f32)) {
    if !b.layout.bounds.contains(at) {
        return;
    }
    if matches!(b.layout.habitat_at(at), Some((HabitatKind::Roost, w)) if w > 0.45)
        && (kind == Kind::Flower || b.random.unit() < 0.72)
    {
        return;
    }
    let blocked = b
        .layout
        .solids
        .iter()
        .chain(&b.layout.water)
        .chain(&b.layout.pads);
    if blocked
        .into_iter()
        .any(|area| inset(*area, -0.3).contains(at))
        || b.layout.path_distance(at) < PATH_HALF_WIDTH_M * 0.9
        || b.layout
            .plaza
            .is_some_and(|(center, radius)| center.distance(at) < radius)
        || (kind == Kind::Fern
            && b.layout
                .expansion_plots
                .iter()
                .any(|plot| plot.contains(at)))
        || b.cover_points
            .iter()
            .any(|other| other.distance_squared(at) < 0.12)
    {
        return;
    }
    b.cover_points.push(at);
    let scale = base + b.random.unit() * spread;
    place(b, kind, at, scale);
}
