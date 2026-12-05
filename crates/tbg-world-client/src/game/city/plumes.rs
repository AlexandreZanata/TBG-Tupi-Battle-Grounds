//! Animate a small fixed pool of vapor quads at the authored work site nearest the player: the
//! capital forge chimney and, since ADR-0050, the sawmill charcoal clamp, quarry and mine dust
//! and the tannery vats. Purely presentational; production is decided by the server.

use super::super::{
    ClientStatus, GameCatalog, GameFrame,
    effects::{EffectAssets, Vapor, VaporSurface},
    scene::WorldCamera,
    world_dressing::Dressing,
};
use bevy::{light::NotShadowCaster, prelude::*};
use tbg_world_core::RegionId;

const WISPS: u8 = 4;
/// Beyond this distance a site is out of view, so its quads stay idle.
const REACH_M: f32 = 32.0;

/// How one kind of work exhales: chimney smoke climbs, quarry dust rolls low and wide.
struct Plume {
    asset: &'static str,
    /// Emission point in the model's glTF space, before the structure's yaw and scale.
    rim: Vec3,
    rise: f32,
    drift: f32,
    width: (f32, f32),
    interval: f32,
    lifetime: f32,
}

const PLUMES: [Plume; 5] = [
    Plume {
        asset: "city_frontier_forge_a",
        rim: Vec3::new(-1.53, 4.22, -0.21),
        rise: 1.85,
        drift: 1.0,
        width: (0.37, 1.11),
        interval: 0.78,
        lifetime: 2.75,
    },
    // The charcoal clamp's smouldering crown.
    Plume {
        asset: "wild_forest_sawmill_a",
        rim: Vec3::new(2.75, 1.0, 2.0),
        rise: 2.2,
        drift: 1.3,
        width: (0.45, 1.3),
        interval: 0.9,
        lifetime: 3.2,
    },
    // Stone dust off the dressing bench.
    Plume {
        asset: "wild_basalt_quarry_a",
        rim: Vec3::new(-2.9, 1.05, 0.15),
        rise: 0.55,
        drift: 1.6,
        width: (0.5, 1.5),
        interval: 1.3,
        lifetime: 2.2,
    },
    // Ore dust where the cart is tipped.
    Plume {
        asset: "wild_highland_mine_a",
        rim: Vec3::new(0.0, 1.05, 0.4),
        rise: 0.6,
        drift: 1.4,
        width: (0.45, 1.4),
        interval: 1.4,
        lifetime: 2.1,
    },
    // Warm steam off the bark-tan vat.
    Plume {
        asset: "city_frontier_tannery_a",
        rim: Vec3::new(-1.6, 0.62, 0.45),
        rise: 1.1,
        drift: 0.5,
        width: (0.3, 0.8),
        interval: 1.1,
        lifetime: 2.4,
    },
];

#[derive(Default)]
pub(in crate::game) struct Emitter {
    region: Option<RegionId>,
    /// Every work site of the region: its world emission point and plume.
    sites: Vec<(Vec3, usize)>,
    allocated: bool,
    next_slot: u8,
    next_emit: f32,
}

#[derive(Component)]
pub(in crate::game) struct WorkWisp {
    slot: u8,
    born: Option<f32>,
    origin: Vec3,
    plume: usize,
}

fn sites(region: RegionId, catalog: &GameCatalog, ground: &Dressing) -> Vec<(Vec3, usize)> {
    let Some(region) = catalog.0.region_by_id(region) else {
        return Vec::new();
    };
    region
        .structures()
        .iter()
        .filter_map(|s| {
            let plume = PLUMES.iter().position(|p| p.asset == s.asset_id())?;
            let p = s.position();
            let at = Vec2::new(p.x_cm as f32, p.z_cm as f32) * 0.01;
            let base = Vec3::new(at.x, ground.height_at(at)?, at.y);
            let yaw = Quat::from_rotation_y(f32::from(s.yaw_deg()).to_radians());
            let rim = PLUMES[plume].rim * (f32::from(s.scale_pct()) * 0.01);
            Some((base + yaw * rim, plume))
        })
        .collect()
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
            WorkWisp {
                slot,
                born: None,
                origin: Vec3::ZERO,
                plume: 0,
            },
            Mesh3d(assets.sheet.clone()),
            MeshMaterial3d(material),
            Transform::default(),
            Visibility::Hidden,
            NotShadowCaster,
        ));
    }
}

/// The work site within reach of the local player, nearest first.
fn nearest(frame: &GameFrame, sites: &[(Vec3, usize)]) -> Option<(Vec3, usize)> {
    let player = frame.entities.iter().find(|p| p.local)?;
    let at = Vec2::new(player.x_cm, player.z_cm) * 0.01;
    sites
        .iter()
        .map(|&(rim, plume)| (at.distance_squared(Vec2::new(rim.x, rim.z)), rim, plume))
        .filter(|(d, _, _)| *d < REACH_M * REACH_M)
        .min_by(|a, b| a.0.total_cmp(&b.0))
        .map(|(_, rim, plume)| (rim, plume))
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
        &mut WorkWisp,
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
        emitter.sites = region.map_or_else(Vec::new, |id| sites(id, &catalog, &ground));
        for (mut wisp, _, _, mut visibility) in &mut wisps {
            wisp.born = None;
            *visibility = Visibility::Hidden;
        }
    }
    let site = nearest(&frame, &emitter.sites);
    if !emitter.allocated {
        if site.is_some() {
            reserve(&mut commands, &assets, &mut materials);
            emitter.allocated = true;
        }
        return;
    }
    let now = time.elapsed_secs();
    let issue = match site {
        Some((rim, plume)) if now >= emitter.next_emit => {
            let index = emitter.next_slot;
            emitter.next_slot = (index + 1) % WISPS;
            emitter.next_emit = now + PLUMES[plume].interval;
            Some((index, rim, plume))
        }
        _ => None,
    };
    let view = camera
        .single()
        .map(GlobalTransform::rotation)
        .unwrap_or(Quat::IDENTITY);
    for (mut wisp, material, mut transform, mut visibility) in &mut wisps {
        let seed = 2.3 * f32::from(wisp.slot) + 0.7;
        if let Some((_, rim, plume)) = issue.filter(|(slot, _, _)| *slot == wisp.slot)
            && let Some(mut vapor) = materials.get_mut(&material.0)
        {
            vapor.extension = VaporSurface::born(&time, PLUMES[plume].lifetime, seed);
            wisp.born = Some(now);
            wisp.origin = rim;
            wisp.plume = plume;
            *visibility = Visibility::Inherited;
        }
        let Some(born) = wisp.born else { continue };
        let plume = &PLUMES[wisp.plume];
        let age = (now - born) / plume.lifetime;
        if age >= 1.0 {
            wisp.born = None;
            *visibility = Visibility::Hidden;
            continue;
        }
        let bend = plume.drift * age * (0.46 + 0.14 * (age * 3. + seed).sin());
        transform.translation =
            wisp.origin + Vec3::new(bend, 0.08 + plume.rise * age, 0.09 * age * seed.sin());
        transform.rotation = view * Quat::from_rotation_z(seed + age * 0.34);
        let width = plume.width.0 + plume.width.1 * age;
        transform.scale = Vec3::new(width, width * 1.14, 1.);
    }
}
