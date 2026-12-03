//! Deterministically scatter existing inventory materials around legal ground.

use std::time::SystemTime;
use tbg_world_backend::ids::SeededRng;
use tbg_world_core::{BossSnapshot, Position, RegionId, content::RegionDefinition};

use super::catalog::DropRules;
use crate::persistence::{
    ground::{Spawn, rules::Hunting},
    uuid_text,
};

pub(crate) fn scatter(
    snapshot: &BossSnapshot,
    region: RegionId,
    terrain: &RegionDefinition,
    drop_rules: &DropRules,
    hunting: &Hunting,
    born: SystemTime,
) -> Vec<Spawn> {
    let ordinal = snapshot.lifetime.ordinal.get();
    let run = snapshot.lifetime.region_run.get();
    let mut rng = SeededRng::new(ordinal ^ run as u64 ^ (run >> 64) as u64);
    let desired = rng.range_u32(
        u32::from(drop_rules.min_drops),
        u32::from(drop_rules.max_drops),
    ) as usize;
    let mut positions = positions(snapshot, terrain, drop_rules);
    for tail in (1..positions.len()).rev() {
        let index = rng.range_u32(0, tail as u32) as usize;
        positions.swap(tail, index);
    }
    positions
        .into_iter()
        .take(desired)
        .enumerate()
        .map(|(part, at)| {
            let item = drop_rules.items
                [rng.range_u32(0, drop_rules.items.len() as u32 - 1) as usize]
                .clone();
            Spawn {
                born,
                run: uuid_text(run),
                ordinal: ordinal as i64,
                part: part as i16,
                region: region.get() as i64,
                x: at.x_cm,
                z: at.z_cm,
                rarity: hunting.rarity(&item),
                item,
                quantity: 1,
            }
        })
        .collect()
}

fn positions(
    snapshot: &BossSnapshot,
    terrain: &RegionDefinition,
    rules: &DropRules,
) -> Vec<Position> {
    let scatter = rules.scatter_radius_cm;
    let step = rules.minimum_spacing_cm;
    let cells = scatter / step;
    let center = snapshot.position;
    let clearance = snapshot.rules.footprint_cm + 125;
    let mut positions = Vec::new();
    for ix in -cells..=cells {
        for iz in -cells..=cells {
            let (x, z) = (ix * step, iz * step);
            let distance = x * x + z * z;
            if distance <= clearance * clearance || distance > scatter * scatter {
                continue;
            }
            let at = Position::new(center.x_cm.saturating_add(x), center.z_cm.saturating_add(z));
            if terrain.is_walkable(at, 100) && terrain.clear_attack_line(center, at) {
                positions.push(at);
            }
        }
    }
    positions
}
