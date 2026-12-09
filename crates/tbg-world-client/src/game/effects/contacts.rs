//! Schedule visible damage and defeat around confirmed projectile arrivals.

use bevy::prelude::*;
use tbg_world_core::RegionId;

use crate::game::{
    ConfirmedShot, GameCatalog, GameFrame,
    avatar::{AvatarState, AvatarTarget},
    catalog,
    scene::{Pooled, lifetime, position},
    world_dressing::Dressing,
};

use super::{PendingShot, PendingShots, assets::Bolt};

type Lifetime = (u64, u64);
type ShotKey = (Lifetime, u16);

// Allow the interpolated muzzle pose to catch up with the confirmed action.
pub(super) const MAX_POSE_WAIT_S: f32 = 0.30;
pub(super) const SOCKET_WAIT_S: f32 = 0.18;
pub(super) const MAX_FLIGHT_S: f32 = 0.55;

struct Contact {
    shot: ShotKey,
    victim: Lifetime,
    until: f32,
}

#[derive(Default, Resource)]
pub(in crate::game) struct ImpactTiming {
    scene: (Option<RegionId>, u64),
    contacts: Vec<Contact>,
}

impl ImpactTiming {
    pub(in crate::game) fn waiting(&self, victim: Lifetime, now: f32) -> bool {
        self.contacts
            .iter()
            .any(|contact| contact.victim == victim && now < contact.until)
    }

    fn reserve(&mut self, shot: ShotKey, victim: Lifetime, now: f32) {
        self.contacts.push(Contact {
            shot,
            victim,
            until: now + MAX_POSE_WAIT_S + SOCKET_WAIT_S + MAX_FLIGHT_S,
        });
    }

    pub(super) fn launched(&mut self, shot: ShotKey, arrival: f32) {
        if let Some(contact) = self
            .contacts
            .iter_mut()
            .find(|contact| contact.shot == shot)
        {
            contact.until = arrival;
        }
    }
}

pub(in crate::game) fn prepare_shots(
    mut commands: Commands,
    time: Res<Time>,
    frame: Res<GameFrame>,
    catalog: Res<GameCatalog>,
    mut impacts: ResMut<ImpactTiming>,
    mut pending: ResMut<PendingShots>,
    mut avatars: Query<(Entity, &AvatarTarget, &mut AvatarState), Without<Pooled>>,
    bolts: Query<Entity, With<Bolt>>,
    ground: Res<Dressing>,
) {
    let scene = (frame.region_id, frame.epoch);
    if scene != impacts.scene {
        impacts.scene = scene;
        impacts.contacts.clear();
        pending.0.clear();
        for bolt in &bolts {
            commands
                .entity(bolt)
                .remove::<Bolt>()
                .insert(Visibility::Hidden);
        }
    }
    let now = time.elapsed_secs();
    impacts.contacts.retain(|contact| now < contact.until);
    for (shooter, target, mut state) in &mut avatars {
        let Some(ConfirmedShot {
            seq,
            weapon_id,
            target: victim,
        }) = target.confirmed_shot
        else {
            continue;
        };
        if seq == state.last_shot_seq {
            continue;
        }
        state.last_shot_seq = seq;
        let key = (target.key, seq);
        let forward = Quat::from_rotation_y(state.yaw) * Vec3::Z;
        let height = if target.ridden {
            1.48 * state.scale
        } else {
            1.36
        };
        let origin = state.shown + Vec3::Y * height + forward * 0.55;
        let contact = victim.and_then(|victim| {
            let row = frame.entities.iter().find(|row| lifetime(row) == victim)?;
            let scale = catalog::presentation_scale(&catalog.0, row.content_ref);
            impacts.reserve(key, victim, now);
            let height = crate::game::titans::Titan::aim_height(&catalog.0, row.content_ref);
            Some((
                victim,
                aim_point(ground.lift(position(row)), height * scale),
            ))
        });
        pending.0.push(PendingShot {
            key,
            shooter,
            weapon_id,
            origin,
            forward,
            contact,
            now,
            pose_ready_at: None,
        });
    }
}

pub(super) fn aim_point(position: Vec3, height: f32) -> Vec3 {
    position + Vec3::Y * height
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_target_lifetime_waits_until_the_measured_contact() {
        let mut timing = ImpactTiming::default();
        let shot = ((1, 1), 3);
        timing.reserve(shot, (6, 2), 1.0);
        timing.reserve(((2, 1), 4), (8, 1), 1.0);
        assert!(timing.waiting((6, 2), 1.3));
        assert!(!timing.waiting((6, 3), 1.3));
        timing.launched(shot, 1.5);
        assert!(timing.waiting((6, 2), 1.49));
        assert!(!timing.waiting((6, 2), 1.5));
        assert!(timing.waiting((8, 1), 1.5));
        assert!(!timing.waiting((8, 1), 2.2));
    }
}
