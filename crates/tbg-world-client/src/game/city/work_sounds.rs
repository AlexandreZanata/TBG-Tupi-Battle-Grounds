//! Positioned work sounds at the productive establishment nearest the player (ADR-0050): saw
//! and axe at the sawmill, chisels at the quarry, picks and the ore cart at the mine, hide
//! scraping at the tannery and the loom at the fiber workshop; hay forks, water buckets and a
//! fence mallet at the Grand Frontier Ranch (ADR-0051). Purely presentational: the server
//! decides production and never simulates a stroke.

use crate::game::{
    ClientStatus, GameCatalog, GameFrame,
    ambient_life::{AmbientCall, AmbientCalls},
};
use bevy::prelude::*;
use tbg_world_core::RegionId;

/// Work is heard from a little beyond the cue's own falloff, so a stroke fades in naturally.
const REACH_M: f32 = 26.0;
const GAIN: f32 = 0.85;

/// Structure asset, sound entity key and the events it takes turns playing.
const SITES: [(&str, &str, &[&str]); 6] = [
    (
        "wild_forest_sawmill_a",
        "work-sawmill",
        &["saw", "saw", "chop"],
    ),
    ("wild_basalt_quarry_a", "work-quarry", &["chisel"]),
    (
        "wild_highland_mine_a",
        "work-mine",
        &["pick", "pick", "cart"],
    ),
    ("city_frontier_tannery_a", "work-tannery", &["scrape"]),
    ("city_fiber_workshop_a", "work-fibers", &["loom"]),
    (
        "city_grand_ranch_hall_a",
        "work-ranch",
        &["pitchfork", "bucket", "pitchfork", "mallet"],
    ),
];

#[derive(Default)]
pub(in crate::game) struct Schedule {
    region: Option<RegionId>,
    sites: Vec<(Vec2, usize)>,
    next: f32,
    turn: u32,
}

fn sites(region: RegionId, catalog: &GameCatalog) -> Vec<(Vec2, usize)> {
    let Some(region) = catalog.0.region_by_id(region) else {
        return Vec::new();
    };
    region
        .structures()
        .iter()
        .filter_map(|s| {
            let site = SITES
                .iter()
                .position(|(asset, ..)| *asset == s.asset_id())?;
            let p = s.position();
            Some((Vec2::new(p.x_cm as f32, p.z_cm as f32) * 0.01, site))
        })
        .collect()
}

pub(in crate::game) fn update(
    time: Res<Time>,
    frame: Res<GameFrame>,
    catalog: Res<GameCatalog>,
    calls: Option<ResMut<AmbientCalls>>,
    mut schedule: Local<Schedule>,
) {
    let region = frame
        .region_id
        .filter(|_| frame.status == ClientStatus::Active);
    if region != schedule.region {
        schedule.region = region;
        schedule.sites = region.map_or_else(Vec::new, |id| sites(id, &catalog));
    }
    let now = time.elapsed_secs();
    let Some(mut calls) = calls.filter(|_| now >= schedule.next) else {
        return;
    };
    let Some(player) = frame.entities.iter().find(|p| p.local) else {
        return;
    };
    let at = Vec2::new(player.x_cm, player.z_cm) * 0.01;
    let Some((site, index)) = schedule
        .sites
        .iter()
        .copied()
        .filter(|(p, _)| p.distance_squared(at) < REACH_M * REACH_M)
        .min_by(|a, b| {
            a.0.distance_squared(at)
                .total_cmp(&b.0.distance_squared(at))
        })
    else {
        return;
    };
    schedule.turn = schedule.turn.wrapping_add(1);
    let (_, key, events) = SITES[index];
    let event = events[schedule.turn as usize % events.len()];
    // An uneven pause between strokes from a cheap decorative hash of the turn.
    let jitter = ((schedule.turn as f32 * 12.9898).sin() * 43_758.547)
        .fract()
        .abs();
    schedule.next = now + 2.8 + 2.4 * jitter;
    calls.push(AmbientCall::new(key, event, site, GAIN));
}
