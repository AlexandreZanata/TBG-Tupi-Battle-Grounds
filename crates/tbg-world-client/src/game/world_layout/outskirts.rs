//! Points of interest just beyond the walkable bounds (ADR-0068 NEAR layer): outlaw camps
//! around the bandit badlands, fossil digs under hoodoos at the dune margin, conifer stands
//! with frozen deadfall in the cold and dead groves with charred deadfall on the ash. They sit behind the natural wall, away from every passage, so they
//! read as a lived-in world beyond the map without suggesting a way out of it.

use std::f32::consts::TAU;

use bevy::prelude::*;

use super::{
    Builder,
    border::WALL_SHADOW_M,
    flora::{Kind, place, place_ranged},
    geometry::{gates, rect_distance},
};
use crate::{
    assets::AssetId,
    game::landscape::profile::Cover,
    scenery::statics::{Placement, PropPresentation},
};

/// Points of interest stand this far beyond the bounds.
const BAND_M: (f32, f32) = (7.0, 12.0);
/// And this far from every passage.
const GATE_CLEAR_M: f32 = 22.0;
const SITES: usize = 3;
/// A fallen trunk (stand or camp firewood) lies at least this far outside the bounds.
const FALLEN_M: f32 = 4.5;

pub(super) fn dress(b: &mut Builder<'_>) {
    let cover = b.layout.landscape.near.cover;
    if cover == Cover::Frontier {
        return;
    }
    let gates = gates(b.region, b.layout.bounds);
    let outer = Rect::from_corners(
        b.layout.bounds.min - BAND_M.1,
        b.layout.bounds.max + BAND_M.1,
    );
    let first = b.layout.placements.len();
    let mut sites: Vec<Vec2> = Vec::new();
    for _ in 0..200 {
        if sites.len() == SITES {
            break;
        }
        let at = b.random.within(outer);
        let outside = rect_distance(b.layout.bounds, at);
        if !(BAND_M.0..=BAND_M.1).contains(&outside)
            || gates.iter().any(|gate| gate.distance(at) < GATE_CLEAR_M)
            || sites.iter().any(|site| site.distance(at) < 40.0)
        {
            continue;
        }
        sites.push(at);
        // The site faces the region, as if its people watched the road.
        let facing = (b.layout.bounds.center() - at).normalize_or(Vec2::Y);
        match cover {
            Cover::Badland => camp(b, at, facing),
            Cover::Oasis => dig(b, at, facing),
            Cover::Tundra => stand(
                b,
                at,
                (Kind::SnowConifer, 4),
                Kind::FrozenDeadfall,
                Kind::Snowcap,
            ),
            Cover::Ashland => stand(b, at, (Kind::BurntSnag, 4), Kind::AshDeadfall, Kind::Cinder),
            Cover::Frontier => {}
        }
    }
    // Like the wall members around them, the sites cast no sun shadow this far out.
    let bounds = b.layout.bounds;
    for placed in &mut b.layout.placements[first..] {
        if rect_distance(bounds, placed.transform.translation.xz()) > WALL_SHADOW_M {
            placed.presentation.shadows = false;
        }
    }
}

fn prop(b: &mut Builder<'_>, id: &str, at: Vec2, yaw: f32, scale: f32) {
    let Some(id) = AssetId::parse(id) else {
        return;
    };
    b.solid_points.push((at, 1.2 * scale));
    b.layout.placements.push(Placement {
        id,
        transform: Transform::from_xyz(at.x, b.layout.height(at) - 0.03, at.y)
            .with_rotation(Quat::from_rotation_y(yaw))
            .with_scale(Vec3::splat(scale)),
        presentation: PropPresentation {
            shadows: true,
            visible_until: None,
        },
    });
}

/// A small outlaw camp: a hearth, stacked crates, a short fence, a signpost, thorn scrub and a
/// firewood trunk.
fn camp(b: &mut Builder<'_>, at: Vec2, facing: Vec2) {
    let yaw = facing.x.atan2(facing.y);
    let side = facing.perp();
    prop(b, "outpost_camp_hearth_a", at, yaw, 1.0);
    prop(
        b,
        "outpost_crates_a",
        at - facing * 2.6 + side * 2.2,
        yaw + 0.4,
        1.0,
    );
    prop(
        b,
        "outpost_crates_a",
        at - facing * 3.0 - side * 1.6,
        yaw - 0.9,
        0.9,
    );
    for step in -1..=1 {
        let along = at - facing * 4.6 + side * step as f32 * 2.9;
        prop(
            b,
            "outpost_fence_a",
            along,
            yaw + std::f32::consts::FRAC_PI_2,
            1.0,
        );
    }
    prop(
        b,
        "outpost_signpost_a",
        at + facing * 2.4 + side * 1.4,
        yaw,
        1.0,
    );
    for bush in 0..3 {
        let around = at + Vec2::from_angle(b.random.unit() * TAU) * (5.5 + b.random.unit() * 2.5);
        // A charred trunk dragged in for firewood, where it lies wholly outside.
        if bush == 2 && rect_distance(b.layout.bounds, around) > FALLEN_M {
            place_ranged(b, Kind::AshDeadfall, around, (0.6, 0.15));
        } else {
            place_ranged(b, Kind::Thornbush, around, (0.8, 0.3));
        }
    }
}

/// A fossil dig at the dune margin: exposed ribs between sandstone ledges under a hoodoo that
/// stands on the far side, away from the region.
fn dig(b: &mut Builder<'_>, at: Vec2, facing: Vec2) {
    place_ranged(b, Kind::Fossil, at, (1.2, 0.3));
    for _ in 0..3 {
        let ledge = at + Vec2::from_angle(b.random.unit() * TAU) * (3.0 + b.random.unit() * 2.0);
        place_ranged(b, Kind::Strata, ledge, (1.1, 0.5));
    }
    place(
        b,
        Kind::Hoodoo,
        at - facing * 5.0 + facing.perp() * 2.5,
        1.0,
    );
}

/// A loose stand of one tree kind, its last tree fallen where there is room, and a boulder.
fn stand(b: &mut Builder<'_>, at: Vec2, (kind, count): (Kind, usize), fallen: Kind, boulder: Kind) {
    for tree in 0..count {
        let spot = at + Vec2::from_angle(b.random.unit() * TAU) * b.random.unit().sqrt() * 7.0;
        if b.solid_points
            .iter()
            .all(|(point, reach)| point.distance(spot) > reach + 1.2)
        {
            // A fallen trunk needs more room than a standing one, and lies wholly outside.
            let lying = tree + 1 == count
                && rect_distance(b.layout.bounds, spot) > FALLEN_M
                && b.solid_points
                    .iter()
                    .all(|(point, reach)| point.distance(spot) > reach + 2.4);
            b.solid_points.push((spot, 1.2));
            place_ranged(b, if lying { fallen } else { kind }, spot, (0.8, 0.4));
        }
    }
    place(b, boulder, at + Vec2::new(2.0, 1.5), 1.2);
}
