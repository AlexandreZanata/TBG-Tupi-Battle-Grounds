//! Two camera perspectives over the same local actor, rig, AOI and authoritative controls.

mod body;
mod chase;
mod controls;
mod orbit;
mod preferences;
#[cfg(not(target_arch = "wasm32"))]
mod trace;
pub(in crate::game) mod tuning;
mod view;

use super::{avatar, scene};
use bevy::prelude::*;
pub(in crate::game) use orbit::Orbit;
pub(in crate::game) use preferences::button;
pub use preferences::{CameraMode, CameraPreferences};
#[cfg(test)]
pub(in crate::game) fn place_system()
-> bevy::ecs::schedule::ScheduleConfigs<bevy::ecs::system::ScheduleSystem> {
    view::place.into_configs()
}

pub(super) struct CameraModePlugin;
impl Plugin for CameraModePlugin {
    fn build(&self, app: &mut App) {
        #[cfg(not(target_arch = "wasm32"))]
        trace::install(app);
        app.init_resource::<Look>()
            .init_resource::<super::interfaces::InterfaceFocus>()
            .add_systems(Startup, (controls::reticle, orbit::load))
            .add_systems(
                PreUpdate,
                (super::interfaces::track, controls::sample, orbit::sample)
                    .chain()
                    .after(bevy::input::InputSystems),
            )
            .add_systems(
                Update,
                (preferences::update, tuning::update, orbit::persist),
            )
            .add_systems(
                Update,
                controls::fire
                    .before(super::combat_input)
                    .after(super::map::input),
            )
            .add_systems(
                Update,
                (view::track_human, body::mask)
                    .chain()
                    .after(avatar::present)
                    .after(crate::appearance::AppearanceUpdateSystems),
            )
            .add_systems(Update, chase::update.after(avatar::present))
            .add_systems(Update, controls::show_reticle.after(controls::fire))
            .add_systems(
                PostUpdate,
                (view::place, view::canopies)
                    .chain()
                    .after(super::pose_order::PoseChainSet)
                    .before(bevy::transform::TransformSystems::Propagate),
            );
    }
}

#[derive(Resource, Default)]
pub(in crate::game) struct Look {
    pub first: bool,
    pub blend: f32,
    pub captured: bool,
    /// A fresh left click or Space this frame.
    pub fire: bool,
    /// Space this frame: fires at the selected target even off the reticle.
    pub space: bool,
    /// The left button held: keeps firing at what the reticle covers.
    pub trigger: bool,
    /// A right click this frame: auto-hunt, follow or walk, as in third person.
    pub command: bool,
    /// Frames of mouse motion to ignore after capture (the cursor recentring is not a look).
    settle: u8,
    /// The pointer yielded to an interface from first-person play and returns when none is open.
    resume: bool,
    /// The left button has stayed down since capture: holding it does not fire.
    latched: bool,
    /// The body under the reticle this frame, and whether it is a creature.
    pub aimed: Option<((u64, u64), bool)>,
    /// The aimed creature is one the explorer may hunt (safe zones and PvP rules included).
    aim_valid: bool,
    /// A click that came during the reload fires once the weapon is ready.
    queued: Option<((u64, u64), std::time::Duration)>,
    yaw: f32,
    pitch: f32,
    desired_yaw: f32,
    desired_pitch: f32,
    pub eye: Vec3,
    pub human: Option<Entity>,
    /// The third-person view: dragged with the right button, saved in the settings.
    pub orbit: Orbit,
}
impl Look {
    pub(in crate::game) fn rotation(&self) -> Quat {
        Quat::from_euler(EulerRot::YXZ, self.yaw, self.pitch, 0.)
    }
    pub(in crate::game) fn sight(&self) -> Vec3 {
        self.eye + self.rotation() * Vec3::NEG_Z * 18.
    }
    pub(in crate::game) fn steering(&self, keys: (i8, i8)) -> (i8, i8) {
        if !self.first {
            // The keys follow the camera: W goes where the view looks.
            return orbit::steer(self.orbit.view_yaw(), keys);
        }
        if !self.captured || keys == (0, 0) {
            return (0, 0);
        }
        let world =
            Quat::from_rotation_y(self.yaw) * Vec3::new(f32::from(keys.0), 0., f32::from(keys.1));
        let max = world.x.abs().max(world.z.abs()).max(0.001);
        (
            (world.x / max * 127.).round() as i8,
            (world.z / max * 127.).round() as i8,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn center_ray_and_authoritative_steer_agree_in_four_headings() {
        for angle in [0., 0.86, -2.1, 3.12] {
            let mut l = Look {
                first: true,
                captured: true,
                yaw: angle,
                pitch: 0.4,
                ..default()
            };
            let (x, z) = l.steering((0, -1));
            assert!(tbg_world_core::Direction::steer(x, z).is_some());
            let forward = (l.rotation() * Vec3::NEG_Z).xz().normalize();
            assert!(forward.dot(Vec2::new(x as f32, z as f32).normalize()) > 0.999);
            l.captured = false;
            assert_eq!(l.steering((0, -1)), (0, 0));
            l.first = false;
            assert_eq!(l.steering((0, -1)), (0, -1));
        }
    }
}
