//! Pooled 3D world props for physical PvP loot bags and disputable world events (`ADR-0057`).

use bevy::prelude::*;
use tbg_world_protocol::{MAX_LOOT_BAGS, MAX_WORLD_EVENTS, WorldEventKind};

use super::{
    ClientStatus, GameFrame,
    world_dressing::{self, Dressing},
};
use crate::assets::{AssetId, spawn_asset};

pub(super) struct LawlessWorldPlugin;

impl Plugin for LawlessWorldPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, prepare).add_systems(
            Update,
            (show_loot_bags, show_world_events)
                .after(world_dressing::update)
                .after(super::publish),
        );
    }
}

#[derive(Resource)]
struct LawlessArt {
    satchel: Option<AssetId>,
    bag_ring: Handle<Mesh>,
    bag_wisp: Handle<Mesh>,
    yellow_ring: Handle<StandardMaterial>,
    red_ring: Handle<StandardMaterial>,
    red_wisp: Handle<StandardMaterial>,
    // World event procedural assets (cached once at startup, zero per-frame allocs).
    chest_body: Handle<Mesh>,
    chest_lid: Handle<Mesh>,
    crystal_main: Handle<Mesh>,
    crystal_side: Handle<Mesh>,
    beacon: Handle<Mesh>,
    event_ring: Handle<Mesh>,
    hardwood: Handle<StandardMaterial>,
    gold_bronze: Handle<StandardMaterial>,
    crystal_mat: Handle<StandardMaterial>,
    treasure_beacon: Handle<StandardMaterial>,
    vein_beacon: Handle<StandardMaterial>,
    yellow_event_ring: Handle<StandardMaterial>,
    red_event_ring: Handle<StandardMaterial>,
}

fn prepare(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let yellow_ring = materials.add(StandardMaterial {
        base_color: Color::srgb(0.95, 0.76, 0.24),
        emissive: LinearRgba::rgb(0.60, 0.44, 0.08),
        unlit: true,
        ..default()
    });
    let red_ring = materials.add(StandardMaterial {
        base_color: Color::srgb(0.96, 0.28, 0.24),
        emissive: LinearRgba::rgb(0.85, 0.14, 0.12),
        unlit: true,
        ..default()
    });
    let red_wisp = materials.add(StandardMaterial {
        base_color: Color::srgba(0.96, 0.24, 0.20, 0.28),
        emissive: LinearRgba::rgb(0.95, 0.15, 0.12),
        alpha_mode: AlphaMode::Blend,
        unlit: true,
        ..default()
    });
    let hardwood = materials.add(StandardMaterial {
        base_color: Color::srgb(0.32, 0.20, 0.11),
        perceptual_roughness: 0.78,
        ..default()
    });
    let gold_bronze = materials.add(StandardMaterial {
        base_color: Color::srgb(0.87, 0.69, 0.28),
        metallic: 0.75,
        perceptual_roughness: 0.30,
        emissive: LinearRgba::rgb(0.24, 0.17, 0.04),
        ..default()
    });
    let crystal_mat = materials.add(StandardMaterial {
        base_color: Color::srgb(0.24, 0.84, 0.74),
        emissive: LinearRgba::rgb(0.14, 0.56, 0.48),
        metallic: 0.25,
        perceptual_roughness: 0.18,
        ..default()
    });
    let treasure_beacon = materials.add(StandardMaterial {
        base_color: Color::srgba(0.98, 0.80, 0.28, 0.22),
        emissive: LinearRgba::rgb(1.1, 0.78, 0.18),
        alpha_mode: AlphaMode::Blend,
        unlit: true,
        ..default()
    });
    let vein_beacon = materials.add(StandardMaterial {
        base_color: Color::srgba(0.26, 0.88, 0.78, 0.20),
        emissive: LinearRgba::rgb(0.18, 0.85, 0.72),
        alpha_mode: AlphaMode::Blend,
        unlit: true,
        ..default()
    });

    commands.insert_resource(LawlessArt {
        satchel: AssetId::parse("bag_hunter_satchel"),
        bag_ring: meshes.add(Annulus::new(0.56, 0.66)),
        bag_wisp: meshes.add(Cylinder::new(0.10, 2.2)),
        yellow_ring: yellow_ring.clone(),
        red_ring: red_ring.clone(),
        red_wisp,
        chest_body: meshes.add(Cuboid::new(1.15, 0.62, 0.74)),
        chest_lid: meshes.add(Cuboid::new(1.22, 0.22, 0.78)),
        crystal_main: meshes.add(Cone::new(0.46, 1.85)),
        crystal_side: meshes.add(Cone::new(0.30, 1.25)),
        beacon: meshes.add(Cylinder::new(0.26, 22.0)),
        event_ring: meshes.add(Annulus::new(1.45, 1.65)),
        hardwood,
        gold_bronze,
        crystal_mat,
        treasure_beacon,
        vein_beacon,
        yellow_event_ring: yellow_ring,
        red_event_ring: red_ring,
    });
}

#[derive(Clone, Copy, PartialEq, Eq)]
struct BagMark {
    id: u64,
    x: i32,
    z: i32,
    risk: u8,
}

struct BagSlot {
    root: Entity,
    ring: Entity,
    wisp: Entity,
    mark: Option<BagMark>,
}

#[derive(Default)]
struct BagPool {
    slots: Vec<BagSlot>,
    shown: Vec<BagMark>,
    epoch: u64,
}

fn spawn_bag_slot(commands: &mut Commands, art: &LawlessArt) -> BagSlot {
    let root = commands
        .spawn((
            Name::new("Physical PvP loot bag"),
            Transform::default(),
            Visibility::Hidden,
        ))
        .id();
    if let Some(satchel) = &art.satchel {
        let bag = spawn_asset(
            commands,
            satchel.clone(),
            Transform::from_xyz(0., 0.275, 0.).with_scale(Vec3::splat(2.2)),
        );
        commands.entity(root).add_child(bag);
    } else {
        let fallback = commands
            .spawn((
                Mesh3d(art.chest_body.clone()),
                MeshMaterial3d(art.hardwood.clone()),
                Transform::from_xyz(0., 0.22, 0.).with_scale(Vec3::splat(0.48)),
            ))
            .id();
        commands.entity(root).add_child(fallback);
    }
    let ring = commands
        .spawn((
            Mesh3d(art.bag_ring.clone()),
            MeshMaterial3d(art.yellow_ring.clone()),
            Transform::from_xyz(0., 0.03, 0.)
                .with_rotation(Quat::from_rotation_x(-std::f32::consts::FRAC_PI_2)),
            bevy::light::NotShadowCaster,
        ))
        .id();
    let wisp = commands
        .spawn((
            Mesh3d(art.bag_wisp.clone()),
            MeshMaterial3d(art.red_wisp.clone()),
            Transform::from_xyz(0., 1.15, 0.),
            Visibility::Hidden,
            bevy::light::NotShadowCaster,
        ))
        .id();
    commands.entity(root).add_children(&[ring, wisp]);
    BagSlot {
        root,
        ring,
        wisp,
        mark: None,
    }
}

fn ground_transform(x_cm: i32, z_cm: i32, seed: u64, dressing: &Dressing) -> Option<Transform> {
    let at = Vec2::new(x_cm as f32, z_cm as f32) * 0.01;
    let h = dressing.height_at(at)?;
    let bearing = (seed % 79) as f32 * 0.079;
    Some(Transform::from_xyz(at.x, h + 0.01, at.y).with_rotation(Quat::from_rotation_y(bearing)))
}

fn show_loot_bags(
    mut commands: Commands,
    frame: Res<GameFrame>,
    dressing: Res<Dressing>,
    art: Res<LawlessArt>,
    mut pool: Local<BagPool>,
) {
    let active = frame.status == ClientStatus::Active && frame.region_id.is_some();
    let mut next = Vec::new();
    if active && let Some(view) = frame.loot_bags.as_deref() {
        next.extend(view.bags.iter().take(MAX_LOOT_BAGS).map(|b| BagMark {
            id: b.loot_id,
            x: b.x_cm,
            z: b.z_cm,
            risk: b.risk_tier,
        }));
    }
    if pool.epoch == frame.epoch && next == pool.shown {
        return;
    }
    let epoch_changed = pool.epoch != frame.epoch;
    pool.epoch = frame.epoch;
    for slot in &mut pool.slots {
        if let Some(mark) = slot.mark
            && (epoch_changed || !next.iter().any(|v| v.id == mark.id))
        {
            commands.entity(slot.root).insert(Visibility::Hidden);
            slot.mark = None;
        }
    }
    for &mark in &next {
        if pool.slots.iter().any(|s| s.mark == Some(mark)) {
            continue;
        }
        let Some(tf) = ground_transform(mark.x, mark.z, mark.id, &dressing) else {
            continue;
        };
        let idx = pool
            .slots
            .iter()
            .position(|s| s.mark.is_some_and(|m| m.id == mark.id))
            .or_else(|| pool.slots.iter().position(|s| s.mark.is_none()))
            .unwrap_or_else(|| {
                pool.slots.push(spawn_bag_slot(&mut commands, &art));
                pool.slots.len() - 1
            });
        let slot = &mut pool.slots[idx];
        let red = mark.risk >= 2;
        commands
            .entity(slot.root)
            .insert((tf, Visibility::Inherited));
        commands.entity(slot.ring).insert(MeshMaterial3d(if red {
            art.red_ring.clone()
        } else {
            art.yellow_ring.clone()
        }));
        commands.entity(slot.wisp).insert(if red {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        });
        slot.mark = Some(mark);
    }
    next.retain(|m| pool.slots.iter().any(|s| s.mark == Some(*m)));
    pool.shown = next;
}

#[derive(Clone, Copy, PartialEq, Eq)]
struct EventMark {
    id: u64,
    kind: WorldEventKind,
    x: i32,
    z: i32,
    risk: u8,
    state: u8,
}

struct EventSlot {
    root: Entity,
    treasure_group: Entity,
    vein_group: Entity,
    ring: Entity,
    beacon: Entity,
    mark: Option<EventMark>,
}

#[derive(Default)]
struct EventPool {
    slots: Vec<EventSlot>,
    shown: Vec<EventMark>,
    epoch: u64,
}

fn spawn_event_slot(commands: &mut Commands, art: &LawlessArt) -> EventSlot {
    let root = commands
        .spawn((
            Name::new("Disputable world event"),
            Transform::default(),
            Visibility::Hidden,
        ))
        .id();

    let treasure_group = commands
        .spawn((Transform::default(), Visibility::Inherited))
        .id();
    let body = commands
        .spawn((
            Mesh3d(art.chest_body.clone()),
            MeshMaterial3d(art.hardwood.clone()),
            Transform::from_xyz(0., 0.31, 0.),
        ))
        .id();
    let lid = commands
        .spawn((
            Mesh3d(art.chest_lid.clone()),
            MeshMaterial3d(art.gold_bronze.clone()),
            Transform::from_xyz(0., 0.72, 0.),
        ))
        .id();
    commands.entity(treasure_group).add_children(&[body, lid]);

    let vein_group = commands
        .spawn((Transform::default(), Visibility::Hidden))
        .id();
    let c0 = commands
        .spawn((
            Mesh3d(art.crystal_main.clone()),
            MeshMaterial3d(art.crystal_mat.clone()),
            Transform::from_xyz(0., 0.92, 0.),
        ))
        .id();
    let c1 = commands
        .spawn((
            Mesh3d(art.crystal_side.clone()),
            MeshMaterial3d(art.crystal_mat.clone()),
            Transform::from_xyz(0.45, 0.56, 0.28).with_rotation(Quat::from_rotation_z(-0.28)),
        ))
        .id();
    let c2 = commands
        .spawn((
            Mesh3d(art.crystal_side.clone()),
            MeshMaterial3d(art.crystal_mat.clone()),
            Transform::from_xyz(-0.42, 0.52, -0.25).with_rotation(Quat::from_rotation_z(0.32)),
        ))
        .id();
    commands.entity(vein_group).add_children(&[c0, c1, c2]);

    let ring = commands
        .spawn((
            Mesh3d(art.event_ring.clone()),
            MeshMaterial3d(art.yellow_event_ring.clone()),
            Transform::from_xyz(0., 0.04, 0.)
                .with_rotation(Quat::from_rotation_x(-std::f32::consts::FRAC_PI_2)),
            bevy::light::NotShadowCaster,
        ))
        .id();
    let beacon = commands
        .spawn((
            Mesh3d(art.beacon.clone()),
            MeshMaterial3d(art.treasure_beacon.clone()),
            Transform::from_xyz(0., 11.0, 0.),
            bevy::light::NotShadowCaster,
        ))
        .id();

    commands
        .entity(root)
        .add_children(&[treasure_group, vein_group, ring, beacon]);
    EventSlot {
        root,
        treasure_group,
        vein_group,
        ring,
        beacon,
        mark: None,
    }
}

fn show_world_events(
    mut commands: Commands,
    frame: Res<GameFrame>,
    dressing: Res<Dressing>,
    art: Res<LawlessArt>,
    mut pool: Local<EventPool>,
) {
    let mut next = Vec::new();
    if frame.status == ClientStatus::Active
        && let Some(rid) = frame.region_id
        && let Some(view) = frame.world_events.as_deref()
    {
        let local_rid = rid.get() as u16;
        next.extend(
            view.events
                .iter()
                .filter(|e| e.region_id == local_rid && matches!(e.state, 1 | 2))
                .take(MAX_WORLD_EVENTS)
                .map(|e| EventMark {
                    id: e.occurrence_id,
                    kind: e.kind,
                    x: e.x_cm,
                    z: e.z_cm,
                    risk: e.risk_tier,
                    state: e.state,
                }),
        );
    }
    if pool.epoch == frame.epoch && next == pool.shown {
        return;
    }
    let epoch_changed = pool.epoch != frame.epoch;
    pool.epoch = frame.epoch;
    for slot in &mut pool.slots {
        if let Some(mark) = slot.mark
            && (epoch_changed || !next.iter().any(|v| v.id == mark.id))
        {
            commands.entity(slot.root).insert(Visibility::Hidden);
            slot.mark = None;
        }
    }
    for &mark in &next {
        if pool.slots.iter().any(|s| s.mark == Some(mark)) {
            continue;
        }
        let Some(tf) = ground_transform(mark.x, mark.z, mark.id, &dressing) else {
            continue;
        };
        let idx = pool
            .slots
            .iter()
            .position(|s| s.mark.is_some_and(|m| m.id == mark.id))
            .or_else(|| pool.slots.iter().position(|s| s.mark.is_none()))
            .unwrap_or_else(|| {
                pool.slots.push(spawn_event_slot(&mut commands, &art));
                pool.slots.len() - 1
            });
        let slot = &mut pool.slots[idx];
        let is_vein = mark.kind == WorldEventKind::AncestralVein;
        commands
            .entity(slot.root)
            .insert((tf, Visibility::Inherited));
        commands.entity(slot.treasure_group).insert(if is_vein {
            Visibility::Hidden
        } else {
            Visibility::Inherited
        });
        commands.entity(slot.vein_group).insert(if is_vein {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        });
        commands
            .entity(slot.ring)
            .insert(MeshMaterial3d(if mark.risk >= 2 {
                art.red_event_ring.clone()
            } else {
                art.yellow_event_ring.clone()
            }));
        commands
            .entity(slot.beacon)
            .insert(MeshMaterial3d(if is_vein {
                art.vein_beacon.clone()
            } else {
                art.treasure_beacon.clone()
            }));
        slot.mark = Some(mark);
    }
    next.retain(|m| pool.slots.iter().any(|s| s.mark == Some(*m)));
    pool.shown = next;
}
