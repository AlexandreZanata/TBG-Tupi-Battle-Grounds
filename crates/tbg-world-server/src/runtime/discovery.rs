//! Authoritative per-resident map discovery tracker and Explorer City Cartographer counter
//! (`ADR-0064`, `C005`, `C015`, `C016`): tracks walked 8 m cells in O(1) on tick, batches
//! PostgreSQL bitset flushes, pushes `DiscoveryView` only on state change, and settles chart
//! purchases durably before acknowledgement.

use std::collections::{BTreeMap, BTreeSet};
use std::time::Duration;
use tbg_world_backend::content::QuestObjectiveKind;

use tbg_world_core::{
    CharacterId, DISCOVERY_CELL_CM, DISCOVERY_RADIUS_CM, DiscoveryGrid, Position, RegionId,
    chart_cost_for, content::Catalog,
};
use tbg_world_protocol::{
    ChartOffer, DiscoveryAction, DiscoveryResult, DiscoveryView, RegionDiscovery, ResultCode,
    ServerMsg,
};
use tokio::sync::{
    OwnedSemaphorePermit,
    oneshot::{self, error::TryRecvError},
};
use tokio::time::Instant;

use super::Owner;
use crate::persistence::{
    StorageError,
    discovery::{BuyChartOutcome, BuyChartRequest, FlushBatch, StoredDiscovery},
};

type Received<T> = oneshot::Receiver<Result<T, StorageError>>;

const PUSH_INTERVAL: Duration = Duration::from_millis(400);
const FLUSH_INTERVAL: Duration = Duration::from_secs(5);

pub(super) struct PendingPurchase {
    slot: OwnedSemaphorePermit,
    rx: Received<BuyChartOutcome>,
}

/// Per-resident map discovery grids, chart ownership, and asynchronous persistence queues.
pub(crate) struct ResidentDiscovery {
    loaded: bool,
    load_rx: Option<Received<StoredDiscovery>>,
    revision: u64,
    grids: BTreeMap<u16, DiscoveryGrid>,
    dirty: BTreeSet<u16>,
    last_push: Instant,
    last_flush: Instant,
    needs_push: bool,
    last_result: DiscoveryResult,
    flush_rx: Option<Received<()>>,
    pending_buy: Option<PendingPurchase>,
}

impl Default for ResidentDiscovery {
    fn default() -> Self {
        let now = Instant::now();
        Self {
            loaded: false,
            load_rx: None,
            revision: 0,
            grids: BTreeMap::new(),
            dirty: BTreeSet::new(),
            last_push: now,
            last_flush: now,
            needs_push: false,
            last_result: DiscoveryResult::Ready,
            flush_rx: None,
            pending_buy: None,
        }
    }
}

impl ResidentDiscovery {
    pub(super) fn on_session_reattach(&mut self) {
        self.needs_push = true;
        self.last_result = DiscoveryResult::Ready;
    }

    pub(super) fn settled(&self) -> bool {
        self.flush_rx.is_none() && self.pending_buy.is_none() && self.dirty.is_empty()
    }

    /// ADR-0067: a quest claim unlocked this region's survey chart; the commit already holds it.
    pub(super) fn grant_chart(&mut self, catalog: &Catalog, region_id: u16) {
        self.ensure_grids(catalog);
        if let Some(grid) = self.grids.get_mut(&region_id)
            && !grid.charted()
        {
            grid.set_charted(true);
            self.needs_push = true;
        }
    }

    fn ensure_grids(&mut self, catalog: &Catalog) {
        for region in catalog.regions() {
            if let Some(id) = catalog
                .region_id(region.key())
                .and_then(|id| u16::try_from(id.get()).ok())
            {
                self.grids
                    .entry(id)
                    .or_insert_with(|| DiscoveryGrid::for_bounds(region.bounds()));
            }
        }
    }

    fn apply_stored(&mut self, catalog: &Catalog, stored: StoredDiscovery) {
        self.ensure_grids(catalog);
        self.revision = self.revision.max(stored.revision);
        for region in catalog.regions() {
            let Some(id) = catalog
                .region_id(region.key())
                .and_then(|id| u16::try_from(id.get()).ok())
            else {
                continue;
            };
            if let Some(saved) = stored.regions.get(&id) {
                let mut reconstructed = DiscoveryGrid::from_stored(
                    region.bounds(),
                    saved.cols,
                    saved.rows,
                    &saved.visited_bits,
                    saved.charted,
                );
                if let Some(live) = self.grids.get(&id) {
                    reconstructed.merge_bits(live.bits());
                    if live.charted() {
                        reconstructed.set_charted(true);
                    }
                }
                self.grids.insert(id, reconstructed);
            }
        }
        self.loaded = true;
        self.needs_push = true;
    }

    fn build_view(
        &self,
        catalog: &Catalog,
        epoch: u64,
        result: DiscoveryResult,
        wallet_balance: Option<u64>,
    ) -> DiscoveryView {
        let mut regions = Vec::with_capacity(catalog.regions().len());
        let mut offers = Vec::with_capacity(catalog.regions().len());
        for region in catalog.regions() {
            let Some(id) = catalog
                .region_id(region.key())
                .and_then(|id| u16::try_from(id.get()).ok())
            else {
                continue;
            };
            let (cols, rows, charted, visited_bits) = match self.grids.get(&id) {
                Some(grid) => (
                    grid.cols(),
                    grid.rows(),
                    grid.charted(),
                    grid.bits().to_vec(),
                ),
                None => {
                    let empty = DiscoveryGrid::for_bounds(region.bounds());
                    (empty.cols(), empty.rows(), false, empty.bits().to_vec())
                }
            };
            let cost = chart_cost_for(region);
            regions.push(RegionDiscovery {
                region_id: id,
                cols,
                rows,
                charted,
                visited_bits,
            });
            offers.push(ChartOffer {
                region_id: id,
                tc_cost: cost.tc_cost,
                wood_cost: cost.wood_cost,
                fiber_cost: cost.fiber_cost,
                owned: charted,
            });
        }
        DiscoveryView {
            epoch,
            revision: self.revision.saturating_add(1),
            result,
            reveal_radius_cm: DISCOVERY_RADIUS_CM as u16,
            cell_size_cm: DISCOVERY_CELL_CM as u16,
            wallet_balance,
            regions,
            offers,
        }
    }
}

impl Owner {
    pub(super) fn discoveries_settled(&self) -> bool {
        self.residents
            .values()
            .all(|resident| resident.discovery.settled())
    }

    /// Per-tick authoritative map discovery maintenance: lazy load on admit, O(1) walked-circle
    /// updates, rate-limited view pushes on change, and batched PostgreSQL flushes.
    pub(super) fn advance_discovery(&mut self, now: Instant, running: bool) {
        let chars: Vec<CharacterId> = self.residents.keys().copied().collect();
        for character in chars {
            let Ok(who) = i64::try_from(character.get()) else {
                continue;
            };
            let (handle, pos) = {
                let Some(resident) = self.residents.get(&character) else {
                    continue;
                };
                let pos = self
                    .world
                    .region(resident.handle.region)
                    .and_then(|r| r.entity_view(resident.handle).ok())
                    .map(|v| v.pose.position);
                (resident.handle, pos)
            };

            let Some(resident) = self.residents.get_mut(&character) else {
                continue;
            };
            let d = &mut resident.discovery;

            // 1. Poll in-flight initial load.
            if let Some(rx) = d.load_rx.as_mut() {
                match rx.try_recv() {
                    Ok(Ok(stored)) => {
                        d.load_rx = None;
                        d.apply_stored(&self.catalog, stored);
                    }
                    Ok(Err(_)) | Err(TryRecvError::Closed) => {
                        d.load_rx = None;
                        d.ensure_grids(&self.catalog);
                        d.loaded = true;
                        d.needs_push = true;
                    }
                    Err(TryRecvError::Empty) => {}
                }
            } else if !d.loaded && running {
                if let Ok(rx) = self.db.try_discovery_load(who) {
                    d.load_rx = Some(rx);
                }
            }

            // 2. Poll in-flight bitset flush.
            if let Some(rx) = d.flush_rx.as_mut() {
                match rx.try_recv() {
                    Ok(_) | Err(TryRecvError::Closed) => {
                        d.flush_rx = None;
                    }
                    Err(TryRecvError::Empty) => {}
                }
            }

            // 3. Poll in-flight chart purchase (`C016-I01`: commit first, then update state & push).
            if let Some(pending) = d.pending_buy.as_mut() {
                match pending.rx.try_recv() {
                    Ok(Ok(outcome)) => {
                        let pending = d.pending_buy.take().unwrap();
                        d.revision = d.revision.max(outcome.revision);
                        if outcome.charted {
                            d.ensure_grids(&self.catalog);
                            if let Some(grid) = d.grids.get_mut(&outcome.region_id) {
                                grid.set_charted(true);
                            }
                        }
                        let new_balance = outcome.wallet.map(|w| w.balance);
                        if let Some(wallet) = outcome.wallet
                            && wallet.revision >= resident.wallet.revision
                        {
                            resident.wallet = wallet;
                        }
                        let _ = outcome.resources_spent;
                        d.last_result = outcome.result;
                        d.needs_push = false;
                        d.last_push = now;
                        if let Some(session) = resident.session.as_mut() {
                            let view = d.build_view(
                                &self.catalog,
                                session.ground_epoch(),
                                outcome.result,
                                new_balance,
                            );
                            let _ = session.send(ServerMsg::Discovery(view), pending.slot, now);
                        }
                    }
                    Ok(Err(_)) | Err(TryRecvError::Closed) => {
                        let pending = d.pending_buy.take().unwrap();
                        if let Some(session) = resident.session.as_mut() {
                            let view = d.build_view(
                                &self.catalog,
                                session.ground_epoch(),
                                DiscoveryResult::Unavailable,
                                None,
                            );
                            let _ = session.send(ServerMsg::Discovery(view), pending.slot, now);
                        }
                    }
                    Err(TryRecvError::Empty) => {}
                }
            }

            // 4. Reveal walked circle around the resident's authoritative position.
            if d.loaded
                && let (Some(pos), Ok(rid)) = (pos, u16::try_from(handle.region.get()))
            {
                d.ensure_grids(&self.catalog);
                let watch = self.chronicles.reacts_to(QuestObjectiveKind::DiscoverArea);
                let before = watch
                    .then(|| d.grids.get(&rid).map(|g| g.revealed_percent()))
                    .flatten();
                if let Some(grid) = d.grids.get_mut(&rid)
                    && grid.reveal_circle(pos, DISCOVERY_RADIUS_CM)
                {
                    // ADR-0067: one `discover_area` unit per newly revealed percent.
                    if let Some(before) = before {
                        let gained = grid.revealed_percent().saturating_sub(before);
                        if gained > 0
                            && let Some(key) = self.chronicles.region_key(handle.region)
                        {
                            let key = key.to_string();
                            self.chronicles.emit_kind(
                                character,
                                QuestObjectiveKind::DiscoverArea,
                                &key,
                                u32::from(gained),
                                Some(handle.region),
                            );
                        }
                    }
                    d.dirty.insert(rid);
                    d.needs_push = true;
                    d.last_result = DiscoveryResult::Ready;
                }
            }

            // 5. Push updated discovery view to connected session on change.
            if d.loaded
                && d.needs_push
                && d.pending_buy.is_none()
                && (d.last_result != DiscoveryResult::Ready
                    || now.saturating_duration_since(d.last_push) >= PUSH_INTERVAL)
                && let Some(session) = resident.session.as_mut()
                && let Some(slot) = session.reserve_control()
            {
                let view = d.build_view(&self.catalog, session.ground_epoch(), d.last_result, None);
                if session.send(ServerMsg::Discovery(view), slot, now) {
                    d.needs_push = false;
                    d.last_push = now;
                    d.last_result = DiscoveryResult::Ready;
                }
            }

            // 6. Batch-flush dirty visited bitsets to PostgreSQL (immediately on drain/detach).
            let force_flush = !running || resident.session.is_none();
            if d.loaded
                && !d.dirty.is_empty()
                && d.flush_rx.is_none()
                && (force_flush || now.saturating_duration_since(d.last_flush) >= FLUSH_INTERVAL)
            {
                let regions: Vec<(u16, u16, u16, Vec<u8>)> = d
                    .dirty
                    .iter()
                    .filter_map(|&rid| {
                        let g = d.grids.get(&rid)?;
                        Some((rid, g.cols(), g.rows(), g.bits().to_vec()))
                    })
                    .collect();
                if let Ok(rx) = self.db.try_discovery_flush(FlushBatch {
                    character: who,
                    regions,
                }) {
                    d.dirty.clear();
                    d.last_flush = now;
                    d.flush_rx = Some(rx);
                }
            }
        }
    }

    /// Handle `IntentKind::Discovery` (`Inspect` or `BuyChart` at Explorer City's Cartographer).
    pub(super) fn start_discovery(
        &mut self,
        character: CharacterId,
        revision: u64,
        action: DiscoveryAction,
        now: Instant,
    ) -> ResultCode {
        let Ok(who) = i64::try_from(character.get()) else {
            return ResultCode::InvalidIntent;
        };
        let Some(resident) = self.residents.get(&character) else {
            return ResultCode::RuleRejected;
        };
        if !resident.discovery.loaded || resident.discovery.pending_buy.is_some() {
            return ResultCode::Busy;
        }
        match action {
            DiscoveryAction::Inspect => {
                let Some(resident) = self.residents.get_mut(&character) else {
                    return ResultCode::RuleRejected;
                };
                let Some(session) = resident.session.as_mut() else {
                    return ResultCode::RuleRejected;
                };
                let Some(slot) = session.reserve_control() else {
                    return ResultCode::Busy;
                };
                let view = resident.discovery.build_view(
                    &self.catalog,
                    session.ground_epoch(),
                    DiscoveryResult::Ready,
                    None,
                );
                if session.send(ServerMsg::Discovery(view), slot, now) {
                    resident.discovery.needs_push = false;
                    resident.discovery.last_push = now;
                    ResultCode::Accepted
                } else {
                    ResultCode::Busy
                }
            }
            DiscoveryAction::BuyChart { region_id, payment } => {
                // Must stand at an Explorer City counter offering `"charts"` (`explorer_lodge`, Joana).
                let at_counter = self
                    .world
                    .region(resident.handle.region)
                    .and_then(|region| {
                        let view = region.entity_view(resident.handle).ok()?;
                        if view.hp == 0 {
                            return None;
                        }
                        let pos = Position::new(view.pose.position.x_cm, view.pose.position.z_cm);
                        let service = region.definition().settlement_at(pos)?;
                        service.offers("charts").then_some(())
                    })
                    .is_some();
                if !at_counter {
                    return ResultCode::RuleRejected;
                }
                let Some(target_region) = RegionId::new(u64::from(region_id))
                    .and_then(|id| self.catalog.region_by_id(id))
                else {
                    return ResultCode::RuleRejected;
                };
                let cost = chart_cost_for(target_region);
                let bounds = target_region.bounds();

                let Some(resident) = self.residents.get_mut(&character) else {
                    return ResultCode::RuleRejected;
                };
                resident.discovery.ensure_grids(&self.catalog);
                let (cols, rows, visited_bits) = resident
                    .discovery
                    .grids
                    .get(&region_id)
                    .map(|g| (g.cols(), g.rows(), g.bits().to_vec()))
                    .unwrap_or_else(|| {
                        let g = DiscoveryGrid::for_bounds(bounds);
                        (g.cols(), g.rows(), g.bits().to_vec())
                    });
                let Some(session) = resident.session.as_mut() else {
                    return ResultCode::RuleRejected;
                };
                let Some(slot) = session.reserve_control() else {
                    return ResultCode::Busy;
                };
                let req = BuyChartRequest {
                    character: who,
                    revision,
                    region_id,
                    cols,
                    rows,
                    visited_bits,
                    payment,
                    cost,
                };
                match self.db.try_buy_chart(req) {
                    Ok(rx) => {
                        resident.discovery.pending_buy = Some(PendingPurchase { slot, rx });
                        ResultCode::Accepted
                    }
                    Err(_) => ResultCode::Busy,
                }
            }
        }
    }
}
