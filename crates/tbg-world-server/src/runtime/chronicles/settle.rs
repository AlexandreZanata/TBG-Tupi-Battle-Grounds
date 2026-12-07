//! The economic Chronicles flows (`ADR-0067` P-05, C-R01, §4): a claim or a delivery is planned
//! from the resident journal, committed by one PostgreSQL transaction and only then applied in
//! memory and shown. AGENTS.md: never acknowledge an economic effect before the durable commit.

use tbg_world_backend::content::{QuestObjectiveKind as K, RepeatPolicy};
use tbg_world_backend::quests::{CampaignState, ChronicleEvent, plan_claim};
use tbg_world_core::{CharacterId, DiscoveryGrid};
use tbg_world_protocol::{ChronicleResult, ResultCode, ServerMsg};
use tokio::sync::oneshot::error::TryRecvError;
use tokio::time::Instant;

use super::super::Owner;
use super::intents::{Reach, action_result};
use super::resident::Settling;
use super::{events, unix_ms, view};
use crate::persistence::chronicles::{
    ChartGrant, ClaimRequest, DeliverRequest, DeliveryLine, PeriodCap,
};

impl Owner {
    pub(super) fn start_claim(
        &mut self,
        character: CharacterId,
        quest: &str,
        now: Instant,
        now_ms: u64,
    ) -> ResultCode {
        let Ok(who) = i64::try_from(character.get()) else {
            return ResultCode::InvalidIntent;
        };
        let catalog = self.chronicles.catalog();
        let Some(def) = catalog.quests.get(quest) else {
            return self.answer_chronicles(character, ChronicleResult::UnknownTarget, false, now);
        };
        let Some(resident) = self.residents.get(&character) else {
            return ResultCode::RuleRejected;
        };
        let progress = match resident.chronicles.quests.claimable(quest) {
            Ok(progress) => progress.clone(),
            Err(error) => {
                return self.answer_chronicles(character, action_result(error), false, now);
            }
        };
        // A quest with a turn-in NPC is settled beside it; otherwise from the journal.
        if let Some(npc) = def.turn_in.clone() {
            let refused = match self.npc_reach(character, &npc) {
                Reach::Near => None,
                Reach::Far => Some(ChronicleResult::TooFar),
                Reach::Unknown => Some(ChronicleResult::UnknownTarget),
            };
            if let Some(result) = refused {
                return self.answer_chronicles(character, result, false, now);
            }
        }
        let catalog = self.chronicles.catalog();
        let Some(resident) = self.residents.get_mut(&character) else {
            return ResultCode::RuleRejected;
        };
        let r = &mut resident.chronicles;
        let paid = r.paid(def.repeat);
        let plan = plan_claim(
            catalog,
            def,
            progress.occurrence,
            |npc| r.quests.trust_percent(npc),
            |title| r.quests.titles.contains(title),
            paid,
        );
        let charts = plan
            .charts
            .iter()
            .filter(|key| !r.charts.contains(*key))
            .filter_map(|key| {
                let region = self.catalog.region(key)?;
                let id = u16::try_from(self.catalog.region_id(key)?.get()).ok()?;
                let grid = DiscoveryGrid::for_bounds(region.bounds());
                Some(ChartGrant {
                    region: key.clone(),
                    region_id: id,
                    cols: grid.cols(),
                    rows: grid.rows(),
                })
            })
            .collect();
        let cap = r.periods.and_then(|periods| match def.repeat {
            RepeatPolicy::Daily => Some(PeriodCap::Daily(periods.day)),
            RepeatPolicy::Weekly => Some(PeriodCap::Weekly(periods.week)),
            RepeatPolicy::Once => None,
        });
        let campaign_after = match r.quests.campaign {
            CampaignState::Pending => CampaignState::Started,
            other => other,
        };
        let request = ClaimRequest {
            character: who,
            progress,
            coins: plan.coins,
            coins_clipped: plan.coins_clipped,
            items: plan
                .items
                .iter()
                .map(|i| (i.item_id.clone(), i.qty))
                .collect(),
            trust: plan
                .trust
                .iter()
                .map(|(npc, _, p)| (npc.clone(), *p))
                .collect(),
            titles: plan.titles.clone(),
            charts,
            cap,
            campaign_after,
            catalog_revision: catalog.revision,
            claimed_at_ms: now_ms,
        };
        let Some(session) = resident.session.as_ref() else {
            return ResultCode::RuleRejected;
        };
        let Some(slot) = session.reserve_control() else {
            return ResultCode::Busy;
        };
        match self.db.try_chronicles_claim(request) {
            Ok(rx) => {
                resident.chronicles.settling = Some(Settling::Claim { rx, plan, slot });
                ResultCode::Accepted
            }
            Err(_) => ResultCode::Busy,
        }
    }

    pub(super) fn start_delivery(
        &mut self,
        character: CharacterId,
        npc: &str,
        now: Instant,
    ) -> ResultCode {
        let Ok(who) = i64::try_from(character.get()) else {
            return ResultCode::InvalidIntent;
        };
        match self.npc_reach(character, npc) {
            Reach::Near => {}
            Reach::Far => {
                return self.answer_chronicles(character, ChronicleResult::TooFar, false, now);
            }
            Reach::Unknown => {
                return self.answer_chronicles(
                    character,
                    ChronicleResult::UnknownTarget,
                    false,
                    now,
                );
            }
        }
        let catalog = self.chronicles.catalog();
        let Some(resident) = self.residents.get_mut(&character) else {
            return ResultCode::RuleRejected;
        };
        let lines: Vec<DeliveryLine> = resident
            .chronicles
            .quests
            .deliveries(catalog, npc)
            .into_iter()
            .filter_map(|d| {
                let progress = resident.chronicles.quests.active.get(&d.quest)?.clone();
                let required = progress.count(&d.objective).saturating_add(d.remaining);
                Some(DeliveryLine {
                    progress,
                    objective: d.objective,
                    item: d.item,
                    required,
                })
            })
            .collect();
        if lines.is_empty() {
            return self.answer_chronicles(character, ChronicleResult::NotActive, false, now);
        }
        let Some(session) = resident.session.as_ref() else {
            return ResultCode::RuleRejected;
        };
        let Some(slot) = session.reserve_control() else {
            return ResultCode::Busy;
        };
        match self.db.try_chronicles_deliver(DeliverRequest {
            character: who,
            lines,
        }) {
            Ok(rx) => {
                resident.chronicles.settling = Some(Settling::Deliver { rx, slot });
                ResultCode::Accepted
            }
            Err(_) => ResultCode::Busy,
        }
    }

    /// Polls the economic request of one explorer; applies it in memory only after its commit.
    pub(super) fn poll_settling(&mut self, character: CharacterId, now: Instant) {
        let Some(resident) = self.residents.get_mut(&character) else {
            return;
        };
        let r = &mut resident.chronicles;
        let Some(settling) = r.settling.take() else {
            return;
        };
        let now_ms = unix_ms();
        let mut opened = Vec::new();
        let (slot, result, wallet) = match settling {
            Settling::Claim { mut rx, plan, slot } => {
                let (result, wallet) = match rx.try_recv() {
                    Err(TryRecvError::Empty) => {
                        r.settling = Some(Settling::Claim { rx, plan, slot });
                        return;
                    }
                    Ok(Ok(outcome)) => (outcome.result, outcome.wallet),
                    // Unknown outcome: memory stays; a retry finds the claim row if it committed.
                    _ => (ChronicleResult::Unavailable, None),
                };
                // `AlreadyDone`: the claim row exists, so the payout committed earlier.
                if matches!(
                    result,
                    ChronicleResult::Applied | ChronicleResult::AlreadyDone
                ) {
                    r.quests.finish_claim(&plan, now_ms);
                    r.changed.insert(plan.quest_id.clone());
                    r.new_done.push(plan.quest_id.clone());
                    r.recent.push_back((plan.quest_id.clone(), now));
                    r.charts.extend(plan.charts.iter().cloned());
                    if result == ChronicleResult::Applied {
                        let repeat = self
                            .chronicles
                            .hunting
                            .catalog
                            .quests
                            .get(&plan.quest_id)
                            .map(|def| def.repeat);
                        match (repeat, r.periods) {
                            (Some(RepeatPolicy::Daily), Some(p)) => {
                                let base = if r.daily.0 == p.day { r.daily.1 } else { 0 };
                                r.daily = (p.day, base.saturating_add(plan.coins));
                            }
                            (Some(RepeatPolicy::Weekly), Some(p)) => {
                                let base = if r.weekly.0 == p.week { r.weekly.1 } else { 0 };
                                r.weekly = (p.week, base.saturating_add(plan.coins));
                            }
                            _ => {}
                        }
                        let totals = &mut self.chronicles.totals;
                        totals.claimed = totals.claimed.saturating_add(1);
                        totals.coins_paid = totals.coins_paid.saturating_add(u64::from(plan.coins));
                    }
                    for key in &plan.charts {
                        if let Some(id) = self
                            .catalog
                            .region_id(key)
                            .and_then(|id| u16::try_from(id.get()).ok())
                        {
                            resident.discovery.grant_chart(&self.catalog, id);
                        }
                    }
                }
                (slot, result, wallet)
            }
            Settling::Deliver { mut rx, slot } => {
                let (result, delivered) = match rx.try_recv() {
                    Err(TryRecvError::Empty) => {
                        r.settling = Some(Settling::Deliver { rx, slot });
                        return;
                    }
                    Ok(Ok(outcome)) => (outcome.result, outcome.delivered),
                    _ => (ChronicleResult::Unavailable, Vec::new()),
                };
                for (quest, objective, item, units, after) in delivered {
                    let totals = &mut self.chronicles.totals;
                    totals.delivered = totals.delivered.saturating_add(u64::from(units));
                    let before = r
                        .quests
                        .active
                        .get(&quest)
                        .map_or(0, |p| p.count(&objective));
                    if after > before {
                        let event = ChronicleEvent::new(K::DeliverItem, &item, after - before);
                        let changes = r.quests.apply_where(
                            &self.chronicles.index,
                            &self.chronicles.hunting.catalog,
                            &event,
                            now_ms,
                            |q| q == quest,
                        );
                        opened.extend(events::record(&mut self.chronicles, r, changes));
                    }
                }
                (slot, result, None)
            }
        };
        self.chronicles.totals.result(result);
        if let Some(wallet) = wallet
            && wallet.revision >= resident.wallet.revision
        {
            resident.wallet = wallet;
        }
        let r = &mut resident.chronicles;
        r.result = Some((result, wallet.map(|w| w.balance)));
        if let (Some(session), Some(periods)) = (resident.session.as_mut(), r.periods) {
            let built = view::build(&self.chronicles.hunting.catalog, r, periods, false, now);
            if session.send(ServerMsg::Chronicles(built), slot, now) {
                self.chronicles.totals.views_sent =
                    self.chronicles.totals.views_sent.saturating_add(1);
                r.last_push = now;
            }
        }
        for quest in opened {
            self.open_step(character, &quest, now_ms);
        }
    }
}
