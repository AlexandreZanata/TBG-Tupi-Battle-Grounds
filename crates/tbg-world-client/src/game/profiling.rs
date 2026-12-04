//! Profiling hooks of the online client: when the view is ready, and a scripted walk (PERF01).

use bevy::prelude::*;

use crate::{
    assets::{AssetInstance, InstanceState},
    profile::{ProfileReady, ProfileRun, SessionSample},
};

use super::{
    ClientStatus, GameCatalog, GameFrame, Session,
    orders::{Order, Orders},
};

/// Eight headings, two seconds each: a closed loop around the start.
const HEADINGS: [(i8, i8); 8] = [
    (0, -1),
    (1, -1),
    (1, 0),
    (1, 1),
    (0, 1),
    (-1, 1),
    (-1, 0),
    (-1, -1),
];
const SECONDS_PER_HEADING: f32 = 2.0;

/// Movement keys replaced while a walking profile records.
#[derive(Resource, Default)]
pub(super) struct ScriptedWalk(pub(super) Option<(i8, i8)>);

/// Ready once the server view is active and every visible model has settled
/// (presented, or showing its documented placeholder).
pub(super) fn mark_ready(
    frame: Res<GameFrame>,
    instances: Query<&AssetInstance>,
    props: Res<crate::scenery::statics::StaticProps>,
    mut ready: ResMut<ProfileReady>,
) {
    ready.0 = frame.status == ClientStatus::Active
        && props.settled()
        && frame.entities.iter().any(|entity| entity.local)
        && !instances.is_empty()
        && instances.iter().all(|instance| {
            !matches!(
                instance.state,
                InstanceState::Loading | InstanceState::Spawning
            )
        });
}

pub(super) fn walk(
    time: Res<Time<Real>>,
    run: Res<ProfileRun>,
    frame: Res<GameFrame>,
    mut walk: ResMut<ScriptedWalk>,
) {
    let heading = run
        .orbit()
        .then(|| run.recording(time.elapsed_secs()))
        .flatten()
        .map(|elapsed| HEADINGS[(elapsed / SECONDS_PER_HEADING) as usize % HEADINGS.len()]);
    // The log shows the server-confirmed position at every turn, as evidence
    // that the walk really moved the avatar.
    if heading != walk.0
        && let Some(player) = frame.entities.iter().find(|entity| entity.local)
    {
        info!(
            "Profile walk {heading:?} at ({:.1}, {:.1}) m",
            player.x_cm / 100.0,
            player.z_cm / 100.0
        );
    }
    walk.0 = heading;
}

/// Record what the session really did while recording: connection, region and the
/// server-confirmed route. The scripted walk above is only the intention.
pub(super) fn observe(
    time: Res<Time<Real>>,
    frame: Res<GameFrame>,
    catalog: Res<GameCatalog>,
    mut run: ResMut<ProfileRun>,
) {
    let region_key = frame
        .region_id
        .and_then(|id| catalog.0.region_by_id(id))
        .map(|region| region.key());
    let position_cm = frame
        .entities
        .iter()
        .find(|entity| entity.local)
        .map(|entity| (entity.x_cm, entity.z_cm));
    run.observe_session(
        time.elapsed_secs(),
        &SessionSample {
            connected: frame.status == ClientStatus::Active,
            region_key,
            position_cm,
        },
    );
}

/// Engage the nearest farm creature whenever idle (scripted farming, ADR-0024).
#[derive(Resource, Default)]
pub(super) struct ScriptedFarm(pub(super) bool);

pub(super) fn farm(
    scripted: Res<ScriptedFarm>,
    frame: Res<GameFrame>,
    catalog: Res<GameCatalog>,
    mut session: ResMut<Session>,
    mut orders: ResMut<Orders>,
    mut last: Local<String>,
) {
    if let Order::Engage(key) = orders.order {
        let note = format!("engaged {key:?}, selected {:?}", session.sync.target());
        if *last != note {
            debug!("Scripted farm {note}");
            *last = note;
        }
    }
    if !scripted.0 || matches!(orders.order, Order::Engage(_)) {
        return;
    }
    let Some(local) = frame.entities.iter().find(|entity| entity.local) else {
        return;
    };
    let nearest = frame
        .entities
        .iter()
        .filter(|entity| {
            entity.life == tbg_world_protocol::EntityLife::Live
                && catalog
                    .0
                    .definition_id(entity.content_ref)
                    .is_some_and(|id| catalog.0.species(id.key).is_some())
        })
        .min_by(|a, b| {
            let distance =
                |e: &&super::RenderEntity| (e.x_cm - local.x_cm).hypot(e.z_cm - local.z_cm);
            distance(a).total_cmp(&distance(b))
        });
    if let Some(target) = nearest {
        let key = (target.id, target.generation);
        let now = session.clock.elapsed();
        session
            .sync
            .select_pointer_target(&catalog.0, Some(key), now);
        if session.sync.target() == Some(key) {
            orders.give(Order::Engage(key));
        } else {
            let note = format!(
                "could not target {key:?}: order {:?}, can act {}",
                orders.order,
                session.sync.can_act_now(now)
            );
            if *last != note {
                debug!("Scripted farm {note}");
                *last = note;
            }
        }
    } else if let Some(meadow) =
        farm_destination(&frame, &catalog).filter(|_| orders.order == Order::Idle)
    {
        debug!("Scripted farm walks toward the meadow");
        orders.give(Order::MoveTo(meadow));
    }
}

/// The meadow in the Outer Forest; elsewhere, the passage that leads there.
fn farm_destination(frame: &GameFrame, catalog: &GameCatalog) -> Option<tbg_world_core::Position> {
    let region = catalog.0.region_by_id(frame.region_id?)?;
    if let Some(territory) = region.territories().first() {
        return region.spawn_pad_position(territory.home_pad_key());
    }
    let trigger = region.passages().first()?.trigger();
    let (min, max) = (trigger.min(), trigger.max());
    Some(tbg_world_core::Position::new(
        (min.x_cm + max.x_cm) / 2,
        (min.z_cm + max.z_cm) / 2,
    ))
}

/// Dismount, walk a few meters, walk back and mount, in a loop (ADR-0027).
#[derive(Resource, Default)]
pub(super) struct ScriptedRide(pub(super) bool);

#[derive(Default)]
pub(super) struct RideScript {
    on_foot: Option<bool>,
    since: f32,
    walked: bool,
    asked: bool,
}

pub(super) fn ride(
    scripted: Res<ScriptedRide>,
    time: Res<Time>,
    frame: Res<GameFrame>,
    catalog: Res<GameCatalog>,
    mut orders: ResMut<Orders>,
    mut mounting: ResMut<super::mounting::Mounting>,
    mut script: Local<RideScript>,
) {
    if !scripted.0 {
        return;
    }
    let Some(local) = frame.entities.iter().find(|entity| entity.local) else {
        return;
    };
    let now = time.elapsed_secs();
    let on_foot = catalog
        .0
        .definition_id(local.content_ref)
        .is_some_and(|id| id.kind == tbg_world_core::content::DefinitionKind::Rider);
    if script.on_foot != Some(on_foot) {
        debug!("Scripted ride: on foot {on_foot}");
        *script = RideScript {
            on_foot: Some(on_foot),
            since: now,
            walked: false,
            asked: false,
        };
    }
    let elapsed = now - script.since;
    if local.action != 0 || script.asked {
        return;
    }
    if !on_foot && elapsed > 3.0 {
        mounting.requested = true;
        script.asked = true;
    } else if on_foot && !script.walked && elapsed > 1.5 {
        // Four meters ahead and to the right, then back to the mount.
        let point =
            tbg_world_core::Position::new((local.x_cm + 300.0) as i32, (local.z_cm + 300.0) as i32);
        orders.give(Order::MoveTo(point));
        script.walked = true;
    } else if on_foot && script.walked && elapsed > 6.0 && orders.order == Order::Idle {
        mounting.requested = true;
        script.asked = true;
    }
}
