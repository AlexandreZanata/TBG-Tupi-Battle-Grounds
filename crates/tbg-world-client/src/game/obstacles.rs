//! Living bodies in the current view as navigation obstacles (ADR-0025,
//! ADR-0026, ADR-0044).
//!
//! Under Dynamic Body Contact the server resolves every living body's contact, so
//! every visible body (other explorers on foot or mounted, parked mounts, service
//! NPCs, fauna and the creature) is a yielding obstacle made of its catalog contact
//! capsules: the pilot prices it as a cost and never treats it as a permanent wall.
//! A legacy catalog keeps the rigid animal boxes the server blocks (MOTION08).

use tbg_world_core::{
    Position,
    content::{Catalog, ContactMode},
    navigation::Body,
};
use tbg_world_protocol::{EntityLife, EntityRow};

use super::sync::{ClientSync, decode_facing};

type EntityKey = (u64, u64);

/// Every visible, living body except the local character and `except`
/// (the engaged target, which the order means to reach).
pub(super) fn living_bodies(
    sync: &ClientSync,
    catalog: &Catalog,
    except: Option<EntityKey>,
) -> Vec<Body> {
    let local = sync.local_key();
    let dynamic = catalog
        .physics()
        .is_some_and(|physics| physics.contact().mode == ContactMode::Dynamic);
    sync.rows()
        .filter(|row| row.life != EntityLife::Defeated)
        .filter(|row| {
            let key = Some((row.entity_id, row.entity_generation));
            key != local && key != except
        })
        .filter_map(|row| {
            if dynamic {
                contact_body(catalog, &row)
            } else {
                animal_box(catalog, &row)
            }
        })
        .collect()
}

/// The row's ADR-0044 contact volume; the catalog validates full coverage.
fn contact_body(catalog: &Catalog, row: &EntityRow) -> Option<Body> {
    let key = catalog.definition_id(row.content_ref)?.key;
    let profile = catalog.physics()?.profile(key)?;
    Some(Body::contact(
        &profile.body,
        Position::new(row.x_cm, row.z_cm),
        decode_facing(row.facing)?,
    ))
}

/// The legacy rigid box of an animal (species or the creature).
fn animal_box(catalog: &Catalog, row: &EntityRow) -> Option<Body> {
    let id = catalog.definition_id(row.content_ref)?;
    let (length, width) = match catalog.species(id.key) {
        Some((_, species)) => (species.body_half_length_cm(), species.body_half_width_cm()),
        None if id.key == catalog.creature().key() => {
            let extent = catalog.creature().footprint_half_extent_cm();
            (extent, extent)
        }
        None => return None,
    };
    Some(Body::new(
        Position::new(row.x_cm, row.z_cm),
        length,
        width,
        row.facing,
    ))
}
