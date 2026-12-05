//! Animate a small fixed pool of vapor quads at the capital forge's authored chimney rim.

use super::super::{
    ClientStatus, GameCatalog, GameFrame,
    effects::{EffectAssets, Vapor, VaporSurface},
    scene::WorldCamera,
    world_dressing::Dressing,
};
use bevy::{light::NotShadowCaster, prelude::*};
use tbg_world_core::RegionId;

const RIM: Vec3 = Vec3::new(-1.53, 4.22, -0.21);
const WISPS: u8 = 4;
const INTERVAL: f32 = 0.78;
const LIFETIME: f32 = 2.75;

#[derive(Default)]
pub(in crate::game) struct Emitter {
    region: Option<RegionId>,
    rim: Option<Vec3>,
    allocated: bool,
    next_slot: u8,
    next_emit: f32,
}

#[derive(Component)]
pub(in crate::game) struct ForgeWisp {
    slot: u8,
    born: Option<f32>,
}

fn chimney(region: RegionId, catalog: &GameCatalog, ground: &Dressing) -> Option<Vec3> {
    let region = catalog.0.region_by_id(region)?;
    if region.key() != "capital" {
        return None;
    }
    let forge = region
        .structures()
        .iter()
        .find(|s| s.asset_id() == "city_frontier_forge_a")?;
    let p = forge.position();
    let at = Vec2::new(p.x_cm as f32, p.z_cm as f32) * 0.01;
    let base = Vec3::new(at.x, ground.height_at(at)?, at.y);
    let yaw = Quat::from_rotation_y(f32::from(forge.yaw_deg()).to_radians());
    Some(base + yaw * (RIM * (f32::from(forge.scale_pct()) * 0.01)))
}

fn reserve(commands: &mut Commands, assets: &EffectAssets, materials: &mut Assets<Vapor>) {
    for slot in 0..WISPS {
        let material = materials.add(Vapor {
            base: StandardMaterial {
                alpha_mode: AlphaMode::Blend,
                cull_mode: None,
                unlit: true,
                ..default()
            },
            extension: VaporSurface::default(),
        });
        commands.spawn((
            ForgeWisp { slot, born: None },
            Mesh3d(assets.sheet.clone()),
            MeshMaterial3d(material),
            Transform::default(),
            Visibility::Hidden,
            NotShadowCaster,
        ));
    }
}

#[allow(clippy::too_many_arguments)]
pub(in crate::game) fn update(
    mut commands: Commands,
    time: Res<Time>,
    frame: Res<GameFrame>,
    catalog: Res<GameCatalog>,
    ground: Res<Dressing>,
    assets: Res<EffectAssets>,
    mut materials: ResMut<Assets<Vapor>>,
    camera: Query<&GlobalTransform, With<WorldCamera>>,
    mut emitter: Local<Emitter>,
    mut wisps: Query<(
        &mut ForgeWisp,
        &MeshMaterial3d<Vapor>,
        &mut Transform,
        &mut Visibility,
    )>,
) {
    let region = frame
        .region_id
        .filter(|_| frame.status == ClientStatus::Active);
    if region != emitter.region {
        emitter.region = region;
        emitter.rim = region.and_then(|id| chimney(id, &catalog, &ground));
        for (mut wisp, _, _, mut visibility) in &mut wisps {
            wisp.born = None;
            *visibility = Visibility::Hidden;
        }
    }
    let Some(rim) = emitter.rim else { return };
    let nearby = frame.entities.iter().find(|p| p.local).is_some_and(|p| {
        let at = Vec2::new(p.x_cm, p.z_cm) * 0.01;
        at.distance_squared(Vec2::new(rim.x, rim.z)) < 32.0 * 32.0
    });
    if !emitter.allocated {
        if nearby {
            reserve(&mut commands, &assets, &mut materials);
            emitter.allocated = true;
        }
        return;
    }
    let now = time.elapsed_secs();
    let issue = if nearby && now >= emitter.next_emit {
        let index = emitter.next_slot;
        emitter.next_slot = (index + 1) % WISPS;
        emitter.next_emit = now + INTERVAL;
        Some(index)
    } else {
        None
    };
    let view = camera
        .single()
        .map(GlobalTransform::rotation)
        .unwrap_or(Quat::IDENTITY);
    for (mut wisp, material, mut transform, mut visibility) in &mut wisps {
        let seed = 2.3 * f32::from(wisp.slot) + 0.7;
        if Some(wisp.slot) == issue
            && let Some(mut vapor) = materials.get_mut(&material.0)
        {
            vapor.extension = VaporSurface::born(&time, LIFETIME, seed);
            wisp.born = Some(now);
            *visibility = Visibility::Inherited;
        }
        let Some(born) = wisp.born else { continue };
        let age = (now - born) / LIFETIME;
        if age >= 1.0 {
            wisp.born = None;
            *visibility = Visibility::Hidden;
            continue;
        }
        let bend = age * (0.46 + 0.14 * (age * 3. + seed).sin());
        transform.translation = rim + Vec3::new(bend, 0.08 + 1.85 * age, 0.09 * age * seed.sin());
        transform.rotation = view * Quat::from_rotation_z(seed + age * 0.34);
        let width = 0.37 + 1.11 * age;
        transform.scale = Vec3::new(width, width * 1.14, 1.);
    }
}
