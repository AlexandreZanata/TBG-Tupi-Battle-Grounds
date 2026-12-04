//! The per-frame order of everything that poses a body: animation sampling, then the procedural
//! layers that bend it, all before transform propagation, so no layer reads another's previous frame.

use bevy::app::AnimationSystems;
use bevy::ecs::schedule::ScheduleConfigs;
use bevy::ecs::system::ScheduleSystem;
use bevy::prelude::*;
use bevy::transform::TransformSystems;

use super::{ik, living, locomotion, presentation, riders, scene, secondary_motion};

/// `PostUpdate` set for the skeletal pose chain, before camera placement and transform propagation.
#[derive(SystemSet, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(super) struct PoseChainSet;

/// The `PostUpdate` pose chain. Weapons and sockets are children of the bones, so propagation
/// right after it carries this frame's pose to them; `camera_mode::view::place` runs after it and
/// before propagation so first-person eye placement reads this frame's solved head joint.
pub(super) fn pose_chain() -> ScheduleConfigs<ScheduleSystem> {
    (
        living::bind,
        living::restore,
        scene::farmers::bind,
        scene::farmers::work,
        locomotion::mount_follow_through,
        living::apply,
        secondary_motion::apply_secondary_motion,
        riders::aim_upper_body,
        presentation::drive_components,
        ik::solve_rider_ik,
        presentation::pose_fingers,
    )
        .chain()
        .in_set(PoseChainSet)
        .after(AnimationSystems)
        .before(TransformSystems::Propagate)
}

#[cfg(test)]
mod tests {
    use super::super::{camera_mode, effects};
    use super::*;
    use bevy::ecs::schedule::Schedule;

    fn noop() {}

    /// One-frame lag guard: the layers run in the order the module documents, followed by camera
    /// placement, transform propagation, and post-propagation muzzle effects.
    #[test]
    fn layers_run_animation_then_secondary_motion_aim_drive_ik_fingers_then_camera_then_propagate()
    {
        let mut world = World::new();
        let mut schedule = Schedule::default();
        schedule.add_systems(noop.in_set(AnimationSystems));
        schedule.add_systems(noop.in_set(TransformSystems::Propagate));
        schedule.add_systems(pose_chain());
        schedule.add_systems(
            camera_mode::place_system()
                .after(PoseChainSet)
                .before(TransformSystems::Propagate),
        );
        schedule.add_systems(effects::spawn_from_muzzle_sockets.after(TransformSystems::Propagate));
        schedule.initialize(&mut world).expect("pose chain builds");
        // The executable lists systems in dependency order.
        let order: Vec<String> = schedule
            .systems()
            .expect("initialized")
            .map(|(_, system)| system.name().to_string())
            .collect();
        let position = |needle: &str| {
            order
                .iter()
                .position(|name| name.ends_with(needle))
                .unwrap_or_else(|| panic!("{needle} is in the pose chain"))
        };
        let layers = [
            "living::apply",
            "apply_secondary_motion",
            "aim_upper_body",
            "drive_components",
            "solve_rider_ik",
            "pose_fingers",
            "view::place",
            "spawn_from_muzzle_sockets",
        ];
        for pair in layers.windows(2) {
            assert!(
                position(pair[0]) < position(pair[1]),
                "{} must run before {}",
                pair[0],
                pair[1]
            );
        }
    }
}
