//! Strongholds gallery review: all 5 kinds (Classic, Treasury, Redoubt, Ballista, Banner),
//! both seats (A & B), lane visibility at z = +/-0.8, and T0/T1/T2 growth transitions.

use super::{figures::spawn_one, settings::Gallery};
use crate::{
    arena::strongholds::{
        addon_mesh, GrowthTransition, MuzzleSocket, StrongholdBranch, StrongholdKind,
        StrongholdLook, StrongholdPiece, StrongholdRoot, TierAddon, TurretPivot, STRONGHOLD_KINDS,
    },
    art::FigureLibrary,
};
use bevy::prelude::*;
use tbg_core::{Seat, UnitKind};

#[derive(Component)]
#[allow(dead_code)]
pub struct StrongholdGalleryItem {
    pub kind: StrongholdKind,
    pub seat: Seat,
    pub current_tier: u8,
    pub current_branch: StrongholdBranch,
}

#[derive(Resource)]
pub struct StrongholdCycleState {
    pub timer: f32,
    pub step: usize,
}

impl Default for StrongholdCycleState {
    fn default() -> Self {
        Self {
            timer: 0.0,
            step: 0,
        }
    }
}

pub fn spawn(
    commands: &mut Commands,
    lib: &FigureLibrary,
    options: &Gallery,
    meshes: &mut Assets<Mesh>,
    mut mats: ResMut<Assets<StandardMaterial>>,
    _window: &Window,
) {
    let material = if options.silhouette {
        mats.add(StandardMaterial {
            base_color: Color::BLACK,
            unlit: true,
            ..default()
        })
    } else {
        lib.material.clone()
    };

    commands.insert_resource(StrongholdCycleState::default());

    let kinds = STRONGHOLD_KINDS;
    let base_x = 2.0f32;
    let step_x = 3.0f32;

    for (k_idx, &kind) in kinds.iter().enumerate() {
        let x = base_x + k_idx as f32 * step_x;

        for &seat in &[Seat::A, Seat::B] {
            let own = seat == Seat::A;
            let z = if own { -1.8 } else { 1.8 };
            let pos = Vec3::new(x, 0.0, z);

            let look = StrongholdLook {
                kind,
                tier: options.tier,
                branch: if options.branch == 1 {
                    StrongholdBranch::Arms
                } else {
                    StrongholdBranch::Walls
                },
            };

            let (pieces, sockets) = match kind {
                StrongholdKind::Classic => crate::arena::strongholds::classic::pieces(own),
                StrongholdKind::Treasury => crate::arena::strongholds::treasury::pieces(own),
                StrongholdKind::Redoubt => crate::arena::strongholds::redoubt::pieces(own),
                StrongholdKind::Ballista => crate::arena::strongholds::ballista::pieces(own),
                StrongholdKind::Banner => crate::arena::strongholds::banner::pieces(own),
            };

            let root = commands
                .spawn((
                    Transform::from_translation(pos),
                    Visibility::Inherited,
                    StrongholdRoot { seat },
                    StrongholdGalleryItem {
                        kind,
                        seat,
                        current_tier: look.tier,
                        current_branch: look.branch,
                    },
                    look,
                ))
                .id();

            for (m, hide_below) in pieces {
                let p = commands
                    .spawn((
                        Mesh3d(meshes.add(m)),
                        MeshMaterial3d(material.clone()),
                        Transform::IDENTITY,
                        StrongholdPiece {
                            own,
                            hide_below,
                            original_y: 0.0,
                        },
                    ))
                    .id();
                commands.entity(root).add_child(p);
            }

            if let Some(add_mesh) = addon_mesh(look.kind, look.tier, look.branch) {
                let addon_e = commands
                    .spawn((
                        Mesh3d(meshes.add(add_mesh)),
                        MeshMaterial3d(material.clone()),
                        Transform::IDENTITY,
                        TierAddon {
                            min_tier: look.tier,
                            branch: look.branch,
                        },
                    ))
                    .id();
                commands.entity(root).add_child(addon_e);
            }

            let turret = TurretPivot::new(seat);
            let base_yaw = turret.current_yaw;
            let turret_e = commands
                .spawn((
                    Transform::from_translation(sockets.turret_pivot)
                        .with_rotation(Quat::from_rotation_y(base_yaw)),
                    turret,
                ))
                .id();

            let muzzle_e = commands
                .spawn((
                    Transform::from_translation(sockets.muzzle - sockets.turret_pivot),
                    MuzzleSocket,
                ))
                .id();
            commands.entity(turret_e).add_child(muzzle_e);
            commands.entity(root).add_child(turret_e);

            // Lane visibility check: units at z = +/-0.8 relative to the tower center
            if !options.silhouette {
                let unit_z_top = z - 0.8;
                let unit_z_bot = z + 0.8;
                let (archer, mut anim_a) = spawn_one(
                    commands,
                    lib,
                    UnitKind::Archer,
                    (0, 0),
                    Vec3::new(x + 1.1, 0.0, unit_z_top),
                    &material,
                );
                anim_a.play(crate::art::anim::Clip::Idle);
                commands.entity(archer).insert(anim_a);

                let (shield, mut anim_s) = spawn_one(
                    commands,
                    lib,
                    UnitKind::Shieldbearer,
                    (0, 0),
                    Vec3::new(x + 1.1, 0.0, unit_z_bot),
                    &material,
                );
                anim_s.play(crate::art::anim::Clip::Idle);
                commands.entity(shield).insert(anim_s);
            }
        }
    }
}

/// Cycles tier/branch progression on timer or 'T' key and plays growth transition.
#[allow(clippy::too_many_arguments)]
pub fn update(
    time: Res<Time>,
    keys: Res<ButtonInput<KeyCode>>,
    mut cycle: Option<ResMut<StrongholdCycleState>>,
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    lib: Res<FigureLibrary>,
    items: Query<(Entity, &StrongholdGalleryItem)>,
    addons: Query<Entity, With<TierAddon>>,
) {
    let Some(ref mut state) = cycle else {
        return;
    };

    let dt = time.delta_secs();
    state.timer += dt;

    let manual_advance = keys.just_pressed(KeyCode::KeyT) || keys.just_pressed(KeyCode::Space);
    let auto_advance = state.timer >= 2.5;

    if manual_advance || auto_advance {
        state.timer = 0.0;
        state.step = (state.step + 1) % 5;

        let (tier, branch) = match state.step {
            0 => (0, StrongholdBranch::Walls),
            1 => (1, StrongholdBranch::Walls),
            2 => (1, StrongholdBranch::Arms),
            3 => (2, StrongholdBranch::Walls),
            _ => (2, StrongholdBranch::Arms),
        };

        // Remove existing tier add-ons
        for addon_entity in &addons {
            commands.entity(addon_entity).despawn();
        }

        // Spawn new add-ons with growth transition
        for (root, item) in &items {
            if let Some(m) = addon_mesh(item.kind, tier, branch) {
                let addon_e = commands
                    .spawn((
                        Mesh3d(meshes.add(m)),
                        MeshMaterial3d(lib.material.clone()),
                        Transform::from_scale(Vec3::splat(0.01)),
                        TierAddon {
                            min_tier: tier,
                            branch,
                        },
                        GrowthTransition {
                            elapsed: 0.0,
                            duration: 0.50,
                            target_scale: Vec3::ONE,
                        },
                    ))
                    .id();
                commands.entity(root).add_child(addon_e);
            }
        }
    }
}
