//! World frames of the bones one procedural solve touches: each is composed once from its
//! parent's and forgotten when that bone or an ancestor changes.

use bevy::{ecs::entity::EntityHashMap, prelude::*};

/// Hierarchy depth composed at most (a runaway hierarchy stops there).
const MAX_DEPTH: usize = 48;

/// Parents and local transforms of the bones one solve touches, the world transforms it has
/// already composed, and the local transforms it has written. A rider's hand sits about 25
/// levels below the world root (hand, arm, spine, seat, the mount's skeleton), and every IK step
/// needs several world frames; walking that chain for each of them was most of the rider IK cost
/// in a crowd (PERF crowd attribution).
///
/// It only reads the world: writes stay here until the system applies them with
/// [`apply_writes`], so solves that share no written bones can run on several threads. Every
/// read of a bone in the solve must go through it, or it would miss the solve's own writes.
/// The two queries keep their own lifetimes: a system's parameters are independent borrows.
pub(in crate::game) struct BoneFrames<'a, 'pw, 'ps, 'p, 'tw, 'ts, 't> {
    parents: &'a Query<'pw, 'ps, &'p ChildOf>,
    transforms: &'a Query<'tw, 'ts, &'t mut Transform>,
    /// Composed world transforms in composition order. An entry always comes after its composed
    /// ancestors, so truncating at an entity forgets exactly it and what was composed from it.
    composed: Vec<(Entity, GlobalTransform)>,
    index: EntityHashMap<usize>,
    /// Local transforms written in this solve, in first-write order, not yet applied.
    written: Vec<(Entity, Transform)>,
    written_index: EntityHashMap<usize>,
}

impl<'a, 'pw, 'ps, 'p, 'tw, 'ts, 't> BoneFrames<'a, 'pw, 'ps, 'p, 'tw, 'ts, 't> {
    pub(in crate::game) fn new(
        parents: &'a Query<'pw, 'ps, &'p ChildOf>,
        transforms: &'a Query<'tw, 'ts, &'t mut Transform>,
    ) -> Self {
        Self {
            parents,
            transforms,
            composed: Vec::with_capacity(64),
            index: EntityHashMap::default(),
            written: Vec::with_capacity(32),
            written_index: EntityHashMap::default(),
        }
    }

    /// Forget every composed frame, e.g. before another character's solve. Writes stay pending.
    pub(in crate::game) fn clear(&mut self) {
        self.composed.clear();
        self.index.clear();
    }

    pub(in crate::game) fn parent(&self, entity: Entity) -> Option<Entity> {
        self.parents.get(entity).ok().map(ChildOf::parent)
    }

    /// The bone's local transform as this solve left it.
    pub(in crate::game) fn local(&self, entity: Entity) -> Option<Transform> {
        match self.written_index.get(&entity) {
            Some(&at) => Some(self.written[at].1),
            None => self.transforms.get(entity).ok().copied(),
        }
    }

    /// The bone's local transform for writing. Its world frame and those composed from it are
    /// forgotten first, so later reads see the write.
    pub(in crate::game) fn local_mut(&mut self, entity: Entity) -> Option<&mut Transform> {
        self.forget(entity);
        let at = match self.written_index.get(&entity) {
            Some(&at) => at,
            None => {
                let local = *self.transforms.get(entity).ok()?;
                self.written_index.insert(entity, self.written.len());
                self.written.push((entity, local));
                self.written.len() - 1
            }
        };
        Some(&mut self.written[at].1)
    }

    /// World transform composed from the local transforms of `entity` and its ancestors as this
    /// solve left them. It reuses the frames already composed and multiplies root-down, so the
    /// result is bit-identical to composing the whole chain again.
    pub(in crate::game) fn world(&mut self, entity: Entity) -> Option<GlobalTransform> {
        if let Some(&at) = self.index.get(&entity) {
            return Some(self.composed[at].1);
        }
        let mut chain = [Entity::PLACEHOLDER; MAX_DEPTH];
        let mut len = 0;
        let mut world = GlobalTransform::IDENTITY;
        let mut current = entity;
        while len < MAX_DEPTH {
            if let Some(&at) = self.index.get(&current) {
                world = self.composed[at].1;
                break;
            }
            chain[len] = current;
            len += 1;
            match self.parents.get(current) {
                Ok(parent) => current = parent.parent(),
                Err(_) => break,
            }
        }
        for &bone in chain[..len].iter().rev() {
            world = world * GlobalTransform::from(self.local(bone)?);
            self.index.insert(bone, self.composed.len());
            self.composed.push((bone, world));
        }
        Some(world)
    }

    /// Move the pending writes into `out`, in first-write order, and start afresh.
    pub(in crate::game) fn take_writes(&mut self, out: &mut Vec<(Entity, Transform)>) {
        self.clear();
        self.written_index.clear();
        out.append(&mut self.written);
    }

    fn forget(&mut self, entity: Entity) {
        let Some(&at) = self.index.get(&entity) else {
            return;
        };
        for (bone, _) in self.composed.drain(at..) {
            self.index.remove(&bone);
        }
    }
}

/// Write the solves' pending local transforms into the world.
pub(in crate::game) fn apply_writes(
    writes: &mut Vec<(Entity, Transform)>,
    transforms: &mut Query<&mut Transform>,
) {
    for (bone, local) in writes.drain(..) {
        if let Ok(mut transform) = transforms.get_mut(bone) {
            *transform = local;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{BoneFrames, MAX_DEPTH, apply_writes};
    use bevy::prelude::*;

    /// Reference: the whole chain composed from live local transforms, from the root down.
    fn compose_to_world(
        entity: Entity,
        parents: &Query<&ChildOf>,
        transforms: &Query<&mut Transform>,
    ) -> Option<GlobalTransform> {
        let mut chain = vec![entity];
        while let Ok(parent) = parents.get(*chain.last()?) {
            if chain.len() == MAX_DEPTH {
                break;
            }
            chain.push(parent.parent());
        }
        chain
            .iter()
            .rev()
            .try_fold(GlobalTransform::IDENTITY, |world, &bone| {
                Some(world * GlobalTransform::from(*transforms.get(bone).ok()?))
            })
    }

    #[derive(Resource)]
    struct Bones(Vec<Entity>);

    #[derive(Resource, Default)]
    struct Worst(f32);

    fn close(a: GlobalTransform, b: GlobalTransform) -> f32 {
        let (a, b) = (a.affine(), b.affine());
        (a.matrix3.x_axis - b.matrix3.x_axis)
            .abs()
            .max_element()
            .max((a.matrix3.y_axis - b.matrix3.y_axis).abs().max_element())
            .max((a.matrix3.z_axis - b.matrix3.z_axis).abs().max_element())
            .max((a.translation - b.translation).abs().max_element())
    }

    /// Compose, write bones along the chain, compose again, then apply the writes: the frames
    /// must match a full walk of the live transforms each time.
    fn compare(
        bones: Res<Bones>,
        mut worst: ResMut<Worst>,
        parents: Query<&ChildOf>,
        mut transforms: Query<&mut Transform>,
    ) {
        let reference = |transforms: &Query<&mut Transform>| {
            bones
                .0
                .iter()
                .map(|&bone| compose_to_world(bone, &parents, transforms).unwrap())
                .collect::<Vec<_>>()
        };
        let before = reference(&transforms);
        let mut frames = BoneFrames::new(&parents, &transforms);
        for (&bone, expected) in bones.0.iter().zip(&before).rev() {
            worst.0 = worst.0.max(close(frames.world(bone).unwrap(), *expected));
        }
        for (step, &bone) in bones.0.iter().enumerate().skip(3).step_by(4) {
            let local = frames.local_mut(bone).unwrap();
            local.rotation =
                (Quat::from_rotation_z(0.2 + step as f32 * 0.01) * local.rotation).normalize();
            local.scale *= Vec3::new(1.04, 0.98, 1.0);
            // A second solve starts afresh but still sees the first one's pending writes.
            if step == 11 {
                frames.clear();
            }
        }
        let after: Vec<_> = bones
            .0
            .iter()
            .map(|&bone| frames.world(bone).unwrap())
            .collect();
        let mut writes = Vec::new();
        frames.take_writes(&mut writes);
        apply_writes(&mut writes, &mut transforms);
        for (got, expected) in after.into_iter().zip(reference(&transforms)) {
            worst.0 = worst.0.max(close(got, expected));
        }
    }

    #[test]
    fn composed_frames_match_a_full_walk_before_and_after_writes() {
        let mut app = App::new();
        // A mount-and-rider-like chain 30 bones deep, with a side branch every few bones.
        let mut bones = Vec::new();
        let mut parent: Option<Entity> = None;
        for i in 0..30 {
            let angle = i as f32 * 0.37;
            let local = Transform::from_xyz(0.1 * angle.cos(), 0.12, 0.05 * angle.sin())
                .with_rotation(Quat::from_euler(
                    EulerRot::YXZ,
                    angle,
                    0.3 * angle.sin(),
                    0.1,
                ))
                .with_scale(Vec3::splat(if i == 6 { 0.93 } else { 1.0 }));
            let mut bone = app.world_mut().spawn(local);
            if let Some(parent) = parent {
                bone.insert(ChildOf(parent));
            }
            let bone = bone.id();
            if i % 5 == 2 {
                let side = app
                    .world_mut()
                    .spawn((Transform::from_xyz(0.2, 0.0, 0.0), ChildOf(bone)))
                    .id();
                bones.push(side);
            }
            bones.push(bone);
            parent = Some(bone);
        }
        app.insert_resource(Bones(bones))
            .init_resource::<Worst>()
            .add_systems(Update, compare);
        app.update();
        let worst = app.world().resource::<Worst>().0;
        // Same products in the same order: reuse changes nothing, not even rounding.
        assert_eq!(worst, 0.0, "largest component difference {worst}");
    }
}
