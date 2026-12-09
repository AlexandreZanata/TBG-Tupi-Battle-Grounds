//! Focused tests for the landscape profiles and the one ground height function (ADR-0068):
//! every region is covered, the walkable relief stays inside its amplitude and slope bounds,
//! features stay level, the skirt meets the floor without a step, and all of it is
//! deterministic.

use bevy::prelude::*;
use tbg_world_core::content::RegionBiome;

use super::{
    profile::{self, ClusterKind},
    validation::{self, MAX_RELIEF_M, MAX_SLOPE_DEG},
};
use crate::game::world_layout;

/// Slope tolerance for the lattice's diagonal steps and float rounding.
const SLOPE_SLACK: f32 = 1.002;

/// LB-01.
#[test]
fn every_catalog_region_and_the_arena_have_their_own_profile() {
    let catalog = crate::game::catalog::load().unwrap();
    let file = profile::catalog();
    for region in catalog.regions() {
        assert!(
            file.regions.contains_key(region.key()),
            "{} has no landscape entry",
            region.key()
        );
    }
    // The arena region lands with the arena stream; its profile is ready before it.
    assert!(file.regions.contains_key("ancestral-arena"));
    let arena = profile::resolve("ancestral-arena", RegionBiome::Frontier);
    assert_eq!(arena.atmosphere, "ancestral-arena");
    // An unknown key falls back to its biome's preset instead of failing.
    let stray = profile::resolve("not-a-region", RegionBiome::SandDesert);
    assert_eq!(
        stray,
        profile::resolve("sand-desert", RegionBiome::SandDesert)
    );
}

/// LB-01: each biome reads as itself on the horizon.
#[test]
fn biome_identities_hold_on_the_horizon() {
    let sand = profile::resolve("sand-desert", RegionBiome::SandDesert);
    assert_eq!(
        sand.horizon.families.canopy, 0.0,
        "no rainforest over the dunes"
    );
    assert!(sand.horizon.families.dunes > 0.5);
    let frozen = profile::resolve("frozen-desert", RegionBiome::FrozenDesert);
    assert!(frozen.horizon.snowline < 0.6 && frozen.horizon.families.peaks > 0.5);
    let scorched = profile::resolve("scorched-lands", RegionBiome::Scorched);
    assert!(scorched.horizon.families.cones > 0.5 && scorched.horizon.plume > 0.0);
    let bandit = profile::resolve("bandit-city", RegionBiome::Frontier);
    assert!(bandit.horizon.families.forts > 0.0);
    assert!(
        bandit
            .far
            .clusters
            .iter()
            .any(|c| c.kind == ClusterKind::Ruin)
    );
    let river = profile::resolve("river-basin", RegionBiome::Frontier);
    assert!(!river.horizon.gaps.is_empty(), "the river leaves the basin");
}

/// LB-02.
#[test]
fn validation_rejects_relief_beyond_the_reviewed_bounds() {
    let file: profile::File = serde_json::from_str(include_str!(
        "../../../../../assets/presentation/landscapes.json"
    ))
    .unwrap();
    assert!(validation::check(&file).is_ok());
    let mut steep: profile::File = serde_json::from_str(include_str!(
        "../../../../../assets/presentation/landscapes.json"
    ))
    .unwrap();
    for preset in steep.presets.values_mut() {
        preset.relief.amplitude_m = MAX_RELIEF_M + 0.3;
    }
    assert!(validation::check(&steep).is_err());
    let mut wild = file;
    if let Some(preset) = wild.presets.values_mut().next() {
        preset.relief.max_slope_deg = MAX_SLOPE_DEG + 4.0;
    }
    assert!(validation::check(&wild).is_err());
}

/// LB-04.
#[test]
fn walkable_relief_stays_within_amplitude_and_slope_in_every_region() {
    let catalog = crate::game::catalog::load().unwrap();
    for region in catalog.regions() {
        let layout = world_layout::build(region, &catalog);
        let floor = layout.relief.floor();
        let (low, high) = floor.range();
        assert!(low >= -0.001, "{} floor dips to {low}", region.key());
        assert!(
            high - low <= layout.landscape.relief.amplitude_m + 0.001,
            "{} spans {}",
            region.key(),
            high - low
        );
        let limit = layout.landscape.relief.max_slope_deg.to_radians().tan();
        let steepest = floor.steepest(layout.bounds);
        assert!(
            steepest <= limit * SLOPE_SLACK,
            "{} rises {steepest} per metre",
            region.key()
        );
    }
}

/// LB-05.
#[test]
fn water_pads_structures_and_paths_stay_level() {
    let catalog = crate::game::catalog::load().unwrap();
    for region in catalog.regions() {
        let layout = world_layout::build(region, &catalog);
        let key = region.key();
        for pond in &layout.water {
            for at in [pond.center(), pond.min, pond.max] {
                assert!(layout.height(at).abs() < 0.01, "{key} pond at {at}");
            }
        }
        for pad in &layout.pads {
            assert!(layout.height(pad.center()).abs() < 0.01, "{key} pad");
        }
        for structure in region.structures() {
            let at = Vec2::new(
                structure.position().x_cm as f32,
                structure.position().z_cm as f32,
            ) * 0.01;
            assert!(layout.height(at).abs() < 0.01, "{key} structure at {at}");
        }
        // Across a worn path the tread is level: both shoulders match the centre line.
        for leg in layout.paths.iter().flat_map(|path| path.windows(2)) {
            let (a, b) = (leg[0], leg[1]);
            let Some(side) = (b - a).try_normalize().map(|d| d.perp()) else {
                continue;
            };
            let mid = (a + b) * 0.5;
            if !layout.bounds.contains(mid + side * 1.5)
                || !layout.bounds.contains(mid - side * 1.5)
            {
                continue;
            }
            let centre = layout.height(mid);
            for shoulder in [mid + side * 1.2, mid - side * 1.2] {
                assert!(
                    (layout.height(shoulder) - centre).abs() < 0.06,
                    "{key} path tilts at {mid}: centre {centre}, shoulder {} at {shoulder}, leg {a} {b}",
                    layout.height(shoulder)
                );
            }
        }
    }
}

/// LB-06.
#[test]
fn the_skirt_meets_the_floor_and_the_height_is_deterministic() {
    let catalog = crate::game::catalog::load().unwrap();
    for region in catalog.regions().iter().take(6) {
        let first = world_layout::build(region, &catalog);
        let again = world_layout::build(region, &catalog);
        let bounds = first.bounds;
        for step in 0..64 {
            let t = step as f32 / 63.0;
            let edge = [
                Vec2::new(bounds.min.x + t * bounds.width(), bounds.min.y),
                Vec2::new(bounds.max.x, bounds.min.y + t * bounds.height()),
            ];
            for at in edge {
                let out = (at - bounds.center()).normalize() * 0.05;
                let step = (first.height(at + out) - first.height(at)).abs();
                assert!(step < 0.05, "{} skirt steps {step} at {at}", region.key());
                assert_eq!(first.height(at), again.height(at));
                assert_eq!(
                    first.height(at + out * 400.0),
                    again.height(at + out * 400.0)
                );
            }
        }
    }
}

/// LB-07: the far clusters leave every passage's outward valley open.
#[test]
fn far_clusters_leave_every_passage_valley_open() {
    let catalog = crate::game::catalog::load().unwrap();
    for region in catalog.regions() {
        let layout = world_layout::build(region, &catalog);
        let placed =
            super::far::place(region.key(), &layout.relief, &layout.landscape.far.clusters);
        assert!(placed.len() > 40, "{} has a far layer", region.key());
        for object in &placed {
            assert!(layout.relief.valley(object.at) <= 0.05, "{}", region.key());
            assert!(!layout.bounds.contains(object.at), "{}", region.key());
        }
    }
}
