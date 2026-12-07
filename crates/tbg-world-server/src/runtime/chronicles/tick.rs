//! The per-tick Chronicles pass (`ADR-0067` §2): hydrate on admission, settle economic replies,
//! roll contract periods, sample positions only for explorers with spatial quests, flush the
//! dirty set behind the tick and push a bounded view only when something changed.

use std::time::Duration;

use tbg_world_backend::content::QuestObjectiveKind as K;
use tbg_world_backend::quests::{CampaignState, ChronicleEvent, Periods};
use tbg_world_core::CharacterId;
use tbg_world_protocol::ServerMsg;
use tokio::sync::oneshot::error::TryRecvError;
use tokio::time::Instant;

use super::super::Owner;
use super::resident::Load;
use super::{unix_ms, unix_s, view};
use crate::persistence::chronicles::FlushBatch;

/// Write-behind cadence: the crash window of non-economic counters (`ADR-0067` §2).
pub(super) const FLUSH_INTERVAL: Duration = Duration::from_secs(2);
/// Patches are coalesced to at most one per explorer in this window.
const PUSH_INTERVAL: Duration = Duration::from_millis(250);
/// Spatial objectives sample the authoritative position at this rate.
const SPATIAL_INTERVAL: Duration = Duration::from_millis(500);
const PERIOD_CHECK: Duration = Duration::from_secs(1);
const LOAD_RETRY: Duration = Duration::from_secs(2);

impl Owner {
    pub(in crate::runtime) fn chronicles_settled(&self) -> bool {
        self.residents.values().all(|r| r.chronicles.settled())
    }

    pub(in crate::runtime) fn advance_chronicles(&mut self, now: Instant, running: bool) {
        self.drain_chronicle_events();
        let characters: Vec<CharacterId> = self.residents.keys().copied().collect();
        for character in characters {
            self.advance_resident_chronicles(character, now, running);
        }
        self.health.chronicles = self.chronicles.totals;
    }

    fn advance_resident_chronicles(&mut self, character: CharacterId, now: Instant, running: bool) {
        let Ok(who) = i64::try_from(character.get()) else {
            return;
        };
        if !self.poll_load(character, who, now, running) {
            return;
        }
        self.poll_settling(character, now);
        self.roll_periods(character, now);
        self.sample_places(character, now);
        self.flush_chronicles(character, who, now, running);
        self.push_chronicles(character, now);
    }

    /// Returns whether the journal is ready.
    fn poll_load(&mut self, character: CharacterId, who: i64, now: Instant, running: bool) -> bool {
        let Some(resident) = self.residents.get_mut(&character) else {
            return false;
        };
        let r = &mut resident.chronicles;
        let received = match &mut r.load {
            Load::Ready => return true,
            Load::Unavailable => return false,
            Load::Idle => {
                if running
                    && r.retry_at.is_none_or(|at| now >= at)
                    && let Ok(rx) = self.db.try_chronicles_load(who)
                {
                    r.load = Load::Loading(rx);
                }
                return false;
            }
            Load::Loading(rx) => match rx.try_recv() {
                Err(TryRecvError::Empty) => return false,
                other => other,
            },
        };
        match received {
            Ok(Ok(Some(stored))) => {
                r.hydrate(&self.chronicles.hunting.catalog, stored, unix_ms());
            }
            Ok(Ok(None)) => {
                r.load = Load::Unavailable;
                return false;
            }
            _ => {
                r.load = Load::Idle;
                r.retry_at = Some(now + LOAD_RETRY);
                return false;
            }
        }
        // First pass after hydration: periods, contracts, the campaign's first quest (C-E01).
        let periods = Periods::at(unix_s());
        let catalog = &self.chronicles.hunting.catalog;
        r.redraw(catalog, periods);
        expire_contracts(r, catalog, periods);
        let now_ms = unix_ms();
        let mut opened: Vec<String> = r.quests.active.keys().cloned().collect();
        if r.quests.campaign == CampaignState::Pending {
            let first: Vec<String> = catalog
                .quests
                .values()
                .filter(|d| d.auto_accept && r.quests.can_offer(d))
                .map(|d| d.id.clone())
                .collect();
            for id in first {
                if r.quests
                    .accept(catalog, &id, periods, &r.contracts, now_ms)
                    .is_ok()
                {
                    r.changed.insert(id.clone());
                    self.chronicles.totals.accepted =
                        self.chronicles.totals.accepted.saturating_add(1);
                    opened.push(id);
                }
            }
        }
        r.last_region = None;
        for quest in opened {
            self.open_step(character, &quest, now_ms);
        }
        true
    }

    fn roll_periods(&mut self, character: CharacterId, now: Instant) {
        let Some(resident) = self.residents.get_mut(&character) else {
            return;
        };
        let region = resident.handle.region;
        let transfer = resident.transfer.is_some();
        let r = &mut resident.chronicles;
        // Region entry and passages (`visit_region`, `use_passage`).
        if !transfer && r.last_region != Some(region) {
            r.last_region = Some(region);
            let passage = r.pending_passage.take();
            if let Some(key) = self.chronicles.region_key(region).map(str::to_string) {
                self.chronicles
                    .emit_kind(character, K::VisitRegion, &key, 1, Some(region));
            }
            if let Some(passage) = passage {
                self.chronicles
                    .emit_kind(character, K::UsePassage, &passage, 1, Some(region));
            }
        }
        if now.saturating_duration_since(r.last_period_check) < PERIOD_CHECK {
            return;
        }
        r.last_period_check = now;
        let periods = Periods::at(unix_s());
        if r.periods == Some(periods) {
            return;
        }
        let catalog = &self.chronicles.hunting.catalog;
        r.redraw(catalog, periods);
        expire_contracts(r, catalog, periods);
        r.full_due = true;
    }

    /// `reach_location` / `visit_building`: only explorers with such a quest open pay this.
    fn sample_places(&mut self, character: CharacterId, now: Instant) {
        let Some(resident) = self.residents.get_mut(&character) else {
            return;
        };
        let r = &mut resident.chronicles;
        if self.chronicles.spatial.is_empty()
            || now.saturating_duration_since(r.last_spatial) < SPATIAL_INTERVAL
            || !r
                .quests
                .active
                .keys()
                .any(|q| self.chronicles.spatial.contains(q.as_str()))
        {
            return;
        }
        r.last_spatial = now;
        let Some(view) = self
            .world
            .region(resident.handle.region)
            .and_then(|region| region.entity_view(resident.handle).ok())
        else {
            return;
        };
        let (region, at) = (resident.handle.region, view.pose.position);
        let catalog = &self.chronicles.hunting.catalog;
        let mut hits = Vec::new();
        for progress in r.quests.active.values() {
            if !self.chronicles.spatial.contains(progress.quest_id.as_str()) {
                continue;
            }
            let Some(def) = catalog.quests.get(&progress.quest_id) else {
                continue;
            };
            let Some(step) = def.steps.get(progress.step(def)) else {
                continue;
            };
            for o in &step.objectives {
                if !matches!(o.kind, K::ReachLocation | K::VisitBuilding)
                    || progress.objective_done(o)
                {
                    continue;
                }
                let target = tbg_world_backend::quests::norm(&o.target);
                let inside = self
                    .chronicles
                    .spots
                    .get(&(o.kind, target.clone()))
                    .is_some_and(|spots| {
                        spots.iter().any(|s| {
                            let dx = i64::from(at.x_cm) - i64::from(s.position.x_cm);
                            let dz = i64::from(at.z_cm) - i64::from(s.position.z_cm);
                            s.region == region && dx * dx + dz * dz <= i64::from(s.radius_cm).pow(2)
                        })
                    });
                if inside {
                    hits.push((o.kind, target));
                }
            }
        }
        let key = self.chronicles.region_key(region).map(str::to_string);
        let now_ms = unix_ms();
        for (kind, target) in hits {
            let mut event = ChronicleEvent::new(kind, &target, 1);
            event.region = key.clone();
            self.apply_now(character, event, now_ms);
        }
    }

    fn flush_chronicles(&mut self, character: CharacterId, who: i64, now: Instant, running: bool) {
        let Some(resident) = self.residents.get_mut(&character) else {
            return;
        };
        let force = !running || resident.session.is_none();
        let r = &mut resident.chronicles;
        if let Some(rx) = r.flushing.as_mut() {
            match rx.try_recv() {
                Err(TryRecvError::Empty) => return,
                Ok(Ok(())) => {}
                _ => {
                    self.chronicles.totals.flush_failures =
                        self.chronicles.totals.flush_failures.saturating_add(1);
                }
            }
            r.flushing = None;
        }
        if !(r.quests.is_dirty() || !r.settled.is_empty())
            || !(force || now.saturating_duration_since(r.last_flush) >= FLUSH_INTERVAL)
        {
            return;
        }
        let (dirty, _) = r.quests.take_dirty();
        let mut progress: Vec<_> = std::mem::take(&mut r.settled);
        progress.extend(
            dirty
                .iter()
                .filter_map(|id| r.quests.active.get(id).cloned()),
        );
        let rows = progress.len() as u64;
        let batch = FlushBatch {
            character: who,
            campaign: r.quests.campaign,
            tracked: r.quests.tracked.clone(),
            revision: r.quests.revision,
            progress,
        };
        match self.db.try_chronicles_flush(batch.clone()) {
            Ok(rx) => {
                r.flushing = Some(rx);
                r.last_flush = now;
                self.chronicles.totals.flushes = self.chronicles.totals.flushes.saturating_add(1);
                self.chronicles.totals.flushed_rows =
                    self.chronicles.totals.flushed_rows.saturating_add(rows);
            }
            Err(_) => {
                // Keep the rows for the next attempt; the queue was full.
                r.settled = batch.progress;
                for id in dirty {
                    r.quests.mark_dirty(&id);
                }
            }
        }
    }

    fn push_chronicles(&mut self, character: CharacterId, now: Instant) {
        let Some(resident) = self.residents.get_mut(&character) else {
            return;
        };
        let r = &mut resident.chronicles;
        let Some(periods) = r.periods else {
            return;
        };
        if r.settling.is_some()
            || !view::due(r, now)
            || (!r.full_due && now.saturating_duration_since(r.last_push) < PUSH_INTERVAL)
        {
            return;
        }
        let Some(session) = resident.session.as_mut() else {
            return;
        };
        // Pushes hold their own credit, never one an intent answer needs; they wait a tick.
        let Some(slot) = session.reserve_chronicle_view() else {
            return;
        };
        let full = r.full_due;
        let built = view::build(&self.chronicles.hunting.catalog, r, periods, full, now);
        if session.send(ServerMsg::Chronicles(built), slot, now) {
            self.chronicles.totals.views_sent = self.chronicles.totals.views_sent.saturating_add(1);
            r.last_push = now;
        } else {
            r.full_due = true;
        }
    }
}

/// Settles the unfinished contracts of a period that rolled over (P-04).
fn expire_contracts(
    r: &mut super::resident::ResidentChronicles,
    catalog: &tbg_world_backend::content::BackendCatalog,
    periods: Periods,
) {
    let before: Vec<_> = r
        .quests
        .active
        .values()
        .filter(|p| {
            catalog
                .quests
                .get(&p.quest_id)
                .is_some_and(|d| d.is_contract())
        })
        .cloned()
        .collect();
    for id in r.quests.expire(catalog, periods) {
        if let Some(mut progress) = before.iter().find(|p| p.quest_id == id).cloned() {
            progress.status = tbg_world_backend::quests::QuestStatus::Expired;
            r.settled.push(progress);
        }
        r.changed.insert(id);
    }
}
