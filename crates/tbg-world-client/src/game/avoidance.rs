//! Steering around animal bodies (ADR-0025). The server lets characters
//! pass through animals, so the client steers its own orders around them:
//! when the next step would put the character's body inside an animal's
//! oriented box, the first free heading 30, 60 or 90 degrees to either
//! side is taken instead. Movement keys are never altered.

use tbg_world_core::{Direction, Position, content::Catalog};
use tbg_world_protocol::{EntityLife, EntityRow};

use super::sync::ClientSync;

/// Extra clearance kept between the character and an animal body.
const CLEARANCE_CM: f32 = 12.0;
const TURNS_DEG: [f32; 6] = [30.0, -30.0, 60.0, -60.0, 90.0, -90.0];

/// An animal's oriented body: center, half length, half width and facing.
struct Body {
    center: (f32, f32),
    half_length: f32,
    half_width: f32,
    yaw: f32,
}

impl Body {
    fn of(catalog: &Catalog, row: &EntityRow) -> Option<Self> {
        let id = catalog.definition_id(row.content_ref)?;
        let (half_length, half_width) = match catalog.species(id.key) {
            Some((_, species)) => (
                species.body_half_length_cm() as f32,
                species.body_half_width_cm() as f32,
            ),
            None if id.key == catalog.creature().key() => {
                let extent = catalog.creature().footprint_half_extent_cm() as f32;
                (extent, extent)
            }
            None => return None,
        };
        Some(Self {
            center: (row.x_cm as f32, row.z_cm as f32),
            half_length,
            half_width,
            yaw: f32::from(row.facing) * std::f32::consts::FRAC_PI_4,
        })
    }

    /// Whether a circle at `at` with `radius` touches the box.
    fn touches(&self, at: (f32, f32), radius: f32) -> bool {
        let (dx, dz) = (at.0 - self.center.0, at.1 - self.center.1);
        let (sin, cos) = self.yaw.sin_cos();
        // Local axes: forward (sin, cos) and side (cos, -sin).
        let along = dx * sin + dz * cos;
        let across = dx * cos - dz * sin;
        let near_along = along.clamp(-self.half_length, self.half_length);
        let near_across = across.clamp(-self.half_width, self.half_width);
        let (gap_a, gap_c) = (along - near_along, across - near_across);
        gap_a * gap_a + gap_c * gap_c <= radius * radius
    }
}

/// The steering vector, turned aside when it would walk into an animal.
pub(super) fn steer(
    sync: &ClientSync,
    catalog: &Catalog,
    from: Position,
    radius_cm: i32,
    step_cm: i32,
    wanted: (i8, i8),
) -> (i8, i8) {
    if wanted == (0, 0) {
        return wanted;
    }
    let local = sync.local_key();
    let bodies: Vec<Body> = sync
        .rows()
        .filter(|row| {
            row.life != EntityLife::Defeated
                && Some((row.entity_id, row.entity_generation)) != local
        })
        .filter_map(|row| Body::of(catalog, &row))
        .collect();
    let at = (from.x_cm as f32, from.z_cm as f32);
    let radius = radius_cm as f32 + CLEARANCE_CM;
    let blocked = |heading: f32| {
        let next = (
            at.0 + heading.sin() * step_cm as f32 * 2.0,
            at.1 + heading.cos() * step_cm as f32 * 2.0,
        );
        bodies.iter().any(|body| body.touches(next, radius))
    };
    // Already touching (an animal walked into us): do not trap the character.
    if bodies.iter().any(|body| body.touches(at, radius)) {
        return wanted;
    }
    let heading = f32::from(wanted.0).atan2(f32::from(wanted.1));
    if !blocked(heading) {
        return wanted;
    }
    TURNS_DEG
        .iter()
        .map(|turn| heading + turn.to_radians())
        .find(|heading| !blocked(*heading))
        .map_or((0, 0), |heading| {
            let target = Position::new(
                from.x_cm + (heading.sin() * 1000.0) as i32,
                from.z_cm + (heading.cos() * 1000.0) as i32,
            );
            Direction::toward(from, target).components()
        })
}
