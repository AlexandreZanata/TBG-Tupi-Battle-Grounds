//! Engage chases against fleeing passive prey and with the claw (ADR-0025, ADR-0049).

use std::sync::Arc;

use bevy::prelude::*;
use tbg_world_core::content::{ContentId, DefinitionKind};
use tbg_world_protocol::{EntityLife, EntityRow, ServerMsg};

use super::{Order, Orders};
use crate::game::{
    GameCatalog,
    bodies::{Bodies, Shape},
    sync::{
        ClientSync,
        tests::{fixture_catalog, ms, row, snapshot, start},
    },
};

const PREY: (u64, u64) = (2, 1);

fn capybara(catalog: &GameCatalog, x_cm: i32) -> EntityRow {
    let mut prey = row(PREY.0, PREY.1, x_cm);
    prey.content_ref = catalog
        .0
        .content_ref(ContentId {
            kind: DefinitionKind::Creature,
            key: "capybara",
        })
        .unwrap();
    prey
}

/// The explorer's mount with the claw armed: no weapon in hand (ADR-0049).
fn clawed_rider() -> EntityRow {
    EntityRow {
        weapon_id: tbg_world_core::NO_WEAPON,
        ..row(1, 1, 0)
    }
}

fn round_body(mouth_forward_m: f32, radius_m: f32) -> Shape {
    Shape {
        mouth_forward: mouth_forward_m,
        mouth_height: 0.5,
        front: radius_m,
        back: radius_m,
        half_width: radius_m,
        top: 1.0,
    }
}

/// A mouth 1 m ahead of the mount's center meets a 0.3 m capybara at 1.3 m, well inside the
/// server's 2.35 m reach (C012-I01: 180 cm plus both 40 cm half extents, less the margin).
fn bodies(prey_x_cm: i32) -> Bodies {
    let mut bodies = Bodies::default();
    bodies
        .by_key
        .insert((1, 1), (round_body(1.0, 0.5), 1.0, Vec3::ZERO, 0.0));
    let prey_at = Vec3::new(prey_x_cm as f32 / 100.0, 0.0, 0.0);
    bodies
        .by_key
        .insert(PREY, (round_body(0.3, 0.3), 1.0, prey_at, 0.0));
    bodies
}

fn engage() -> Orders {
    let mut orders = Orders::default();
    orders.give(Order::Engage(PREY));
    orders
}

fn hunt(catalog: &GameCatalog, rows: &[EntityRow]) -> ClientSync {
    let mut sync = start(&catalog.0, rows);
    sync.select_pointer_target(&catalog.0, Some(PREY), ms(0));
    sync
}

#[test]
fn adr0049_a_claw_chase_closes_until_the_bite_can_land() {
    let catalog = GameCatalog(Arc::new(fixture_catalog()));
    // At 2 m the server would accept a strike, but the mouth cannot touch the capybara yet.
    let far = hunt(&catalog, &[clawed_rider(), capybara(&catalog, 200)]);
    let mut orders = engage();
    assert_eq!(
        orders.strike_target(&far, &catalog, &bodies(200)),
        None,
        "no bite lands from 2 m"
    );
    assert_ne!(
        orders.steering(&far, &catalog, &bodies(200)),
        (0, 0),
        "the claw keeps closing instead of standing beyond its bite"
    );
    // Where the chase stops (just short of the 1.3 m touch), the bite lands.
    let near = hunt(&catalog, &[clawed_rider(), capybara(&catalog, 120)]);
    let mut orders = engage();
    assert_eq!(orders.steering(&near, &catalog, &bodies(120)), (0, 0));
    assert_eq!(
        orders.strike_target(&near, &catalog, &bodies(120)),
        Some(PREY)
    );
    assert_eq!(orders.order, Order::Engage(PREY));
}

#[test]
fn adr0025_a_chase_stays_on_a_passive_animal_walking_home() {
    let catalog = GameCatalog(Arc::new(fixture_catalog()));
    let mut sync = hunt(&catalog, &[clawed_rider(), capybara(&catalog, 600)]);
    let mut orders = engage();
    assert_ne!(orders.steering(&sync, &catalog, &bodies(600)), (0, 0));
    // The frightened capybara turns home: the authority still accepts strikes and shots on it.
    let returning = EntityRow {
        life: EntityLife::Returning,
        ..capybara(&catalog, 600)
    };
    sync.receive(
        &catalog.0,
        ServerMsg::Snapshot(snapshot(1, 2, 1, &[clawed_rider(), returning])),
        ms(50),
    )
    .unwrap();
    assert_eq!(sync.target(), Some(PREY), "the selection survives");
    assert_ne!(
        orders.steering(&sync, &catalog, &bodies(600)),
        (0, 0),
        "the chase goes on"
    );
    assert_eq!(orders.order, Order::Engage(PREY));
}
