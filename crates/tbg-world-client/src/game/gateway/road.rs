//! Physical, non-emissive landmarks that frame an ordinary walk-through road.

use bevy::prelude::*;
use serde::Deserialize;
use tbg_world_core::content::{Catalog, PassageDefinition, RegionBiome, RegionDefinition};

use super::{catalog, lettering};
use crate::{
    assets::AssetId,
    game::world_layout::{self, Layout},
    scenery::statics::{Placement, PropPresentation},
};

const BEFORE_TRIGGER_M: f32 = 1.45;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct RoadLook {
    pieces: Vec<Piece>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Piece {
    asset: String,
    offset_m: [f32; 2],
    yaw_degrees: f32,
    scale: [f32; 3],
    plaque: Option<[f32; 3]>,
}

pub(in crate::game) fn dress_road(
    commands: &mut Commands,
    layout: &mut Layout,
    root: Entity,
    region: &RegionDefinition,
    passage: &PassageDefinition,
    catalog: &Catalog,
) {
    let Some(look) = catalog::road_look(theme(region)) else {
        return;
    };
    let Some(destination) = catalog.region_id(passage.destination_region()) else {
        return;
    };
    let pose = pose(layout, passage);
    for piece in &look.pieces {
        let Some(id) = AssetId::parse(&piece.asset) else {
            continue;
        };
        let at = Vec2::from_array(piece.offset_m);
        let at = pose.transform_point(Vec3::new(at.x, 0., at.y)).xz();
        let rotation = pose.rotation * Quat::from_rotation_y(piece.yaw_degrees.to_radians());
        let transform = Transform::from_xyz(at.x, layout.height(at), at.y)
            .with_rotation(rotation)
            .with_scale(Vec3::from_array(piece.scale));
        layout.placements.push(Placement {
            id,
            transform,
            presentation: PropPresentation {
                shadows: true,
                visible_until: None,
            },
        });
        if let Some(plaque) = piece.plaque {
            let plaque = transform.transform_point(Vec3::from_array(plaque));
            let label = commands
                .spawn((
                    Name::new("Road gate inscription"),
                    Transform::from_translation(plaque).with_rotation(rotation),
                    Visibility::Inherited,
                    ChildOf(root),
                ))
                .id();
            lettering::spawn(commands, label, destination, [0.; 3]);
        }
    }
}

fn pose(layout: &Layout, passage: &PassageDefinition) -> Transform {
    let area = world_layout::rect(passage.trigger());
    let (_, inward) = world_layout::road_edge(layout.bounds, area.center());
    let at = area.center() + inward * (area.half_size().dot(inward.abs()) + BEFORE_TRIGGER_M);
    Transform::from_xyz(at.x, layout.height(at), at.y)
        .with_rotation(Quat::from_rotation_y(inward.x.atan2(inward.y)))
}

fn theme(region: &RegionDefinition) -> &'static str {
    match region.key() {
        "capital" | "beginners-city" => "city",
        "river-basin" => "basin",
        "ancient-highlands" => "highlands",
        "bandit-city" => "outlaw",
        _ => match region.biome() {
            RegionBiome::Frontier => "forest",
            RegionBiome::Scorched => "scorched",
            RegionBiome::SandDesert => "sand",
            RegionBiome::FrozenDesert => "frozen",
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tbg_world_core::content::PassageKind;

    /// ADR-0068 LB-07 and C022-I03: road landmarks face the walkable corridor and never
    /// become portal-effect sources.
    #[test]
    fn road_gates_frame_the_authored_crossing_and_never_select_portal_effects() {
        let catalog = crate::game::catalog::load().unwrap();
        for region in catalog.regions() {
            let layout = world_layout::build(region, &catalog);
            let roads = region
                .passages()
                .iter()
                .filter(|p| p.kind() == PassageKind::Road);
            for road in roads {
                let tag = format!("{}/{}", region.key(), road.key());
                let look = catalog::road_look(theme(region)).unwrap_or_else(|| panic!("{tag}"));
                assert_eq!(
                    look.pieces
                        .iter()
                        .filter(|piece| piece.plaque.is_some())
                        .count(),
                    1,
                    "{tag}: the destination is painted on one physical plaque",
                );
                assert!(
                    look.pieces
                        .iter()
                        .all(|p| AssetId::parse(&p.asset).is_some()),
                    "{tag}"
                );
                assert!(super::super::style(region, road).is_none(), "{tag}");
                let area = world_layout::rect(road.trigger());
                let tf = pose(&layout, road);
                let facade = (tf.rotation * Vec3::Z).xz();
                let into_region = tf.translation.xz() - area.center();
                assert!(facade.dot(into_region) > 1.4, "{tag}");
                assert!(layout.bounds.contains(tf.translation.xz()), "{tag}");
            }
        }
    }
}
