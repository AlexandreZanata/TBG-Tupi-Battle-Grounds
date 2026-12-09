//! Meadow wildflower and grass ground cover of Frontier regions, and prop kind selection.

use std::f32::consts::TAU;

use bevy::prelude::*;

use super::geometry::{PATH_HALF_WIDTH_M, inset};
use super::{Builder, habitats::HabitatKind};
use crate::{
    assets::AssetId,
    scenery::statics::{Placement, PropPresentation},
};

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
    // ADR-0068 biome communities beyond the Frontier (Seamless Botany, flora catalogue).
    DryTussock,
    FrostTussock,
    AshTussock,
    Ephedra,
    Frostheath,
    Horsetail,
    AridFern,
    ClubMoss,
    WaterFlower,
    Thornbush,
    BurntThornbush,
    Snag,
    BurntSnag,
    SnowConifer,
    Cycad,
    FanPalm,
    // Seamless Botany biome rocks and deadfall (ADR-0068 §7): substitutes, never additions.
    ForestConifer,
    Deadfall,
    FrozenDeadfall,
    AshDeadfall,
    Mesa,
    Hoodoo,
    Snowcap,
    BasaltRock,
    Cinder,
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
            Self::DryTussock => &["flora_tussock_a"],
            Self::FrostTussock => &["flora_tussock_b"],
            Self::AshTussock => &["flora_tussock_c"],
            Self::Ephedra => &["flora_ephedra_a"],
            Self::Frostheath => &["flora_frostheath_a"],
            Self::Horsetail => &[
                "flora_equisetites_a",
                "flora_equisetites_b",
                "flora_equisetites_c",
            ],
            Self::AridFern => &[
                "flora_weichselia_a",
                "flora_weichselia_b",
                "flora_weichselia_c",
            ],
            Self::ClubMoss => &[
                "flora_lycopodites_a",
                "flora_lycopodites_b",
                "flora_lycopodites_c",
            ],
            Self::WaterFlower => &[
                "flora_archaefructus_a",
                "flora_archaefructus_b",
                "flora_archaefructus_c",
            ],
            Self::Thornbush => &["flora_thornbush_a"],
            Self::BurntThornbush => &["flora_thornbush_b"],
            Self::Snag => &["flora_snag_a"],
            Self::BurntSnag => &["flora_snag_b"],
            Self::SnowConifer => &["flora_pityophyllum_a", "flora_pityophyllum_b"],
            Self::Cycad => &[
                "flora_williamsonia_a",
                "flora_williamsonia_b",
                "flora_williamsonia_c",
                "flora_cycadeoidea_a",
                "flora_cycadeoidea_b",
            ],
            Self::FanPalm => &["flora_sabalites_a"],
            Self::ForestConifer => &["flora_pityophyllum_c"],
            Self::Deadfall => &["flora_deadfall_a"],
            Self::FrozenDeadfall => &["flora_deadfall_b"],
            Self::AshDeadfall => &["flora_deadfall_c"],
            Self::Mesa => &["rock_desert_mesa_a"],
            Self::Hoodoo => &["rock_desert_hoodoo_a"],
            Self::Snowcap => &["rock_frozen_snowcap_a"],
            Self::BasaltRock => &["rock_scorched_basalt_a"],
            Self::Cinder => &["rock_scorched_cinder_a"],
        };
        choices[(pick % choices.len() as u64) as usize]
    }

    fn presentation(self) -> PropPresentation {
        match self {
            Self::Grass | Self::Flower => PropPresentation {
                shadows: false,
                visible_until: Some(42.0),
            },
            Self::DryTussock
            | Self::FrostTussock
            | Self::AshTussock
            | Self::ClubMoss
            | Self::Frostheath => PropPresentation {
                shadows: false,
                visible_until: Some(44.0),
            },
            Self::Fern
            | Self::Reed
            | Self::LilyPad
            | Self::Ephedra
            | Self::Horsetail
            | Self::AridFern
            | Self::WaterFlower => PropPresentation {
                shadows: false,
                visible_until: Some(58.0),
            },
            Self::Nest
            | Self::Fossil
            | Self::TreeFern
            | Self::Strata
            | Self::Snowcap
            | Self::Cinder => PropPresentation {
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
    let height = match kind {
        Kind::LilyPad => 0.044,
        Kind::WaterFlower => 0.02,
        _ => b.layout.height(at) - 0.04,
    };
    b.layout.placements.push(Placement {
        id,
        transform: Transform::from_xyz(at.x, height, at.y)
            .with_rotation(Quat::from_rotation_y(b.random.unit() * TAU))
            .with_scale(Vec3::splat(scale)),
        presentation: kind.presentation(),
    });
}

/// Turn the placement at `index` into `kind` at `scale`, keeping its spot and rotation and
/// drawing no random numbers; it casts a sun shadow only if the old one did and `kind` does.
pub(super) fn swap(b: &mut Builder<'_>, index: usize, kind: Kind, scale: f32, pick: u64) {
    let Some(id) = AssetId::parse(kind.asset(pick)) else {
        return;
    };
    let presentation = kind.presentation();
    let placed = &mut b.layout.placements[index];
    placed.id = id;
    placed.transform.scale = Vec3::splat(scale);
    placed.presentation = PropPresentation {
        shadows: placed.presentation.shadows && presentation.shadows,
        ..presentation
    };
}

/// `place` with a scale of `base` plus up to `spread`.
pub(super) fn place_ranged(b: &mut Builder<'_>, kind: Kind, at: Vec2, (base, spread): (f32, f32)) {
    let scale = base + b.random.unit() * spread;
    place(b, kind, at, scale);
}

pub(super) fn cover_and_wall(b: &mut Builder<'_>) {
    super::border::wall(b);
    cover(b);
    super::biome_cover::dress(b);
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
