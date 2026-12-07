//! `IntentKind::Chronicles` at the trust boundary (`ADR-0067` §6, W-01): every action is
//! validated against the resident journal, the revision, the catalog and the explorer's
//! authoritative position. The client names a quest or an NPC; the server decides.

use tbg_world_backend::content::QuestObjectiveKind as K;
use tbg_world_backend::quests::{AcceptError, ActionError, ChronicleEvent};
use tbg_world_core::CharacterId;
use tbg_world_protocol::{ChronicleAction, ChronicleResult, ResultCode, ServerMsg};
use tokio::time::Instant;

use super::super::Owner;
use super::catalog::NPC_REACH_CM;
use super::events;
use super::{unix_ms, view};

fn accept_result(error: AcceptError) -> ChronicleResult {
    match error {
        AcceptError::Unknown => ChronicleResult::UnknownTarget,
        AcceptError::Prepared | AcceptError::NotOffered => ChronicleResult::NotOffered,
        AcceptError::Locked | AcceptError::TrustTooLow => ChronicleResult::Locked,
        AcceptError::AlreadyActive => ChronicleResult::AlreadyActive,
        AcceptError::AlreadyDone => ChronicleResult::AlreadyDone,
        AcceptError::TooManyActive => ChronicleResult::TooMany,
    }
}

pub(super) fn action_result(error: ActionError) -> ChronicleResult {
    match error {
        ActionError::Unknown => ChronicleResult::UnknownTarget,
        ActionError::NotActive => ChronicleResult::NotActive,
        ActionError::NotReady => ChronicleResult::NotReady,
        ActionError::NotAbandonable => ChronicleResult::NotAbandonable,
    }
}

/// Whether the action must name the journal's next revision.
fn mutating(action: &ChronicleAction) -> bool {
    matches!(
        action,
        ChronicleAction::Accept { .. }
            | ChronicleAction::Abandon { .. }
            | ChronicleAction::Track { .. }
            | ChronicleAction::Claim { .. }
            | ChronicleAction::Deliver { .. }
    )
}

/// How an NPC interaction failed the reach check.
pub(super) enum Reach {
    Near,
    Far,
    Unknown,
}

impl Owner {
    /// Whether the living explorer stands within reach of a settlement NPC (`ADR-0067` §6).
    pub(super) fn npc_reach(&self, character: CharacterId, npc: &str) -> Reach {
        let Some(spot) = self.chronicles.npcs.get(npc) else {
            return Reach::Unknown;
        };
        let near = self.residents.get(&character).and_then(|resident| {
            if resident.handle.region != spot.region || resident.transfer.is_some() {
                return None;
            }
            let view = self
                .world
                .region(resident.handle.region)?
                .entity_view(resident.handle)
                .ok()?;
            let dx = i64::from(view.pose.position.x_cm) - i64::from(spot.position.x_cm);
            let dz = i64::from(view.pose.position.z_cm) - i64::from(spot.position.z_cm);
            (view.hp > 0 && dx * dx + dz * dz <= NPC_REACH_CM * NPC_REACH_CM).then_some(())
        });
        if near.is_some() {
            Reach::Near
        } else {
            Reach::Far
        }
    }

    /// Sends a view answering an intent right away; `Busy` without a control credit.
    pub(super) fn answer_chronicles(
        &mut self,
        character: CharacterId,
        result: ChronicleResult,
        full: bool,
        now: Instant,
    ) -> ResultCode {
        self.chronicles.totals.result(result);
        let Some(resident) = self.residents.get_mut(&character) else {
            return ResultCode::RuleRejected;
        };
        let Some(periods) = resident.chronicles.periods else {
            return ResultCode::Busy;
        };
        let Some(session) = resident.session.as_mut() else {
            return ResultCode::RuleRejected;
        };
        let Some(slot) = session.reserve_control() else {
            return ResultCode::Busy;
        };
        let r = &mut resident.chronicles;
        r.result = Some((result, None));
        let built = view::build(self.chronicles.catalog(), r, periods, full, now);
        if session.send(ServerMsg::Chronicles(built), slot, now) {
            self.chronicles.totals.views_sent = self.chronicles.totals.views_sent.saturating_add(1);
            resident.chronicles.last_push = now;
            ResultCode::Accepted
        } else {
            ResultCode::Busy
        }
    }

    /// Handles one `IntentKind::Chronicles`.
    pub(in crate::runtime) fn start_chronicles(
        &mut self,
        character: CharacterId,
        revision: u64,
        action: ChronicleAction,
        now: Instant,
    ) -> ResultCode {
        let Some(resident) = self.residents.get(&character) else {
            return ResultCode::RuleRejected;
        };
        let r = &resident.chronicles;
        if matches!(r.load, super::resident::Load::Unavailable) {
            self.chronicles.totals.result(ChronicleResult::Unavailable);
            return ResultCode::RuleRejected;
        }
        if !r.ready() || r.periods.is_none() || r.settling.is_some() {
            return ResultCode::Busy;
        }
        if mutating(&action) {
            let required = r.quests.revision.saturating_add(1);
            if revision != required {
                let result = if revision < required {
                    ChronicleResult::Stale
                } else {
                    ChronicleResult::Conflict
                };
                return self.answer_chronicles(character, result, true, now);
            }
        }
        let now_ms = unix_ms();
        match action {
            ChronicleAction::Inspect => {
                self.answer_chronicles(character, ChronicleResult::Ready, true, now)
            }
            ChronicleAction::Accept { quest } => self.accept_quest(character, &quest, now, now_ms),
            ChronicleAction::Abandon { quest } => {
                let Some(resident) = self.residents.get_mut(&character) else {
                    return ResultCode::RuleRejected;
                };
                let r = &mut resident.chronicles;
                let result = match r.quests.abandon(self.chronicles.catalog(), &quest) {
                    Ok(progress) => {
                        r.settled.push(progress);
                        r.changed.insert(quest);
                        ChronicleResult::Applied
                    }
                    Err(error) => action_result(error),
                };
                self.answer_chronicles(character, result, false, now)
            }
            ChronicleAction::Track { quest } => {
                let Some(resident) = self.residents.get_mut(&character) else {
                    return ResultCode::RuleRejected;
                };
                let q = &mut resident.chronicles.quests;
                let result = match quest {
                    Some(id) if !q.active.contains_key(&id) => ChronicleResult::NotActive,
                    tracked => {
                        if q.tracked != tracked {
                            q.tracked = tracked;
                            q.mark_meta_dirty();
                        }
                        ChronicleResult::Applied
                    }
                };
                self.answer_chronicles(character, result, false, now)
            }
            ChronicleAction::Talk { npc } => match self.npc_reach(character, &npc) {
                super::intents::Reach::Unknown => {
                    self.answer_chronicles(character, ChronicleResult::UnknownTarget, false, now)
                }
                super::intents::Reach::Far => {
                    self.answer_chronicles(character, ChronicleResult::TooFar, false, now)
                }
                super::intents::Reach::Near => {
                    let event = ChronicleEvent::new(K::InteractWithNpc, &npc, 1);
                    self.apply_now(character, event, now_ms);
                    self.answer_chronicles(character, ChronicleResult::Applied, false, now)
                }
            },
            ChronicleAction::Ui { action } => {
                let Some(resident) = self.residents.get_mut(&character) else {
                    return ResultCode::RuleRejected;
                };
                if !resident.chronicles.take_ui_budget(now) {
                    // A flood is refused without a view: nothing changed.
                    self.chronicles.totals.result(ChronicleResult::TooMany);
                    return ResultCode::RuleRejected;
                }
                let event = ChronicleEvent::new(K::UiAction, action.target(), 1);
                self.apply_now(character, event, now_ms);
                // The push follows only when the acknowledgement changed something.
                ResultCode::Accepted
            }
            ChronicleAction::Ack { seq } => {
                if let Some(resident) = self.residents.get_mut(&character) {
                    resident.chronicles.quests.ack(seq);
                }
                ResultCode::Accepted
            }
            ChronicleAction::Claim { quest } => self.start_claim(character, &quest, now, now_ms),
            ChronicleAction::Deliver { npc } => self.start_delivery(character, &npc, now),
        }
    }

    /// Applies one event now (intent-driven), then opens retroactive steps.
    pub(super) fn apply_now(&mut self, character: CharacterId, event: ChronicleEvent, now_ms: u64) {
        let Some(resident) = self.residents.get_mut(&character) else {
            return;
        };
        let opened = events::apply(
            &mut self.chronicles,
            &mut resident.chronicles,
            &event,
            now_ms,
        );
        for quest in opened {
            self.open_step(character, &quest, now_ms);
        }
    }

    fn accept_quest(
        &mut self,
        character: CharacterId,
        quest: &str,
        now: Instant,
        now_ms: u64,
    ) -> ResultCode {
        let Some(resident) = self.residents.get_mut(&character) else {
            return ResultCode::RuleRejected;
        };
        let r = &mut resident.chronicles;
        let Some(periods) = r.periods else {
            return ResultCode::Busy;
        };
        let accepted = r.quests.accept(
            self.chronicles.catalog(),
            quest,
            periods,
            &r.contracts,
            now_ms,
        );
        let result = match accepted {
            Ok(_) => {
                r.changed.insert(quest.to_string());
                self.chronicles.totals.accepted = self.chronicles.totals.accepted.saturating_add(1);
                ChronicleResult::Applied
            }
            Err(error) => accept_result(error),
        };
        if result == ChronicleResult::Applied {
            self.open_step(character, quest, now_ms);
        }
        self.answer_chronicles(character, result, false, now)
    }
}
