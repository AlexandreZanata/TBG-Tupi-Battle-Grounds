//! F8 body collision diagnostic overlay: renders authoritative server colliders,
//! margin rings, fauna oriented boxes, colossal spine capsules, client pilot inflation,
//! navigation waypoints, prediction drift, and visual bone footprints over the 3D models.
//! Under ADR-0044 Dynamic Body Contact it draws every body's contact capsules (the
//! authoritative contact volume) and the pilot's yielding cost band instead of the
//! legacy blocking boxes. Diagnostic-only: reads live state without altering movement,
//! prediction, or rules.

use std::f32::consts::FRAC_PI_2;

use bevy::prelude::*;
use tbg_world_core::{
    BODY_MARGIN_CM, Position,
    contact::{BodyShape, separation},
    content::{Catalog, ContactMode, DefinitionKind},
};
use tbg_world_protocol::EntityLife;

use super::{
    GameCatalog, GameFrame, Session, bodies::Bodies, catalog::footprint, orders::Orders,
    sync::decode_facing,
};

/// Space kept around fauna bodies by the client `Pilot` (`navigation/pilot.rs::BODY_CLEARANCE_CM`).
pub(super) const PILOT_BODY_CLEARANCE_CM: i32 = 12;
/// Separation between fauna oriented boxes (`region/fauna/state.rs::BODY_GAP_CM`).
pub(super) const FAUNA_BODY_GAP_CM: i32 = 10;

const CM_TO_M: f32 = 0.01;
const RING_LOW_Y: f32 = 0.05;
const RING_HIGH_Y: f32 = 0.55;

#[derive(Clone, Copy, Debug)]
pub(super) struct BlockerReadout {
    pub target_key: (u64, u64),
    /// Center distance from the locally predicted pose (what the player sees).
    pub center_dist_cm: i32,
    /// Center distance from the last authoritative pose; differs while prediction runs ahead.
    pub server_center_cm: Option<i32>,
    pub server_block_cm: i32,
    pub visual_touch_cm: Option<i32>,
    pub surface_gap_cm: Option<i32>,
    /// ADR-0044: edge-to-edge gap between the two contact volumes.
    pub contact_gap_cm: Option<i32>,
    pub prediction_drift_cm: i32,
    pub local_radius_cm: i32,
    pub local_step_cm: i32,
}

/// Forward and left unit vectors on the XZ plane for C007 yaw (`facing * PI/4`).
pub(super) fn yaw_axes(yaw: f32) -> (Vec3, Vec3) {
    let (sin, cos) = yaw.sin_cos();
    (Vec3::new(sin, 0.0, cos), Vec3::new(cos, 0.0, -sin))
}

/// Five closed XZ corners of an oriented rectangle centered at `center`.
pub(super) fn oriented_box_corners(
    center: Vec3,
    half_len_m: f32,
    half_wid_m: f32,
    yaw: f32,
) -> [Vec3; 5] {
    let (fwd, left) = yaw_axes(yaw);
    let fl = center + fwd * half_len_m + left * half_wid_m;
    let fr = center + fwd * half_len_m - left * half_wid_m;
    let br = center - fwd * half_len_m - left * half_wid_m;
    let bl = center - fwd * half_len_m + left * half_wid_m;
    [fl, fr, br, bl, fl]
}

/// Closed stadium/capsule perimeter in XZ along `yaw` (`half_span_m` = straight half-axis, `r_m` = cap radius).
pub(super) fn stadium_outline(
    center: Vec3,
    half_span_m: f32,
    r_m: f32,
    yaw: f32,
    arc_steps: usize,
) -> Vec<Vec3> {
    let (fwd, left) = yaw_axes(yaw);
    let steps = arc_steps.max(4);
    let mut pts = Vec::with_capacity((steps + 1) * 2 + 1);
    let front_c = center + fwd * half_span_m;
    for i in 0..=steps {
        let a = std::f32::consts::PI * (i as f32 / steps as f32);
        pts.push(front_c + left * (r_m * a.cos()) + fwd * (r_m * a.sin()));
    }
    let back_c = center - fwd * half_span_m;
    for i in 0..=steps {
        let a = std::f32::consts::PI + std::f32::consts::PI * (i as f32 / steps as f32);
        pts.push(back_c + left * (r_m * a.cos()) + fwd * (r_m * a.sin()));
    }
    if let Some(&first) = pts.first() {
        pts.push(first);
    }
    pts
}

/// The catalog contact volume of a definition, when Dynamic Body Contact is active.
fn contact_shape(catalog: &Catalog, content_ref: u16) -> Option<BodyShape> {
    let physics = catalog
        .physics()
        .filter(|physics| physics.contact().mode == ContactMode::Dynamic)?;
    let key = catalog.definition_id(content_ref)?.key;
    Some(physics.profile(key)?.body)
}

/// The nearest of the eight C007 facings to a shown yaw.
fn facing_of(yaw: f32) -> Option<tbg_world_core::Facing> {
    let eighth = (yaw / std::f32::consts::FRAC_PI_4).round() as i32;
    decode_facing(eighth.rem_euclid(8) as u8)
}

/// Each capsule of a contact volume as two stadium rings, low and high.
fn draw_capsules(
    gizmos: &mut Gizmos,
    pos: Vec3,
    shape: &BodyShape,
    grow_m: f32,
    yaw: f32,
    color: Color,
) {
    let (fwd, _) = yaw_axes(yaw);
    for capsule in shape.capsules() {
        let mid = (capsule.from_cm + capsule.to_cm) as f32 * 0.5 * CM_TO_M;
        let half_span = (capsule.to_cm - capsule.from_cm) as f32 * 0.5 * CM_TO_M;
        let radius = capsule.radius_cm as f32 * CM_TO_M + grow_m;
        let rings: &[f32] = if grow_m > 0.0 {
            &[0.13]
        } else {
            &[0.08, RING_HIGH_Y]
        };
        for &y in rings {
            let center = Vec3::new(pos.x, y, pos.z) + fwd * mid;
            gizmos.linestrip(stadium_outline(center, half_span, radius, yaw, 10), color);
        }
    }
}

fn draw_cylinder_wire(gizmos: &mut Gizmos, center_xz: Vec2, radius_m: f32, color: Color) {
    let low = Vec3::new(center_xz.x, RING_LOW_Y, center_xz.y);
    let high = Vec3::new(center_xz.x, RING_HIGH_Y, center_xz.y);
    let rot = Quat::from_rotation_x(FRAC_PI_2);
    gizmos.circle(Isometry3d::new(low, rot), radius_m, color);
    gizmos.circle(Isometry3d::new(high, rot), radius_m, color);
    for (dx, dz) in [(1.0, 0.0), (-1.0, 0.0), (0.0, 1.0), (0.0, -1.0)] {
        let off = Vec3::new(dx * radius_m, 0.0, dz * radius_m);
        gizmos.line(low + off, high + off, color);
    }
}

fn draw_body_ellipse(
    gizmos: &mut Gizmos,
    pos: Vec3,
    front: f32,
    back: f32,
    half_width: f32,
    yaw: f32,
    color: Color,
) {
    let (fwd, left) = yaw_axes(yaw);
    let segments = 24;
    let mut pts = Vec::with_capacity(segments + 1);
    for i in 0..=segments {
        let a = std::f32::consts::TAU * (i as f32 / segments as f32);
        let (s, c) = a.sin_cos();
        let along = if c >= 0.0 { front * c } else { back * c };
        pts.push(pos + fwd * along + left * (half_width * s));
    }
    gizmos.linestrip(pts, color);
}

pub(super) fn draw(
    gizmos: &mut Gizmos,
    frame: &GameFrame,
    catalog: &GameCatalog,
    session: &Session,
    orders: &Orders,
    bodies: &Bodies,
) -> Option<BlockerReadout> {
    let (_, profile) = session.sync.movement_context(&catalog.0)?;
    let local_radius_cm = profile.half_extent_cm();
    let local_step_cm = profile.step_cm();
    let pilot_inflate_cm = local_radius_cm + local_step_cm + PILOT_BODY_CLEARANCE_CM;
    let baseline = session.sync.local_baseline_position();

    let mut local_pos_cm: Option<(i32, i32)> = None;
    let mut local_key: Option<(u64, u64)> = None;
    let mut drift_cm = 0;

    for entity in &frame.entities {
        let pos = Vec3::new(entity.draw_x_cm * CM_TO_M, 0.0, entity.draw_z_cm * CM_TO_M);
        let radius_cm = footprint(&catalog.0, entity.content_ref).unwrap_or(35);
        let radius_m = radius_cm as f32 * CM_TO_M;
        let kind = catalog.0.definition_id(entity.content_ref);
        let is_creature = kind.is_some_and(|id| id.kind == DefinitionKind::Creature);
        let is_parked = entity.life == EntityLife::Parked;

        // 1. Authoritative body cylinder + 4 cm BODY_MARGIN_CM ring.
        let body_color = if entity.local {
            Color::srgb(0.18, 0.96, 0.90)
        } else if is_parked {
            Color::srgb(0.98, 0.78, 0.25)
        } else if is_creature {
            Color::srgb(0.96, 0.34, 0.26)
        } else {
            Color::srgb(0.38, 0.78, 1.0)
        };
        draw_cylinder_wire(gizmos, Vec2::new(pos.x, pos.z), radius_m, body_color);

        let margin_m = (radius_cm + BODY_MARGIN_CM) as f32 * CM_TO_M;
        gizmos.circle(
            Isometry3d::new(
                Vec3::new(pos.x, 0.07, pos.z),
                Quat::from_rotation_x(FRAC_PI_2),
            ),
            margin_m,
            Color::srgba(1.0, 0.68, 0.14, 0.85),
        );

        // 2. Local prediction vs authoritative baseline drift.
        if entity.local {
            local_key = Some((entity.id, entity.generation));
            local_pos_cm = Some((entity.x_cm.round() as i32, entity.z_cm.round() as i32));
            if let Some(Position { x_cm, z_cm }) = baseline {
                let pred_x = entity.x_cm.round() as i32;
                let pred_z = entity.z_cm.round() as i32;
                drift_cm = (((pred_x - x_cm) as f32).hypot((pred_z - z_cm) as f32)).round() as i32;
                if drift_cm > 0 {
                    let b_pos = Vec3::new(x_cm as f32 * CM_TO_M, 0.16, z_cm as f32 * CM_TO_M);
                    let p_pos = Vec3::new(entity.x_cm * CM_TO_M, 0.16, entity.z_cm * CM_TO_M);
                    gizmos.circle(
                        Isometry3d::new(b_pos, Quat::from_rotation_x(FRAC_PI_2)),
                        radius_m,
                        Color::srgb(1.0, 1.0, 1.0),
                    );
                    gizmos.line(b_pos, p_pos, Color::srgb(1.0, 0.18, 0.86));
                }
            }
        }

        // 3. Visual bone-based silhouette measured on the 3D rig (green on ground).
        if let Some((shape, scale, shown, yaw)) = bodies.by_key.get(&(entity.id, entity.generation))
        {
            let s = shape.scaled(*scale);
            draw_body_ellipse(
                gizmos,
                Vec3::new(shown.x, 0.03, shown.z),
                s.front,
                s.back,
                s.half_width,
                *yaw,
                Color::srgb(0.28, 0.95, 0.34),
            );
        }

        // 4a. ADR-0044 contact capsules (authoritative contact volume) and the pilot's
        // yielding cost band around them.
        if entity.life != EntityLife::Defeated
            && let Some(shape) = contact_shape(&catalog.0, entity.content_ref)
        {
            draw_capsules(
                gizmos,
                pos,
                &shape,
                0.0,
                entity.facing_radians,
                Color::srgb(1.0, 0.9, 0.62),
            );
            if !entity.local {
                draw_capsules(
                    gizmos,
                    pos,
                    &shape,
                    pilot_inflate_cm as f32 * CM_TO_M,
                    entity.facing_radians,
                    Color::srgba(0.76, 0.34, 0.98, 0.55),
                );
            }
            continue;
        }

        // 4. Fauna oriented BodyBox, colossal spine capsule, and Pilot inflated obstacle.
        if is_creature
            && entity.life != EntityLife::Defeated
            && let Some(id) = kind
            && let Some((_, species)) = catalog.0.species(id.key)
        {
            let half_l = species.body_half_length_cm() as f32 * CM_TO_M;
            let half_w = species.body_half_width_cm() as f32 * CM_TO_M;
            gizmos.linestrip(
                oriented_box_corners(
                    Vec3::new(pos.x, 0.11, pos.z),
                    half_l,
                    half_w,
                    entity.facing_radians,
                ),
                Color::srgb(0.98, 0.92, 0.20),
            );
            let gap_m = FAUNA_BODY_GAP_CM as f32 * CM_TO_M;
            gizmos.linestrip(
                oriented_box_corners(
                    Vec3::new(pos.x, 0.10, pos.z),
                    half_l + gap_m,
                    half_w + gap_m,
                    entity.facing_radians,
                ),
                Color::srgba(0.98, 0.92, 0.20, 0.42),
            );
            // Colossal species also block player movement along their rounded spine capsule.
            if species.attack().and_then(|a| a.contact).is_some() {
                let spine_span = (half_l - half_w).max(0.0);
                for y in [0.09, RING_HIGH_Y] {
                    gizmos.linestrip(
                        stadium_outline(
                            Vec3::new(pos.x, y, pos.z),
                            spine_span,
                            half_w + BODY_MARGIN_CM as f32 * CM_TO_M,
                            entity.facing_radians,
                            12,
                        ),
                        Color::srgb(1.0, 0.35, 0.10),
                    );
                }
            }
            // Client Pilot NavGrid obstacle expansion (box + local_extent + step + 12 cm).
            let inflate_m = pilot_inflate_cm as f32 * CM_TO_M;
            let corners = oriented_box_corners(
                Vec3::new(pos.x, 0.13, pos.z),
                half_l + inflate_m,
                half_w + inflate_m,
                entity.facing_radians,
            );
            gizmos.linestrip(corners, Color::srgba(0.76, 0.34, 0.98, 0.85));
        }
    }

    // 5. Client Pilot planned waypoints.
    let route = orders.pilot_route();
    if !route.is_empty()
        && let Some((lx, lz)) = local_pos_cm
    {
        let mut pts = Vec::with_capacity(route.len() + 1);
        pts.push(Vec3::new(lx as f32 * CM_TO_M, 0.18, lz as f32 * CM_TO_M));
        for wp in route {
            let p = Vec3::new(wp.x_cm as f32 * CM_TO_M, 0.18, wp.z_cm as f32 * CM_TO_M);
            gizmos.sphere(
                Isometry3d::from_translation(p),
                0.08,
                Color::srgb(0.84, 0.44, 1.0),
            );
            pts.push(p);
        }
        gizmos.linestrip(pts, Color::srgb(0.84, 0.44, 1.0));
    }

    // 6. Nearest non-defeated blocker summary for HUD readout.
    let (lx, lz) = local_pos_cm?;
    let lkey = local_key?;
    let placed = |e: &super::RenderEntity| {
        let shape = contact_shape(&catalog.0, e.content_ref)?;
        let at = Position::new(e.x_cm.round() as i32, e.z_cm.round() as i32);
        Some(shape.placed(at, facing_of(e.facing_radians)?))
    };
    let local_body = frame.entities.iter().find(|e| e.local).and_then(placed);
    frame
        .entities
        .iter()
        .filter(|e| !e.local && e.life != EntityLife::Defeated)
        .filter_map(|e| {
            let ex = e.x_cm.round() as i32;
            let ez = e.z_cm.round() as i32;
            let dist_cm = (((ex - lx) as f32).hypot((ez - lz) as f32)).round() as i32;
            let server_center_cm = baseline
                .map(|b| (((ex - b.x_cm) as f32).hypot((ez - b.z_cm) as f32)).round() as i32);
            let other_r = footprint(&catalog.0, e.content_ref).unwrap_or(35);
            let target_key = (e.id, e.generation);
            let visual_touch_cm = bodies
                .touch_distance(lkey, target_key)
                .map(|m| (m * 100.0).round() as i32);
            Some((
                dist_cm,
                BlockerReadout {
                    target_key,
                    center_dist_cm: dist_cm,
                    server_center_cm,
                    server_block_cm: local_radius_cm + other_r + BODY_MARGIN_CM,
                    visual_touch_cm,
                    surface_gap_cm: visual_touch_cm.map(|t| dist_cm - t),
                    contact_gap_cm: local_body
                        .zip(placed(e))
                        .map(|(own, other)| separation(&own, &other).gap_cm as i32),
                    prediction_drift_cm: drift_cm,
                    local_radius_cm,
                    local_step_cm,
                },
            ))
        })
        .min_by_key(|(d, _)| *d)
        .map(|(_, readout)| readout)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f32::consts::FRAC_PI_4;

    #[test]
    fn yaw_axes_match_c007_eight_facings() {
        let (fwd_n, left_n) = yaw_axes(0.0);
        assert!((fwd_n - Vec3::Z).length() < 1e-5);
        assert!((left_n - Vec3::X).length() < 1e-5);

        let (fwd_e, left_e) = yaw_axes(2.0 * FRAC_PI_4);
        assert!((fwd_e - Vec3::X).length() < 1e-5);
        assert!((left_e - Vec3::NEG_Z).length() < 1e-5);

        let (fwd_s, _) = yaw_axes(4.0 * FRAC_PI_4);
        assert!((fwd_s - Vec3::NEG_Z).length() < 1e-5);

        let (fwd_w, _) = yaw_axes(6.0 * FRAC_PI_4);
        assert!((fwd_w - Vec3::NEG_X).length() < 1e-5);
    }

    #[test]
    fn oriented_box_closes_and_preserves_dimensions() {
        let corners = oriented_box_corners(Vec3::ZERO, 1.5, 0.4, FRAC_PI_4);
        assert_eq!(corners[0], corners[4]);
        let width = corners[0].distance(corners[1]);
        let length = corners[1].distance(corners[2]);
        assert!((width - 0.8).abs() < 1e-4);
        assert!((length - 3.0).abs() < 1e-4);
    }

    #[test]
    fn stadium_outline_closes_with_expected_extents() {
        let pts = stadium_outline(Vec3::ZERO, 2.0, 0.5, 0.0, 8);
        assert_eq!(pts.first(), pts.last());
        let max_z = pts.iter().map(|p| p.z).fold(f32::MIN, f32::max);
        let max_x = pts.iter().map(|p| p.x).fold(f32::MIN, f32::max);
        assert!((max_z - 2.5).abs() < 1e-4);
        assert!((max_x - 0.5).abs() < 1e-4);
    }
}
