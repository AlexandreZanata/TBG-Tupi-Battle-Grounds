//! Grand Frontier Ranch plaques (ADR-0051): one carved plaque on the fence beside every exhibit
//! slot, drawn with the settlement's static props.

use bevy::prelude::*;
use tbg_world_core::content::PenStatus;

use super::Builder;
use super::geometry::meters;
use crate::{
    assets::AssetId,
    scenery::statics::{Placement, PropPresentation},
};

const PLAQUE: &str = "city_ranch_plaque_a";

pub(super) fn plaques(b: &mut Builder<'_>) {
    let (Some(ranch), Some(id)) = (b.region.ranch(), AssetId::parse(PLAQUE)) else {
        return;
    };
    for slot in ranch
        .pens()
        .iter()
        .filter(|pen| pen.status() == PenStatus::Open)
        .flat_map(|pen| pen.slots())
    {
        let (at, yaw) = slot.sign();
        let at = meters(at);
        let height = b.layout.height(at);
        b.layout.placements.push(Placement {
            id: id.clone(),
            transform: Transform::from_xyz(at.x, height, at.y)
                .with_rotation(Quat::from_rotation_y(f32::from(yaw).to_radians())),
            presentation: PropPresentation {
                shadows: true,
                visible_until: None,
            },
        });
        b.solid_points.push((at, 0.4));
    }
}
