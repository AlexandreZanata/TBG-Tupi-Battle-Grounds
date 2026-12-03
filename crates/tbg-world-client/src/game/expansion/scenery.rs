//! Apply reversible event colors and place the Explorer Outpost market placeholders.

use bevy::{pbr::DistanceFog, prelude::*};
use serde::Deserialize;
use tbg_world_core::RegionId;
use tbg_world_protocol::ExpansionPanel;

use super::{Session, data, seasons};
use crate::{
    assets::{AssetCatalog, AssetId, play_animation, spawn_asset},
    game::{GameCatalog, GameFrame, scene::WorldCamera},
};

#[derive(Component)]
pub(in crate::game) struct MarketProp;

#[derive(Deserialize)]
struct ShopList {
    shops: Vec<Shop>,
}
#[derive(Deserialize)]
struct Shop {
    id: String,
    region_id: String,
    x_cm: i32,
    z_cm: i32,
}

pub(in crate::game) fn locations(
    mut commands: Commands,
    frame: Res<GameFrame>,
    catalog: Res<GameCatalog>,
    mut visible: Local<Option<RegionId>>,
    previous: Query<Entity, With<MarketProp>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    if *visible == frame.region_id {
        return;
    }
    *visible = frame.region_id;
    for prop in &previous {
        commands.entity(prop).despawn();
    }
    let Some(region) = frame
        .region_id
        .and_then(|region| catalog.0.region_by_id(region))
    else {
        return;
    };
    if region.key() != "capital" {
        return;
    }
    let Ok(list) = serde_json::from_str::<ShopList>(include_str!(
        "../../../../../content/backend/shops/frontier_trader.json"
    )) else {
        return;
    };
    #[derive(Deserialize)]
    struct Stations {
        stations: Vec<Shop>,
    }
    let stations = serde_json::from_str::<Stations>(include_str!(
        "../../../../../content/backend/crafting_recipes/recipes.json"
    ))
    .ok();
    let wood = materials.add(Color::srgb(0.27, 0.16, 0.08));
    let canopy = materials.add(Color::srgb(0.58, 0.20, 0.11));
    let counter = meshes.add(Cuboid::new(1.68, 0.68, 0.64));
    let cover = meshes.add(Cuboid::new(2.05, 0.15, 1.24));
    let post = meshes.add(Cuboid::new(0.10, 1.90, 0.10));
    if let Some(stations) = stations {
        for station in stations
            .stations
            .iter()
            .filter(|s| s.region_id == region.key() && s.id == "outpost_market_workbench")
        {
            commands.spawn((
                MarketProp,
                Name::new("Market Workbench placeholder"),
                Mesh3d(counter.clone()),
                MeshMaterial3d(wood.clone()),
                Transform::from_xyz(station.x_cm as f32 * 0.01, 0.34, station.z_cm as f32 * 0.01),
            ));
        }
    }
    for (index, shop) in list
        .shops
        .iter()
        .filter(|shop| shop.region_id == region.key())
        .enumerate()
    {
        let location = Vec3::new(shop.x_cm as f32 * 0.01, 0.0, shop.z_cm as f32 * 0.01);
        let avatar = ["farmer_storekeeper", "farmer_grower", "farmer_carter"][index % 3];
        if let Some(asset) = AssetId::parse(avatar) {
            let worker = spawn_asset(&mut commands, asset, Transform::from_translation(location));
            commands.entity(worker).insert((
                MarketProp,
                Name::new(format!("Market placeholder {}", shop.id)),
            ));
            play_animation(&mut commands, worker, "idle");
        }
        let stall = commands
            .spawn((
                MarketProp,
                Name::new(format!("Market stall {}", shop.id)),
                Transform::from_translation(location + Vec3::Z * 0.70),
                Visibility::default(),
            ))
            .id();
        for (mesh, material, at) in [
            (&counter, &wood, Vec3::new(0.0, 0.34, 0.0)),
            (&cover, &canopy, Vec3::new(0.0, 1.95, -0.14)),
            (&post, &wood, Vec3::new(-0.91, 0.96, 0.24)),
            (&post, &wood, Vec3::new(0.91, 0.96, 0.24)),
        ] {
            commands.spawn((
                Mesh3d(mesh.clone()),
                MeshMaterial3d(material.clone()),
                Transform::from_translation(at),
                ChildOf(stall),
            ));
        }
    }
}

#[derive(Default)]
pub(in crate::game) struct SceneColors {
    baseline: Option<(Color, Color, Color, Color, Color)>,
    current: Option<[u8; 3]>,
}

pub(in crate::game) fn ambience(
    session: Res<Session>,
    mut state: Local<SceneColors>,
    mut ambient: Option<ResMut<GlobalAmbientLight>>,
    mut clear: Option<ResMut<ClearColor>>,
    mut fogs: Query<&mut DistanceFog, With<WorldCamera>>,
    mut suns: Query<&mut DirectionalLight>,
) {
    let profile = seasons(&session).active.and_then(|event| event.lighting);
    if state.current == profile {
        return;
    }
    let (Some(ambient), Some(clear), Ok(mut fog), Ok(mut sun)) = (
        ambient.as_mut(),
        clear.as_mut(),
        fogs.single_mut(),
        suns.single_mut(),
    ) else {
        return;
    };
    let (global, sky, haze, glow, day) = *state.baseline.get_or_insert((
        ambient.color,
        clear.0,
        fog.color,
        fog.directional_light_color,
        sun.color,
    ));
    match profile {
        Some([r, g, b]) => {
            let tint = Color::srgb_u8(r, g, b);
            ambient.color = global.mix(&tint, 0.55);
            clear.0 = sky.mix(&tint, 0.48);
            fog.color = haze.mix(&tint, 0.65);
            fog.directional_light_color = glow.mix(&tint, 0.40);
            sun.color = day.mix(&tint, 0.55);
        }
        None => {
            ambient.color = global;
            clear.0 = sky;
            fog.color = haze;
            fog.directional_light_color = glow;
            sun.color = day;
        }
    }
    state.current = profile;
}

pub(in crate::game) fn boss_telegraph(
    session: Res<Session>,
    frame: Res<GameFrame>,
    mut gizmos: Gizmos,
) {
    let status = data(&session, ExpansionPanel::Boss);
    let boss = &status["boss"];
    let telegraph = &boss["telegraph"];
    let Some(radius) = telegraph["radius_cm"].as_f64().map(|r| r as f32 * 0.01) else {
        return;
    };
    let at = &telegraph["at"];
    let (Some(x), Some(z)) = (at["x_cm"].as_f64(), at["z_cm"].as_f64()) else {
        return;
    };
    let expires = telegraph["windup_ends_tick"].as_u64().unwrap_or(0);
    if frame.server_tick.is_some_and(|tick| tick >= expires) {
        return;
    }
    gizmos.circle(
        Isometry3d::new(
            Vec3::new(x as f32 * 0.01, 0.08, z as f32 * 0.01),
            Quat::from_rotation_x(-std::f32::consts::FRAC_PI_2),
        ),
        radius,
        Color::srgb(1.0, 0.24, 0.06),
    );
}

#[derive(Component)]
pub(in crate::game) struct SeasonalProp;

pub(in crate::game) fn decorations(
    mut commands: Commands,
    session: Res<Session>,
    catalog: Res<GameCatalog>,
    assets: Res<AssetCatalog>,
    frame: Res<GameFrame>,
    mut current: Local<Option<(u64, String, i64)>>,
    previous: Query<Entity, With<SeasonalProp>>,
) {
    let Some(registry) = assets.registry() else {
        return;
    };
    let view = seasons(&session);
    let key = view
        .active
        .as_ref()
        .map(|event| (frame.epoch, event.id.clone(), event.occurrence));
    if *current == key {
        return;
    }
    *current = key;
    for entity in &previous {
        commands.entity(entity).despawn();
    }
    let (Some(event), Some(region)) = (
        view.active,
        frame.region_id.and_then(|id| catalog.0.region_by_id(id)),
    ) else {
        return;
    };
    let base = if region.key() == "capital" {
        Vec3::new(12., 0., 18.)
    } else {
        Vec3::new(4., 0., 7.)
    };
    for (index, id) in event.decorations.iter().enumerate() {
        let Some(asset) = AssetId::parse(id).filter(|asset| registry.get(asset).is_some()) else {
            continue;
        };
        let shift = Vec3::new(index as f32 * 1.8, 0., 0.);
        let prop = spawn_asset(
            &mut commands,
            asset,
            Transform::from_translation(base + shift),
        );
        commands.entity(prop).insert(SeasonalProp);
    }
}
