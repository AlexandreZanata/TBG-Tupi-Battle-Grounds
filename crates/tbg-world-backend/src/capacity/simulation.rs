//! Benchmark actor seeding and spatial-grid AOI projection simulation loop (`BE023`).

use std::collections::BTreeMap;

use crate::accounts::AccountRole;
use crate::engine::BackendEngine;
use crate::error::{BackendError, BackendResult};
use crate::ids::{CharacterId, Uuid128};

use super::{CapacityBenchConfig, SimActor, SimRegion};

/// Seeds accounts (4 characters each), inventories, wallets, and alternating region instances.
pub(super) fn seed_benchmark_regions(
    engine: &mut BackendEngine,
    cfg: &CapacityBenchConfig,
    op_seq: &mut u128,
) -> BackendResult<(Vec<SimRegion>, Vec<CharacterId>)> {
    let total_players = cfg.region_count * cfg.players_per_region;
    let mut regions = Vec::with_capacity(cfg.region_count);
    let mut actor_ids = Vec::with_capacity(total_players);
    let mut account = None;
    let catalog_clone = engine.catalog().clone();

    for r in 0..cfg.region_count {
        let region_id = if r % 2 == 0 {
            "capital"
        } else {
            "outer-forest"
        };
        let mut actors = Vec::with_capacity(cfg.players_per_region);
        for p in 0..cfg.players_per_region {
            let n = r * cfg.players_per_region + p;
            if n.is_multiple_of(4) {
                let name = format!("bench_{:04}", n / 4);
                account = Some(engine.accounts.register(
                    &name,
                    None,
                    "BenchPass!1234",
                    AccountRole::Player,
                    &name,
                    1_000,
                )?);
            }
            let owner = account
                .ok_or_else(|| BackendError::InvalidState("bench account missing".into()))?;
            let cid = engine.create_character(owner, &format!("Player_{n:04}"), region_id)?;
            let (x_cm, z_cm) = (((p as i32) % 10) * 350, ((p as i32) / 10) * 350);
            if let Some(profile) = engine.characters.get_mut(&cid) {
                profile.x_cm = x_cm;
                profile.z_cm = z_cm;
            }
            if let Some(inv) = engine.inventories.get_mut(&cid) {
                for (item_id, qty) in [
                    ("wood", 20),
                    ("animal_bone", 15),
                    ("toxodon_hide", 10),
                    ("healing_herb", 10),
                    ("plant_fiber", 10),
                ] {
                    *op_seq += 1;
                    inv.deliver_reward_item(
                        &catalog_clone,
                        &mut engine.items,
                        item_id,
                        qty,
                        Uuid128::from_u128(*op_seq),
                        "bench_seed",
                        1_000,
                    )?;
                }
            }
            *op_seq += 1;
            engine.ledger.credit_from_mint(
                cid,
                250,
                Uuid128::from_u128(*op_seq),
                "bench_seed",
                1_000,
            )?;

            let vx = if p % 2 == 0 { 25 } else { -25 };
            let vz = if p % 3 == 0 { 20 } else { -15 };
            actors.push(SimActor {
                character_id: cid,
                x_cm,
                z_cm,
                vx_cm: vx,
                vz_cm: vz,
            });
            actor_ids.push(cid);
        }
        regions.push(SimRegion {
            region_run_id: Uuid128::from_u128(100 + r as u128),
            actors,
            spawn_ordinal: 1,
        });
    }
    Ok((regions, actor_ids))
}

/// Steps actor movement across all regions and reuses 10 Hz spatial-cell AOI projections.
pub(super) fn step_regions_with_aoi(
    engine: &mut BackendEngine,
    regions: &mut [SimRegion],
    aoi_cell_size_cm: i32,
    tick: usize,
) -> (u64, u64) {
    let mut cells_projected = 0u64;
    let mut views_served = 0u64;
    for region in regions {
        let mut spatial_grid: BTreeMap<(i32, i32), Vec<(CharacterId, i32, i32)>> = BTreeMap::new();
        for actor in &mut region.actors {
            actor.x_cm = (actor.x_cm + actor.vx_cm).clamp(-4_000, 4_000);
            actor.z_cm = (actor.z_cm + actor.vz_cm).clamp(-4_000, 4_000);
            if let Some(profile) = engine.characters.get_mut(&actor.character_id) {
                profile.x_cm = actor.x_cm;
                profile.z_cm = actor.z_cm;
            }
            let cell = (
                actor.x_cm.div_euclid(aoi_cell_size_cm),
                actor.z_cm.div_euclid(aoi_cell_size_cm),
            );
            spatial_grid.entry(cell).or_default().push((
                actor.character_id,
                actor.x_cm,
                actor.z_cm,
            ));
        }
        if tick % 2 == 0 {
            for (&(cx, cz), residents) in &spatial_grid {
                let mut nearby_count = 0usize;
                for dx in -1..=1 {
                    for dz in -1..=1 {
                        if let Some(bucket) = spatial_grid.get(&(cx + dx, cz + dz)) {
                            nearby_count += bucket.len();
                        }
                    }
                }
                cells_projected += 1;
                if nearby_count > 0 {
                    views_served += residents.len() as u64;
                }
            }
        }
    }
    (cells_projected, views_served)
}
