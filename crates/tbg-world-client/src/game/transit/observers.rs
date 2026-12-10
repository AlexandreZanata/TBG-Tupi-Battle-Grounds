//! What bystanders see of someone else's crossing (ADR-0061).
//!
//! No effect data travels over the wire. The authority already tells every client when an
//! explorer leaves a region (their row disappears) and when one appears; a bystander recognises
//! a crossing from where that happens. A remote traveller whose avatar vanishes beside a
//! gateway's trigger dissolves in place before it is removed, and one that appears beside an
//! arrival pad condenses out of light. The effect is rebuilt locally from the avatar's identity,
//! so every observer draws the same noise but nothing about it is ever sent or trusted.
//!
//! The inference is deliberately loose: an explorer who logs out beside a gateway, or logs in
//! on an arrival pad, plays the same light. It never invents a traveller and never keeps one.

use bevy::{ecs::system::SystemParam, prelude::*};
use tbg_world_core::RegionId;

use super::{
    Hold,
    apply::Transit,
    dissolve,
    machine::{DISSOLVE_S, MATERIALIZE_S},
    sounds::{Sounds, Stage},
};
use crate::game::{ClientStatus, GameCatalog, GameFrame, gateway, scene::RegionScene};

/// How far from a gateway's trigger or an arrival pad an explorer still counts as using it.
const NEAR_M: f32 = 4.0;
/// A newly viewed region is let settle before arrivals in it count as crossings: everyone
/// already standing in it appears at once.
const SETTLE_S: f32 = 2.0;
/// Longest a ghost lingers before it is removed regardless.
const GHOST_MAX_S: f32 = DISSOLVE_S + 0.4;
/// Most bystander effects drawn at once (performance rules F7 and F9): each is a set of
/// material variants and a mote cloud. A caravan beyond this simply appears or vanishes.
const MOST_WATCHED: usize = 6;

/// A remote traveller whose row has gone: dissolving where it stood, then removed.
#[derive(Component)]
pub(in crate::game) struct Departing {
    clock: f32,
    region: Option<RegionId>,
    sounded: bool,
}

impl Departing {
    #[cfg(not(target_arch = "wasm32"))]
    pub(super) fn clock(&self) -> f32 {
        self.clock
    }
}

/// A remote traveller that just appeared beside an arrival pad: condensing out of light.
#[derive(Component)]
pub(in crate::game) struct Arriving {
    clock: f32,
    sounded: bool,
}

impl Arriving {
    #[cfg(not(target_arch = "wasm32"))]
    pub(super) fn clock(&self) -> f32 {
        self.clock
    }
}

/// How long the region now viewed has been shown, and where travellers are set down in it.
#[derive(Resource, Default)]
pub(in crate::game) struct Settled {
    seq: u64,
    region: Option<RegionId>,
    since: f32,
    /// Arrival pads of `region`, found once when it begins.
    pads: Vec<Vec2>,
}

impl Settled {
    /// The region has been viewed long enough that new rows are arrivals, not a first snapshot.
    fn ready(&self) -> bool {
        self.since >= SETTLE_S
    }
}

/// Runs before the scene syncs its avatars, so a region that just began, a resync or a lost
/// connection is never read as a crowd of crossings.
pub(super) fn settle(
    time: Res<Time>,
    frame: Res<GameFrame>,
    catalog: Res<GameCatalog>,
    mut settled: ResMut<Settled>,
) {
    let seq = frame.arrival.map_or(0, |arrival| arrival.seq);
    if seq != settled.seq || frame.region_id != settled.region {
        *settled = Settled {
            seq,
            region: frame.region_id,
            since: 0.0,
            pads: frame
                .region_id
                .map(|region| arrival_pads(&catalog, region))
                .unwrap_or_default(),
        };
    } else if frame.status != ClientStatus::Active {
        if settled.since != 0.0 {
            settled.since = 0.0;
        }
    } else if !settled.ready() {
        settled.since += time.delta_secs();
    }
}

/// What the scene asks while it syncs avatars: whether it must keep the region being left, and
/// whether a remote traveller's row vanished or appeared at a gateway.
#[derive(SystemParam)]
pub(in crate::game) struct Crossings<'w, 's> {
    hold: Res<'w, Hold>,
    settled: Res<'w, Settled>,
    gates: gateway::Gates<'w, 's>,
}

impl Crossings<'_, '_> {
    /// The local traveller is still dissolving in the region being left.
    pub(in crate::game) fn holds_scene(&self) -> bool {
        self.hold.0
    }

    /// A row that vanished at `at` (world x, z) stepped into a gateway's trigger.
    pub(in crate::game) fn left_by_gateway(&self, at: Vec2) -> bool {
        self.settled.ready() && self.gates.near_trigger(at, NEAR_M)
    }

    /// A row that appeared at `at` (world x, z) was set down on an arrival pad.
    pub(in crate::game) fn came_by_gateway(&self, at: Vec2) -> bool {
        self.settled.ready()
            && self
                .settled
                .pads
                .iter()
                .any(|pad| pad.distance(at) <= NEAR_M)
    }
}

/// Keep `root` (already dropped from the scene's avatars) to dissolve where it stood.
pub(in crate::game) fn depart(commands: &mut Commands, root: Entity, region: Option<RegionId>) {
    commands
        .entity(root)
        .remove::<Arriving>()
        .insert(Departing {
            clock: 0.0,
            region,
            sounded: false,
        });
}

pub(in crate::game) fn arrive(commands: &mut Commands, root: Entity) {
    commands.entity(root).insert(Arriving {
        clock: 0.0,
        sounded: false,
    });
}

/// Arrival pads of a region: where each passage into it sets travellers down.
fn arrival_pads(catalog: &GameCatalog, region: RegionId) -> Vec<Vec2> {
    let Some(here) = catalog.0.region_by_id(region) else {
        return Vec::new();
    };
    let mut pads = Vec::new();
    for other in catalog.0.regions() {
        for passage in other.passages() {
            if passage.is_portal()
                && catalog.0.region_id(passage.destination_region()) == Some(region)
                && let Some(pad) = here.spawn_pad_position(passage.destination_pad())
            {
                pads.push(Vec2::new(pad.x_cm as f32, pad.z_cm as f32) * 0.01);
            }
        }
    }
    pads
}

fn palette_of(catalog: &GameCatalog, region: Option<RegionId>) -> u8 {
    let key = region
        .and_then(|id| catalog.0.region_by_id(id))
        .map_or("", |region| region.key());
    dissolve::palette(gateway::biome(key))
}

/// Run condition of [`play`]: a bystander effect exists.
pub(super) fn watched(effects: Query<(), Or<(With<Departing>, With<Arriving>)>>) -> bool {
    !effects.is_empty()
}

/// Write `wanted` onto `entity`'s effect, only when it differs from what is there.
fn show(commands: &mut Commands, entity: Entity, current: Option<Mut<Transit>>, wanted: Transit) {
    match current {
        Some(mut current) => {
            current.set_if_neq(wanted);
        }
        None => {
            commands.entity(entity).insert(wanted);
        }
    }
}

#[allow(clippy::type_complexity)]
pub(super) fn play(
    mut commands: Commands,
    time: Res<Time>,
    catalog: Res<GameCatalog>,
    scene: Res<RegionScene>,
    mut sounds: ResMut<Sounds>,
    mut departing: Query<(
        Entity,
        &mut Departing,
        &GlobalTransform,
        Option<&mut Transit>,
    )>,
    mut arriving: Query<
        (
            Entity,
            &mut Arriving,
            &GlobalTransform,
            Option<&mut Transit>,
        ),
        Without<Departing>,
    >,
) {
    let dt = time.delta_secs();
    let palette = palette_of(&catalog, scene.region);
    let seed = |entity: Entity| entity.index_u32().wrapping_mul(0x9e37_79b9) >> 24;
    let mut shown = 0;
    for (entity, mut ghost, global, current) in &mut departing {
        ghost.clock += dt;
        shown += 1;
        // The scene moved on to another region: nothing of this one may linger in it.
        if ghost.clock >= GHOST_MAX_S || ghost.region != scene.region || shown > MOST_WATCHED {
            commands.entity(entity).despawn();
            continue;
        }
        if !ghost.sounded {
            ghost.sounded = true;
            sounds.push(Stage::Dissolve, Some(global.translation().xz()));
        }
        let wanted = Transit {
            amount: (ghost.clock / DISSOLVE_S).clamp(0.0, 1.0),
            charging: false,
            seed: seed(entity),
            palette,
            feet_y: global.translation().y,
            release: false,
        };
        show(&mut commands, entity, current, wanted);
    }
    for (entity, mut fresh, global, current) in &mut arriving {
        shown += 1;
        if shown > MOST_WATCHED {
            // Over the cap the traveller is simply there; the driver releases any effect begun.
            commands.entity(entity).remove::<Arriving>();
            continue;
        }
        fresh.clock += dt;
        if !fresh.sounded {
            fresh.sounded = true;
            sounds.push(Stage::Materialize, Some(global.translation().xz()));
        }
        let done = fresh.clock >= MATERIALIZE_S;
        let wanted = Transit {
            amount: (1.0 - fresh.clock / MATERIALIZE_S).clamp(0.0, 1.0),
            charging: false,
            seed: seed(entity),
            palette,
            feet_y: global.translation().y,
            release: done,
        };
        show(&mut commands, entity, current, wanted);
        if done {
            commands.entity(entity).remove::<Arriving>();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_region_settles_before_new_rows_count_as_arrivals() {
        let mut settled = Settled::default();
        assert!(!settled.ready());
        settled.since = SETTLE_S - 0.01;
        assert!(!settled.ready());
        settled.since = SETTLE_S;
        assert!(settled.ready());
    }

    #[test]
    fn only_portals_produce_materialization_pads() {
        let catalog = GameCatalog(std::sync::Arc::new(crate::game::catalog::load().unwrap()));
        let mut pads = 0;
        for region in catalog.0.regions() {
            let id = catalog.0.region_id(region.key()).unwrap();
            let found = arrival_pads(&catalog, id);
            let entering = catalog
                .0
                .regions()
                .iter()
                .flat_map(|other| other.passages())
                .filter(|passage| {
                    passage.is_portal() && passage.destination_region() == region.key()
                })
                .count();
            assert_eq!(found.len(), entering, "{}", region.key());
            pads += found.len();
        }
        assert!(pads > 0);
    }
}
