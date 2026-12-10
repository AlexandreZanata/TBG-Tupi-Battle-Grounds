//! Ancestral Materialization (ADR-0061): travellers, mounts and gear dissolve into the gateway's
//! blue/cyan light, wait for the destination and condense out of it again.
//!
//! The effect is purely visual. The authority has already committed (or refused) every crossing
//! and admission before this module reads a byte: it watches the existing passage notices, the
//! region the session views and the local avatar, runs [`machine::Machine`], and swaps the
//! traveller's meshes (plus any equipped saddle, armor, seated rider and weapon) into dissolve
//! variants whose per-instance progress lives in the mesh tag. Nothing here is sent over the
//! wire; observers rebuild the same effect locally from the traveller's identity (`observers`).
//!
//! Every system but the driver's watch is gated on an effect existing, so a session in which
//! nobody crosses pays for one comparison a frame (performance rule F2).

mod apply;
#[cfg(not(target_arch = "wasm32"))]
mod capture;
pub(crate) mod dissolve;
mod drive;
pub(crate) mod machine;
mod observers;
mod sounds;
mod veil;
mod wisps;

use super::{scene, world_dressing};
use apply::Transit;
pub(in crate::game) use apply::Untouched;
use bevy::{pbr::MaterialPlugin, prelude::*};
use machine::Machine;
use observers::Settled;
pub(in crate::game) use observers::{Crossings, arrive, depart};
pub(in crate::game) use sounds::Sounds;
#[cfg(all(test, not(target_arch = "wasm32")))]
pub(in crate::game) use sounds::Stage;
use tbg_world_core::{RegionId, content::Catalog};

pub(super) fn is_portal(catalog: &Catalog, from: Option<RegionId>, to: RegionId) -> bool {
    from.and_then(|id| catalog.region_by_id(id))
        .zip(catalog.region_by_id(to))
        .is_some_and(|(source, destination)| {
            source.passages().iter().any(|passage| {
                passage.is_portal() && passage.destination_region() == destination.key()
            })
        })
}

pub(super) struct TransitPlugin;

impl Plugin for TransitPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins((
            MaterialPlugin::<dissolve::DissolveStd>::default(),
            MaterialPlugin::<crate::appearance::SkinTransitMaterial>::default(),
            MaterialPlugin::<crate::appearance::WearTransitMaterial>::default(),
            MaterialPlugin::<wisps::WispStd>::default(),
        ))
        .init_resource::<dissolve::Variants>()
        .init_resource::<Tracker>()
        .init_resource::<Hold>()
        .init_resource::<Settled>()
        .init_resource::<Sounds>()
        .add_systems(
            Update,
            (drive::observe, observers::settle)
                .before(scene::update)
                .before(world_dressing::update),
        )
        .add_systems(
            Update,
            (
                drive::attach.run_if(drive::effect_owed),
                observers::play.run_if(observers::watched),
                wisps::sync.run_if(wisps::owed),
                veil::update.run_if(veil::owed),
            )
                .chain()
                .after(scene::update),
        )
        .add_systems(
            PostUpdate,
            (
                (apply::apply, apply::release)
                    .chain()
                    .run_if(any_with_component::<Transit>),
                dissolve::forget.run_if(dissolve::stale),
            )
                .chain(),
        );
        #[cfg(not(target_arch = "wasm32"))]
        capture::install(app);
    }
}

/// The scene keeps the region being left while the traveller is still dissolving there.
#[derive(Resource, Default)]
pub(in crate::game) struct Hold(pub bool);

/// The local traveller's machine and the look its effect wears.
#[derive(Resource, Default)]
pub(in crate::game) struct Tracker {
    pub(super) machine: Machine,
    palette: u8,
    /// The session has no baseline of a region yet: the world behind is not worth showing.
    cover: bool,
    /// An uncovered road handoff keeps the camera and pointer in play while the old scene holds.
    road_wait: bool,
    /// Seconds left of the guard that keeps a click held through the crossing from firing the
    /// weapon the moment the traveller is whole again.
    pub(super) post_grace_s: f32,
}

impl Tracker {
    /// True while a portal crossing or login admission is actively running or awaiting baseline.
    pub(in crate::game) fn in_flight(&self) -> bool {
        self.cover || self.road_wait || self.machine.active()
    }

    /// True while active transit or the brief post-materialization guard must block weapon fire.
    pub(in crate::game) fn fire_suppressed(&self) -> bool {
        self.cover || self.machine.active() || self.post_grace_s > 0.0
    }
}
