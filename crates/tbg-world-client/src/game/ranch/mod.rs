//! Grand Frontier Ranch presentation (ADR-0051, ADR-0052): the listed individuals standing in
//! their exhibit slots, decorative workers on their authored rounds, the exhibit inspection
//! card and the commerce counter.
//!
//! The bodies in the pens are drawn from the authority's public stock board and exist only on
//! the client: they cannot be attacked, pushed, captured or targeted and give no experience or
//! loot. Only the counter sends intentions, and the authority decides every purchase.

mod exhibits;
mod hands;
mod inspect;
mod roam;
mod rounds;
mod site;
pub(in crate::game) mod stock;
mod trade;

use bevy::prelude::*;
use tbg_world_core::RegionId;

use super::{ClientStatus, GameCatalog, GameFrame, settings::quality::Detail};

pub(super) use exhibits::update as exhibits;
pub(super) use hands::update as hands;
pub(in crate::game) use inspect::{family_name, family_portrait};
pub(super) use inspect::{paint as inspect_card, route as inspect, setup as inspect_setup};
pub(super) use trade::{setup as trade_setup, update as trade};

/// The ranch of the region the explorer stands in, rebuilt when the region changes.
#[derive(Resource, Default)]
pub(in crate::game) struct Ranch {
    region: Option<RegionId>,
    site: Option<site::Site>,
}

pub(super) fn refresh(frame: Res<GameFrame>, catalog: Res<GameCatalog>, mut ranch: ResMut<Ranch>) {
    let region = frame
        .region_id
        .filter(|_| frame.status == ClientStatus::Active);
    if region == ranch.region {
        return;
    }
    ranch.region = region;
    ranch.site = region
        .and_then(|id| catalog.0.region_by_id(id))
        .and_then(site::site);
}

/// The local explorer's ground position in metres.
fn explorer(frame: &GameFrame) -> Option<Vec2> {
    frame
        .entities
        .iter()
        .find(|e| e.local)
        .map(|p| Vec2::new(p.x_cm, p.z_cm) * 0.01)
}

/// Most animals and workers drawn at once for a graphics profile.
fn caps(detail: Detail) -> (usize, usize) {
    match detail {
        Detail::Low => (3, 2),
        Detail::Medium => (5, 3),
        Detail::High => (7, 5),
        Detail::Ultra => (9, 5),
    }
}
