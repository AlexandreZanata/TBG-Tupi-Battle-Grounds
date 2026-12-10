//! Feed the machine from the client's view of the authority, and put its answer on the avatar.

use bevy::prelude::*;

use super::{
    Hold, Tracker,
    apply::Transit,
    dissolve,
    machine::{Observed, Phase},
    observers::{Arriving, Departing},
    sounds::{self, Sounds},
};
use crate::{
    appearance::{AppearanceLook, dress::BodyDressed, modules::ModulesDressed},
    assets::{AssetInstance, InstanceState},
    game::{
        ClientStatus, GameCatalog, GameFrame, avatar::AvatarTarget, gateway, riders::Equipped,
        scene::RegionScene,
    },
};

/// Grace period after materialization completes before clicks/Space can fire, so a click held
/// through the crossing never discharges the weapon on arrival.
const POST_MATERIALIZE_FIRE_GUARD_S: f32 = 0.35;

type Part = (
    Option<&'static AssetInstance>,
    Has<AppearanceLook>,
    Has<BodyDressed>,
    Has<ModulesDressed>,
    Has<Children>,
);

/// Whether an asset instance has finished spawning (or fallen back cleanly) and, when custom,
/// finished dressing both skin and hair/garment modules.
fn part_ready(entity: Entity, parts: &Query<Part>) -> bool {
    let Ok((instance, custom, dressed, modules, has_children)) = parts.get(entity) else {
        return false;
    };
    let loaded = instance.is_none_or(|inst| {
        matches!(
            inst.state,
            InstanceState::Ready | InstanceState::Fallback(_)
        )
    });
    loaded && has_children && (!custom || (dressed && modules))
}

/// Wait until the entire travelling assembly — mount, fitted saddle, armor, seated human (with
/// skin and modules dressed) and active weapon — is spawned before materializing, so no saddle
/// or rider ever pops in late or floats solid.
fn assembled(
    root: Entity,
    roots: &Query<(&AvatarTarget, Option<&Equipped>)>,
    parts: &Query<Part>,
) -> bool {
    if !part_ready(root, parts) {
        return false;
    }
    let Ok((target, equipped)) = roots.get(root) else {
        return false;
    };
    if !(target.saddled || target.ridden || target.on_foot) {
        return true;
    }
    let Some(eq) = equipped else {
        return false;
    };
    let ready = |part: Option<Entity>| part.is_some_and(|part| part_ready(part, parts));
    (!target.saddled || ready(eq.saddle))
        && (!target.ridden || ready(eq.rider_human))
        && (eq.armor.is_none() || ready(eq.armor))
        && (eq.weapon.is_none() || ready(eq.weapon))
}

#[allow(clippy::too_many_arguments)]
pub(super) fn observe(
    time: Res<Time>,
    frame: Res<GameFrame>,
    scene: Res<RegionScene>,
    catalog: Res<GameCatalog>,
    mut tracker: ResMut<Tracker>,
    mut hold: ResMut<Hold>,
    mut sounds: ResMut<Sounds>,
    roots: Query<(&AvatarTarget, Option<&Equipped>)>,
    parts: Query<Part>,
) {
    let dt = time.delta_secs();
    let is_portal = |from: Option<tbg_world_core::RegionId>, to| {
        from.and_then(|id| catalog.0.region_by_id(id))
            .zip(catalog.0.region_by_id(to))
            .is_some_and(|(source, destination)| {
                source.passages().iter().any(|passage| {
                    passage.is_portal() && passage.destination_region() == destination.key()
                })
            })
    };
    let notice = frame.passage.and_then(|n| {
        let to = tbg_world_core::RegionId::new(n.destination_region_id)?;
        is_portal(frame.region_id, to).then_some((
            n.phase,
            n.destination_region_id,
            frame.passage_notice_seq,
        ))
    });
    let waiting_on_road = frame.status == ClientStatus::AwaitingBaseline
        && frame
            .arrival
            .is_some_and(|a| a.after_pending && a.from.is_some() && !is_portal(a.from, a.to));
    let cover = !waiting_on_road
        && matches!(
            frame.status,
            ClientStatus::Connecting
                | ClientStatus::AwaitingRegion
                | ClientStatus::AwaitingBaseline
        );
    tracker.cover = cover;
    let arrival = frame
        .arrival
        .filter(|a| a.from.is_none() || is_portal(a.from, a.to));
    let news = (notice.map(|n| n.2), arrival.map(|a| a.seq));
    if tracker.machine.rests(frame.status, news.0, news.1) {
        hold.0 = waiting_on_road;
        // Nobody is crossing: only the fire guard of the last crossing still runs down.
        if tracker.post_grace_s > 0.0 {
            tracker.post_grace_s = (tracker.post_grace_s - dt).max(0.0);
        }
        return;
    }
    let local = scene.avatars.values().find(|avatar| avatar.local);
    // Only a machine waiting for its destination asks whether the avatar is whole.
    let ready = tracker.machine.phase() == Phase::AwaitingDestination
        && scene.region == frame.region_id
        && local.is_some_and(|avatar| assembled(avatar.entity, &roots, &parts));
    let seen = Observed {
        status: frame.status,
        notice,
        arrival,
        local_in_scene: local.is_some(),
        local_ready: ready,
    };
    let leaving = tracker.machine.holds_scene();
    let before = tracker.machine.phase();
    tracker.machine.step(&seen, dt);
    let after = tracker.machine.phase();
    if let Some(stage) = sounds::entered(before, after) {
        sounds.push(stage, None);
    }
    if matches!(before, Phase::Materializing | Phase::Aborted)
        && matches!(after, Phase::Complete | Phase::Idle)
    {
        tracker.post_grace_s = POST_MATERIALIZE_FIRE_GUARD_S;
    } else if tracker.post_grace_s > 0.0 {
        tracker.post_grace_s = (tracker.post_grace_s - dt).max(0.0);
    }
    // The look follows the region the traveller stands in: the one being left until the
    // scene changes, then the one entered.
    let region = if leaving || tracker.machine.holds_scene() {
        scene.region
    } else {
        frame.region_id
    };
    let key = region
        .and_then(|id| catalog.0.region_by_id(id))
        .map_or("", |region| region.key());
    tracker.palette = dissolve::palette(gateway::biome(key));
    let holds = waiting_on_road || tracker.machine.holds_scene();
    if hold.0 != holds {
        hold.0 = holds;
    }
}

/// Run condition of [`attach`]: the local machine plays, or an effect is still on an avatar.
pub(super) fn effect_owed(tracker: Res<Tracker>, effects: Query<(), With<Transit>>) -> bool {
    tracker.machine.active() || !effects.is_empty()
}

/// Write the machine's progress onto the local avatar, and release every effect nothing drives
/// any more: the local one when the machine is done, and one left on an avatar that stopped
/// being the local traveller mid-effect (a dismount) or lost its bystander slot.
pub(super) fn attach(
    mut commands: Commands,
    tracker: Res<Tracker>,
    scene: Res<RegionScene>,
    transforms: Query<&Transform>,
    mut effects: Query<(Entity, &mut Transit), (Without<Departing>, Without<Arriving>)>,
) {
    let machine = &tracker.machine;
    let playing = machine.active() && machine.phase() != Phase::Complete;
    let local = scene
        .avatars
        .values()
        .find(|avatar| avatar.local)
        .map(|avatar| avatar.entity);
    let wanted = local.filter(|_| playing).map(|entity| {
        let charging = machine.phase() == Phase::Preparing;
        Transit {
            amount: if charging {
                machine.charge()
            } else {
                machine.amount()
            },
            charging,
            seed: machine.runs().wrapping_mul(0x9e37_79b9) >> 24,
            palette: tracker.palette,
            feet_y: transforms
                .get(entity)
                .map_or(0.0, |transform| transform.translation.y),
            release: false,
        }
    });
    let mut written = false;
    for (entity, mut fx) in &mut effects {
        match wanted {
            Some(wanted) if Some(entity) == local => {
                written = true;
                fx.set_if_neq(wanted);
            }
            _ if !fx.release => fx.release = true,
            _ => {}
        }
    }
    if !written && let (Some(entity), Some(wanted)) = (local, wanted) {
        commands.entity(entity).insert(wanted);
    }
}
