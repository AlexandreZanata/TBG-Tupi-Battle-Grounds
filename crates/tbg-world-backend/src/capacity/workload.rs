//! Behavioral economic benchmark mix (farm, market, trade, craft, abilities) (`BE023`).

use std::collections::BTreeMap;
use std::time::Instant;

use crate::engine::BackendEngine;
use crate::error::BackendResult;
use crate::ids::{CharacterId, ListingId, SeededRng, TimestampMs, Uuid128};
use crate::loot::{KillPosition, KillRewardKey};
use crate::marketplace::MarketSearchQuery;

use super::{CapacityBenchConfig, CategoryStats, SimRegion};

pub(super) struct WorkloadState {
    pub(super) op_seq: u128,
    pub(super) econ_samples_us: Vec<u64>,
    pub(super) active_listing_ids: Vec<(ListingId, CharacterId)>,
    pub(super) categories: BTreeMap<String, CategoryStats>,
    pub(super) read_ops: u64,
    pub(super) farm_cursor: usize,
    pub(super) ability_cursor: usize,
}

impl WorkloadState {
    pub(super) fn new(op_seq: u128) -> Self {
        Self {
            op_seq,
            econ_samples_us: Vec::new(),
            active_listing_ids: Vec::new(),
            categories: BTreeMap::new(),
            read_ops: 0,
            farm_cursor: 0,
            ability_cursor: 0,
        }
    }
}

/// Executes one tick's slice of the §42 behavioral workload across 20 players.
#[allow(clippy::too_many_arguments)]
pub(super) fn execute_tick_workload(
    engine: &mut BackendEngine,
    regions: &mut [SimRegion],
    actor_ids: &[CharacterId],
    cfg: &CapacityBenchConfig,
    rng: &mut SeededRng,
    state: &mut WorkloadState,
    tick: usize,
    now_ms: TimestampMs,
) -> BackendResult<()> {
    let total_players = actor_ids.len();
    let batch_base = (tick * 20) % total_players;
    for offset in 0..20 {
        let idx = (batch_base + offset) % total_players;
        let cid = actor_ids[idx];
        let bucket = idx % 100;
        state.op_seq += 1;
        let op_id = Uuid128::from_u128(state.op_seq);
        let e0 = Instant::now();

        let r_idx = idx / cfg.players_per_region;
        if bucket < 45 {
            let forest_regions = (cfg.region_count / 2).max(1);
            let forest_r = ((state.farm_cursor / cfg.players_per_region) % forest_regions) * 2 + 1;
            let forest_r = forest_r.min(cfg.region_count - 1);
            let forest_p = state.farm_cursor % cfg.players_per_region;
            state.farm_cursor += 1;
            let reg = &mut regions[forest_r];
            let hunter = &reg.actors[forest_p];
            let hunter_cid = hunter.character_id;
            let kill_pos = KillPosition::new("outer-forest", hunter.x_cm + 150, hunter.z_cm);
            let key = KillRewardKey {
                world_id: 1,
                region_run_id: reg.region_run_id,
                spawn_ordinal: reg.spawn_ordinal,
            };
            reg.spawn_ordinal += 1;
            let result = engine.settle_creature_kill_reward(
                hunter_cid, "capybara", &kill_pos, key, rng, op_id, now_ms,
            );
            state
                .categories
                .entry("farm".into())
                .or_default()
                .record(&result);
        } else if bucket < 65 {
            continue;
        } else if bucket < 80 {
            if offset % 3 == 0 {
                let result = engine.market_list_stack(cid, "wood", 2, 20, 600_000, op_id, now_ms);
                if let Ok(lid) = &result {
                    state.active_listing_ids.push((*lid, cid));
                }
                state
                    .categories
                    .entry("market_list".into())
                    .or_default()
                    .record(&result);
            } else if offset % 3 == 1 {
                let _page = engine.market_search(
                    &MarketSearchQuery {
                        item_id: Some("wood".into()),
                        limit: 20,
                        ..Default::default()
                    },
                    now_ms,
                )?;
                state.read_ops += 1;
                continue;
            } else {
                let Some(position) = state
                    .active_listing_ids
                    .iter()
                    .rposition(|(_, seller)| *seller != cid)
                else {
                    continue;
                };
                let (lid, _) = state.active_listing_ids.remove(position);
                let result = engine.market_buy(cid, lid, op_id, now_ms);
                state
                    .categories
                    .entry("market_buy".into())
                    .or_default()
                    .record(&result);
            }
        } else if bucket < 90 {
            let Some(peer) = nearest_peer(&regions[r_idx], cid, TRADE_RADIUS_CM) else {
                continue;
            };
            state.op_seq += 7;
            let result = trade_round(engine, cid, peer, state.op_seq, now_ms);
            state
                .categories
                .entry("trade".into())
                .or_default()
                .record(&result);
        } else if bucket < 95 {
            let recipe_id = if engine
                .nearby_crafting_stations(cid)?
                .contains(&"capital_workbench")
            {
                "frontier_weapon_recipe"
            } else {
                "healing_herb_bundle"
            };
            let result = engine.craft_recipe(cid, recipe_id, None, op_id, now_ms);
            state
                .categories
                .entry("craft".into())
                .or_default()
                .record(&result);
        } else {
            let user = actor_ids[state.ability_cursor % total_players];
            state.ability_cursor += 1;
            let result = engine.activate_ability(user, "field_herb_mend", None, op_id, now_ms);
            state
                .categories
                .entry("ability".into())
                .or_default()
                .record(&result);
        }
        state.econ_samples_us.push(e0.elapsed().as_micros() as u64);
    }
    Ok(())
}

const TRADE_RADIUS_CM: i32 = 800;

/// The closest other player of the region within `radius_cm`.
fn nearest_peer(region: &SimRegion, cid: CharacterId, radius_cm: i32) -> Option<CharacterId> {
    let me = region
        .actors
        .iter()
        .find(|actor| actor.character_id == cid)?;
    region
        .actors
        .iter()
        .filter(|other| other.character_id != cid)
        .map(|other| {
            let dx = i64::from(other.x_cm - me.x_cm);
            let dz = i64::from(other.z_cm - me.z_cm);
            (dx * dx + dz * dz, other.character_id)
        })
        .filter(|(distance_sq, _)| *distance_sq <= i64::from(radius_cm).pow(2))
        .min()
        .map(|(_, id)| id)
}

/// One full trade: request, accept, 5 tokens, both lock and confirm.
fn trade_round(
    engine: &mut BackendEngine,
    cid: CharacterId,
    peer: CharacterId,
    op_seq: u128,
    now_ms: u64,
) -> BackendResult<crate::trade::TradeState> {
    let tid = engine.trade_request(cid, peer, Uuid128::from_u128(op_seq - 6), now_ms)?;
    engine.trade_accept(tid, peer, Uuid128::from_u128(op_seq - 5), now_ms)?;
    let rev = engine.trade_set_tokens(tid, cid, 5, Uuid128::from_u128(op_seq - 4), now_ms)?;
    engine.trade_lock(tid, cid, Uuid128::from_u128(op_seq - 3), now_ms)?;
    engine.trade_lock(tid, peer, Uuid128::from_u128(op_seq - 2), now_ms)?;
    engine.trade_confirm(tid, cid, rev, Uuid128::from_u128(op_seq - 1), now_ms)?;
    engine.trade_confirm(tid, peer, rev, Uuid128::from_u128(op_seq), now_ms)
}
