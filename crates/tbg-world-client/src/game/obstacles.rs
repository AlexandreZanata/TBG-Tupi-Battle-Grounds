//! Animal bodies in the current view as navigation obstacles (ADR-0025,
//! ADR-0026). The server lets characters pass through animals; the pilot
//! plans around these bodies so orders look natural.

use tbg_world_core::{Position, content::Catalog, navigation::Body};
use tbg_world_protocol::EntityLife;

use super::sync::ClientSync;

type EntityKey = (u64, u64);

/// Every visible, living animal except the local character and `except`
/// (the engaged target, which the order means to reach).
pub(super) fn animal_bodies(
    sync: &ClientSync,
    catalog: &Catalog,
    except: Option<EntityKey>,
) -> Vec<Body> {
    let local = sync.local_key();
    sync.rows()
        .filter(|row| row.life != EntityLife::Defeated)
        .filter(|row| {
            let key = Some((row.entity_id, row.entity_generation));
            key != local && key != except
        })
        .filter_map(|row| {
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
        })
        .collect()
}
