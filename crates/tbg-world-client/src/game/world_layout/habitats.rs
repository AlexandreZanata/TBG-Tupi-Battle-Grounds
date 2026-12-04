//! Catalog-anchored biome transitions and landmark silhouettes around hunting clearings.

use bevy::prelude::*;
use tbg_world_core::content::RegionDefinition;

use super::{
    Builder, Layout,
    flora::{Kind, place},
    geometry::{CM, inset, meters, smoothstep},
};

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum HabitatKind {
    Farm,
    Lagoon,
    Oxbow,
    Highlands,
    Wallow,
    Roost,
    Den,
}

#[derive(Clone, Copy)]
pub(super) struct Habitat {
    pub kind: HabitatKind,
    pub center: Vec2,
    pub radius: f32,
}

pub(super) fn collect(region: &RegionDefinition, predator_pad: Option<&str>) -> Vec<Habitat> {
    let mut patches: Vec<_> = region
        .territories()
        .iter()
        .filter_map(|area| {
            let kind = match area.key() {
                "outpost-capybara-pen" => HabitatKind::Farm,
                "capybara-meadow" => HabitatKind::Lagoon,
                "toxodon-wallow" => HabitatKind::Wallow,
                "irritator-oxbow" => HabitatKind::Oxbow,
                "megatherium-glade" => HabitatKind::Highlands,
                "terror-bird-roost" => HabitatKind::Roost,
                // ADR-0042 Prehistoric Wildlife habitats reuse the existing dressing families.
                "fern-grove" => HabitatKind::Lagoon,
                "primordial-marsh" => HabitatKind::Wallow,
                "dry-banks" => HabitatKind::Oxbow,
                "fossil-slopes" | "highland-vale" => HabitatKind::Highlands,
                "predator-clearing" => HabitatKind::Den,
                _ => return None,
            };
            Some(Habitat {
                kind,
                center: meters(region.spawn_pad_position(area.home_pad_key())?),
                radius: area.habitat_half_extent_cm() as f32 * CM,
            })
        })
        .collect();
    if let Some(home) = predator_pad.and_then(|key| region.spawn_pad_position(key)) {
        patches.push(Habitat {
            kind: HabitatKind::Den,
            center: meters(home),
            radius: 10.0,
        });
    }
    patches
}

impl Layout {
    pub(super) fn habitat_at(&self, at: Vec2) -> Option<(HabitatKind, f32)> {
        self.habitats
            .iter()
            .map(|patch| {
                let distance = (at - patch.center).length() / patch.radius;
                (patch.kind, 1.0 - smoothstep(0.68, 1.85, distance))
            })
            .max_by(|a, b| a.1.total_cmp(&b.1))
            .filter(|(_, weight)| *weight > 0.0)
    }

    /// Rock exposure, wet alluvium and volcanic litter reach the terrain separately.
    pub(in crate::game) fn ground_biome(&self, at: Vec2) -> (f32, f32, f32) {
        match self.habitat_at(at) {
            Some((HabitatKind::Roost | HabitatKind::Highlands, weight)) => (weight, 0.0, 0.0),
            Some((HabitatKind::Wallow | HabitatKind::Oxbow, weight)) => (0.0, weight, 0.0),
            Some((HabitatKind::Den, weight)) => (0.0, 0.0, weight),
            _ => (0.0, 0.0, 0.0),
        }
    }
}

/// Reserve a landmark on the closest blocked footprint before filling it with scenery.
pub(super) fn landmarks(b: &mut Builder<'_>) {
    for patch in b.layout.habitats.clone() {
        if patch.kind == HabitatKind::Farm {
            continue;
        }
        let nearest = b
            .layout
            .solids
            .iter()
            .filter(|rect| rect.width().min(rect.height()) >= 4.5)
            .min_by(|a, c| {
                let distance = |rect: &&Rect| rect.center().distance_squared(patch.center);
                distance(a).total_cmp(&distance(c))
            })
            .copied();
        let Some(area) = nearest else { continue };
        let safe = inset(area, 1.85);
        let at = patch.center.clamp(safe.min, safe.max);
        let (kind, scale) = match patch.kind {
            HabitatKind::Oxbow => (Kind::Log, 1.40),
            HabitatKind::Highlands => (Kind::Fossil, 1.53),
            HabitatKind::Roost => (Kind::Nest, 1.38),
            HabitatKind::Den => (Kind::Fossil, 1.20),
            HabitatKind::Wallow => (Kind::Log, 1.05),
            HabitatKind::Lagoon => (Kind::TreeFern, 1.35),
            HabitatKind::Farm => continue,
        };
        b.solid_points.push((at, 1.95));
        place(b, kind, at, scale);
        if patch.kind == HabitatKind::Roost && area.width() >= 6.2 {
            let opposite = (area.center() * 2.0 - at).clamp(safe.min, safe.max);
            if at.distance(opposite) > 3.0 {
                b.solid_points.push((opposite, 1.6));
                place(b, Kind::Fossil, opposite, 0.88);
            }
        }
    }
}

/// A three-toed bird crosses the gravel in alternating, gradually turning strides.
pub(super) fn trackways(b: &mut Builder<'_>) {
    use crate::{
        assets::AssetId,
        scenery::statics::{Placement, PropPresentation},
    };
    let Some(id) = AssetId::parse("forest_roost_track_a") else {
        return;
    };
    for patch in b
        .layout
        .habitats
        .iter()
        .filter(|area| area.kind == HabitatKind::Roost)
    {
        let base = patch.center + Vec2::new(-0.55, 0.48) * patch.radius;
        for i in 0..12 {
            let step = i as f32;
            let angle = 0.50 + 0.026 * step;
            let along = Vec2::new(angle.sin(), angle.cos());
            let lateral = Vec2::new(along.y, -along.x) * if i % 2 == 0 { 0.095 } else { -0.095 };
            let at = base + along * (0.51 * step) + lateral;
            if b.layout
                .solids
                .iter()
                .chain(&b.layout.water)
                .any(|area| area.contains(at))
            {
                continue;
            }
            b.layout.placements.push(Placement {
                id: id.clone(),
                transform: Transform::from_xyz(at.x, b.layout.height(at) + 0.014, at.y)
                    .with_rotation(Quat::from_rotation_y(angle + std::f32::consts::PI))
                    .with_scale(Vec3::splat(0.78 + 0.04 * (i % 3) as f32)),
                presentation: PropPresentation {
                    shadows: false,
                    visible_until: Some(24.0),
                },
            });
        }
    }
}
