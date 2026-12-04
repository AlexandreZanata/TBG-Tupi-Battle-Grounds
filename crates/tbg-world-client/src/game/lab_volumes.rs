//! Pose Lab clearance overlay (rider rest diagnosis): each subject's measured body capsules, its
//! held weapon's, the mount torso capsule, the saddle horn, the support hand's goal and the left
//! elbow's saddle pole, drawn through the model so a limb inside the trunk stays visible.

use bevy::prelude::*;

use super::ik::{
    RiderIkState, SADDLE_ELBOW_POLE,
    volumes::{self, Capsule, Part},
};
use crate::assets::{AimBones, AssetInstance, ResolvedSockets};

const TRUNK: Color = Color::srgb(1.0, 0.35, 0.3);
const ARM: Color = Color::srgb(0.3, 0.9, 1.0);
const LEG: Color = Color::srgb(0.45, 0.95, 0.4);
const WEAPON: Color = Color::srgb(1.0, 0.6, 0.15);
const MOUNT: Color = Color::srgb(0.85, 0.75, 0.55);
const GOAL: Color = Color::srgb(1.0, 0.3, 0.95);

#[derive(Default, Reflect, GizmoConfigGroup)]
struct VolumeGizmos;

pub(crate) fn install(app: &mut App) {
    app.init_gizmo_group::<VolumeGizmos>()
        .add_systems(Startup, setup)
        .add_systems(
            PostUpdate,
            draw.after(bevy::transform::TransformSystems::Propagate),
        );
}

fn setup(mut store: ResMut<GizmoConfigStore>) {
    store.config_mut::<VolumeGizmos>().0.depth_bias = -1.0;
}

fn capsule(gizmos: &mut Gizmos<VolumeGizmos>, c: &Capsule, color: Color) {
    let axis = c.b - c.a;
    let rotation = Quat::from_rotation_arc(Vec3::Y, axis.normalize_or(Vec3::Y));
    gizmos
        .primitive_3d(
            &Capsule3d::new(c.r, axis.length()),
            Isometry3d::new((c.a + c.b) * 0.5, rotation),
            color,
        )
        .resolution(10);
}

fn draw(
    mut gizmos: Gizmos<VolumeGizmos>,
    riders: Query<(&AimBones, &RiderIkState, Option<&AssetInstance>)>,
    instances: Query<&AssetInstance>,
    sockets: Query<&ResolvedSockets>,
    globals: Query<&GlobalTransform>,
) {
    for (bones, ik, body) in &riders {
        let world = |bone: volumes::Bone| globals.get(bone.entity(bones)).ok().copied();
        let body_id = body.map_or("human_base", |b| b.id.as_str());
        for part in volumes::VOLUMES.body(body_id) {
            let color = match part.part {
                Part::Trunk => TRUNK,
                Part::Arm => ARM,
                Part::Leg => LEG,
            };
            if let Some(placed) = volumes::place_body(part, world) {
                capsule(&mut gizmos, &placed, color);
            }
        }
        if let Some(weapon) = ik.weapon_entity
            && let (Ok(asset), Ok(at)) = (instances.get(weapon), globals.get(weapon))
        {
            for part in volumes::VOLUMES.weapon(asset.id.as_str()) {
                capsule(&mut gizmos, &volumes::place_weapon(part, at), WEAPON);
            }
        }
        if let Some((saddle, profile)) = ik.saddle_entity.zip(ik.profile)
            && let Ok(frame) = globals.get(saddle)
        {
            let torso = Capsule {
                a: frame.transform_point(profile.torso_capsule_a),
                b: frame.transform_point(profile.torso_capsule_b),
                r: profile.torso_capsule_radius * frame.scale().x.abs().max(0.1),
            };
            capsule(&mut gizmos, &torso, MOUNT);
            if let Some(horn) = sockets
                .get(saddle)
                .ok()
                .and_then(|s| s.entities.get("saddle_horn"))
                .and_then(|e| globals.get(*e).ok())
            {
                gizmos.axes(*horn, 0.1);
            }
        }
        if let Some(goal) = ik.debug_grip_l {
            gizmos.sphere(Isometry3d::from_translation(goal), 0.02, GOAL);
        }
        if let (Ok(chest), Ok(elbow)) = (globals.get(bones.spine_03), globals.get(bones.forearm_l))
        {
            let bend = (chest.rotation() * SADDLE_ELBOW_POLE).normalize_or_zero();
            gizmos.arrow(elbow.translation(), elbow.translation() + bend * 0.2, GOAL);
        }
    }
}
