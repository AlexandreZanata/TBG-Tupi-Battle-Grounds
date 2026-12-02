//! Eye placement from the resolved head joint and gently damped camera transitions.

use super::{Look, scene::WorldCamera};
use crate::{
    assets::{AimBones, AssetInstance},
    game::{
        GameFrame,
        avatar::{AvatarState, AvatarTarget, CameraOverride, follow_transform},
        mount_profile::MountProfile,
        riders::Equipped,
        scene::Pooled,
        settings::SettingsState,
        sync::{ACTION_DISMOUNTING, ACTION_MOUNTING},
    },
};
use bevy::{prelude::*, window::PrimaryWindow};

#[derive(Default)]
pub(super) struct Follow {
    focus: Option<Vec3>,
    eye: Option<Vec3>,
    blend: f32,
    epoch: Option<u64>,
}
fn vertical_fov(horizontal_deg: f32, aspect: f32) -> f32 {
    2. * ((horizontal_deg.to_radians() * 0.5).tan() / aspect.max(0.1)).atan()
}
#[allow(clippy::too_many_arguments)]
pub(super) fn place(
    time: Res<Time>,
    frame: Res<GameFrame>,
    settings: Res<SettingsState>,
    window: Single<&Window, With<PrimaryWindow>>,
    mut look: ResMut<Look>,
    custom: Option<Res<CameraOverride>>,
    local: Query<
        (
            Entity,
            &AvatarTarget,
            &AvatarState,
            &AssetInstance,
            Option<&Equipped>,
        ),
        Without<Pooled>,
    >,
    rigs: Query<&AimBones>,
    globals: Query<&GlobalTransform>,
    camera: Single<(&mut Transform, &mut Projection), With<WorldCamera>>,
    mut follow: Local<Follow>,
) {
    let (mut camera, mut projection) = camera.into_inner();
    if let Some(override_tf) = custom.and_then(|o| o.0) {
        *camera = override_tf;
        return;
    }
    let Some((id, actor, state, model, equipment)) = local.iter().find(|(_, a, _, _, _)| a.local)
    else {
        return;
    };
    let tune = settings.camera;
    let dt = time.delta_secs().min(0.1);
    let snap = follow.epoch != Some(frame.epoch)
        || state.discontinuity
        || follow.focus.is_none_or(|p| p.distance(state.shown) > 6.);
    follow.epoch = Some(frame.epoch);
    let root = state.shown;
    let first = look.first;
    let third_focus = if snap {
        root
    } else {
        follow
            .focus
            .unwrap_or(root)
            .lerp(root, 1. - (-dt / 0.065).exp())
    };
    follow.focus = Some(third_focus);
    let third = follow_transform(third_focus);
    let human = if actor.on_foot {
        Some(id)
    } else {
        equipment.and_then(|e| e.rider_human)
    };
    look.human = human;
    let rig = human.and_then(|h| rigs.get(h).ok());
    let head = rig
        .and_then(|b| globals.get(b.head).ok())
        .map(GlobalTransform::translation);
    let forward = Quat::from_rotation_y(state.yaw) * Vec3::Z;
    let nominal = if actor.ridden {
        MountProfile::for_asset_id(model.id.as_str()).base_seat_m * state.scale + 0.77
    } else {
        1.57
    };
    let origin = root + Vec3::Y * nominal;
    let climbing = matches!(actor.action, ACTION_MOUNTING | ACTION_DISMOUNTING);
    let mut eye = head
        .filter(|p| p.distance(origin) < 2.8)
        .map_or(origin, |p| {
            let socket = p + Vec3::Y * 0.105;
            if climbing {
                return socket;
            }
            let horizontal = (socket - origin).xz().clamp_length_max(0.40);
            Vec3::new(root.x + horizontal.x, socket.y, root.z + horizontal.y)
        })
        + forward * 0.085;
    if !climbing {
        let previous = follow.eye.unwrap_or(eye);
        if !snap {
            let relaxation = 0.02 + tune.stabilization * 0.12;
            let stabilized = previous.y + (eye.y - previous.y) * (1. - (-dt / relaxation).exp());
            eye.y = stabilized + (eye.y - stabilized) * tune.secondary_motion;
        }
    }
    follow.eye = Some(eye);
    look.eye = eye;
    let goal = if first { 1. } else { 0. };
    let step = dt / (tune.transition_ms / 1000.).max(0.001);
    follow.blend = if snap || tune.transition_ms <= 0.1 {
        goal
    } else {
        follow.blend + (goal - follow.blend).clamp(-step, step)
    };
    let t = follow.blend * follow.blend * (3. - 2. * follow.blend);
    // Move over the saddle on the way in. At a climb, the head follows the authored side-step.
    let lift = if actor.ridden { 1.4 } else { 0.45 };
    let at = third.translation.lerp(eye, t) + Vec3::Y * (std::f32::consts::PI * t).sin() * lift;
    *camera =
        Transform::from_translation(at).with_rotation(third.rotation.slerp(look.rotation(), t));
    let first_fov = vertical_fov(
        tune.horizontal_fov_deg,
        window.width() / window.height().max(1.),
    );
    let desired = 45f32.to_radians() + (first_fov - 45f32.to_radians()) * t;
    let near = 0.1 - 0.065 * t;
    if matches!(&*projection, Projection::Perspective(p) if p.fov != desired || p.near != near)
        && let Projection::Perspective(p) = &mut *projection
    {
        p.fov = desired;
        p.near = near;
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn horizontal_field_survives_ultrawide_and_windowed_resize() {
        for a in [4. / 3., 16. / 9., 21. / 9.] {
            let v = vertical_fov(85., a);
            let restored = 2. * ((v * 0.5).tan() * a).atan();
            assert!((restored.to_degrees() - 85.).abs() < 0.001);
        }
    }
}

pub(super) fn canopies(
    time: Res<Time>,
    look: Res<Look>,
    camera: Single<&Transform, With<WorldCamera>>,
    avatars: Query<(&AvatarTarget, &AvatarState), Without<Pooled>>,
    mut foliage: crate::scenery::canopy::Canopies,
) {
    if let Some((actor, state)) = avatars.iter().find(|(a, _)| a.local) {
        let target = state.shown + Vec3::Y * if actor.ridden { 1.55 } else { 1.05 };
        foliage.update(camera.translation, target, look.first, time.delta_secs());
    }
}
