//! Display the server's nearby ground items using recycled satchels and shared rarity markers.

use super::{
    ClientStatus, GameFrame,
    world_dressing::{self, Dressing},
};
use crate::assets::{AssetId, spawn_asset};
use bevy::prelude::*;
use tbg_world_protocol::MAX_VISIBLE_DROPS;

pub(super) struct GroundItemsPlugin;

impl Plugin for GroundItemsPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, prepare).add_systems(
            Update,
            show.after(world_dressing::update).after(super::publish),
        );
    }
}

#[derive(Resource)]
struct GroundArt {
    satchel: AssetId,
    rim: Handle<Mesh>,
    colours: [Handle<StandardMaterial>; 4],
}

fn prepare(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let Some(satchel) = AssetId::parse("bag_hunter_satchel") else {
        return;
    };
    let colours = [
        (0.74, 0.65, 0.43),
        (0.35, 0.76, 0.51),
        (0.26, 0.71, 0.91),
        (0.87, 0.51, 0.91),
    ]
    .map(|(r, g, b)| {
        materials.add(StandardMaterial {
            base_color: Color::srgb(r, g, b),
            emissive: LinearRgba::rgb(r * 0.22, g * 0.22, b * 0.22),
            unlit: true,
            ..default()
        })
    });
    commands.insert_resource(GroundArt {
        satchel,
        rim: meshes.add(Annulus::new(0.42, 0.458)),
        colours,
    });
}

#[derive(Clone, Copy, PartialEq, Eq)]
struct Mark {
    id: u64,
    x: i32,
    z: i32,
    rarity: u8,
}

struct Slot {
    root: Entity,
    rim: Entity,
    mark: Option<Mark>,
}

#[derive(Default)]
struct PilePool {
    slots: Vec<Slot>,
    shown: Vec<Mark>,
    epoch: u64,
}

fn spawn_slot(commands: &mut Commands, art: &GroundArt) -> Slot {
    let root = commands
        .spawn((
            Name::new("Ground satchel"),
            Transform::default(),
            Visibility::Hidden,
        ))
        .id();
    // The source pivot is a hip attachment, 12.47 cm above the model's lowest point.
    let bag = spawn_asset(
        commands,
        art.satchel.clone(),
        Transform::from_xyz(0., 0.2245, 0.).with_scale(Vec3::splat(1.8)),
    );
    let rim = commands
        .spawn((
            Mesh3d(art.rim.clone()),
            MeshMaterial3d(art.colours[0].clone()),
            Transform::from_xyz(0., 0.023, 0.)
                .with_rotation(Quat::from_rotation_x(-std::f32::consts::FRAC_PI_2)),
            bevy::light::NotShadowCaster,
        ))
        .id();
    commands.entity(root).add_children(&[bag, rim]);
    Slot {
        root,
        rim,
        mark: None,
    }
}

fn align(mark: Mark, dressing: &Dressing) -> Option<Transform> {
    let at = Vec2::new(mark.x as f32, mark.z as f32) * 0.01;
    let h = dressing.height_at(at)?;
    let span = 0.36;
    let dx = dressing.height_at(at + Vec2::X * span)? - dressing.height_at(at - Vec2::X * span)?;
    let dz = dressing.height_at(at + Vec2::Y * span)? - dressing.height_at(at - Vec2::Y * span)?;
    let normal = Vec3::new(-dx, 2. * span, -dz).normalize();
    let bearing = (mark.id % 79) as f32 * 0.079 + 0.2;
    Some(
        Transform::from_xyz(at.x, h + 0.003, at.y).with_rotation(
            Quat::from_rotation_arc(Vec3::Y, normal) * Quat::from_rotation_y(bearing),
        ),
    )
}

fn show(
    mut commands: Commands,
    frame: Res<GameFrame>,
    dressing: Res<Dressing>,
    art: Res<GroundArt>,
    mut pool: Local<PilePool>,
) {
    let active = frame.status == ClientStatus::Active && frame.region_id.is_some();
    let rows = frame
        .drops
        .iter()
        .take(if active { MAX_VISIBLE_DROPS } else { 0 })
        .map(|drop| Mark {
            id: drop.id,
            x: drop.x_cm,
            z: drop.z_cm,
            rarity: drop.rarity.min(3),
        });
    if pool.epoch == frame.epoch && rows.clone().eq(pool.shown.iter().copied()) {
        return;
    }
    let epoch_changed = pool.epoch != frame.epoch;
    pool.epoch = frame.epoch;
    let mut next = std::mem::take(&mut pool.shown);
    next.clear();
    next.extend(rows);
    for slot in &mut pool.slots {
        if let Some(mark) = slot.mark
            && (epoch_changed || !next.iter().any(|visible| visible.id == mark.id))
        {
            commands.entity(slot.root).insert(Visibility::Hidden);
            slot.mark = None;
        }
    }
    for &mark in &next {
        if pool.slots.iter().any(|slot| slot.mark == Some(mark)) {
            continue;
        }
        let Some(transform) = align(mark, &dressing) else {
            continue;
        };
        let slot_index = pool
            .slots
            .iter()
            .position(|s| s.mark.is_some_and(|v| v.id == mark.id))
            .or_else(|| pool.slots.iter().position(|s| s.mark.is_none()))
            .unwrap_or_else(|| {
                pool.slots.push(spawn_slot(&mut commands, &art));
                pool.slots.len() - 1
            });
        let slot = &mut pool.slots[slot_index];
        commands
            .entity(slot.root)
            .insert((transform, Visibility::Inherited));
        commands.entity(slot.rim).insert(MeshMaterial3d(
            art.colours[usize::from(mark.rarity)].clone(),
        ));
        slot.mark = Some(mark);
    }
    // During a region transfer the layout may arrive one frame later. Leave missing rows dirty.
    next.retain(|mark| pool.slots.iter().any(|slot| slot.mark == Some(*mark)));
    pool.shown = next;
}
