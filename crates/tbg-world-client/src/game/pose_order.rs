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

    #[derive(SystemSet, Debug, Clone, Copy, PartialEq, Eq, Hash)]
    struct CameraSet;

    #[derive(SystemSet, Debug, Clone, Copy, PartialEq, Eq, Hash)]
    struct MuzzleSet;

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
                .in_set(CameraSet)
                .after(PoseChainSet)
                .before(TransformSystems::Propagate),
        );
        schedule.add_systems(
            effects::spawn_from_muzzle_sockets
                .in_set(MuzzleSet)
                .after(TransformSystems::Propagate),
        );
        schedule.initialize(&mut world).expect("pose chain builds");
        // The executable lists systems in dependency order.
        let order: Vec<_> = schedule
            .systems()
            .expect("initialized")
            .map(|(key, _)| key)
            .collect();
        let span = |set: bevy::ecs::schedule::InternedSystemSet| {
            let indices: Vec<usize> = schedule
                .graph()
                .systems_in_set(set)
                .expect("set present")
                .iter()
                .map(|key| {
                    order
                        .iter()
                        .position(|id| id == key)
                        .expect("system in schedule")
                })
                .collect();
            let min = *indices.iter().min().expect("non-empty set");
            let max = *indices.iter().max().expect("non-empty set");
            (indices.len(), min, max)
        };
        let anim = span(AnimationSystems.intern());
        let pose = span(PoseChainSet.intern());
        let cam = span(CameraSet.intern());
        let prop = span(TransformSystems::Propagate.intern());
        let muzzle = span(MuzzleSet.intern());
        assert_eq!(pose.0, 11, "all 11 chained pose layers must be present");
        assert!(anim.2 < pose.1, "animation must run before pose chain");
        assert!(
            pose.2 < cam.1,
            "pose chain must run before camera placement"
        );
        assert!(
            cam.2 < prop.1,
            "camera placement must run before transform propagate"
        );
        assert!(
            prop.2 < muzzle.1,
            "transform propagate must run before muzzle effects"
        );
    }
}
