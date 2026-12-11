//! Eye placement from the resolved head joint and gently damped camera transitions.

use super::{Look, chase, scene::WorldCamera};
use crate::{
    assets::{AimBones, AssetInstance},
    game::{
        ClientStatus, GameCatalog, GameFrame,
        avatar::{AvatarState, AvatarTarget, CameraOverride, follow_transform_with},
        city::ServiceContext,
        mount_profile::{MountFamily, MountProfile},
        riders::Equipped,
        scene::Pooled,
        settings::SettingsState,
        sync::{ACTION_DISMOUNTING, ACTION_MOUNTING},
    },
};
use bevy::{prelude::*, window::PrimaryWindow};

#[derive(Default)]
pub(super) struct Follow {
    root: Option<Vec3>,
    counter_offset: Vec3,
    counter_zoom: f32,
    mount_camera_lift: f32,
    first: bool,
    override_pose: Option<Transform>,
    size: UVec2,
    lens: f32,
    eye: Option<Vec3>,
    blend: f32,
    epoch: Option<u64>,
    region: Option<tbg_world_core::RegionId>,
    /// Chase distance allowed by trunks between the camera and the rider (ENV02 pull-in).
    reach: Option<f32>,
}
struct SceneTransition {
    offset: Option<Vec3>,
    cut: bool,
}

impl Follow {
    fn scene_transition(
        &self,
        catalog: &GameCatalog,
        frame: &GameFrame,
    ) -> Option<SceneTransition> {
        let offset = crate::game::road_crossing::presentation_offset(
            &catalog.0,
            frame.arrival,
            self.region,
            frame.region_id,
        );
        if offset.is_some() && frame.status == ClientStatus::AwaitingBaseline {
            return None;
        }
        Some(SceneTransition {
            offset,
            cut: self.epoch != Some(frame.epoch) && offset.is_none(),
        })
    }

    fn present_scene(&mut self, frame: &GameFrame, offset: Option<Vec3>) {
        if let Some(shift) = offset {
            self.root = self.root.map(|position| position + shift);
            self.eye = self.eye.map(|position| position + shift);
        }
        self.epoch = Some(frame.epoch);
        self.region = frame.region_id;
    }
}

/// Least height of the chase camera over the ground beneath it.
const CAMERA_CLEARANCE_M: f32 = 0.6;

fn vertical_fov(horizontal_deg: f32, aspect: f32) -> f32 {
    2. * ((horizontal_deg.to_radians() * 0.5).tan() / aspect.max(0.1)).atan()
}
/// Record which human entity represents the local explorer before `PostUpdate` IK runs.
pub(super) fn track_human(
    mut look: ResMut<Look>,
    local: Query<(Entity, &AvatarTarget, Option<&Equipped>), Without<Pooled>>,
) {
    look.human = local
        .iter()
        .find(|(_, a, _)| a.local)
        .and_then(|(id, a, e)| {
            if a.on_foot {
                Some(id)
            } else {
                e.and_then(|eq| eq.rider_human)
            }
        });
}

#[allow(clippy::too_many_arguments)]
pub(super) fn place(
    (time, keys): (Res<Time>, Res<ButtonInput<KeyCode>>),
    frame: Res<GameFrame>,
    catalog: Res<GameCatalog>,
    services: Res<ServiceContext>,
    settings: Res<SettingsState>,
    window: Single<&Window, With<PrimaryWindow>>,
    mut look: ResMut<Look>,
    (ground_impact, ground): (
        Option<Res<crate::game::effects::GroundImpact>>,
        Res<crate::game::world_dressing::Dressing>,
    ),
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
    parents: Query<&ChildOf>,
    transforms: Query<&Transform, Without<WorldCamera>>,
    canopies: Query<&crate::scenery::canopy::CanopyGroup>,
    camera: Single<
        (
            &mut Transform,
            &mut Projection,
            Option<&mut bevy::anti_alias::taa::TemporalAntiAliasing>,
        ),
        With<WorldCamera>,
    >,
    mut follow: Local<Follow>,
) {
    let (mut camera, mut projection, mut taa) = camera.into_inner();
    let Some(transition) = follow.scene_transition(&catalog, &frame) else {
        return;
    };
    let override_tf = custom.and_then(|o| o.0);
    let size = window.physical_size();
    let previous_override = follow.override_pose;
    let lens = settings.camera.horizontal_fov_deg;
    let cut = transition.cut
        || follow.first != look.first
        || follow.size != size
        || (look.first && follow.lens != lens)
        || previous_override.is_some() != override_tf.is_some()
        || previous_override.zip(override_tf).is_some_and(|(a, b)| {
            a.translation.distance_squared(b.translation) > 36.0
                || a.rotation.angle_between(b.rotation) > std::f32::consts::FRAC_PI_4
        });
    if cut && let Some(taa) = taa.as_deref_mut() {
        taa.reset = true;
    }
    follow.first = look.first;
    follow.lens = lens;
    follow.size = size;
    follow.override_pose = override_tf;
    if let Some(override_tf) = override_tf {
        *camera = override_tf;
    }
    let Some((id, actor, state, model, equipment)) = local.iter().find(|(_, a, _, _, _)| a.local)
    else {
        return;
    };
    follow.present_scene(&frame, transition.offset);
    let dt = time.delta_secs();
    chase::update(&mut look, state, &keys, transition.cut, dt);
    if override_tf.is_some() {
        return;
    }
    let tune = settings.camera;
    let snap = transition.cut
        || previous_override.is_some()
        || state.discontinuity
        || follow
            .root
            .is_none_or(|p| p.distance_squared(state.shown) > 36.);
    if snap && let Some(taa) = taa.as_deref_mut() {
        taa.reset = true;
    }
    let root = state.shown;
    let first = look.first;
    // The avatar already follows the sub-tick LocalMotion::shown position.
    // Following that same root keeps stable framing at any presentation rate.
    follow.root = Some(root);
    // Open counters can face any street. Frame the building and the mounted
    // explorer together without rotating the player's movement axes.
    let counter = services.building(&catalog).and_then(|service| {
        catalog
            .0
            .region_by_id(frame.region_id?)?
            .structures()
            .iter()
            .find(|structure| structure.key() == service.structure_id)
            .map(|structure| structure.position())
    });
    let (offset, zoom) = counter
        .map(|point| {
            let facade = Vec3::new(point.x_cm as f32 * 0.01, root.y, point.z_cm as f32 * 0.01);
            ((facade - root).clamp_length_max(8.0) * 0.55, 0.32)
        })
        .unwrap_or((Vec3::ZERO, 0.0));
    let gain = if snap { 1.0 } else { 1.0 - (-dt * 3.6).exp() };
    follow.counter_offset = follow.counter_offset.lerp(offset, gain);
    follow.counter_zoom += (zoom - follow.counter_zoom) * gain;
    let mount_profile = actor
        .ridden
        .then(|| MountProfile::for_asset_id(model.id.as_str()));
    let desired_lift = match mount_profile.map(|profile| profile.family) {
        Some(MountFamily::Tyrannosaurus) => 0.65,
        Some(MountFamily::Brontosaurus) => 1.25,
        _ => 0.0,
    };
    follow.mount_camera_lift += (desired_lift - follow.mount_camera_lift) * gain;
    let focus = root + follow.counter_offset + Vec3::Y * follow.mount_camera_lift;
    let view = look.orbit;
    // Behind the explorer, looking ahead: the camera frames the ground in front of the mount, so
    // the explorer sits low in the view and what lies ahead is the focus.
    let yaw = view.view_yaw();
    let ahead = Quat::from_rotation_y(yaw) * Vec3::NEG_Z * (view.distance * super::orbit::LEAD);
    let mut third = follow_transform_with(focus + ahead, yaw, view.pitch, view.distance);
    third.translation += (third.translation - (focus + Vec3::Y * 0.65)) * follow.counter_zoom;
    pull_in(
        &mut third,
        focus + Vec3::Y * 0.65,
        &canopies,
        &mut follow.reach,
        snap,
        dt,
    );
    // ADR-0068: a low orbit over a rise or beside the bounds' bank stays above the ground.
    if let Some(floor) = ground.height_at(third.translation.xz()) {
        third.translation.y = third.translation.y.max(floor + CAMERA_CLEARANCE_M);
    }
    let human = if actor.on_foot {
        Some(id)
    } else {
        equipment.and_then(|e| e.rider_human)
    };
    look.human = human;
    let rig = human.and_then(|h| rigs.get(h).ok());
    // `view::place` runs in `PostUpdate` right after `pose_order::pose_chain()` and before
    // `TransformSystems::Propagate`, so live local transforms hold this frame's solved head pose.
    let head = rig.and_then(|bones| {
        crate::game::ik::compose_to_world_ref(bones.head, &parents, &transforms)
            .map(|g| g.translation())
    });
    let forward = Quat::from_rotation_y(state.yaw) * Vec3::Z;
    let nominal = mount_profile.map_or(1.57, |profile| profile.base_seat_m * state.scale + 0.77);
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
    look.blend = follow.blend;
    let t = follow.blend * follow.blend * (3. - 2. * follow.blend);
    // Move over the saddle on the way in. At a climb, the head follows the authored side-step.
    let lift = if actor.ridden { 1.4 } else { 0.45 };
    let at = third.translation.lerp(eye, t) + Vec3::Y * (std::f32::consts::PI * t).sin() * lift;
    *camera =
        Transform::from_translation(at).with_rotation(third.rotation.slerp(look.rotation(), t));
    if let Some(impact) = ground_impact {
        camera.translation.y += impact.elevation(root, time.elapsed_secs());
    }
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
/// A trunk between the chase camera and the rider moves the camera in front of it: quickly
/// when the trunk arrives, gently back out once the sight line clears. Canopy never pulls in;
/// it fades instead. First person never reaches this code path's result (`t` blends it out).
fn pull_in(
    third: &mut Transform,
    focus: Vec3,
    canopies: &Query<&crate::scenery::canopy::CanopyGroup>,
    reach: &mut Option<f32>,
    snap: bool,
    dt: f32,
) {
    const MARGIN_M: f32 = 0.55;
    const CLOSEST_M: f32 = 2.6;
    let full = third.translation.distance(focus);
    let trunks = canopies.iter().filter_map(|group| group.trunk.as_ref());
    let wanted = crate::scenery::canopy::trunk_clearance(trunks, focus, third.translation)
        .map_or(full, |hit| (hit - MARGIN_M).clamp(CLOSEST_M, full));
    let current = reach.unwrap_or(full).min(full);
    let rate = if wanted < current { 7.0 } else { 1.4 };
    let next = if snap {
        wanted
    } else {
        current + (wanted - current) * (1.0 - (-dt * rate).exp())
    };
    *reach = Some(next);
    if next < full - 0.001 {
        third.translation = focus + (third.translation - focus) * (next / full);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::{Arrival, catalog};
    use tbg_world_core::RegionId;
    use tbg_world_protocol::EntityLife;

    fn travelling_actor() -> AvatarState {
        let mut actor = AvatarState::new(&AvatarTarget {
            key: (1, 1),
            position: Vec3::ZERO,
            travel: Default::default(),
            server_yaw: -0.97010 - std::f32::consts::PI,
            scale: 1.,
            aim_height: 0.55,
            life: EntityLife::Live,
            hp: 120,
            local: true,
            face: None,
            action: 0,
            warning: None,
            ridden: true,
            saddled: true,
            armor: 0,
            cargo_tier: 0,
            on_foot: false,
            aim_at: None,
            weapon_id: 0,
            action_seq: 0,
            confirmed_shot: None,
            appearance: 0,
            look: None,
            attire: Default::default(),
            rider: Default::default(),
        });
        actor.speed = 2.;
        actor
    }

    fn region_begin(from: RegionId, to: RegionId) -> GameFrame {
        GameFrame {
            epoch: 2,
            region_id: Some(to),
            status: ClientStatus::Active,
            arrival: Some(Arrival {
                seq: 2,
                from: Some(from),
                to,
                after_pending: true,
            }),
            ..default()
        }
    }

    #[test]
    fn c022_i03_road_baseline_rebases_once_and_preserves_chase_yaw() {
        let catalog = GameCatalog(std::sync::Arc::new(catalog::load().unwrap()));
        let mut routes = vec![("capital", "outer-forest"), ("capital", "beginners-city")];
        if catalog.0.revision() >= 37 {
            routes.push(("outer-forest", "trail-forest-1"));
        }
        let actor = travelling_actor();
        let mut keys = ButtonInput::default();
        keys.press(KeyCode::KeyD);
        for (a, b) in routes {
            for (source, destination) in [(a, b), (b, a)] {
                let from = catalog.0.region_id(source).unwrap();
                let to = catalog.0.region_id(destination).unwrap();
                let mut follow = Follow {
                    epoch: Some(1),
                    region: Some(from),
                    root: Some(Vec3::X),
                    eye: Some(Vec3::Y),
                    ..default()
                };
                let mut frame = region_begin(from, to);
                frame.status = ClientStatus::AwaitingBaseline;
                assert!(follow.scene_transition(&catalog, &frame).is_none());
                assert_eq!(follow.region, Some(from));

                frame.status = ClientStatus::Active;
                let transition = follow.scene_transition(&catalog, &frame).unwrap();
                let shift = transition
                    .offset
                    .expect("catalogue road must rebase the camera");
                assert!(!transition.cut);
                follow.present_scene(&frame, transition.offset);
                assert_eq!(follow.root, Some(Vec3::X + shift));
                assert_eq!(follow.eye, Some(Vec3::Y + shift));
                let same_frame = follow.scene_transition(&catalog, &frame).unwrap();
                assert!(same_frame.offset.is_none() && !same_frame.cut);

                let mut look = Look::default();
                let prior_yaw = -1.23212;
                look.orbit.follow(prior_yaw, 1.);
                chase::update(&mut look, &actor, &keys, transition.cut, 1. / 60.);
                let yaw_step = look.orbit.base_yaw() - prior_yaw;
                assert!(yaw_step > 0. && yaw_step < 0.02, "yaw step {yaw_step}");
            }
        }
    }

    #[test]
    fn c012_i06_portal_respawn_and_fresh_camera_keep_discontinuous_cuts() {
        let catalog = GameCatalog(std::sync::Arc::new(catalog::load().unwrap()));
        let capital = catalog.0.region_id("capital").unwrap();
        let forest = catalog.0.region_id("outer-forest").unwrap();
        let desert = catalog.0.region_id("frozen-desert").unwrap();
        let active = Follow {
            epoch: Some(1),
            region: Some(capital),
            ..default()
        };
        // Same-region respawn can still carry the prior road arrival marker.
        let retained_road = region_begin(forest, capital);
        let portal = region_begin(capital, desert);
        let fresh = Follow::default();
        let cases = [
            (&active, &portal),
            (&active, &retained_road),
            (&fresh, &retained_road),
        ];
        let mut actor = travelling_actor();
        let keys = ButtonInput::default();
        for (follow, frame) in cases {
            let transition = follow.scene_transition(&catalog, frame).unwrap();
            assert!(transition.cut && transition.offset.is_none());
            let mut look = Look::default();
            look.orbit.follow(-1.23212, 1.);
            chase::update(&mut look, &actor, &keys, transition.cut, 1. / 60.);
            assert!((look.orbit.base_yaw() - chase::behind(actor.yaw)).abs() < 1e-6);
        }
        // An independent avatar/prediction discontinuity still cuts in-region.
        actor.discontinuity = true;
        let mut look = Look::default();
        look.orbit.follow(-1.23212, 1.);
        chase::update(&mut look, &actor, &keys, false, 1. / 60.);
        assert!((look.orbit.base_yaw() - chase::behind(actor.yaw)).abs() < 1e-6);
    }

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
        foliage.update(
            camera.translation,
            target,
            look.first,
            time.elapsed_secs(),
            time.delta_secs(),
        );
    }
}
