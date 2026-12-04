//! Attach decorative city lights to the lamps, hearths, and windows of existing assets.

use bevy::prelude::*;
use tbg_world_core::{RegionId, content::RegionDefinition};

use super::{Emitter, FixtureKind, IGNITION_GROUPS, fire::FireAssets};
use crate::game::{ClientStatus, GameCatalog, GameFrame, world_dressing::Dressing};

struct Attachment {
    structure: &'static str,
    kind: FixtureKind,
    local: &'static [Vec3],
    priority: f32,
}

// Coordinates come from the corresponding Asset Factory generator. Its Blender
// (x, y, z) points become (x, z, -y) in glTF, before the region's yaw and scale.
const ATTACHMENTS: &[Attachment] = &[
    Attachment {
        structure: "explorer-lodge",
        kind: FixtureKind::Window,
        local: &[Vec3::new(-2.18, 1.66, 1.208), Vec3::new(2.18, 1.66, 1.208)],
        priority: 0.11,
    },
    Attachment {
        structure: "city-weapon-workshop",
        kind: FixtureKind::Lantern,
        local: &[Vec3::new(2.68, 2.12, 1.43)],
        priority: 0.05,
    },
    Attachment {
        structure: "city-player-market",
        kind: FixtureKind::Lantern,
        local: &[Vec3::new(-2.30, 2.10, 1.45), Vec3::new(2.30, 2.10, 1.45)],
        priority: 0.10,
    },
    Attachment {
        structure: "city-frontier-forge",
        kind: FixtureKind::Kiln,
        local: &[Vec3::new(-1.53, 0.37, 1.11)],
        priority: 0.11,
    },
    Attachment {
        structure: "city-explorer-tavern",
        kind: FixtureKind::Lantern,
        local: &[
            Vec3::new(-2.60, 2.12, 0.59),
            Vec3::new(0.0, 2.12, 0.59),
            Vec3::new(2.60, 2.12, 0.59),
        ],
        priority: 0.05,
    },
    Attachment {
        structure: "city-explorer-tavern",
        kind: FixtureKind::Hearth,
        local: &[Vec3::new(0.03, 0.19, 1.22)],
        priority: 0.13,
    },
    Attachment {
        structure: "assembly-hearth",
        kind: FixtureKind::Hearth,
        local: &[Vec3::new(-0.13, 0.13, 0.0)],
        priority: 0.13,
    },
];

#[derive(Default)]
pub(super) struct Installed {
    region: Option<RegionId>,
    root: Option<Entity>,
}

pub(super) fn dress(
    mut commands: Commands,
    frame: Res<GameFrame>,
    catalog: Res<GameCatalog>,
    ground: Res<Dressing>,
    assets: Res<FireAssets>,
    mut installed: Local<Installed>,
) {
    let region_id = frame
        .region_id
        .filter(|_| frame.status == ClientStatus::Active);
    if installed.region == region_id {
        return;
    }
    if let Some(root) = installed.root.take() {
        commands.entity(root).despawn();
    }
    installed.region = region_id;
    let Some(region) = region_id.and_then(|region| catalog.0.region_by_id(region)) else {
        return;
    };
    if region.key() != "capital" {
        return;
    }

    let root = commands
        .spawn((
            Name::new("City night lights"),
            Transform::default(),
            Visibility::default(),
        ))
        .id();
    installed.root = Some(root);
    for (attachment, transform) in structure_transforms(region, |at| ground.height_at(at)) {
        for (index, local) in attachment.local.iter().copied().enumerate() {
            let emitter = Emitter {
                kind: attachment.kind,
                origin: transform.transform_point(local),
                scale: transform.scale.x,
                group: group(attachment.structure, index),
                priority: attachment.priority,
            };
            assets.spawn(&mut commands, root, emitter, transform.rotation);
        }
    }
}

fn structure_transforms<'a>(
    region: &'a RegionDefinition,
    mut height: impl FnMut(Vec2) -> Option<f32> + 'a,
) -> impl Iterator<Item = (&'static Attachment, Transform)> + 'a {
    ATTACHMENTS.iter().filter_map(move |attachment| {
        let structure = region
            .structures()
            .iter()
            .find(|s| s.key() == attachment.structure)?;
        let position = structure.position();
        let at = Vec2::new(position.x_cm as f32, position.z_cm as f32) * 0.01;
        let transform = Transform::from_xyz(at.x, height(at)?, at.y)
            .with_rotation(Quat::from_rotation_y(
                f32::from(structure.yaw_deg()).to_radians(),
            ))
            .with_scale(Vec3::splat(f32::from(structure.scale_pct()) * 0.01));
        Some((attachment, transform))
    })
}

fn group(structure: &str, index: usize) -> usize {
    let hash = structure.bytes().fold(2_166_136_261_u32, |hash, byte| {
        (hash ^ u32::from(byte)).wrapping_mul(16_777_619)
    });
    (hash as usize + index) % IGNITION_GROUPS
}

#[cfg(test)]
mod tests {
    use super::*;
    use tbg_world_core::content::Catalog;

    #[test]
    fn c022_city_attachments_follow_published_structures_and_stay_in_bounds() {
        let catalog = Catalog::shipped().expect("read the shipped catalog for this fixture");
        let region = catalog.region("capital").unwrap();
        let bounds = region.bounds();
        let transforms: Vec<_> = structure_transforms(region, |_| Some(0.0)).collect();
        assert_eq!(transforms.len(), ATTACHMENTS.len());
        for (attachment, transform) in transforms {
            for (index, local) in attachment.local.iter().copied().enumerate() {
                let position = transform.transform_point(local) * 100.0;
                assert!(bounds.contains(tbg_world_core::Position::new(
                    position.x as i32,
                    position.z as i32
                )));
                assert!(group(attachment.structure, index) < IGNITION_GROUPS);
            }
        }
    }
}
